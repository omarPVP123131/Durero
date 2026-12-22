//! `durero epub` — EPUB 3 desde un documento «book» (OUT-06 / OUT-06b).
//!
//! Un EPUB es un ZIP con tres cosas mínimas: `mimetype` (primero, **sin
//! comprimir**), `META-INF/container.xml` que apunta al paquete, y el paquete
//! `OEBPS/content.opf`. Aquí además va `nav.xhtml` (EPUB 3 exige navegación)
//! y un XHTML por sección de primer nivel, más `style.css` y las figuras.
//!
//! El ZIP se escribe a mano en modo *stored* (método 0): sin compresión, sin
//! dependencias y determinista byte a byte (fecha fija 1980-01-01 00:00:00).

use crate::synth;
use crate::{html_escape, inline_html, Ctx};
use durero_doc as doc;
use std::collections::BTreeMap;
use std::path::Path;

/// CRC-32 (IEEE 802.3), el que exige el ZIP.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let m = (crc & 1) != 0;
            crc >>= 1;
            if m {
                crc ^= 0xEDB8_8320;
            }
        }
    }
    !crc
}

/// Entrada del ZIP (stored).
struct Entry {
    name: String,
    data: Vec<u8>,
}

/// Escribe un ZIP sin compresión (método 0), con orden y fecha fijos.
fn zip_stored(entries: &[Entry]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let (dos_time, dos_date) = (0u16, 0x0021u16); // 1980-01-01 00:00:00
    for e in entries {
        let off = out.len() as u32;
        let crc = crc32(&e.data);
        let n = e.name.len() as u16;
        let len = e.data.len() as u32;
        // local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method 0 = stored
        out.extend_from_slice(&dos_time.to_le_bytes());
        out.extend_from_slice(&dos_date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(e.name.as_bytes());
        out.extend_from_slice(&e.data);
        // central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&dos_time.to_le_bytes());
        central.extend_from_slice(&dos_date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&n.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attr
        central.extend_from_slice(&0u32.to_le_bytes()); // external attr
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(e.name.as_bytes());
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&central);
    let cd_len = central.len() as u32;
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Nombre de archivo estable para una imagen (por su ruta, sin directorios).
fn img_name(src: &str, used: &mut BTreeMap<String, String>) -> Option<String> {
    let p = Path::new(src);
    let base = p.file_name()?.to_str()?.to_string();
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut name = clean.clone();
    let mut i = 1;
    while used.values().any(|v| *v == name) {
        i += 1;
        name = format!("{}-{}", i, clean);
    }
    used.insert(src.to_string(), name.clone());
    Some(name)
}

/// Un documento partido en capítulos (secciones de primer nivel) con su XHTML.
struct Chapter {
    file: String,
    id: String,
    title: String,
    xhtml: String,
}

/// Genera el EPUB 3 como bytes ZIP. Devuelve `(nombre_sugerido_de_archivo,
/// bytes)`: el llamador decide dónde escribirlo.
pub fn build(
    docm: &doc::Document,
    values: &BTreeMap<String, String>,
    syn: &synth::Synthesis,
    numbering: &doc::Numbering,
    base_dir: Option<&Path>,
) -> (String, Vec<u8>) {
    use doc::Block;
    let cx = Ctx {
        values,
        labels: &numbering.labels,
        notes: std::cell::RefCell::new(Vec::new()),
        refs: doc::reference_map(docm),
        numbering,
        template: docm.template,
    };

    let title = docm
        .meta
        .title
        .as_ref()
        .map(|t| doc::plain_text_in(t, values, &numbering.labels))
        .unwrap_or_else(|| "Documento".to_string());
    let author = docm
        .meta
        .author
        .as_ref()
        .map(|t| doc::plain_text_in(t, values, &numbering.labels))
        .unwrap_or_default();
    let date = docm
        .meta
        .date
        .as_ref()
        .map(|t| doc::plain_text_in(t, values, &numbering.labels))
        .unwrap_or_default();

    // ---- reparto en capítulos: se abre uno nuevo en cada `section` ----------
    // índice de encabezados (ancestro) → (archivo, id) para reescribir enlaces
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut images: Vec<(String, String)> = Vec::new(); // (ruta original, nombre empaquetado)
    let mut img_seen: BTreeMap<String, String> = BTreeMap::new();

    // front matter: título y firma como capítulo 0
    {
        let mut body = String::new();
        body.push_str(&format!("<h1 class=\"doc\">{}</h1>\n", html_escape(&title)));
        if !author.is_empty() || !date.is_empty() {
            let by: Vec<String> = [author.clone(), date.clone()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            body.push_str(&format!(
                "<p class=\"byline\">{}</p>\n",
                html_escape(&by.join(" · "))
            ));
        }
        chapters.push(Chapter {
            file: "text/title.xhtml".into(),
            id: "titulo".into(),
            title: title.clone(),
            xhtml: String::new(), // se envuelve luego
        });
        // guardamos el cuerpo provisional en un mapa aparte
        chapters.last_mut().unwrap().xhtml = body;
    }

    let mut sec_no = 0usize;
    let mut cur: Option<Chapter> = None;
    let mut cur_body = String::new();
    // enlaces a encabezados ya vistos: ancla → (archivo, id)
    let mut anchor_targets: BTreeMap<String, String> = BTreeMap::new();

    // abre el capítulo actual y lo vuelca cuando llega otro `section`
    macro_rules! flush {
        () => {
            if let Some(mut ch) = cur.take() {
                ch.xhtml = cur_body.clone();
                chapters.push(ch);
                cur_body.clear();
            }
        };
    }

    for block in &docm.blocks {
        match block {
            Block::Heading(h) if h.level == 1 => {
                flush!();
                sec_no += 1;
                let anchor = match &h.label {
                    Some(l) => l.clone(),
                    None => format!(
                        "sec-{}",
                        h.number
                            .clone()
                            .unwrap_or_else(|| sec_no.to_string())
                            .replace('.', "-")
                    ),
                };
                let id = format!("sec{}", sec_no);
                anchor_targets.insert(anchor.clone(), format!("text/sec{}.xhtml#{}", sec_no, id));
                let plain = doc::plain_text_in(&h.content, values, &numbering.labels);
                let num = h
                    .number
                    .clone()
                    .map(|n| format!("{}  ", n))
                    .unwrap_or_default();
                cur = Some(Chapter {
                    file: format!("text/sec{}.xhtml", sec_no),
                    id,
                    title: format!("{}{}", num, plain),
                    xhtml: String::new(),
                });
                let num_html = match &h.number {
                    Some(n) => format!("<span class=\"hn\">{}</span> ", html_escape(n)),
                    None => String::new(),
                };
                cur_body.push_str(&format!(
                    "<h1 id=\"{}\">{}{}</h1>\n",
                    cur.as_ref().unwrap().id,
                    num_html,
                    inline_html(&h.content, &cx)
                ));
            }
            Block::Heading(h) => {
                if cur.is_none() {
                    // encabezado suelto antes de la primera sección → capítulo 1
                    sec_no += 1;
                    cur = Some(Chapter {
                        file: format!("text/sec{}.xhtml", sec_no),
                        id: format!("sec{}", sec_no),
                        title: title.clone(),
                        xhtml: String::new(),
                    });
                }
                let tag = format!("h{}", h.level + 1);
                let anchor = match &h.label {
                    Some(l) => l.clone(),
                    None => format!(
                        "sec-{}",
                        h.number.clone().unwrap_or_default().replace('.', "-")
                    ),
                };
                // el ancla vive en el capítulo que se está escribiendo
                if let Some(c) = &cur {
                    anchor_targets.insert(anchor.clone(), format!("{}#{}", c.file, anchor));
                }
                let num = match &h.number {
                    Some(n) => format!("<span class=\"hn\">{}</span> ", html_escape(n)),
                    None => String::new(),
                };
                cur_body.push_str(&format!(
                    "<{0} id=\"{1}\">{2}{3}</{0}>\n",
                    tag,
                    html_escape(&anchor),
                    num,
                    inline_html(&h.content, &cx)
                ));
            }
            Block::Paragraph(p) => {
                if let Some(mark) = &p.theorem {
                    let id = mark
                        .label
                        .as_ref()
                        .map(|l| format!(" id=\"{}\"", html_escape(l)))
                        .unwrap_or_default();
                    cur_body.push_str(&format!(
                        "<p class=\"theorem\"{}><strong>{} {}.</strong> {}</p>\n",
                        id,
                        mark.kind.spanish(),
                        html_escape(mark.number.as_deref().unwrap_or("?")),
                        inline_html(&p.content, &cx)
                    ));
                } else {
                    cur_body.push_str(&format!("<p>{}</p>\n", inline_html(&p.content, &cx)));
                }
            }
            Block::Math(m) => {
                let num = match &m.number {
                    Some(n) => format!("<span class=\"mn\">{}</span>", html_escape(n)),
                    None => String::new(),
                };
                let anchor = match &m.label {
                    Some(l) => format!(" id=\"{}\"", html_escape(l)),
                    None => String::new(),
                };
                cur_body.push_str(&format!(
                    "<div class=\"eq\"{0}><span class=\"eqbody\">{1}</span>{2}</div>\n",
                    anchor,
                    crate::math_html(&m.ast, &cx),
                    num
                ));
            }
            Block::List(l) => {
                let tag = if l.ordered { "ol" } else { "ul" };
                cur_body.push_str(&format!("<{tag}>\n"));
                for item in &l.items {
                    cur_body.push_str(&format!("<li>{}</li>\n", inline_html(item, &cx)));
                }
                cur_body.push_str(&format!("</{tag}>\n"));
            }
            Block::Table(t) => {
                cur_body.push_str("<table>\n");
                if let Some(caption) = &t.caption {
                    cur_body.push_str(&format!(
                        "<caption><strong>Tabla {}.</strong> {}</caption>\n",
                        t.number.as_deref().unwrap_or("?"),
                        inline_html(caption, &cx)
                    ));
                }
                cur_body.push_str("<thead>\n<tr>");
                for (c, cell) in t.header.iter().enumerate() {
                    let al = match t.align.get(c).copied().unwrap_or(doc::Align::Left) {
                        doc::Align::Left => "",
                        doc::Align::Right => " class=\"r\"",
                        doc::Align::Center => " class=\"c\"",
                        doc::Align::Decimal => " class=\"d\"",
                    };
                    cur_body.push_str(&format!("<th{al}>{}</th>", inline_html(cell, &cx)));
                }
                cur_body.push_str("</tr>\n</thead>\n<tbody>\n");
                for row in &t.rows {
                    cur_body.push_str("<tr>");
                    for (c, cell) in row.iter().enumerate() {
                        let al = match t.align.get(c).copied().unwrap_or(doc::Align::Left) {
                            doc::Align::Left => "",
                            doc::Align::Right => " class=\"r\"",
                            doc::Align::Center => " class=\"c\"",
                            doc::Align::Decimal => " class=\"d\"",
                        };
                        let content = if t.align.get(c) == Some(&doc::Align::Decimal) {
                            let raw = doc::plain_text_in(cell, cx.values, cx.labels);
                            let (left, right) = super::decimal_widths(t, c, cx.values, cx.labels);
                            super::html_decimal_cell(&raw, left, right)
                        } else {
                            inline_html(cell, &cx)
                        };
                        cur_body.push_str(&format!("<td{al}>{}</td>", content));
                    }
                    cur_body.push_str("</tr>\n");
                }
                cur_body.push_str("</tbody>\n</table>\n");
                if let Some(source) = &t.source {
                    cur_body.push_str(&format!(
                        "<p class=\"table-source\">Fuente: {}</p>\n",
                        inline_html(source, &cx)
                    ));
                }
            }
            Block::Figure(f) => {
                let num = f.number.clone().unwrap_or_default();
                cur_body.push_str("<figure>\n");
                if let Some(src) = &f.source {
                    let name = img_name(src, &mut img_seen);
                    if let Some(name) = name {
                        images.push((src.clone(), name.clone()));
                        let alt = f.alt.clone().unwrap_or_default();
                        cur_body.push_str(&format!(
                            "<img src=\"images/{}\" alt=\"{}\" style=\"width:{}%\">\n",
                            html_escape(&name),
                            html_escape(&alt),
                            (f.width * 100.0).round() as i32
                        ));
                    }
                }
                let cap: Vec<doc::Inline> = match (&f.caption, &f.title) {
                    (Some(c), _) => c.clone(),
                    (None, Some(t)) => t.clone(),
                    _ => Vec::new(),
                };
                if !cap.is_empty() {
                    let anchor = match &f.label {
                        Some(l) => format!(" id=\"{}\"", html_escape(l)),
                        None => String::new(),
                    };
                    cur_body.push_str(&format!(
                        "<figcaption{}><span class=\"figlabel\">Figura {}</span> {}</figcaption>\n",
                        anchor,
                        html_escape(&num),
                        inline_html(&cap, &cx)
                    ));
                }
                cur_body.push_str("</figure>\n");
            }
            Block::References(_) => {
                let entries = doc::references_ordered(docm, docm.template, numbering);
                cur_body.push_str("<section class=\"references\">\n<h2 class=\"refhead\">Referencias</h2>\n<ol class=\"reflist\">\n");
                for (key, text, num) in entries {
                    let (shown, prefix) = match docm.template {
                        doc::Template::Apa => (text.clone(), String::new()),
                        _ => (text.clone(), format!("[{}] ", num)),
                    };
                    cur_body.push_str(&format!(
                        "<li id=\"ref-{}\">{}{}</li>\n",
                        html_escape(&key),
                        html_escape(&prefix),
                        html_escape(&shown)
                    ));
                }
                cur_body.push_str("</ol>\n</section>\n");
            }
            Block::Quote(q) => {
                cur_body.push_str("<blockquote class=\"quote\">\n");
                for paragraph in &q.paragraphs {
                    cur_body.push_str(&format!("<p>{}</p>\n", inline_html(paragraph, &cx)));
                }
                cur_body.push_str("</blockquote>\n");
            }
            Block::Note(n) => {
                cur_body.push_str("<aside class=\"note\" role=\"note\">\n");
                if let Some(title) = &n.title {
                    cur_body.push_str(&format!("<strong>{}</strong>\n", inline_html(title, &cx)));
                }
                for paragraph in &n.paragraphs {
                    cur_body.push_str(&format!("<p>{}</p>\n", inline_html(paragraph, &cx)));
                }
                cur_body.push_str("</aside>\n");
            }
            Block::Code(c) => {
                let class = c
                    .language
                    .as_ref()
                    .map(|lang| format!(" class=\"language-{}\"", html_escape(lang)))
                    .unwrap_or_default();
                cur_body.push_str(&format!(
                    "<pre><code{class}>{}</code></pre>\n",
                    html_escape(&c.code)
                ));
            }
            Block::Calc(_) | Block::Assert(_) => {}
        }
    }
    flush!();

    // notas al pie del documento → van en el capítulo donde se citan; aquí, por
    // simplicidad y sin perder ninguna, en `text/notes.xhtml` si existen
    let notes: Vec<(usize, Vec<doc::Inline>)> = cx.notes.borrow().clone();
    if !notes.is_empty() {
        let mut b = String::from("<h1>Notas</h1>\n<ol class=\"footnotes\">\n");
        for (n, c) in &notes {
            b.push_str(&format!(
                "<li id=\"fn-{}\">{}</li>\n",
                n,
                inline_html(c, &cx)
            ));
        }
        b.push_str("</ol>\n");
        chapters.push(Chapter {
            file: "text/notes.xhtml".into(),
            id: "notas".into(),
            title: "Notas".into(),
            xhtml: b,
        });
    }

    // ---- envuelve cada capítulo en un documento XHTML válido ----------------
    let wrap = |ch: &Chapter, body: &str| -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"es\" xml:lang=\"es\">\n<head>\n<meta charset=\"utf-8\"/>\n<title>{}</title>\n<link rel=\"stylesheet\" type=\"text/css\" href=\"../style.css\"/>\n</head>\n<body class=\"template-{}\">\n{}\n</body>\n</html>\n",
            html_escape(&ch.title),
            docm.template.name(),
            body
        )
    };
    for ch in chapters.iter_mut() {
        let body = std::mem::take(&mut ch.xhtml);
        ch.xhtml = wrap(ch, &body);
    }

    // ---- nav.xhtml: el índice real (numbering.toc) ---------------------------
    let mut nav = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"es\" xml:lang=\"es\">\n<head>\n<meta charset=\"utf-8\"/>\n<title>Índice</title>\n<link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/>\n</head>\n<body>\n<nav epub:type=\"toc\" id=\"toc\">\n<h1>Índice</h1>\n<ol>\n",
    );
    let mut nav_entries: Vec<(String, String)> = Vec::new(); // (href, título)
    for e in &numbering.toc {
        let plain = doc::plain_text_in(&e.title, values, &numbering.labels);
        // ¿a qué capítulo pertenece? por el ancla o por el número de sección
        let href = match anchor_targets.get(&e.anchor) {
            Some(h) => h.clone(),
            None => {
                // nivel > 1: se ancla en el capítulo cuya sección numérica es prefijo
                let num = &e.number;
                let hit = chapters.iter().find(|c| {
                    c.title.starts_with(&format!("{}  ", num))
                        || c.title.starts_with(&format!("{} ", num))
                });
                match hit {
                    Some(c) => format!("{}#{}", c.file, html_escape(&e.anchor)),
                    None => format!(
                        "{}#{}",
                        chapters
                            .last()
                            .map(|c| c.file.as_str())
                            .unwrap_or("text/title.xhtml"),
                        html_escape(&e.anchor)
                    ),
                }
            }
        };
        nav.push_str(&format!(
            "<li><a href=\"{}\">{} {}</a></li>\n",
            html_escape(&href),
            html_escape(&e.number),
            html_escape(&plain)
        ));
        nav_entries.push((href, format!("{} {}", e.number, plain)));
    }
    nav.push_str("</ol>\n</nav>\n</body>\n</html>\n");

    // ---- content.opf: manifiesto, espina y metadatos -------------------------
    // identificador único determinista (sin reloj)
    let ident = format!(
        "urn:durero:{}",
        md5_hex_str(&format!("{}|{}|{}", title, author, date))
    );
    let modified = if date.len() == 10 && date.as_bytes()[4] == b'-' {
        format!("{}T00:00:00Z", date)
    } else {
        "1980-01-01T00:00:00Z".to_string()
    };
    let mut manifest = String::new();
    manifest.push_str("    <item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
    manifest.push_str("    <item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>\n");
    for (i, ch) in chapters.iter().enumerate() {
        manifest.push_str(&format!(
            "    <item id=\"ch{}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>\n",
            i + 1,
            ch.file.trim_start_matches("text/")
        ));
    }
    let mut img_items = String::new();
    for (i, (_, name)) in images.iter().enumerate() {
        let mt = match Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            _ => "application/octet-stream",
        };
        img_items.push_str(&format!(
            "    <item id=\"img{}\" href=\"images/{}\" media-type=\"{}\"/>\n",
            i + 1,
            html_escape(name),
            mt
        ));
    }
    manifest.push_str(&img_items);
    let mut spine = String::new();
    for i in 0..chapters.len() {
        spine.push_str(&format!("    <itemref idref=\"ch{}\"/>\n", i + 1));
    }
    let creator = if author.is_empty() {
        String::new()
    } else {
        format!("    <dc:creator>{}</dc:creator>\n", html_escape(&author))
    };
    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"pub-id\" xml:lang=\"es\">\n  <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n    <dc:identifier id=\"pub-id\">{}</dc:identifier>\n    <dc:title>{}</dc:title>\n    <dc:language>es</dc:language>\n{}    <meta property=\"dcterms:modified\">{}</meta>\n  </metadata>\n  <manifest>\n{}  </manifest>\n  <spine>\n{}  </spine>\n</package>\n",
        html_escape(&ident),
        html_escape(&title),
        creator,
        modified,
        manifest,
        spine
    );

    let container = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n  <rootfiles>\n    <rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/>\n  </rootfiles>\n</container>\n";

    // ---- ensambla el ZIP: mimetype primero y sin comprimir -------------------
    let mut entries: Vec<Entry> = vec![
        Entry {
            name: "mimetype".into(),
            data: b"application/epub+zip".to_vec(),
        },
        Entry {
            name: "META-INF/container.xml".into(),
            data: container.as_bytes().to_vec(),
        },
        Entry {
            name: "OEBPS/content.opf".into(),
            data: opf.as_bytes().to_vec(),
        },
        Entry {
            name: "OEBPS/nav.xhtml".into(),
            data: nav.as_bytes().to_vec(),
        },
        Entry {
            name: "OEBPS/style.css".into(),
            data: crate::CSS.as_bytes().to_vec(),
        },
    ];
    for ch in &chapters {
        entries.push(Entry {
            name: format!("OEBPS/{}", ch.file),
            data: ch.xhtml.as_bytes().to_vec(),
        });
    }
    for (src, name) in &images {
        if let Some(p) = base_dir
            .map(|b| b.join(src))
            .or_else(|| Some(Path::new(src).to_path_buf()))
        {
            if let Ok(data) = std::fs::read(&p) {
                entries.push(Entry {
                    name: format!("OEBPS/images/{}", name),
                    data,
                });
            }
        }
    }
    let zip = zip_stored(&entries);
    let _ = syn;
    let file = format!("{}.epub", slugify(&title));
    (file, zip)
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "libro".into()
    } else {
        out
    }
}

