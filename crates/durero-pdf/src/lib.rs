//! `durero-pdf` — emisor PDF mínimo, propio, determinista y sin dependencias.
//!
//! Fuentes base del PDF (no se incrustan): Helvetica y Times (cuatro voces
//! cada una) y Symbol para la matemática. Codificación WinAnsi (Latin-1)
//! para las tildes del español. Sin metadatos de fecha: mismo `.dur` → mismo
//! PDF byte a byte.
//!
//! **Plantillas** (SPEC §12): `article` (la de siempre), `magazine` (portada,
//! dos columnas, capitulares, paleta de revista), `apa` (Times 12, doble
//! espacio, sin numerar secciones), `ieee` (Times 10, dos columnas
//! justificadas, «Fig. N.»), `book` (serif, una columna, margen generoso).
//! Las notas al pie `[^texto]` se numeran solas y caen al pie de la página
//! donde se citan.

pub mod cid;
mod elements;
mod emitter;
mod flow;
pub mod fonts;
pub mod hyphen;
mod icc;
pub mod img;
mod layout_config;
pub mod mathset;
mod pagination;
mod stream;
use elements::*;
use flow::{apply_resolved_pdf_style, body_els, StyleOccurrence, TableOccurrences};
use layout_config::{
    cover_geo, design_color, design_number, hex_of, params, pdf_cell_alignment, pdf_text_align,
    resolved_number, resolved_params, value_color,
};
pub use layout_config::{
    default_body_columns, default_page_margins, default_page_size, validate_style_layout,
};
use pagination::{paginate, AnchorPos, Page, PK};
pub mod subset;
pub mod tounicode;
pub mod ttf;
pub mod zlib;

use durero_doc::{self as doc, Align, Block, Document, Inline, Numbering, Template};
use durero_template::{
    DesignModel, LayoutFlow, RegionRole, ResolvedStyle, Rgb, StyleContext, StyleOverrides, Value,
};
use fonts::Font;
use mathset::MathFonts;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use stream::Stream;

/// Bytes preflightados por la CLI para los cuatro roles tipográficos `.durt`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalFontBytes<'a> {
    pub body: Option<&'a [u8]>,
    pub body_fallbacks: &'a [&'a [u8]],
    pub heading: Option<&'a [u8]>,
    pub heading_fallbacks: &'a [&'a [u8]],
    pub caption: Option<&'a [u8]>,
    pub caption_fallbacks: &'a [&'a [u8]],
    pub mono: Option<&'a [u8]>,
    pub mono_fallbacks: &'a [&'a [u8]],
}

#[derive(Default)]
struct RoleFonts {
    body: Vec<ttf::Ttf>,
    heading: Vec<ttf::Ttf>,
    caption: Vec<ttf::Ttf>,
    mono: Vec<ttf::Ttf>,
}

fn template_role_index(font: Font) -> Option<usize> {
    match font {
        Font::TemplateBody => Some(0),
        Font::TemplateHeading | Font::TemplateHeadingBold => Some(1),
        Font::TemplateCaption => Some(2),
        Font::TemplateMono => Some(3),
        _ => None,
    }
}

impl RoleFonts {
    fn parse(bytes: LocalFontBytes<'_>) -> Result<Self, String> {
        let parse = |role: &str, primary: Option<&[u8]>, fallbacks: &[&[u8]]| {
            if primary.is_none() && !fallbacks.is_empty() {
                return Err(format!("font.{role}.fallbacks requiere fuente primaria"));
            }
            std::iter::once(primary)
                .chain(fallbacks.iter().copied().map(Some))
                .flatten()
                .map(|data| ttf::Ttf::parse(data).map_err(|error| format!("font.{role}: {error}")))
                .collect()
        };
        Ok(Self {
            body: parse("body", bytes.body, bytes.body_fallbacks)?,
            heading: parse("heading", bytes.heading, bytes.heading_fallbacks)?,
            caption: parse("caption", bytes.caption, bytes.caption_fallbacks)?,
            mono: parse("mono", bytes.mono, bytes.mono_fallbacks)?,
        })
    }

    fn entries(&self) -> [(Font, Option<&ttf::Ttf>); 4] {
        [
            (Font::TemplateBody, self.body.first()),
            (Font::TemplateHeading, self.heading.first()),
            (Font::TemplateCaption, self.caption.first()),
            (Font::TemplateMono, self.mono.first()),
        ]
    }

    fn chain(&self, role: Font) -> &[ttf::Ttf] {
        match role {
            Font::TemplateBody => &self.body,
            Font::TemplateHeading | Font::TemplateHeadingBold => &self.heading,
            Font::TemplateCaption => &self.caption,
            Font::TemplateMono => &self.mono,
            _ => &[],
        }
    }

    fn has_fallbacks(&self) -> bool {
        [&self.body, &self.heading, &self.caption, &self.mono]
            .iter()
            .any(|chain| chain.len() > 1)
    }
}

fn role_font_for(roles: Option<&RoleFonts>, font: Font) -> Font {
    match font {
        Font::Helv | Font::HelvItalic | Font::Symbol
            if roles.is_some_and(|roles| !roles.body.is_empty()) =>
        {
            Font::TemplateBody
        }
        Font::HelvBold | Font::HelvBoldItalic
            if roles.is_some_and(|roles| !roles.heading.is_empty()) =>
        {
            Font::TemplateHeadingBold
        }
        _ => font,
    }
}

/// Ancho de avance de la misma cara TrueType que dibuja cada rol local,
/// incluyendo exactamente el kerning que luego se emite como ajustes TJ.
fn role_text_w(roles: Option<&RoleFonts>, text: &str, size: f64, font: Font) -> f64 {
    let font = role_font_for(roles, font);
    let Some(chain) = roles.and_then(|roles| template_role_index(font).map(|_| roles.chain(font)))
    else {
        return fonts::text_w(text, size, font);
    };
    if chain.is_empty() {
        return fonts::text_w(text, size, font);
    }
    let mut width = 0.0;
    let mut previous: Option<(char, usize)> = None;
    for ch in text.chars() {
        if let Some((face_index, advance)) = chain
            .iter()
            .enumerate()
            .find_map(|(index, face)| face.char_em(ch).map(|advance| (index, advance)))
        {
            if let Some((previous_char, previous_face)) = previous {
                if previous_face == face_index {
                    width += chain[face_index].kern_em(previous_char, ch) * size;
                }
            }
            let pdf_advance = (advance * 1000.0).round() / 1000.0;
            width += pdf_advance * size;
            previous = Some((ch, face_index));
        } else {
            width += fonts::text_w(&ch.to_string(), size, font);
            previous = None;
        }
    }
    width
}

fn tracked_text_w(
    roles: Option<&RoleFonts>,
    text: &str,
    size: f64,
    font: Font,
    tracking_pt: f64,
) -> f64 {
    let rendered_font = role_font_for(roles, font);
    let glyphs = fonts::glyph_count(text, rendered_font);
    let tracking_gaps = if text == " " {
        1
    } else {
        glyphs.saturating_sub(1)
    };
    role_text_w(roles, text, size, font) + tracking_pt * tracking_gaps as f64
}

const PAGE_W: f64 = 595.28; // A4
const PAGE_H: f64 = 841.89;

type Color = (f64, f64, f64);

fn pdf_color(color: Rgb) -> Color {
    (
        f64::from(color.red) / 255.0,
        f64::from(color.green) / 255.0,
        f64::from(color.blue) / 255.0,
    )
}

// ============================================================================
// plantillas: parámetros de composición
// ============================================================================

#[derive(Clone, Copy)]
struct Geo {
    page_w: f64,
    page_h: f64,
    columns: usize,
    gutter: f64,
    ml: f64,
    mr: f64,
    mt: f64,
    mb: f64,
}

impl Geo {
    fn content_w(&self) -> f64 {
        self.page_w - self.ml - self.mr
    }
    fn col_w(&self) -> f64 {
        if self.columns > 1 {
            (self.content_w() - self.gutter * (self.columns - 1) as f64) / self.columns as f64
        } else {
            self.content_w()
        }
    }
    fn col_x(&self, col: usize) -> f64 {
        self.ml + col as f64 * (self.col_w() + self.gutter)
    }
}

#[derive(Clone, Copy)]
enum PdfTextAlign {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy)]
struct Pal {
    ink: Color,
    accent: Color,
    soft: Color,
    rule: Color,
}

