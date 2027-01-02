//! Renderizado HTML y generación de estilos CSS para el documento.

use super::*;

/// OUT-05: `--embed` — la figura como `data:` URI base64 (un solo archivo).
fn data_uri(src: &str, base_dir: Option<&Path>) -> Option<String> {
    let p = match base_dir {
        Some(d) if !d.as_os_str().is_empty() => d.join(src),
        _ => PathBuf::from(src),
    };
    let bytes = std::fs::read(&p).ok()?;
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    };
    Some(format!("data:{};base64,{}", mime, b64(&bytes)))
}

/// Base64 propio (RFC 4648), sin dependencias.
fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 0x03) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[(((b[1] & 0x0f) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(b[2] & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub(crate) fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Render de una secuencia en línea → HTML: texto, marcas, interpolaciones,
/// referencias y fórmulas.
pub(crate) struct Ctx<'a> {
    pub(crate) values: &'a BTreeMap<String, String>,
    pub(crate) labels: &'a BTreeMap<String, String>,
    /// notas al pie en orden de aparición: (número, contenido)
    pub(crate) notes: std::cell::RefCell<Vec<(usize, Vec<doc::Inline>)>>,
    /// RFC-0004: referencias y numeración de citas
    pub(crate) refs: BTreeMap<String, String>,
    pub(crate) numbering: &'a doc::Numbering,
    pub(crate) template: doc::Template,
}

pub(crate) fn inline_html(inlines: &[doc::Inline], cx: &Ctx) -> String {
    let mut out = String::new();
    for inl in inlines {
        match inl {
            doc::Inline::Text(t) => out.push_str(&html_escape(t)),
            doc::Inline::Code(c) => out.push_str(&format!("<code>{}</code>", html_escape(c))),
            doc::Inline::Bold(v) => {
                out.push_str(&format!("<strong>{}</strong>", inline_html(v, cx)))
            }
            doc::Inline::Italic(v) => out.push_str(&format!("<em>{}</em>", inline_html(v, cx))),
            doc::Inline::Link { text, href } => out.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                html_escape(href),
                inline_html(text, cx)
            )),
            doc::Inline::Interp {
                name, thousands, ..
            } => {
                let raw = cx.values.get(name).cloned().unwrap_or_else(|| "¿?".into());
                out.push_str(&format!(
                    "<span class=\"v\">{}</span>",
                    html_escape(&doc::present(&raw, *thousands))
                ));
            }
            doc::Inline::Ref { label, .. } => {
                let num = cx.labels.get(label).cloned().unwrap_or_default();
                let display = if num.is_empty() { label.clone() } else { num };
                out.push_str(&format!(
                    "<a class=\"ref\" href=\"#{}\">{}</a>",
                    html_escape(label),
                    html_escape(&display)
                ));
            }
            doc::Inline::Math { node, .. } => {
                out.push_str(&format!("<span class=\"m\">{}</span>", math_html(node, cx)));
            }
            doc::Inline::Footnote { content, .. } => {
                let mut notes = cx.notes.borrow_mut();
                let n = notes.len() + 1;
                notes.push((n, content.clone()));
                out.push_str(&format!(
                    "<sup class=\"fnref\"><a href=\"#fn-{n}\" id=\"fnref-{n}\">[{n}]</a></sup>"
                ));
            }
            doc::Inline::Cite { key, locator, .. } => {
                let shown = doc::cite_display(key, locator, cx.template, cx.numbering, &cx.refs);
                out.push_str(&format!(
                    "<span class=\"cite\"><a href=\"#ref-{}\">{}</a></span>",
                    html_escape(key),
                    html_escape(&shown)
                ));
            }
        }
    }
    out
}

/// Fórmula en línea → HTML plano (subconjunto TeX: itálica, ^, _, frac, sqrt).
pub(crate) fn math_html(node: &doc::math::MathNode, cx: &Ctx) -> String {
    use doc::math::MathNode as M;
    let rec = |n: &M| math_html(n, cx);
    match node {
        M::Row(v) => v.iter().map(rec).collect(),
        M::Ident(s) => format!("<i>{}</i>", html_escape(s)),
        M::Number(s) | M::Op(s) | M::Text(s) => html_escape(s),
        M::Greek(s) | M::Symbol(s) => html_escape(s),
        M::Frac(a, b) => format!("<span class=\"frac\"><span>{}</span><span>{}</span></span>", rec(a), rec(b)),
        M::Sqrt(x) => format!("<span class=\"sqrt\">√<span>{}</span></span>", rec(x)),
        M::Script { base, sup, sub } => {
            let mut s = rec(base);
            if let Some(x) = sub {
                s.push_str(&format!("<sub>{}</sub>", rec(x)));
            }
            if let Some(x) = sup {
                s.push_str(&format!("<sup>{}</sup>", rec(x)));
            }
            s
        }
        M::BigOp { kind, sup, sub } => {
            let g = match kind.as_str() {
                "sum" => "∑",
                "prod" => "∏",
                _ => "∫",
            };
            let mut s = g.to_string();
            if let Some(x) = sub {
                s.push_str(&format!("<sub>{}</sub>", rec(x)));
            }
            if let Some(x) = sup {
                s.push_str(&format!("<sup>{}</sup>", rec(x)));
            }
            s
        }
        M::Interp { name } => {
            let raw = cx.values.get(name).cloned().unwrap_or_else(|| "?".into());
            format!("<span class=\"v\">{}</span>", html_escape(&raw))
        }
        M::Space(em) => {
            if *em > 0.0 { "&thinsp;".to_string() } else { String::new() }
        }
        M::Delimited { left, right, body } => format!("<span class=\"math-delimited\"><span class=\"math-delim\">{}</span>{}<span class=\"math-delim\">{}</span></span>", html_escape(left), rec(body), html_escape(right)),
        M::Grid { env, rows } => {
            let mut html = String::from("<span class=\"math-grid\">");
            if env == "bmatrix" { html.push_str("<span class=\"math-delim\">[</span>"); }
            if env == "pmatrix" { html.push_str("<span class=\"math-delim\">(</span>"); }
            html.push_str("<table class=\"math-matrix\"><tbody>");
            for row in rows {
                html.push_str("<tr>");
                for (i, cell) in row.iter().enumerate() {
                    let class = if env == "aligned" && i == 0 { " class=\"math-left\"" } else { "" };
                    html.push_str(&format!("<td{}>{}</td>", class, rec(cell)));
                }
                html.push_str("</tr>");
            }
            html.push_str("</tbody></table>");
            if env == "bmatrix" { html.push_str("<span class=\"math-delim\">]</span>"); }
            if env == "pmatrix" { html.push_str("<span class=\"math-delim\">)</span>"); }
            html.push_str("</span>");
            html
        }
    }
}

pub(crate) fn decimal_widths(
    t: &doc::TableBlock,
    column: usize,
    values: &BTreeMap<String, String>,
    labels: &BTreeMap<String, String>,
) -> (usize, usize) {
    let mut left = 0usize;
    let mut right = 0usize;
    for row in &t.rows {
        if let Some(cell) = row.get(column) {
            let raw = doc::plain_text_in(cell, values, labels);
            if raw.chars().any(|c| c.is_ascii_digit())
                && raw
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | ' '))
            {
                let (a, b) = raw.trim().split_once('.').unwrap_or((raw.trim(), ""));
                left = left.max(a.chars().count());
                right = right.max(b.chars().count());
            }
        }
    }
    (left, right)
}

