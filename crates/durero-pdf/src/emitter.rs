//! Construcción de contenido, recursos y objetos del archivo PDF.

use super::*;

pub(super) fn section_running_heads(
    pages: &[Page],
    anchors: &BTreeMap<String, AnchorPos>,
    fallback: &str,
) -> Vec<String> {
    let prefix = "\0durero-running:";
    let mut marks = anchors
        .iter()
        .filter_map(|(key, pos)| {
            let rest = key.strip_prefix(prefix)?;
            let (level, title) = rest.split_once(':')?;
            Some((
                pos.page,
                pos.y,
                level.parse::<u8>().ok()?,
                title.to_string(),
            ))
        })
        .filter(|(page, _, _, _)| *page < pages.len() && !pages[*page].cover)
        .collect::<Vec<_>>();
    marks.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.total_cmp(&a.1)));

    let mut chapter = fallback.to_string();
    let mut section = fallback.to_string();
    let mut mark_index = 0usize;
    let mut heads = Vec::with_capacity(pages.len());
    for (page_index, page) in pages.iter().enumerate() {
        if !page.cover {
            while mark_index < marks.len() && marks[mark_index].0 == page_index {
                let (_, _, level, title) = &marks[mark_index];
                if *level == 1 {
                    chapter.clone_from(title);
                    section.clone_from(title);
                } else {
                    section.clone_from(title);
                }
                mark_index += 1;
            }
        }
        heads.push(if (page_index + 1) % 2 == 0 {
            chapter.clone()
        } else {
            section.clone()
        });
    }
    heads
}

pub(super) fn folio_x(p: &P, template: Template, page_number: usize, width: f64) -> f64 {
    if let Some([x, _, region_width, _]) = p.footer_region {
        return x + (region_width - width) / 2.0;
    }
    if template == Template::Book {
        if page_number % 2 == 1 {
            p.geo.page_w - p.geo.mr - width
        } else {
            p.geo.ml
        }
    } else {
        (p.geo.page_w - width) / 2.0
    }
}

fn type1_encoding(index: usize, spec: &str) -> String {
    if index < 8 {
        "/Encoding <</Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [29 /fi 30 /fl]>>"
            .to_string()
    } else if let Some((_, encoding)) = spec.split_once(' ') {
        format!("/Encoding {}", encoding)
    } else {
        String::new()
    }
}

