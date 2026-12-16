//! `durero-pdf` — emisor PDF mínimo, propio, determinista y sin dependencias.
//!
//! Fuentes estándar: Helvetica (F1), Helvetica-Bold (F2) y Helvetica-Oblique
//! (F4) — las 14 fuentes base del PDF no requieren incrustación. Codificación
//! WinAnsi (Latin-1) para las tildes del español. Sin metadatos de fecha:
//! mismo `.dur` → mismo PDF byte a byte. Una columna, paginación con pie
//! `n / N`, índice, numeración de secciones, tablas con reparto de anchos y
//! fórmulas en bloque compuestas con `mathset`.

pub mod mathset;

use durero_doc::{self as doc, Align, Block, Document, Inline, Numbering};
use std::collections::BTreeMap;

const PAGE_W: f64 = 595.28; // A4
const PAGE_H: f64 = 841.89;
const MARGIN_L: f64 = 72.0;
const MARGIN_R: f64 = 72.0;
const MARGIN_T: f64 = 84.0;
const MARGIN_B: f64 = 78.0;
const BODY_SIZE: f64 = 11.0;
const BODY_LEAD: f64 = 16.0;

/// Anchos AFM de Helvetica por 1000 unidades (ASCII 32..126).
#[rustfmt::skip]
const W_HELV: [u16; 95] = [
    278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278,
    556,556,556,556,556,556,556,556,556,556,278,278,584,584,584,556,
    1015,667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,278,278,278,469,556,
    333,556,556,500,556,556,278,556,556,222,222,500,222,833,556,556,
    556,556,333,500,278,556,500,722,500,500,500,334,260,334,584,
];

pub(crate) fn char_w(c: char, bold: bool) -> f64 {
    let base = if (c as u32) >= 32 && (c as u32) <= 126 {
        W_HELV[(c as usize) - 32] as f64
    } else {
        let deacc = match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'A',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'O',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'ñ' => 'n',
            'Ñ' => 'N',
            'ç' => 'c',
            'Ç' => 'C',
            '¿' => '?',
            '¡' => '!',
            '«' | '»' => '"',
            '“' | '”' => '"',
            '‘' | '’' => '\'',
            '—' | '–' => '-',
            '…' => '.',
            '·' => '.',
            '°' => 'o',
            '²' => '2',
            '³' => '3',
            '✓' => 'v',
            '✗' => 'x',
            '×' => 'x',
            '±' => '+',
            '√' => 'v',
            _ => '?',
        };
        let b = deacc as usize;
        if b >= 32 && b <= 126 { W_HELV[b - 32] as f64 } else { 556.0 }
    };
    if bold { base * 1.07 } else { base }
}

pub(crate) fn text_w(s: &str, size: f64, bold: bool) -> f64 {
    s.chars().map(|c| char_w(c, bold)).sum::<f64>() * size / 1000.0
}

/// WinAnsi (Latin-1 + signos tipográficos comunes). Carácter no mapeable → '?'.
fn winansi(c: char) -> u8 {
    let cp = c as u32;
    if cp == 0x0A { return b' '; }
    if cp < 0x80 { return cp as u8; }
    if (0xA0..=0xFF).contains(&cp) { return cp as u8; }
    match c {
        '€' => 0x80, '‚' => 0x82, 'ƒ' => 0x83, '„' => 0x84, '…' => 0x85,
        '†' => 0x86, '‡' => 0x87, 'ˆ' => 0x88, '‰' => 0x89, 'Š' => 0x8A,
        '‹' => 0x8B, 'Œ' => 0x8C, 'Ž' => 0x8E, '‘' => 0x91, '’' => 0x92,
        '“' => 0x93, '”' => 0x94, '•' => 0x95, '–' => 0x96, '—' => 0x97,
        '˜' => 0x98, '™' => 0x99, 'š' => 0x9A, '›' => 0x9B, 'œ' => 0x9C,
        'ž' => 0x9E, 'Ÿ' => 0x9F,
        _ => b'?',
    }
}