#[derive(Clone)]
struct P {
    geo: Geo,
    body_font: Font,
    body_size: f64,
    tracking_pt: f64,
    lead: f64,
    para_gap: f64,
    justify: bool,
    alignment: Option<PdfTextAlign>,
    indent_first: bool,
    indent_pt: Option<f64>,
    pal: Pal,
    h1: f64,
    h2: f64,
    h3: f64,
    h1_rule: bool,
    h1_small_caps: bool,
    cover: bool,
    drop_cap: bool,
    fig_label: &'static str,
    toc: bool,
    numbered: bool,
    double_space: bool,
    ref_hang: bool,
    head_rule: bool,
    apa: bool,
    ieee: bool,
    drop_color: Option<Color>,
    dark: bool,
    background_override: Option<Color>,
    design: DesignModel,
    section_break: bool,
    cover_region: Option<[f64; 4]>,
    header_region: Option<[f64; 4]>,
    footer_region: Option<[f64; 4]>,
}

struct Ctx<'a> {
    values: &'a BTreeMap<String, String>,
    labels: &'a BTreeMap<String, String>,
    p: &'a P,
    mf: MathFonts,
    /// RFC-0004: referencias (clave → texto) y su orden/numeración
    refs: BTreeMap<String, String>,
    numbering: &'a Numbering,
    template: Template,
    heading_font: Option<Font>,
    caption_font: Option<Font>,
    mono_font: Option<Font>,
    role_fonts: Option<&'a RoleFonts>,
    style_within: Option<String>,
    style_occurrence: u32,
    style_is_last: bool,
}

impl Ctx<'_> {
    fn text_w(&self, text: &str, size: f64, font: Font) -> f64 {
        tracked_text_w(self.role_fonts, text, size, font, self.p.tracking_pt)
    }
}

fn context_with_params<'a>(source: &Ctx<'a>, params: &'a P) -> Ctx<'a> {
    Ctx {
        values: source.values,
        labels: source.labels,
        p: params,
        mf: source.mf,
        refs: source.refs.clone(),
        numbering: source.numbering,
        template: source.template,
        heading_font: source.heading_font,
        caption_font: source.caption_font,
        mono_font: source.mono_font,
        role_fonts: source.role_fonts,
        style_within: source.style_within.clone(),
        style_occurrence: source.style_occurrence,
        style_is_last: source.style_is_last,
    }
}

#[derive(Clone)]
enum Seg {
    /// espacio literal entre palabras: garantiza extracción fiel sin inferirlo
    /// a partir de un hueco geométrico (que puede confundirse con el kerning).
    Space {
        font: Font,
        size: f64,
    },
    Txt {
        text: String,
        font: Font,
        size: f64,
    },
    Math {
        node: durero_doc::math::MathNode,
        size: f64,
    },
    Note {
        n: u32,
        size: f64,
    },
    /// texto de un enlace externo `[texto](url)` → anotación `/URI` (RFC-0007)
    Link {
        text: String,
        font: Font,
        size: f64,
        href: String,
    },
    /// `{ref:etiqueta}` → anotación interna `/Dest` a la página de la ancla
    Ref {
        text: String,
        font: Font,
        size: f64,
        label: String,
    },
}

#[derive(Clone)]
struct Word {
    segs: Vec<Seg>,
    w: f64,
    /// letra a letra (solo si la palabra es elegible para guionado)
    chars: Option<Vec<Seg>>,
    /// override del tamaño de espacio siguiente (p. ej. versalitas mixtas)
    gap: Option<(Font, f64)>,
}

#[derive(Clone)]
struct LineLay {
    spans: Vec<(f64, Seg)>,
    h: f64,
    tracking_pt: f64,
}

#[derive(Clone)]
struct FootNote {
    num: u32,
    text: String,
}

fn seg_w(ctx: &Ctx, seg: &Seg) -> f64 {
    match seg {
        Seg::Space { font, size } => ctx.text_w(" ", *size, *font),
        Seg::Txt { text, font, size } => ctx.text_w(text, *size, *font),
        Seg::Math { node, size } => mathset::inline_width(node, ctx.values, *size, &ctx.mf),
        Seg::Note { n, size } => ctx.text_w(&format!("[{}]", n), *size, Font::Helv),
        Seg::Link {
            text, font, size, ..
        } => ctx.text_w(text, *size, *font),
        Seg::Ref {
            text, font, size, ..
        } => ctx.text_w(text, *size, *font),
    }
}

/// Fracción del avance que puede sobresalir del margen derecho en una línea
/// justificada. Se limita a los signos finales de puntuación, no a guiones de
/// partición ni a símbolos matemáticos.
fn punctuation_protrusion(ctx: &Ctx, seg: &Seg) -> f64 {
    let (text, font, size) = match seg {
        Seg::Txt { text, font, size }
        | Seg::Link {
            text, font, size, ..
        }
        | Seg::Ref {
            text, font, size, ..
        } => (text, *font, *size),
        _ => return 0.0,
    };
    let Some(last) = text.chars().last() else {
        return 0.0;
    };
    let fraction = match last {
        '.' | ',' => 0.5,
        ':' | ';' | '!' | '?' | '…' => 0.4,
        ')' | ']' | '}' | '”' | '’' | '»' | '›' | '"' | '\'' => 0.35,
        '—' | '–' => 0.4,
        _ => return 0.0,
    };
    ctx.text_w(&last.to_string(), size, font) * fraction
}

/// Avance que puede colgar a la izquierda si la línea empieza con comillas
/// de apertura o una raya de diálogo. Solo se modifica la posición visual.
fn leading_optical_protrusion(ctx: &Ctx, word: &Word) -> f64 {
    let Some((text, font, size)) = word.segs.first().and_then(|seg| match seg {
        Seg::Txt { text, font, size }
        | Seg::Link {
            text, font, size, ..
        }
        | Seg::Ref {
            text, font, size, ..
        } => Some((text, *font, *size)),
        _ => None,
    }) else {
        return 0.0;
    };
    let Some(first) = text.chars().next() else {
        return 0.0;
    };
    let fraction = match first {
        '“' | '‘' | '„' | '‚' | '«' | '‹' | '"' | '\'' => 0.55,
        '—' | '–' => 0.35,
        _ => return 0.0,
    };
    ctx.text_w(&first.to_string(), size, font) * fraction
}

fn word_protrusion(ctx: &Ctx, word: &Word) -> f64 {
    word.segs
        .last()
        .map(|seg| punctuation_protrusion(ctx, seg))
        .unwrap_or(0.0)
}

struct WordSink {
    words: Vec<Word>,
    cur: Option<Word>,
}

impl WordSink {
    fn new() -> WordSink {
        WordSink {
            words: Vec::new(),
            cur: None,
        }
    }
    fn close(&mut self) {
        if let Some(w) = self.cur.take() {
            if !w.segs.is_empty() {
                self.words.push(w);
            }
        }
    }
    fn add(&mut self, seg: Seg, w: f64) {
        let c = self.cur.get_or_insert(Word {
            segs: Vec::new(),
            w: 0.0,
            chars: None,
            gap: None,
        });
        c.segs.push(seg);
        c.w += w;
    }
    fn add_text(&mut self, text: &str, font: Font, size: f64, ctx: &Ctx) {
        let mut first = true;
        for part in text.split(' ') {
            if !first {
                self.close();
            }
            first = false;
            if part.is_empty() {
                continue;
            }
            let w = ctx.text_w(part, size, font);
            // guionado: solo palabras de puras letras y suficientemente largas
            let chars = if hyphen::elegible(part) {
                Some(
                    part.chars()
                        .map(|c| Seg::Txt {
                            text: c.to_string(),
                            font,
                            size,
                        })
                        .collect(),
                )
            } else {
                None
            };
            let c = self.cur.get_or_insert(Word {
                segs: Vec::new(),
                w: 0.0,
                chars: None,
                gap: None,
            });
            c.segs.push(Seg::Txt {
                text: part.to_string(),
                font,
                size,
            });
            c.w += w;
            if let Some(cs) = chars {
                c.chars = Some(cs);
            }
        }
    }
}

fn small_caps_words(ctx: &Ctx, text: &str, font: Font, size: f64) -> Vec<Word> {
    let mut sink = WordSink::new();
    for character in text.chars() {
        if character.is_whitespace() {
            sink.close();
            continue;
        }
        let glyph_size = if character.is_lowercase() {
            size * 0.78
        } else {
            size
        };
        for uppercase in character.to_uppercase() {
            let text = uppercase.to_string();
            let width = ctx.text_w(&text, glyph_size, font);
            sink.add(
                Seg::Txt {
                    text,
                    font,
                    size: glyph_size,
                },
                width,
            );
        }
    }
    sink.close();
    for word in &mut sink.words {
        word.gap = Some((font, size));
    }
    sink.words
}