pub(crate) fn html_decimal_cell(raw: &str, left: usize, right: usize) -> String {
    let raw = raw.trim();
    if !raw.chars().any(|c| c.is_ascii_digit())
        || !raw
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | ' '))
    {
        return html_escape(raw);
    }
    let (whole, frac, has_dot) = match raw.split_once('.') {
        Some((a, b)) => (a, b, true),
        None => (raw, "", false),
    };
    let dot = if has_dot {
        "."
    } else {
        "<span class=\"dec-dot\" aria-hidden=\"true\">.</span>"
    };
    format!("<span class=\"decimal-cell\"><span class=\"dec-int\" style=\"width:{}ch\">{}</span>{}<span class=\"dec-frac\" style=\"width:{}ch\">{}</span></span>", left, html_escape(whole), dot, right, html_escape(frac))
}

fn html_block_identity(block: &doc::Block) -> (&'static str, Option<&str>, Option<u8>) {
    match block {
        doc::Block::Heading(heading) => (
            match heading.level {
                1 => "h1",
                2 => "h2",
                3 => "h3",
                _ => "h4",
            },
            heading.label.as_deref(),
            Some(heading.level),
        ),
        doc::Block::Paragraph(paragraph) => (
            "paragraph",
            paragraph
                .theorem
                .as_ref()
                .and_then(|mark| mark.label.as_deref()),
            None,
        ),
        doc::Block::Math(math) => ("math", math.label.as_deref(), None),
        doc::Block::Table(_) => ("table", None, None),
        doc::Block::Figure(figure) => ("figure", figure.label.as_deref(), None),
        doc::Block::List(_) => ("list", None, None),
        doc::Block::References(_) => ("reference", None, None),
        doc::Block::Quote(_) => ("quote", None, None),
        doc::Block::Note(_) => ("note", None, None),
        doc::Block::Code(_) | doc::Block::Calc(_) => ("code", None, None),
        doc::Block::Assert(_) => ("note", None, None),
    }
}

fn html_column_reset_marker() -> String {
    String::from("<div class=\"durt-column-reset\" aria-hidden=\"true\"></div>")
}

fn html_column_slot_markers(column: u8) -> String {
    if column <= 1 {
        return String::new();
    }
    let mut markers = html_column_reset_marker();
    for _ in 1..column {
        markers.push_str("<div class=\"durt-column-step\" aria-hidden=\"true\"></div>");
    }
    markers
}

fn html_column_placement(
    column: u8,
    span: u8,
    available_columns: u8,
    is_cover: bool,
) -> Option<(String, String)> {
    if is_cover
        || column == 0
        || span == 0
        || u16::from(column) + u16::from(span) - 1 > u16::from(available_columns)
        || (column == 1 && span == 1)
    {
        return None;
    }
    let attrs = if span == 1 {
        format!(" data-durt-column=\"{column}\"")
    } else {
        format!(" data-durt-column=\"{column}\" data-durt-column-span=\"{span}\"")
    };
    let markers = if span > 1 {
        html_column_reset_marker()
    } else {
        html_column_slot_markers(column)
    };
    Some((attrs, markers))
}

fn html_design_attrs(
    v2: bool,
    component: &str,
    label: Option<&str>,
    heading_level: Option<u8>,
    occurrence: u32,
    is_last: bool,
    within: Option<&str>,
) -> String {
    if !v2 {
        return String::new();
    }
    let mut attrs = format!(
        " data-durt-component=\"{}\" data-durt-occurrence=\"{}\" data-durt-occurrence-parity=\"{}\"",
        component,
        occurrence,
        if occurrence % 2 == 0 { "even" } else { "odd" },
    );
    if occurrence == 1 {
        attrs.push_str(" data-durt-first=\"true\"");
    }
    if is_last {
        attrs.push_str(" data-durt-last=\"true\"");
    }
    if let Some(label) = label {
        attrs.push_str(&format!(" data-durt-label=\"{}\"", html_escape(label)));
    }
    if let Some(level) = heading_level {
        attrs.push_str(&format!(" data-durt-heading-level=\"{level}\""));
    }
    if let Some(within) = within {
        attrs.push_str(&format!(" data-durt-within=\"{}\"", html_escape(within)));
    }
    attrs
}

