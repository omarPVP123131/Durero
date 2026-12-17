//! `durero-doc::math` — el subconjunto TeX de las fórmulas.
//!
//! Lo que hay: letras (itálica), números (redonda), operadores, `\frac`,
//! `\sqrt`, `^` y `_`, `\sum`/`\prod`/`\int` con límites, letras griegas,
//! los símbolos usuales, `\text{…}` y huecos `{nombre}` que interpolan valores
//! verificados. Nada más: **las ecuaciones componen, nunca calculan**.
//!
//! El AST es independiente del medio: `durero-pdf` lo compone con su propia
//! maquetación y `durero-cli` lo compone en HTML. `to_plain` es la
//! linearización que usa el PDF para la matemática en línea.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum MathNode {
    Row(Vec<MathNode>),
    /// letras → itálica
    Ident(String),
    Number(String),
    /// operador o puntuación: `+ - = < > ( ) , …`
    Op(String),
    /// `\text{…}` → redonda, espacios conservados
    Text(String),
    /// letra griega ya en Unicode (α, Σ…)
    Greek(String),
    /// símbolo ya en Unicode (⋅ × ≤ ≥ ≠ → ∞ ∂ ±)
    Symbol(String),
    Frac(Box<MathNode>, Box<MathNode>),
    Sqrt(Box<MathNode>),
    Script {
        base: Box<MathNode>,
        sup: Option<Box<MathNode>>,
        sub: Option<Box<MathNode>>,
    },
    BigOp {
        kind: String,
        sup: Option<Box<MathNode>>,
        sub: Option<Box<MathNode>>,
    },
    /// `{nombre}` — hueco de interpolación, se llena con un valor verificado.
    Interp {
        name: String,
    },
    /// espacio en `em` (negativo para retroceder)
    Space(f64),
    /// matriz o sistema alineado: filas por celdas, env = bmatrix/pmatrix/aligned
    Grid {
        env: String,
        rows: Vec<Vec<MathNode>>,
    },
    /// delimitadores que escalan a la altura/profundidad del contenido
    Delimited {
        left: String,
        right: String,
        body: Box<MathNode>,
    },
}