fn flat_text(ctx: &Ctx, inls: &[Inline], out: &mut String) {
    for i in inls {
        match i {
            Inline::Text(t) => out.push_str(t),
            Inline::Code(c) => out.push_str(c),
            Inline::Bold(v) | Inline::Italic(v) => flat_text(ctx, v, out),
            Inline::Link { text, .. } => flat_text(ctx, text, out),
            Inline::Interp {
                name, thousands, ..
            } => {
                let raw = ctx.values.get(name).map(|s| s.as_str()).unwrap_or("?");
                out.push_str(&doc::present(raw, *thousands));
            }
            Inline::Ref { label, .. } => {
                out.push_str(ctx.labels.get(label).map(|s| s.as_str()).unwrap_or(label));
            }
            Inline::Math { node, .. } => {
                out.push_str(&durero_doc::math::to_plain(node, ctx.values))
            }
            Inline::Footnote { content, .. } => flat_text(ctx, content, out),
            Inline::Cite { key, locator, .. } => {
                out.push_str(&doc::cite_display(
                    key,
                    locator,
                    ctx.template,
                    ctx.numbering,
                    &ctx.refs,
                ));
            }
        }
    }
}

fn words_of(
    ctx: &Ctx,
    inls: &[Inline],
    font: Font,
    size: f64,
    notes: &mut Vec<FootNote>,
) -> Vec<Word> {
    let mut sink = WordSink::new();
    walk_inlines(ctx, inls, font, size, &mut sink, notes);
    sink.close();
    sink.words
}

fn walk_inlines(
    ctx: &Ctx,
    inls: &[Inline],
    font: Font,
    size: f64,
    sink: &mut WordSink,
    notes: &mut Vec<FootNote>,
) {
    for inl in inls {
        match inl {
            Inline::Text(t) => sink.add_text(t, font, size, ctx),
            Inline::Code(c) => {
                let cs = size * 0.92;
                let code_font = ctx.mono_font.unwrap_or(Font::Helv);
                let w = ctx.text_w(c, cs, code_font);
                sink.add(
                    Seg::Txt {
                        text: c.clone(),
                        font: code_font,
                        size: cs,
                    },
                    w,
                );
            }
            Inline::Bold(v) => walk_inlines(ctx, v, font.family_bold(), size, sink, notes),
            Inline::Italic(v) => walk_inlines(ctx, v, font.family_italic(), size, sink, notes),
            Inline::Link { text, href } => {
                // enlace externo: mismo texto, pero cada tramo sabe su URL
                let mut tmp = WordSink::new();
                walk_inlines(ctx, text, font, size, &mut tmp, notes);
                tmp.close();
                for (wi, w) in tmp.words.into_iter().enumerate() {
                    if wi > 0 {
                        sink.close();
                    }
                    let segs: Vec<Seg> = w
                        .segs
                        .into_iter()
                        .map(|g| match g {
                            Seg::Txt { text, font, size } => Seg::Link {
                                text,
                                font,
                                size,
                                href: href.clone(),
                            },
                            other => other,
                        })
                        .collect();
                    let total: f64 = segs.iter().map(|g| seg_w(ctx, g)).sum();
                    for g in segs {
                        sink.add(g, 0.0);
                    }
                    if let Some(c) = sink.cur.as_mut() {
                        c.w = total;
                    }
                }
            }
            Inline::Interp {
                name, thousands, ..
            } => {
                let raw = ctx.values.get(name).map(|s| s.as_str()).unwrap_or("?");
                let shown = doc::present(raw, *thousands);
                sink.add_text(&shown, font, size, ctx);
            }
            Inline::Ref { label, .. } => {
                let shown = ctx
                    .labels
                    .get(label)
                    .cloned()
                    .unwrap_or_else(|| format!("\u{ab}{label}\u{bb}"));
                let w = ctx.text_w(&shown, size, font);
                sink.add(
                    Seg::Ref {
                        text: shown,
                        font,
                        size,
                        label: label.clone(),
                    },
                    w,
                );
            }
            Inline::Math { node, .. } => {
                let w = mathset::inline_width(node, ctx.values, size, &ctx.mf);
                sink.add(
                    Seg::Math {
                        node: node.clone(),
                        size,
                    },
                    w,
                );
            }
            Inline::Footnote { content, .. } => {
                let n = notes.len() as u32 + 1;
                let mut plain = String::new();
                flat_text(ctx, content, &mut plain);
                notes.push(FootNote {
                    num: n,
                    text: plain,
                });
                let ns = size * 0.72;
                let w = ctx.text_w(&format!("[{}]", n), ns, Font::Helv);
                sink.add(Seg::Note { n, size: ns }, w);
            }
            Inline::Cite { key, locator, .. } => {
                let shown = doc::cite_display(key, locator, ctx.template, ctx.numbering, &ctx.refs);
                sink.add_text(&shown, font, size, ctx);
            }
        }
    }
}

/// Rompe un flujo en líneas del ancho dado mediante coste global de raggedness
/// (Knuth–Plass simplificado). Con `justify`, reparte el sobrante entre los
/// huecos (tope de 2 espacios por hueco) — la última línea nunca se estira.
fn break_lines(
    ctx: &Ctx,
    words: &[Word],
    max_w: f64,
    lead: f64,
    justify: bool,
    space_w: f64,
) -> Vec<LineLay> {
    break_lines_narrow(ctx, words, max_w, lead, justify, space_w, &[])
}

/// Como `break_lines`, pero las líneas i < narrow.len() tienen `narrow[i]`
/// puntos menos de ancho (capitular, por ejemplo).
///
/// Guionado (RFC-0002): en columnas estrechas y con justificación, si una
/// palabra no cabe entera se prueba a cortarla por sílabas; el prefijo + guion
/// cierra la línea y el sufijo abre la siguiente. Nunca en títulos ni en líneas
/// sin justificar.
/// Ancho de las palabras de una línea (sin huecos ni justificación).
fn words_last_width(ws: &[Word]) -> f64 {
    ws.iter().map(|w| w.w).sum()
}
fn w_last_of(total: f64) -> f64 {
    total
}

/// Selecciona los saltos por programación dinámica con coste de raggedness
/// cuadrático (Knuth–Plass simplificado). Devuelve rangos `[inicio, fin)`.
/// El guionado angosto conserva su ruta específica para no perder puntos
/// silábicos que no coinciden con límites entre palabras.
fn dynamic_break_ranges(
    ctx: &Ctx,
    words: &[Word],
    line_w: f64,
    justify: bool,
    space_w: f64,
) -> Option<Vec<(usize, usize)>> {
    if words.is_empty() {
        return Some(Vec::new());
    }

    const LINE_PENALTY: f64 = 20.0;
    let n = words.len();
    let mut prefix = vec![0.0; n + 1];
    for (i, word) in words.iter().enumerate() {
        prefix[i + 1] = prefix[i] + word.w;
    }

    // best_nonfinal[k] cubre [0,k) con líneas que aún pueden extenderse;
    // el costo del último renglón se evalúa por separado para que tenga
    // comportamiento ragged-right aunque el párrafo esté justificado.
    let mut best_nonfinal = vec![f64::INFINITY; n];
    let mut previous = vec![None; n];
    best_nonfinal[0] = 0.0;
    let mut final_cost = f64::INFINITY;
    let mut final_start = None;

    for end in 1..=n {
        for start in (0..end).rev() {
            let prior = best_nonfinal[start];
            if !prior.is_finite() {
                continue;
            }
            let count = end - start;
            let gaps = count.saturating_sub(1);
            let natural = prefix[end] - prefix[start] + space_w * gaps as f64;
            let is_final = end == n;
            let protrusion = if justify && !is_final {
                word_protrusion(ctx, &words[end - 1])
            } else {
                0.0
            };
            let fitting = natural - protrusion;
            let overflow = (fitting - line_w).max(0.0);
            if overflow > 0.0 && count > 1 {
                // Al retroceder start, natural solo crece; no habrá otra opción
                // factible para este end.
                break;
            }
            let slack = (line_w - fitting).max(0.0);
            let badness = if overflow > 0.0 {
                10_000.0 + overflow * overflow * 100.0
            } else if justify && !is_final && gaps > 0 {
                let capacity = gaps as f64 * space_w.max(0.1);
                let ratio = slack / capacity;
                if ratio <= 2.0 {
                    100.0 * ratio.powi(3)
                } else {
                    1_000.0 + 100.0 * (ratio - 2.0).powi(2)
                }
            } else {
                100.0 * (slack / line_w.max(1.0)).powi(2)
            };
            let cost = prior + LINE_PENALTY + badness;
            if is_final {
                if cost < final_cost {
                    final_cost = cost;
                    final_start = Some(start);
                }
            } else if cost < best_nonfinal[end] {
                best_nonfinal[end] = cost;
                previous[end] = Some(start);
            }
        }
    }

    let mut end = n;
    let mut start = final_start?;
    let mut ranges = vec![(start, end)];
    while start > 0 {
        end = start;
        start = previous[end]?;
        ranges.push((start, end));
    }
    ranges.reverse();
    Some(ranges)
}

