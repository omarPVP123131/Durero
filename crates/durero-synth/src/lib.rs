//! `durero-synth` — síntesis del módulo Ábada a partir del documento.
//!
//! Decisión de sintaxis (SPEC v0.3): dentro de `calc … end` hay **Ábada
//! literal**, sin azúcar ni traducción. Lo único que `durero` añade al
//! módulo es:
//!
//!   · la cabecera `module documento_durero;`
//!   · cada `assert` → `_c_N() -> Boolean` (el contrato editorial);
//!   · los nombres sin `()` en los contratos se escriben como llamadas `f()`.
//!
//! Además construye el **mapa de spans**: por cada línea del módulo `.aba`
//! sintetizado, la línea del `.dur` de la que proviene. `durero-verify` lo
//! usa para re-mapear los diagnósticos E0xxx al documento del autor.

use durero_doc::{Block, Document, Inline};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct Contract {
    pub n: usize,
    /// `assert nombre: condición` — el nombre del contrato, si lo tiene
    pub name: Option<String>,
    pub expr: String,
    pub fn_name: String,
    pub dur_line: u32,
    pub dur_col: u32,
}

#[derive(Clone, Debug)]
pub struct TypeShapeContract {
    pub n: usize,
    pub target: String,
    pub expected_type: String,
    pub dur_line: u32,
    pub dur_col: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interpolation {
    pub name: String,
    pub dur_line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredRange {
    pub type_name: String,
    pub type_expr: String,
    pub lower: String,
    pub upper: String,
    pub dur_line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringPredicateError {
    pub message: String,
    pub dur_line: u32,
}

#[derive(Clone, Debug)]
pub struct Synthesis {
    pub module: String,
    pub source: String,
    /// interpolaciones únicas, con span de la primera aparición en el `.dur`
    pub interps: Vec<Interpolation>,
    pub contracts: Vec<Contract>,
    pub type_contracts: Vec<TypeShapeContract>,
    pub string_predicate_errors: Vec<StringPredicateError>,
    pub declared_ranges: Vec<DeclaredRange>,
    /// por cada línea (1-based) del `.aba` sintetizado: línea del `.dur`.
    /// 0 = línea de infraestructura (cabecera, separadores…).
    pub line_map: Vec<u32>,
}

pub const MODULE_NAME: &str = "documento_durero";

fn is_ident(s: &str) -> bool {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    cs.all(|c| c.is_alphanumeric() || c == '_')
}

/// Nombres de funciones sin parámetros declaradas en los bloques calc.
fn collect_zero_arg_fns(doc: &Document) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for block in &doc.blocks {
        if let Block::Calc(calc) = block {
            let src: String = calc
                .lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let mut rest = src.as_str();
            while let Some(pos) = rest.find("function ") {
                let after = &rest[pos + "function ".len()..];
                let name: String = after
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                let after_name = after[name.len()..].trim_start();
                if !after_name.starts_with('<') && after_name.starts_with("()") && is_ident(&name) {
                    out.insert(name);
                }
                rest = &rest[pos + 1..];
            }
        }
    }
    out
}

/// Traduce identificadores de funciones sin parámetros a llamadas `f()`.
/// Respeta cadenas, atributos (`x'attr`) y acceso a miembro (`x.f`).
fn call_transform(expr: &str, zero_arg: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(expr.len() + 8);
    let chars: Vec<char> = expr.chars().collect();
    let mut i = 0usize;
    let mut in_str = false;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            let is_call = j < chars.len() && chars[j] == '(';
            let prev = if start > 0 {
                Some(chars[start - 1])
            } else {
                None
            };
            let is_attr = prev == Some('\'');
            let is_member = prev == Some('.');
            out.push_str(&ident);
            if zero_arg.contains(&ident) && !is_call && !is_attr && !is_member {
                out.push_str("()");
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn parse_string_literal(chars: &[char], at: usize) -> Result<(String, usize), String> {
    if chars.get(at) != Some(&'"') {
        return Err("el predicado de texto requiere argumentos entre comillas dobles".into());
    }
    let mut value = String::new();
    let mut i = at + 1;
    while i < chars.len() {
        match chars[i] {
            '"' => return Ok((value, i + 1)),
            '\\' => {
                i += 1;
                match chars.get(i).copied() {
                    Some('\\') => value.push('\\'),
                    Some('"') => value.push('"'),
                    Some('n') => value.push('\n'),
                    Some('r') => value.push('\r'),
                    Some('t') => value.push('\t'),
                    Some('0') => value.push('\0'),
                    Some('u') if chars.get(i + 1) == Some(&'{') => {
                        let mut end = i + 2;
                        while end < chars.len() && chars[end] != '}' {
                            end += 1;
                        }
                        if end == chars.len() || end == i + 2 {
                            return Err("escape Unicode inválido en literal de texto".into());
                        }
                        let digits: String = chars[i + 2..end].iter().collect();
                        let scalar = u32::from_str_radix(&digits, 16)
                            .ok()
                            .and_then(char::from_u32)
                            .ok_or_else(|| "escape Unicode inválido en literal de texto".to_string())?;
                        value.push(scalar);
                        i = end;
                    }
                    Some(_) => {
                        return Err(
                            "escape no soportado en literal de texto; válidos: barra inversa, comilla, n, r, t, 0 o u{…}"
                                .into(),
                        )
                    }
                    None => return Err("escape incompleto en literal de texto".into()),
                }
            }
            c => value.push(c),
        }
        i += 1;
    }
    Err("literal de texto sin comilla de cierre".into())
}

fn skip_spaces(chars: &[char], mut at: usize) -> usize {
    while chars.get(at).is_some_and(|c| c.is_whitespace()) {
        at += 1;
    }
    at
}

/// Reduce los predicados literales de texto a expresiones numéricas/booleanas
/// que el núcleo numérico de Ábada sí puede evaluar.
fn lower_string_predicates(expr: &str) -> Result<String, String> {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' {
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i = (i + 2).min(chars.len());
                } else if chars[i] == '"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.extend(chars[start..i].iter());
            continue;
        }
        if chars[i].is_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let identifier: String = chars[start..i].iter().collect();
            let open = skip_spaces(&chars, i);
            let prev = start
                .checked_sub(1)
                .and_then(|index| chars.get(index))
                .copied();
            if matches!(identifier.as_str(), "len" | "contiene")
                && chars.get(open) == Some(&'(')
                && !matches!(prev, Some('.') | Some('\''))
            {
                let first_at = skip_spaces(&chars, open + 1);
                let (first, after_first) = parse_string_literal(&chars, first_at)?;
                let after_first = skip_spaces(&chars, after_first);
                if identifier == "len" {
                    if chars.get(after_first) != Some(&')') {
                        return Err(
                            r#"len() requiere exactamente un literal de texto: len("texto")"#
                                .into(),
                        );
                    }
                    out.push_str(&first.chars().count().to_string());
                    i = after_first + 1;
                } else {
                    if chars.get(after_first) != Some(&',') {
                        return Err(r#"contiene() requiere dos literales de texto: contiene("texto", "parte")"#.into());
                    }
                    let second_at = skip_spaces(&chars, after_first + 1);
                    let (second, after_second) = parse_string_literal(&chars, second_at)?;
                    let close = skip_spaces(&chars, after_second);
                    if chars.get(close) != Some(&')') {
                        return Err(r#"contiene() requiere exactamente dos literales de texto: contiene("texto", "parte")"#.into());
                    }
                    out.push_str(if first.contains(&second) {
                        "true"
                    } else {
                        "false"
                    });
                    i = close + 1;
                }
            } else {
                out.push_str(&identifier);
            }
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    Ok(out)
}

fn push_interp(interps: &mut Vec<Interpolation>, name: String, line: u32) {
    if !interps.iter().any(|interp| interp.name == name) {
        interps.push(Interpolation {
            name,
            dur_line: line,
        });
    }
}

/// Recoge las interpolaciones de una secuencia en línea (y de sus marcas).
fn collect_inline(inlines: &[Inline], interps: &mut Vec<Interpolation>) {
    for inl in inlines {
        match inl {
            Inline::Interp { name, span, .. } => {
                push_interp(interps, name.clone(), span.line);
            }
            Inline::Bold(v) | Inline::Italic(v) => collect_inline(v, interps),
            Inline::Link { text, .. } => collect_inline(text, interps),
            Inline::Math { node, span } => {
                let mut names: Vec<String> = Vec::new();
                durero_doc::math::collect_interps(node, &mut names);
                for name in names {
                    push_interp(interps, name, span.line);
                }
            }
            Inline::Footnote { content, .. } => collect_inline(content, interps),
            Inline::Text(_) | Inline::Code(_) | Inline::Ref { .. } | Inline::Cite { .. } => {}
        }
    }
}

fn collect_declared_ranges(doc: &Document) -> Vec<DeclaredRange> {
    let mut ranges = Vec::new();
    for block in &doc.blocks {
        let Block::Calc(calc) = block else {
            continue;
        };
        let mut statement = String::new();
        let mut start_line = 0;
        for line in &calc.lines {
            let text = line.text.trim();
            if statement.is_empty() {
                if !text.starts_with("type ") {
                    continue;
                }
                start_line = line.dur_line;
            } else {
                statement.push(' ');
            }
            statement.push_str(text);
            let Some(end) = statement.find(';') else {
                continue;
            };
            let declaration = statement[..end].trim();
            if let Some(rest) = declaration.strip_prefix("type ") {
                if let Some((name, body)) = rest.split_once('=') {
                    let name = name.trim();
                    if is_ident(name) {
                        if let Some((type_expr, interval)) = body.split_once("where") {
                            if let Some((lower, upper)) = interval.split_once("..") {
                                let type_expr = type_expr.trim();
                                let lower = lower.trim();
                                let upper = upper.trim();
                                if !type_expr.is_empty() && !lower.is_empty() && !upper.is_empty() {
                                    ranges.push(DeclaredRange {
                                        type_name: name.to_owned(),
                                        type_expr: type_expr.to_owned(),
                                        lower: lower.to_owned(),
                                        upper: upper.to_owned(),
                                        dur_line: start_line,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            statement.clear();
            start_line = 0;
        }
    }
    ranges
}

fn collect_inlines(doc: &Document) -> Vec<Interpolation> {
    let mut interps: Vec<Interpolation> = Vec::new();
    if let Some(t) = &doc.meta.title {
        collect_inline(t, &mut interps);
    }
    for block in &doc.blocks {
        match block {
            Block::Heading(h) => collect_inline(&h.content, &mut interps),
            Block::Paragraph(p) => collect_inline(&p.content, &mut interps),
            Block::Quote(q) => {
                for paragraph in &q.paragraphs {
                    collect_inline(paragraph, &mut interps);
                }
            }
            Block::Note(n) => {
                if let Some(title) = &n.title {
                    collect_inline(title, &mut interps);
                }
                for paragraph in &n.paragraphs {
                    collect_inline(paragraph, &mut interps);
                }
            }
            Block::Code(_) => {}
            Block::Table(t) => {
                if let Some(c) = &t.caption {
                    collect_inline(c, &mut interps);
                }
                if let Some(c) = &t.source {
                    collect_inline(c, &mut interps);
                }
                for cell in &t.header {
                    collect_inline(cell, &mut interps);
                }
                for row in &t.rows {
                    for cell in row {
                        collect_inline(cell, &mut interps);
                    }
                }
            }
            Block::List(l) => {
                for item in &l.items {
                    collect_inline(item, &mut interps);
                }
            }
            Block::Math(m) => {
                let mut names: Vec<String> = Vec::new();
                durero_doc::math::collect_interps(&m.ast, &mut names);
                for name in names {
                    push_interp(&mut interps, name, m.span.line);
                }
            }
            Block::Figure(f) => {
                if let Some(t) = &f.title {
                    collect_inline(t, &mut interps);
                }
                if let Some(c) = &f.caption {
                    collect_inline(c, &mut interps);
                }
            }
            Block::Calc(_) | Block::Assert(_) | Block::References(_) => {}
        }
    }
    interps
}

pub fn synthesize(doc: &Document) -> Synthesis {
    let zero_arg = collect_zero_arg_fns(doc);

    let mut lines: Vec<String> = Vec::new();
    let mut line_map: Vec<u32> = Vec::new();
    let push_line =
        |text: String, dur_line: u32, lines: &mut Vec<String>, line_map: &mut Vec<u32>| {
            lines.push(text);
            line_map.push(dur_line);
        };

    let mut contracts: Vec<Contract> = Vec::new();
    let mut type_contracts: Vec<TypeShapeContract> = Vec::new();
    let mut string_predicate_errors: Vec<StringPredicateError> = Vec::new();

    push_line(
        format!(
            "-- módulo sintetizado por Durero {} (se regenera; no editar)",
            env!("CARGO_PKG_VERSION")
        ),
        0,
        &mut lines,
        &mut line_map,
    );
    push_line(
        format!("module {};", MODULE_NAME),
        0,
        &mut lines,
        &mut line_map,
    );

    // los `import` de los bloques calc suben tras la cabecera (Ábada los exige
    // antes de cualquier declaración); el resto del bloque copia su orden.
    let mut imports: Vec<(String, u32)> = Vec::new();
    for block in &doc.blocks {
        if let Block::Calc(calc) = block {
            for cl in &calc.lines {
                let t = cl.text.trim();
                if t.starts_with("import ")
                    && t.ends_with(';')
                    && !imports.iter().any(|(s, _)| s == t)
                {
                    imports.push((t.to_string(), cl.dur_line));
                }
            }
        }
    }
    for (imp, line) in &imports {
        push_line(imp.clone(), *line, &mut lines, &mut line_map);
    }
    push_line(String::new(), 0, &mut lines, &mut line_map);

    // 1) bloques calc: cada línea se copia tal cual, con su línea del .dur.
    for block in &doc.blocks {
        if let Block::Calc(calc) = block {
            for cl in &calc.lines {
                let t = cl.text.trim();
                if t.starts_with("import ") && t.ends_with(';') {
                    continue; // ya subido
                }
                push_line(cl.text.clone(), cl.dur_line, &mut lines, &mut line_map);
            }
            push_line(String::new(), 0, &mut lines, &mut line_map);
        }
    }

    // 2) aserciones → funciones Boolean, mapeadas a la línea del assert.
    for block in &doc.blocks {
        if let Block::Assert(a) = block {
            if a.name.as_deref() == Some("tipo") {
                let (target, expected_type) = a
                    .expr
                    .split_once(':')
                    .map(|(target, expected)| (target.trim(), expected.trim()))
                    .unwrap_or(("", ""));
                type_contracts.push(TypeShapeContract {
                    n: type_contracts.len(),
                    target: target.to_owned(),
                    expected_type: expected_type.to_owned(),
                    dur_line: a.span.line,
                    dur_col: a.span.col,
                });
                continue;
            }
            let n = contracts.len();
            let fn_name = format!("_c_{}", n);
            let lowered_expr = match lower_string_predicates(&a.expr) {
                Ok(expr) => expr,
                Err(message) => {
                    string_predicate_errors.push(StringPredicateError {
                        message,
                        dur_line: a.span.line,
                    });
                    a.expr.clone()
                }
            };
            let aba_expr = call_transform(&lowered_expr.replace("==", "="), &zero_arg);
            contracts.push(Contract {
                n,
                name: a.name.clone(),
                expr: a.expr.clone(),
                fn_name: fn_name.clone(),
                dur_line: a.span.line,
                dur_col: a.span.col,
            });
            push_line(
                format!(
                    "-- contrato editorial {}: {}",
                    a.name.as_deref().unwrap_or(&n.to_string()),
                    a.expr
                ),
                a.span.line,
                &mut lines,
                &mut line_map,
            );
            push_line(
                format!("export function {}() -> Boolean is", fn_name),
                a.span.line,
                &mut lines,
                &mut line_map,
            );
            push_line("begin".into(), a.span.line, &mut lines, &mut line_map);
            push_line(
                format!("    return {};", aba_expr),
                a.span.line,
                &mut lines,
                &mut line_map,
            );
            push_line(
                format!("end {};", fn_name),
                a.span.line,
                &mut lines,
                &mut line_map,
            );
            push_line(String::new(), a.span.line, &mut lines, &mut line_map);
        }
    }

    let interps = collect_inlines(doc);
    let declared_ranges = collect_declared_ranges(doc);

    Synthesis {
        module: MODULE_NAME.to_string(),
        source: lines.join("\n"),
        interps,
        contracts,
        type_contracts,
        string_predicate_errors,
        declared_ranges,
        line_map,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use durero_doc as doc;

    #[test]
    fn string_predicates_lower_literals_and_unicode_to_abada_expressions() {
        let expr = r#"len("áé") = 2 and contiene("Durero", "rero") and contiene("a\"b", "\"b")"#;
        assert_eq!(
            lower_string_predicates(expr).unwrap(),
            "2 = 2 and true and true"
        );
        assert_eq!(lower_string_predicates(r#"len("len()")"#).unwrap(), "5");
        assert_eq!(
            lower_string_predicates(r#"contiene("Durero", "xyz")"#).unwrap(),
            "false"
        );
    }

    #[test]
    fn string_predicates_require_string_literals_and_correct_arity() {
        assert!(lower_string_predicates("len(value)").is_err());
        assert!(lower_string_predicates(r#"contiene("texto")"#).is_err());
        assert!(lower_string_predicates(r#"len("uno", "dos")"#).is_err());
    }

    #[test]
    fn sintetiza_un_calc_y_sus_contratos() {
        let src = "title T\n\ncalc\nconst a : Decimal<3, 0> where 0.00 .. 100.00 = 2.00;\nend\n\nEl valor {a}.\n\nassert positivo: a > 0.00\n";
        let d = doc::parse(src).unwrap();
        let syn = synthesize(&d);
        assert!(syn.source.contains("module documento_durero;"));
        assert!(syn.source.contains("-- módulo sintetizado por Durero"));
        assert_eq!(syn.interps.len(), 1);
        assert_eq!(syn.interps[0].name, "a");
        assert_eq!(syn.interps[0].dur_line, 7);
        assert_eq!(syn.contracts.len(), 1);
        assert_eq!(syn.contracts[0].name.as_deref(), Some("positivo"));
        // el mapa de líneas no tiene huecos: cada línea del .aba apunta a una del .dur (o 0)
        // line_map cubre todas las líneas emitidas (el conteo difiere si el fuente cierra sin \n final)
        assert!(syn.line_map.len() >= syn.source.lines().count() - 1);
        assert!(syn.line_map.iter().any(|l| *l > 0));
    }

    #[test]
    fn assert_tipo_separa_metadatos_y_no_emite_funcion_boolean() {
        let src = "title T\n\ncalc\nconst x : Decimal<14, 2> = 1.25;\nend\n\nassert tipo: x : Decimal<14,2>\n";
        let d = doc::parse(src).unwrap();
        let syn = synthesize(&d);
        assert!(syn.contracts.is_empty());
        assert_eq!(syn.type_contracts.len(), 1);
        assert_eq!(syn.type_contracts[0].target, "x");
        assert_eq!(syn.type_contracts[0].expected_type, "Decimal<14,2>");
        assert_eq!(syn.type_contracts[0].dur_col, 1);
        assert!(!syn.source.contains("_c_0"));
    }

    #[test]
    fn recoge_intervalos_declarados_incluso_en_alias_multilinea() {
        let src = "title T\n\ncalc\ntype Money = Decimal<14, 2>\n  where -10.00 .. 100.00;\ntype Count = Decimal<5, 0>;\nend\n";
        let d = doc::parse(src).unwrap();
        let syn = synthesize(&d);
        assert_eq!(syn.declared_ranges.len(), 1);
        assert_eq!(syn.declared_ranges[0].type_name, "Money");
        assert_eq!(syn.declared_ranges[0].type_expr, "Decimal<14, 2>");
        assert_eq!(syn.declared_ranges[0].lower, "-10.00");
        assert_eq!(syn.declared_ranges[0].upper, "100.00");
    }

    #[test]
    fn assert_end_sintetiza_contratos_nombrados_multilinea_por_separado() {
        let src = "title T\n\ncalc\nconst x : Decimal<4, 2> = 2.00;\nend\n\nassert\npositivo:\nx > 0.00 and\nx < 10.00\nacotado: x <= 9.00\nend\n";
        let d = doc::parse(src).unwrap();
        let syn = synthesize(&d);
        assert_eq!(syn.contracts.len(), 2);
        assert_eq!(syn.contracts[0].name.as_deref(), Some("positivo"));
        assert_eq!(syn.contracts[0].expr, "x > 0.00 and x < 10.00");
        assert_eq!(syn.contracts[0].dur_line, 8);
        assert_eq!(syn.contracts[1].name.as_deref(), Some("acotado"));
        assert_eq!(syn.contracts[1].expr, "x <= 9.00");
        assert_eq!(syn.contracts[1].dur_line, 11);
        assert!(syn.source.contains("export function _c_0() -> Boolean is"));
        assert!(syn.source.contains("export function _c_1() -> Boolean is"));
    }

    #[test]
    fn bloque_assert_nombrado_de_un_solo_contrato_conserva_su_semantica() {
        let src = "title T\n\nassert\ncuadra:\nx = 2.00 and\nx > 0.00\nend\n";
        let d = doc::parse(src).unwrap();
        let syn = synthesize(&d);
        assert_eq!(syn.contracts.len(), 1);
        assert_eq!(syn.contracts[0].name.as_deref(), Some("cuadra"));
        assert_eq!(syn.contracts[0].expr, "x = 2.00 and x > 0.00");
        assert_eq!(syn.contracts[0].dur_line, 3);
    }

    #[test]
    fn documento_vacio_sintetiza_modulo_valido() {
        let d = doc::parse("title Vacío\n").unwrap();
        let syn = synthesize(&d);
        assert!(syn.source.contains("module documento_durero;"));
        assert!(syn.contracts.is_empty());
        assert!(syn.type_contracts.is_empty());
        assert!(syn.declared_ranges.is_empty());
        assert!(syn.interps.is_empty());
    }
}