/// Letras griegas admitidas: nombre → carácter.
const GREEK: &[(&str, char)] = &[
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("zeta", 'ζ'),
    ("eta", 'η'),
    ("theta", 'θ'),
    ("iota", 'ι'),
    ("kappa", 'κ'),
    ("lambda", 'λ'),
    ("mu", 'μ'),
    ("nu", 'ν'),
    ("xi", 'ξ'),
    ("omicron", 'ο'),
    ("pi", 'π'),
    ("rho", 'ρ'),
    ("sigma", 'σ'),
    ("tau", 'τ'),
    ("upsilon", 'υ'),
    ("phi", 'φ'),
    ("chi", 'χ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    ("Gamma", 'Γ'),
    ("Delta", 'Δ'),
    ("Theta", 'Θ'),
    ("Lambda", 'Λ'),
    ("Xi", 'Ξ'),
    ("Pi", 'Π'),
    ("Sigma", 'Σ'),
    ("Upsilon", 'Υ'),
    ("Phi", 'Φ'),
    ("Psi", 'Ψ'),
    ("Omega", 'Ω'),
    ("Alpha", 'Α'),
    ("Beta", 'Β'),
    ("Epsilon", 'Ε'),
    ("Zeta", 'Ζ'),
    ("Eta", 'Η'),
    ("Iota", 'Ι'),
    ("Kappa", 'Κ'),
    ("Mu", 'Μ'),
    ("Nu", 'Ν'),
    ("Omicron", 'Ο'),
    ("Rho", 'Ρ'),
    ("Tau", 'Τ'),
    ("Chi", 'Χ'),
];

/// Símbolos admitidos por nombre → carácter Unicode.
const SYMBOLS: &[(&str, char)] = &[
    ("cdot", '⋅'),
    ("times", '×'),
    ("pm", '±'),
    ("le", '≤'),
    ("leq", '≤'),
    ("ge", '≥'),
    ("geq", '≥'),
    ("ne", '≠'),
    ("neq", '≠'),
    ("to", '→'),
    ("rightarrow", '→'),
    ("infty", '∞'),
    ("partial", '∂'),
];

fn greek_from_name(name: &str) -> Option<char> {
    GREEK.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

fn symbol_char(name: &str) -> Option<char> {
    SYMBOLS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

fn is_ident(s: &str) -> bool {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    cs.all(|c| c.is_alphanumeric() || c == '_')
}

// ============================================================================
// parser
// ============================================================================

pub fn parse(src: &str) -> Result<MathNode, String> {
    let trimmed = src.trim();
    if let Some(rest) = trimmed.strip_prefix(r"\left") {
        let (left, body_start) = read_delimiter(rest).ok_or("\\left requiere un delimitador")?;
        let inner = &rest[body_start..];
        let right_pos = matching_right(inner).ok_or("\\left sin su \\right correspondiente")?;
        let before_right = &inner[..right_pos];
        let right_tail = &inner[right_pos + r"\right".len()..];
        let (right, right_end) =
            read_delimiter(right_tail).ok_or("\\right requiere un delimitador")?;
        if !right_tail[right_end..].trim().is_empty() {
            return Err("contenido inesperado después de \\right".into());
        }
        if !matching_delimiters(&left, &right) {
            return Err(format!(
                r"delimitadores incompatibles: \left{} y \right{}",
                left, right
            ));
        }
        let body = parse(before_right.trim())?;
        return Ok(MathNode::Delimited {
            left,
            right,
            body: Box::new(body),
        });
    }
    for env in ["bmatrix", "pmatrix", "aligned"] {
        let open = format!(r"\begin{{{}}}", env);
        let close = format!(r"\end{{{}}}", env);
        if let Some(inner) = trimmed
            .strip_prefix(&open)
            .and_then(|s| s.strip_suffix(&close))
        {
            let mut rows: Vec<Vec<MathNode>> = Vec::new();
            for row in inner.split(r"\\") {
                let cells: Result<Vec<MathNode>, String> = row
                    .split('&')
                    .map(|cell| {
                        let cell = cell.trim();
                        if cell.is_empty() {
                            return Err("celda vacía en matriz/aligned".into());
                        }
                        parse(cell)
                    })
                    .collect();
                rows.push(cells?);
            }
            if rows.is_empty() || rows[0].is_empty() {
                return Err("matriz/aligned vacío".into());
            }
            let cols = rows[0].len();
            if rows.iter().any(|r| r.len() != cols) {
                return Err("matriz/aligned no rectangular: todas las filas deben tener el mismo número de celdas".into());
            }
            if env == "aligned" && cols < 2 {
                return Err("aligned requiere al menos dos columnas separadas por `&`".into());
            }
            return Ok(MathNode::Grid {
                env: env.to_string(),
                rows,
            });
        }
    }
    let mut p = P {
        chars: src.chars().collect(),
        i: 0,
    };
    let node = p.seq(false)?;
    p.skip_ws();
    if p.i < p.chars.len() {
        return Err(format!("no se esperaba `{}`", p.chars[p.i]));
    }
    Ok(node)
}

fn read_delimiter(s: &str) -> Option<(String, usize)> {
    let trimmed = s.trim_start();
    let skipped = s.len() - trimmed.len();
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    if first == '\\' {
        let token = if trimmed.starts_with(r"\{") || trimmed.starts_with(r"\}") {
            &trimmed[..2]
        } else {
            let end = trimmed
                .char_indices()
                .skip(1)
                .find(|(_, c)| !c.is_alphabetic())
                .map(|(i, _)| i)
                .unwrap_or(trimmed.len());
            &trimmed[..end]
        };
        let mapped = match token {
            r"\{" => "{",
            r"\}" => "}",
            r"\langle" => "⟨",
            r"\rangle" => "⟩",
            r"\vert" => "|",
            r"\|" => "‖",
            _ => return None,
        };
        Some((mapped.to_string(), skipped + token.len()))
    } else if matches!(first, '(' | ')' | '[' | ']' | '{' | '}' | '|' | '.') {
        Some((first.to_string(), skipped + first.len_utf8()))
    } else {
        None
    }
}

fn matching_delimiters(left: &str, right: &str) -> bool {
    matches!(
        (left, right),
        ("(", ")") | ("[", "]") | ("{", "}") | ("|", "|") | ("‖", "‖") | ("⟨", "⟩") | (".", ".")
    )
}

fn matching_right(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < s.len() {
        let tail = &s[i..];
        if tail.starts_with(r"\left") {
            depth += 1;
            i += r"\left".len();
        } else if tail.starts_with(r"\right") {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
            i += r"\right".len();
        } else {
            i += tail.chars().next()?.len_utf8();
        }
    }
    None
}

struct P {
    chars: Vec<char>,
    i: usize,
}

impl P {
    fn skip_ws(&mut self) {
        while self.i < self.chars.len() && self.chars[self.i].is_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }

    /// Secuencia de átomos hasta `}` (si `in_group`) o hasta el final.
    fn seq(&mut self, in_group: bool) -> Result<MathNode, String> {
        let mut items: Vec<MathNode> = Vec::new();
        loop {
            self.skip_ws();
            match self.peek() {
                None => {
                    if in_group {
                        return Err("falta `}`".to_string());
                    }
                    break;
                }
                Some('}') => {
                    if in_group {
                        break;
                    }
                    return Err("`}` sin abrir".to_string());
                }
                _ => {}
            }
            let atom = self.atom()?;
            let node = self.scripts(atom)?;
            items.push(node);
        }
        Ok(if items.len() == 1 {
            items.pop().unwrap()
        } else {
            MathNode::Row(items)
        })
    }

    /// Exponentes y subíndices que siguen a un átomo (`x^2`, `a_i`, `\sum_{i=1}^{n}`).
    fn scripts(&mut self, base: MathNode) -> Result<MathNode, String> {
        let mut sup: Option<MathNode> = None;
        let mut sub: Option<MathNode> = None;
        loop {
            let save = self.i;
            self.skip_ws();
            match self.peek() {
                Some('^') => {
                    self.i += 1;
                    if sup.is_some() {
                        return Err("doble exponente".to_string());
                    }
                    sup = Some(self.arg()?);
                }
                Some('_') => {
                    self.i += 1;
                    if sub.is_some() {
                        return Err("doble subíndice".to_string());
                    }
                    sub = Some(self.arg()?);
                }
                _ => {
                    self.i = save;
                    break;
                }
            }
        }
        if sup.is_none() && sub.is_none() {
            return Ok(base);
        }
        if let MathNode::BigOp { kind, .. } = base {
            return Ok(MathNode::BigOp {
                kind,
                sup: sup.map(Box::new),
                sub: sub.map(Box::new),
            });
        }
        Ok(MathNode::Script {
            base: Box::new(base),
            sup: sup.map(Box::new),
            sub: sub.map(Box::new),
        })
    }

    /// Un argumento de comando o de script: `{…}` es siempre un grupo.
    fn arg(&mut self) -> Result<MathNode, String> {
        self.skip_ws();
        match self.peek() {
            None => Err("falta el argumento".to_string()),
            Some('{') => {
                self.i += 1;
                let n = self.seq(true)?;
                if self.peek() == Some('}') {
                    self.i += 1;
                    Ok(n)
                } else {
                    Err("falta `}`".to_string())
                }
            }
            Some(_) => self.atom(),
        }
    }

    fn atom(&mut self) -> Result<MathNode, String> {
        let c = self.peek().ok_or("fin inesperado de la fórmula")?;
        if c == '\\' {
            return self.command();
        }
        if c == '{' {
            // `{nombre}` libre = hueco de interpolación; otro `{…}` = grupo.
            if let Some(end) = self.matching_brace() {
                let inner: String = self.chars[self.i + 1..end].iter().collect();
                if is_ident(inner.trim()) {
                    self.i = end + 1;
                    return Ok(MathNode::Interp {
                        name: inner.trim().to_string(),
                    });
                }
            }
            self.i += 1;
            let n = self.seq(true)?;
            if self.peek() == Some('}') {
                self.i += 1;
                Ok(n)
            } else {
                Err("falta `}`".to_string())
            }
        } else if c.is_alphabetic() {
            let start = self.i;
            while matches!(self.peek(), Some(ch) if ch.is_alphabetic()) {
                self.i += 1;
            }
            Ok(MathNode::Ident(self.chars[start..self.i].iter().collect()))
        } else if c.is_ascii_digit() {
            let start = self.i;
            while let Some(ch) = self.peek() {
                if ch.is_ascii_digit() {
                    self.i += 1;
                } else if ch == '.'
                    && matches!(self.chars.get(self.i + 1), Some(n) if n.is_ascii_digit())
                {
                    self.i += 1;
                } else {
                    break;
                }
            }
            Ok(MathNode::Number(self.chars[start..self.i].iter().collect()))
        } else if "+-=<>()[],;:!|'/".contains(c) {
            self.i += 1;
            Ok(MathNode::Op(c.to_string()))
        } else if c == '*' {
            self.i += 1;
            Ok(MathNode::Symbol("⋅".to_string()))
        } else {
            Err(format!("carácter inesperado `{c}` en la fórmula"))
        }
    }

    /// Índice del `}` que cierra el `{` en `self.i` (contando anidamiento).
    fn matching_brace(&self) -> Option<usize> {
        let mut depth = 0i32;
        let mut k = self.i;
        while k < self.chars.len() {
            match self.chars[k] {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                _ => {}
            }
            k += 1;
        }
        None
    }

    fn command(&mut self) -> Result<MathNode, String> {
        self.i += 1; // consume la barra
        match self.peek() {
            Some(',') => {
                self.i += 1;
                return Ok(MathNode::Space(0.17));
            }
            Some(';') => {
                self.i += 1;
                return Ok(MathNode::Space(0.28));
            }
            Some('!') => {
                self.i += 1;
                return Ok(MathNode::Space(-0.17));
            }
            Some('{') => {
                self.i += 1;
                return Ok(MathNode::Op("{".to_string()));
            }
            Some('}') => {
                self.i += 1;
                return Ok(MathNode::Op("}".to_string()));
            }
            Some('_') => {
                self.i += 1;
                return Ok(MathNode::Op("_".to_string()));
            }
            Some('%') => {
                self.i += 1;
                return Ok(MathNode::Op("%".to_string()));
            }
            _ => {}
        }
        let start = self.i;
        while matches!(self.peek(), Some(ch) if ch.is_alphabetic()) {
            self.i += 1;
        }
        let name: String = self.chars[start..self.i].iter().collect();
        match name.as_str() {
            "frac" => {
                let a = self.arg()?;
                let b = self.arg()?;
                Ok(MathNode::Frac(Box::new(a), Box::new(b)))
            }
            "sqrt" => {
                let a = self.arg()?;
                Ok(MathNode::Sqrt(Box::new(a)))
            }
            "text" => {
                self.skip_ws();
                if self.peek() != Some('{') {
                    return Err("`\\text` exige `{…}`".to_string());
                }
                let end = self.matching_brace().ok_or("`\\text{` sin cerrar")?;
                let raw: String = self.chars[self.i + 1..end].iter().collect();
                self.i = end + 1;
                Ok(MathNode::Text(raw))
            }
            "sum" => Ok(MathNode::BigOp {
                kind: "sum".into(),
                sup: None,
                sub: None,
            }),
            "prod" => Ok(MathNode::BigOp {
                kind: "prod".into(),
                sup: None,
                sub: None,
            }),
            "int" => Ok(MathNode::BigOp {
                kind: "int".into(),
                sup: None,
                sub: None,
            }),
            "quad" => Ok(MathNode::Space(1.0)),
            "qquad" => Ok(MathNode::Space(2.0)),
            _ => {
                if let Some(g) = greek_from_name(&name) {
                    Ok(MathNode::Greek(g.to_string()))
                } else if let Some(s) = symbol_char(&name) {
                    Ok(MathNode::Symbol(s.to_string()))
                } else {
                    Err(format!("comando desconocido `\\{name}`"))
                }
            }
        }
    }
}

// ============================================================================
// linearización (PDF, texto plano) y recolección de huecos
// ============================================================================

/// Texto plano de una fórmula: la usan el PDF para la matemática en línea y
/// cualquier lugar sin estilos.
pub fn to_plain(node: &MathNode, values: &BTreeMap<String, String>) -> String {
    match node {
        MathNode::Row(v) => v.iter().map(|n| to_plain(n, values)).collect(),
        MathNode::Ident(s) | MathNode::Number(s) | MathNode::Op(s) | MathNode::Text(s) => s.clone(),
        MathNode::Greek(s) | MathNode::Symbol(s) => s.clone(),
        MathNode::Frac(a, b) => {
            format!("({})/({})", to_plain(a, values), to_plain(b, values))
        }
        MathNode::Sqrt(x) => format!("√({})", to_plain(x, values)),
        MathNode::Script { base, sup, sub } => {
            let mut s = to_plain(base, values);
            if let Some(x) = sub {
                s.push_str(&format!("_{{{}}}", to_plain(x, values)));
            }
            if let Some(x) = sup {
                s.push_str(&format!("^{{{}}}", to_plain(x, values)));
            }
            s
        }
        MathNode::BigOp { kind, sup, sub } => {
            let g = match kind.as_str() {
                "sum" => "∑",
                "prod" => "∏",
                _ => "∫",
            };
            let mut s = g.to_string();
            if let Some(x) = sub {
                s.push_str(&format!("_{{{}}}", to_plain(x, values)));
            }
            if let Some(x) = sup {
                s.push_str(&format!("^{{{}}}", to_plain(x, values)));
            }
            s
        }
        MathNode::Interp { name } => values.get(name).cloned().unwrap_or_else(|| "?".to_string()),
        MathNode::Space(em) => {
            if *em > 0.0 {
                " ".to_string()
            } else {
                String::new()
            }
        }
        MathNode::Grid { env, rows } => {
            let sep = if env == "aligned" { "\n" } else { "; " };
            let body = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|c| to_plain(c, values))
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect::<Vec<_>>()
                .join(sep);
            match env.as_str() {
                "bmatrix" => format!("[{}]", body),
                "pmatrix" => format!("({})", body),
                _ => body,
            }
        }
        MathNode::Delimited { left, right, body } => {
            format!("{}{}{}", left, to_plain(body, values), right)
        }
    }
}

/// Nombres interpolados dentro de una fórmula (en orden de aparición).
pub fn collect_interps(node: &MathNode, out: &mut Vec<String>) {
    match node {
        MathNode::Interp { name } => {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
        MathNode::Row(v) => {
            for n in v {
                collect_interps(n, out);
            }
        }
        MathNode::Frac(a, b) => {
            collect_interps(a, out);
            collect_interps(b, out);
        }
        MathNode::Sqrt(x) => collect_interps(x, out),
        MathNode::Script { base, sup, sub } => {
            collect_interps(base, out);
            if let Some(x) = sup {
                collect_interps(x, out);
            }
            if let Some(x) = sub {
                collect_interps(x, out);
            }
        }
        MathNode::Grid { rows, .. } => {
            for row in rows {
                for cell in row {
                    collect_interps(cell, out);
                }
            }
        }
        MathNode::Delimited { body, .. } => collect_interps(body, out),
        MathNode::BigOp { sup, sub, .. } => {
            if let Some(x) = sup {
                collect_interps(x, out);
            }
            if let Some(x) = sub {
                collect_interps(x, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod grid_tests {
    use super::*;
    #[test]
    fn aligned_y_matrices_parse_celdas_rectangulares() {
        let m = parse(r"\begin{bmatrix}1 & 2 \\ 3 & 4\end{bmatrix}").unwrap();
        assert!(
            matches!(m, MathNode::Grid { ref env, ref rows } if env == "bmatrix" && rows.len() == 2 && rows[0].len() == 2)
        );
        let a = parse(r"\begin{aligned}x &= 1 \\ y &= 2\end{aligned}").unwrap();
        assert!(
            matches!(a, MathNode::Grid { ref env, ref rows } if env == "aligned" && rows.len() == 2)
        );
        assert!(parse(r"\begin{pmatrix}1 & 2 \\ 3\end{pmatrix}")
            .unwrap_err()
            .contains("no rectangular"));
        assert!(parse(r"\begin{aligned}x=1\end{aligned}")
            .unwrap_err()
            .contains("dos columnas"));
    }
    #[test]
    fn left_right_exige_delimitadores_emparejados() {
        assert!(matches!(
            parse(r"\left(\frac{a}{b}\right)").unwrap(),
            MathNode::Delimited { .. }
        ));
        assert!(parse(r"\left[ x ").unwrap_err().contains("sin su"));
        assert!(parse(r"\left(x\right]")
            .unwrap_err()
            .contains("incompatibles"));
    }
}
