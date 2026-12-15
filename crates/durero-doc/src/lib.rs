//! `doc` — el modelo del documento `.dur` y su parser.
//!
//! Un `.dur` es marcado ligero (Markdown-ish) con tres construcciones:
//!
//!   # Título / ## Sección        → encabezados (niveles 1..6)
//!   párrafos con {expr}          → interpolación de valores verificados
//!   ~~~aba ... ~~~               → bloque de cálculo (Ábada literal + azúcar)
//!   ~~~assert expr ~~~           → contrato editorial: si es false, NO hay PDF
//!
//! El parser es deliberadamente simple: líneas, fences de tres tildes y
//! spans (línea, columna) para que los diagnósticos D0xxx señalen el .dur.

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub line: u32,
    pub col: u32,
}

#[derive(Clone, Debug)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub span: Span,
}

/// Un párrafo: segmentos alternando texto fijo e interpolaciones `{expr}`.
#[derive(Clone, Debug)]
pub struct Paragraph {
    pub segments: Vec<Segment>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Segment {
    Text(String),
    /// `{nombre}` — referencia a un binding, a una función de Ábada o a una
    /// forma de presentación (`{total:sep=,}` ver §formato).
    Interp { name: String, format: Format, span: Span },
}

/// Línea del `.dur` de cada línea del bloque `~~~aba~~~`: el sintetizador
/// la usa para saber qué línea del documento corresponde a cada línea del
/// módulo Ábada (y remapear los diagnósticos E0xxx al .dur).
#[derive(Clone, Debug)]
pub struct CalcLine {
    pub dur_line: u32,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct Format {
    /// Separador de miles: None = sin separador (1450.00); Some(',') = 1,450.00
    pub thousands: Option<char>,
}

/// Bloque de cálculo `~~~aba~~~`: declaraciones Ábada literales + azúcar
/// de binding (`nombre : Tipo = expr;`).
#[derive(Clone, Debug)]
pub struct CalcBlock {
    pub src: String,
    pub span: Span,
    /// Una entrada por línea del fuente, con su línea real en el `.dur`.
    pub lines: Vec<CalcLine>,
}

/// `~~~assert expr~~~`: contrato editorial. `static_contract` pide además
/// la forma estática (property de Ábada) cuando el rango lo permita.
#[derive(Clone, Debug)]
pub struct AssertBlock {
    pub expr: String,
    pub static_contract: bool,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Block {
    Heading(Heading),
    Paragraph(Paragraph),
    Calc(CalcBlock),
    Assert(AssertBlock),
}

#[derive(Clone, Debug)]
pub struct Document {
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug)]
pub struct ParseError {
    pub msg: String,
    pub span: Span,
}

impl ParseError {
    fn new(msg: impl Into<String>, line: u32, col: u32) -> Self {
        ParseError { msg: msg.into(), span: Span { line, col } }
    }
}

/// Parseo del `.dur`. Las líneas que no son fence ni encabezado se agrupan
/// en párrafos (líneas en blanco separan párrafos).
pub fn parse(src: &str) -> Result<Document, ParseError> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut para: Vec<(String, u32)> = Vec::new();
    let mut i = 0usize;
    let lines: Vec<&str> = src.lines().collect();

    let flush = |para: &mut Vec<(String, u32)>, blocks: &mut Vec<Block>| -> Result<(), ParseError> {
        if para.is_empty() {
            return Ok(());
        }
        let chunks: Vec<(String, u32)> = para.clone();
        para.clear();
        blocks.push(Block::Paragraph(parse_paragraph(&chunks)?));
        Ok(())
    };