fn break_lines_narrow(
    ctx: &Ctx,
    words: &[Word],
    max_w: f64,
    lead: f64,
    justify: bool,
    space_w: f64,
    narrow: &[f64],
) -> Vec<LineLay> {
    let mut out: Vec<LineLay> = Vec::new();
    let mut lines_words: Vec<Vec<Word>> = Vec::new();
    let mut cur: Vec<Word> = Vec::new();
    let mut cur_w = 0.0f64;
    let width_of = |line_no: usize| max_w - narrow.get(line_no).copied().unwrap_or(0.0);
    let hyphenation = justify && max_w < 330.0;

    /// Da forma a una línea: posiciones x de cada tramo y justificación.
    fn make_line(
        ctx: &Ctx,
        cur: &[Word],
        cur_w: f64,
        line_w: f64,
        justify: bool,
        space_w: f64,
        lead: f64,
    ) -> LineLay {
        let gaps = cur.len().saturating_sub(1);
        let protrusion = if justify {
            cur.last()
                .map(|word| word_protrusion(ctx, word))
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let extra = if justify && gaps > 0 {
            ((line_w - cur_w + protrusion) / gaps as f64).clamp(0.0, space_w * 2.0)
        } else {
            0.0
        };
        let mut spans: Vec<(f64, Seg)> = Vec::new();
        let mut x = cur
            .first()
            .map(|word| -leading_optical_protrusion(ctx, word))
            .unwrap_or(0.0);
        for (i, w) in cur.iter().enumerate() {
            for seg in &w.segs {
                let sw = seg_w(ctx, seg);
                spans.push((x, seg.clone()));
                x += sw;
            }
            if i + 1 < cur.len() {
                let (mut font, mut size) = w.gap.unwrap_or_else(|| {
                    w.segs
                        .last()
                        .map(|seg| match seg {
                            Seg::Txt { font, size, .. }
                            | Seg::Link { font, size, .. }
                            | Seg::Ref { font, size, .. }
                            | Seg::Space { font, size } => (*font, *size),
                            Seg::Math { size, .. } | Seg::Note { size, .. } => {
                                (ctx.p.body_font, *size)
                            }
                        })
                        .unwrap_or((ctx.p.body_font, ctx.p.body_size))
                });
                // Una palabra de código mide con Mono, pero el espacio que la
                // separa de la prosa debe conservar el ancho de espacio corporal.
                if matches!(font, Font::Courier | Font::TemplateMono) {
                    font = ctx.p.body_font;
                    size = ctx.p.body_size;
                }
                let space = Seg::Space { font, size };
                let space_width = seg_w(ctx, &space);
                spans.push((x, space));
                x += space_width + extra;
            }
        }
        LineLay {
            spans,
            h: lead,
            tracking_pt: ctx.p.tracking_pt,
        }
    }

    #[allow(clippy::too_many_arguments)] // accumulator state is intentionally explicit
    fn flush(
        ctx: &Ctx,
        cur: &mut Vec<Word>,
        cur_w: &mut f64,
        out: &mut Vec<LineLay>,
        words_out: &mut Vec<Vec<Word>>,
        lead: f64,
        justify: bool,
        space_w: f64,
        line_w: f64,
    ) {
        if cur.is_empty() {
            return;
        }
        out.push(make_line(ctx, cur, *cur_w, line_w, justify, space_w, lead));
        words_out.push(std::mem::take(cur));
        *cur_w = 0.0;
    }

    /// Corta `w` en (cabecera+guion, cola) si algún punto de sílaba cabe en lo
    /// que queda de línea. Devuelve None si no cabe ningún corte.
    fn try_hyphen(w: &Word, avail: f64, ctx: &Ctx) -> Option<(Word, Word)> {
        let chars = w.chars.as_ref()?;
        let mut full = String::new();
        for seg in &w.segs {
            match seg {
                Seg::Txt { text, .. } => full.push_str(text),
                _ => return None,
            }
        }
        let (font, size) = match chars.first()? {
            Seg::Txt { font, size, .. } => (*font, *size),
            _ => return None,
        };
        let pts = hyphen::puntos(&full);
        let dash_w = ctx.text_w("-", size, font);
        let mut best: Option<usize> = None;
        for &p in &pts {
            let head = &full[..p];
            let hw = ctx.text_w(head, size, font) + dash_w;
            if hw <= avail {
                best = Some(p);
            } else {
                break;
            }
        }
        let p = best?;
        let head = &full[..p];
        let tail = &full[p..];
        let dash = Seg::Txt {
            text: "-".to_string(),
            font,
            size,
        };
        let mut hw_word = Word {
            segs: head
                .chars()
                .map(|c| Seg::Txt {
                    text: c.to_string(),
                    font,
                    size,
                })
                .collect(),
            w: ctx.text_w(head, size, font) + dash_w,
            chars: None,
            gap: w.gap,
        };
        hw_word.segs.push(dash);
        let tail_word = Word {
            segs: vec![Seg::Txt {
                text: tail.to_string(),
                font,
                size,
            }],
            w: ctx.text_w(tail, size, font),
            gap: w.gap,
            chars: Some(
                tail.chars()
                    .map(|c| Seg::Txt {
                        text: c.to_string(),
                        font,
                        size,
                    })
                    .collect(),
            ),
        };
        let _ = ctx;
        Some((hw_word, tail_word))
    }

    if narrow.is_empty() && !hyphenation {
        let ranges = dynamic_break_ranges(ctx, words, max_w, justify, space_w)
            .expect("a single word always provides a line-break path");
        for (line_index, (start, end)) in ranges.iter().copied().enumerate() {
            let line_words = words[start..end].to_vec();
            let natural =
                words_last_width(&line_words) + space_w * line_words.len().saturating_sub(1) as f64;
            out.push(make_line(
                ctx,
                &line_words,
                natural,
                max_w,
                justify && line_index + 1 < ranges.len(),
                space_w,
                lead,
            ));
            lines_words.push(line_words);
        }
    } else {
        for w in words {
            let gap = if cur.is_empty() { 0.0 } else { space_w };
            let line_w = width_of(out.len());
            let fitting_width = w.w
                - if justify {
                    word_protrusion(ctx, w)
                } else {
                    0.0
                };
            if !cur.is_empty() && cur_w + gap + fitting_width > line_w {
                if hyphenation && !cur.is_empty() {
                    let avail = line_w - cur_w - gap;
                    if let Some((head, tail)) = try_hyphen(w, avail, ctx) {
                        cur_w += gap + head.w;
                        cur.push(head);
                        flush(
                            ctx,
                            &mut cur,
                            &mut cur_w,
                            &mut out,
                            &mut lines_words,
                            lead,
                            justify,
                            space_w,
                            line_w,
                        );
                        let tw = tail.w;
                        cur.push(tail);
                        cur_w = tw;
                        continue;
                    }
                }
                flush(
                    ctx,
                    &mut cur,
                    &mut cur_w,
                    &mut out,
                    &mut lines_words,
                    lead,
                    justify,
                    space_w,
                    line_w,
                );
                cur.push(w.clone());
                cur_w = w.w;
            } else {
                cur.push(w.clone());
                cur_w += gap + w.w;
            }
        }
        if !cur.is_empty() {
            let line_w = width_of(out.len());
            flush(
                ctx,
                &mut cur,
                &mut cur_w,
                &mut out,
                &mut lines_words,
                lead,
                false,
                space_w,
                line_w,
            );
        }
    }

    // TIP-11: control de la línea final huérfana (runt). Si la última línea se
    // queda con dos palabras o menos y la anterior tiene ≥ 3, se le pasa la última
    // palabra de la anterior y se rehacen las dos.
    if lines_words.len() >= 2 {
        let last = lines_words.len() - 1;
        let runt = lines_words[last].len() <= 2;
        let prev_big = lines_words[last - 1].len() >= 3;
        if runt && prev_big {
            // solo si la palabra cabe de verdad en la última línea
            let moved_w = words_last_width(&lines_words[last - 1]);
            let fits = if lines_words[last].is_empty() {
                moved_w <= width_of(last)
            } else {
                w_last_of(words_last_width(&lines_words[last])) + space_w + moved_w
                    <= width_of(last)
            };
            if fits {
                if let Some(moved) = lines_words[last - 1].pop() {
                    lines_words[last].insert(0, moved);
                    let w_prev: f64 = {
                        let ws = &lines_words[last - 1];
                        ws.iter().map(|w| w.w).sum::<f64>()
                            + space_w * (ws.len().saturating_sub(1)) as f64
                    };
                    let w_last: f64 = {
                        let ws = &lines_words[last];
                        ws.iter().map(|w| w.w).sum::<f64>()
                            + space_w * (ws.len().saturating_sub(1)) as f64
                    };
                    out[last - 1] = make_line(
                        ctx,
                        &lines_words[last - 1],
                        w_prev,
                        width_of(last - 1),
                        justify,
                        space_w,
                        lead,
                    );
                    out[last] = make_line(
                        ctx,
                        &lines_words[last],
                        w_last,
                        width_of(last),
                        false,
                        space_w,
                        lead,
                    );
                }
            }
        }
    }
    out
}

// ============================================================================
// elementos de página
// ============================================================================

#[derive(Clone)]
struct DropCap {
    text: String,
    font: Font,
    size: f64,
    color: Color,
}

#[derive(Clone)]
struct MathEl {
    glyphs: Vec<mathset::Glyph>,
    bars: Vec<mathset::Bar>,
    x: f64,
    w: f64,
    height: f64, // sobre la línea base
    depth: f64,
    num: Option<String>,
}

/// PDF-09: papel estructural de una línea para el árbol lógico (Tagged PDF).
#[derive(Clone, Copy, PartialEq)]
enum Tag {
    P,
    H(u8),
    Fig,
    TH,
    TD,
}

impl Tag {
    fn name(self) -> &'static str {
        match self {
            Tag::P => "P",
            Tag::H(1) => "H1",
            Tag::H(2) => "H2",
            Tag::H(_) => "H3",
            Tag::Fig => "Figure",
            Tag::TH => "TH",
            Tag::TD => "TD",
        }
    }
}

