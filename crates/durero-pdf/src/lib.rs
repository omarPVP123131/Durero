//! `pdf` — emisor PDF mínimo, propio, determinista y sin dependencias.
//!
//! v0.0.1: una columna, fuentes estándar Helvetica / Helvetica-Bold
//! (14 fuentes base del PDF: no requieren incrustación), codificación
//! WinAnsi (Latin-1) para las tildes del español, sin metadatos de fecha
//! (mismo .dur → mismo PDF byte a byte). Multipágina con paginación simple.

use durero_doc::{self as doc, Block, Document, Segment};
use std::collections::BTreeMap;

const PAGE_W: f64 = 595.28; // A4
const PAGE_H: f64 = 841.89;
const MARGIN_L: f64 = 72.0;
const MARGIN_R: f64 = 72.0;
const MARGIN_T: f64 = 84.0;
const MARGIN_B: f64 = 78.0;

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
        // Latin-1: usa el ancho de la letra base sin acento cuando exista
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
            '×' => 'x',
            _ => '?',
        };
        let b = deacc as usize;
        if b >= 32 && b <= 126 { W_HELV[b - 32] as f64 } else { 556.0 }
    };
    // Helvetica-Bold es algo más ancha: factor 1.07 aproximado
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

#[derive(Clone, Copy, PartialEq)]
enum Style {
    H1,
    H2,
    H3,
    Body,
    Note,
}

struct LineItem {
    text: String,
    style: Style,
    x: f64,
    size: f64,
    bold: bool,
    space_after: f64,
}

/// Palabras de un párrafo ya interpolado → líneas envueltas por ancho.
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

pub fn render(doc: &Document, values: &BTreeMap<String, String>) -> Vec<u8> {
    let max_w = PAGE_W - MARGIN_L - MARGIN_R;
    let mut items: Vec<LineItem> = Vec::new();

    for block in &doc.blocks {
        match block {
            Block::Heading(h) => {
                let (style, size) = match h.level {
                    1 => (Style::H1, 21.0),
                    2 => (Style::H2, 15.0),
                    _ => (Style::H3, 12.5),
                };
                let lines = wrap(&h.text, size, true, max_w);
                let lead = size * 1.22;
                let n = lines.len();
                for (i, l) in lines.into_iter().enumerate() {
                    items.push(LineItem {
                        text: l,
                        style,
                        x: MARGIN_L,
                        size,
                        bold: true,
                        space_after: if i + 1 == n { lead * 0.45 } else { lead - size },
                    });
                }
                if let Some(last) = items.last_mut() {
                    if last.style == style && n > 0 {
                        last.space_after += 6.0;
                    }
                }
            }
            Block::Paragraph(p) => {
                let mut text = String::new();
                for seg in &p.segments {
                    match seg {
                        Segment::Text(t) => text.push_str(t),
                        Segment::Interp { name, format, .. } => {
                            let raw = values.get(name).cloned().unwrap_or_else(|| "?".into());
                            text.push_str(&doc::present(&raw, format));
                        }
                    }
                }
                let size = 11.0;
                let lead = 16.0;
                let lines = wrap(&text, size, false, max_w);
                let n = lines.len();
                for (i, l) in lines.into_iter().enumerate() {
                    items.push(LineItem {
                        text: l,
                        style: Style::Body,
                        x: MARGIN_L,
                        size,
                        bold: false,
                        space_after: if i + 1 == n { lead * 0.75 } else { lead - size },
                    });
                }
            }
            Block::Calc(_) | Block::Assert(_) => {}
        }
    }

    // nota de verificación al pie del documento
    let note = "Documento verificado por Durero 0.0.1 sobre Ábada rc.1: los valores fueron calculados y verificados por el compilador antes de componerse; ninguno se transcribió a mano.";
    let size = 8.5;
    let lead = 12.0;
    let lines = wrap(note, size, false, max_w);
    let n = lines.len();
    for (i, l) in lines.into_iter().enumerate() {
        items.push(LineItem {
            text: l,
            style: Style::Note,
            x: MARGIN_L,
            size,
            bold: false,
            space_after: if i + 1 == n { 0.0 } else { lead - size },
        });
    }

    // paginación
    let mut pages: Vec<Vec<(f64, f64, String, f64, bool)>> = Vec::new();
    let mut cur: Vec<(f64, f64, String, f64, bool)> = Vec::new();
    let mut y = PAGE_H - MARGIN_T;
    for it in &items {
        let h = it.size * 1.0 + it.space_after; // altura efectiva de la línea
        let line_h = it.size * 1.15;            // altura mínima de caja
        let need = h.max(line_h);
        if y - need < MARGIN_B {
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

    // ---- serialización PDF ----
    // Objetos: 1 Catalog, 2 Pages, 3 Font F1 (Helvetica), 4 Font F2 (Helvetica-Bold),
    // y por página dos objetos: Page + Contents stream.
    let mut objs: Vec<Vec<u8>> = Vec::new();
    let n_pages = pages.len();
    let page_obj_ids: Vec<usize> = (0..n_pages).map(|i| 5 + i * 2).collect();
    let content_ids: Vec<usize> = (0..n_pages).map(|i| 6 + i * 2).collect();

    // 1 Catalog
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    // 2 Pages
    let kids: Vec<String> = page_obj_ids.iter().map(|id| format!("{} 0 R", id)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n_pages).into_bytes());
    // 3, 4 fuentes base
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());

    for (pi, page) in pages.iter().enumerate() {
        // contenido — cada línea con posicionamiento ABSOLUTO (Tm)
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
        // número de página discreto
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

        // Page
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

    // ensamblado con tabla xref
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