    while i < lines.len() {
        let raw = lines[i];
        let line_no = (i + 1) as u32;
        let trimmed = raw.trim_start();

        // fence de bloque de cálculo o de contrato
        if trimmed.starts_with("~~~") {
            flush(&mut para, &mut blocks)?;
            let info = trimmed[3..].trim().to_string();
            let start_line = line_no;
            let mut body: Vec<&str> = Vec::new();
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                if lines[i].trim() == "~~~" {
                    closed = true;
                    break;
                }
                body.push(lines[i]);
                i += 1;
            }
            if !closed {
                return Err(ParseError::new(
                    "bloque `~~~` sin cerrar (falta la línea `~~~` final)",
                    start_line,
                    1,
                ));
            }
            i += 1;
            let body_src = body.join("\n");
            match info.as_str() {
                "aba" => {
                    // línea de cada renglón del cuerpo: el fence está en
                    // start_line; el cuerpo empieza en start_line+1.
                    let lines: Vec<CalcLine> = body
                        .iter()
                        .enumerate()
                        .map(|(k, t)| CalcLine {
                            dur_line: start_line + 1 + k as u32,
                            text: t.to_string(),
                        })
                        .collect();
                    blocks.push(Block::Calc(CalcBlock {
                        src: body_src,
                        span: Span { line: start_line, col: 1 },
                        lines,
                    }))
                }
                i if i == "assert" || i.starts_with("assert ") => {
                    let mut static_contract = false;
                    // la condición puede venir en la línea del fence
                    // (`~~~assert total == 1450.00`) o en el cuerpo.
                    let inline = if i.starts_with("assert ") { i[7..].trim() } else { "" };
                    let mut expr = if body_src.trim().is_empty() {
                        inline.to_string()
                    } else if inline.is_empty() {
                        body_src.trim().to_string()
                    } else {
                        format!("{} {}", inline, body_src.trim())
                    };
                    // forma estática opcional: `~~~assert estatico ... ~~~`
                    if let Some(rest) = expr.strip_prefix("estatico ") {
                        static_contract = true;
                        expr = rest.trim().to_string();
                    }
                    if expr.is_empty() {
                        return Err(ParseError::new(
                            "bloque `~~~assert` vacío: escribe la condición a exigir",
                            start_line + 1,
                            1,
                        ));
                    }
                    blocks.push(Block::Assert(AssertBlock {
                        expr,
                        static_contract,
                        span: Span { line: start_line, col: 1 },
                    }));
                }
                other => {
                    return Err(ParseError::new(
                        format!(
                            "bloque desconocido `~~~{}` (los bloques válidos son `aba` y `assert`)",
                            other
                        ),
                        start_line,
                        1,
                    ));
                }
            }
            continue;
        }

        // encabezados
        if trimmed.starts_with('#') {
            flush(&mut para, &mut blocks)?;
            let hashes = trimmed.chars().take_while(|c| *c == '#').count();
            if hashes > 6 {
                return Err(ParseError::new("encabezado con más de 6 niveles", line_no, 1));
            }
            let text = trimmed[hashes..].trim().to_string();
            if text.is_empty() {
                return Err(ParseError::new("encabezado sin texto", line_no, 1));
            }
            blocks.push(Block::Heading(Heading {
                level: hashes as u8,
                text,
                span: Span { line: line_no, col: 1 },
            }));
            i += 1;
            continue;
        }

        // línea en blanco → cierre de párrafo
        if trimmed.is_empty() {
            flush(&mut para, &mut blocks)?;
            i += 1;
            continue;
        }

        para.push((trimmed.to_string(), line_no));
        i += 1;
    }
    flush(&mut para, &mut blocks)?;
    Ok(Document { blocks })
}