#[allow(clippy::too_many_arguments)] // rendering options retained as explicit parameters
pub(super) fn render_html(
    docm: &doc::Document,
    values: &BTreeMap<String, String>,
    syn: &synth::Synthesis,
    numbering: &doc::Numbering,
    embed: bool,
    base_dir: Option<&Path>,
    theme: &str,
    theme_explicit: bool,
    page_size: Option<&str>,
    margin: Option<f64>,
    style: Option<&template::StyleOverrides>,
) -> String {
    let cx = Ctx {
        values,
        labels: &numbering.labels,
        notes: std::cell::RefCell::new(Vec::new()),
        refs: doc::reference_map(docm),
        numbering,
        template: docm.template,
    };
    let mut body = String::new();
    let mut cover = String::new();
    let mut cover_placements = Vec::<(i32, usize, String)>::new();
    let mut ordered_body_placements = Vec::<(i32, usize, String)>::new();
    let has_cover_region = style.is_some_and(|style| {
        style
            .layout
            .regions
            .values()
            .any(|region| region.role == Some(template::RegionRole::Cover))
    });
    let v2_design = style.is_some_and(|style| style.design.version == 2);

    if let Some(t) = &docm.meta.title {
        let attrs = html_design_attrs(v2_design, "title", None, None, 1, true, None);
        cover.push_str(&format!(
            "<h1 class=\"doc\"{attrs}>{}</h1>\n",
            inline_html(t, &cx)
        ));
    }
    let mut by: Vec<String> = Vec::new();
    if let Some(a) = &docm.meta.author {
        by.push(inline_html(a, &cx));
    }
    if let Some(d) = &docm.meta.date {
        by.push(inline_html(d, &cx));
    }
    if !by.is_empty() {
        let attrs = html_design_attrs(v2_design, "byline", None, None, 1, true, None);
        cover.push_str(&format!(
            "<p class=\"byline\"{attrs}>{}</p>\n",
            by.join(" · ")
        ));
    }

    if numbering.toc.len() >= 2 {
        let attrs = html_design_attrs(v2_design, "toc", None, None, 1, true, None);
        cover.push_str(&format!(
            "<nav class=\"toc\"{attrs}><div class=\"toc-title\">Índice</div><ol>\n"
        ));
        for e in &numbering.toc {
            cover.push_str(&format!(
                "<li class=\"l{}\"><a href=\"#{}\"><span class=\"n\">{}</span> {}</a></li>\n",
                e.level,
                html_escape(&e.anchor),
                html_escape(&e.number),
                inline_html(&e.title, &cx)
            ));
        }
        cover.push_str("</ol></nav>\n");
    }
    if !has_cover_region {
        body.push_str(&cover);
    }

    let mut component_totals = BTreeMap::<String, u32>::new();
    for block in &docm.blocks {
        if matches!(block, doc::Block::Calc(_) | doc::Block::Assert(_)) {
            continue;
        }
        let (component, _, _) = html_block_identity(block);
        *component_totals.entry(component.to_owned()).or_default() += 1;
    }
    let mut component_seen = BTreeMap::<String, u32>::new();
    let table_head_total = component_totals.get("table").copied().unwrap_or_default();
    let mut table_head_seen = 0u32;
    let table_caption_total = docm
        .blocks
        .iter()
        .filter(|block| matches!(block, doc::Block::Table(table) if table.caption.is_some()))
        .count() as u32;
    let mut table_caption_seen = 0u32;
    let table_row_total = docm
        .blocks
        .iter()
        .map(|block| match block {
            doc::Block::Table(table) => table.rows.len() as u32,
            _ => 0,
        })
        .sum::<u32>();
    let mut table_row_seen = 0u32;
    let figure_caption_total = docm
        .blocks
        .iter()
        .filter(|block| matches!(block, doc::Block::Figure(figure) if figure.caption.as_ref().or(figure.title.as_ref()).is_some_and(|text| !text.is_empty())))
        .count() as u32;
    let mut figure_caption_seen = 0u32;
    let mut section_stack = Vec::<(u8, String)>::new();
    for (block_index, block) in docm.blocks.iter().enumerate() {
        let block_output_start = body.len();
        let (component, label, heading_level) = html_block_identity(block);
        let within = section_stack
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let is_visual_block = !matches!(block, doc::Block::Calc(_) | doc::Block::Assert(_));
        let occurrence = component_seen.entry(component.to_owned()).or_default();
        if is_visual_block {
            *occurrence += 1;
        }
        let is_last = is_visual_block
            && *occurrence
                == component_totals
                    .get(component)
                    .copied()
                    .unwrap_or(*occurrence);
        let mut durt_attrs = html_design_attrs(
            v2_design,
            component,
            label,
            heading_level,
            *occurrence,
            is_last,
            (!within.is_empty()).then_some(within.as_str()),
        );
        let resolved_placement = style.map(|style| {
            style.design.resolve_style(template::StyleContext {
                component,
                label,
                heading_level,
                within: (!within.is_empty()).then_some(within.as_str()),
                occurrence: *occurrence,
                is_last,
            })
        });
        let placement_region = resolved_placement
            .as_ref()
            .and_then(|resolved| resolved.region.as_deref());
        let placement_is_cover = placement_region.is_some_and(|region| {
            style.is_some_and(|style| {
                style
                    .layout
                    .regions
                    .get(region)
                    .is_some_and(|layout| layout.role == Some(template::RegionRole::Cover))
            })
        });
        let body_columns = style
            .and_then(|style| {
                style
                    .layout
                    .regions
                    .get("body")
                    .and_then(|layout| layout.columns)
                    .or(style.layout.body_columns)
            })
            .unwrap_or(1);
        let available_columns = placement_region
            .and_then(|region| {
                style
                    .and_then(|style| style.layout.regions.get(region))
                    .and_then(|layout| layout.columns)
            })
            .unwrap_or(body_columns);
        if is_visual_block
            && resolved_placement.as_ref().is_some_and(|resolved| {
                resolved.column.unwrap_or(1) == 1
                    && resolved
                        .column_span
                        .is_some_and(|span| span > 1 && span == available_columns)
            })
        {
            durt_attrs.push_str(" data-durt-column-span=\"all\"");
        } else if let Some((column_attrs, column_markers)) = resolved_placement
            .as_ref()
            .filter(|_| is_visual_block)
            .and_then(|resolved| {
                html_column_placement(
                    resolved.column.unwrap_or(1),
                    resolved.column_span.unwrap_or(1),
                    available_columns,
                    placement_is_cover,
                )
            })
        {
            durt_attrs.push_str(&column_attrs);
            body.push_str(&column_markers);
        }
        match block {
            doc::Block::Heading(h) => {
                let tag = format!("h{}", h.level + 1);
                let anchor = match &h.label {
                    Some(l) => l.clone(),
                    None => format!(
                        "sec-{}",
                        h.number.clone().unwrap_or_default().replace('.', "-")
                    ),
                };
                let num = match &h.number {
                    Some(n) => format!("<span class=\"hn\">{}</span> ", html_escape(n)),
                    None => String::new(),
                };
                body.push_str(&format!(
                    "<{0} id=\"{1}\"{2}>{3}{4}</{0}>\n",
                    tag,
                    html_escape(&anchor),
                    durt_attrs,
                    num,
                    inline_html(&h.content, &cx),
                ));
            }
            doc::Block::Paragraph(p) => {
                if let Some(mark) = &p.theorem {
                    let id = mark
                        .label
                        .as_ref()
                        .map(|l| format!(" id=\"{}\"", html_escape(l)))
                        .unwrap_or_default();
                    let number = mark.number.as_deref().unwrap_or("?");
                    body.push_str(&format!(
                        "<p class=\"theorem theorem-{}\"{}{}><strong>{} {}.</strong> {}</p>\n",
                        match mark.kind {
                            doc::TheoremKind::Theorem => "theorem",
                            doc::TheoremKind::Lemma => "lemma",
                            doc::TheoremKind::Definition => "definition",
                        },
                        id,
                        durt_attrs,
                        mark.kind.spanish(),
                        html_escape(number),
                        inline_html(&p.content, &cx)
                    ));
                } else {
                    body.push_str(&format!(
                        "<p{durt_attrs}>{}</p>\n",
                        inline_html(&p.content, &cx)
                    ));
                }
            }
            doc::Block::Math(m) => {
                let num = match &m.number {
                    Some(n) => format!("<span class=\"mn\">{}</span>", html_escape(n)),
                    None => String::new(),
                };
                let anchor = match &m.label {
                    Some(l) => format!(" id=\"{}\"", html_escape(l)),
                    None => String::new(),
                };
                body.push_str(&format!(
                    "<div class=\"eq\"{0}{1}><span class=\"eqbody\">{2}</span>{3}</div>\n",
                    anchor,
                    durt_attrs,
                    math_html(&m.ast, &cx),
                    num
                ));
            }
            doc::Block::List(l) => {
                let tag = if l.ordered { "ol" } else { "ul" };
                body.push_str(&format!("<{tag}{durt_attrs}>\n"));
                for item in &l.items {
                    body.push_str(&format!("<li>{}</li>\n", inline_html(item, &cx)));
                }
                body.push_str(&format!("</{tag}>\n"));
            }
            doc::Block::Table(t) => {
                body.push_str(&format!("<table{durt_attrs}>\n"));
                if let Some(caption) = &t.caption {
                    table_caption_seen += 1;
                    let caption_attrs = html_design_attrs(
                        v2_design,
                        "table-caption",
                        None,
                        None,
                        table_caption_seen,
                        table_caption_seen == table_caption_total,
                        (!within.is_empty()).then_some(within.as_str()),
                    );
                    body.push_str(&format!(
                        "<caption{caption_attrs}><strong>Tabla {}.</strong> {}</caption>\n",
                        t.number.as_deref().unwrap_or("?"),
                        inline_html(caption, &cx)
                    ));
                }
                table_head_seen += 1;
                let head_attrs = html_design_attrs(
                    v2_design,
                    "table-head",
                    None,
                    None,
                    table_head_seen,
                    table_head_seen == table_head_total,
                    (!within.is_empty()).then_some(within.as_str()),
                );
                body.push_str("<thead>\n<tr>");
                for (c, cell) in t.header.iter().enumerate() {
                    let al = match t.align.get(c).copied().unwrap_or(doc::Align::Left) {
                        doc::Align::Left => "",
                        doc::Align::Right => " class=\"r\"",
                        doc::Align::Center => " class=\"c\"",
                        doc::Align::Decimal => " class=\"d\"",
                    };
                    body.push_str(&format!(
                        "<th{al}{head_attrs}>{}</th>",
                        inline_html(cell, &cx)
                    ));
                }
                body.push_str("</tr>\n</thead>\n<tbody>\n");
                for row in &t.rows {
                    table_row_seen += 1;
                    let row_attrs = html_design_attrs(
                        v2_design,
                        "table-row",
                        None,
                        None,
                        table_row_seen,
                        table_row_seen == table_row_total,
                        (!within.is_empty()).then_some(within.as_str()),
                    );
                    body.push_str(&format!("<tr{row_attrs}>"));
                    for (c, cell) in row.iter().enumerate() {
                        let al = match t.align.get(c).copied().unwrap_or(doc::Align::Left) {
                            doc::Align::Left => "",
                            doc::Align::Right => " class=\"r\"",
                            doc::Align::Center => " class=\"c\"",
                            doc::Align::Decimal => " class=\"d\"",
                        };
                        let content = if t.align.get(c) == Some(&doc::Align::Decimal) {
                            let raw = doc::plain_text_in(cell, cx.values, cx.labels);
                            let (left, right) = decimal_widths(t, c, cx.values, cx.labels);
                            html_decimal_cell(&raw, left, right)
                        } else {
                            inline_html(cell, &cx)
                        };
                        body.push_str(&format!("<td{al}>{}</td>", content));
                    }
                    body.push_str("</tr>\n");
                }
                body.push_str("</tbody>\n</table>\n");
                if let Some(source) = &t.source {
                    body.push_str(&format!(
                        "<p class=\"table-source\">Fuente: {}</p>\n",
                        inline_html(source, &cx)
                    ));
                }
            }
            doc::Block::Figure(f) => {
                let num = f.number.clone().unwrap_or_default();
                body.push_str(&format!("<figure{durt_attrs}>\n"));
                if let Some(src) = &f.source {
                    let alt = f.alt.clone().unwrap_or_default();
                    let uri = if embed {
                        data_uri(src, base_dir).unwrap_or_else(|| src.clone())
                    } else {
                        src.clone()
                    };
                    body.push_str(&format!(
                        "<img src=\"{}\" alt=\"{}\" style=\"width:{}%\">\n",
                        html_escape(&uri),
                        html_escape(&alt),
                        (f.width * 100.0).round() as i32
                    ));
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
                    figure_caption_seen += 1;
                    let caption_attrs = html_design_attrs(
                        v2_design,
                        "figure-caption",
                        f.label.as_deref(),
                        None,
                        figure_caption_seen,
                        figure_caption_seen == figure_caption_total,
                        (!within.is_empty()).then_some(within.as_str()),
                    );
                    body.push_str(&format!(
                        "<figcaption{}{}><span class=\"figlabel\">Figura {}</span> {}</figcaption>\n",
                        anchor,
                        caption_attrs,
                        html_escape(&num),
                        inline_html(&cap, &cx)
                    ));
                }
                body.push_str("</figure>\n");
            }
            doc::Block::References(_) => {
                // RFC-0004: la lista de referencias compuesta al estilo de la plantilla
                let entries = doc::references_ordered(docm, docm.template, numbering);
                body.push_str(&format!(
                    "<section class=\"references\"{durt_attrs}>\n<h2 class=\"refhead\">"
                ));
                body.push_str(match docm.template {
                    doc::Template::Ieee => "References",
                    _ => "Referencias",
                });
                body.push_str("</h2>\n<ol class=\"reflist\">\n");
                let reference_total = entries.len() as u32;
                for (index, (key, text, num)) in entries.into_iter().enumerate() {
                    let reference_attrs = html_design_attrs(
                        v2_design,
                        "reference",
                        Some(&key),
                        None,
                        index as u32 + 1,
                        index as u32 + 1 == reference_total,
                        (!within.is_empty()).then_some(within.as_str()),
                    );
                    let (shown, prefix) = match docm.template {
                        doc::Template::Apa => (text.clone(), String::new()),
                        _ => (text.clone(), format!("[{}] ", num)),
                    };
                    body.push_str(&format!(
                        "<li id=\"ref-{}\"{}>{}{}</li>\n",
                        html_escape(&key),
                        reference_attrs,
                        html_escape(&prefix),
                        html_escape(&shown)
                    ));
                }
                body.push_str("</ol>\n</section>\n");
            }
            doc::Block::Quote(q) => {
                body.push_str(&format!("<blockquote class=\"quote\"{durt_attrs}>\n"));
                for paragraph in &q.paragraphs {
                    body.push_str(&format!("<p>{}</p>\n", inline_html(paragraph, &cx)));
                }
                body.push_str("</blockquote>\n");
            }
            doc::Block::Note(n) => {
                body.push_str(&format!(
                    "<aside class=\"note\" role=\"note\"{durt_attrs}>\n"
                ));
                if let Some(title) = &n.title {
                    body.push_str(&format!("<strong>{}</strong>\n", inline_html(title, &cx)));
                }
                for paragraph in &n.paragraphs {
                    body.push_str(&format!("<p>{}</p>\n", inline_html(paragraph, &cx)));
                }
                body.push_str("</aside>\n");
            }
            doc::Block::Code(c) => {
                let class = c
                    .language
                    .as_ref()
                    .map(|lang| format!(" class=\"language-{}\"", html_escape(lang)))
                    .unwrap_or_default();
                body.push_str(&format!(
                    "<pre{durt_attrs}><code{class}>{}</code></pre>\n",
                    html_escape(&c.code)
                ));
            }
            doc::Block::Calc(_) | doc::Block::Assert(_) => {}
        }
        if let doc::Block::Heading(heading) = block {
            while section_stack
                .last()
                .is_some_and(|(level, _)| *level >= heading.level)
            {
                section_stack.pop();
            }
            let section_name = heading
                .label
                .clone()
                .unwrap_or_else(|| match heading.level {
                    1 => "section".into(),
                    2 => "subsection".into(),
                    3 => "subsubsection".into(),
                    _ => "heading".into(),
                });
            section_stack.push((heading.level, section_name));
        }
        let targets_cover = placement_region.is_some_and(|region| {
            style.is_some_and(|style| {
                style
                    .layout
                    .regions
                    .get(region)
                    .is_some_and(|layout| layout.role == Some(template::RegionRole::Cover))
            })
        });
        if targets_cover && block_output_start < body.len() {
            cover_placements.push((
                resolved_placement
                    .as_ref()
                    .and_then(|resolved| resolved.order)
                    .unwrap_or(block_index as i32),
                block_index,
                body.split_off(block_output_start),
            ));
        } else if (placement_region.is_none()
            || placement_region.is_some_and(|region| {
                style.is_some_and(|style| {
                    style
                        .layout
                        .regions
                        .get(region)
                        .is_some_and(|layout| layout.role == Some(template::RegionRole::Body))
                })
            }))
            && resolved_placement
                .as_ref()
                .is_some_and(|resolved| resolved.order.is_some())
            && block_output_start < body.len()
        {
            let order = resolved_placement
                .as_ref()
                .and_then(|resolved| resolved.order)
                .unwrap_or(block_index as i32);
            ordered_body_placements.push((order, block_index, body.split_off(block_output_start)));
        }
    }
    cover_placements.sort_by_key(|(order, source_index, _)| (*order, *source_index));
    for (_, _, fragment) in cover_placements {
        cover.push_str(&fragment);
    }
    ordered_body_placements.sort_by_key(|(order, source_index, _)| (*order, *source_index));
    for (_, _, fragment) in ordered_body_placements {
        body.push_str(&fragment);
    }

    // notas al pie, en orden de cita
    {
        let notes = cx.notes.borrow();
        if !notes.is_empty() {
            body.push_str("<section class=\"footnotes\">\n<hr>\n<ol>\n");
            for (n, content) in notes.iter() {
                body.push_str(&format!(
                    "<li id=\"fn-{}\">{} <a class=\"fnback\" href=\"#fnref-{}\" aria-label=\"Volver a la llamada\">\u{21A9}</a></li>\n",
                    n,
                    inline_html(content, &cx),
                    n
                ));
            }
            body.push_str("</ol>\n</section>\n");
        }
    }

    let mut contracts: Vec<String> = syn
        .contracts
        .iter()
        .map(|c| match &c.name {
            Some(n) => format!(
                "<li><code>{}</code> <span class=\"cname\">{}</span></li>",
                html_escape(&c.expr),
                html_escape(n)
            ),
            None => format!("<li><code>{}</code></li>", html_escape(&c.expr)),
        })
        .collect();
    contracts.extend(syn.type_contracts.iter().map(|contract| {
        format!(
            "<li><code>tipo: {} : {}</code></li>",
            html_escape(&contract.target),
            html_escape(&contract.expected_type)
        )
    }));
    let vars: Vec<String> = syn
        .interps
        .iter()
        .map(|interp| {
            format!(
                "<tr><td><code>{}</code></td><td>{}</td></tr>",
                html_escape(&interp.name),
                html_escape(values.get(&interp.name).map(|s| s.as_str()).unwrap_or("?"),),
            )
        })
        .collect();

    let style_css = style
        .map(|style| template_style_css(style, docm.template, theme_explicit, page_size, margin))
        .unwrap_or_default();
    let viewport_meta = if style.is_some_and(|style| style.design.version == 2) {
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
    } else {
        ""
    };
    let has_layout = style.is_some_and(|style| {
        style.layout.body_columns.is_some()
            || style.layout.body_gap_pt.is_some()
            || style.layout.flow.is_some()
            || !style.layout.regions.is_empty()
    });
    let header_region = style.and_then(|style| {
        style
            .layout
            .regions
            .values()
            .find(|region| region.role == Some(template::RegionRole::Header))
    });
    let footer_region = style.and_then(|style| {
        style
            .layout
            .regions
            .values()
            .find(|region| region.role == Some(template::RegionRole::Footer))
    });
    let mut main_content = String::new();
    if let Some(style) = style {
        main_content.push_str(&design_ornament_svg(
            &style.design,
            style.page_width_pt.unwrap_or(612.0),
            style.page_height_pt.unwrap_or(792.0),
            "background",
        ));
    }
    if has_cover_region {
        let attrs = html_design_attrs(v2_design, "cover", None, None, 1, true, None);
        main_content.push_str(&format!("<section class=\"durt-cover-region\"{attrs}>"));
        main_content.push_str(&cover);
        main_content.push_str("</section>");
    }
    if has_layout {
        main_content.push_str("<section class=\"durt-body-region\">");
    }
    let mut body_remainder = body.as_str();
    if let Some(region) = header_region {
        if region.rect_pt.is_some() {
            // A cover already forces the transition to a fresh body page.
            // Keep the first reset only when there is no explicit cover; a
            // second break at the start of a named page can strand this header
            // at the end of the cover in Chromium's paginator.
            let reset = "<div class=\"durt-column-reset\" aria-hidden=\"true\"></div>";
            if let Some(reset_pos) = body_remainder.find(reset) {
                let (before_reset, with_reset) = body_remainder.split_at(reset_pos);
                main_content.push_str(before_reset);
                if !has_cover_region {
                    main_content.push_str(reset);
                }
                body_remainder = &with_reset[reset.len()..];
            }
            let title = docm
                .meta
                .title
                .as_ref()
                .map(|title| inline_html(title, &cx))
                .unwrap_or_default();
            let attrs = html_design_attrs(v2_design, "header", None, None, 1, true, None);
            main_content.push_str(&format!(
                "<div class=\"durt-header-region\"{attrs}>{}</div>",
                title
            ));
        }
    }
    main_content.push_str(body_remainder);
    if footer_region.is_some_and(|region| region.rect_pt.is_some()) {
        let attrs = html_design_attrs(v2_design, "footer", None, None, 1, true, None);
        main_content.push_str(&format!("<div class=\"durt-footer-region\"{attrs}></div>"));
    }
    let main_attrs = html_design_attrs(v2_design, "body", None, None, 1, true, None);
    if let Some(style) = style {
        main_content.push_str(&design_ornament_svg(
            &style.design,
            style.page_width_pt.unwrap_or(612.0),
            style.page_height_pt.unwrap_or(792.0),
            "foreground",
        ));
    }
    if has_layout {
        main_content.push_str("</section>");
    }
    format!(
        "<!doctype html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n{}\n<title>Documento verificable</title>\n<style>{}{}{}{}{}{}</style>\n</head>\n<body class=\"template-{} theme-{}\">\n\
<main{main_attrs}>\n{}</main>\n\
<footer>\n<details><summary>Verificación (Durero {}, Ábada rc.1)</summary>\n\
<p>Los valores de este documento no se transcribieron: fueron calculados y verificados por Ábada antes de componerse.</p>\n\
<table><thead><tr><th>valor</th><th>rénder exacto</th></tr></thead><tbody>{}</tbody></table>\n\
<p>Contratos editoriales (si alguno hubiera fallado, este documento no existiría):</p><ul>{}</ul>\n\
</details>\n</footer>\n</body>\n</html>\n",
        viewport_meta,
        CSS,
        template_css(docm.template),
        theme_css(theme),
        style_css,
        page_size_css(page_size),
        margin_css(margin),
        docm.template.name(),
        theme,
        main_content,
        env!("CARGO_PKG_VERSION"),
        vars.join("\n"),
        contracts.join("\n"),
    )
}