#[derive(Clone)]
enum El {
    Line {
        spans: Vec<(f64, Seg)>,
        h: f64,
        size: f64,
        tracking_pt: f64,
        gap: f64,
        color: Option<Color>,
        background: Option<(Color, f64)>,
        drop: Option<DropCap>,
        tag: Tag,
    },
    Math {
        m: MathEl,
        gap: f64,
    },
    Img {
        idx: usize,
        x: f64,
        w: f64,
        h: f64,
        gap: f64,
    },
    Rule {
        x: f64,
        w: f64,
        h: f64,
        color: Color,
        gap: f64,
    },
    VSpace(f64),
    /// delimitan bloques que deben mantenerse juntos al paginar cuando caben
    KeepTogetherStart,
    KeepTogetherEnd,
    /// penaliza un salto tras el título si no quedarían N líneas de contenido.
    KeepWithNextLines(u8),
    /// salto explícito de página (usado por la plantilla slides)
    PageBreak,
    /// cambio explícito al comienzo de una columna
    ColumnStart(u8),
    /// comienzo/fin de un bloque que ocupa toda la retícula multicolumna
    ColumnSpanStart,
    /// comienzo de un bloque que cubre un tramo contiguo de la retícula
    ColumnSpanRangeStart {
        column: u8,
        span: u8,
    },
    ColumnSpanEnd,
    TableHeaderStart,
    TableBodyStart,
    TableEnd,
    /// ancla invisible (etiqueta de sección/ecuación/figura) para `{ref}` y bookmarks
    Anchor {
        key: String,
    },
}

struct Flow {
    els: Vec<El>,
    geo: Geo,
    /// fondo de página (portada)
    bg: Option<Color>,
    /// esta corriente empieza en una página nueva
    new_page_before: bool,
    /// y (desde arriba) del primer bloque de la página donde arranca
    top: Option<f64>,
    /// corriente de portada: sin folio ni cabecera
    cover: bool,
}

// ============================================================================
// construcción: bloques → elementos
// ============================================================================

struct Out {
    els: Vec<El>,
}

impl Out {
    fn new() -> Out {
        Out { els: Vec::new() }
    }
    fn push(&mut self, el: El) {
        self.els.push(el);
    }
    fn vspace(&mut self, h: f64) {
        if h > 0.0 {
            self.els.push(El::VSpace(h));
        }
    }
    fn rule(&mut self, x: f64, w: f64, h: f64, color: Color) {
        self.els.push(El::Rule {
            x,
            w,
            h,
            color,
            gap: 0.0,
        });
    }
    fn anchor(&mut self, key: &str) {
        self.els.push(El::Anchor {
            key: key.to_string(),
        });
    }
    fn total_h(&self) -> f64 {
        self.els
            .iter()
            .map(|e| match e {
                El::Line { h, gap, .. } => h + gap,
                El::Math { m, gap } => m.height + m.depth + gap,
                El::Img { h, gap, .. } => h + gap,
                El::Rule { h, gap, .. } => h + gap,
                El::VSpace(v) => *v,
                El::KeepTogetherStart | El::KeepTogetherEnd | El::KeepWithNextLines(_) => 0.0,
                El::PageBreak
                | El::TableHeaderStart
                | El::TableBodyStart
                | El::TableEnd
                | El::ColumnStart(_)
                | El::ColumnSpanStart
                | El::ColumnSpanRangeStart { .. }
                | El::ColumnSpanEnd
                | El::Anchor { .. } => 0.0,
            })
            .sum()
    }
}

// ============================================================================
// notas al pie: altura del bloque y dibujo
// ============================================================================

const NOTE_SIZE: f64 = 7.8;
const NOTE_LEAD: f64 = 9.8;

fn note_lines(_ctx: &Ctx, n: &FootNote, max_w: f64) -> Vec<String> {
    let full = format!("{}.  {}", n.num, n.text);
    wrap_plain(&full, NOTE_SIZE, Font::Helv, max_w)
}

fn wrap_plain(text: &str, size: f64, font: Font, max_w: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", cur, word)
        };
        if fonts::text_w(&cand, size, font) <= max_w || cur.is_empty() {
            cur = cand;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn notes_block_height(ctx: &Ctx, nums: &[u32], notes: &[FootNote]) -> f64 {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut h = 10.0 + 0.8 + 4.0;
    for num in nums {
        if let Some(n) = notes.iter().find(|n| n.num == *num) {
            h += note_lines(ctx, n, cw - 6.0).len() as f64 * NOTE_LEAD;
        }
    }
    h + 4.0
}

// ============================================================================
// serialización
// ============================================================================

fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0F) as usize] as char);
    }
    out
}

/// Cadena PDF Unicode como cadena hexadecimal UTF-16BE con BOM.
fn pdf_utf16_hex(text: &str) -> String {
    let mut bytes = vec![0xFE, 0xFF];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_be_bytes());
    }
    format!("<{}>", hex_bytes(&bytes))
}

fn push_type0_font_objs(
    objs: &mut Vec<Vec<u8>>,
    base: usize,
    subset: &subset::Subset,
    cmap: &cid::CidMap,
) {
    let base_name = format!("{}+{}", subset.tag, subset.ps_name);
    objs.push(
        format!(
            "<</Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R>>",
            base_name, base + 5, base + 3
        )
        .into_bytes(),
    );
    objs.push(
        format!(
            "<</Type /FontDescriptor /FontName /{} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {} 0 R>>",
            base_name, subset.bbox[0], subset.bbox[1], subset.bbox[2], subset.bbox[3], subset.ascent, subset.descent, subset.cap_height, base + 2
        )
        .into_bytes(),
    );
    let packed_font = zlib::compress(&subset.bytes);
    let mut font_file = Vec::new();
    font_file.extend_from_slice(
        format!(
            "<</Length1 {} /Filter /FlateDecode /Length {}>>\nstream\n",
            subset.bytes.len(),
            packed_font.len()
        )
        .as_bytes(),
    );
    font_file.extend_from_slice(&packed_font);
    font_file.extend_from_slice(b"\nendstream");
    objs.push(font_file);

    let unicode_cmap = cmap.to_unicode_cmap();
    let packed_unicode = zlib::compress(unicode_cmap.as_bytes());
    let mut unicode_obj = Vec::new();
    unicode_obj.extend_from_slice(
        format!(
            "<</Type /CMap /CMapName /Durero-Identity-UCS /Filter /FlateDecode /Length {}>>\nstream\n",
            packed_unicode.len()
        )
        .as_bytes(),
    );
    unicode_obj.extend_from_slice(&packed_unicode);
    unicode_obj.extend_from_slice(b"\nendstream");
    objs.push(unicode_obj);

    let packed_cid_gid = zlib::compress(&cmap.cid_to_gid_stream());
    let mut cid_gid_obj = Vec::new();
    cid_gid_obj.extend_from_slice(
        format!(
            "<</Filter /FlateDecode /Length {}>>\nstream\n",
            packed_cid_gid.len()
        )
        .as_bytes(),
    );
    cid_gid_obj.extend_from_slice(&packed_cid_gid);
    cid_gid_obj.extend_from_slice(b"\nendstream");
    objs.push(cid_gid_obj);

    objs.push(
        format!(
            "<</Type /Font /Subtype /CIDFontType2 /BaseFont /{} /CIDSystemInfo <</Registry (Adobe) /Ordering (Identity) /Supplement 0>> /FontDescriptor {} 0 R /DW 1000 /W {} /CIDToGIDMap {} 0 R>>",
            base_name, base + 1, cmap.widths_array(), base + 4
        )
        .into_bytes(),
    );
}

