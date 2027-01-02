//! Construcción de elementos de flujo para títulos, párrafos, tablas y figuras.

use super::*;

pub(super) fn starts_with_refs(inls: &[Inline]) -> bool {
    for i in inls {
        if let Inline::Text(t) = i {
            let low = t.trim_start().to_lowercase();
            if low.is_empty() {
                continue;
            }
            return low.starts_with("referencias")
                || low.starts_with("references")
                || low.starts_with("bibliografía");
        }
        return false;
    }
    false
}

/// Empuja líneas ya rotas como `El::Line` con desplazamiento x y colores.
#[allow(clippy::too_many_arguments)]
pub(super) fn push_lines(
    out: &mut Out,
    lines: Vec<LineLay>,
    size: f64,
    x_off: f64,
    gap_last: f64,
    color: Option<Color>,
    drop: Option<DropCap>,
    first_line_x: f64,
) {
    push_lines_tag(
        out,
        lines,
        size,
        x_off,
        gap_last,
        color,
        drop,
        first_line_x,
        Tag::P,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_lines_tag(
    out: &mut Out,
    lines: Vec<LineLay>,
    size: f64,
    x_off: f64,
    gap_last: f64,
    color: Option<Color>,
    drop: Option<DropCap>,
    first_line_x: f64,
    tag: Tag,
) {
    let n = lines.len();
    let mut lines = lines.into_iter();
    let mut index = 0;
    while index < n {
        let remaining = n - index;
        let chunk_len = if remaining == 3 { 3 } else { remaining.min(2) };
        let keep_chunk = tag == Tag::P && chunk_len > 1;
        if keep_chunk {
            out.push(El::KeepTogetherStart);
        }
        for _ in 0..chunk_len {
            let i = index;
            let mut line = lines.next().expect("line count is stable");
            let x_offset = if i == 0 { x_off + first_line_x } else { x_off };
            if x_offset != 0.0 {
                for (x, _) in line.spans.iter_mut() {
                    *x += x_offset;
                }
            }
            out.push(El::Line {
                spans: line.spans,
                h: line.h,
                size,
                tracking_pt: line.tracking_pt,
                gap: if i + 1 == n { gap_last } else { 0.0 },
                color,
                background: None,
                drop: if i == 0 { drop.clone() } else { None },
                tag,
            });
            index += 1;
        }
        if keep_chunk {
            out.push(El::KeepTogetherEnd);
        }
    }
}

pub(super) fn heading_els(out: &mut Out, ctx: &Ctx, h: &doc::Heading) {
    let p = ctx.p;
    let col_w = p.geo.col_w();
    let component = match h.level {
        1 => "h1",
        2 => "h2",
        3 => "h3",
        _ => "h4",
    };
    let resolved_style = p.design.resolve_style(StyleContext {
        component,
        label: h.label.as_deref(),
        heading_level: Some(h.level),
        within: ctx.style_within.as_deref(),
        occurrence: ctx.style_occurrence,
        is_last: ctx.style_is_last,
    });
    let size = resolved_number(&resolved_style, "size_pt")
        .or_else(|| design_number(&p.design, &format!("style.{component}.size_pt")))
        .unwrap_or(match h.level {
            1 => p.h1,
            2 => p.h2,
            _ => p.h3,
        })
        * resolved_number(&resolved_style, "optical_scale").unwrap_or(1.0);
    let mut title = doc::plain_text_in(&h.content, ctx.values, ctx.labels);
    if p.numbered {
        if let Some(n) = &h.number {
            title = format!("{}  {}", n, title);
        }
    }
    let small_caps = h.level == 1 && (p.h1_small_caps || p.ieee);
    let heading_family = ctx.heading_font.unwrap_or(p.body_font);
    let bold = heading_family.family_bold();
    let italic = heading_family.family_italic();
    let (mut font, default_color, mut center) = if p.ieee {
        match h.level {
            1 => (bold, Some(p.pal.accent), true),
            2 => (italic, None, false),
            _ => (bold, None, false),
        }
    } else if p.apa {
        match h.level {
            1 => (bold, None, true),
            2 => (bold, None, false),
            _ => (italic, None, false),
        }
    } else if h.level == 1 {
        (bold, if p.cover { Some(p.pal.accent) } else { None }, false)
    } else if h.level == 2 {
        (bold, None, false)
    } else {
        (italic, None, false)
    };
    if let Some(weight) = resolved_number(&resolved_style, "weight") {
        font = if weight >= 600.0 {
            heading_family.family_bold()
        } else {
            heading_family.family_regular()
        };
    }
    let color = resolved_style
        .properties
        .get("color")
        .and_then(value_color)
        .or(default_color);
    let mut right = false;
    if let Some(align) = resolved_style
        .properties
        .get("align")
        .and_then(pdf_text_align)
    {
        center = matches!(align, PdfTextAlign::Center);
        right = matches!(align, PdfTextAlign::Right);
    }

    let before = resolved_number(&resolved_style, "space_before_pt")
        .or_else(|| design_number(&p.design, &format!("style.{component}.space_before_pt")))
        .unwrap_or(if p.double_space || p.apa {
            0.0
        } else {
            match h.level {
                1 => 15.0,
                2 => 9.0,
                _ => 6.0,
            }
        });
    out.vspace(before);
    let lead = resolved_number(&resolved_style, "leading_ratio")
        .or_else(|| design_number(&p.design, &format!("style.{component}.leading_ratio")))
        .map(|ratio| size * ratio)
        .unwrap_or(if p.double_space { p.lead } else { size * 1.2 });
    let words = if small_caps {
        small_caps_words(ctx, &title, font, size)
    } else {
        let mut sink = WordSink::new();
        // los encabezados van en plano (sin notas al pie)
        let mut no_notes = Vec::new();
        walk_inlines(ctx, &h.content, font, size, &mut sink, &mut no_notes);
        sink.close();
        if p.numbered || title != doc::plain_text_in(&h.content, ctx.values, ctx.labels) {
            // el título con su número/case: reconstruido como texto plano
            let mut s2 = WordSink::new();
            s2.add_text(&title, font, size, ctx);
            s2.close();
            s2.words
        } else {
            sink.words
        }
    };
    let mut lines = break_lines(ctx, &words, col_w, lead, false, ctx.text_w(" ", size, font));
    if center || right {
        for line in lines.iter_mut() {
            let total: f64 = line
                .spans
                .iter()
                .map(|(x, segment)| *x + seg_w(ctx, segment))
                .fold(0.0f64, f64::max);
            let slack = (col_w - total).max(0.0);
            let offset = if center { slack / 2.0 } else { slack };
            for (x, _) in line.spans.iter_mut() {
                *x += offset;
            }
        }
    }
    let gap_last = resolved_number(&resolved_style, "space_after_pt")
        .or_else(|| design_number(&p.design, &format!("style.{component}.space_after_pt")))
        .unwrap_or(if p.double_space { 0.0 } else { 3.5 });
    push_lines_tag(
        out,
        lines,
        size,
        0.0,
        gap_last,
        color,
        None,
        0.0,
        Tag::H(h.level),
    );
    // Marca interna (sin salida visible) para resolver encabezados corrientes
    // después de la paginación, cuando ya se conoce la página física del título.
    out.els.push(El::Anchor {
        key: format!("\0durero-running:{}:{}", h.level, title),
    });
    if p.h1_rule && h.level == 1 {
        out.vspace(2.5);
        out.rule(0.0, col_w, 1.3, p.pal.accent);
        out.vspace(1.0);
    }
    // ancla (VER/PDF-05): el nombre estable + el ancla canónica de la sección
    if let Some(l) = &h.label {
        out.els.push(El::Anchor { key: l.clone() });
    }
    if let Some(n) = &h.number {
        out.els.push(El::Anchor {
            key: format!("sec-{}", n.replace('.', "-")),
        });
    }
}

pub(super) fn paragraph_els(
    out: &mut Out,
    ctx: &Ctx,
    notes: &mut Vec<FootNote>,
    para: &doc::Paragraph,
    drop_cap: bool,
    font_override: Option<Font>,
) {
    paragraph_els_in_region(
        out,
        ctx,
        notes,
        para,
        drop_cap,
        font_override,
        0.0,
        ctx.p.geo.col_w(),
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paragraph_els_in_region(
    out: &mut Out,
    ctx: &Ctx,
    notes: &mut Vec<FootNote>,
    para: &doc::Paragraph,
    drop_cap: bool,
    font_override: Option<Font>,
    x_offset: f64,
    width: f64,
) {
    paragraph_els_in_region_for_component(
        out,
        ctx,
        notes,
        para,
        drop_cap,
        font_override,
        x_offset,
        width,
        "paragraph",
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paragraph_els_in_region_for_component(
    out: &mut Out,
    ctx: &Ctx,
    notes: &mut Vec<FootNote>,
    para: &doc::Paragraph,
    drop_cap: bool,
    font_override: Option<Font>,
    x_offset: f64,
    width: f64,
    component: &str,
) {
    let mut local_params = ctx.p.clone();
    let paragraph_label = para.theorem.as_ref().and_then(|mark| mark.label.as_deref());
    let paragraph_style = local_params.design.resolve_style(StyleContext {
        component,
        label: paragraph_label,
        heading_level: None,
        within: ctx.style_within.as_deref(),
        occurrence: ctx.style_occurrence,
        is_last: ctx.style_is_last,
    });
    let hanging_indent = paragraph_label
        .and_then(|_| resolved_number(&paragraph_style, "hanging_indent_pt"))
        .unwrap_or(0.0);
    if let Some(weight) = resolved_number(&paragraph_style, "weight") {
        local_params.body_font = if weight >= 600.0 {
            local_params.body_font.family_bold()
        } else {
            local_params.body_font.family_regular()
        };
    }
    if let Some(size) = resolved_number(&paragraph_style, "size_pt") {
        local_params.body_size = size;
    }
    if let Some(tracking) = resolved_number(&paragraph_style, "tracking_pt") {
        local_params.tracking_pt = tracking;
    }
    if let Some(ratio) = resolved_number(&paragraph_style, "leading_ratio") {
        local_params.lead = local_params.body_size * ratio;
    }
    if let Some(gap) = resolved_number(&paragraph_style, "space_after_pt") {
        local_params.para_gap = gap;
    }
    if let Some(indent) = resolved_number(&paragraph_style, "indent_pt") {
        local_params.indent_pt = Some(indent);
        local_params.indent_first = indent > 0.0;
    }
    if let Some(align) = paragraph_style
        .properties
        .get("align")
        .and_then(pdf_text_align)
    {
        local_params.justify = matches!(align, PdfTextAlign::Justify);
        local_params.alignment = Some(align);
    }
    let paragraph_color = paragraph_style
        .properties
        .get("color")
        .and_then(value_color)
        .or_else(|| design_color(&local_params.design, &format!("style.{component}.color")));
    if let Some(color) = paragraph_color {
        local_params.pal.ink = color;
    }
    let local_ctx = Ctx {
        values: ctx.values,
        labels: ctx.labels,
        p: &local_params,
        mf: ctx.mf,
        refs: ctx.refs.clone(),
        numbering: ctx.numbering,
        template: ctx.template,
        heading_font: ctx.heading_font,
        caption_font: ctx.caption_font,
        mono_font: ctx.mono_font,
        role_fonts: ctx.role_fonts,
        style_within: ctx.style_within.clone(),
        style_occurrence: ctx.style_occurrence,
        style_is_last: ctx.style_is_last,
    };
    let ctx = &local_ctx;
    let p = ctx.p;
    if let Some(before) = resolved_number(&paragraph_style, "space_before_pt") {
        out.vspace(before);
    }
    let col_w = width;
    let body_font = font_override.unwrap_or(p.body_font);
    let is_refs = starts_with_refs(&para.content);
    let mut words = words_of(ctx, &para.content, body_font, p.body_size, notes);
    if words.is_empty() {
        return;
    }
    let space_w = ctx.text_w(" ", p.body_size, body_font);

    // ---- capitular: se decide antes de romper, porque estrecha 2 líneas -----
    let mut drop: Option<DropCap> = None;
    let mut narrow: Vec<f64> = Vec::new();
    if drop_cap && !is_refs && hanging_indent <= 0.0 {
        if let Some(Seg::Txt { text, .. }) = words[0].segs.first_mut() {
            let mut chars = text.chars();
            if let Some(c0) = chars.next() {
                if c0.is_alphanumeric() {
                    let rest: String = chars.collect();
                    let cap_size = p.body_size * 2.9;
                    let cap_font = body_font.family_bold();
                    let cap_w = ctx.text_w(&c0.to_string(), cap_size, cap_font);
                    let cw = ctx.text_w(&c0.to_string(), p.body_size, body_font.family_bold());
                    if rest.is_empty() {
                        words.remove(0);
                    } else {
                        *text = rest;
                        words[0].w = (words[0].w - cw).max(1.0);
                    }
                    if words.is_empty() {
                        return;
                    }
                    narrow = vec![cap_w + 3.5, cap_w + 3.5];
                    drop = Some(DropCap {
                        text: c0.to_string(),
                        font: cap_font,
                        size: cap_size,
                        color: p.drop_color.unwrap_or(p.pal.ink),
                    });
                }
            }
        }
    }

    if hanging_indent > 0.0 {
        // La primera línea usa el ancho completo; cada continuación reserva el
        // espacio que luego se añade a sus coordenadas x.
        narrow = vec![hanging_indent; words.len()];
        narrow[0] = 0.0;
    }
    let mut lines = break_lines_narrow(ctx, &words, col_w, p.lead, p.justify, space_w, &narrow);
    if lines.is_empty() {
        return;
    }
    let mut first_x = 0.0f64;
    if let Some(d) = &drop {
        // la capitular ocupa 2 líneas: las dos primeras se sangran a su derecha
        first_x = ctx.text_w(&d.text, d.size, d.font) + 3.5;
        // la capitular asoma por encima de la línea: se baja la línea lo justo
        let shift = (d.size * 0.74 - p.body_size * 0.86).max(0.0);
        out.vspace(shift);
        if lines.len() > 1 {
            for (x, _) in lines[1].spans.iter_mut() {
                *x += first_x;
            }
        }
    } else if hanging_indent > 0.0 {
        first_x = 0.0;
        for line in lines.iter_mut().skip(1) {
            for (x, _) in line.spans.iter_mut() {
                *x += hanging_indent;
            }
        }
    } else if p.indent_first && !is_refs {
        first_x = p.indent_pt.unwrap_or(if p.double_space {
            p.body_size * 3.0
        } else {
            p.body_size * 1.35
        });
    }
    if p.ref_hang && is_refs {
        // primera línea al margen, resto sangradas (sangría francesa)
        first_x = 0.0;
        for l in lines.iter_mut().skip(1) {
            for (x, _) in l.spans.iter_mut() {
                *x += 18.0;
            }
        }
    }
    match p.alignment.unwrap_or(if p.justify {
        PdfTextAlign::Justify
    } else {
        PdfTextAlign::Left
    }) {
        PdfTextAlign::Center | PdfTextAlign::Right => {
            for (index, line) in lines.iter_mut().enumerate() {
                let used = line
                    .spans
                    .iter()
                    .map(|(x, segment)| *x + seg_w(ctx, segment))
                    .fold(0.0f64, f64::max);
                let reserved = if index == 0 { first_x } else { 0.0 };
                let slack = (col_w - reserved - used).max(0.0);
                let offset = if matches!(p.alignment, Some(PdfTextAlign::Center)) {
                    slack / 2.0
                } else {
                    slack
                };
                for (x, _) in line.spans.iter_mut() {
                    *x += offset;
                }
            }
        }
        PdfTextAlign::Left | PdfTextAlign::Justify => {}
    }
    let last_gap = if p.para_gap > 0.0 {
        p.para_gap
    } else if p.double_space {
        0.0
    } else {
        p.lead * 0.35
    };
    push_lines(
        out,
        lines,
        p.body_size,
        x_offset,
        last_gap,
        (p.design.version == 2).then_some(p.pal.ink),
        drop,
        first_x,
    );
}

pub(super) fn code_block_els(out: &mut Out, ctx: &Ctx, code: &doc::CodeBlock) {
    let font = ctx.mono_font.unwrap_or(Font::Courier);
    let size = (ctx.p.body_size * 0.9).clamp(8.0, 10.0);
    let col_w = ctx.p.geo.col_w();
    let pad_x = 12.0;
    let pad_y = 0.0;
    let width = (col_w - 2.0 * pad_x).max(8.0);
    let line_height = size * 1.35;
    let background = (ctx.p.design.version == 2).then(|| {
        design_color(&ctx.p.design, "style.code.background").unwrap_or((0.91, 0.93, 0.96))
    });
    let mut rendered_lines = Vec::new();
    for source_line in code.code.split('\n') {
        let expanded = source_line.replace('\t', "    ");
        let mut chunk = String::new();
        let mut chunk_width = 0.0;
        for ch in expanded.chars() {
            let char_width = ctx.text_w(&ch.to_string(), size, font);
            let gap = if chunk.is_empty() {
                0.0
            } else {
                ctx.p.tracking_pt
            };
            if !chunk.is_empty() && chunk_width + gap + char_width > width {
                rendered_lines.push(std::mem::take(&mut chunk));
                chunk_width = 0.0;
            }
            if !chunk.is_empty() {
                chunk_width += ctx.p.tracking_pt;
            }
            chunk.push(ch);
            chunk_width += char_width;
        }
        if !chunk.is_empty() || expanded.is_empty() {
            rendered_lines.push(chunk);
        }
    }
    if rendered_lines.is_empty() {
        rendered_lines.push(String::new());
    }

    out.vspace(4.0);
    for text in rendered_lines {
        // The background is attached to the line so it moves atomically with
        // the text when a long code block continues in the next column/page.
        let spans = if text.is_empty() {
            Vec::new()
        } else {
            vec![(pad_x, Seg::Txt { text, font, size })]
        };
        out.push(El::Line {
            spans,
            h: line_height,
            size,
            tracking_pt: ctx.p.tracking_pt,
            gap: 0.0,
            color: Some(ctx.p.pal.ink),
            background: background.map(|color| (color, pad_y)),
            drop: None,
            tag: Tag::P,
        });
    }
    out.vspace(6.0);
}

pub(super) fn semantic_text_box_els(
    out: &mut Out,
    ctx: &Ctx,
    notes: &mut Vec<FootNote>,
    title: Option<&[Inline]>,
    paragraphs: &[Vec<Inline>],
    span: &doc::Span,
    quote: bool,
) {
    let width = ctx.p.geo.col_w();
    let indent = 12.0;
    let box_start = out.els.len();
    out.push(El::KeepTogetherStart);
    out.vspace(6.0);
    out.rule(indent, width - indent, 0.7, ctx.p.pal.accent);
    out.vspace(2.0);
    if let Some(title) = title {
        let mut title_params = ctx.p.clone();
        title_params.body_size = (title_params.body_size + 0.8).min(16.0);
        let title_ctx = context_with_params(ctx, &title_params);
        let para = doc::Paragraph {
            content: vec![Inline::Bold(title.to_vec())],
            theorem: None,
            span: span.clone(),
        };
        paragraph_els_in_region_for_component(
            out,
            &title_ctx,
            notes,
            &para,
            false,
            None,
            indent,
            width - indent,
            "note",
        );
    }
    for content in paragraphs {
        let content = if quote {
            vec![Inline::Italic(content.clone())]
        } else {
            content.clone()
        };
        let para = doc::Paragraph {
            content,
            theorem: None,
            span: span.clone(),
        };
        paragraph_els_in_region_for_component(
            out,
            ctx,
            notes,
            &para,
            false,
            None,
            indent,
            width - indent,
            if quote { "quote" } else { "note" },
        );
    }
    out.vspace(7.0);
    let box_end = out.els.len().saturating_sub(1);
    let box_height = out.els[box_start + 2..box_end]
        .iter()
        .map(|element| match element {
            El::Line { h, gap, .. } => h + gap,
            El::Math { m, gap } => m.height + m.depth + gap,
            El::Img { h, gap, .. } => h + gap,
            El::Rule { h, gap, .. } => h + gap,
            El::VSpace(height) => *height,
            _ => 0.0,
        })
        .sum::<f64>();
    // Overlay sidebar: draw full height without consuming extra layout space.
    out.els.insert(
        box_start + 2,
        El::Rule {
            x: 0.0,
            w: 2.0,
            h: box_height,
            color: ctx.p.pal.accent,
            gap: -box_height,
        },
    );
    out.push(El::KeepTogetherEnd);
}

pub(super) fn list_els(out: &mut Out, ctx: &Ctx, notes: &mut Vec<FootNote>, l: &doc::ListBlock) {
    let p = ctx.p;
    let col_w = p.geo.col_w();
    let space_w = ctx.text_w(" ", p.body_size, p.body_font);
    for (k, item) in l.items.iter().enumerate() {
        let marker = if l.ordered {
            format!("{}.", k + 1)
        } else {
            "•".to_string()
        };
        let mfont = if l.ordered { p.body_font } else { Font::Helv };
        let mw = ctx.text_w(&marker, p.body_size, mfont) + 5.0;
        let words = words_of(ctx, item, p.body_font, p.body_size, notes);
        if words.is_empty() {
            continue;
        }
        let justify = p.design.version == 2 && p.justify;
        let lines = break_lines(ctx, &words, col_w - mw, p.lead, justify, space_w);
        let n = lines.len();
        for (i, mut line) in lines.into_iter().enumerate() {
            for (x, _) in line.spans.iter_mut() {
                *x += mw;
            }
            if i == 0 {
                line.spans.insert(
                    0,
                    (
                        0.0,
                        Seg::Txt {
                            text: marker.clone(),
                            font: mfont,
                            size: p.body_size,
                        },
                    ),
                );
            }
            match p.alignment.unwrap_or(if p.justify {
                PdfTextAlign::Justify
            } else {
                PdfTextAlign::Left
            }) {
                PdfTextAlign::Center | PdfTextAlign::Right => {
                    let used = line
                        .spans
                        .iter()
                        .map(|(x, segment)| *x + seg_w(ctx, segment))
                        .fold(0.0f64, f64::max);
                    let slack = (col_w - used).max(0.0);
                    let offset = if matches!(p.alignment, Some(PdfTextAlign::Center)) {
                        slack / 2.0
                    } else {
                        slack
                    };
                    for (x, _) in line.spans.iter_mut() {
                        *x += offset;
                    }
                }
                PdfTextAlign::Left | PdfTextAlign::Justify => {}
            }
            out.push(El::Line {
                spans: line.spans,
                h: line.h,
                size: p.body_size,
                tracking_pt: line.tracking_pt,
                gap: if i + 1 == n { 2.5 } else { 0.0 },
                color: (p.design.version == 2).then_some(p.pal.ink),
                background: None,
                drop: None,
                tag: Tag::P,
            });
        }
    }
    out.vspace(3.0);
}

pub(super) fn math_els(out: &mut Out, ctx: &Ctx, m: &doc::MathBlock) {
    let p = ctx.p;
    let col_w = p.geo.col_w();
    let style = p.design.resolve_style(StyleContext {
        component: "math",
        label: m.label.as_deref(),
        heading_level: None,
        within: ctx.style_within.as_deref(),
        occurrence: ctx.style_occurrence,
        is_last: ctx.style_is_last,
    });
    let base = resolved_number(&style, "size_pt").unwrap_or_else(mathset::display_size);
    let bx = mathset::layout(&m.ast, ctx.values, base, &ctx.mf);
    out.vspace(4.0);
    out.push(El::Math {
        m: MathEl {
            glyphs: bx.glyphs,
            bars: bx.bars,
            x: ((col_w - bx.width) / 2.0).max(0.0),
            w: bx.width,
            height: bx.height,
            depth: bx.depth,
            num: m.number.clone(),
        },
        gap: 0.0,
    });
    out.vspace(5.0);
}

pub(super) fn numeric_parts(s: &str) -> Option<(&str, &str)> {
    let s = s.trim();
    if !s.chars().any(|c| c.is_ascii_digit())
        || !s
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | ' '))
    {
        return None;
    }
    Some(s.split_once('.').unwrap_or((s, "")))
}

pub(super) fn table_els(
    out: &mut Out,
    ctx: &Ctx,
    t: &doc::TableBlock,
    occurrences: TableOccurrences,
) {
    let table_output_start = out.els.len();
    let p = ctx.p;
    let col_w = p.geo.col_w();
    let size = p.body_size - 1.2;
    let ncol = t.header.len();
    let pad = 4.0;
    let mut no_notes = Vec::new();
    let header_txt: Vec<String> = t
        .header
        .iter()
        .map(|c| doc::plain_text_in(c, ctx.values, ctx.labels))
        .collect();
    let rows_txt: Vec<Vec<String>> = t
        .rows
        .iter()
        .map(|r| {
            r.iter()
                .map(|c| doc::plain_text_in(c, ctx.values, ctx.labels))
                .collect()
        })
        .collect();
    let bold_font = p.body_font.family_bold();
    let regular = p.body_font;
    let table_head_style = p.design.resolve_style(StyleContext {
        component: "table-head",
        label: None,
        heading_level: None,
        within: ctx.style_within.as_deref(),
        occurrence: occurrences.head.index,
        is_last: occurrences.head.is_last(),
    });
    let row_styles = (0..rows_txt.len())
        .map(|index| {
            let occurrence = occurrences.first_row + index as u32 + 1;
            p.design.resolve_style(StyleContext {
                component: "table-row",
                label: None,
                heading_level: None,
                within: ctx.style_within.as_deref(),
                occurrence,
                is_last: occurrence == occurrences.rows_total,
            })
        })
        .collect::<Vec<_>>();
    let (head_align, head_justify) = pdf_cell_alignment(
        table_head_style
            .properties
            .get("align")
            .and_then(pdf_text_align)
            .or(p.alignment),
    );
    let head_color = table_head_style
        .properties
        .get("color")
        .and_then(value_color)
        .unwrap_or(p.pal.accent);
    let head_background = table_head_style
        .properties
        .get("background")
        .and_then(value_color);
    let head_font = resolved_number(&table_head_style, "weight")
        .map(|weight| if weight >= 600.0 { bold_font } else { regular })
        .unwrap_or(bold_font);
    let head_size = resolved_number(&table_head_style, "size_pt").unwrap_or(size);
    let head_tracking_pt =
        resolved_number(&table_head_style, "tracking_pt").unwrap_or(p.tracking_pt);
    let mut decimal_left = vec![0.0f64; ncol];
    for (row_index, row) in rows_txt.iter().enumerate() {
        let row_style = &row_styles[row_index];
        let row_size = resolved_number(row_style, "size_pt").unwrap_or(size);
        let row_font = resolved_number(row_style, "weight")
            .map(|weight| if weight >= 600.0 { bold_font } else { regular })
            .unwrap_or(regular);
        for (c, cell) in row.iter().enumerate().take(ncol) {
            if t.align.get(c) == Some(&Align::Decimal) {
                if let Some((whole, _)) = numeric_parts(cell) {
                    let row_tracking_pt =
                        resolved_number(row_style, "tracking_pt").unwrap_or(p.tracking_pt);
                    decimal_left[c] = decimal_left[c].max(tracked_text_w(
                        ctx.role_fonts,
                        whole,
                        row_size,
                        row_font,
                        row_tracking_pt,
                    ));
                }
            }
        }
    }

    // reparto water-fill de anchos
    let mut natural = vec![0.0f64; ncol];
    for (c, h) in header_txt.iter().enumerate() {
        natural[c] = tracked_text_w(ctx.role_fonts, h, head_size, head_font, head_tracking_pt);
    }
    for (row_index, row) in rows_txt.iter().enumerate() {
        let row_style = &row_styles[row_index];
        let row_size = resolved_number(row_style, "size_pt").unwrap_or(size);
        let row_font = resolved_number(row_style, "weight")
            .map(|weight| if weight >= 600.0 { bold_font } else { regular })
            .unwrap_or(regular);
        for (c, cell) in row.iter().enumerate() {
            let row_tracking_pt =
                resolved_number(row_style, "tracking_pt").unwrap_or(p.tracking_pt);
            natural[c] = natural[c].max(tracked_text_w(
                ctx.role_fonts,
                cell,
                row_size,
                row_font,
                row_tracking_pt,
            ));
        }
    }
    let mut remaining = col_w - 2.0 * pad * ncol as f64;
    let mut w = vec![0.0f64; ncol];
    let mut flexible: Vec<usize> = (0..ncol).collect();
    loop {
        if flexible.is_empty() {
            break;
        }
        let share = remaining / flexible.len() as f64;
        let fixed: Vec<usize> = flexible
            .iter()
            .copied()
            .filter(|&c| natural[c] <= share)
            .collect();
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
    // Si todas las columnas caben en su ancho natural, el water-fill anterior
    // deja sobrante sin asignar. Redistribuirlo para que la tabla use la medida
    // disponible en vez de apiñarse al margen izquierdo.
    let allocated: f64 = w.iter().sum();
    let slack = (col_w - allocated).max(0.0);
    if slack > 0.0 && !w.is_empty() {
        let extra = slack / w.len() as f64;
        for column_width in &mut w {
            *column_width += extra;
        }
    }

    if let Some(caption) = &t.caption {
        let mut content = vec![Inline::Bold(vec![Inline::Text(format!(
            "Tabla {}. ",
            t.number.as_deref().unwrap_or("?")
        ))])];
        content.extend(caption.clone());
        let para = doc::Paragraph {
            content,
            theorem: None,
            span: doc::Span {
                line: t.span.line,
                col: 1,
            },
        };
        let caption_occurrence = occurrences.caption.unwrap_or_default();
        let caption_style = p.design.resolve_style(StyleContext {
            component: "table-caption",
            label: None,
            heading_level: None,
            within: ctx.style_within.as_deref(),
            occurrence: caption_occurrence.index,
            is_last: caption_occurrence.is_last(),
        });
        let mut caption_params = p.clone();
        apply_resolved_pdf_style(&mut caption_params, &caption_style);
        let caption_ctx = context_with_params(ctx, &caption_params);
        paragraph_els(
            out,
            &caption_ctx,
            &mut no_notes,
            &para,
            false,
            ctx.caption_font,
        );
    }
    out.vspace(3.0);
    out.rule(0.0, col_w, 1.2, p.pal.accent);

    let emit_row = |cells: &[String],
                    bold: bool,
                    font: Font,
                    text_size: f64,
                    row_color: Option<Color>,
                    row_background: Option<Color>,
                    row_align: Option<Align>,
                    row_justify: bool,
                    row_tracking_pt: f64,
                    out: &mut Out,
                    _no_notes: &mut Vec<FootNote>| {
        let mut row_params = ctx.p.clone();
        row_params.tracking_pt = row_tracking_pt;
        let row_ctx = context_with_params(ctx, &row_params);
        let row_line_h = text_size + 3.0;
        let row_space_w = row_ctx.text_w(" ", text_size, font);
        let wrapped: Vec<Vec<LineLay>> = cells
            .iter()
            .enumerate()
            .map(|(c, cell)| {
                let mut sink = WordSink::new();
                sink.add_text(cell, font, text_size, &row_ctx);
                sink.close();
                break_lines(
                    &row_ctx,
                    &sink.words,
                    (w[c] - 2.0 * pad).max(8.0),
                    row_line_h,
                    row_justify,
                    row_space_w,
                )
            })
            .collect();
        let nlines = wrapped.iter().map(|v| v.len()).max().unwrap_or(1).max(1);
        for li in 0..nlines {
            let mut spans: Vec<(f64, Seg)> = Vec::new();
            let mut x = 0.0f64;
            for (c, cell_lines) in wrapped.iter().enumerate() {
                if let Some(l) = cell_lines.get(li) {
                    let cw: f64 = l
                        .spans
                        .iter()
                        .map(|(sx, s)| *sx + seg_w(&row_ctx, s))
                        .fold(0.0f64, f64::max);
                    let slack = (w[c] - 2.0 * pad - cw).max(0.0);
                    let source_align = t.align.get(c).copied();
                    let cell_align = if source_align == Some(Align::Decimal) {
                        Align::Decimal
                    } else {
                        row_align.or(source_align).unwrap_or(Align::Left)
                    };
                    let lp = match cell_align {
                        Align::Left => 0.0,
                        Align::Right => slack,
                        Align::Center => slack / 2.0,
                        Align::Decimal => {
                            if !bold {
                                numeric_parts(&cells[c])
                                    .map(|(whole, _)| {
                                        (decimal_left[c] - row_ctx.text_w(whole, text_size, font))
                                            .max(0.0)
                                    })
                                    .unwrap_or(slack / 2.0)
                            } else {
                                slack / 2.0
                            }
                        }
                    };
                    for (sx, s) in &l.spans {
                        spans.push((x + pad + lp + sx, s.clone()));
                    }
                }
                x += w[c];
            }
            if let Some(background) = row_background {
                // Solid table-header band. A negative gap cancels its height so
                // the following text line sits inside the rectangle without
                // changing normal table flow; replay_table_header preserves it.
                out.push(El::Rule {
                    x: 0.0,
                    w: col_w,
                    h: row_line_h,
                    color: background,
                    gap: -row_line_h,
                });
            }
            out.push(El::Line {
                spans,
                h: row_line_h,
                size: text_size,
                tracking_pt: row_tracking_pt,
                gap: if li + 1 == nlines { 2.0 } else { 0.0 },
                color: row_color,
                background: None,
                drop: None,
                tag: if bold { Tag::TH } else { Tag::TD },
            });
        }
    };
    // A table break may happen only after groups of at least three data rows.
    // If a 1–2 row tail remains, fold it into the previous group.
    let mut row_chunks = Vec::new();
    let mut rows_remaining = rows_txt.len();
    while rows_remaining > 0 {
        let chunk_len = if rows_remaining > 5 {
            3
        } else {
            rows_remaining
        };
        row_chunks.push(chunk_len);
        rows_remaining -= chunk_len;
    }
    if row_chunks.len() >= 2 && row_chunks.last().is_some_and(|len| *len < 3) {
        let tail = row_chunks.pop().unwrap_or_default();
        if let Some(previous) = row_chunks.last_mut() {
            *previous += tail;
        }
    }

    // The first break unit includes the header and three data rows. Later
    // break units contain 3–5 rows, so neither side of a split is a one-row
    // sliver. Rows remain nested keep-together units in case a cell wraps.
    out.push(El::KeepTogetherStart);
    out.push(El::TableHeaderStart);
    emit_row(
        &header_txt,
        true,
        head_font,
        head_size,
        Some(head_color),
        head_background,
        head_align,
        head_justify,
        resolved_number(&table_head_style, "tracking_pt").unwrap_or(p.tracking_pt),
        out,
        &mut no_notes,
    );
    out.rule(0.0, col_w, 0.5, p.pal.rule);
    out.push(El::TableBodyStart);

    let mut row_index = 0usize;
    if row_chunks.is_empty() {
        out.push(El::KeepTogetherEnd);
    }
    for (chunk_index, chunk_len) in row_chunks.iter().copied().enumerate() {
        if chunk_index > 0 {
            out.push(El::KeepTogetherStart);
        }
        for _ in 0..chunk_len {
            out.push(El::KeepTogetherStart);
            let row = &rows_txt[row_index];
            let row_style = &row_styles[row_index];
            let row_font = resolved_number(row_style, "weight")
                .map(|weight| if weight >= 600.0 { bold_font } else { regular })
                .unwrap_or(regular);
            let row_size = resolved_number(row_style, "size_pt").unwrap_or(size);
            let row_color = row_style
                .properties
                .get("color")
                .and_then(value_color)
                .or_else(|| (p.design.version == 2).then_some(p.pal.ink));
            let (row_align, row_justify) = pdf_cell_alignment(
                row_style
                    .properties
                    .get("align")
                    .and_then(pdf_text_align)
                    .or(p.alignment),
            );
            emit_row(
                row,
                false,
                row_font,
                row_size,
                row_color,
                None,
                row_align,
                row_justify,
                resolved_number(row_style, "tracking_pt").unwrap_or(p.tracking_pt),
                out,
                &mut no_notes,
            );
            out.push(El::KeepTogetherEnd);
            row_index += 1;
        }
        out.push(El::KeepTogetherEnd);
    }
    out.rule(0.0, col_w, 1.0, p.pal.accent);
    out.push(El::TableEnd);
    if let Some(source) = &t.source {
        let mut content = vec![Inline::Italic(vec![Inline::Text("Fuente: ".into())])];
        content.extend(source.clone());
        let para = doc::Paragraph {
            content,
            theorem: None,
            span: doc::Span {
                line: t.span.line,
                col: 1,
            },
        };
        paragraph_els(out, ctx, &mut no_notes, &para, false, None);
    }
    out.vspace(6.0);
    let table_height = out.els[table_output_start..]
        .iter()
        .map(|element| match element {
            El::Line { h, gap, .. } => h + gap,
            El::Math { m, gap } => m.height + m.depth + gap,
            El::Img { h, gap, .. } => h + gap,
            El::Rule { h, gap, .. } => h + gap,
            El::VSpace(height) => *height,
            _ => 0.0,
        })
        .sum::<f64>();
    let full_column_height = (p.geo.page_h - p.geo.mt - p.geo.mb).max(0.0);
    // Mantén enteras solo las tablas cortas; las largas conservan unidades
    // paginables de tres filas con cabecera repetida.
    if rows_txt.len() <= 5 && table_height <= full_column_height {
        out.els.insert(table_output_start, El::KeepTogetherStart);
        out.push(El::KeepTogetherEnd);
    }
}

pub(super) fn figure_els(
    out: &mut Out,
    ctx: &Ctx,
    notes: &mut Vec<FootNote>,
    f: &doc::FigureBlock,
    images: &mut Vec<img::Image>,
    base_dir: Option<&Path>,
    caption_occurrence: StyleOccurrence,
) {
    let p = ctx.p;
    let col_w = p.geo.col_w();
    let figure_style = p.design.resolve_style(StyleContext {
        component: "figure",
        label: f.label.as_deref(),
        heading_level: None,
        within: ctx.style_within.as_deref(),
        occurrence: ctx.style_occurrence,
        is_last: ctx.style_is_last,
    });
    let caption_style = p.design.resolve_style(StyleContext {
        component: "figure-caption",
        label: f.label.as_deref(),
        heading_level: None,
        within: ctx.style_within.as_deref(),
        occurrence: caption_occurrence.index,
        is_last: caption_occurrence.is_last(),
    });
    let mut figure_text_style = figure_style.clone();
    figure_text_style
        .properties
        .extend(caption_style.properties);
    let cap_size = resolved_number(&figure_text_style, "size_pt")
        .unwrap_or(if p.body_size >= 11.0 { 9.2 } else { 8.4 });
    let caption_color = figure_text_style
        .properties
        .get("color")
        .and_then(value_color);
    let mut img_h = 0.0f64;
    let mut img_w = 0.0f64;
    let mut idx: Option<usize> = None;
    if let Some(src) = &f.source {
        let path = match base_dir {
            Some(d) => d.join(src),
            None => std::path::PathBuf::from(src),
        };
        if let Some(im) = img::load(&path, &hex_of(p.pal.accent)) {
            let target_w = resolved_number(&figure_style, "width_pt")
                .unwrap_or(col_w * f.width)
                .clamp(1.0, col_w);
            img_h = target_w * im.h as f64 / im.w as f64;
            img_w = target_w;
            images.push(im);
            idx = Some(images.len() - 1);
        }
    }
    out.vspace(resolved_number(&figure_text_style, "space_before_pt").unwrap_or(5.0));
    match idx {
        Some(i) => {
            out.push(El::Img {
                idx: i,
                x: match figure_style.properties.get("align") {
                    Some(Value::String(align)) if matches!(align.as_str(), "left" | "start") => 0.0,
                    Some(Value::String(align)) if matches!(align.as_str(), "right" | "end") => {
                        (col_w - img_w).max(0.0)
                    }
                    _ => ((col_w - img_w) / 2.0).max(0.0),
                },
                w: img_w,
                h: img_h,
                gap: 3.0,
            });
        }
        None => {
            // sin imagen: si la figura tiene título pero no rótulo, el título
            // hace de rótulo; si tiene rótulo, no se inventa nada
            if f.caption.is_none() {
                if let Some(t) = &f.title {
                    let font = p.body_font.family_italic();
                    let words = words_of(ctx, t, font, cap_size, notes);
                    let lines = break_lines(
                        ctx,
                        &words,
                        col_w - 12.0,
                        cap_size * 1.35,
                        false,
                        ctx.text_w(" ", cap_size, font),
                    );
                    push_lines(
                        out,
                        lines,
                        cap_size,
                        6.0,
                        2.0,
                        caption_color.or(Some(p.pal.soft)),
                        None,
                        0.0,
                    );
                }
            }
        }
    }
    // rótulo: «Figura N. …» / «Fig. N. …»
    let num = f.number.clone().unwrap_or_default();
    let cap_inls: Vec<Inline> = match (&f.caption, &f.title) {
        (Some(c), _) => c.clone(),
        (None, Some(t)) => t.clone(),
        _ => Vec::new(),
    };
    if !cap_inls.is_empty() {
        let label = format!("{} {}.", p.fig_label, num);
        let caption_font = resolved_number(&figure_text_style, "weight")
            .map(|weight| {
                if weight >= 600.0 {
                    p.body_font.family_bold()
                } else {
                    p.body_font.family_regular()
                }
            })
            .unwrap_or_else(|| ctx.caption_font.unwrap_or(Font::Helv));
        let bfont = ctx.caption_font.unwrap_or(Font::HelvBold);
        let space_w = ctx.text_w(" ", cap_size, caption_font);
        let mut words: Vec<Word> = Vec::new();
        {
            let lw = ctx.text_w(&label, cap_size, bfont);
            words.push(Word {
                segs: vec![Seg::Txt {
                    text: label.clone(),
                    font: bfont,
                    size: cap_size,
                }],
                w: lw,
                chars: None,
                gap: None,
            });
        }
        let mut rest = words_of(ctx, &cap_inls, caption_font, cap_size, notes);
        if let Some(first) = rest.first_mut() {
            let sw = ctx.text_w(" ", cap_size, caption_font);
            first.segs.insert(
                0,
                Seg::Txt {
                    text: " ".to_string(),
                    font: caption_font,
                    size: cap_size,
                },
            );
            first.w += sw;
        }
        words.append(&mut rest);
        let lines = break_lines(ctx, &words, col_w - 16.0, cap_size * 1.34, false, space_w);
        let n = lines.len();
        for (i, mut l) in lines.into_iter().enumerate() {
            for (x, _) in l.spans.iter_mut() {
                *x += 16.0;
            }
            out.push(El::Line {
                spans: l.spans,
                h: l.h,
                size: cap_size,
                tracking_pt: l.tracking_pt,
                gap: if i + 1 == n {
                    resolved_number(&figure_text_style, "space_after_pt")
                        .unwrap_or(p.para_gap + 5.0)
                } else {
                    0.0
                },
                color: caption_color,
                background: None,
                drop: None,
                tag: Tag::P,
            });
        }
    } else {
        out.vspace(6.0);
    }
    if let Some(l) = &f.label {
        out.anchor(l);
    }
}

// ============================================================================
// portada y cabeceras
// ============================================================================

pub(super) fn cover_els(
    doc: &Document,
    ctx: &Ctx,
    numbering: &Numbering,
    extra: Vec<El>,
    toc_pages: Option<&BTreeMap<String, usize>>,
) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let is_v2 = p.design.version == 2;
    let mut out = Out::new();
    if !is_v2 {
        out.vspace(22.0);
    }
    // La cubierta editorial clásica conserva su cejilla; v2 usa únicamente
    // componentes y textos declarados por el documento/DesignModel.
    if p.design.version != 2 {
        let mut s = WordSink::new();
        let t = "INFORME VERIFICADO";
        s.add(
            Seg::Txt {
                text: t.to_string(),
                font: Font::HelvBold,
                size: 8.0,
            },
            ctx.text_w(t, 8.0, Font::HelvBold),
        );
        s.close();
        let lines = break_lines(
            ctx,
            &s.words,
            cw,
            11.0,
            false,
            ctx.text_w(" ", 8.0, Font::Helv),
        );
        push_lines(
            &mut out,
            lines,
            8.0,
            0.0,
            0.0,
            Some(p.pal.accent),
            None,
            0.0,
        );
    }
    if !is_v2 {
        out.vspace(8.0);
        out.rule(0.0, cw, 0.8, p.pal.ink);
        out.vspace(16.0);
    }
    // título enorme (44 pt; baja hasta que quepa en 3 líneas)
    let title = doc
        .meta
        .title
        .as_ref()
        .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
        .unwrap_or_default();
    if !title.is_empty() {
        let title_style = p.design.resolve_style(StyleContext {
            component: "title",
            label: None,
            heading_level: None,
            within: None,
            occurrence: 1,
            is_last: true,
        });
        let mut title_params = p.clone();
        title_params.tracking_pt =
            resolved_number(&title_style, "tracking_pt").unwrap_or(p.tracking_pt);
        let title_ctx = context_with_params(ctx, &title_params);
        let title_weight = resolved_number(&title_style, "weight");
        let title_font = if p.design.version == 2 {
            let family = ctx.heading_font.unwrap_or(p.body_font);
            match title_weight {
                Some(weight) if weight < 600.0 => family.family_regular(),
                Some(_) => family.family_bold(),
                None => family.family_bold(),
            }
        } else {
            title_weight
                .map(|weight| {
                    if weight >= 600.0 {
                        Font::TimesBold
                    } else {
                        Font::Times
                    }
                })
                .unwrap_or_else(|| ctx.heading_font.unwrap_or(Font::TimesBold))
        };
        let mut size = resolved_number(&title_style, "size_pt").unwrap_or(44.0f64)
            * resolved_number(&title_style, "optical_scale").unwrap_or(1.0);
        let title_color = title_style
            .properties
            .get("color")
            .and_then(value_color)
            .unwrap_or(p.pal.ink);
        let title_leading = resolved_number(&title_style, "leading_ratio").unwrap_or(1.06);
        let title_alignment = title_style.properties.get("align").and_then(pdf_text_align);
        // Legacy portadas conservan las versales; v2 respeta el texto escrito.
        let display_title = if p.design.version == 2 {
            title.clone()
        } else {
            title.to_uppercase()
        };
        loop {
            let mut s = WordSink::new();
            s.add_text(&display_title, title_font, size, &title_ctx);
            s.close();
            let words = s.words.clone();
            let mut lines = break_lines(
                &title_ctx,
                &words,
                cw,
                size * title_leading,
                false,
                title_ctx.text_w(" ", size, title_font),
            );
            if lines.len() <= 3 || size < 24.0 {
                if matches!(
                    title_alignment,
                    Some(PdfTextAlign::Center | PdfTextAlign::Right)
                ) {
                    let center = matches!(title_alignment, Some(PdfTextAlign::Center));
                    for line in lines.iter_mut() {
                        let width = line
                            .spans
                            .iter()
                            .map(|(x, span)| *x + seg_w(&title_ctx, span))
                            .fold(0.0_f64, f64::max);
                        let slack = (cw - width).max(0.0);
                        let offset = if center { slack / 2.0 } else { slack };
                        for (x, _) in &mut line.spans {
                            *x += offset;
                        }
                    }
                }
                push_lines(
                    &mut out,
                    lines,
                    size,
                    0.0,
                    0.0,
                    Some(title_color),
                    None,
                    0.0,
                );
                break;
            }
            size *= 0.84;
        }
    }
    out.vspace(14.0);
    out.rule(0.0, 96.0, 3.2, p.pal.accent);
    out.vspace(12.0);
    // autor · fecha
    let mut by = Vec::new();
    if let Some(a) = &doc.meta.author {
        by.push(doc::plain_text_in(a, ctx.values, ctx.labels));
    }
    if let Some(d) = &doc.meta.date {
        by.push(doc::plain_text_in(d, ctx.values, ctx.labels));
    }
    if !by.is_empty() {
        let byline_style = p.design.resolve_style(StyleContext {
            component: "byline",
            label: None,
            heading_level: None,
            within: None,
            occurrence: 1,
            is_last: true,
        });
        let mut byline_params = p.clone();
        byline_params.tracking_pt =
            resolved_number(&byline_style, "tracking_pt").unwrap_or(p.tracking_pt);
        let byline_ctx = context_with_params(ctx, &byline_params);
        let t = if p.design.version == 2 {
            by.join(" · ")
        } else {
            by.join(" · ").to_uppercase()
        };
        let size = resolved_number(&byline_style, "size_pt").unwrap_or(9.6);
        let font = if resolved_number(&byline_style, "weight").is_some_and(|weight| weight >= 600.0)
        {
            Font::HelvBold
        } else if p.design.version == 2
            || resolved_number(&byline_style, "weight").is_some_and(|weight| weight < 600.0)
        {
            Font::Helv
        } else {
            Font::HelvBold
        };
        let color = byline_style
            .properties
            .get("color")
            .and_then(value_color)
            .unwrap_or(p.pal.ink);
        let alignment = byline_style
            .properties
            .get("align")
            .and_then(pdf_text_align);
        let mut s = WordSink::new();
        s.add(
            Seg::Txt {
                text: t.clone(),
                font,
                size,
            },
            byline_ctx.text_w(&t, size, font),
        );
        s.close();
        let mut lines = break_lines(
            &byline_ctx,
            &s.words,
            cw,
            resolved_number(&byline_style, "leading_ratio").unwrap_or(14.0 / 9.6) * size,
            false,
            byline_ctx.text_w(" ", size, font),
        );
        if matches!(alignment, Some(PdfTextAlign::Center | PdfTextAlign::Right)) {
            let center = matches!(alignment, Some(PdfTextAlign::Center));
            for line in &mut lines {
                let width = line
                    .spans
                    .iter()
                    .map(|(x, segment)| *x + seg_w(&byline_ctx, segment))
                    .fold(0.0f64, f64::max);
                let slack = (cw - width).max(0.0);
                let offset = if center { slack / 2.0 } else { slack };
                for (x, _) in &mut line.spans {
                    *x += offset;
                }
            }
        }
        push_lines(
            &mut out,
            lines,
            size,
            0.0,
            resolved_number(&byline_style, "space_after_pt").unwrap_or(0.0),
            Some(color),
            None,
            0.0,
        );
    }
    out.vspace(22.0);
    // índice en dos columnas
    if p.toc && numbering.toc.len() >= 2 {
        let toc_style = p.design.resolve_style(StyleContext {
            component: "toc",
            label: None,
            heading_level: None,
            within: None,
            occurrence: 1,
            is_last: true,
        });
        let mut toc_params = p.clone();
        toc_params.tracking_pt =
            resolved_number(&toc_style, "tracking_pt").unwrap_or(p.tracking_pt);
        let toc_ctx = context_with_params(ctx, &toc_params);
        let toc_title_size = resolved_number(&toc_style, "size_pt").unwrap_or(8.2);
        let toc_color = toc_style
            .properties
            .get("color")
            .and_then(value_color)
            .unwrap_or(p.pal.accent);
        let t = if p.design.version == 2 {
            "ÍNDICE"
        } else {
            "EN ESTE NÚMERO"
        };
        let toc_title_font =
            if resolved_number(&toc_style, "weight").is_some_and(|weight| weight < 600.0) {
                Font::Helv
            } else {
                Font::HelvBold
            };
        let mut s = WordSink::new();
        s.add(
            Seg::Txt {
                text: t.to_string(),
                font: toc_title_font,
                size: toc_title_size,
            },
            toc_ctx.text_w(t, toc_title_size, toc_title_font),
        );
        s.close();
        let toc_leading = resolved_number(&toc_style, "leading_ratio").unwrap_or(12.0 / 8.2);
        let mut lines = break_lines(
            &toc_ctx,
            &s.words,
            cw,
            toc_title_size * toc_leading,
            false,
            toc_ctx.text_w(" ", toc_title_size, toc_title_font),
        );
        if let Some(align) = toc_style.properties.get("align").and_then(pdf_text_align) {
            if matches!(align, PdfTextAlign::Center | PdfTextAlign::Right) {
                let center = matches!(align, PdfTextAlign::Center);
                for line in &mut lines {
                    let used = line
                        .spans
                        .iter()
                        .map(|(x, segment)| *x + seg_w(&toc_ctx, segment))
                        .fold(0.0f64, f64::max);
                    let slack = (cw - used).max(0.0);
                    let offset = if center { slack / 2.0 } else { slack };
                    for (x, _) in &mut line.spans {
                        *x += offset;
                    }
                }
            }
        }
        push_lines(
            &mut out,
            lines,
            toc_title_size,
            0.0,
            resolved_number(&toc_style, "space_after_pt").unwrap_or(5.0),
            Some(toc_color),
            None,
            0.0,
        );
        out.rule(0.0, cw, 0.4, p.pal.rule);
        out.vspace(6.0);
        let toc = &numbering.toc;
        for e in toc {
            // Keep the cover index in one stable reading column; splitting the
            // list by item count leaves a staircase when titles wrap.
            let colx = 0.0;
            let ttl = doc::plain_text_in(&e.title, ctx.values, ctx.labels);
            let default_font = if e.level == 1 {
                Font::HelvBold
            } else {
                Font::Helv
            };
            let font = resolved_number(&toc_style, "weight")
                .map(|weight| {
                    if weight >= 600.0 {
                        Font::HelvBold
                    } else {
                        Font::Helv
                    }
                })
                .unwrap_or(default_font);
            let size = resolved_number(&toc_style, "size_pt").unwrap_or(if e.level == 1 {
                9.0
            } else {
                8.4
            });
            let entry = format!("{}  {}", e.number, ttl);
            let spans = if let Some(page) = toc_pages.and_then(|pages| pages.get(&e.anchor)) {
                let page_text = page.to_string();
                let page_width = toc_ctx.text_w(&page_text, size, font);
                vec![
                    (
                        colx,
                        Seg::Ref {
                            text: entry,
                            font,
                            size,
                            label: e.anchor.clone(),
                        },
                    ),
                    (
                        (cw - page_width).max(colx),
                        Seg::Txt {
                            text: page_text,
                            font,
                            size,
                        },
                    ),
                ]
            } else {
                vec![(
                    colx,
                    Seg::Txt {
                        text: entry,
                        font,
                        size,
                    },
                )]
            };
            out.push(El::Line {
                spans,
                h: size * 1.64,
                size,
                tracking_pt: resolved_number(&toc_style, "tracking_pt").unwrap_or(p.tracking_pt),
                gap: 0.0,
                color: Some(
                    toc_style
                        .properties
                        .get("color")
                        .and_then(value_color)
                        .unwrap_or(if e.level == 1 { p.pal.ink } else { p.pal.soft }),
                ),
                background: None,
                drop: None,
                tag: Tag::P,
            });
        }
    }
    // El contenido elegido para portada se coloca en su zona editorial antes
    // del relleno elástico; de otro modo, se desbordaría a una segunda página.
    out.els.extend(extra);
    // relleno elástico: el pie de portada se ancla al borde inferior de la página
    let used = out.total_h();
    let avail = p.geo.mt + p.geo.mb; // se mide en unidades del flujo, ver emit()
    let _ = avail;
    let fill = (p.geo.page_h - p.geo.mt - p.geo.mb - used - 46.0).max(12.0);
    out.vspace(fill);
    out.rule(0.0, cw, 0.3, p.pal.rule);
    out.vspace(6.0);
    {
        let note = format!("Verificado por Durero {} sobre Ábada rc.1 · cada cifra es un valor demostrado, no una transcripción", env!("CARGO_PKG_VERSION"));
        let mut s = WordSink::new();
        s.add(
            Seg::Txt {
                text: note.clone(),
                font: Font::HelvItalic,
                size: 7.4,
            },
            ctx.text_w(&note, 7.4, Font::HelvItalic),
        );
        s.close();
        let lines = break_lines(
            ctx,
            &s.words,
            cw,
            10.5,
            false,
            ctx.text_w(" ", 7.4, Font::Helv),
        );
        push_lines(&mut out, lines, 7.4, 0.0, 0.0, Some(p.pal.soft), None, 0.0);
    }
    out.els
}

/// Cabecera de la primera página para `article`: título, línea de autor y TOC.
pub(super) fn article_head_els(
    doc: &Document,
    ctx: &Ctx,
    numbering: &Numbering,
    toc_pages: Option<&BTreeMap<String, usize>>,
) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    let title = doc
        .meta
        .title
        .as_ref()
        .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
        .unwrap_or_default();
    if !title.is_empty() {
        let title_style = p.design.resolve_style(StyleContext {
            component: "title",
            label: None,
            heading_level: None,
            within: None,
            occurrence: 1,
            is_last: true,
        });
        let mut title_params = p.clone();
        title_params.tracking_pt =
            resolved_number(&title_style, "tracking_pt").unwrap_or(p.tracking_pt);
        let title_ctx = context_with_params(ctx, &title_params);
        let size = resolved_number(&title_style, "size_pt").unwrap_or(24.0)
            * resolved_number(&title_style, "optical_scale").unwrap_or(1.0);
        let title_font = if p.design.version == 2 {
            let family = ctx.heading_font.unwrap_or(p.body_font);
            if resolved_number(&title_style, "weight").unwrap_or(700.0) >= 600.0 {
                family.family_bold()
            } else {
                family.family_regular()
            }
        } else {
            ctx.heading_font.unwrap_or(Font::HelvBold)
        };
        let color = title_style.properties.get("color").and_then(value_color);
        let mut s = WordSink::new();
        s.add_text(&title, title_font, size, &title_ctx);
        s.close();
        let lines = break_lines(
            &title_ctx,
            &s.words,
            cw,
            size * resolved_number(&title_style, "leading_ratio").unwrap_or(1.16),
            false,
            title_ctx.text_w(" ", size, title_font),
        );
        push_lines(&mut out, lines, size, 0.0, 6.0, color, None, 0.0);
    }
    let mut by = Vec::new();
    if let Some(a) = &doc.meta.author {
        by.push(doc::plain_text_in(a, ctx.values, ctx.labels));
    }
    if let Some(d) = &doc.meta.date {
        by.push(doc::plain_text_in(d, ctx.values, ctx.labels));
    }
    if !by.is_empty() {
        let byline_style = p.design.resolve_style(StyleContext {
            component: "byline",
            label: None,
            heading_level: None,
            within: None,
            occurrence: 1,
            is_last: true,
        });
        let mut byline_params = p.clone();
        byline_params.tracking_pt =
            resolved_number(&byline_style, "tracking_pt").unwrap_or(p.tracking_pt);
        let byline_ctx = context_with_params(ctx, &byline_params);
        let mut s = WordSink::new();
        let t = by.join(" · ");
        s.add(
            Seg::Txt {
                text: t.clone(),
                font: Font::Helv,
                size: 10.5,
            },
            byline_ctx.text_w(&t, 10.5, Font::Helv),
        );
        s.close();
        let lines = break_lines(
            &byline_ctx,
            &s.words,
            cw,
            13.5,
            false,
            byline_ctx.text_w(" ", 10.5, Font::Helv),
        );
        push_lines(
            &mut out,
            lines,
            10.5,
            0.0,
            14.0,
            Some(p.pal.soft),
            None,
            0.0,
        );
    }
    if p.toc && numbering.toc.len() >= 2 {
        let toc_style = p.design.resolve_style(StyleContext {
            component: "toc",
            label: None,
            heading_level: None,
            within: None,
            occurrence: 1,
            is_last: true,
        });
        let mut toc_params = p.clone();
        toc_params.tracking_pt =
            resolved_number(&toc_style, "tracking_pt").unwrap_or(p.tracking_pt);
        let toc_ctx = context_with_params(ctx, &toc_params);
        let toc_label = if p.design.version == 2 {
            "ÍNDICE"
        } else {
            "Índice"
        };
        let mut s = WordSink::new();
        s.add(
            Seg::Txt {
                text: toc_label.to_string(),
                font: Font::HelvBold,
                size: 13.5,
            },
            toc_ctx.text_w(toc_label, 13.5, Font::HelvBold),
        );
        s.close();
        let lines = break_lines(&toc_ctx, &s.words, cw, 17.0, false, 3.0);
        push_lines(&mut out, lines, 13.5, 0.0, 4.0, None, None, 0.0);
        for e in &numbering.toc {
            let indent = 14.0 * (e.level.saturating_sub(1) as f64);
            let ttl = doc::plain_text_in(&e.title, ctx.values, ctx.labels);
            let entry = format!("{}  {}", e.number, ttl);
            let spans = if let Some(page) = toc_pages.and_then(|pages| pages.get(&e.anchor)) {
                let page_text = page.to_string();
                let page_width = toc_ctx.text_w(&page_text, 10.0, Font::Helv);
                vec![
                    (
                        indent,
                        Seg::Ref {
                            text: entry,
                            font: Font::Helv,
                            size: 10.0,
                            label: e.anchor.clone(),
                        },
                    ),
                    (
                        (cw - page_width).max(indent),
                        Seg::Txt {
                            text: page_text,
                            font: Font::Helv,
                            size: 10.0,
                        },
                    ),
                ]
            } else {
                vec![(
                    indent,
                    Seg::Txt {
                        text: entry,
                        font: Font::Helv,
                        size: 10.0,
                    },
                )]
            };
            out.push(El::Line {
                spans,
                h: 15.0,
                size: 10.0,
                tracking_pt: resolved_number(&toc_style, "tracking_pt").unwrap_or(p.tracking_pt),
                gap: 0.0,
                color: None,
                background: None,
                drop: None,
                tag: Tag::P,
            });
        }
        out.vspace(12.0);
    }
    out.els
}

/// Cabecera APA: título centrado negrita, autor y afiliación/fecha centrados.
pub(super) fn apa_head_els(doc: &Document, ctx: &Ctx) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    let center_text = |txt: &str, font: Font, size: f64, lead: f64, gap: f64, out: &mut Out| {
        let mut s = WordSink::new();
        s.add_text(txt, font, size, ctx);
        s.close();
        let words = s.words;
        let sw = ctx.text_w(" ", size, font);
        let mut lines = break_lines(ctx, &words, cw, lead, false, sw);
        for l in lines.iter_mut() {
            let total: f64 = l
                .spans
                .iter()
                .map(|(x, sg)| *x + seg_w(ctx, sg))
                .fold(0.0f64, f64::max);
            let off = ((cw - total) / 2.0).max(0.0);
            for (x, _) in l.spans.iter_mut() {
                *x += off;
            }
        }
        push_lines(out, lines, size, 0.0, gap, None, None, 0.0);
    };
    let title = doc
        .meta
        .title
        .as_ref()
        .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
        .unwrap_or_default();
    if !title.is_empty() {
        center_text(
            &title,
            ctx.heading_font.unwrap_or(Font::TimesBold),
            p.body_size,
            p.lead,
            0.0,
            &mut out,
        );
    }
    for (k, v) in [("a", &doc.meta.author), ("d", &doc.meta.date)] {
        let _ = k;
        if let Some(t) = v {
            let txt = doc::plain_text_in(t, ctx.values, ctx.labels);
            center_text(&txt, Font::Times, p.body_size, p.lead, 0.0, &mut out);
        }
    }
    out.vspace(p.lead);
    out.els
}

/// Cabecera IEEE: título 21 pt centrado, autores 10.5 cursiva centrados.
pub(super) fn ieee_head_els(doc: &Document, ctx: &Ctx) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    let center_text = |txt: &str, font: Font, size: f64, lead: f64, gap: f64, out: &mut Out| {
        let mut s = WordSink::new();
        s.add_text(txt, font, size, ctx);
        s.close();
        let sw = ctx.text_w(" ", size, font);
        let mut lines = break_lines(ctx, &s.words, cw, lead, false, sw);
        for l in lines.iter_mut() {
            let total: f64 = l
                .spans
                .iter()
                .map(|(x, sg)| *x + seg_w(ctx, sg))
                .fold(0.0f64, f64::max);
            let off = ((cw - total) / 2.0).max(0.0);
            for (x, _) in l.spans.iter_mut() {
                *x += off;
            }
        }
        push_lines(out, lines, size, 0.0, gap, None, None, 0.0);
    };
    let title = doc
        .meta
        .title
        .as_ref()
        .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
        .unwrap_or_default();
    if !title.is_empty() {
        center_text(
            &title,
            ctx.heading_font.unwrap_or(Font::TimesBold),
            21.0,
            25.0,
            8.0,
            &mut out,
        );
    }
    if let Some(t) = &doc.meta.author {
        let txt = doc::plain_text_in(t, ctx.values, ctx.labels);
        center_text(&txt, Font::TimesItalic, 10.5, 13.0, 2.0, &mut out);
    }
    if let Some(t) = &doc.meta.date {
        let txt = doc::plain_text_in(t, ctx.values, ctx.labels);
        center_text(&txt, Font::TimesItalic, 10.5, 13.0, 2.0, &mut out);
    }
    out.vspace(10.0);
    out.els
}

/// Portadilla de libro: título centrado, filete, autor en cursiva, aire.
pub(super) fn book_head_els(doc: &Document, ctx: &Ctx) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    let center_text = |txt: &str, font: Font, size: f64, lead: f64, gap: f64, out: &mut Out| {
        let mut s = WordSink::new();
        s.add_text(txt, font, size, ctx);
        s.close();
        let sw = ctx.text_w(" ", size, font);
        let mut lines = break_lines(ctx, &s.words, cw, lead, false, sw);
        for l in lines.iter_mut() {
            let total: f64 = l
                .spans
                .iter()
                .map(|(x, sg)| *x + seg_w(ctx, sg))
                .fold(0.0f64, f64::max);
            let off = ((cw - total) / 2.0).max(0.0);
            for (x, _) in l.spans.iter_mut() {
                *x += off;
            }
        }
        push_lines(out, lines, size, 0.0, gap, None, None, 0.0);
    };
    let title = doc
        .meta
        .title
        .as_ref()
        .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
        .unwrap_or_default();
    if !title.is_empty() {
        center_text(
            &title,
            ctx.heading_font.unwrap_or(Font::TimesBold),
            23.0,
            28.0,
            12.0,
            &mut out,
        );
    }
    out.rule(cw / 2.0 - 28.0, 56.0, 1.0, p.pal.accent);
    out.vspace(12.0);
    if let Some(t) = &doc.meta.author {
        let txt = doc::plain_text_in(t, ctx.values, ctx.labels);
        center_text(&txt, Font::TimesItalic, 12.5, 16.0, 2.0, &mut out);
    }
    if let Some(t) = &doc.meta.date {
        let txt = doc::plain_text_in(t, ctx.values, ctx.labels);
        center_text(&txt, Font::TimesItalic, 11.0, 15.0, 0.0, &mut out);
    }
    out.vspace(24.0);
    out.els
}