mod styles;
pub(crate) use styles::CSS;
use styles::*;

#[cfg(test)]
mod template_style_tests {
    use super::*;

    fn sample_style() -> template::StyleOverrides {
        template::StyleOverrides {
            page_width_pt: Some(420.0),
            page_height_pt: Some(700.0),
            margins_pt: Some([20.0, 30.0, 40.0, 50.0]),
            palette: template::PaletteOverrides {
                ink: Some(template::Rgb {
                    red: 0x12,
                    green: 0x34,
                    blue: 0x56,
                }),
                accent: Some(template::Rgb {
                    red: 0xab,
                    green: 0xcd,
                    blue: 0xef,
                }),
                background: Some(template::Rgb {
                    red: 0xfa,
                    green: 0xfb,
                    blue: 0xfc,
                }),
                soft: Some(template::Rgb {
                    red: 0x66,
                    green: 0x77,
                    blue: 0x88,
                }),
                rule: Some(template::Rgb {
                    red: 0x99,
                    green: 0xaa,
                    blue: 0xbb,
                }),
            },
            ..template::StyleOverrides::default()
        }
    }

    #[test]
    fn v2_estilos_tipados_generan_css_local_sin_interp_retida() {
        let source = r##"durt_version = 2
extends = "article"
token.color.ink = "#132238"
style.body.size_pt = 10.5
style.body.leading_ratio = 1.42
style.body.color = "$token.color.ink"
style.title.size_pt = 34
style.title.weight = 700
style.title.tracking_pt = -0.3
style.title.align = "center"
style.hero.background = "#F4F1E8"
style.hero.width_pt = 280
selector.hero.component = "figure"
selector.hero.label = "fig:main"
selector.hero.style = "hero"
"##;
        let template = template::parse("style.durt", source)
            .unwrap()
            .validate()
            .unwrap();
        let css = design_component_css(&template.design_model(), "body.template-article");
        assert!(css.contains("font-size: 10.5pt"));
        assert!(css.contains("line-height: 1.42"));
        assert!(css.contains("color: #132238"));
        assert!(css.contains("font-size: 34pt"));
        assert!(css.contains("letter-spacing: -0.3pt"));
        assert!(css.contains("text-align: center"));
        assert!(css.contains("[data-durt-component=\"figure\"][data-durt-label=\"fig\\3a main\"]"));
        assert!(css.contains("background-color: #f4f1e8"));
        assert!(css.contains("img { width: 280pt !important;"));
        assert!(!css.contains("$token"));
    }