#[derive(Clone, Debug)]
struct UnicodeTextOp {
    marker: String,
    font: Font,
    synthetic_bold: bool,
    size: f64,
    color: Color,
    x: f64,
    y: f64,
    tracking_pt: f64,
    text: String,
}

fn replace_bytes(buffer: &mut Vec<u8>, needle: &[u8], replacement: &[u8]) -> bool {
    let Some(start) = buffer
        .windows(needle.len())
        .position(|window| window == needle)
    else {
        return false;
    };
    buffer.splice(start..start + needle.len(), replacement.iter().copied());
    true
}

fn actual_text_line(
    spans: &[(f64, Seg)],
    drop: Option<&DropCap>,
    roles: Option<&RoleFonts>,
    tracking_pt: f64,
) -> Option<String> {
    let mut actual = drop.map_or_else(String::new, |cap| cap.text.clone());
    let mut previous_right: Option<f64> = None;
    for (x, segment) in spans {
        let (text, width) = match segment {
            Seg::Space { .. } => {
                actual.push(' ');
                previous_right = None;
                continue;
            }
            Seg::Txt { text, font, size }
            | Seg::Link {
                text, font, size, ..
            }
            | Seg::Ref {
                text, font, size, ..
            } => (
                text.as_str(),
                tracked_text_w(roles, text, *size, *font, tracking_pt),
            ),
            Seg::Note { n, size } => {
                let text = format!("[{n}]");
                let width = tracked_text_w(roles, &text, *size, Font::Helv, tracking_pt);
                if actual.chars().last().is_some_and(|ch| !ch.is_whitespace())
                    && previous_right.is_some_and(|right| *x - right > 0.5)
                {
                    actual.push(' ');
                }
                actual.push_str(&text);
                previous_right = Some(*x + width);
                continue;
            }
            Seg::Math { .. } => return None,
        };
        if actual.chars().last().is_some_and(|ch| !ch.is_whitespace())
            && !text.chars().next().is_some_and(char::is_whitespace)
            && previous_right.is_some_and(|right| *x - right > 0.5)
        {
            actual.push(' ');
        }
        actual.push_str(text);
        previous_right = Some(*x + width);
    }
    (!actual.is_empty()).then_some(actual)
}

#[allow(clippy::too_many_arguments)]
fn draw_text_span(
    stream: &mut Stream,
    unicode_mode: bool,
    roles: Option<&RoleFonts>,
    previous_right: &mut Option<f64>,
    font: Font,
    size: f64,
    color: Color,
    x: f64,
    y: f64,
    tracking_pt: f64,
    text: &str,
) {
    let font = role_font_for(roles, font);
    let needs_space = unicode_mode
        && !matches!(font, Font::Symbol | Font::Courier)
        && !text.chars().next().is_some_and(char::is_whitespace)
        && previous_right.is_some_and(|right| x - right > 0.5);
    if needs_space {
        let space_width = tracked_text_w(roles, " ", size, font, tracking_pt);
        stream.text_with_tracking(
            font,
            size,
            color,
            x - space_width,
            y,
            tracking_pt,
            &format!(" {text}"),
        );
    } else {
        stream.text_with_tracking(font, size, color, x, y, tracking_pt, text);
    }
    *previous_right = Some(x + tracked_text_w(roles, text, size, font, tracking_pt));
}

pub fn render(doc: &Document, values: &BTreeMap<String, String>, numbering: &Numbering) -> Vec<u8> {
    render_with_dir(doc, values, numbering, None)
}

pub fn render_with_dir(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
) -> Vec<u8> {
    render_with(doc, values, numbering, base_dir, None)
}

/// Como `render_with_dir`, con la opción TIP-34 de incrustar una fuente
/// TrueType (`.ttf`) del sistema subseada para todo el texto.
pub fn render_with(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
    ttf_path: Option<&Path>,
) -> Vec<u8> {
    render_with_theme(doc, values, numbering, base_dir, ttf_path, false)
}

/// Igual que `render_with`, aplicando el tema oscuro a la paleta y al fondo.
pub fn render_with_theme(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
    ttf_path: Option<&Path>,
    dark: bool,
) -> Vec<u8> {
    render_with_layout(doc, values, numbering, base_dir, ttf_path, dark, None, None)
}

/// Render con tema y tamaño de página explícito en puntos PDF.
#[allow(clippy::too_many_arguments)] // public compatibility API kept stable
pub fn render_with_layout(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
    ttf_path: Option<&Path>,
    dark: bool,
    page_size: Option<(f64, f64)>,
    margin: Option<f64>,
) -> Vec<u8> {
    render_with_style(
        doc,
        values,
        numbering,
        base_dir,
        ttf_path,
        dark,
        page_size,
        margin,
        &StyleOverrides::default(),
    )
}

/// Como [`render_with_layout`], aplicando tokens de página y paleta ya validados.
#[allow(clippy::too_many_arguments)]
pub fn render_with_style(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
    ttf_path: Option<&Path>,
    dark: bool,
    page_size: Option<(f64, f64)>,
    margin: Option<f64>,
    style: &StyleOverrides,
) -> Vec<u8> {
    let legacy = ttf_path.and_then(|path| ttf::Ttf::open(path).ok());
    render_core(
        doc,
        values,
        numbering,
        base_dir,
        dark,
        page_size,
        margin,
        style,
        legacy.as_ref(),
        None,
        None,
        None,
    )
    .unwrap_or_default()
}

/// Renderiza con una cadena ordenada de fuentes TrueType locales. La primera
/// fuente con cobertura válida se usa por carácter; no descarga ni normaliza.
pub fn render_with_font_chain(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
    fonts: &[&[u8]],
) -> Result<Vec<u8>, String> {
    if fonts.is_empty() {
        return Err("la cadena de fuentes Unicode requiere una fuente primaria".into());
    }
    let parsed = fonts
        .iter()
        .map(|bytes| ttf::Ttf::parse(bytes))
        .collect::<Result<Vec<_>, _>>()?;
    render_core(
        doc,
        values,
        numbering,
        base_dir,
        false,
        None,
        None,
        &StyleOverrides::default(),
        None,
        Some(&parsed),
        None,
        None,
    )
}

/// Renderiza con activos locales `.durt` ya resueltos. `--ttf` explícito tiene
/// prioridad; sus errores se devuelven, nunca se degradan silenciosamente.
#[allow(clippy::too_many_arguments)]
pub fn render_with_style_and_fonts(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
    ttf_path: Option<&Path>,
    dark: bool,
    page_size: Option<(f64, f64)>,
    margin: Option<f64>,
    style: &StyleOverrides,
    fonts: LocalFontBytes<'_>,
) -> Result<Vec<u8>, String> {
    render_with_style_and_fonts_and_report(
        doc, values, numbering, base_dir, ttf_path, dark, page_size, margin, style, fonts, None,
    )
}

/// Como `render_with_style_and_fonts`, con un apéndice de informe opcional
/// que empieza en una página nueva y se limita al PDF.
#[allow(clippy::too_many_arguments)]
pub fn render_with_style_and_fonts_and_report(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
    ttf_path: Option<&Path>,
    dark: bool,
    page_size: Option<(f64, f64)>,
    margin: Option<f64>,
    style: &StyleOverrides,
    fonts: LocalFontBytes<'_>,
    report: Option<&[String]>,
) -> Result<Vec<u8>, String> {
    let legacy = ttf_path.map(ttf::Ttf::open).transpose()?;
    if let Some(legacy) = legacy.as_ref() {
        return render_core(
            doc,
            values,
            numbering,
            base_dir,
            dark,
            page_size,
            margin,
            style,
            Some(legacy),
            None,
            None,
            report,
        );
    }
    let roles = RoleFonts::parse(fonts)?;
    render_core(
        doc,
        values,
        numbering,
        base_dir,
        dark,
        page_size,
        margin,
        style,
        None,
        None,
        Some(&roles),
        report,
    )
}

fn body_els_with_verification_report(
    doc: &Document,
    ctx: &Ctx,
    notes: &mut Vec<FootNote>,
    images: &mut Vec<img::Image>,
    base_dir: Option<&Path>,
    report: Option<&[String]>,
) -> flow::BodyElements {
    let mut body = body_els(doc, ctx, notes, images, base_dir);
    let Some(report) = report else {
        return body;
    };

    let mut report_doc = Document {
        template: doc.template,
        ..Document::default()
    };
    let title = vec![Inline::Bold(vec![Inline::Text(
        "Informe de verificación".into(),
    )])];
    report_doc.blocks.push(Block::Paragraph(doc::Paragraph {
        content: title,
        theorem: None,
        span: doc::Span { line: 0, col: 0 },
    }));
    for text in report {
        report_doc.blocks.push(Block::Paragraph(doc::Paragraph {
            content: vec![Inline::Text(text.clone())],
            theorem: None,
            span: doc::Span { line: 0, col: 0 },
        }));
    }
    let mut appendix = body_els(&report_doc, ctx, notes, images, base_dir);
    body.body.push(El::PageBreak);
    body.body.append(&mut appendix.body);
    body.unsupported_regions
        .extend(appendix.unsupported_regions);
    body.unsupported_placements
        .extend(appendix.unsupported_placements);
    body
}

