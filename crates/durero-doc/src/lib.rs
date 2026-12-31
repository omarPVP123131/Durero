//! `durero-doc` — el modelo del documento `.dur` y su parser.
//!
//! Un `.dur` es un documento orientado a líneas con tres capas:
//!
//! ```text
//!   prosa     encabezados (section / subsection / subsubsection), párrafos,
//!             listas y tablas; con {valor} y marcas en línea
//!   cálculo   bloques `calc … end`: Ábada literal, sin azúcar
//!   contrato  `assert`: si es falso, el documento no se emite
//! ```
//!
//! Cada línea es exactamente una de: en blanco · comentario (`%` en la
//! columna 1) · directiva (palabra clave en la columna 1) · prosa.
//! La especificación es `docs/SPEC.md` y la gramática formal `grammar.ebnf`.

pub mod math;

use std::collections::BTreeMap;

/// Palabras clave de la capa de documento (lista cerrada, SPEC §1).
pub const KEYWORDS: [&str; 18] = [
    "title",
    "author",
    "date",
    "template",
    "section",
    "subsection",
    "subsubsection",
    "label",
    "calc",
    "assert",
    "math",
    "table",
    "figure",
    "references",
    "quote",
    "note",
    "code",
    "end",
];

/// Plantillas editoriales (SPEC §12): estilo visual, tipografía y reglas de
/// composición. `article` es la de siempre (una columna); las demás son
/// estilos con nombre propio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Template {
    #[default]
    Article,
    /// revista: portada, dos columnas, capitulares, cajas de flotantes
    Magazine,
    /// APA 7ª: Times, doble espacio, sangría francesa en referencias
    Apa,
    /// IEEE: Times 10 pt, dos columnas justificadas, etiquetas «Fig. N.»
    Ieee,
    /// libro: serif, una columna, margen generoso, capitulares
    Book,
    /// presentación: diapositivas panorámicas 16:9
    Slides,
    /// póster científico, tamaño A0
    PosterA0,
    /// póster científico, tamaño A1
    PosterA1,
    /// carta formal
    Letter,
    /// memo interno
    Memo,
}