/// Bytes de la fuente Symbol (Adobe) para los caracteres matemáticos.
fn symbol_byte(c: char) -> u8 {
    match c {
        'α' => 0x61, 'β' => 0x62, 'γ' => 0x67, 'δ' => 0x64, 'ε' => 0x65,
        'ζ' => 0x7A, 'η' => 0x68, 'θ' => 0x71, 'ι' => 0x69, 'κ' => 0x6B,
        'λ' => 0x6C, 'μ' => 0x6D, 'ν' => 0x6E, 'ξ' => 0x78, 'ο' => 0x6F,
        'π' => 0x70, 'ρ' => 0x72, 'σ' => 0x73, 'ς' => 0x56, 'τ' => 0x74,
        'υ' => 0x75, 'φ' => 0x66, 'χ' => 0x63, 'ψ' => 0x79, 'ω' => 0x77,
        'Γ' => 0x47, 'Δ' => 0x44, 'Θ' => 0x51, 'Λ' => 0x4C, 'Ξ' => 0x58,
        'Π' => 0x50, 'Σ' => 0x53, 'Υ' => 0x55, 'Φ' => 0x46, 'Ψ' => 0x59,
        'Ω' => 0x57,
        '√' => 0xD6, '≤' => 0xA3, '≥' => 0xB3, '≠' => 0xB9, '→' => 0xAE,
        '∞' => 0xA5, '∂' => 0xB6, '⋅' => 0xD7, '×' => 0xB4, '±' => 0xB1,
        _ => 0x3F,
    }
}

fn pdf_escape(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 8);
    for &b in bytes {
        match b {
            b'(' => out.extend_from_slice(b"\\("),
            b')' => out.extend_from_slice(b"\\)"),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x20..=0x7E => out.push(b),
            _ => out.extend_from_slice(format!("\\{:03o}", b).as_bytes()),
        }
    }
    out
}

// ============================================================================
// modelo intermedio de composición
// ============================================================================

enum Kind {
    Text { text: String, bold: bool },
    Math { glyphs: Vec<mathset::Glyph>, bars: Vec<mathset::Bar>, height: f64 },
}

struct LineItem {
    kind: Kind,
    x: f64,
    size: f64,
    space_after: f64,
}

impl LineItem {
    fn need(&self) -> f64 {
        (self.size + self.space_after).max(self.size * 1.15)
    }
}

