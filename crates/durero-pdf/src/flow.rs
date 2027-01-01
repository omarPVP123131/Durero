//! Construcción y enrutamiento de bloques hacia los flujos de página.

use super::*;

/// Compone el bloque de referencias con el estilo tipográfico de la plantilla.
fn references_els(out: &mut Out, ctx: &Ctx, d: &Document, numbering: &Numbering) {
    let p = ctx.p;
    let col_w = p.geo.col_w();
    let title = match ctx.template {
        Template::Ieee => "References",
        _ => "Referencias",
    };
    let body_font = p.body_font;
    let tfont = ctx.heading_font.unwrap_or_else(|| body_font.family_bold());
    let tsize = if p.body_size >= 11.0 { 14.0 } else { 12.5 };
    out.push(El::KeepWithNextLines(3));
    out.vspace(3.0);
    let words = words_of(
        ctx,
        &[Inline::Text(title.to_string())],
        tfont,
        tsize,
        &mut Vec::new(),
    );
    let lines = break_lines(
        ctx,
        &words,
        col_w,
        tsize * 1.2,
        false,
        ctx.text_w(" ", tsize, tfont),
    );
    push_lines_tag(
        out,
        lines,
        tsize,
        0.0,
        3.0,
        Some(p.pal.accent),
        None,
        0.0,
        Tag::H(2),
    );
    out.rule(0.0, col_w, 0.7, p.pal.accent);
    out.vspace(3.0);
    if matches!(ctx.template, Template::Ieee) {
        out.rule(0.0, col_w, 0.6, p.pal.rule);
        out.vspace(3.0);
    }
    let entries = doc::references_ordered(d, ctx.template, numbering);
    let hang = 16.0f64;
    for (i, (key, text, num)) in entries.iter().enumerate() {
        let entry_style = p.design.resolve_style(StyleContext {
            component: "reference",
            label: Some(key),
            heading_level: None,
            within: ctx.style_within.as_deref(),
            occurrence: i as u32 + 1,
            is_last: i + 1 == entries.len(),
        });
        let mut entry_params = p.clone();
        apply_resolved_pdf_style(&mut entry_params, &entry_style);
        let entry_ctx = context_with_params(ctx, &entry_params);
        let shown = match ctx.template {
            Template::Apa => text.clone(),
            _ => format!("[{}] {}", num, text),
        };
        let w = words_of(
            &entry_ctx,
            &[Inline::Text(shown)],
            body_font,
            entry_params.body_size,
            &mut Vec::new(),
        );
        if w.is_empty() {
            continue;
        }
        let space_w = ctx.text_w(" ", entry_params.body_size, body_font);
        let mut lines = break_lines_narrow(
            &entry_ctx,
            &w,
            col_w,
            entry_params.lead,
            entry_params.justify,
            space_w,
            &[hang, hang],
        );
        // sangría francesa: primera línea al margen, resto a `hang`
        for l in lines.iter_mut().skip(1) {
            for (x, _) in l.spans.iter_mut() {
                *x += hang;
            }
        }
        let gap =
            resolved_number(&entry_style, "space_after_pt").unwrap_or(if i + 1 == entries.len() {
                3.0
            } else if p.double_space {
                0.0
            } else {
                3.0
            });
        push_lines(
            out,
            lines,
            entry_params.body_size,
            0.0,
            gap,
            entry_style
                .properties
                .get("color")
                .and_then(value_color)
                .or_else(|| (p.design.version == 2).then_some(entry_params.pal.ink)),
            None,
            0.0,
        );
    }
}

