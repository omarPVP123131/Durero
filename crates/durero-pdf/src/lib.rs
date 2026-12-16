//! `durero-pdf` — emisor PDF mínimo, propio, determinista y sin dependencias.
//!
//! Fuentes estándar Helvetica / Helvetica-Bold (14 fuentes base del PDF: no
//! requieren incrustación), codificación WinAnsi (Latin-1) para las tildes
//! del español, sin metadatos de fecha (mismo `.dur` → mismo PDF byte a
//! byte). Una columna, paginación simple con pie `n / N`.

use durero_doc::{self as doc, Align, Block, Document};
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

fn char_w(c: char, bold: bool) -> f64 {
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
            _ => '?',
        };
        let b = deacc as usize;
        if b >= 32 && b <= 126 { W_HELV[b - 32] as f64 } else { 556.0 }
    };
    if bold { base * 1.07 } else { base }
}

fn text_w(s: &str, size: f64, bold: bool) -> f64 {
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

struct LineItem {
    text: String,
    x: f64,
    size: f64,
    bold: bool,
    space_after: f64,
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

pub fn render(doc: &Document, values: &BTreeMap<String, String>) -> Vec<u8> {
    let max_w = PAGE_W - MARGIN_L - MARGIN_R;
    let mut items: Vec<LineItem> = Vec::new();

    // ---- cabecera: título, autor · fecha -------------------------------------
    if let Some(title) = &doc.meta.title {
        let text = doc::plain_text(title, values);
        let size = 24.0;
        let lines = wrap(&text, size, true, max_w);
        let n = lines.len();
        for (i, l) in lines.into_iter().enumerate() {
            items.push(LineItem {
                text: l,
                x: MARGIN_L,
                size,
                bold: true,
                space_after: if i + 1 == n { 6.0 } else { size * 0.3 },
            });
        }
    }
    let mut byline: Vec<String> = Vec::new();
    if let Some(a) = &doc.meta.author {
        byline.push(doc::plain_text(a, values));
    }
    if let Some(d) = &doc.meta.date {
        byline.push(doc::plain_text(d, values));
    }
    if !byline.is_empty() {
        for l in wrap(&byline.join(" · "), 10.5, false, max_w) {
            items.push(LineItem {
                text: l,
                x: MARGIN_L,
                size: 10.5,
                bold: false,
                space_after: 2.0,
            });
        }
        if let Some(last) = items.last_mut() {
            last.space_after += 14.0;
        }
    }

    // ---- bloques -------------------------------------------------------------
    for block in &doc.blocks {
        match block {
            Block::Heading(h) => {
                let text = doc::plain_text(&h.content, values);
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
                    items.push(LineItem {
                        text: l,
                        x: MARGIN_L,
                        size,
                        bold: true,
                        space_after: if i + 1 == n { 8.0 } else { size * 0.25 },
                    });
                }
            }
            Block::Paragraph(p) => {
                let text = doc::plain_text(&p.content, values);
                let lines = wrap(&text, BODY_SIZE, false, max_w);
                let n = lines.len();
                for (i, l) in lines.into_iter().enumerate() {
                    items.push(LineItem {
                        text: l,
                        x: MARGIN_L,
                        size: BODY_SIZE,
                        bold: false,
                        space_after: if i + 1 == n { BODY_LEAD * 0.75 } else { BODY_LEAD - BODY_SIZE },
                    });
                }
            }
            Block::List(l) => {
                for (k, item) in l.items.iter().enumerate() {
                    let text = doc::plain_text(item, values);
                    let marker = if l.ordered { format!("{}.", k + 1) } else { "·".to_string() };
                    let first = format!("{} {}", marker, text);
                    let lines = wrap(&first, BODY_SIZE, false, max_w - 14.0);
                    let n = lines.len();
                    for (i, line) in lines.into_iter().enumerate() {
                        items.push(LineItem {
                            text: line,
                            x: MARGIN_L + 14.0,
                            size: BODY_SIZE,
                            bold: false,
                            space_after: if i + 1 == n { 3.0 } else { BODY_LEAD - BODY_SIZE },
                        });
                    }
                }
                if let Some(last) = items.last_mut() {
                    last.space_after += BODY_LEAD * 0.45;
                }
            }
            Block::Table(t) => {
                // reparto de anchos: las columnas estrechas conservan su ancho
                // natural; el resto se reparte el espacio disponible (water-filling)
                // y cada celda se envuelve dentro de su columna.
                let size = 10.0;
                let ncol = t.header.len();
                let pad = 4.0; // relleno horizontal por lado
                let header_txt: Vec<String> =
                    t.header.iter().map(|c| doc::plain_text(c, values)).collect();
                let rows_txt: Vec<Vec<String>> = t
                    .rows
                    .iter()
                    .map(|r| r.iter().map(|c| doc::plain_text(c, values)).collect())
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
                // water-filling sobre el ancho útil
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

                // una fila lógica → varias líneas visuales (altura = la de la celda más alta)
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
                            if c == 0 {
                                line.push_str(&" ".repeat(n_spaces(pad + lp, size)));
                            } else {
                                line.push_str(&" ".repeat(n_spaces(pad + lp, size)));
                            }
                            line.push_str(content);
                            if c != last_col {
                                line.push_str(&" ".repeat(n_spaces(rp + pad, size)));
                            }
                        }
                        items.push(LineItem {
                            text: line,
                            x: MARGIN_L,
                            size,
                            bold,
                            space_after: if li + 1 == nlines { line_h - size + 2.2 } else { line_h - size },
                        });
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
    items.push(LineItem {
        text: String::new(),
        x: MARGIN_L,
        size: 4.0,
        bold: false,
        space_after: 8.0,
    });
    let note = "Documento verificado por Durero 0.0.1 sobre Ábada rc.1: los valores se calcularon y verificaron antes de componerse; ninguno se transcribió a mano.";
    for l in wrap(note, 8.5, false, max_w) {
        items.push(LineItem {
            text: l,
            x: MARGIN_L,
            size: 8.5,
            bold: false,
            space_after: 3.0,
        });
    }

    // ---- paginación ---------------------------------------------------------
    let mut pages: Vec<Vec<(f64, f64, String, f64, bool)>> = Vec::new();
    let mut cur: Vec<(f64, f64, String, f64, bool)> = Vec::new();
    let mut y = PAGE_H - MARGIN_T;
    for it in &items {
        let need = (it.size + it.space_after).max(it.size * 1.15);
        if y - need < MARGIN_B && !cur.is_empty() {
            pages.push(std::mem::take(&mut cur));
            y = PAGE_H - MARGIN_T;
        }
        let baseline = y - it.size * 0.86;
        cur.push((it.x, baseline, it.text.clone(), it.size, it.bold));
        y -= need;
    }
    if !cur.is_empty() || pages.is_empty() {
        pages.push(cur);
    }

    // ---- serialización PDF ---------------------------------------------------
    let mut objs: Vec<Vec<u8>> = Vec::new();
    let n_pages = pages.len();
    let page_obj_ids: Vec<usize> = (0..n_pages).map(|i| 5 + i * 2).collect();
    let content_ids: Vec<usize> = (0..n_pages).map(|i| 6 + i * 2).collect();

    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = page_obj_ids.iter().map(|id| format!("{} 0 R", id)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n_pages).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());

    for (pi, page) in pages.iter().enumerate() {
        let mut stream: Vec<u8> = Vec::new();
        stream.extend_from_slice(b"BT\n");
        for (x, yb, text, size, bold) in page {
            let font = if *bold { "/F2" } else { "/F1" };
            let mut bytes: Vec<u8> = Vec::new();
            for c in text.chars() {
                bytes.push(winansi(c));
            }
            let esc = pdf_escape(&bytes);
            stream.extend_from_slice(
                format!("{} {} Tf 1 0 0 1 {:.2} {:.2} Tm (", font, size, x, yb).as_bytes(),
            );
            stream.extend_from_slice(esc.as_slice());
            stream.extend_from_slice(b") Tj\n");
        }
        stream.extend_from_slice(b"ET\n");

        let footer = format!("{} / {}", pi + 1, n_pages);
        let fw = text_w(&footer, 8.0, false);
        let fx = (PAGE_W - fw) / 2.0;
        let mut fbytes = Vec::new();
        for c in footer.chars() {
            fbytes.push(winansi(c));
        }
        let fesc = pdf_escape(&fbytes);
        stream.extend_from_slice(
            format!("BT /F1 8 Tf 1 0 0 1 {:.2} {:.2} Tm (", fx, MARGIN_B / 2.0).as_bytes(),
        );
        stream.extend_from_slice(&fesc);
        stream.extend_from_slice(b") Tj ET\n");

        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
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