/// Palabras de un texto ya interpolado → líneas envueltas por ancho.
fn wrap(text: &str, size: f64, bold: bool, max_w: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let candidate = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
        if text_w(&candidate, size, bold) <= max_w || cur.is_empty() {
            cur = candidate;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Espacios necesarios para cubrir un ancho dado a un tamaño de fuente.
fn n_spaces(width: f64, size: f64) -> usize {
    let sp = text_w(" ", size, false);
    (width / sp).round().max(0.0) as usize
}

pub fn render(doc: &Document, values: &BTreeMap<String, String>, numbering: &Numbering) -> Vec<u8> {
    let max_w = PAGE_W - MARGIN_L - MARGIN_R;
    let labels = &numbering.labels;
    let mut items: Vec<LineItem> = Vec::new();

    let text_item = |text: String, x: f64, size: f64, bold: bool, space_after: f64| LineItem {
        kind: Kind::Text { text, bold },
        x,
        size,
        space_after,
    };

    // ---- cabecera: título, autor · fecha -------------------------------------
    if let Some(title) = &doc.meta.title {
        let text = doc::plain_text_in(title, values, labels);
        let size = 24.0;
        let lines = wrap(&text, size, true, max_w);
        let n = lines.len();
        for (i, l) in lines.into_iter().enumerate() {
            items.push(text_item(
                l,
                MARGIN_L,
                size,
                true,
                if i + 1 == n { 6.0 } else { size * 0.3 },
            ));
        }
    }
    let mut byline: Vec<String> = Vec::new();
    if let Some(a) = &doc.meta.author {
        byline.push(doc::plain_text_in(a, values, labels));
    }
    if let Some(d) = &doc.meta.date {
        byline.push(doc::plain_text_in(d, values, labels));
    }
    if !byline.is_empty() {
        for l in wrap(&byline.join(" · "), 10.5, false, max_w) {
            items.push(text_item(l, MARGIN_L, 10.5, false, 2.0));
        }
        if let Some(last) = items.last_mut() {
            last.space_after += 14.0;
        }
    }

    // ---- índice ---------------------------------------------------------------
    if numbering.toc.len() >= 2 {
        items.push(text_item("Índice".to_string(), MARGIN_L, 13.5, true, 6.0));
        for e in &numbering.toc {
            let indent = MARGIN_L + 14.0 * (e.level.saturating_sub(1) as f64);
            let title = doc::plain_text_in(&e.title, values, labels);
            let line = format!("{}  {}", e.number, title);
            items.push(text_item(line, indent, 10.0, false, 3.5));
        }
        if let Some(last) = items.last_mut() {
            last.space_after += 12.0;
        }
    }

    // ---- bloques -------------------------------------------------------------
    for block in &doc.blocks {
        match block {
            Block::Heading(h) => {
                let raw_title = doc::plain_text_in(&h.content, values, labels);
                let text = match &h.number {
                    Some(n) => format!("{}  {}", n, raw_title),
                    None => raw_title,
                };
                let size = match h.level {
                    1 => 17.0,
                    2 => 13.5,
                    _ => 11.5,
                };
                if let Some(last) = items.last_mut() {
                    last.space_after += if h.level == 1 { 12.0 } else { 8.0 };
                }
                let lines = wrap(&text, size, true, max_w);
                let n = lines.len();
                for (i, l) in lines.into_iter().enumerate() {
                    items.push(text_item(
                        l,
                        MARGIN_L,
                        size,
                        true,
                        if i + 1 == n { 8.0 } else { size * 0.25 },
                    ));
                }
            }
            Block::Paragraph(p) => {
                let text = doc::plain_text_in(&p.content, values, labels);
                let lines = wrap(&text, BODY_SIZE, false, max_w);
                let n = lines.len();
                for (i, l) in lines.into_iter().enumerate() {
                    items.push(text_item(
                        l,
                        MARGIN_L,
                        BODY_SIZE,
                        false,
                        if i + 1 == n { BODY_LEAD * 0.75 } else { BODY_LEAD - BODY_SIZE },
                    ));
                }
            }
            Block::Math(m) => {
                // ecuación en bloque: compuesta, centrada; número a la derecha
                let base = mathset::display_size();
                let bx = mathset::layout(&m.ast, values, base);
                let total_h = bx.height + bx.depth;
                if let Some(last) = items.last_mut() {
                    last.space_after += 6.0;
                }
                items.push(LineItem {
                    kind: Kind::Math { glyphs: bx.glyphs, bars: bx.bars, height: bx.height },
                    x: MARGIN_L + ((max_w - bx.width) / 2.0).max(0.0),
                    size: total_h,
                    space_after: 10.0,
                });
                if let Some(num) = &m.number {
                    // el número va pegado a la derecha, en la línea base de la ecuación
                    if let Some(last) = items.last_mut() {
                        last.space_after = 0.0;
                    }
                    let nw = text_w(num, 10.0, false);
                    items.push(LineItem {
                        kind: Kind::Text { text: num.clone(), bold: false },
                        x: PAGE_W - MARGIN_R - nw,
                        size: 10.0,
                        space_after: 10.0,
                    });
                }
            }
            Block::List(l) => {
                for (k, item) in l.items.iter().enumerate() {
                    let text = doc::plain_text_in(item, values, labels);
                    let marker = if l.ordered { format!("{}.", k + 1) } else { "·".to_string() };
                    let first = format!("{} {}", marker, text);
                    let lines = wrap(&first, BODY_SIZE, false, max_w - 14.0);
                    let n = lines.len();
                    for (i, line) in lines.into_iter().enumerate() {
                        items.push(text_item(
                            line,
                            MARGIN_L + 14.0,
                            BODY_SIZE,
                            false,
                            if i + 1 == n { 3.0 } else { BODY_LEAD - BODY_SIZE },
                        ));
                    }
                }
                if let Some(last) = items.last_mut() {
                    last.space_after += BODY_LEAD * 0.45;
                }
            }
            Block::Table(t) => {
                // reparto de anchos: las columnas estrechas conservan su ancho
                // natural; el resto se reparte el espacio disponible (water-fill)
                let size = 10.0;
                let ncol = t.header.len();
                let pad = 4.0;
                let header_txt: Vec<String> = t
                    .header
                    .iter()
                    .map(|c| doc::plain_text_in(c, values, labels))
                    .collect();
                let rows_txt: Vec<Vec<String>> = t
                    .rows
                    .iter()
                    .map(|r| r.iter().map(|c| doc::plain_text_in(c, values, labels)).collect())
                    .collect();

                let mut natural = vec![0.0f64; ncol];
                for (c, h) in header_txt.iter().enumerate() {
                    natural[c] = text_w(h, size, true);
                }
                for r in &rows_txt {
                    for (c, cell) in r.iter().enumerate() {
                        natural[c] = natural[c].max(text_w(cell, size, false));
                    }
                }
                let mut remaining = max_w - 2.0 * pad * ncol as f64;
                let mut w = vec![0.0f64; ncol];
                let mut flexible: Vec<usize> = (0..ncol).collect();
                loop {
                    if flexible.is_empty() {
                        break;
                    }
                    let share = remaining / flexible.len() as f64;
                    let fixed: Vec<usize> =
                        flexible.iter().copied().filter(|&c| natural[c] <= share).collect();
                    if fixed.is_empty() {
                        for &c in &flexible {
                            w[c] = share + 2.0 * pad;
                        }
                        break;
                    }
                    for &c in &fixed {
                        w[c] = natural[c] + 2.0 * pad;
                        remaining -= natural[c];
                    }
                    flexible.retain(|c| !fixed.contains(c));
                }

                let line_h = size + 2.8;
                if let Some(last) = items.last_mut() {
                    last.space_after += 4.0;
                }

                let emit_row = |cells: &[String], bold: bool, items: &mut Vec<LineItem>| {
                    let wrapped: Vec<Vec<String>> = cells
                        .iter()
                        .enumerate()
                        .map(|(c, cell)| wrap(cell, size, bold, (w[c] - 2.0 * pad).max(8.0)))
                        .collect();
                    let nlines = wrapped.iter().map(|v| v.len()).max().unwrap_or(1);
                    for li in 0..nlines {
                        let mut line = String::new();
                        let last_col = cells.len() - 1;
                        for (c, cell_lines) in wrapped.iter().enumerate() {
                            let content = cell_lines.get(li).map(|s| s.as_str()).unwrap_or("");
                            let wc = w[c] - 2.0 * pad;
                            let gap = text_w(content, size, bold).max(0.0);
                            let slack = (wc - gap).max(0.0);
                            let (lp, rp) = match t.align.get(c).copied().unwrap_or(Align::Left) {
                                Align::Left => (0.0, slack),
                                Align::Right => (slack, 0.0),
                                Align::Center => (slack / 2.0, slack / 2.0),
                            };
                            line.push_str(&" ".repeat(n_spaces(pad + lp, size)));
                            line.push_str(content);
                            if c != last_col {
                                line.push_str(&" ".repeat(n_spaces(rp + pad, size)));
                            }
                        }
                        items.push(text_item(
                            line,
                            MARGIN_L,
                            size,
                            bold,
                            if li + 1 == nlines { line_h - size + 2.2 } else { line_h - size },
                        ));
                    }
                };
                emit_row(&header_txt, true, &mut items);
                for r in &rows_txt {
                    emit_row(r, false, &mut items);
                }
                if let Some(last) = items.last_mut() {
                    last.space_after += 4.0;
                }
            }
            Block::Calc(_) | Block::Assert(_) => {}
        }
    }

    // nota de verificación al pie del documento
    items.push(text_item(String::new(), MARGIN_L, 4.0, false, 8.0));
    let note = "Documento verificado por Durero 0.0.1 sobre Ábada rc.1: los valores se calcularon y verificaron antes de componerse; ninguno se transcribió a mano.";
    for l in wrap(note, 8.5, false, max_w) {
        items.push(text_item(l, MARGIN_L, 8.5, false, 3.0));
    }

    // ---- paginación ---------------------------------------------------------
    // cada página: lista de (x, línea base, item)
    struct Placed<'a> {
        x: f64,
        baseline: f64,
        item: &'a LineItem,
    }
    let mut pages: Vec<Vec<Placed>> = Vec::new();
    let mut cur: Vec<Placed> = Vec::new();
    let mut y = PAGE_H - MARGIN_T;
    let mut math_baseline: Option<f64> = None;
    for it in &items {
        let need = it.need();
        if y - need < MARGIN_B && !cur.is_empty() {
            pages.push(std::mem::take(&mut cur));
            y = PAGE_H - MARGIN_T;
            math_baseline = None;
        }
        match &it.kind {
            Kind::Math { height, .. } => {
                let baseline = y - *height;
                math_baseline = Some(baseline);
                cur.push(Placed { x: it.x, baseline, item: it });
                y -= need;
            }
            Kind::Text { .. } => {
                if let Some(lb) = math_baseline {
                    if it.size <= 10.6 && it.x > PAGE_W / 2.0 {
                        cur.push(Placed { x: it.x, baseline: lb, item: it });
                        y -= it.space_after;
                        math_baseline = None;
                        continue;
                    }
                }
                math_baseline = None;
                let baseline = y - it.size * 0.86;
                cur.push(Placed { x: it.x, baseline, item: it });
                y -= need;
            }
        }
    }
    if !cur.is_empty() || pages.is_empty() {
        pages.push(cur);
    }

    // ---- serialización PDF ---------------------------------------------------
    // objetos: 1 catálogo · 2 páginas · 3 F1 · 4 F2 · 5 F4 · luego página/contenido
    let mut objs: Vec<Vec<u8>> = Vec::new();
    let n_pages = pages.len();
    let page_obj_ids: Vec<usize> = (0..n_pages).map(|i| 7 + i * 2).collect();
    let content_ids: Vec<usize> = (0..n_pages).map(|i| 8 + i * 2).collect();

    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = page_obj_ids.iter().map(|id| format!("{} 0 R", id)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n_pages).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Oblique /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".to_vec());

    // glifos que WinAnsi no cubre → su forma ASCII honesta
    let winansi_bytes = |s: &str| -> Vec<u8> {
        let mut out = Vec::with_capacity(s.len());
        for c in s.chars() {
            match c {
                '→' => out.extend_from_slice(b"->"),
                '←' => out.extend_from_slice(b"<-"),
                '⇒' => out.extend_from_slice(b"=>"),
                '≈' => out.extend_from_slice(b"~="),
                '≤' => out.extend_from_slice(b"<="),
                '≥' => out.extend_from_slice(b">="),
                '≠' => out.extend_from_slice(b"!="),
                '√' => out.push(b'v'),
                'Σ' => out.push(b'S'),
                '∞' => out.extend_from_slice(b"inf"),
                _ => out.push(winansi(c)),
            }
        }
        out
    };

    for (pi, page) in pages.iter().enumerate() {
        let mut stream: Vec<u8> = Vec::new();
        for placed in page {
            match &placed.item.kind {
                Kind::Text { text, bold } => {
                    let font = if *bold { "/F2" } else { "/F1" };
                    let esc = pdf_escape(&winansi_bytes(text));
                    stream.extend_from_slice(
                        format!(
                            "BT {} {} Tf 1 0 0 1 {:.2} {:.2} Tm (",
                            font, placed.item.size, placed.x, placed.baseline
                        )
                        .as_bytes(),
                    );
                    stream.extend_from_slice(&esc);
                    stream.extend_from_slice(b") Tj ET\n");
                }
                Kind::Math { glyphs, bars, .. } => {
                    for (gi, g) in glyphs.iter().enumerate() {
                        let esc = if g.font == mathset::F_SYM {
                            let bytes: Vec<u8> = g.text.chars().map(symbol_byte).collect();
                            pdf_escape(&bytes)
                        } else {
                            pdf_escape(&winansi_bytes(&g.text))
                        };
                        stream.extend_from_slice(
                            format!(
                                "BT {} {} Tf 1 0 0 1 {:.2} {:.2} Tm (",
                                g.font,
                                g.size,
                                placed.x + g.x,
                                placed.baseline + g.y
                            )
                            .as_bytes(),
                        );
                        stream.extend_from_slice(&esc);
                        stream.extend_from_slice(b") Tj ET\n");
                        let _ = gi;
                    }
                    for b in bars {
                        let thick = 0.6;
                        stream.extend_from_slice(
                            format!(
                                "{:.2} {:.2} {:.2} {:.2} re f\n",
                                placed.x + b.x,
                                placed.baseline + b.y - thick / 2.0,
                                b.w,
                                thick
                            )
                            .as_bytes(),
                        );
                    }
                }
            }
        }

        let footer = format!("{} / {}", pi + 1, n_pages);
        let fw = text_w(&footer, 8.0, false);
        let fx = (PAGE_W - fw) / 2.0;
        let fesc = pdf_escape(&winansi_bytes(&footer));
        stream.extend_from_slice(
            format!("BT /F1 8 Tf 1 0 0 1 {:.2} {:.2} Tm (", fx, MARGIN_B / 2.0).as_bytes(),
        );
        stream.extend_from_slice(&fesc);
        stream.extend_from_slice(b") Tj ET\n");

        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F4 5 0 R /F5 6 0 R >> >> /Contents {} 0 R >>",
                PAGE_W, PAGE_H, content_ids[pi]
            )
            .into_bytes(),
        );
        let mut obj = Vec::new();
        obj.extend_from_slice(format!("<< /Length {} >>\nstream\n", stream.len()).as_bytes());
        obj.extend_from_slice(&stream);
        obj.extend_from_slice(b"endstream");
        objs.push(obj);
    }

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (i, obj) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(obj);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_pos = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objs.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        out.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objs.len() + 1,
            xref_pos
        )
        .as_bytes(),
    );
    out
}

/// Silencia un aviso de API: `Inline` se usa en el llamador a través de
/// `plain_text_in`; se re-exporta aquí por comodidad de los tests.
pub fn _unused_inline(_: &Inline) {}