#[allow(clippy::too_many_arguments)]
fn render_core(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
    base_dir: Option<&Path>,
    dark: bool,
    page_size: Option<(f64, f64)>,
    margin: Option<f64>,
    style: &StyleOverrides,
    legacy_ttf: Option<&ttf::Ttf>,
    font_chain: Option<&[ttf::Ttf]>,
    role_fonts: Option<&RoleFonts>,
    verification_report: Option<&[String]>,
) -> Result<Vec<u8>, String> {
    let mut p = resolved_params(doc.template, dark, page_size, margin, style);
    let mf = if p.body_font.family_regular() == Font::Helv {
        MathFonts::sans()
    } else {
        MathFonts::serif()
    };
    if role_fonts.and_then(|roles| roles.body.first()).is_some() {
        p.body_font = Font::TemplateBody;
    }
    let ctx = Ctx {
        values,
        labels: &numbering.labels,
        p: &p,
        mf,
        refs: doc::reference_map(doc),
        numbering,
        template: doc.template,
        heading_font: role_fonts
            .and_then(|roles| roles.heading.first())
            .map(|_| Font::TemplateHeading),
        caption_font: role_fonts
            .and_then(|roles| roles.caption.first())
            .map(|_| Font::TemplateCaption),
        mono_font: role_fonts
            .and_then(|roles| roles.mono.first())
            .map(|_| Font::TemplateMono),
        role_fonts,
        style_within: None,
        style_occurrence: 0,
        style_is_last: false,
    };
    let mut notes: Vec<FootNote> = Vec::new();
    let mut images: Vec<img::Image> = Vec::new();

    // ---- corrientes (flows) ------------------------------------------------
    let body_geo = p.geo;
    let mut flows: Vec<Flow> = Vec::new();
    let mut cover_extra: Option<Vec<El>> = None;
    let mut article_head_len: Option<usize> = None;
    if p.cover {
        let cgeo = cover_geo(&p);
        let cover_style = p.design.resolve_style(StyleContext {
            component: "cover",
            label: None,
            heading_level: None,
            within: None,
            occurrence: 1,
            is_last: true,
        });
        let cover_background = cover_style
            .properties
            .get("background")
            .and_then(value_color)
            .unwrap_or((0.945, 0.925, 0.885));
        let routed = body_els_with_verification_report(
            doc,
            &ctx,
            &mut notes,
            &mut images,
            base_dir,
            verification_report,
        );
        if let Some(region) = routed.unsupported_regions.first() {
            return Err(format!(
                "placement a region.{region} todavía no tiene un flujo de texto PDF"
            ));
        }
        if let Some(placement) = routed.unsupported_placements.first() {
            return Err(format!(
                "placement {placement} aún no es compatible con el flujo PDF"
            ));
        }
        cover_extra = Some(routed.cover.clone());
        let cover_content = cover_els(doc, &ctx, numbering, routed.cover, None);
        flows.push(Flow {
            els: cover_content,
            geo: cgeo,
            bg: Some(cover_background),
            new_page_before: true,
            top: None,
            cover: true,
        });
        flows.push(Flow {
            els: routed.body,
            geo: body_geo,
            bg: None,
            new_page_before: true,
            top: None,
            cover: false,
        });
    } else if p.ieee {
        let fgeo = Geo {
            page_w: p.geo.page_w,
            page_h: p.geo.page_h,
            columns: 1,
            gutter: 0.0,
            ml: p.geo.ml,
            mr: p.geo.mr,
            mt: p.geo.mt,
            mb: p.geo.mb,
        };
        let head = ieee_head_els(doc, &ctx);
        // altura de la cabecera para saber dónde empieza el cuerpo
        let head_h: f64 = head
            .iter()
            .map(|e| match e {
                El::Line { h, gap, .. } => h + gap,
                El::VSpace(v) => *v,
                El::Rule { h, gap, .. } => h + gap,
                _ => 0.0,
            })
            .sum();
        let top_body = p.geo.page_h - p.geo.mt - head_h;
        flows.push(Flow {
            els: head,
            geo: fgeo,
            bg: None,
            new_page_before: true,
            top: None,
            cover: false,
        });
        let routed = body_els_with_verification_report(
            doc,
            &ctx,
            &mut notes,
            &mut images,
            base_dir,
            verification_report,
        );
        if let Some(region) = routed.unsupported_regions.first() {
            return Err(format!(
                "placement a region.{region} todavía no tiene un flujo de texto PDF"
            ));
        }
        if let Some(placement) = routed.unsupported_placements.first() {
            return Err(format!(
                "placement {placement} aún no es compatible con el flujo PDF"
            ));
        }
        flows.push(Flow {
            els: routed.body,
            geo: body_geo,
            bg: None,
            new_page_before: false,
            top: Some(top_body),
            cover: false,
        });
    } else {
        let (head, body_start_els) = match doc.template {
            Template::Apa => (apa_head_els(doc, &ctx), true),
            Template::Book => (book_head_els(doc, &ctx), true),
            _ => (article_head_els(doc, &ctx, numbering, None), true),
        };
        let _ = body_start_els;
        let mut all = head;
        if doc.template == Template::Book {
            // en libro, el índice va en su propia página tras la portadilla
            let toc = book_toc_els(doc, &ctx, numbering);
            if !toc.is_empty() {
                flows.push(Flow {
                    els: all,
                    geo: body_geo,
                    bg: None,
                    new_page_before: true,
                    top: None,
                    cover: false,
                });
                flows.push(Flow {
                    els: toc,
                    geo: body_geo,
                    bg: None,
                    new_page_before: true,
                    top: None,
                    cover: false,
                });
                all = Vec::new();
            }
        }
        let mut routed = body_els_with_verification_report(
            doc,
            &ctx,
            &mut notes,
            &mut images,
            base_dir,
            verification_report,
        );
        if let Some(region) = routed.unsupported_regions.first() {
            return Err(format!(
                "placement a region.{region} todavía no tiene un flujo de texto PDF"
            ));
        }
        if let Some(placement) = routed.unsupported_placements.first() {
            return Err(format!(
                "placement {placement} aún no es compatible con el flujo PDF"
            ));
        }
        let mut body = all;
        if !matches!(doc.template, Template::Apa | Template::Book) {
            article_head_len = Some(body.len());
        }
        body.append(&mut routed.body);
        flows.push(Flow {
            els: body,
            geo: body_geo,
            bg: None,
            new_page_before: true,
            top: None,
            cover: false,
        });
    }

    // ---- paginar con reserva de notas (punto fijo, hasta 4 pasadas) --------
    let mut reserve: BTreeMap<usize, f64> = BTreeMap::new();
    let mut note_page: BTreeMap<u32, usize> = BTreeMap::new();
    let mut anchors: BTreeMap<String, AnchorPos> = BTreeMap::new();
    let mut pages: Vec<Page> = Vec::new();
    for _ in 0..4 {
        pages = paginate(&flows, &reserve, &mut note_page, &mut anchors);
        let mut new_reserve: BTreeMap<usize, f64> = BTreeMap::new();
        for (pi, _) in pages.iter().enumerate() {
            let mut nums: Vec<u32> = note_page
                .iter()
                .filter(|(_, v)| **v == pi)
                .map(|(k, _)| *k)
                .collect();
            nums.sort_unstable();
            if !nums.is_empty() {
                new_reserve.insert(pi, notes_block_height(&ctx, &nums, &notes));
            }
        }
        if new_reserve == reserve {
            break;
        }
        reserve = new_reserve;
    }
    // Con las anclas físicas conocidas, reconstruye el índice de la portada
    // con folios y enlaces internos. El ancho extra no añade líneas; se vuelve
    // a paginar para que los destinos correspondan al artefacto final.
    if let Some(extra) = cover_extra {
        let toc_pages: BTreeMap<String, usize> = numbering
            .toc
            .iter()
            .filter_map(|entry| {
                anchors
                    .get(&entry.anchor)
                    .map(|position| (entry.anchor.clone(), position.page + 1))
            })
            .collect();
        if let Some(cover) = flows.first_mut() {
            cover.els = cover_els(doc, &ctx, numbering, extra, Some(&toc_pages));
            pages = paginate(&flows, &reserve, &mut note_page, &mut anchors);
        }
    } else if let Some(head_len) = article_head_len {
        let toc_pages: BTreeMap<String, usize> = numbering
            .toc
            .iter()
            .filter_map(|entry| {
                anchors
                    .get(&entry.anchor)
                    .map(|position| (entry.anchor.clone(), position.page + 1))
            })
            .collect();
        let new_head = article_head_els(doc, &ctx, numbering, Some(&toc_pages));
        if let Some(first_flow) = flows.first_mut() {
            first_flow.els.splice(0..head_len, new_head);
            pages = paginate(&flows, &reserve, &mut note_page, &mut anchors);
        }
    }
    // notas por página definitivas
    let mut nums: Vec<Vec<u32>> = vec![Vec::new(); pages.len()];
    for (n, pi) in &note_page {
        if *pi < nums.len() {
            nums[*pi].push(*n);
        }
    }
    for v in nums.iter_mut() {
        v.sort_unstable();
    }

    emitter::emit(
        doc, &p, &ctx, &pages, &nums, &notes, &images, &anchors, legacy_ttf, font_chain, role_fonts,
    )
}