/// MD5 en hex (para el identificador determinista del libro): reutiliza una
/// implementación mínima local — no la del PDF.
fn md5_hex_str(s: &str) -> String {
    md5_hex(s.as_bytes())
}

/// MD5 propio (RFC 1321). Copia deliberada: el CLI no depende de `durero-pdf`
/// para el EPUB (los módulos del CLI no ven `durero-pdf` en su API).
pub fn md5_hex(data: &[u8]) -> String {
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
    let (mut a0, mut b0, mut c0, mut d0) = (
        0x6745_2301u32,
        0xefcd_ab89u32,
        0x98ba_dcfeu32,
        0x1032_5476u32,
    );
    for chunk in msg.chunks(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            let x = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(x.rotate_left(S[i]));
            a = tmp;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_conoce_su_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn zip_stored_es_un_zip_valido() {
        let z = zip_stored(&[
            Entry {
                name: "mimetype".into(),
                data: b"application/epub+zip".to_vec(),
            },
            Entry {
                name: "a.txt".into(),
                data: b"hola".to_vec(),
            },
        ]);
        assert_eq!(&z[..4], &[0x50, 0x4b, 0x03, 0x04]);
        // múltiplo de bytes, con el EOCD al final
        assert_eq!(&z[z.len() - 22..z.len() - 18], &[0x50, 0x4b, 0x05, 0x06]);
        // el primer nombre es 'mimetype' en offset 30 y el método es 0 (stored)
        assert_eq!(&z[8..10], &[0, 0]);
        assert_eq!(&z[30..38], b"mimetype");
        // el tamaño central declara 2 entradas
        let eocd = &z[z.len() - 22..];
        assert_eq!(u16::from_le_bytes([eocd[10], eocd[11]]), 2);
    }
}