#[allow(clippy::too_many_arguments)] // Emisión coordina recursos independientes del documento y de página.
pub(super) fn emit(
    doc: &Document,
    p: &P,
    ctx: &Ctx,
    pages: &[Page],
    page_notes: &[Vec<u32>],
    notes: &[FootNote],
    images: &[img::Image],
    anchors: &BTreeMap<String, AnchorPos>,
    ttf: Option<&ttf::Ttf>,
    font_chain: Option<&[ttf::Ttf]>,
    role_fonts: Option<&RoleFonts>,
) -> Result<Vec<u8>, String> {
    let n_pages = pages.len();
    let ornaments = pdf_ornaments(&p.design);
    let region_paints = pdf_region_paints(&p.design);
    let unicode_fonts = font_chain.or_else(|| ttf.map(std::slice::from_ref));
    let unicode_mode = unicode_fonts.is_some();
    let role_unicode_mode = !unicode_mode && role_fonts.is_some_and(RoleFonts::has_fallbacks);
    // TIP-34: caracteres usados en todo el documento (para el subset TTF)
    let mut used_chars: std::collections::BTreeSet<char> = std::collections::BTreeSet::new();
    let mut unsupported_base_chars: std::collections::BTreeSet<char> =
        std::collections::BTreeSet::new();
    const FONT_OBJS: [&str; 10] = [
        "/Helvetica /WinAnsiEncoding",
        "/Helvetica-Bold /WinAnsiEncoding",
        "/Helvetica-Oblique /WinAnsiEncoding",
        "/Helvetica-BoldOblique /WinAnsiEncoding",
        "/Times-Roman /WinAnsiEncoding",
        "/Times-Bold /WinAnsiEncoding",
        "/Times-Italic /WinAnsiEncoding",
        "/Times-BoldItalic /WinAnsiEncoding",
        "/Symbol",
        "/Courier /WinAnsiEncoding",
    ];

    // ---- 1ª pasada: dibujar cada página (contenido + anotaciones) ------------
    #[derive(Clone)]
    enum Dest {
        Page(usize),
        Uri(String),
    }
    struct LinkSpec {
        rect: [f64; 4],
        dest: Dest,
    }
    let mut contents: Vec<Vec<u8>> = Vec::with_capacity(n_pages);
    let mut page_annots: Vec<Vec<LinkSpec>> = Vec::with_capacity(n_pages);
    let mut unicode_pending: Vec<Vec<UnicodeTextOp>> = Vec::with_capacity(n_pages);
    // PDF-09: elementos de estructura lógica (Tagged PDF) — (etiqueta, página, mcid)
    let mut structs: Vec<(Tag, usize, u32)> = Vec::new();
    let mut mcid_next: Vec<u32> = vec![0; n_pages];
    let title_txt = doc
        .meta
        .title
        .as_ref()
        .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
        .unwrap_or_default();
    let show_running = doc.template == Template::Magazine
        || doc.template == Template::Book
        || p.header_region.is_some();
    let running_heads = if ctx.template == Template::Book {
        section_running_heads(pages, anchors, &title_txt)
    } else {
        vec![title_txt.clone(); n_pages]
    };
    let show_head_rule = p.head_rule;

    for (pi, page) in pages.iter().enumerate() {
        let mut st = Stream::new(unicode_mode, role_unicode_mode, pi);
        let mut annots: Vec<LinkSpec> = Vec::new();
        // fondo
        if p.dark {
            st.rect(0.0, 0.0, p.geo.page_w, p.geo.page_h, (0.055, 0.075, 0.105));
        } else if let Some(bg) = p.background_override {
            st.rect(0.0, 0.0, p.geo.page_w, p.geo.page_h, bg);
        } else if let Some(bg) = page.bg {
            st.rect(0.0, 0.0, p.geo.page_w, p.geo.page_h, bg);
        }
        for region in region_paints
            .iter()
            .filter(|region| match region.role.as_str() {
                "cover" => page.cover,
                "body" | "header" | "footer" => !page.cover,
                _ => false,
            })
        {
            st.region(region, p.geo.page_h, p.pal.ink);
        }
        for ornament in ornaments
            .iter()
            .filter(|ornament| ornament.layer == "background")
        {
            st.ornament(ornament, p.geo.page_h);
        }
        // Cabecera posicionada por su región declarada, si existe.
        let header_box = p
            .header_region
            .map(|[x, y, w, h]| (x, p.geo.page_h - y - h * 0.5, w, p.geo.page_h - y - h));
        if show_head_rule && !show_running && !page.cover {
            let (x, rule_y, width) = header_box
                .map(|(x, _, width, rule_y)| (x, rule_y, width))
                .unwrap_or((p.geo.ml, p.geo.page_h - p.geo.mt + 18.0, p.geo.content_w()));
            st.rect(x, rule_y, width, 0.5, p.pal.rule);
        }
        if show_running && !page.cover {
            let head = running_heads
                .get(pi)
                .map(String::as_str)
                .unwrap_or(&title_txt)
                .to_uppercase();
            let (x, baseline, width, rule_y) = header_box.unwrap_or((
                p.geo.ml,
                p.geo.page_h - p.geo.mt + 22.0,
                p.geo.content_w(),
                p.geo.page_h - p.geo.mt + 18.0,
            ));
            st.text(
                role_font_for(role_fonts, Font::Helv),
                7.2,
                p.pal.soft,
                x,
                baseline,
                &head,
            );
            if ctx.template != Template::Book {
                let page_number = if p.header_region.is_some() {
                    pi + 1
                } else {
                    pi
                };
                let rr = format!("{}", page_number); // número de página a la derecha
                let w = ctx.text_w(&rr, 7.2, Font::HelvBold);
                st.text(
                    role_font_for(role_fonts, Font::HelvBold),
                    7.2,
                    p.pal.accent,
                    x + width - w,
                    baseline,
                    &rr,
                );
            }
            st.rect(x, rule_y, width, 0.4, p.pal.rule);
        }
        // cuerpo colocado
        for pl in &page.placed {
            match &pl.kind {
                PK::Rect { w, h, color } => {
                    st.rect(pl.x, pl.y, *w, *h, *color);
                }
                PK::Line {
                    spans,
                    size,
                    tracking_pt,
                    color,
                    drop,
                    tag,
                } => {
                    let col = color.unwrap_or(p.pal.ink);
                    // PDF-09: cada línea va marcada con su etiqueta lógica (H1..H3, P)
                    let mcid = mcid_next[pi];
                    mcid_next[pi] += 1;
                    structs.push((*tag, pi, mcid));
                    let actual_text = if unicode_mode || role_unicode_mode {
                        actual_text_line(spans, drop.as_ref(), ctx.role_fonts, *tracking_pt)
                    } else {
                        None
                    };
                    st.marked_begin(tag.name(), mcid, actual_text.as_deref());
                    let mut previous_span_right: Option<f64> = None;
                    // capitular
                    if let Some(d) = drop {
                        st.text(d.font, d.size, d.color, pl.x + 1.0, pl.y, &d.text);
                    }
                    for (sx, seg) in spans {
                        match seg {
                            Seg::Space { font, size: ssz } => {
                                st.text_with_tracking(
                                    *font,
                                    *ssz,
                                    col,
                                    pl.x + sx,
                                    pl.y,
                                    *tracking_pt,
                                    " ",
                                );
                                previous_span_right = Some(
                                    pl.x + sx
                                        + tracked_text_w(
                                            ctx.role_fonts,
                                            " ",
                                            *ssz,
                                            *font,
                                            *tracking_pt,
                                        ),
                                );
                            }
                            Seg::Txt {
                                text,
                                font,
                                size: ssz,
                            } => {
                                draw_text_span(
                                    &mut st,
                                    unicode_mode || role_unicode_mode,
                                    ctx.role_fonts,
                                    &mut previous_span_right,
                                    *font,
                                    *ssz,
                                    col,
                                    pl.x + sx,
                                    pl.y,
                                    *tracking_pt,
                                    text,
                                );
                            }
                            Seg::Math { node, size: ssz } => {
                                let bx = mathset::layout(node, ctx.values, *ssz, &ctx.mf);
                                draw_math(
                                    &mut st,
                                    &bx,
                                    *font_of(ctx),
                                    pl.x + sx,
                                    pl.y,
                                    p.pal.ink,
                                    ctx.role_fonts,
                                );
                                previous_span_right = Some(pl.x + sx + bx.width);
                            }
                            Seg::Note { n, size: ssz } => {
                                let txt = format!("[{}]", n);
                                draw_text_span(
                                    &mut st,
                                    unicode_mode || role_unicode_mode,
                                    ctx.role_fonts,
                                    &mut previous_span_right,
                                    Font::Helv,
                                    *ssz,
                                    p.pal.accent,
                                    pl.x + sx,
                                    pl.y + size * 0.36,
                                    *tracking_pt,
                                    &txt,
                                );
                            }
                            Seg::Link {
                                text,
                                font,
                                size: ssz,
                                href,
                            } => {
                                // enlace externo: se dibuja en el color de acento y se anota /URI
                                draw_text_span(
                                    &mut st,
                                    unicode_mode || role_unicode_mode,
                                    ctx.role_fonts,
                                    &mut previous_span_right,
                                    *font,
                                    *ssz,
                                    p.pal.accent,
                                    pl.x + sx,
                                    pl.y,
                                    *tracking_pt,
                                    text,
                                );
                                let w =
                                    tracked_text_w(ctx.role_fonts, text, *ssz, *font, *tracking_pt);
                                annots.push(LinkSpec {
                                    rect: [
                                        pl.x + sx,
                                        pl.y - *ssz * 0.3,
                                        pl.x + sx + w,
                                        pl.y + *ssz * 0.95,
                                    ],
                                    dest: Dest::Uri(href.clone()),
                                });
                            }
                            Seg::Ref {
                                text,
                                font,
                                size: ssz,
                                label,
                            } => {
                                draw_text_span(
                                    &mut st,
                                    unicode_mode || role_unicode_mode,
                                    ctx.role_fonts,
                                    &mut previous_span_right,
                                    *font,
                                    *ssz,
                                    p.pal.accent,
                                    pl.x + sx,
                                    pl.y,
                                    *tracking_pt,
                                    text,
                                );
                                let w =
                                    tracked_text_w(ctx.role_fonts, text, *ssz, *font, *tracking_pt);
                                if let Some(ap) = anchors.get(label) {
                                    annots.push(LinkSpec {
                                        rect: [
                                            pl.x + sx,
                                            pl.y - *ssz * 0.3,
                                            pl.x + sx + w,
                                            pl.y + *ssz * 0.95,
                                        ],
                                        dest: Dest::Page(ap.page),
                                    });
                                }
                            }
                        }
                    }
                    st.s("EMC\n");
                }
                PK::Math(m) => {
                    let bx = mathset::MathBox {
                        glyphs: m.glyphs.clone(),
                        bars: m.bars.clone(),
                        width: m.w,
                        height: m.height,
                        depth: m.depth,
                    };
                    draw_math(
                        &mut st,
                        &bx,
                        *font_of(ctx),
                        pl.x,
                        pl.y,
                        p.pal.ink,
                        ctx.role_fonts,
                    );
                    if let Some(num) = &m.num {
                        let col_w = p.geo.col_w();
                        let nw = ctx.text_w(num, 10.0, p.body_font);
                        // número a la derecha de la columna donde cae la fórmula
                        let col_idx = (((pl.x - p.geo.ml) / (col_w + p.geo.gutter)).floor())
                            .max(0.0) as usize;
                        let right =
                            p.geo.col_x(col_idx.min(p.geo.columns.saturating_sub(1))) + col_w - nw;
                        st.text(p.body_font, 10.0, p.pal.ink, right, pl.y, num);
                    }
                }
                PK::Img { idx, w, h } => {
                    // PDF-09b: la imagen va marcada como Figure con su MCID
                    let mcid = mcid_next[pi];
                    mcid_next[pi] += 1;
                    structs.push((Tag::Fig, pi, mcid));
                    st.s(&format!("/Figure <</MCID {}>> BDC\n", mcid));
                    st.s("q ");
                    st.s(&format!(
                        "{:.2} 0 0 {:.2} {:.2} {:.2} cm /Im{} Do Q\n",
                        w,
                        h,
                        pl.x,
                        pl.y - h,
                        idx + 1
                    ));
                    st.s("EMC\n");
                }
            }
        }
        // notas al pie de esta página
        if !page_notes[pi].is_empty() {
            let nums = &page_notes[pi];
            let block_h = notes_block_height(ctx, nums, notes);
            let mut y = p.geo.mb + page.reserve.max(block_h) - 10.0;
            st.rect(p.geo.ml, y, p.geo.content_w(), 0.8, p.pal.rule);
            y -= 4.0 + NOTE_SIZE * 0.9;
            for num in nums {
                if let Some(n) = notes.iter().find(|n| n.num == *num) {
                    for line in note_lines(ctx, n, p.geo.content_w() - 6.0) {
                        st.text(
                            role_font_for(role_fonts, Font::Helv),
                            NOTE_SIZE,
                            p.pal.ink,
                            p.geo.ml,
                            y,
                            &line,
                        );
                        y -= NOTE_LEAD;
                    }
                }
            }
        }
        // Nota de verificación en el pie final, sin añadir una página de flujo.
        if !page.cover && pi + 1 == n_pages && ctx.template != Template::Slides {
            let note = format!(
                "Documento verificado por Durero {} / Ábada rc.1: valores calculados y verificados; sin transcripción manual.",
                env!("CARGO_PKG_VERSION")
            );
            st.text(
                role_font_for(role_fonts, Font::HelvItalic),
                6.4,
                p.pal.soft,
                p.geo.ml,
                p.geo.mb / 2.0 + 12.0,
                &note,
            );
        }
        // folio (en magazine vive en la cornisa: no se duplica abajo)
        if !page.cover
            && (!show_running || p.footer_region.is_some() || ctx.template == Template::Book)
        {
            let folio = format!("{} / {}", pi + 1, n_pages);
            let fw = ctx.text_w(&folio, 8.0, Font::Helv);
            let fx = folio_x(p, ctx.template, pi + 1, fw);
            let fy = p
                .footer_region
                .map(|[_, y, _, height]| p.geo.page_h - y - height * 0.5)
                .unwrap_or(p.geo.mb / 2.0);
            st.text(
                role_font_for(role_fonts, Font::Helv),
                8.0,
                p.pal.soft,
                fx,
                fy,
                &folio,
            );
        }
        for ornament in ornaments
            .iter()
            .filter(|ornament| ornament.layer == "foreground")
        {
            st.ornament(ornament, p.geo.page_h);
        }
        used_chars.extend(st.used.iter().copied());
        unsupported_base_chars.extend(st.unsupported_base_chars.iter().copied());
        contents.push(st.buf);
        unicode_pending.push(st.unicode_texts);
        page_annots.push(annots);
        let _ = pi;
    }

    if let Some(ch) = unsupported_base_chars.iter().next() {
        return Err(format!(
            "error[D0903]: U+{:04X} no puede dibujarse en un bloque literal Courier; esa fuente usa WinAnsi",
            *ch as u32
        ));
    }
    let mut cid_maps = Vec::new();
    let mut unicode_subsets = Vec::new();
    let mut unicode_face_fonts = Vec::new();
    let mut role_face_ranges: [Option<(usize, usize)>; 4] = [None; 4];
    if let Some(fonts) = unicode_fonts {
        unicode_face_fonts.extend(fonts.iter().cloned());
    } else if role_unicode_mode {
        if let Some(roles) = role_fonts {
            for role in [
                Font::TemplateBody,
                Font::TemplateHeading,
                Font::TemplateCaption,
                Font::TemplateMono,
            ] {
                let chain = roles.chain(role);
                if !chain.is_empty() {
                    let start = unicode_face_fonts.len();
                    unicode_face_fonts.extend(chain.iter().cloned());
                    role_face_ranges
                        [template_role_index(role).expect("known template font role")] =
                        Some((start, chain.len()));
                }
            }
        }
    }
    if !unicode_face_fonts.is_empty() {
        let mut chars_by_font = vec![std::collections::BTreeSet::new(); unicode_face_fonts.len()];
        let mut prepared = Vec::with_capacity(unicode_pending.len());
        for pending in &unicode_pending {
            let mut page_ops = Vec::with_capacity(pending.len());
            for op in pending {
                let (start, len) = if unicode_mode {
                    (0, unicode_face_fonts.len())
                } else {
                    template_role_index(op.font)
                        .and_then(|index| role_face_ranges[index])
                        .ok_or_else(|| {
                            format!(
                                "PDF Unicode: falta una cadena de fuentes para el rol {:?}",
                                op.font
                            )
                        })?
                };
                let chain = cid::FontChain::new(&unicode_face_fonts[start..start + len])?;
                let runs = chain.runs(&op.text)?;
                let mut indexed_runs = Vec::with_capacity(runs.len());
                for run in runs {
                    let font_index = start + run.font_index;
                    chars_by_font[font_index].extend(run.text.chars());
                    indexed_runs.push((font_index, run.text));
                }
                page_ops.push((op.clone(), indexed_runs));
            }
            prepared.push(page_ops);
        }
        cid_maps = unicode_face_fonts
            .iter()
            .zip(&chars_by_font)
            .map(|(font, chars)| cid::CidMap::build(font, chars.iter().copied()))
            .collect::<Result<Vec<_>, _>>()?;
        for (page, page_ops) in prepared.iter().enumerate() {
            for (op, runs) in page_ops {
                let mut replacement = String::new();
                let mut x = op.x;
                let total_glyphs = runs
                    .iter()
                    .map(|(_, run_text)| run_text.chars().count())
                    .sum::<usize>();
                let mut glyph_index = 0usize;
                for (font_index, run_text) in runs {
                    let chars: Vec<char> = run_text.chars().collect();
                    let resource_index = *font_index;
                    if op.synthetic_bold {
                        replacement.push_str(&format!(
                            "BT {:.3} {:.3} {:.3} rg {:.3} {:.3} {:.3} RG 0.35 w 2 Tr /F{} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm ",
                            op.color.0,
                            op.color.1,
                            op.color.2,
                            op.color.0,
                            op.color.1,
                            op.color.2,
                            15 + resource_index,
                            op.size,
                            x,
                            op.y
                        ));
                    } else {
                        replacement.push_str(&format!(
                            "BT {:.3} {:.3} {:.3} rg /F{} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm ",
                            op.color.0,
                            op.color.1,
                            op.color.2,
                            15 + resource_index,
                            op.size,
                            x,
                            op.y
                        ));
                    }
                    if op.tracking_pt != 0.0 {
                        replacement.push_str(&format!("{:.3} Tc ", op.tracking_pt));
                    }
                    replacement.push('[');
                    for (index, ch) in chars.iter().copied().enumerate() {
                        let encoded = cid_maps[*font_index].encode(&ch.to_string())?;
                        replacement.push_str(&format!("<{}>", hex_bytes(&encoded)));
                        let advance =
                            unicode_face_fonts[*font_index].char_em(ch).ok_or_else(|| {
                                format!(
                                    "PDF Unicode: U+{:04X} perdió su GID al componer el run",
                                    ch as u32
                                )
                            })?;
                        x += (advance * 1000.0).round() / 1000.0 * op.size;
                        let kern = chars
                            .get(index + 1)
                            .copied()
                            .map(|next| unicode_face_fonts[*font_index].kern_em(ch, next))
                            .unwrap_or(0.0);
                        if chars.get(index + 1).is_some() && kern != 0.0 {
                            replacement.push_str(&format!(" {:.3} ", -kern * 1000.0));
                        }
                        x += kern * op.size;
                        if glyph_index + 1 < total_glyphs {
                            x += op.tracking_pt;
                        }
                        glyph_index += 1;
                    }
                    replacement.push_str("] TJ ");
                    if op.tracking_pt != 0.0 {
                        replacement.push_str("0 Tc ");
                    }
                    replacement.push_str(if op.synthetic_bold {
                        "0 Tr ET\n"
                    } else {
                        "ET\n"
                    });
                }
                let marker = format!("@@{}@@", op.marker);
                if !replace_bytes(
                    &mut contents[page],
                    marker.as_bytes(),
                    replacement.as_bytes(),
                ) {
                    return Err("PDF Unicode: no se encontró un marcador de texto diferido".into());
                }
            }
        }
        unicode_subsets = unicode_face_fonts
            .iter()
            .zip(&chars_by_font)
            .map(|(font, chars)| subset::build_unicode(font, chars, "DureroUnicode"))
            .collect::<Result<Vec<_>, _>>()?;
        if role_unicode_mode {
            let role_chars: std::collections::BTreeSet<char> = unicode_pending
                .iter()
                .flatten()
                .flat_map(|op| op.text.chars())
                .collect();
            if let Some(ch) = used_chars
                .iter()
                .copied()
                .find(|ch| !role_chars.contains(ch) && fonts::winansi(*ch) == b'?' && *ch != '?')
            {
                return Err(format!(
                    "error[D0903]: U+{:04X} no se puede representar con las fuentes PDF base; configura fallback en el rol de fuente correspondiente",
                    ch as u32
                ));
            }
        }
    } else if let Some(ch) = used_chars
        .iter()
        .copied()
        .find(|ch| fonts::winansi(*ch) == b'?' && *ch != '?')
    {
        return Err(format!(
            "error[D0903]: U+{:04X} no se puede representar con las fuentes PDF base; configura una fuente TTF con cobertura Unicode mediante --ttf",
            ch as u32
        ));
    }

    // ---- numeración de objetos ------------------------------------------------
    // 1 catálogo · 2 pages · recursos tipográficos · imágenes · páginas/contenidos.
    let has_unicode_fonts = !unicode_subsets.is_empty();
    let role_subsets: Vec<(Font, subset::Subset)> = if has_unicode_fonts {
        Vec::new()
    } else {
        role_fonts
            .into_iter()
            .flat_map(RoleFonts::entries)
            .filter_map(|(role, font)| {
                font.map(|font| (role, subset::build(font, &used_chars, "DureroLocalFont")))
            })
            .collect()
    };
    let n_font_objs = if role_unicode_mode {
        FONT_OBJS.len() + 2 + 6 * unicode_subsets.len()
    } else if has_unicode_fonts {
        3 + 6 * unicode_subsets.len()
    } else if role_subsets.is_empty() {
        FONT_OBJS.len() + 2
    } else {
        FONT_OBJS.len() + 2 + 4 * role_subsets.len()
    };
    let first_img_obj = 3 + n_font_objs;
    let first_page_obj = first_img_obj + images.len();
    let mut next_id = first_page_obj + n_pages * 2;
    let annot_base = next_id;
    let total_annots: usize = page_annots.iter().map(|a| a.len()).sum();
    next_id += total_annots;
    // outlines: un nudo raíz + uno por entrada del índice
    let toc_entries: Vec<&doc::TocEntry> = ctx.numbering.toc.iter().collect();
    let outline_root_id = next_id;
    let outline_first_id = next_id + 1;
    if !toc_entries.is_empty() {
        next_id += 1 + toc_entries.len();
    }
    // PDF-09: árbol de estructura (StructTreeRoot → Document → encabezados)
    let struct_root_id = next_id;
    let doc_elem_id = next_id + 1;
    let first_struct_elem = next_id + 2;
    next_id += 3 + structs.len();
    let info_id = next_id;
    // PDF-10 (PDF/A-2b): perfil ICC de sRGB y OutputIntent (después de Info)
    let icc_id = info_id + 1;
    let output_intent_id = info_id + 2;
    let xmp_id = info_id + 3;
    let _ = info_id;

    let page_ids: Vec<usize> = (0..n_pages).map(|i| first_page_obj + i * 2).collect();
    let content_ids: Vec<usize> = (0..n_pages).map(|i| first_page_obj + i * 2 + 1).collect();

    let mut objs: Vec<Vec<u8>> = Vec::new();
    let mut catalog = String::from("<</Type /Catalog /Pages 2 0 R");
    if !toc_entries.is_empty() {
        catalog.push_str(&format!(
            " /Outlines {} 0 R /PageMode /UseOutlines",
            outline_root_id
        ));
    }
    // PDF-09a: documento etiquetado (lectores de pantalla con orden lógico)
    catalog.push_str(&format!(
        " /MarkInfo <</Marked true>> /StructTreeRoot {} 0 R",
        struct_root_id
    ));
    // PDF-10: intención de salida sRGB (PDF/A-2b exige OutputIntent)
    catalog.push_str(&format!(" /OutputIntents [{} 0 R]", output_intent_id));
    // PDF-08: paquete XMP determinista (sin reloj: la fecha sale del .dur)
    catalog.push_str(&format!(" /Metadata {} 0 R>>", xmp_id));
    objs.push(catalog.into_bytes());
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{} 0 R", id)).collect();
    objs.push(
        format!(
            "<</Type /Pages /Kids [{}] /Count {}>>",
            kids.join(" "),
            n_pages
        )
        .into_bytes(),
    );
    if role_unicode_mode {
        for (i, font) in FONT_OBJS.iter().enumerate() {
            let to_unicode = if i == 8 {
                " /ToUnicode 14 0 R"
            } else {
                " /ToUnicode 13 0 R"
            };
            match *font {
                "/Symbol" => objs.push(
                    format!(
                        "<</Type /Font /Subtype /Type1 /BaseFont /Symbol{}>>",
                        to_unicode
                    )
                    .into_bytes(),
                ),
                spec => {
                    let (base, _) = spec.split_once(' ').unwrap();
                    let encoding = type1_encoding(i, spec);
                    objs.push(
                        format!(
                            "<</Type /Font /Subtype /Type1 /BaseFont {} {}{}>>",
                            base, encoding, to_unicode
                        )
                        .into_bytes(),
                    );
                }
            }
        }
        for (name, cmap) in [
            ("Durero-WinAnsi-UCS", tounicode::winansi_cmap()),
            ("Durero-Symbol-UCS", tounicode::symbol_cmap()),
        ] {
            let packed = zlib::compress(cmap.as_bytes());
            let mut object = Vec::new();
            object.extend_from_slice(
                format!(
                    "<</Type /CMap /CMapName /{} /Filter /FlateDecode /Length {}>>\nstream\n",
                    name,
                    packed.len()
                )
                .as_bytes(),
            );
            object.extend_from_slice(&packed);
            object.extend_from_slice(b"\nendstream");
            objs.push(object);
        }
        for (index, (subset, cmap)) in unicode_subsets.iter().zip(&cid_maps).enumerate() {
            push_type0_font_objs(&mut objs, 15 + 6 * index, subset, cmap);
        }
    } else if has_unicode_fonts {
        // Common Symbol and Courier resources; Unicode faces are separate Type 0 fonts.
        objs.push(b"<</Type /Font /Subtype /Type1 /BaseFont /Symbol>>".to_vec());
        let courier_cmap = tounicode::winansi_cmap();
        let packed_courier = zlib::compress(courier_cmap.as_bytes());
        let mut courier_unicode = Vec::new();
        courier_unicode.extend_from_slice(
            format!(
                "<</Type /CMap /CMapName /Durero-WinAnsi-UCS /Filter /FlateDecode /Length {}>>\nstream\n",
                packed_courier.len()
            )
            .as_bytes(),
        );
        courier_unicode.extend_from_slice(&packed_courier);
        courier_unicode.extend_from_slice(b"\nendstream");
        objs.push(courier_unicode);
        objs.push(
            b"<</Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding /ToUnicode 4 0 R>>"
                .to_vec(),
        );

        for (index, (subset, cmap)) in unicode_subsets.iter().zip(&cid_maps).enumerate() {
            push_type0_font_objs(&mut objs, 6 + 6 * index, subset, cmap);
        }
    } else {
        for (i, f) in FONT_OBJS.iter().enumerate() {
            let tu = if i == 8 {
                " /ToUnicode 14 0 R"
            } else {
                " /ToUnicode 13 0 R"
            };
            match *f {
                "/Symbol" => objs.push(
                    format!("<</Type /Font /Subtype /Type1 /BaseFont /Symbol{}>>", tu).into_bytes(),
                ),
                spec => {
                    let (base, _) = spec.split_once(' ').unwrap();
                    let encoding = type1_encoding(i, spec);
                    objs.push(
                        format!(
                            "<</Type /Font /Subtype /Type1 /BaseFont {} {}{}>>",
                            base, encoding, tu
                        )
                        .into_bytes(),
                    );
                }
            }
        }
        // 13 y 14: ToUnicode de WinAnsi y Symbol (Flate, nuestro zlib).
        for (name, cm) in [
            ("Durero-WinAnsi-UCS", tounicode::winansi_cmap()),
            ("Durero-Symbol-UCS", tounicode::symbol_cmap()),
        ] {
            let packed = zlib::compress(cm.as_bytes());
            let mut o = Vec::new();
            o.extend_from_slice(
                format!(
                    "<</Type /CMap /CMapName /{} /Filter /FlateDecode /Length {}>>\nstream\n",
                    name,
                    packed.len()
                )
                .as_bytes(),
            );
            o.extend_from_slice(&packed);
            o.extend_from_slice(b"\nendstream");
            objs.push(o);
        }
        // Fuentes locales por rol (F10–F13), con subset y ToUnicode propios.
        for (index, (role, sub)) in role_subsets.iter().enumerate() {
            let font_id = 15 + 4 * index;
            let descriptor_id = font_id + 1;
            let file_id = font_id + 2;
            let unicode_id = font_id + 3;
            let widths: Vec<String> = sub.widths.iter().map(|width| width.to_string()).collect();
            objs.push(
                format!(
                    "<</Type /Font /Subtype /TrueType /BaseFont /{}+{} /FirstChar {} /LastChar {} /Widths [{}] /Encoding /WinAnsiEncoding /FontDescriptor {} 0 R /ToUnicode {} 0 R>>",
                    sub.tag, sub.ps_name, sub.first_char, sub.last_char, widths.join(" "), descriptor_id, unicode_id
                )
                .into_bytes(),
            );
            objs.push(
                format!(
                    "<</Type /FontDescriptor /FontName /{}+{} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {} 0 R>>",
                    sub.tag, sub.ps_name, sub.bbox[0], sub.bbox[1], sub.bbox[2], sub.bbox[3], sub.ascent, sub.descent, sub.cap_height, file_id
                )
                .into_bytes(),
            );
            let packed = zlib::compress(&sub.bytes);
            let mut file = Vec::new();
            file.extend_from_slice(
                format!(
                    "<</Length1 {} /Filter /FlateDecode /Length {}>>\nstream\n",
                    sub.bytes.len(),
                    packed.len()
                )
                .as_bytes(),
            );
            file.extend_from_slice(&packed);
            file.extend_from_slice(b"\nendstream");
            objs.push(file);
            let cmap = sub.tounicode_cmap();
            let packed_cmap = zlib::compress(cmap.as_bytes());
            let mut unicode = Vec::new();
            unicode.extend_from_slice(
                format!(
                    "<</Type /CMap /CMapName /Durero-{}-UCS /Filter /FlateDecode /Length {}>>\nstream\n",
                    role.base(), packed_cmap.len()
                )
                .as_bytes(),
            );
            unicode.extend_from_slice(&packed_cmap);
            unicode.extend_from_slice(b"\nendstream");
            objs.push(unicode);
        }
    }
    // imágenes: JPEG tal cual (/DCTDecode) o PNG tal cual (/FlateDecode + Predictor 15)
    for im in images {
        let cs = if im.comps == 1 {
            "/DeviceGray"
        } else {
            "/DeviceRGB"
        };
        let filter = match im.kind {
            img::Kind::Jpeg => "/Filter /DCTDecode".to_string(),
            img::Kind::Png => format!(
                "/Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors {} /BitsPerComponent 8 /Columns {} >>",
                im.comps, im.w
            ),
        };
        let mut obj = Vec::new();
        obj.extend_from_slice(
            format!(
                "<</Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {} /BitsPerComponent 8 {} /Length {}>>\nstream\n",
                im.w, im.h, cs, filter, im.data.len()
            )
            .as_bytes(),
        );
        obj.extend_from_slice(&im.data);
        obj.extend_from_slice(b"\nendstream");
        objs.push(obj);
    }
    // páginas + contenidos
    let mut annot_cursor = annot_base;
    let role_only_resources = !role_subsets.is_empty() && !has_unicode_fonts && !role_unicode_mode;
    for (pi, _page) in pages.iter().enumerate() {
        let mut res = if role_only_resources {
            let mut resources = String::from("/Font <<");
            for (index, (role, _)) in role_subsets.iter().enumerate() {
                resources.push_str(&format!(" {} {} 0 R", role.res(), 15 + 4 * index));
            }
            resources.push_str(" >>");
            resources
        } else if role_unicode_mode {
            let mut resources = String::from("/Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R /F5 7 0 R /F6 8 0 R /F7 9 0 R /F8 10 0 R /F9 11 0 R /F14 12 0 R");
            for index in 0..unicode_subsets.len() {
                resources.push_str(&format!(" /F{} {} 0 R", 15 + index, 15 + 6 * index));
            }
            resources.push_str(" >>");
            resources
        } else if has_unicode_fonts {
            let mut resources = String::from("/Font << /F9 3 0 R /F14 5 0 R");
            for index in 0..unicode_subsets.len() {
                resources.push_str(&format!(" /F{} {} 0 R", 15 + index, 6 + 6 * index));
            }
            resources.push_str(" >>");
            resources
        } else {
            String::from("/Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R /F5 7 0 R /F6 8 0 R /F7 9 0 R /F8 10 0 R /F9 11 0 R /F14 12 0 R >>")
        };
        if !role_subsets.is_empty() && !has_unicode_fonts && !role_only_resources {
            // Remove both closing angle brackets from `/Font << ... >>` so
            // role resources remain inside that dictionary. Removing only the
            // last `>` emits an invalid token before `/F10` and corrupts every
            // page when a `.durt` declares local font roles.
            res.truncate(res.len() - 2);
            for (index, (role, _)) in role_subsets.iter().enumerate() {
                res.push_str(&format!(" {} {} 0 R", role.res(), 15 + 4 * index));
            }
            res.push_str(" >>");
        }
        if !images.is_empty() {
            let xs: Vec<String> = (0..images.len())
                .map(|i| format!("/Im{} {} 0 R", i + 1, first_img_obj + i))
                .collect();
            res.push_str(&format!(" /XObject << {} >>", xs.join(" ")));
        }
        let annot_ids: Vec<usize> = (0..page_annots[pi].len())
            .map(|i| annot_base + i + annot_cursor - annot_base)
            .collect();
        annot_cursor += page_annots[pi].len();
        let annots_str = if annot_ids.is_empty() {
            String::new()
        } else {
            let ids: Vec<String> = annot_ids.iter().map(|i| format!("{} 0 R", i)).collect();
            format!(" /Annots [{}]", ids.join(" "))
        };
        objs.push(
            format!(
                "<</Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << {} >>{} /StructParents {} /Contents {} 0 R>>",
                p.geo.page_w, p.geo.page_h, res, annots_str, pi, content_ids[pi]
            )
            .into_bytes(),
        );
        // PDF-04: los contenidos van comprimidos con nuestro zlib (deflate).
        let packed = zlib::compress(&contents[pi]);
        let mut obj = Vec::new();
        obj.extend_from_slice(
            format!(
                "<</Filter /FlateDecode /Length {}>>\nstream\n",
                packed.len()
            )
            .as_bytes(),
        );
        obj.extend_from_slice(&packed);
        obj.extend_from_slice(b"\nendstream");
        objs.push(obj);
    }
    // anotaciones (una por enlace, en el orden de las páginas)
    for annots in page_annots.iter() {
        for a in annots {
            let body = match &a.dest {
                Dest::Uri(u) => format!(
                    "/A <</S /URI /URI ({})>>",
                    String::from_utf8_lossy(&fonts::pdf_escape(&fonts::winansi_bytes(u)))
                ),
                Dest::Page(pg) => {
                    let pid = page_ids[(*pg).min(n_pages.saturating_sub(1))];
                    format!(
                        "/Dest [{} 0 R /XYZ 0 {:.2} null]",
                        pid,
                        p.geo.page_h - p.geo.mt
                    )
                }
            };
            let obj = format!(
                "<</Type /Annot /Subtype /Link /Rect [{:.2} {:.2} {:.2} {:.2}] /Border [0 0 0] {}>>",
                a.rect[0], a.rect[1], a.rect[2], a.rect[3], body
            );
            objs.push(obj.into_bytes());
        }
    }
    // outlines (bookmarks)
    if !toc_entries.is_empty() {
        let root = format!(
            "<</Type /Outlines /First {} 0 R /Last {} 0 R /Count {}>>",
            outline_first_id,
            outline_first_id + toc_entries.len() - 1,
            toc_entries.len()
        );
        objs.push(root.into_bytes());
        for (i, e) in toc_entries.iter().enumerate() {
            let my_id = outline_first_id + i;
            let title = doc::plain_text_in(&e.title, ctx.values, ctx.labels);
            let shown = if p.numbered {
                format!("{}  {}", e.number, title)
            } else {
                title
            };
            let title_pdf = pdf_utf16_hex(&shown);
            let dest = match anchors.get(&e.anchor) {
                Some(ap) => {
                    let pid = page_ids[ap.page.min(n_pages.saturating_sub(1))];
                    format!(
                        "[{} 0 R /XYZ {:.2} {:.2} null]",
                        pid,
                        p.geo.col_x(ap.col),
                        (ap.y + 10.0).min(p.geo.page_h)
                    )
                }
                None => format!(
                    "[{} 0 R /XYZ 0 {:.2} null]",
                    page_ids[0],
                    p.geo.page_h - p.geo.mt
                ),
            };
            let mut dict = format!(
                "<</Title {} /Parent {} 0 R /Dest {}",
                title_pdf, outline_root_id, dest
            );
            if i + 1 < toc_entries.len() {
                dict.push_str(&format!(" /Next {} 0 R", my_id + 1));
            }
            if i > 0 {
                dict.push_str(&format!(" /Prev {} 0 R", my_id - 1));
            }
            dict.push_str(">>");
            objs.push(dict.into_bytes());
        }
    }
    // PDF-09: StructTreeRoot → Document → un StructElem por línea/figura,
    // con su página y su MCID, y un ParentTree que mapea
    // (página → MCID → StructElem) como exige el Tagged PDF.
    let parent_tree_id = struct_root_id + 2 + structs.len();
    {
        // StructTreeRoot
        objs.push(
            format!(
                "<</Type /StructTreeRoot /K [{} 0 R] /ParentTree {} 0 R /ParentTreeNextKey {}>>",
                doc_elem_id, parent_tree_id, n_pages
            )
            .into_bytes(),
        );
        // Document
        let kids: Vec<String> = (0..structs.len())
            .map(|i| format!("{} 0 R", first_struct_elem + i))
            .collect();
        let doc_elem = if kids.is_empty() {
            format!(
                "<</Type /StructElem /S /Document /P {} 0 R /K []>>",
                struct_root_id
            )
        } else {
            format!(
                "<</Type /StructElem /S /Document /P {} 0 R /K [{}]>>",
                struct_root_id,
                kids.join(" ")
            )
        };
        objs.push(doc_elem.into_bytes());
        // un StructElem por elemento marcado
        for (i, (tag, pi, mcid)) in structs.iter().enumerate() {
            let pid = page_ids[*pi.min(&(n_pages.saturating_sub(1)))];
            objs.push(
                format!(
                    "<</Type /StructElem /S /{} /P {} 0 R /Pg {} 0 R /K {}>>",
                    tag.name(),
                    doc_elem_id,
                    pid,
                    mcid
                )
                .into_bytes(),
            );
            let _ = i;
        }
        // ParentTree: /Nums [página [elem(mcid=0) elem(mcid=1) …] …]
        let mut nums: Vec<String> = Vec::new();
        for (pg, _) in pages.iter().enumerate() {
            let mut elems: Vec<(usize, usize)> = structs
                .iter()
                .enumerate()
                .filter(|(_, (_, sp, _))| *sp == pg)
                .map(|(i, (_, _, mcid))| (*mcid as usize, first_struct_elem + i))
                .collect();
            if elems.is_empty() {
                continue;
            }
            elems.sort_by_key(|(m, _)| *m);
            let arr: Vec<String> = elems.iter().map(|(_, id)| format!("{} 0 R", id)).collect();
            nums.push(format!("{} [{}]", pg, arr.join(" ")));
        }
        objs.push(format!("<</Nums [{}]>>", nums.join(" ")).into_bytes());
    }
    // /Info (PDF-07): Title / Author / CreationDate (del .dur) / Producer
    let info_esc = |t: &str| -> String {
        String::from_utf8_lossy(&fonts::pdf_escape(&fonts::winansi_bytes(t))).to_string()
    };
    let mut info = String::from("<</Producer (");
    info.push_str(&info_esc(&format!(
        "Durero {} (Ábada rc.1)",
        env!("CARGO_PKG_VERSION")
    )));
    info.push(')');
    if let Some(t) = &doc.meta.title {
        info.push_str(&format!(
            " /Title {}",
            pdf_utf16_hex(&doc::plain_text_in(t, ctx.values, ctx.labels))
        ));
    }
    if let Some(a) = &doc.meta.author {
        info.push_str(&format!(
            " /Author ({})",
            info_esc(&doc::plain_text_in(a, ctx.values, ctx.labels))
        ));
    }
    if let Some(d) = &doc.meta.date {
        let dt = doc::plain_text_in(d, ctx.values, ctx.labels);
        // fecha del documento si es AAAA-MM-DD → D:AAAAMMDD000000Z (determinista)
        let parts: Vec<&str> = dt.split('-').collect();
        if parts.len() == 3
            && parts.iter().all(|x| x.len() == 2 || x.len() == 4)
            && parts[0].len() == 4
        {
            info.push_str(&format!(
                " /CreationDate (D:{}{}{}000000Z)",
                parts[0], parts[1], parts[2]
            ));
        }
    }
    info.push_str(">>");
    objs.push(info.into_bytes());

    // PDF-10: /OutputIntent con perfil sRGB ICC (objeto aparte con /N 3)
    {
        let icc_profile = icc::srgb_profile();
        let mut icc = Vec::new();
        icc.extend_from_slice(
            format!(
                "<</N 3 /Alternate /DeviceRGB /Filter /FlateDecode /Length {}>>\nstream\n",
                zlib::compress(icc_profile).len()
            )
            .as_bytes(),
        );
        icc.extend_from_slice(&zlib::compress(icc_profile));
        icc.extend_from_slice(b"\nendstream");
        objs.push(icc);
        objs.push(
            format!(
                "<</Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB IEC61966-2.1) /Info (sRGB IEC61966-2.1) /DestOutputProfile {} 0 R>>",
                icc_id
            )
            .into_bytes(),
        );
    }

    // PDF-08: /Metadata XMP (dc:title, dc:creator, xmp:CreateDate del .dur)
    {
        let esc = |t: &str| -> String {
            t.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let title = doc
            .meta
            .title
            .as_ref()
            .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
            .unwrap_or_default();
        let author = doc
            .meta
            .author
            .as_ref()
            .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
            .unwrap_or_default();
        let date = doc
            .meta
            .date
            .as_ref()
            .map(|t| doc::plain_text_in(t, ctx.values, ctx.labels))
            .unwrap_or_default();
        let mut xmp = String::from(
            "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n",
        );
        if !title.is_empty() {
            xmp.push_str(&format!("   <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:title>\n", esc(&title)));
        }
        if !author.is_empty() {
            xmp.push_str(&format!(
                "   <dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>\n",
                esc(&author)
            ));
        }
        // fecha del documento (AAAA-MM-DD → AAAA-MM-DDT00:00:00Z), nunca del reloj
        let parts: Vec<&str> = date.split('-').collect();
        if parts.len() == 3 && parts[0].len() == 4 && parts[1].len() == 2 && parts[2].len() == 2 {
            xmp.push_str(&format!(
                "   <xmp:CreateDate>{}-{}-{}T00:00:00Z</xmp:CreateDate>\n",
                parts[0], parts[1], parts[2]
            ));
            xmp.push_str(&format!(
                "   <xmp:ModifyDate>{}-{}-{}T00:00:00Z</xmp:ModifyDate>\n",
                parts[0], parts[1], parts[2]
            ));
        }
        xmp.push_str(&format!(
            "   <pdf:Producer>Durero {} (Ábada rc.1)</pdf:Producer>\n",
            env!("CARGO_PKG_VERSION")
        ));
        xmp.push_str("  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>\n");
        let bytes = xmp.into_bytes();
        let mut obj = Vec::new();
        obj.extend_from_slice(
            format!(
                "<</Type /Metadata /Subtype /XML /Filter /FlateDecode /Length {}>>\nstream\n",
                zlib::compress(&bytes).len()
            )
            .as_bytes(),
        );
        obj.extend_from_slice(&zlib::compress(&bytes));
        obj.extend_from_slice(b"\nendstream");
        objs.push(obj);
    }

    // ---- serialización --------------------------------------------------------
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
    // /ID determinista: MD5 propio sobre el contenido escrito (sin fecha de reloj)
    let id = md5_hex(&out);
    out.extend_from_slice(
        format!(
            "trailer\n<</Size {} /Root 1 0 R /Info {} 0 R /ID [<{}><{}>]>>\nstartxref\n{}\n%%EOF\n",
            objs.len() + 1,
            info_id,
            id,
            id,
            xref_pos
        )
        .as_bytes(),
    );
    Ok(out)
}

// PDF-10: perfil sRGB v2 micro de Compact-ICC-Profiles (CC0 1.0).
// El binario contiene primarios XYZ, punto blanco y curvas TRC completas.