    #[test]
    fn estilo_de_parrafo_etiquetado_proyecta_sangria_francesa_al_css() {
        let template = template::parse(
            "hanging.durt",
            "durt_version = 2\nextends = \"article\"\nstyle.hanging.hanging_indent_pt = 18\nselector.hanging.component = \"paragraph\"\nselector.hanging.label = \"thm:target\"\nselector.hanging.style = \"hanging\"\n",
        )
        .unwrap()
        .validate()
        .unwrap();
        let css = design_component_css(&template.design_model(), "body.template-article");
        assert!(css.contains("padding-left: 18pt"));
        assert!(css.contains("text-indent: -18pt"));
        assert!(
            css.contains("[data-durt-component=\"paragraph\"][data-durt-label=\"thm\\3a target\"]")
        );

        let unlabeled_selector = template::parse(
            "hanging.durt",
            "durt_version = 2\nextends = \"article\"\nstyle.hanging.hanging_indent_pt = 18\nselector.hanging.component = \"paragraph\"\nselector.hanging.style = \"hanging\"\n",
        )
        .unwrap()
        .validate()
        .unwrap();
        let css = design_component_css(&unlabeled_selector.design_model(), "body.template-article");
        assert!(css.contains("[data-durt-component=\"paragraph\"][data-durt-label]"));
    }