impl Template {
    pub fn from_name(s: &str) -> Option<Template> {
        Some(match s {
            "article" => Template::Article,
            "magazine" | "revista" => Template::Magazine,
            "apa" => Template::Apa,
            "ieee" => Template::Ieee,
            "book" | "libro" => Template::Book,
            "slides" => Template::Slides,
            "poster" | "poster-a0" => Template::PosterA0,
            "poster-a1" => Template::PosterA1,
            "letter" => Template::Letter,
            "memo" => Template::Memo,
            _ => return None,
        })
    }
    pub fn name(&self) -> &'static str {
        match self {
            Template::Article => "article",
            Template::Magazine => "magazine",
            Template::Apa => "apa",
            Template::Ieee => "ieee",
            Template::Book => "book",
            Template::Slides => "slides",
            Template::PosterA0 => "poster-a0",
            Template::PosterA1 => "poster-a1",
            Template::Letter => "letter",
            Template::Memo => "memo",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Span {
    pub line: u32,
    pub col: u32,
}

/// Un átomo de texto en línea: prosa, marca o interpolación.
#[derive(Clone, Debug)]
pub enum Inline {
    Text(String),
    /// `` `código` `` — literal, nada se interpreta dentro.
    Code(String),
    /// `**negrita**`
    Bold(Vec<Inline>),
    /// `*cursiva*`
    Italic(Vec<Inline>),
    /// `[texto](url)`
    Link {
        text: Vec<Inline>,
        href: String,
    },
    /// `{nombre}` o `{nombre:,}` — se resuelve contra los valores de Ábada.
    Interp {
        name: String,
        thousands: bool,
        span: Span,
    },
    /// `{ref:etiqueta}` — se resuelve al número de la sección etiquetada.
    Ref {
        label: String,
        span: Span,
    },
    /// `$…$` — fórmula en línea (subconjunto TeX).
    Math {
        node: math::MathNode,
        span: Span,
    },
    /// `[^texto]` — nota al pie; se numera sola y se compone al pie de la página.
    Footnote {
        content: Vec<Inline>,
        span: Span,
    },
    /// `[@clave]` o `[@clave, p. 3]` — cita bibliográfica (RFC-0004, SPEC v1.1).
    Cite {
        key: String,
        locator: Option<String>,
        span: Span,
    },
}

/// Información del documento: como mucho una de cada (`title`, `author`, `date`).
#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub title: Option<Vec<Inline>>,
    pub author: Option<Vec<Inline>>,
    pub date: Option<Vec<Inline>>,
}

#[derive(Clone, Debug)]
pub struct Heading {
    /// 1 = `section`, 2 = `subsection`, 3 = `subsubsection`.
    pub level: u8,
    pub content: Vec<Inline>,
    /// `label nombre` justo después: nombre estable para `{ref:nombre}`.
    pub label: Option<String>,
    /// número de sección asignado por `number_document` («3.1»…).
    pub number: Option<String>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheoremKind {
    Theorem,
    Lemma,
    Definition,
}
impl TheoremKind {
    pub fn spanish(self) -> &'static str {
        match self {
            Self::Theorem => "Teorema",
            Self::Lemma => "Lema",
            Self::Definition => "Definición",
        }
    }
    fn index(self) -> usize {
        match self {
            Self::Theorem => 0,
            Self::Lemma => 1,
            Self::Definition => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TheoremMark {
    pub kind: TheoremKind,
    pub label: Option<String>,
    pub number: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Paragraph {
    pub content: Vec<Inline>,
    /// Marcador opcional `[theorem]`, `[lemma]` o `[definition]` al inicio.
    pub theorem: Option<TheoremMark>,
    pub span: Span,
}

/// Una línea del fuente de un bloque `calc`, con su línea real en el `.dur`.
#[derive(Clone, Debug)]
pub struct CalcLine {
    pub dur_line: u32,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct CalcBlock {
    pub lines: Vec<CalcLine>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct AssertBlock {
    /// `assert nombre: condición` — el nombre aparece en el diagnóstico.
    pub name: Option<String>,
    pub expr: String,
    pub span: Span,
}

/// `figure … end` — un flotante con su rótulo y su imagen (SVG).
///
/// ```text
/// figure
/// caption La evolución de la suite
/// source figs/suite-results.png
/// alt Cifra de comprobaciones por versión
/// width 0.7
/// end
/// ```
#[derive(Clone, Debug)]
pub struct FigureBlock {
    /// primera línea `figure Título del flotante` (opcional)
    pub title: Option<Vec<Inline>>,
    pub caption: Option<Vec<Inline>>,
    /// ruta de la imagen, relativa al `.dur` (SVG, o PNG/JPG tal cual)
    pub source: Option<String>,
    pub alt: Option<String>,
    /// factor de ancho (0.25..1.0); 1.0 = ancho de columna
    pub width: f64,
    pub label: Option<String>,
    pub number: Option<String>,
    pub span: Span,
}

/// `math … end` — una ecuación en bloque. Compone, nunca calcula.
#[derive(Clone, Debug)]
pub struct MathBlock {
    pub ast: math::MathNode,
    /// `label nombre` justo después: nombre estable para `{ref:nombre}`.
    pub label: Option<String>,
    /// número asignado por `number_document` (solo si lleva `label`).
    pub number: Option<String>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Right,
    Center,
    Decimal,
}

#[derive(Clone, Debug)]
pub struct TableBlock {
    pub caption: Option<Vec<Inline>>,
    pub source: Option<Vec<Inline>>,
    pub number: Option<String>,
    pub header: Vec<Vec<Inline>>,
    pub align: Vec<Align>,
    pub rows: Vec<Vec<Vec<Inline>>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct ListBlock {
    pub ordered: bool,
    pub items: Vec<Vec<Inline>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct QuoteBlock {
    pub paragraphs: Vec<Vec<Inline>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct NoteBlock {
    pub title: Option<Vec<Inline>>,
    pub paragraphs: Vec<Vec<Inline>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct CodeBlock {
    pub language: Option<String>,
    pub code: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Block {
    Heading(Heading),
    Paragraph(Paragraph),
    Calc(CalcBlock),
    Assert(AssertBlock),
    Math(MathBlock),
    Table(TableBlock),
    Figure(FigureBlock),
    List(ListBlock),
    References(ReferencesBlock),
    Quote(QuoteBlock),
    Note(NoteBlock),
    Code(CodeBlock),
}

/// `references … end` — una referencia por línea: `clave: Autor. Título. Año.`
#[derive(Clone, Debug)]
pub struct ReferencesBlock {
    pub entries: Vec<ReferenceEntry>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct ReferenceEntry {
    pub key: String,
    pub text: String,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub meta: Meta,
    pub template: Template,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug)]
pub struct ParseError {
    pub msg: String,
    pub span: Span,
    /// sugerencia «¿quisiste decir `section`?» (LEN-15), si la hay
    pub hint: Option<String>,
}

impl ParseError {
    fn new(msg: impl Into<String>, line: u32, col: u32) -> Self {
        ParseError {
            msg: msg.into(),
            span: Span { line, col },
            hint: None,
        }
    }
    fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// Distancia de edición (Levenshtein) entre dos cadenas cortas.
fn edit_dist(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Sugerencia para una palabra que parece palabra clave pero no lo es
/// (LEN-15): devuelve la clave más cercana a distancia ≤ 2 cambios.
pub fn suggest_keyword(word: &str) -> Option<String> {
    let low = word.to_ascii_lowercase();
    if low.is_empty() || low.len() > 16 {
        return None;
    }
    let mut best: Option<(usize, &str)> = None;
    for k in KEYWORDS {
        let d = edit_dist(&low, k);
        // d ≤ 1 siempre; d = 2 solo en palabras largas (evita «Cada» → `calc`)
        let threshold = if low.len() >= 6 {
            2
        } else if low.len() >= 3 {
            1
        } else {
            0
        };
        if d <= threshold && best.map(|(bd, _)| d < bd).unwrap_or(true) {
            best = Some((d, k));
        }
    }
    best.map(|(_, k)| k.to_string())
}

/// Avisos de probable errata en palabras clave (LEN-15): una línea que empieza
/// por un token a ≤ 2 ediciones de una palabra clave y no es prosa evidente
/// (p. ej. `seccion Cálculo`, `templelate article`). No cambia el parseo:
/// solo avisa. Devuelve `(línea, palabra, sugerencia)`.
pub fn keyword_warnings(src: &str) -> Vec<(u32, String, String)> {
    let mut out: Vec<(u32, String, String)> = Vec::new();
    let mut in_block = false;
    for (idx, raw) in src.lines().enumerate() {
        let line_no = idx as u32 + 1;
        let t = raw.trim_end();
        if t.is_empty() || t.starts_with('%') {
            continue;
        }
        if in_block {
            if t == "end" {
                in_block = false;
            }
            continue;
        }
        let first = t.split_whitespace().next().unwrap_or("");
        if KEYWORDS.contains(&first) {
            if matches!(
                first,
                "calc" | "math" | "table" | "figure" | "quote" | "note" | "code"
            ) {
                in_block = true;
            }
            continue;
        }
        // no es palabra clave: ¿se parece a una? Solo si el primer token es
        // puramente alfabético y la línea tiene algo más (o la palabra es muy
        // parecida y la línea NO termina en puntuación de prosa)
        let only_alpha = !first.is_empty() && first.chars().all(|c| c.is_alphabetic());
        if !only_alpha {
            continue;
        }
        // si la palabra está exactamente en KEYWORDS en MAYÚSCULAS/mezcla,
        // es prosa por SPEC §1: pero casi siempre es una errata
        let lower = first.to_ascii_lowercase();
        if KEYWORDS.contains(&lower.as_str()) && first != lower {
            out.push((line_no, first.to_string(), lower));
            continue;
        }
        if let Some(sug) = suggest_keyword(first) {
            // no avisar si parece prosa: línea de 1 palabra sola o acabada en . , ; :)
            let ends_sentence =
                t.ends_with('.') || t.ends_with(',') || t.ends_with(';') || t.ends_with(':');
            if !ends_sentence {
                out.push((line_no, first.to_string(), sug));
            }
        }
    }
    out
}

// ============================================================================
// parse — el documento completo
// ============================================================================

/// Parsea un `.dur`. Un error de sintaxis devuelve `ParseError` con la línea.
pub fn parse(src: &str) -> Result<Document, ParseError> {
    let lines: Vec<&str> = src.lines().collect();
    let mut doc = Document::default();
    let mut para: Vec<(String, u32)> = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let raw = lines[i];
        let line_no = i as u32 + 1;

        if raw.trim().is_empty() || raw.starts_with('%') {
            flush_paragraph(&mut para, &mut doc.blocks)?;
            i += 1;
            continue;
        }

        if let Some((kw, rest)) = split_keyword(raw) {
            flush_paragraph(&mut para, &mut doc.blocks)?;
            match kw {
                "title" | "author" | "date" => {
                    set_meta(&mut doc, kw, rest, line_no)?;
                    i += 1;
                }
                "section" | "subsection" | "subsubsection" => {
                    let level = match kw {
                        "section" => 1,
                        "subsection" => 2,
                        _ => 3,
                    };
                    if rest.is_empty() {
                        return Err(ParseError::new(format!("`{kw}` sin texto"), line_no, 1));
                    }
                    doc.blocks.push(Block::Heading(Heading {
                        level,
                        content: parse_inline_simple(rest, line_no)?,
                        label: None,
                        number: None,
                        span: Span {
                            line: line_no,
                            col: 1,
                        },
                    }));
                    i += 1;
                }
                "template" => {
                    match Template::from_name(rest) {
                        Some(t) => doc.template = t,
                        None => {
                            let mut e = ParseError::new(
                                format!(
                                    "plantilla desconocida `{rest}` — las plantillas son: article, magazine, apa, ieee, book"
                                ),
                                line_no,
                                1,
                            );
                            if let Some(sug) = suggest_keyword(rest) {
                                e = e.with_hint(format!("¿quisiste decir `{sug}`?"));
                            }
                            return Err(e);
                        }
                    }
                    i += 1;
                }
                "calc" => {
                    let (block, next) = parse_calc(&lines, i)?;
                    doc.blocks.push(Block::Calc(block));
                    i = next;
                }
                "figure" => {
                    let (block, next) = parse_figure(&lines, i, rest)?;
                    doc.blocks.push(Block::Figure(block));
                    i = next;
                }
                "assert" => {
                    let (blocks, next) = parse_assert(&lines, i, rest)?;
                    doc.blocks.extend(blocks.into_iter().map(Block::Assert));
                    i = next;
                }
                "table" => {
                    let (block, next) = parse_table(&lines, i)?;
                    doc.blocks.push(Block::Table(block));
                    i = next;
                }
                "math" => {
                    let (block, next) = parse_math(&lines, i)?;
                    doc.blocks.push(Block::Math(block));
                    i = next;
                }
                "quote" => {
                    if !rest.is_empty() {
                        return Err(ParseError::new("`quote` no acepta argumentos", line_no, 1));
                    }
                    let (paragraphs, next) = parse_semantic_paragraphs(&lines, i)?;
                    doc.blocks.push(Block::Quote(QuoteBlock {
                        paragraphs,
                        span: Span {
                            line: line_no,
                            col: 1,
                        },
                    }));
                    i = next;
                }
                "note" => {
                    let title = if rest.is_empty() {
                        None
                    } else {
                        Some(parse_inline_simple(rest, line_no)?)
                    };
                    let (paragraphs, next) = parse_semantic_paragraphs(&lines, i)?;
                    doc.blocks.push(Block::Note(NoteBlock {
                        title,
                        paragraphs,
                        span: Span {
                            line: line_no,
                            col: 1,
                        },
                    }));
                    i = next;
                }
                "code" => {
                    let language = if rest.is_empty() {
                        None
                    } else if valid_code_language(rest) {
                        Some(rest.to_string())
                    } else {
                        return Err(ParseError::new(
                            "`code` acepta un identificador de lenguaje ASCII de 1–32 caracteres",
                            line_no,
                            1,
                        ));
                    };
                    let (code, next) = parse_code_block(&lines, i)?;
                    doc.blocks.push(Block::Code(CodeBlock {
                        language,
                        code,
                        span: Span {
                            line: line_no,
                            col: 1,
                        },
                    }));
                    i = next;
                }
                "label" => {
                    if rest.is_empty() {
                        return Err(ParseError::new("`label` sin nombre", line_no, 1));
                    }
                    if !is_label(rest) {
                        return Err(ParseError::new(
                            format!("nombre de etiqueta inválido `{rest}`: se esperaba un identificador (letras, dígitos, `_`, `-`, `:`; p. ej. `eq:compuesto`)"),
                            line_no,
                            1,
                        ));
                    }
                    match doc.blocks.last_mut() {
                        Some(Block::Heading(h)) => {
                            if h.label.is_some() {
                                return Err(ParseError::new(
                                    "el encabezado ya tiene etiqueta",
                                    line_no,
                                    1,
                                ));
                            }
                            h.label = Some(rest.to_string());
                        }
                        Some(Block::Paragraph(p)) if p.theorem.is_some() => {
                            let mark = p.theorem.as_mut().unwrap();
                            if mark.label.is_some() {
                                return Err(ParseError::new(
                                    "el teorema ya tiene etiqueta",
                                    line_no,
                                    1,
                                ));
                            }
                            mark.label = Some(rest.to_string());
                        }
                        Some(Block::Math(m)) => {
                            if m.label.is_some() {
                                return Err(ParseError::new(
                                    "la ecuación ya tiene etiqueta",
                                    line_no,
                                    1,
                                ));
                            }
                            m.label = Some(rest.to_string());
                        }
                        Some(Block::Figure(f)) => {
                            if f.label.is_some() {
                                return Err(ParseError::new(
                                    "la figura ya tiene etiqueta",
                                    line_no,
                                    1,
                                ));
                            }
                            f.label = Some(rest.to_string());
                        }
                        _ => {
                            return Err(ParseError::new(
                                "`label` debe seguir a un encabezado (`section`/`subsection`/`subsubsection`) o a una ecuación (`math`)",
                                line_no,
                                1,
                            ));
                        }
                    }
                    i += 1;
                }
                "references" => {
                    let (block, next) = parse_references(&lines, i)?;
                    doc.blocks.push(Block::References(block));
                    i = next;
                }
                _ => {
                    return Err(ParseError::new(
                        "`end` suelto: no hay bloque abierto que cerrar",
                        line_no,
                        1,
                    ));
                }
            }
            continue;
        }

        if strip_bullet(raw).is_some() {
            flush_paragraph(&mut para, &mut doc.blocks)?;
            let (items, next) = collect_items(&lines, i, strip_bullet)?;
            doc.blocks.push(Block::List(ListBlock {
                ordered: false,
                items,
                span: Span {
                    line: line_no,
                    col: 1,
                },
            }));
            i = next;
            continue;
        }
        if strip_number(raw).is_some() {
            flush_paragraph(&mut para, &mut doc.blocks)?;
            let (items, next) = collect_items(&lines, i, strip_number)?;
            doc.blocks.push(Block::List(ListBlock {
                ordered: true,
                items,
                span: Span {
                    line: line_no,
                    col: 1,
                },
            }));
            i = next;
            continue;
        }

        para.push((raw.trim().to_string(), line_no));
        i += 1;
    }

    flush_paragraph(&mut para, &mut doc.blocks)?;
    Ok(doc)
}

fn valid_code_language(language: &str) -> bool {
    (1..=32).contains(&language.len())
        && language
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'#' | b'.' | b'-'))
}

fn parse_semantic_paragraphs(
    lines: &[&str],
    at: usize,
) -> Result<(Vec<Vec<Inline>>, usize), ParseError> {
    let opening = at as u32 + 1;
    let mut paragraphs = Vec::new();
    let mut current = Vec::<(String, u32)>::new();
    let mut i = at + 1;
    while i < lines.len() {
        let raw = lines[i];
        let line_no = i as u32 + 1;
        if raw == "end" {
            flush_semantic_paragraph(&mut current, &mut paragraphs)?;
            return Ok((paragraphs, i + 1));
        }
        if let Some((keyword, _)) = split_keyword(raw) {
            return Err(ParseError::new(
                format!("directiva `{keyword}` no permitida dentro de este bloque"),
                line_no,
                1,
            ));
        }
        if raw.trim().is_empty() {
            flush_semantic_paragraph(&mut current, &mut paragraphs)?;
        } else {
            current.push((raw.trim().to_string(), line_no));
        }
        i += 1;
    }
    Err(ParseError::new("bloque sin `end` de cierre", opening, 1))
}

fn flush_semantic_paragraph(
    current: &mut Vec<(String, u32)>,
    paragraphs: &mut Vec<Vec<Inline>>,
) -> Result<(), ParseError> {
    if current.is_empty() {
        return Ok(());
    }
    let text = current
        .iter()
        .map(|(line, _)| line.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    paragraphs.push(parse_inline_simple(&text, current[0].1)?);
    current.clear();
    Ok(())
}

fn parse_code_block(lines: &[&str], at: usize) -> Result<(String, usize), ParseError> {
    let opening = at as u32 + 1;
    let mut content = Vec::new();
    for (i, raw) in lines.iter().enumerate().skip(at + 1) {
        if *raw == "end" {
            return Ok((content.join("\n"), i + 1));
        }
        content.push(*raw);
    }
    Err(ParseError::new(
        "bloque `code` sin `end` de cierre",
        opening,
        1,
    ))
}

/// Una palabra clave de directiva: solo en la columna 1 y seguida de espacio o fin.
fn split_keyword(line: &str) -> Option<(&str, &str)> {
    let end = line.find(' ').unwrap_or(line.len());
    let word = &line[..end];
    if KEYWORDS.contains(&word) {
        Some((word, line[end..].trim()))
    } else {
        None
    }
}

fn set_meta(doc: &mut Document, kw: &str, rest: &str, line_no: u32) -> Result<(), ParseError> {
    if rest.is_empty() {
        return Err(ParseError::new(format!("`{kw}` sin texto"), line_no, 1));
    }
    let content = parse_inline_simple(rest, line_no)?;
    let slot = match kw {
        "title" => &mut doc.meta.title,
        "author" => &mut doc.meta.author,
        _ => &mut doc.meta.date,
    };
    if slot.is_some() {
        return Err(ParseError::new(
            format!("`{kw}` aparece más de una vez"),
            line_no,
            1,
        ));
    }
    *slot = Some(content);
    Ok(())
}

// ============================================================================
// bloques: calc, assert, table, listas
// ============================================================================

/// `calc … end`: cuerpo literal hasta la línea `end` de la columna 1.
fn parse_calc(lines: &[&str], at: usize) -> Result<(CalcBlock, usize), ParseError> {
    let start_line = at as u32 + 1;
    let mut body: Vec<CalcLine> = Vec::new();
    let mut j = at + 1;
    loop {
        if j >= lines.len() {
            return Err(ParseError::new(
                "bloque `calc` sin `end` (falta la línea `end` en la columna 1)",
                start_line,
                1,
            ));
        }
        if lines[j] == "end" {
            return Ok((
                CalcBlock {
                    lines: body,
                    span: Span {
                        line: start_line,
                        col: 1,
                    },
                },
                j + 1,
            ));
        }
        body.push(CalcLine {
            dur_line: j as u32 + 1,
            text: lines[j].to_string(),
        });
        j += 1;
    }
}

/// `math … end`: cuerpo en notación TeX reducida hasta la línea `end`.
fn parse_math(lines: &[&str], at: usize) -> Result<(MathBlock, usize), ParseError> {
    let start_line = at as u32 + 1;
    let mut body: Vec<&str> = Vec::new();
    let mut j = at + 1;
    loop {
        if j >= lines.len() {
            return Err(ParseError::new(
                "bloque `math` sin `end` (falta la línea `end` en la columna 1)",
                start_line,
                1,
            ));
        }
        if lines[j] == "end" {
            break;
        }
        body.push(lines[j].trim());
        j += 1;
    }
    let joined = body.join("\n");
    if joined.trim().is_empty() {
        return Err(ParseError::new("bloque `math` vacío", start_line, 1));
    }
    let ast = math::parse(&joined)
        .map_err(|m| ParseError::new(format!("fórmula inválida: {m}"), start_line, 1))?;
    Ok((
        MathBlock {
            ast,
            label: None,
            number: None,
            span: Span {
                line: start_line,
                col: 1,
            },
        },
        j + 1,
    ))
}

/// `figure … end`: un flotante (título opcional en la misma línea y luego un
/// cuerpo de `clave valor` hasta `end`).
fn parse_figure(lines: &[&str], at: usize, rest: &str) -> Result<(FigureBlock, usize), ParseError> {
    let start_line = at as u32 + 1;
    let mut fig = FigureBlock {
        title: None,
        caption: None,
        source: None,
        alt: None,
        width: 1.0,
        label: None,
        number: None,
        span: Span {
            line: start_line,
            col: 1,
        },
    };
    if !rest.is_empty() {
        fig.title = Some(parse_inline_simple(rest, start_line)?);
    }
    let mut j = at + 1;
    loop {
        if j >= lines.len() {
            return Err(ParseError::new(
                "bloque `figure` sin `end` (falta la línea `end` en la columna 1)",
                start_line,
                1,
            ));
        }
        let raw = lines[j];
        if raw == "end" {
            break;
        }
        let line_no = j as u32 + 1;
        let t = raw.trim();
        if !t.is_empty() {
            let (key, value) = match t.find(' ') {
                Some(p) => (&t[..p], t[p..].trim()),
                None => (t, ""),
            };
            match key {
                "caption" => fig.caption = Some(parse_inline_simple(value, line_no)?),
                "source" => fig.source = Some(value.to_string()),
                "alt" => fig.alt = Some(value.to_string()),
                "width" => {
                    fig.width = value.parse::<f64>().map_err(|_| {
                        ParseError::new(
                            format!("ancho inválido `{value}` en `figure` (usa 0.1 .. 1.0)"),
                            line_no,
                            1,
                        )
                    })?;
                    if !(0.1..=1.0).contains(&fig.width) {
                        return Err(ParseError::new(
                            format!("ancho fuera de rango `{value}` en `figure` (0.1 .. 1.0)"),
                            line_no,
                            1,
                        ));
                    }
                }
                other => {
                    return Err(ParseError::new(
                        format!(
                            "clave desconocida `{other}` en `figure` — las claves son: caption, source, alt, width"
                        ),
                        line_no,
                        1,
                    ))
                }
            }
        }
        j += 1;
    }
    Ok((fig, j + 1))
}

/// `references … end` — bibliografía: una entrada por línea `clave: texto`.
fn parse_references(lines: &[&str], at: usize) -> Result<(ReferencesBlock, usize), ParseError> {
    let start_line = at as u32 + 1;
    let mut entries: Vec<ReferenceEntry> = Vec::new();
    let mut j = at + 1;
    loop {
        if j >= lines.len() {
            return Err(ParseError::new(
                "bloque `references` sin `end` (falta la línea `end` en la columna 1)",
                start_line,
                1,
            ));
        }
        if lines[j] == "end" {
            break;
        }
        let t = lines[j].trim();
        if t.is_empty() || t.starts_with('%') {
            j += 1;
            continue;
        }
        match t.split_once(':') {
            Some((key, text)) => {
                let key = key.trim();
                let text = text.trim();
                if !is_cite_key(key) {
                    return Err(ParseError::new(
                        format!("referencia con clave inválida `{key}`: usa un identificador"),
                        j as u32 + 1,
                        1,
                    ));
                }
                if text.is_empty() {
                    return Err(ParseError::new(
                        format!(
                            "referencia `{key}` sin texto (escribe `{key}: Autor. Título. Año.`)"
                        ),
                        j as u32 + 1,
                        1,
                    ));
                }
                if entries.iter().any(|e| e.key == key) {
                    return Err(ParseError::new(
                        format!("clave de referencia duplicada `{key}`"),
                        j as u32 + 1,
                        1,
                    ));
                }
                entries.push(ReferenceEntry {
                    key: key.to_string(),
                    text: text.to_string(),
                    span: Span {
                        line: j as u32 + 1,
                        col: 1,
                    },
                });
            }
            None => {
                return Err(ParseError::new(
                    format!("línea de `references` sin `clave:` — escribe `clave: Autor. Título. Año.` (leído: `{t}`)"),
                    j as u32 + 1,
                    1,
                ));
            }
        }
        j += 1;
    }
    if entries.is_empty() {
        return Err(ParseError::new(
            "bloque `references` vacío: escribe al menos una referencia `clave: …`",
            start_line,
            1,
        ));
    }
    Ok((
        ReferencesBlock {
            entries,
            span: Span {
                line: start_line,
                col: 1,
            },
        },
        j + 1,
    ))
}

/// `assert [nombre:] condición` — un contrato editorial, con nombre opcional.
///
/// Un bloque sin cabeceras `nombre:` conserva el contrato booleano multilínea
/// original. Si aparecen cabeceras, cada una inicia un contrato nombrado nuevo;
/// las líneas siguientes continúan su expresión hasta la siguiente cabecera.
fn split_assert_header(line: &str) -> Option<(String, String)> {
    let (name, expression) = line.split_once(':')?;
    let name = name.trim();
    is_ident(name).then(|| (name.to_owned(), expression.trim().to_owned()))
}

fn parse_assert(
    lines: &[&str],
    at: usize,
    rest: &str,
) -> Result<(Vec<AssertBlock>, usize), ParseError> {
    let split = |expr: &str| -> (Option<String>, String) {
        if let Some((name, expression)) = split_assert_header(expr) {
            return (Some(name), expression);
        }
        (None, expr.trim().to_string())
    };
    let start_line = at as u32 + 1;
    if !rest.is_empty() {
        let (name, expr) = split(rest);
        return Ok((
            vec![AssertBlock {
                name,
                expr,
                span: Span {
                    line: start_line,
                    col: 1,
                },
            }],
            at + 1,
        ));
    }

    let mut parts: Vec<(u32, String)> = Vec::new();
    let mut j = at + 1;
    loop {
        if j >= lines.len() {
            return Err(ParseError::new(
                "bloque `assert` sin `end` (falta la línea `end` en la columna 1)",
                start_line,
                1,
            ));
        }
        if lines[j] == "end" {
            break;
        }
        let text = lines[j].trim();
        if !text.is_empty() {
            parts.push((j as u32 + 1, text.to_owned()));
        }
        j += 1;
    }
    if parts.is_empty() {
        return Err(ParseError::new(
            "bloque `assert` vacío: escribe la condición a exigir",
            start_line,
            1,
        ));
    }

    let has_headers = parts
        .iter()
        .any(|(_, text)| split_assert_header(text).is_some());
    if !has_headers {
        let joined = parts
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(" ");
        let (name, expr) = split(&joined);
        return Ok((
            vec![AssertBlock {
                name,
                expr,
                span: Span {
                    line: start_line,
                    col: 1,
                },
            }],
            j + 1,
        ));
    }

    if parts
        .first()
        .is_none_or(|(_, text)| split_assert_header(text).is_none())
    {
        return Err(ParseError::new(
            "cada contrato de un bloque `assert` múltiple debe iniciar con `nombre:`",
            parts[0].0,
            1,
        ));
    }

    let mut clauses: Vec<(String, String, u32)> = Vec::new();
    let mut current: Option<(String, u32, Vec<String>)> = None;
    for (line, text) in parts {
        if let Some((name, expression)) = split_assert_header(&text) {
            if let Some((previous_name, header_line, expression_lines)) = current.take() {
                let expression = expression_lines.join(" ");
                if expression.is_empty() {
                    return Err(ParseError::new(
                        format!("el contrato `{}:` está vacío", previous_name),
                        header_line,
                        1,
                    ));
                }
                clauses.push((previous_name, expression, header_line));
            }
            let mut expression_lines = Vec::new();
            if !expression.is_empty() {
                expression_lines.push(expression);
            }
            current = Some((name, line, expression_lines));
        } else if let Some((_, _, expression_lines)) = &mut current {
            expression_lines.push(text);
        }
    }
    if let Some((name, header_line, expression_lines)) = current {
        let expression = expression_lines.join(" ");
        if expression.is_empty() {
            return Err(ParseError::new(
                format!("el contrato `{}:` está vacío", name),
                header_line,
                1,
            ));
        }
        clauses.push((name, expression, header_line));
    }

    let single_clause = clauses.len() == 1;
    let contracts = clauses
        .into_iter()
        .map(|(name, expr, header_line)| AssertBlock {
            name: Some(name),
            expr,
            span: Span {
                // Conserva el span histórico del bloque único; en una lista,
                // cada contrato apunta a su cabecera propia.
                line: if single_clause {
                    start_line
                } else {
                    header_line
                },
                col: 1,
            },
        })
        .collect();
    Ok((contracts, j + 1))
}

/// `table … end`: encabezado, fila de alineación (`:---` / `---:` / `:---:`) y filas.
fn parse_table(lines: &[&str], at: usize) -> Result<(TableBlock, usize), ParseError> {
    let start_line = at as u32 + 1;
    let mut raw_rows: Vec<(u32, &str)> = Vec::new();
    let mut j = at + 1;
    loop {
        if j >= lines.len() {
            return Err(ParseError::new(
                "bloque `table` sin `end` (falta la línea `end` en la columna 1)",
                start_line,
                1,
            ));
        }
        if lines[j] == "end" {
            break;
        }
        if !lines[j].trim().is_empty() {
            raw_rows.push((j as u32 + 1, lines[j]));
        }
        j += 1;
    }
    let mut caption = None;
    let mut source = None;
    while !raw_rows.is_empty() {
        let (line, raw) = raw_rows[0];
        let t = raw.trim();
        if let Some(value) = t.strip_prefix("caption ") {
            if caption.is_some() {
                return Err(ParseError::new("caption duplicado en table", line, 1));
            }
            caption = Some(parse_inline_simple(value.trim(), line)?);
            raw_rows.remove(0);
        } else if let Some(value) = t.strip_prefix("source ") {
            if source.is_some() {
                return Err(ParseError::new("source duplicado en table", line, 1));
            }
            source = Some(parse_inline_simple(value.trim(), line)?);
            raw_rows.remove(0);
        } else {
            break;
        }
    }
    if raw_rows.len() < 2 {
        return Err(ParseError::new(
            "la tabla necesita la fila de encabezado y la de alineación (`:---`)",
            start_line,
            1,
        ));
    }

    let (header_line, header_raw) = raw_rows[0];
    let (rule_line, rule_raw) = raw_rows[1];
    let header_cells = split_cells(header_raw);
    let rule_cells = split_cells(rule_raw);
    if header_cells.len() != rule_cells.len() {
        return Err(ParseError::new(
            "la fila de alineación no tiene tantas columnas como el encabezado",
            rule_line,
            1,
        ));
    }

    let mut align: Vec<Align> = Vec::new();
    for cell in &rule_cells {
        let t = cell.trim();
        let decimal = t.matches('.').count() == 1
            && t.split_once('.')
                .map(|(a, b)| {
                    !a.is_empty()
                        && !b.is_empty()
                        && a.chars().all(|c| c == '-')
                        && b.chars().all(|c| c == '-')
                })
                .unwrap_or(false);
        if decimal {
            align.push(Align::Decimal);
            continue;
        }
        if t.is_empty() || !t.chars().all(|c| c == '-' || c == ':') {
            return Err(ParseError::new(
                format!("fila de alineación inválida `{t}` (usa :---, ---: , :---: o --- . --- para decimales)"),
                rule_line,
                1,
            ));
        }
        align.push(match (t.starts_with(':'), t.ends_with(':')) {
            (true, true) => Align::Center,
            (true, false) => Align::Left,
            (false, true) => Align::Right,
            (false, false) => Align::Left,
        });
    }

    let mut header: Vec<Vec<Inline>> = Vec::new();
    for cell in &header_cells {
        header.push(parse_inline_simple(cell.trim(), header_line)?);
    }

    let mut rows: Vec<Vec<Vec<Inline>>> = Vec::new();
    for (line_no, raw) in &raw_rows[2..] {
        let cells = split_cells(raw);
        if cells.len() != header.len() {
            return Err(ParseError::new(
                format!(
                    "la fila tiene {} celdas y el encabezado {}",
                    cells.len(),
                    header.len()
                ),
                *line_no,
                1,
            ));
        }
        let mut row: Vec<Vec<Inline>> = Vec::new();
        for cell in &cells {
            row.push(parse_inline_simple(cell.trim(), *line_no)?);
        }
        rows.push(row);
    }

    Ok((
        TableBlock {
            caption,
            source,
            number: None,
            header,
            align,
            rows,
            span: Span {
                line: start_line,
                col: 1,
            },
        },
        j + 1,
    ))
}

fn split_cells(line: &str) -> Vec<&str> {
    line.trim().trim_matches('|').split('|').collect()
}

/// `- item` al inicio de la línea.
fn strip_bullet(line: &str) -> Option<&str> {
    line.strip_prefix("- ").map(|s| s.trim())
}

/// `12. item` al inicio de la línea.
fn strip_number(line: &str) -> Option<&str> {
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    line[digits..].strip_prefix(". ").map(|s| s.trim())
}

fn collect_items<'a>(
    lines: &[&'a str],
    at: usize,
    strip: fn(&'a str) -> Option<&'a str>,
) -> Result<(Vec<Vec<Inline>>, usize), ParseError> {
    let mut raw_items: Vec<(String, u32)> = Vec::new();
    let mut j = at;
    while j < lines.len() {
        let line = lines[j];
        match strip(line) {
            Some(content) => {
                raw_items.push((content.to_string(), j as u32 + 1));
                j += 1;
            }
            // una línea indentada (empieza por espacio) continúa el ítem anterior
            None if line.starts_with(' ')
                && !line.trim().is_empty()
                && !raw_items.is_empty()
                && split_keyword(line).is_none() =>
            {
                if let Some((last, _)) = raw_items.last_mut() {
                    last.push(' ');
                    last.push_str(line.trim());
                }
                j += 1;
            }
            None => break,
        }
    }
    let mut items: Vec<Vec<Inline>> = Vec::new();
    for (text, line) in &raw_items {
        items.push(parse_inline_simple(text, *line)?);
    }
    Ok((items, j))
}

// ============================================================================
// citas y bibliografía (RFC-0004, SPEC v1.1)
// ============================================================================

/// Todas las referencias del documento: clave → texto.
pub fn reference_map(doc: &Document) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for b in &doc.blocks {
        if let Block::References(r) = b {
            for e in &r.entries {
                out.insert(e.key.clone(), e.text.clone());
            }
        }
    }
    out
}

/// Saca «(autor, año)» de un texto de referencia: el primer apellido (lo que
/// hay antes de la primera coma o punto) y el último grupo de 4 dígitos.
pub fn author_year(text: &str) -> (String, String) {
    let author = text
        .split([',', '.'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let mut year = String::new();
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        if bytes[i..i + 4].iter().all(|c| c.is_ascii_digit()) {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let after_ok = i + 4 == bytes.len() || !bytes[i + 4].is_ascii_digit();
            if before_ok && after_ok {
                year = bytes[i..i + 4].iter().collect();
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    (author, year)
}

/// Cómo se muestra una cita `[@clave]` según la plantilla:
/// · APA → `(Pérez, 2024)` · IEEE y article → `[n]` (orden de aparición).
pub fn cite_display(
    key: &str,
    locator: &Option<String>,
    template: Template,
    numbering: &Numbering,
    refs: &BTreeMap<String, String>,
) -> String {
    match template {
        Template::Apa => {
            let text = refs.get(key).map(|s| s.as_str()).unwrap_or("");
            let (author, year) = author_year(text);
            let mut inner = format!("{}, {}", author, year);
            if let Some(l) = locator {
                inner.push_str(&format!(", {}", l));
            }
            format!("({})", inner.trim_matches(|c| c == ',' || c == ' '))
        }
        _ => {
            let n = numbering.cite_num.get(key).copied().unwrap_or(0);
            match locator {
                Some(l) => format!("[{}, {}]", n, l),
                None => format!("[{}]", n),
            }
        }
    }
}

/// Texto de la lista de referencias en el orden de la plantilla:
/// · APA → orden alfabético por clave · IEEE/article → orden de cita.
pub fn references_ordered(
    doc: &Document,
    template: Template,
    numbering: &Numbering,
) -> Vec<(String, String, u32)> {
    // (clave, texto, número de cita)
    let refs = reference_map(doc);
    let mut out: Vec<(String, String, u32)> = Vec::new();
    match template {
        Template::Apa => {
            let mut keys: Vec<&String> = refs.keys().collect();
            keys.sort();
            for k in keys {
                out.push((
                    k.clone(),
                    refs[k].clone(),
                    *numbering.cite_num.get(k).unwrap_or(&0),
                ));
            }
        }
        _ => {
            for k in &numbering.cite_order {
                if let Some(t) = refs.get(k) {
                    out.push((
                        k.clone(),
                        t.clone(),
                        *numbering.cite_num.get(k).unwrap_or(&0),
                    ));
                }
            }
            // referencias nunca citadas (al final, en orden de definición)
            for (k, t) in &refs {
                if !numbering.cite_num.contains_key(k) {
                    out.push((k.clone(), t.clone(), 0));
                }
            }
        }
    }
    out
}

// ============================================================================
// párrafos e inline
// ============================================================================

/// Cierra el párrafo en curso: une sus líneas con un espacio y lo parsea.
fn flush_paragraph(
    para: &mut Vec<(String, u32)>,
    blocks: &mut Vec<Block>,
) -> Result<(), ParseError> {
    if para.is_empty() {
        return Ok(());
    }
    let chunks = std::mem::take(para);
    let line0 = chunks[0].1;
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
    let theorem_prefixes = [
        ("[theorem]", TheoremKind::Theorem),
        ("[lemma]", TheoremKind::Lemma),
        ("[definition]", TheoremKind::Definition),
    ];
    let (theorem, skip_chars) = theorem_prefixes
        .iter()
        .find_map(|(prefix, kind)| {
            text.strip_prefix(prefix)
                .filter(|tail| tail.starts_with(char::is_whitespace))
                .map(|_| {
                    (
                        Some(TheoremMark {
                            kind: *kind,
                            label: None,
                            number: None,
                        }),
                        prefix.chars().count() + 1,
                    )
                })
        })
        .unwrap_or((None, 0));
    let chars: Vec<char> = text.chars().skip(skip_chars).collect();
    let lines = &char_line[skip_chars.min(char_line.len())..];
    let content = parse_inline(&chars, lines, line0)?;
    blocks.push(Block::Paragraph(Paragraph {
        content,
        theorem,
        span: Span {
            line: line0,
            col: 1,
        },
    }));
    Ok(())
}

/// Inline de una sola línea (encabezados, celdas, metadatos, ítems).
fn parse_inline_simple(text: &str, line: u32) -> Result<Vec<Inline>, ParseError> {
    let chars: Vec<char> = text.chars().collect();
    parse_inline(&chars, &[], line)
}

/// Recorre un tramo de caracteres y produce átomos: texto, marcas e
/// interpolaciones. `lines` puede venir vacío: todos los átomos heredan
/// `default_line`.
fn parse_inline(
    chars: &[char],
    lines: &[u32],
    default_line: u32,
) -> Result<Vec<Inline>, ParseError> {
    fn flush_text(out: &mut Vec<Inline>, buf: &mut String) {
        if !buf.is_empty() {
            out.push(Inline::Text(std::mem::take(buf)));
        }
    }

    let line_at = |i: usize| lines.get(i).copied().unwrap_or(default_line);
    let mut out: Vec<Inline> = Vec::new();
    let mut buf = String::new();
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];

        // `{{` y `}}` → llaves literales
        if c == '{' && chars.get(i + 1) == Some(&'{') {
            buf.push('{');
            i += 2;
            continue;
        }
        if c == '}' && chars.get(i + 1) == Some(&'}') {
            buf.push('}');
            i += 2;
            continue;
        }

        // `{nombre}` / `{nombre:,}`
        if c == '{' {
            let line = line_at(i);
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '}' {
                j += 1;
            }
            if j >= chars.len() {
                return Err(ParseError::new("interpolación `{` sin cerrar", line, 1));
            }
            let inner: String = chars[i + 1..j].iter().collect();
            flush_text(&mut out, &mut buf);
            if let Some(label) = inner.trim().strip_prefix("ref:") {
                let label = label.trim();
                if !is_label(label) {
                    return Err(ParseError::new(
                        format!(
                            "referencia inválida `{{{inner}}}`: se esperaba `{{ref:etiqueta}}`"
                        ),
                        line,
                        1,
                    ));
                }
                out.push(Inline::Ref {
                    label: label.to_string(),
                    span: Span { line, col: 1 },
                });
            } else {
                let (name, thousands) = parse_interp(&inner, line)?;
                out.push(Inline::Interp {
                    name,
                    thousands,
                    span: Span { line, col: 1 },
                });
            }
            i = j + 1;
            continue;
        }

        // `$…$` — fórmula en línea
        if c == '$' {
            let line = line_at(i);
            match (i + 1..chars.len()).find(|&k| chars[k] == '$') {
                Some(close) => {
                    let raw: String = chars[i + 1..close].iter().collect();
                    let node = math::parse(&raw).map_err(|m| {
                        ParseError::new(format!("fórmula en línea inválida: {m}"), line, 1)
                    })?;
                    flush_text(&mut out, &mut buf);
                    out.push(Inline::Math {
                        node,
                        span: Span { line, col: 1 },
                    });
                    i = close + 1;
                    continue;
                }
                None => {
                    return Err(ParseError::new("fórmula en línea `$` sin cerrar", line, 1));
                }
            }
        }

        // `**negrita**`
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            let opens = chars
                .get(i + 2)
                .map(|n| !n.is_whitespace())
                .unwrap_or(false);
            if opens {
                if let Some(close) = find_closing_double(chars, i + 2) {
                    flush_text(&mut out, &mut buf);
                    let inner = parse_inline(
                        &chars[i + 2..close],
                        slice_lines(lines, i + 2, close),
                        line_at(i),
                    )?;
                    out.push(Inline::Bold(inner));
                    i = close + 2;
                    continue;
                }
            }
        }

        // `*cursiva*`
        if c == '*' && chars.get(i + 1) != Some(&'*') {
            let opens = chars
                .get(i + 1)
                .map(|n| !n.is_whitespace())
                .unwrap_or(false);
            if opens {
                if let Some(close) = find_closing_single(chars, i + 1) {
                    flush_text(&mut out, &mut buf);
                    let inner = parse_inline(
                        &chars[i + 1..close],
                        slice_lines(lines, i + 1, close),
                        line_at(i),
                    )?;
                    out.push(Inline::Italic(inner));
                    i = close + 1;
                    continue;
                }
            }
        }

        // `` `código` ``
        if c == '`' {
            if let Some(close) = (i + 1..chars.len()).find(|&k| chars[k] == '`') {
                flush_text(&mut out, &mut buf);
                let code: String = chars[i + 1..close].iter().collect();
                out.push(Inline::Code(code));
                i = close + 1;
                continue;
            }
        }

        // `[^nota al pie]` — el cierre es el `]` que equilibra los `[` internos,
        // así `[^… cita[@clave] …]` no se corta en el corchete de la cita.
        if c == '[' && chars.get(i + 1) == Some(&'^') {
            let mut depth = 0usize;
            let mut close_at: Option<usize> = None;
            for (k, ch) in chars.iter().enumerate().skip(i + 2) {
                match ch {
                    '[' => depth += 1,
                    ']' => {
                        if depth == 0 {
                            close_at = Some(k);
                            break;
                        }
                        depth -= 1;
                    }
                    _ => {}
                }
            }
            if let Some(close) = close_at {
                let line = line_at(i);
                flush_text(&mut out, &mut buf);
                let content =
                    parse_inline(&chars[i + 2..close], slice_lines(lines, i + 2, close), line)?;
                out.push(Inline::Footnote {
                    content,
                    span: Span { line, col: 1 },
                });
                i = close + 1;
                continue;
            }
        }

        // `[@clave]` / `[@clave, p. 3]` — cita (RFC-0004)
        if c == '[' && chars.get(i + 1) == Some(&'@') {
            if let Some(close) = (i + 2..chars.len()).find(|&k| chars[k] == ']') {
                let line = line_at(i);
                let inner: String = chars[i + 2..close].iter().collect();
                let (key, locator) = match inner.split_once(',') {
                    Some((k, l)) => (k.trim().to_string(), Some(l.trim().to_string())),
                    None => (inner.trim().to_string(), None),
                };
                if !is_cite_key(&key) {
                    return Err(ParseError::new(
                        format!(
                            "cita inválida `[@{}]`: se esperaba `[@clave]` o `[@clave, p. 3]`",
                            inner.trim()
                        ),
                        line,
                        1,
                    ));
                }
                flush_text(&mut out, &mut buf);
                out.push(Inline::Cite {
                    key,
                    locator,
                    span: Span { line, col: 1 },
                });
                i = close + 1;
                continue;
            }
        }

        // `[texto](url)`
        if c == '[' {
            if let Some(close) = (i + 1..chars.len()).find(|&k| chars[k] == ']') {
                if chars.get(close + 1) == Some(&'(') {
                    if let Some(end) = (close + 2..chars.len()).find(|&k| chars[k] == ')') {
                        flush_text(&mut out, &mut buf);
                        let text = parse_inline(
                            &chars[i + 1..close],
                            slice_lines(lines, i + 1, close),
                            line_at(i),
                        )?;
                        let href: String = chars[close + 2..end].iter().collect();
                        out.push(Inline::Link { text, href });
                        i = end + 1;
                        continue;
                    }
                }
            }
        }

        buf.push(c);
        i += 1;
    }

    flush_text(&mut out, &mut buf);
    Ok(out)
}

fn slice_lines(lines: &[u32], from: usize, to: usize) -> &[u32] {
    if lines.is_empty() {
        return &[];
    }
    let a = from.min(lines.len());
    let b = to.min(lines.len());
    if a >= b {
        &[]
    } else {
        &lines[a..b]
    }
}

/// Cierre `**` que no está pegado a un espacio por dentro.
fn find_closing_double(chars: &[char], from: usize) -> Option<usize> {
    let mut k = from + 1;
    while k + 1 < chars.len() {
        if chars[k] == '*' && chars[k + 1] == '*' && !chars[k - 1].is_whitespace() {
            return Some(k);
        }
        k += 1;
    }
    None
}

/// Cierre `*` que no es `**` ni está pegado a un espacio por dentro.
fn find_closing_single(chars: &[char], from: usize) -> Option<usize> {
    let mut k = from + 1;
    while k < chars.len() {
        if chars[k] == '*'
            && chars[k - 1] != '*'
            && !chars[k - 1].is_whitespace()
            && chars.get(k + 1) != Some(&'*')
        {
            return Some(k);
        }
        k += 1;
    }
    None
}

/// `nombre` o `nombre:,` — el formato solo cambia la escritura, nunca el valor.
fn parse_interp(inner: &str, line: u32) -> Result<(String, bool), ParseError> {
    let t = inner.trim();
    if t.is_empty() {
        return Err(ParseError::new("interpolación `{}` vacía", line, 1));
    }
    let (name, spec) = match t.split_once(':') {
        Some((n, f)) => (n.trim(), Some(f.trim())),
        None => (t, None),
    };
    if !is_ident(name) {
        return Err(ParseError::new(
            format!("interpolación inválida `{{{inner}}}`: se esperaba un identificador"),
            line,
            1,
        ));
    }
    let thousands = match spec {
        None => false,
        Some(",") => true,
        Some(other) => {
            return Err(ParseError::new(
                format!("formato desconocido `{other}` en `{{{inner}}}` — el único formato es `:,` (separador de miles)"),
                line,
                1,
            ))
        }
    };
    Ok((name.to_string(), thousands))
}

fn is_ident(s: &str) -> bool {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    cs.all(|c| c.is_alphanumeric() || c == '_')
}

/// Clave de cita bibliográfica: como un identificador pero admite `-`, `:` y
/// `.` (estilo BibTeX: `portix-readme`, `rfc:0024`, `perez.2024`).
fn is_cite_key(s: &str) -> bool {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_alphanumeric() || c == '_' => {}
        _ => return false,
    }
    cs.all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == ':' || c == '.')
}

/// Una etiqueta: identificador que además admite `:` y `-` (`eq:compuesto`).
fn is_label(s: &str) -> bool {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    cs.all(|c| c.is_alphanumeric() || c == '_' || c == ':' || c == '-')
}

// ============================================================================
// presentación de valores e inline
// ============================================================================

/// Presentación decimal con separador de miles opcional.
/// Nunca altera el valor: solo inserta comas en la parte entera.
pub fn present(raw: &str, thousands: bool) -> String {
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
    let formatted_int = if thousands {
        let mut out = String::new();
        let chars: Vec<char> = int_part.chars().collect();
        for (idx, c) in chars.iter().enumerate() {
            if idx > 0 && (chars.len() - idx) % 3 == 0 {
                out.push(',');
            }
            out.push(*c);
        }
        out
    } else {
        int_part.to_string()
    };
    format!("{}{}{}", if neg { "-" } else { "" }, formatted_int, rest)
}

/// Texto plano de una secuencia en línea, con las interpolaciones resueltas.
pub fn plain_text(inlines: &[Inline], values: &BTreeMap<String, String>) -> String {
    plain_text_in(inlines, values, &BTreeMap::new())
}

/// Como `plain_text`, resolviendo también `{ref:…}` contra la numeración.
pub fn plain_text_in(
    inlines: &[Inline],
    values: &BTreeMap<String, String>,
    labels: &BTreeMap<String, String>,
) -> String {
    let mut out = String::new();
    for inl in inlines {
        match inl {
            Inline::Text(t) => out.push_str(t),
            Inline::Code(c) => out.push_str(c),
            Inline::Bold(v) | Inline::Italic(v) => out.push_str(&plain_text_in(v, values, labels)),
            Inline::Link { text, .. } => out.push_str(&plain_text_in(text, values, labels)),
            Inline::Interp {
                name, thousands, ..
            } => {
                let raw = values.get(name).map(|s| s.as_str()).unwrap_or("?");
                out.push_str(&present(raw, *thousands));
            }
            Inline::Ref { label, .. } => match labels.get(label) {
                Some(n) => out.push_str(n),
                None => out.push_str(&format!("\u{00ab}{label}\u{00bb}")),
            },
            Inline::Footnote { content, .. } => {
                out.push_str("\u{2060}[nota: ");
                out.push_str(&plain_text_in(content, values, labels));
                out.push(']');
            }
            Inline::Math { node, .. } => out.push_str(&math::to_plain(node, values)),
            Inline::Cite { key, .. } => out.push_str(&format!("[@{key}]")),
        }
    }
    out
}

// ============================================================================
// numeración de secciones, índice y referencias cruzadas
// ============================================================================

/// Una entrada del índice: nivel, número y texto del encabezado.
#[derive(Clone, Debug)]
pub struct TocEntry {
    pub level: u8,
    pub number: String,
    pub title: Vec<Inline>,
    /// ancla HTML estable: la etiqueta si la hay, si no `sec-<número>`
    pub anchor: String,
}

/// El resultado de numerar el documento.
#[derive(Clone, Debug, Default)]
pub struct Numbering {
    /// etiqueta → número («2.1» para secciones, «(3)» para ecuaciones)
    pub labels: BTreeMap<String, String>,
    pub toc: Vec<TocEntry>,
    /// claves citadas en orden de primera aparición (para IEEE `[n]`)
    pub cite_order: Vec<String>,
    /// clave → número de cita (1-based), en orden de aparición
    pub cite_num: BTreeMap<String, u32>,
}

/// Ancla HTML estable para un encabezado o ecuación.
pub fn anchor_for(label: &Option<String>, prefix: &str, number: &str) -> String {
    match label {
        Some(l) => l.clone(),
        None => format!(
            "{}-{}",
            prefix,
            number.replace('.', "-").replace(['(', ')'], "")
        ),
    }
}

/// Numera encabezados (`3`, `3.1`, `3.1.2`) y ecuaciones con `label` (`(2.1)`,
/// `(2.2)`…), reiniciando el contador al comenzar una sección de nivel 1. Escribe `Heading::number` y `MathBlock::number`, deja las
/// etiquetas resueltas en `Numbering::labels` y devuelve el índice.
pub fn number_document(doc: &mut Document) -> Numbering {
    let mut counters = [0u32; 3];
    let mut eq_in_section = 0u32;
    let mut current_section = 0u32;
    let mut theorem_counters = [0u32; 3];
    let mut fig = 0u32;
    let mut table_no = 0u32;
    let mut numbering = Numbering::default();

    for block in &mut doc.blocks {
        match block {
            Block::Heading(h) => {
                let idx = (h.level.max(1) - 1) as usize;
                let idx = idx.min(2);
                counters[idx] += 1;
                for c in counters.iter_mut().skip(idx + 1) {
                    *c = 0;
                }
                let number = counters[..=idx]
                    .iter()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(".");
                if let Some(l) = &h.label {
                    numbering.labels.insert(l.clone(), number.clone());
                }
                numbering.toc.push(TocEntry {
                    level: h.level,
                    number: number.clone(),
                    title: h.content.clone(),
                    anchor: anchor_for(&h.label, "sec", &number),
                });
                if h.level == 1 {
                    current_section = counters[0];
                    eq_in_section = 0;
                    theorem_counters = [0; 3];
                }
                h.number = Some(number);
            }
            Block::Paragraph(p) => {
                if let Some(mark) = &mut p.theorem {
                    let idx = mark.kind.index();
                    theorem_counters[idx] += 1;
                    let number = format!("{}.{}", current_section, theorem_counters[idx]);
                    if let Some(label) = &mark.label {
                        numbering.labels.insert(
                            label.clone(),
                            format!("{} {}.", mark.kind.spanish(), number),
                        );
                    }
                    mark.number = Some(number);
                }
            }
            Block::Math(m) => {
                if let Some(l) = &m.label {
                    eq_in_section += 1;
                    let number = format!("({}.{})", current_section, eq_in_section);
                    numbering.labels.insert(l.clone(), number.clone());
                    m.number = Some(number);
                }
            }
            Block::Table(t) => {
                if t.caption
                    .as_ref()
                    .is_some_and(|caption| !caption.is_empty())
                {
                    table_no += 1;
                    t.number = Some(table_no.to_string());
                } else {
                    t.number = None;
                }
            }
            Block::Figure(f) => {
                fig += 1;
                let number = fig.to_string();
                if let Some(l) = &f.label {
                    numbering.labels.insert(l.clone(), number.clone());
                }
                f.number = Some(number);
            }
            _ => {}
        }
    }
    // citas: orden de primera aparición en todo el documento
    fn walk_cites(inls: &[Inline], order: &mut Vec<String>, num: &mut BTreeMap<String, u32>) {
        for inl in inls {
            match inl {
                Inline::Cite { key, .. } => {
                    if !num.contains_key(key) {
                        order.push(key.clone());
                        num.insert(key.clone(), order.len() as u32);
                    }
                }
                Inline::Bold(v) | Inline::Italic(v) => walk_cites(v, order, num),
                Inline::Link { text, .. } => walk_cites(text, order, num),
                Inline::Footnote { content, .. } => walk_cites(content, order, num),
                _ => {}
            }
        }
    }
    for b in &doc.blocks {
        match b {
            Block::Heading(h) => walk_cites(
                &h.content,
                &mut numbering.cite_order,
                &mut numbering.cite_num,
            ),
            Block::Paragraph(p) => walk_cites(
                &p.content,
                &mut numbering.cite_order,
                &mut numbering.cite_num,
            ),
            Block::Quote(q) => {
                for paragraph in &q.paragraphs {
                    walk_cites(
                        paragraph,
                        &mut numbering.cite_order,
                        &mut numbering.cite_num,
                    );
                }
            }
            Block::Note(n) => {
                if let Some(title) = &n.title {
                    walk_cites(title, &mut numbering.cite_order, &mut numbering.cite_num);
                }
                for paragraph in &n.paragraphs {
                    walk_cites(
                        paragraph,
                        &mut numbering.cite_order,
                        &mut numbering.cite_num,
                    );
                }
            }
            Block::List(l) => {
                for it in &l.items {
                    walk_cites(it, &mut numbering.cite_order, &mut numbering.cite_num);
                }
            }
            Block::Table(t) => {
                if let Some(c) = &t.caption {
                    walk_cites(c, &mut numbering.cite_order, &mut numbering.cite_num);
                }
                if let Some(c) = &t.source {
                    walk_cites(c, &mut numbering.cite_order, &mut numbering.cite_num);
                }
                for c in &t.header {
                    walk_cites(c, &mut numbering.cite_order, &mut numbering.cite_num);
                }
                for r in &t.rows {
                    for c in r {
                        walk_cites(c, &mut numbering.cite_order, &mut numbering.cite_num);
                    }
                }
            }
            Block::Figure(f) => {
                if let Some(c) = &f.caption {
                    walk_cites(c, &mut numbering.cite_order, &mut numbering.cite_num);
                }
            }
            _ => {}
        }
    }
    numbering
}

/// Comprobación de citas (RFC-0004): toda `[@clave]` debe existir en un bloque
/// `references`. Devuelve el primer error con su línea.
pub fn check_citations(doc: &Document) -> Option<ParseError> {
    let mut defined: BTreeMap<&str, ()> = BTreeMap::new();
    for b in &doc.blocks {
        if let Block::References(r) = b {
            for e in &r.entries {
                defined.insert(e.key.as_str(), ());
            }
        }
    }
    let mut missing: Option<ParseError> = None;
    let visit = |inls: &[Inline], missing: &mut Option<ParseError>| {
        fn rec(inls: &[Inline], defined: &BTreeMap<&str, ()>, missing: &mut Option<ParseError>) {
            for inl in inls {
                match inl {
                    Inline::Cite { key, span, .. } => {
                        if missing.is_none() && !defined.contains_key(key.as_str()) {
                            *missing = Some(ParseError {
                                msg: format!(
                                    "cita `[@{}]` a una clave sin referencia — añade `{}: Autor. Título. Año.` en un bloque `references … end`",
                                    key, key
                                ),
                                span: span.clone(),
                                hint: None,
                            });
                        }
                    }
                    Inline::Bold(v) | Inline::Italic(v) => rec(v, defined, missing),
                    Inline::Link { text, .. } => rec(text, defined, missing),
                    Inline::Footnote { content, .. } => rec(content, defined, missing),
                    _ => {}
                }
            }
        }
        rec(inls, &defined, missing);
    };
    for b in &doc.blocks {
        match b {
            Block::Heading(h) => visit(&h.content, &mut missing),
            Block::Paragraph(p) => visit(&p.content, &mut missing),
            Block::Quote(q) => {
                for paragraph in &q.paragraphs {
                    visit(paragraph, &mut missing);
                }
            }
            Block::Note(n) => {
                if let Some(title) = &n.title {
                    visit(title, &mut missing);
                }
                for paragraph in &n.paragraphs {
                    visit(paragraph, &mut missing);
                }
            }
            Block::List(l) => {
                for it in &l.items {
                    visit(it, &mut missing);
                }
            }
            Block::Table(t) => {
                if let Some(c) = &t.caption {
                    visit(c, &mut missing);
                }
                if let Some(c) = &t.source {
                    visit(c, &mut missing);
                }
                for c in &t.header {
                    visit(c, &mut missing);
                }
                for r in &t.rows {
                    for c in r {
                        visit(c, &mut missing);
                    }
                }
            }
            Block::Figure(f) => {
                if let Some(c) = &f.caption {
                    visit(c, &mut missing);
                }
            }
            _ => {}
        }
    }
    missing
}

/// Recorre todas las interpolaciones/refs en línea de una secuencia.
fn each_ref_in_inlines(inlines: &[Inline], f: &mut dyn FnMut(&str, Span)) {
    for inl in inlines {
        match inl {
            Inline::Ref { label, span } => f(label, span.clone()),
            Inline::Bold(v) | Inline::Italic(v) => each_ref_in_inlines(v, f),
            Inline::Link { text, .. } => each_ref_in_inlines(text, f),
            Inline::Footnote { content, .. } => each_ref_in_inlines(content, f),
            _ => {}
        }
    }
}

/// VER-20: etiquetas duplicadas. Devuelve la primera etiqueta repetida como
/// error de sintaxis (`D0900`) con la línea de la segunda aparición.
pub fn duplicate_labels(doc: &Document) -> Option<ParseError> {
    let mut seen: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut first: Option<ParseError> = None;
    let mut visit = |label: &Option<String>, line: u32, first: &mut Option<ParseError>| {
        if first.is_some() {
            return;
        }
        if let Some(l) = label {
            if let Some(prev) = seen.get(l) {
                *first = Some(ParseError {
                    msg: format!(
                        "etiqueta duplicada `{l}`: ya se definió en la línea {prev} (cada `label` debe ser única)"
                    ),
                    span: Span { line, col: 1 },
                    hint: None,
                });
            } else {
                seen.insert(l.clone(), line);
            }
        }
    };
    for b in &doc.blocks {
        match b {
            Block::Heading(h) => visit(&h.label, h.span.line, &mut first),
            Block::Math(m) => visit(&m.label, m.span.line, &mut first),
            Block::Figure(f) => visit(&f.label, f.span.line, &mut first),
            Block::Paragraph(p) => {
                if let Some(t) = &p.theorem {
                    visit(&t.label, p.span.line, &mut first);
                }
            }
            _ => {}
        }
    }
    first
}

/// Primera referencia `{ref:etiqueta}` sin etiqueta conocida → error de
/// sintaxis (`D0900`); `None` si todas resuelven.
pub fn check_refs(doc: &Document, numbering: &Numbering) -> Option<ParseError> {
    let mut missing: Option<ParseError> = None;
    let visit = |inl: &[Inline], missing: &mut Option<ParseError>| {
        each_ref_in_inlines(inl, &mut |label, span| {
            if missing.is_none() && !numbering.labels.contains_key(label) {
                *missing = Some(ParseError {
                    msg: format!(
                        "referencia `{{ref:{label}}}` a una etiqueta inexistente (usa `label {label}` tras un encabezado, una ecuación, un teorema o una figura)"
                    ),
                    span,
                    hint: None,
                });
            }
        });
    };
    if let Some(t) = &doc.meta.title {
        visit(t, &mut missing);
    }
    for b in &doc.blocks {
        match b {
            Block::Heading(h) => visit(&h.content, &mut missing),
            Block::Paragraph(p) => visit(&p.content, &mut missing),
            Block::Quote(q) => {
                for paragraph in &q.paragraphs {
                    visit(paragraph, &mut missing);
                }
            }
            Block::Note(n) => {
                if let Some(title) = &n.title {
                    visit(title, &mut missing);
                }
                for paragraph in &n.paragraphs {
                    visit(paragraph, &mut missing);
                }
            }
            Block::Table(t) => {
                if let Some(c) = &t.caption {
                    visit(c, &mut missing);
                }
                if let Some(c) = &t.source {
                    visit(c, &mut missing);
                }
                for c in &t.header {
                    visit(c, &mut missing);
                }
                for r in &t.rows {
                    for c in r {
                        visit(c, &mut missing);
                    }
                }
            }
            Block::List(l) => {
                for it in &l.items {
                    visit(it, &mut missing);
                }
            }
            Block::Figure(f) => {
                if let Some(title) = &f.title {
                    visit(title, &mut missing);
                }
                if let Some(caption) = &f.caption {
                    visit(caption, &mut missing);
                }
            }
            _ => {}
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assert_multiple_separa_condiciones_y_asigna_spans_de_cabecera() {
        let src = "title T\n\nassert\nprimero: x > 0 and\nx < 5\nsegundo:\nx = 2\nend\n";
        let doc = parse(src).unwrap();
        let contracts: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Assert(contract) => Some(contract),
                _ => None,
            })
            .collect();
        assert_eq!(contracts.len(), 2);
        assert_eq!(contracts[0].name.as_deref(), Some("primero"));
        assert_eq!(contracts[0].expr, "x > 0 and x < 5");
        assert_eq!(contracts[0].span.line, 4);
        assert_eq!(contracts[1].name.as_deref(), Some("segundo"));
        assert_eq!(contracts[1].expr, "x = 2");
        assert_eq!(contracts[1].span.line, 6);

        let legacy = parse("title T\n\nassert\nx > 0 and\nx < 5\nend\n").unwrap();
        let Block::Assert(contract) = &legacy.blocks[0] else {
            panic!("esperaba el bloque assert histórico")
        };
        assert_eq!(contract.name, None);
        assert_eq!(contract.expr, "x > 0 and x < 5");
        assert_eq!(contract.span.line, 3);
    }

    #[test]
    fn assert_multiple_rechaza_lineas_antes_de_la_primera_cabecera() {
        let error = parse("title T\n\nassert\nx > 0\nsegundo: x < 5\nend\n").unwrap_err();
        assert!(error.msg.contains("debe iniciar con `nombre:`"));
        assert_eq!(error.span.line, 4);
    }

    #[test]
    fn referencias_en_titulo_y_caption_de_figura_se_validan_con_spans() {
        let mut valid = parse(
            "title T\n\nsection Intro\nlabel sec:intro\n\nfigure Figura {ref:sec:intro}\ncaption Véase {ref:sec:intro}.\nend\nlabel fig:uno\n",
        )
        .unwrap();
        let numbering = number_document(&mut valid);
        assert!(check_refs(&valid, &numbering).is_none());

        let mut invalid =
            parse("title T\n\nfigure Figura {ref:fantasma}\ncaption Véase {ref:otra}.\nend\n")
                .unwrap();
        let numbering = number_document(&mut invalid);
        let error = check_refs(&invalid, &numbering).expect("ref en título no resuelta");
        assert!(error.msg.contains("{ref:fantasma}"), "{}", error.msg);
        assert_eq!(error.span.line, 3);
    }

    #[test]
    fn bloques_semanticos_parsean_con_spans_y_contenido() {
        let src = "quote\nUna cita con **énfasis**.\n\nSegunda línea.\nend\n\nnote Atención\nAviso {total}.\nend\n\ncode rust\n  let x = \"<&\";\nend\n";
        let d = parse(src).unwrap();
        match &d.blocks[0] {
            Block::Quote(q) => {
                assert_eq!(q.span.line, 1);
                assert_eq!(q.paragraphs.len(), 2);
                assert!(matches!(&q.paragraphs[0][1], Inline::Bold(_)));
            }
            other => panic!("esperaba quote, encontré {other:?}"),
        }
        match &d.blocks[1] {
            Block::Note(n) => {
                assert_eq!(n.span.line, 7);
                assert!(n.title.is_some());
                assert_eq!(n.paragraphs.len(), 1);
            }
            other => panic!("esperaba note, encontré {other:?}"),
        }
        match &d.blocks[2] {
            Block::Code(c) => {
                assert_eq!(c.language.as_deref(), Some("rust"));
                assert_eq!(c.code, "  let x = \"<&\";");
                assert_eq!(c.span.line, 11);
            }
            other => panic!("esperaba code, encontré {other:?}"),
        }
    }

    #[test]
    fn bloques_semanticos_rechazan_directivas_anidadas_y_cierres_ausentes() {
        let nested = parse("quote\nsection no permitido\nend\n").unwrap_err();
        assert_eq!(nested.span.line, 2);
        assert!(nested.msg.contains("no permitida"));
        let missing = parse("note título\ntexto\n").unwrap_err();
        assert_eq!(missing.span.line, 1);
        let bad_lang = parse("code rust!\nx\nend\n").unwrap_err();
        assert_eq!(bad_lang.span.line, 1);
    }

    #[test]
    fn codigo_es_literal_y_lenguaje_admite_charset_acotado() {
        let d = parse("code c++\n{valor} <script>\nend\n").unwrap();
        match &d.blocks[0] {
            Block::Code(c) => {
                assert_eq!(c.code, "{valor} <script>");
                assert_eq!(c.language.as_deref(), Some("c++"));
            }
            _ => panic!("se esperaba code"),
        }
        assert!(parse("code rust/path\nx\nend\n").is_err());
    }

    #[test]
    fn bloques_semanticos_participan_en_citas_y_referencias() {
        let src = "quote\nVer {ref:sec:a} y[@fuente].\nend\n\nsection A\nlabel sec:a\n\nreferences\nfuente: Autora. Título. 2026.\nend\n";
        let mut d = parse(src).unwrap();
        let numbering = number_document(&mut d);
        assert!(check_refs(&d, &numbering).is_none());
        assert!(check_citations(&d).is_none());
    }

    #[test]
    fn sugerencias_de_palabras_clave() {
        assert_eq!(suggest_keyword("seccion").as_deref(), Some("section"));
        assert_eq!(suggest_keyword("templat").as_deref(), Some("template"));
        assert_eq!(suggest_keyword("figura").as_deref(), Some("figure"));
        assert!(suggest_keyword("caption").is_none());
        assert!(
            suggest_keyword("Cada").is_none(),
            "no debe sugerir calc para Cada"
        );
        assert!(suggest_keyword("hola").is_none());
        assert_eq!(
            suggest_keyword("tabel").as_deref(),
            Some("label"),
            "la más cercana gana"
        );
        assert_eq!(suggest_keyword("sections").as_deref(), Some("section"));
        assert!(suggest_keyword("ornitorrinco").is_none());
        // avisos: `seccion X` avisa; `Section X` (mayúscula) también sugiere minúscula
        let w = keyword_warnings("title T\n\nseccion Uno\n\nSection Dos\n");
        assert!(
            w.iter()
                .any(|(l, w, s)| *l == 3 && w == "seccion" && s == "section"),
            "{w:?}"
        );
        assert!(
            w.iter()
                .any(|(l, w, s)| *l == 5 && w == "Section" && s == "section"),
            "{w:?}"
        );
        // prosa normal: sin avisos
        let ok = keyword_warnings("title T\n\nEl total es 5.\n\nInforme anual del proyecto.\n");
        assert!(ok.is_empty(), "{ok:?}");
        // dentro de un bloque no se avisa de nada
        let inside = keyword_warnings("calc\nseccion dentro\nend\n");
        assert!(inside.is_empty(), "{inside:?}");
    }

    #[test]
    fn etiquetas_duplicadas_se_detectan() {
        let src = "title T\n\nsection A\nlabel x\n\nsection B\nlabel x\n";
        let d = parse(src).unwrap();
        let e = duplicate_labels(&d).expect("debe haber duplicado");
        assert!(e.msg.contains("duplicada"), "{}", e.msg);
        // el span es la línea del bloque (el `label` no guarda su propia línea)
        assert_eq!(e.span.line, 6);
        let ok = parse("title T\n\nsection A\nlabel x\n\nsection B\nlabel y\n").unwrap();
        assert!(duplicate_labels(&ok).is_none());
    }

    /// QA-03: fuzz determinista. Genera documentos basura a partir de un LCG
    /// y exige que `parse` devuelva Ok o Err — nunca pánico.
    #[test]
    fn fuzz_el_parser_nunca_entra_en_panico() {
        let toks = [
            "title",
            "section",
            "calc",
            "assert",
            "math",
            "table",
            "figure",
            "end",
            "label",
            "template",
            "{x}",
            "{ref:y}",
            "$a^2$",
            "**b**",
            "*i*",
            "[^n]",
            "- item",
            "1. item",
            "| a | b |",
            ":---",
            "texto",
            "ñ",
            "𝔘",
            "\\",
            "(",
            ")",
            "[",
            "]",
            "{",
            "}",
            "$",
            "*",
            "`code`",
            "[t](u)",
            "figure",
            "caption",
            "%",
            "% c",
            "",
            "  ",
            "\t",
        ];
        let mut state: u64 = 0x2545F4914F6CDD1D;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as usize
        };
        for _ in 0..400 {
            let n = next() % 24;
            let mut src = String::new();
            for _ in 0..n {
                let t = toks[next() % toks.len()];
                src.push_str(t);
                src.push(' ');
                if next() % 3 == 0 {
                    src.push('\n');
                }
            }
            let _ = parse(&src);
            let _ = keyword_warnings(&src);
        }
    }

    // ---- Sprint 2: citas y bibliografía (RFC-0004) ----

    const CITA_DOC: &str = "title T\n\ncalc\nconst x : Decimal<3, 0> = 1;\nend\n\nsection Intro\nlabel sec:intro\n\nDice[@b] y[@a, p. 4] y otra vez[@b]. Ver {ref:sec:intro} y {x}.\n\nreferences\nb: Zeta, Z. Último. 2020.\na: Alfa, A. Primero. 2021.\nend\n";

    #[test]
    fn teoremas_lemmas_definiciones_se_numeran_por_seccion() {
        let src = "title T\n\nsection Uno\n\n[theorem] Afirmación.\nlabel thm:a\n\n[lemma] Lema.\nlabel lem:a\n\n[definition] Definición.\nlabel def:a\n\nsection Dos\n\n[theorem] Otra afirmación.\nlabel thm:b\n";
        let mut d = parse(src).unwrap();
        let n = number_document(&mut d);
        assert_eq!(
            n.labels.get("thm:a").map(String::as_str),
            Some("Teorema 1.1.")
        );
        assert_eq!(n.labels.get("lem:a").map(String::as_str), Some("Lema 1.1."));
        assert_eq!(
            n.labels.get("def:a").map(String::as_str),
            Some("Definición 1.1.")
        );
        assert_eq!(
            n.labels.get("thm:b").map(String::as_str),
            Some("Teorema 2.1.")
        );
    }

    #[test]
    fn tabla_caption_source_se_parsean_y_numeran_independiente_de_figuras() {
        let src = "title T\n\nfigure\ncaption F\nend\n\ntable\ncaption Ventas\nsource Datos propios\nA | B\n:-- | --:\n1 | 2\nend\n";
        let mut d = parse(src).unwrap();
        number_document(&mut d);
        let t = d
            .blocks
            .iter()
            .find_map(|b| {
                if let Block::Table(t) = b {
                    Some(t)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(t.number.as_deref(), Some("1"));
        assert_eq!(
            plain_text_in(
                t.caption.as_ref().unwrap(),
                &BTreeMap::new(),
                &BTreeMap::new()
            ),
            "Ventas"
        );
        assert_eq!(
            plain_text_in(
                t.source.as_ref().unwrap(),
                &BTreeMap::new(),
                &BTreeMap::new()
            ),
            "Datos propios"
        );
    }

    #[test]
    fn tablas_sin_caption_no_consumen_numero() {
        let src = "title T\n\ntable\nA | B\n:-- | --:\n1 | 2\nend\n\ntable\ncaption Con título\nA | B\n:-- | --:\n3 | 4\nend\n";
        let mut d = parse(src).unwrap();
        number_document(&mut d);
        let tables = d
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Table(table) => Some(table),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(tables[0].number, None);
        assert_eq!(tables[1].number.as_deref(), Some("1"));
    }

    #[test]
    fn ecuaciones_se_numeran_y_reinician_por_seccion() {
        let src = "title T\n\nsection Uno\n\nmath\nx=1\nend\nlabel eq:a\n\nsection Dos\n\nmath\ny=2\nend\nlabel eq:b\n\nmath\nz=3\nend\nlabel eq:c\n";
        let mut d = parse(src).unwrap();
        let n = number_document(&mut d);
        assert_eq!(n.labels.get("eq:a").map(String::as_str), Some("(1.1)"));
        assert_eq!(n.labels.get("eq:b").map(String::as_str), Some("(2.1)"));
        assert_eq!(n.labels.get("eq:c").map(String::as_str), Some("(2.2)"));
    }

    #[test]
    fn citas_se_numeran_por_aparicion_y_orden_apa_alfabetico() {
        let mut d = parse(CITA_DOC).expect("parse");
        assert!(check_citations(&d).is_none());
        let n = number_document(&mut d);
        // IEEE: numeración por primera aparición
        assert_eq!(n.cite_order, vec!["b".to_string(), "a".to_string()]);
        assert_eq!(n.cite_num.get("b"), Some(&1));
        assert_eq!(n.cite_num.get("a"), Some(&2));
        let refs = reference_map(&d);
        // IEEE: [1] texto
        assert_eq!(cite_display("b", &None, Template::Ieee, &n, &refs), "[1]");
        assert_eq!(
            cite_display("a", &Some("p. 4".into()), Template::Ieee, &n, &refs),
            "[2, p. 4]"
        );
        // APA: (Autor, año), orden alfabético en la lista
        assert_eq!(
            cite_display("b", &None, Template::Apa, &n, &refs),
            "(Zeta, 2020)"
        );
        assert_eq!(
            cite_display("a", &Some("p. 4".into()), Template::Apa, &n, &refs),
            "(Alfa, 2021, p. 4)"
        );
        let apa = references_ordered(&d, Template::Apa, &n);
        assert_eq!(apa[0].0, "a", "APA alfabético: Alfa primero");
        assert_eq!(apa[1].0, "b");
        let ieee = references_ordered(&d, Template::Ieee, &n);
        assert_eq!(ieee[0].0, "b", "IEEE: orden de aparición");
        assert_eq!(ieee[0].2, 1, "IEEE numera 1..");
        // author_year separa autor y año del texto libre
        assert_eq!(
            author_year("Pérez, J. Seguridad verificable. Editorial Norte, 2024."),
            ("Pérez".to_string(), "2024".to_string())
        );
    }

    #[test]
    fn cita_a_clave_inexistente_da_error_con_linea() {
        let src = "title T\n\nsection S\n\nHola[@fantasma] mundo.\n";
        let d = parse(src).expect("parse");
        let e = check_citations(&d).expect("debe fallar");
        assert!(e.msg.contains("fantasma"), "{}", e.msg);
        assert!(e.msg.contains("references"), "sugiere el bloque: {}", e.msg);
        assert_eq!(e.span.line, 5);
        // con la clave definida ya no falla
        let ok =
            parse("title T\n\nsection S\n\nHola[@k].\n\nreferences\nk: Autor. T. 2020.\nend\n")
                .unwrap();
        assert!(check_citations(&ok).is_none());
    }

    #[test]
    fn nota_al_pie_con_cita_no_se_corta() {
        // regresión: el cierre de `[^…]` equilibra los `[` internos de `[@clave]`
        let src = "title T\n\nsection S\n\nTexto[^nota con cita[@b] dentro].\n\nreferences\nb: B. Libro. 2020.\nend\n";
        let mut d = parse(src).expect("parse");
        assert!(
            check_citations(&d).is_none(),
            "la cita dentro de la nota debe verse"
        );
        let n = number_document(&mut d);
        assert_eq!(
            n.cite_num.get("b"),
            Some(&1),
            "la cita de la nota se numera"
        );
        assert_eq!(n.cite_order, vec!["b".to_string()]);
        // claves con guion (estilo BibTeX) son válidas
        let d2 = parse("title T\n\nsection S\n\nVer[@portix-readme].\n\nreferences\nportix-readme: Portix OS. README. 2026.\nend\n").expect("clave con guion");
        assert!(check_citations(&d2).is_none());
    }
}