pub(super) fn book_toc_els(_doc: &Document, ctx: &Ctx, numbering: &Numbering) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    if !p.toc || numbering.toc.len() < 2 {
        return out.els;
    }
    let mut s = WordSink::new();
    s.add(
        Seg::Txt {
            text: "Índice".to_string(),
            font: Font::TimesBold,
            size: 15.0,
        },
        ctx.text_w("Índice", 15.0, Font::TimesBold),
    );
    s.close();
    let lines = break_lines(ctx, &s.words, cw, 19.0, false, 3.0);
    push_lines(&mut out, lines, 15.0, 0.0, 6.0, None, None, 0.0);
    out.rule(0.0, cw, 0.5, p.pal.rule);
    out.vspace(6.0);
    for e in &numbering.toc {
        let indent = 16.0 * (e.level.saturating_sub(1) as f64);
        let ttl = doc::plain_text_in(&e.title, ctx.values, ctx.labels);
        let entry = format!("{}  {}", e.number, ttl);
        let font = if e.level == 1 {
            Font::TimesBold
        } else {
            Font::Times
        };
        let size = 10.8;
        out.push(El::Line {
            spans: vec![(
                indent,
                Seg::Txt {
                    text: entry,
                    font,
                    size,
                },
            )],
            h: 16.0,
            size,
            tracking_pt: p.tracking_pt,
            gap: 0.0,
            color: None,
            background: None,
            drop: None,
            tag: Tag::P,
        });
    }
    out.vspace(10.0);
    out.els
}