/// Un párrafo: texto con `{expr}`. Se respetan `{{` y `}}` como llaves
/// literales (escape mínimo). Los espacios internos de `{ total }` se toman.
/// `chunks` son los renglones del fuente con su línea: cada interpolación
/// hereda la línea del renglón donde aparece su `{`.
fn parse_paragraph(chunks: &[(String, u32)]) -> Result<Paragraph, ParseError> {
    // se recorre renglón a renglón uniendo con un espacio, igual que antes,
    // pero sabiendo en qué línea está cada carácter.
    let mut text = String::new();
    let mut char_line: Vec<u32> = Vec::new();
    for (idx, (chunk, line)) in chunks.iter().enumerate() {
        if idx > 0 {
            text.push(' ');
            char_line.push(*line);
        }
        for c in chunk.chars() {
            text.push(c);
            char_line.push(*line);
        }
    }
    let line0 = chunks.first().map(|c| c.1).unwrap_or(1);
    let mut segments: Vec<Segment> = Vec::new();
    let mut cur = String::new();
    let mut col = 1u32;
    let chars: Vec<char> = text.chars().collect();
    let mut k = 0usize;
    while k < chars.len() {
        match chars[k] {
            '{' if k + 1 < chars.len() && chars[k + 1] == '{' => {
                cur.push('{');
                k += 2;
                col += 2;
            }
            '}' if k + 1 < chars.len() && chars[k + 1] == '}' => {
                cur.push('}');
                k += 2;
                col += 2;
            }
            '{' => {
                // cierre
                let mut j = k + 1;
                let mut inner = String::new();
                let mut depth = 1;
                while j < chars.len() && depth > 0 {
                    match chars[j] {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    if depth > 0 {
                        inner.push(chars[j]);
                    }
                    j += 1;
                }
                let seg_line = char_line.get(k).copied().unwrap_or(line0);
                if depth != 0 {
                    return Err(ParseError::new(
                        "interpolación `{` sin cerrar en el párrafo",
                        seg_line,
                        col,
                    ));
                }
                if !cur.is_empty() {
                    segments.push(Segment::Text(std::mem::take(&mut cur)));
                }
                let (name, format) = parse_interp(inner.trim(), seg_line, col)?;
                segments.push(Segment::Interp { name, format, span: Span { line: seg_line, col } });
                k = j;
                col += 1; // aproximación: columna del `{`
            }
            c => {
                cur.push(c);
                k += 1;
                col += 1;
            }
        }
    }
    if !cur.is_empty() {
        segments.push(Segment::Text(cur));
    }
    let span = Span { line: line0, col: 1 };
    Ok(Paragraph { segments, span })
}

/// `nombre` o `nombre:sep=,` — el formato de presentación es decisión de
/// render: el valor ES el calculado; solo cambia cómo se escribe.
fn parse_interp(inner: &str, line: u32, col: u32) -> Result<(String, Format), ParseError> {
    if inner.is_empty() {
        return Err(ParseError::new("interpolación `{}` vacía", line, col));
    }
    let mut parts = inner.splitn(2, ':');
    let name = parts.next().unwrap_or("").trim().to_string();
    let mut format = Format::default();
    if let Some(rest) = parts.next() {
        let rest = rest.trim();
        // opción única por ahora: `sep=X` donde X es UN carácter cualquiera
        // (el propio separador puede ser `,`, `.`, ` ` …): se toma el resto
        // tal cual, sin partir por comas.
        if let Some(v) = rest.strip_prefix("sep=") {
            let mut cs = v.chars();
            match (cs.next(), cs.next()) {
                (Some(c), None) => format.thousands = Some(c),
                _ => {
                    return Err(ParseError::new(
                        format!("formato `sep=` inválido en `{{{}}}`: usa un solo carácter (p. ej. `sep=,`)", inner),
                        line,
                        col,
                    ))
                }
            }
        } else {
            return Err(ParseError::new(
                format!("formato desconocido `{}` en `{{{}}}` (soportado: `sep=,`)", rest, inner),
                line,
                col,
            ));
        }
    }
    if !name.chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false) {
        return Err(ParseError::new(
            format!("interpolación inválida `{{{}}}`: se esperaba un identificador", inner),
            line,
            col,
        ));
    }
    Ok((name, format))
}

/// Presentación decimal con separador de miles opcional.
/// Nunca altera el valor: solo inserta separadores en la parte entera.
pub fn present(raw: &str, format: &Format) -> String {
    let neg = raw.starts_with('-');
    let body = raw.trim_start_matches('-');
    let (int_part, rest) = match body.find('.') {
        Some(p) => (&body[..p], &body[p..]),
        None => (body, ""),
    };
    // los literales de Ábada pueden traer `Ok(...)` — no los tocamos
    if !int_part.chars().all(|c| c.is_ascii_digit()) {
        return raw.to_string();
    }
    let formatted_int = match format.thousands {
        None => int_part.to_string(),
        Some(sep) => {
            let mut out = String::new();
            let chars: Vec<char> = int_part.chars().collect();
            for (idx, c) in chars.iter().enumerate() {
                if idx > 0 && (chars.len() - idx) % 3 == 0 {
                    out.push(sep);
                }
                out.push(*c);
            }
            out
        }
    };
    format!("{}{}{}", if neg { "-" } else { "" }, formatted_int, rest)
}