    #[test]
    fn placement_html_coloca_columna_arbitraria_con_reinicio_de_pagina() {
        let (attrs, markers) = html_column_placement(3, 1, 4, false).unwrap();
        assert_eq!(attrs, " data-durt-column=\"3\"");
        assert_eq!(markers.matches("durt-column-reset").count(), 1);
        assert_eq!(markers.matches("durt-column-step").count(), 2);
        assert!(html_column_placement(4, 1, 3, false).is_none());
        let (span_attrs, span_markers) = html_column_placement(2, 2, 4, false).unwrap();
        assert_eq!(
            span_attrs,
            " data-durt-column=\"2\" data-durt-column-span=\"2\""
        );
        assert!(span_markers.contains("durt-column-reset"));
        assert!(!span_markers.contains("durt-column-step"));
        assert!(html_column_placement(4, 2, 4, false).is_none());
        assert!(html_column_placement(2, 1, 4, true).is_none());
    }

    #[test]
    fn atributos_html_v2_representan_contexto_y_ocurrencia() {
        let attrs = html_design_attrs(
            true,
            "table-row",
            Some("fila:uno"),
            None,
            3,
            true,
            Some("section-a subsection-b"),
        );
        assert!(attrs.contains("data-durt-component=\"table-row\""));
        assert!(attrs.contains("data-durt-label=\"fila:uno\""));
        assert!(attrs.contains("data-durt-occurrence=\"3\""));
        assert!(attrs.contains("data-durt-occurrence-parity=\"odd\""));
        assert!(attrs.contains("data-durt-last=\"true\""));
        assert!(attrs.contains("data-durt-within=\"section-a subsection-b\""));
        assert!(
            !html_design_attrs(false, "paragraph", None, None, 1, true, None).contains("data-durt")
        );
    }