fn pdf_block_identity(block: &Block) -> (&'static str, Option<&str>, Option<u8>) {
    match block {
        Block::Heading(h) => (
            match h.level {
                1 => "h1",
                2 => "h2",
                3 => "h3",
                _ => "h4",
            },
            h.label.as_deref(),
            Some(h.level),
        ),
        Block::Paragraph(p) => (
            "paragraph",
            p.theorem.as_ref().and_then(|mark| mark.label.as_deref()),
            None,
        ),
        Block::Math(m) => ("math", m.label.as_deref(), None),
        Block::Table(_) => ("table", None, None),
        Block::Figure(f) => ("figure", f.label.as_deref(), None),
        Block::List(_) => ("list", None, None),
        Block::References(_) => ("reference", None, None),
        Block::Quote(_) => ("quote", None, None),
        Block::Note(_) => ("note", None, None),
        Block::Code(_) | Block::Calc(_) => ("code", None, None),
        Block::Assert(_) => ("note", None, None),
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct StyleOccurrence {
    pub(super) index: u32,
    pub(super) total: u32,
}

impl StyleOccurrence {
    pub(super) fn is_last(self) -> bool {
        self.index != 0 && self.index == self.total
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct TableOccurrences {
    pub(super) head: StyleOccurrence,
    pub(super) caption: Option<StyleOccurrence>,
    pub(super) first_row: u32,
    pub(super) rows_total: u32,
}

pub(super) fn apply_resolved_pdf_style(params: &mut P, style: &ResolvedStyle) {
    if let Some(weight) = resolved_number(style, "weight") {
        params.body_font = if weight >= 600.0 {
            params.body_font.family_bold()
        } else {
            params.body_font.family_regular()
        };
    }
    if let Some(size) = resolved_number(style, "size_pt") {
        params.body_size = size;
    }
    if let Some(tracking) = resolved_number(style, "tracking_pt") {
        params.tracking_pt = tracking;
    }
    if let Some(ratio) = resolved_number(style, "leading_ratio") {
        params.lead = params.body_size * ratio;
    }
    if let Some(gap) = resolved_number(style, "space_after_pt") {
        params.para_gap = gap;
    }
    if let Some(indent) = resolved_number(style, "indent_pt") {
        params.indent_pt = Some(indent);
        params.indent_first = indent > 0.0;
    }
    if let Some(align) = style.properties.get("align").and_then(pdf_text_align) {
        params.justify = matches!(align, PdfTextAlign::Justify);
        params.alignment = Some(align);
    }
    if let Some(color) = style.properties.get("color").and_then(value_color) {
        params.pal.ink = color;
    }
}

#[derive(Default)]
pub(super) struct BodyElements {
    pub(super) body: Vec<El>,
    pub(super) cover: Vec<El>,
    pub(super) unsupported_regions: BTreeSet<String>,
    pub(super) unsupported_placements: BTreeSet<String>,
}

pub(super) fn body_els(
    doc: &Document,
    ctx: &Ctx,
    notes: &mut Vec<FootNote>,
    images: &mut Vec<img::Image>,
    base_dir: Option<&Path>,
) -> BodyElements {
    let mut out = Out::new();
    let mut cover_elements = Vec::<(i32, usize, Vec<El>)>::new();
    let mut ordered_body_elements = Vec::<(i32, usize, Vec<El>)>::new();
    let mut unsupported_regions = BTreeSet::new();
    let mut unsupported_placements = BTreeSet::new();
    let mut cap_pending = false;
    let mut slide_heading_seen = false;
    let mut totals = BTreeMap::<String, u32>::new();
    for block in &doc.blocks {
        if matches!(block, Block::Calc(_) | Block::Assert(_)) {
            continue;
        }
        let (component, _, _) = pdf_block_identity(block);
        *totals.entry(component.to_owned()).or_default() += 1;
    }
    let mut seen = BTreeMap::<String, u32>::new();
    let table_total = doc
        .blocks
        .iter()
        .filter(|block| matches!(block, Block::Table(_)))
        .count() as u32;
    let table_caption_total = doc
        .blocks
        .iter()
        .filter(|block| matches!(block, Block::Table(table) if table.caption.is_some()))
        .count() as u32;
    let table_row_total = doc
        .blocks
        .iter()
        .map(|block| match block {
            Block::Table(table) => table.rows.len() as u32,
            _ => 0,
        })
        .sum::<u32>();
    let figure_caption_total = doc
        .blocks
        .iter()
        .filter(|block| matches!(block, Block::Figure(figure) if figure.caption.as_ref().or(figure.title.as_ref()).is_some_and(|text| !text.is_empty())))
        .count() as u32;
    let mut table_seen = 0u32;
    let mut table_caption_seen = 0u32;
    let mut table_rows_seen = 0u32;
    let mut figure_caption_seen = 0u32;
    let mut section_stack = Vec::<(u8, String)>::new();
    for (block_index, block) in doc.blocks.iter().enumerate() {
        let keep_paragraph_together = matches!(block, Block::Paragraph(_));
        let block_output_start = out.els.len();
        let (component, _, _) = pdf_block_identity(block);
        let is_visual_block = !matches!(block, Block::Calc(_) | Block::Assert(_));
        let count = seen.entry(component.to_owned()).or_default();
        if is_visual_block {
            *count += 1;
        }
        let occurrence = *count;
        let within = (!section_stack.is_empty()).then(|| {
            section_stack
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        });
        let (_, label, heading_level) = pdf_block_identity(block);
        let style_is_last =
            is_visual_block && occurrence == totals.get(component).copied().unwrap_or(occurrence);
        let mut table_occurrences = TableOccurrences::default();
        let figure_caption_occurrence = if let Block::Table(table) = block {
            table_seen += 1;
            table_occurrences.head = StyleOccurrence {
                index: table_seen,
                total: table_total,
            };
            table_occurrences.first_row = table_rows_seen;
            table_occurrences.rows_total = table_row_total;
            table_rows_seen += table.rows.len() as u32;
            if table.caption.is_some() {
                table_caption_seen += 1;
                table_occurrences.caption = Some(StyleOccurrence {
                    index: table_caption_seen,
                    total: table_caption_total,
                });
            }
            None
        } else if let Block::Figure(figure) = block {
            let has_caption = figure
                .caption
                .as_ref()
                .or(figure.title.as_ref())
                .is_some_and(|text| !text.is_empty());
            if has_caption {
                figure_caption_seen += 1;
                Some(StyleOccurrence {
                    index: figure_caption_seen,
                    total: figure_caption_total,
                })
            } else {
                None
            }
        } else {
            None
        };
        let block_style = ctx.p.design.resolve_style(StyleContext {
            component,
            label,
            heading_level,
            within: within.as_deref(),
            occurrence,
            is_last: style_is_last,
        });
        let target_region = block_style.region.as_deref();
        let target_role = target_region.and_then(|region| {
            match ctx.p.design.get(&format!("region.{region}.role")) {
                Some(Value::String(role)) => Some(role.as_str()),
                _ => None,
            }
        });
        let is_cover_placement = target_role == Some("cover");
        let unsupported_region = target_region
            .filter(|_| !matches!(target_role, Some("cover" | "body")))
            .map(str::to_owned);
        let mut block_params = ctx.p.clone();
        if is_cover_placement {
            block_params.geo = cover_geo(ctx.p);
        }
        let block_column = block_style.column.unwrap_or(1);
        let block_span = block_style
            .column_span
            .unwrap_or(if matches!(block, Block::Figure(_)) {
                block_params.geo.columns as u8
            } else {
                1
            });
        let span_end =
            usize::from(block_column).saturating_add(usize::from(block_span).saturating_sub(1));
        let spans_grid_range = !is_cover_placement
            && block_span > 1
            && block_column > 0
            && span_end <= block_params.geo.columns;
        let spans_full_grid = spans_grid_range
            && usize::from(block_span) == block_params.geo.columns
            && block_column == 1;
        let spans_partial_grid = spans_grid_range && !spans_full_grid;
        let selects_column = !is_cover_placement
            && block_column > 1
            && block_span == 1
            && usize::from(block_column) <= block_params.geo.columns;
        if (block_column > 1 || block_span > 1)
            && !spans_full_grid
            && !spans_partial_grid
            && !selects_column
        {
            unsupported_placements.insert(format!(
                "{component} (column={block_column}, column_span={block_span})"
            ));
        }
        if spans_full_grid {
            block_params.geo.columns = 1;
            block_params.geo.gutter = 0.0;
        } else if spans_partial_grid {
            let span_width = block_params.geo.col_w() * f64::from(block_span)
                + block_params.geo.gutter * f64::from(block_span.saturating_sub(1));
            block_params.geo.mr += block_params.geo.content_w() - span_width;
            block_params.geo.columns = 1;
            block_params.geo.gutter = 0.0;
        }
        apply_resolved_pdf_style(&mut block_params, &block_style);
        let block_ctx = Ctx {
            values: ctx.values,
            labels: ctx.labels,
            p: &block_params,
            mf: ctx.mf,
            refs: ctx.refs.clone(),
            numbering: ctx.numbering,
            template: ctx.template,
            heading_font: ctx.heading_font,
            caption_font: ctx.caption_font,
            mono_font: ctx.mono_font,
            role_fonts: ctx.role_fonts,
            style_within: within,
            style_occurrence: occurrence,
            style_is_last,
        };
        let ctx = &block_ctx;
        match block {
            Block::Heading(h) => {
                // Conserva tres líneas siguientes, midiendo completas las unidades
                // KeepTogether para no contar una tabla que luego se mueve entera.
                out.push(El::KeepWithNextLines(3));
                if h.level == 1 {
                    if slide_heading_seen
                        && (ctx.template == Template::Slides || ctx.p.section_break)
                    {
                        out.push(El::PageBreak);
                    }
                    slide_heading_seen = true;
                }
                heading_els(&mut out, ctx, h);
                cap_pending = h.level == 1;
            }
            Block::Paragraph(p) => {
                if keep_paragraph_together {
                    out.push(El::KeepTogetherStart);
                }
                let drop = cap_pending && ctx.p.drop_cap;
                if drop {
                    out.vspace(4.0);
                }
                if let Some(mark) = &p.theorem {
                    let mut decorated = p.clone();
                    let title = format!(
                        "{} {}. ",
                        mark.kind.spanish(),
                        mark.number.as_deref().unwrap_or("?")
                    );
                    decorated
                        .content
                        .insert(0, Inline::Bold(vec![Inline::Text(title)]));
                    paragraph_els(&mut out, ctx, notes, &decorated, drop, None);
                } else {
                    paragraph_els(&mut out, ctx, notes, p, drop, None);
                }
                if keep_paragraph_together {
                    out.push(El::KeepTogetherEnd);
                }
                cap_pending = false;
            }
            Block::List(l) => {
                list_els(&mut out, ctx, notes, l);
                cap_pending = false;
            }
            Block::Math(m) => math_els(&mut out, ctx, m),
            Block::Table(t) => {
                table_els(&mut out, ctx, t, table_occurrences);
                cap_pending = false;
            }
            Block::Figure(f) => {
                figure_els(
                    &mut out,
                    ctx,
                    notes,
                    f,
                    images,
                    base_dir,
                    figure_caption_occurrence.unwrap_or_default(),
                );
                cap_pending = false;
            }
            Block::References(_) => {
                references_els(&mut out, ctx, doc, ctx.numbering);
                cap_pending = false;
            }
            Block::Quote(q) => {
                semantic_text_box_els(&mut out, ctx, notes, None, &q.paragraphs, &q.span, true);
                cap_pending = false;
            }
            Block::Note(n) => {
                out.push(El::KeepTogetherStart);
                semantic_text_box_els(
                    &mut out,
                    ctx,
                    notes,
                    n.title.as_deref(),
                    &n.paragraphs,
                    &n.span,
                    false,
                );
                out.push(El::KeepTogetherEnd);
                cap_pending = false;
            }
            Block::Code(c) => {
                code_block_els(&mut out, ctx, c);
                cap_pending = false;
            }
            Block::Calc(_) | Block::Assert(_) => {}
        }
        if let Block::Heading(heading) = block {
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
        if block_output_start < out.els.len() {
            if is_cover_placement {
                let elements = out.els.drain(block_output_start..).collect();
                cover_elements.push((
                    block_style.order.unwrap_or(block_index as i32),
                    block_index,
                    elements,
                ));
            } else if let Some(region) = unsupported_region {
                unsupported_regions.insert(region);
            }
        }
        if spans_full_grid && block_output_start < out.els.len() {
            out.els.insert(block_output_start, El::ColumnSpanStart);
            out.push(El::ColumnSpanEnd);
        } else if spans_partial_grid && block_output_start < out.els.len() {
            out.els.insert(
                block_output_start,
                El::ColumnSpanRangeStart {
                    column: block_column,
                    span: block_span,
                },
            );
            out.push(El::ColumnSpanEnd);
        } else if selects_column && block_output_start < out.els.len() {
            out.els
                .insert(block_output_start, El::ColumnStart(block_column));
        }
        if block_style.order.is_some()
            && !is_cover_placement
            && (target_role == Some("body") || target_region.is_none())
            && block_output_start < out.els.len()
        {
            let elements = out.els.drain(block_output_start..).collect();
            ordered_body_elements.push((
                block_style.order.unwrap_or(block_index as i32),
                block_index,
                elements,
            ));
        }
    }
    ordered_body_elements.sort_by_key(|(order, source_index, _)| (*order, *source_index));
    out.els.extend(
        ordered_body_elements
            .into_iter()
            .flat_map(|(_, _, elements)| elements),
    );
    cover_elements.sort_by_key(|(order, source_index, _)| (*order, *source_index));
    let cover = cover_elements
        .into_iter()
        .flat_map(|(_, _, elements)| elements)
        .collect();
    BodyElements {
        body: out.els,
        cover,
        unsupported_regions,
        unsupported_placements,
    }
}