/// Cuentas de salud tipográfica de un documento compuesto.
#[derive(Clone, Debug, Default)]
pub struct TypographyReport {
    pub pages: usize,
    pub lines: usize,
    /// líneas terminadas en guion (guionado aplicado)
    pub hyphenated: usize,
    /// líneas con una sola palabra (viudas/huérfanas de composición)
    pub runts: usize,
    /// líneas justificadas con un solo hueco (estiración forzada)
    pub tight_justified: usize,
}

/// Recorre las páginas ya paginadas y mide (TIP-16). No cambia el PDF: solo
/// informa. Se usa desde `durero --typography-report`.
pub fn typography_report(
    doc: &Document,
    values: &BTreeMap<String, String>,
    numbering: &Numbering,
) -> TypographyReport {
    let p = params(doc.template);
    let mf = if p.body_font.family_regular() == Font::Helv {
        MathFonts::sans()
    } else {
        MathFonts::serif()
    };
    let ctx = Ctx {
        values,
        labels: &numbering.labels,
        p: &p,
        refs: doc::reference_map(doc),
        numbering,
        template: doc.template,
        heading_font: None,
        caption_font: None,
        mono_font: None,
        role_fonts: None,
        style_within: None,
        style_occurrence: 0,
        style_is_last: false,
        mf,
    };
    let mut notes: Vec<FootNote> = Vec::new();
    let mut images: Vec<img::Image> = Vec::new();
    let body_geo = p.geo;
    let routed = body_els(doc, &ctx, &mut notes, &mut images, None);
    let pages: Vec<Page> = if p.cover {
        let cgeo = cover_geo(&p);
        let cover_content = cover_els(doc, &ctx, numbering, routed.cover, None);
        paginate(
            &[
                Flow {
                    els: cover_content,
                    geo: cgeo,
                    bg: None,
                    new_page_before: true,
                    top: None,
                    cover: true,
                },
                Flow {
                    els: routed.body,
                    geo: body_geo,
                    bg: None,
                    new_page_before: true,
                    top: None,
                    cover: false,
                },
            ],
            &BTreeMap::new(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        )
    } else {
        paginate(
            &[Flow {
                els: routed.body,
                geo: body_geo,
                bg: None,
                new_page_before: true,
                top: None,
                cover: false,
            }],
            &BTreeMap::new(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        )
    };
    let mut rep = TypographyReport {
        pages: pages.len(),
        ..Default::default()
    };
    for page in &pages {
        for pl in &page.placed {
            if let PK::Line { spans, size, .. } = &pl.kind {
                // cuenta líneas del cuerpo (no capitulares sueltas ni filetes)
                if (*size - p.body_size).abs() > 0.75 || spans.is_empty() {
                    continue;
                }
                rep.lines += 1;
                let mut words = 0usize;
                let mut last_txt = String::new();
                for (_, seg) in spans {
                    if let Seg::Txt { text, .. } = seg {
                        if !text.trim().is_empty() {
                            words += text.split_whitespace().count();
                            last_txt = text.clone();
                        }
                    }
                }
                if last_txt.trim_end().ends_with('-') {
                    rep.hyphenated += 1;
                }
                if words <= 1 && spans.len() > 1 {
                    rep.runts += 1;
                }
                if spans.len() == 2 {
                    rep.tight_justified += 1;
                }
            }
        }
    }
    rep
}

// ============================================================================
// emitir el PDF
// ============================================================================

#[allow(clippy::too_many_arguments)]
#[derive(Clone)]
struct PdfRegionPaint {
    role: String,
    rect: [f64; 4],
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f64,
    border_side: String,
}

fn pdf_region_paints(design: &DesignModel) -> Vec<PdfRegionPaint> {
    let ids = design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("region.")?
                .split_once('.')
                .map(|(id, _)| id.to_owned())
        })
        .collect::<std::collections::BTreeSet<_>>();
    ids.into_iter()
        .filter_map(|id| {
            let role = match design.get(&format!("region.{id}.role")) {
                Some(Value::String(role)) => role.clone(),
                _ => return None,
            };
            let rect = match design.get(&format!("region.{id}.rect_pt")) {
                Some(Value::NumberList(rect)) if rect.len() == 4 => {
                    [rect[0], rect[1], rect[2], rect[3]]
                }
                _ => return None,
            };
            let fill = design
                .get(&format!("region.{id}.background"))
                .and_then(value_color);
            let stroke = design
                .get(&format!("region.{id}.border_color"))
                .and_then(value_color);
            let stroke_width =
                design_number(design, &format!("region.{id}.border_width_pt")).unwrap_or(0.0);
            let border_side = match design.get(&format!("region.{id}.border_side")) {
                Some(Value::String(side)) => side.clone(),
                _ => "all".into(),
            };
            Some(PdfRegionPaint {
                role,
                rect,
                fill,
                stroke,
                stroke_width,
                border_side,
            })
        })
        .collect()
}

#[derive(Clone)]
struct PdfOrnament {
    kind: String,
    rect: [f64; 4],
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f64,
    layer: String,
}

fn pdf_ornaments(design: &DesignModel) -> Vec<PdfOrnament> {
    let names = design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("ornament.")?
                .split_once('.')
                .map(|(name, _)| name.to_owned())
        })
        .collect::<std::collections::BTreeSet<_>>();
    names
        .into_iter()
        .filter_map(|name| {
            let kind = match design.get(&format!("ornament.{name}.kind")) {
                Some(Value::String(kind)) => kind.clone(),
                _ => return None,
            };
            let rect = match design.get(&format!("ornament.{name}.rect_pt")) {
                Some(Value::NumberList(rect)) if rect.len() == 4 => {
                    [rect[0], rect[1], rect[2], rect[3]]
                }
                _ => return None,
            };
            let fill = design
                .get(&format!("ornament.{name}.fill"))
                .and_then(value_color);
            let stroke = design
                .get(&format!("ornament.{name}.stroke"))
                .and_then(value_color);
            let stroke_width =
                design_number(design, &format!("ornament.{name}.stroke_width_pt")).unwrap_or(1.0);
            let layer = match design.get(&format!("ornament.{name}.layer")) {
                Some(Value::String(layer)) => layer.clone(),
                _ => "foreground".into(),
            };
            Some(PdfOrnament {
                kind,
                rect,
                fill,
                stroke,
                stroke_width,
                layer,
            })
        })
        .collect()
}

/// MD5 (RFC 1321) para el `/ID` del trailer — 60 líneas, sin dependencias.
fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    let (mut a0, mut b0, mut c0, mut d0) =
        (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    for chunk in msg.chunks(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f2 = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f2.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = String::new();
    for w in [a0, b0, c0, d0] {
        for b in w.to_le_bytes() {
            out.push_str(&format!("{:02x}", b));
        }
    }
    out
}

fn font_of(_ctx: &Ctx) -> &'static Font {
    // la fuente de los glifos ya viaja en cada Glyph; este ayudante existe
    // solo para mantener la firma de draw_math estable
    &Font::Helv
}

fn draw_math(
    st: &mut Stream,
    bx: &mathset::MathBox,
    _f: Font,
    x: f64,
    baseline: f64,
    color: Color,
    role_fonts: Option<&RoleFonts>,
) {
    for g in &bx.glyphs {
        if g.font == Font::Symbol {
            let bytes: Vec<u8> = g.text.chars().map(fonts::symbol_byte).collect();
            let esc = fonts::pdf_escape(&bytes);
            st.s("BT ");
            st.color(color);
            st.s(&format!(
                "{} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm (",
                g.font.res(),
                g.size,
                x + g.x,
                baseline + g.y
            ));
            st.buf.extend_from_slice(&esc);
            st.s(") Tj ET\n");
        } else {
            st.text(
                role_font_for(role_fonts, g.font),
                g.size,
                color,
                x + g.x,
                baseline + g.y,
                &g.text,
            );
        }
    }
    for b in &bx.bars {
        st.rect(x + b.x, baseline + b.y - 0.3, b.w, 0.6, color);
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