    #[test]
    fn css_de_tokens_compartidos_emite_geometria_y_colores_tipados() {
        let css = template_style_css(&sample_style(), doc::Template::Article, false, None, None);
        assert!(css.contains("size: 420.00pt 700.00pt"));
        assert!(css.contains("margin: 20.00pt 30.00pt 40.00pt 50.00pt"));
        assert!(css.contains("color: #123456"));
        assert!(css.contains("color: #abcdef"));
        assert!(css.contains("background-color: #fafbfc"));
        assert!(css.contains("color: #667788"));
        assert!(css.contains("border-color: #99aabb"));
    }

    #[test]
    fn css_de_layout_tipado_emite_regiones_columnas_y_saltos() {
        let mut style = sample_style();
        style.layout.body_columns = Some(3);
        style.layout.body_gap_pt = Some(18.0);
        style.layout.flow = Some(template::LayoutFlow::SectionBreak);
        style.layout.regions.insert(
            "body".into(),
            template::RegionOverrides {
                role: Some(template::RegionRole::Body),
                rect_pt: Some([20.0, 30.0, 360.0, 500.0]),
                columns: Some(2),
                gap_pt: Some(12.0),
            },
        );
        style.layout.regions.insert(
            "cover".into(),
            template::RegionOverrides {
                role: Some(template::RegionRole::Cover),
                rect_pt: Some([10.0, 20.0, 380.0, 500.0]),
                ..Default::default()
            },
        );
        style.layout.regions.insert(
            "header".into(),
            template::RegionOverrides {
                role: Some(template::RegionRole::Header),
                rect_pt: Some([5.0, 10.0, 300.0, 20.0]),
                ..Default::default()
            },
        );
        style.layout.regions.insert(
            "footer".into(),
            template::RegionOverrides {
                role: Some(template::RegionRole::Footer),
                rect_pt: Some([5.0, 550.0, 300.0, 20.0]),
                ..Default::default()
            },
        );
        let css = template_style_css(
            &style,
            doc::Template::Article,
            false,
            Some("A5"),
            Some(12.0),
        );
        assert!(css.contains("@page durero-body { size: 419.53pt 595.28pt; margin: 12.00pt 12.00pt 12.00pt 12.00pt; }"));
        assert!(css.contains(
            ".durt-body-region { page: durero-body; column-count: 2; column-gap: 12.00pt; }"
        ));
        assert!(css.contains(".durt-body-region .durt-column-reset"));
        assert!(css.contains("break-before: page; page-break-before: always"));
        assert!(css.contains(".durt-body-region .durt-column-step"));
        assert!(css.contains("break-before: column"));
        assert!(css.contains("@page durero-cover { size: 419.53pt 595.28pt; margin: 20.00pt 29.53pt 75.28pt 10.00pt; }"));
        assert!(css.contains(
            ".durt-body-region .durt-header-region { position: static; display: block; box-sizing: border-box; width: 300.00pt; height: 20.00pt;"
        ));
        assert!(!css.contains("position: fixed"));
        assert!(!css.contains("counter(page)"));
        assert!(css.contains("break-before: page"));
    }

    #[test]
    fn css_de_layout_tipado_emite_geometria_para_span_parcial() {
        let mut style = sample_style();
        style.layout.body_columns = Some(4);
        style.layout.body_gap_pt = Some(12.0);
        let css = template_style_css(&style, doc::Template::Article, false, None, None);
        assert!(css.contains(
            "[data-durt-column=\"2\"][data-durt-column-span=\"2\"] { column-span: all; width: calc(50.0000% - 6.00pt); margin-left: calc(25.0000% + 3.00pt);"
        ));
    }

    #[test]
    fn flags_de_geometria_se_aplican_despues_de_tokens_y_dark_conserva_contraste() {
        let css = format!(
            "{}{}{}",
            template_style_css(&sample_style(), doc::Template::Article, false, None, None),
            page_size_css(Some("A4")),
            margin_css(Some(18.0)),
        );
        assert!(css.rfind("size: A4").unwrap() > css.find("size: 420.00pt").unwrap());
        assert!(css.rfind("margin: 18.00pt").unwrap() > css.find("margin: 20.00pt").unwrap());

        let dark = template_style_css(&sample_style(), doc::Template::Article, true, None, None);
        assert!(!dark.contains("#123456"));
        assert!(!dark.contains("#fafbfc"));
        assert!(dark.contains("size: 420.00pt 700.00pt"));
    }
}
