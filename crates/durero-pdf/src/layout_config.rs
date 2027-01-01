//! Parámetros de página, paleta y resolución de estilos tipados.

use super::*;

pub(super) fn params(t: Template) -> P {
    match t {
        Template::Article => P {
            geo: Geo {
                page_w: PAGE_W,
                page_h: PAGE_H,
                columns: 1,
                gutter: 0.0,
                ml: 72.0,
                mr: 72.0,
                mt: 84.0,
                mb: 78.0,
            },
            body_font: Font::Helv,
            body_size: 11.0,
            tracking_pt: 0.0,
            lead: 16.0,
            para_gap: 12.0,
            justify: false,
            alignment: None,
            indent_first: false,
            indent_pt: None,
            pal: Pal {
                ink: (0.08, 0.10, 0.13),
                accent: (0.08, 0.10, 0.13),
                soft: (0.36, 0.40, 0.45),
                rule: (0.72, 0.76, 0.80),
            },
            h1: 17.0,
            h2: 13.5,
            h3: 11.5,
            h1_rule: false,
            h1_small_caps: false,
            cover: false,
            drop_cap: false,
            fig_label: "Figura",
            toc: true,
            numbered: true,
            double_space: false,
            ref_hang: false,
            head_rule: false,
            apa: false,
            ieee: false,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::Magazine => P {
            geo: Geo {
                page_w: PAGE_W,
                page_h: PAGE_H,
                columns: 2,
                gutter: 22.0,
                ml: 54.0,
                mr: 54.0,
                mt: 62.0,
                mb: 68.0,
            },
            body_font: Font::Times,
            body_size: 10.5,
            tracking_pt: 0.0,
            lead: 14.2,
            para_gap: 4.5,
            justify: true,
            alignment: None,
            indent_first: false,
            indent_pt: None,
            pal: Pal {
                ink: (0.10, 0.09, 0.08),
                accent: (0.69, 0.13, 0.13),
                soft: (0.42, 0.38, 0.34),
                rule: (0.80, 0.76, 0.70),
            },
            h1: 19.0,
            h2: 12.8,
            h3: 10.8,
            h1_rule: true,
            h1_small_caps: true,
            cover: true,
            drop_cap: true,
            fig_label: "Figura",
            toc: true,
            numbered: true,
            double_space: false,
            ref_hang: false,
            head_rule: false,
            apa: false,
            ieee: false,
            drop_color: Some((0.69, 0.13, 0.13)),
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::Apa => P {
            geo: Geo {
                page_w: PAGE_W,
                page_h: PAGE_H,
                columns: 1,
                gutter: 0.0,
                ml: 72.0,
                mr: 72.0,
                mt: 72.0,
                mb: 72.0,
            },
            body_font: Font::Times,
            body_size: 12.0,
            tracking_pt: 0.0,
            lead: 27.6, // doble espacio
            para_gap: 0.0,
            justify: false,
            alignment: None,
            indent_first: true,
            indent_pt: None,
            pal: Pal {
                ink: (0.0, 0.0, 0.0),
                accent: (0.0, 0.0, 0.0),
                soft: (0.25, 0.25, 0.25),
                rule: (0.55, 0.55, 0.55),
            },
            h1: 12.0,
            h2: 12.0,
            h3: 12.0,
            h1_rule: false,
            h1_small_caps: false,
            cover: false,
            drop_cap: false,
            fig_label: "Figura",
            toc: false,
            numbered: false,
            double_space: true,
            ref_hang: true,
            head_rule: false,
            apa: true,
            ieee: false,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::Ieee => P {
            geo: Geo {
                page_w: PAGE_W,
                page_h: PAGE_H,
                columns: 2,
                gutter: 18.0,
                ml: 44.0,
                mr: 44.0,
                mt: 54.0,
                mb: 56.0,
            },
            body_font: Font::Times,
            body_size: 10.0,
            tracking_pt: 0.0,
            lead: 11.6,
            para_gap: 3.2,
            justify: true,
            alignment: None,
            indent_first: true,
            indent_pt: None,
            pal: Pal {
                ink: (0.0, 0.0, 0.0),
                accent: (0.05, 0.18, 0.42),
                soft: (0.30, 0.30, 0.30),
                rule: (0.60, 0.60, 0.60),
            },
            h1: 10.4,
            h2: 10.0,
            h3: 10.0,
            h1_rule: false,
            h1_small_caps: false,
            cover: false,
            drop_cap: false,
            fig_label: "Fig.",
            toc: false,
            numbered: false,
            double_space: false,
            ref_hang: true,
            head_rule: false,
            apa: false,
            ieee: true,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::Book => P {
            geo: Geo {
                page_w: PAGE_W,
                page_h: PAGE_H,
                columns: 1,
                gutter: 0.0,
                ml: 92.0,
                mr: 92.0,
                mt: 86.0,
                mb: 82.0,
            },
            body_font: Font::Times,
            body_size: 11.2,
            tracking_pt: 0.0,
            lead: 16.4,
            para_gap: 0.0,
            justify: true,
            alignment: None,
            indent_first: true,
            indent_pt: None,
            pal: Pal {
                ink: (0.09, 0.08, 0.07),
                accent: (0.09, 0.08, 0.07),
                soft: (0.36, 0.34, 0.32),
                rule: (0.62, 0.60, 0.57),
            },
            h1: 19.0,
            h2: 13.0,
            h3: 11.4,
            h1_rule: true,
            h1_small_caps: false,
            cover: false,
            drop_cap: true,
            fig_label: "Figura",
            toc: true,
            numbered: true,
            double_space: false,
            ref_hang: false,
            head_rule: true,
            apa: false,
            ieee: false,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::Slides => P {
            geo: Geo {
                page_w: 960.0,
                page_h: 540.0,
                columns: 1,
                gutter: 0.0,
                ml: 64.0,
                mr: 64.0,
                mt: 54.0,
                mb: 52.0,
            },
            body_font: Font::Helv,
            body_size: 24.0,
            tracking_pt: 0.0,
            lead: 34.0,
            para_gap: 16.0,
            justify: false,
            alignment: None,
            indent_first: false,
            indent_pt: None,
            pal: Pal {
                ink: (0.08, 0.12, 0.19),
                accent: (0.12, 0.35, 0.64),
                soft: (0.34, 0.40, 0.48),
                rule: (0.72, 0.79, 0.87),
            },
            h1: 38.0,
            h2: 28.0,
            h3: 22.0,
            h1_rule: true,
            h1_small_caps: false,
            cover: false,
            drop_cap: false,
            fig_label: "Figura",
            toc: false,
            numbered: false,
            double_space: false,
            ref_hang: false,
            head_rule: false,
            apa: false,
            ieee: false,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::PosterA0 => P {
            geo: Geo {
                page_w: 2383.94,
                page_h: 3370.39,
                columns: 1,
                gutter: 0.0,
                ml: 140.0,
                mr: 140.0,
                mt: 150.0,
                mb: 130.0,
            },
            body_font: Font::Helv,
            body_size: 30.0,
            tracking_pt: 0.0,
            lead: 42.0,
            para_gap: 24.0,
            justify: false,
            alignment: None,
            indent_first: false,
            indent_pt: None,
            pal: Pal {
                ink: (0.08, 0.12, 0.19),
                accent: (0.12, 0.35, 0.64),
                soft: (0.34, 0.40, 0.48),
                rule: (0.72, 0.79, 0.87),
            },
            h1: 64.0,
            h2: 48.0,
            h3: 36.0,
            h1_rule: true,
            h1_small_caps: false,
            cover: false,
            drop_cap: false,
            fig_label: "Figura",
            toc: false,
            numbered: false,
            double_space: false,
            ref_hang: false,
            head_rule: false,
            apa: false,
            ieee: false,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::PosterA1 => P {
            geo: Geo {
                page_w: 1683.78,
                page_h: 2383.94,
                columns: 1,
                gutter: 0.0,
                ml: 110.0,
                mr: 110.0,
                mt: 120.0,
                mb: 100.0,
            },
            body_font: Font::Helv,
            body_size: 22.0,
            tracking_pt: 0.0,
            lead: 32.0,
            para_gap: 18.0,
            justify: false,
            alignment: None,
            indent_first: false,
            indent_pt: None,
            pal: Pal {
                ink: (0.08, 0.12, 0.19),
                accent: (0.12, 0.35, 0.64),
                soft: (0.34, 0.40, 0.48),
                rule: (0.72, 0.79, 0.87),
            },
            h1: 48.0,
            h2: 36.0,
            h3: 28.0,
            h1_rule: true,
            h1_small_caps: false,
            cover: false,
            drop_cap: false,
            fig_label: "Figura",
            toc: false,
            numbered: false,
            double_space: false,
            ref_hang: false,
            head_rule: false,
            apa: false,
            ieee: false,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::Letter => P {
            geo: Geo {
                page_w: PAGE_W,
                page_h: PAGE_H,
                columns: 1,
                gutter: 0.0,
                ml: 82.0,
                mr: 82.0,
                mt: 72.0,
                mb: 72.0,
            },
            body_font: Font::Times,
            body_size: 11.5,
            tracking_pt: 0.0,
            lead: 16.5,
            para_gap: 10.0,
            justify: false,
            alignment: None,
            indent_first: false,
            indent_pt: None,
            pal: Pal {
                ink: (0.12, 0.14, 0.17),
                accent: (0.12, 0.28, 0.45),
                soft: (0.34, 0.38, 0.43),
                rule: (0.68, 0.72, 0.76),
            },
            h1: 20.0,
            h2: 13.0,
            h3: 11.5,
            h1_rule: false,
            h1_small_caps: false,
            cover: false,
            drop_cap: false,
            fig_label: "Figura",
            toc: false,
            numbered: false,
            double_space: false,
            ref_hang: false,
            head_rule: true,
            apa: false,
            ieee: false,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
        Template::Memo => P {
            geo: Geo {
                page_w: PAGE_W,
                page_h: PAGE_H,
                columns: 1,
                gutter: 0.0,
                ml: 66.0,
                mr: 66.0,
                mt: 64.0,
                mb: 64.0,
            },
            body_font: Font::Helv,
            body_size: 10.8,
            tracking_pt: 0.0,
            lead: 15.5,
            para_gap: 8.0,
            justify: false,
            alignment: None,
            indent_first: false,
            indent_pt: None,
            pal: Pal {
                ink: (0.10, 0.12, 0.16),
                accent: (0.52, 0.19, 0.12),
                soft: (0.34, 0.37, 0.42),
                rule: (0.74, 0.71, 0.68),
            },
            h1: 21.0,
            h2: 13.0,
            h3: 11.0,
            h1_rule: true,
            h1_small_caps: true,
            cover: false,
            drop_cap: false,
            fig_label: "Figura",
            toc: false,
            numbered: false,
            double_space: false,
            ref_hang: false,
            head_rule: false,
            apa: false,
            ieee: false,
            drop_color: None,
            dark: false,
            background_override: None,
            design: DesignModel::default(),
            section_break: false,
            cover_region: None,
            header_region: None,
            footer_region: None,
        },
    }
}

/// Dimensiones de lienzo del perfil integrado, en puntos PDF.
pub fn default_page_size(template: Template) -> (f64, f64) {
    let geo = params(template).geo;
    (geo.page_w, geo.page_h)
}

/// Márgenes integrados del perfil, en orden superior, derecho, inferior, izquierdo.
pub fn default_page_margins(template: Template) -> [f64; 4] {
    let geo = params(template).geo;
    [geo.mt, geo.mr, geo.mb, geo.ml]
}

/// Columnas y separación integradas del perfil.
pub fn default_body_columns(template: Template) -> (usize, f64) {
    let geo = params(template).geo;
    (geo.columns, geo.gutter)
}

/// Rechaza geometría de `.durt` incompatible con el perfil y flags efectivos antes de emitir.
pub fn validate_style_layout(
    template: Template,
    page_size: Option<(f64, f64)>,
    margin: Option<f64>,
    style: &StyleOverrides,
) -> Result<(), String> {
    let params = resolved_params(template, false, page_size, margin, style);
    let geo = params.geo;
    if !geo.page_w.is_finite() || !geo.page_h.is_finite() || geo.page_w <= 0.0 || geo.page_h <= 0.0
    {
        return Err("el tamaño efectivo de página no es válido".into());
    }
    for (id, region) in &style.layout.regions {
        if let Some([x, y, width, height]) = region.rect_pt {
            if x < 0.0
                || y < 0.0
                || width <= 0.0
                || height <= 0.0
                || x + width > geo.page_w
                || y + height > geo.page_h
            {
                return Err(format!(
                    "region.{id}.rect_pt queda fuera del tamaño de página efectivo"
                ));
            }
        }
    }
    let ornament_ids = style
        .design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("ornament.")?
                .split_once('.')
                .map(|(id, _)| id.to_owned())
        })
        .collect::<std::collections::BTreeSet<_>>();
    for id in ornament_ids {
        if let Some(Value::NumberList(rect)) = style.design.get(&format!("ornament.{id}.rect_pt")) {
            if rect.len() == 4 {
                let [x, y, width, height] = [rect[0], rect[1], rect[2], rect[3]];
                if x < 0.0
                    || y < 0.0
                    || width <= 0.0
                    || height < 0.0
                    || x + width > geo.page_w
                    || y + height > geo.page_h
                {
                    return Err(format!(
                        "ornament.{id}.rect_pt queda fuera del tamaño de página efectivo"
                    ));
                }
            }
        }
    }
    if [geo.ml, geo.mr, geo.mt, geo.mb]
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
        || geo.content_w() <= 0.0
        || geo.page_h - geo.mt - geo.mb <= 0.0
    {
        return Err("la geometría efectiva de la región body no deja área de composición".into());
    }
    Ok(())
}

pub(super) fn resolved_number(style: &ResolvedStyle, property: &str) -> Option<f64> {
    match style.properties.get(property) {
        Some(Value::Number(value)) => Some(*value),
        _ => None,
    }
}

pub(super) fn value_color(value: &Value) -> Option<Color> {
    let Value::String(value) = value else {
        return None;
    };
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    Some(pdf_color(Rgb {
        red: u8::from_str_radix(&hex[0..2], 16).ok()?,
        green: u8::from_str_radix(&hex[2..4], 16).ok()?,
        blue: u8::from_str_radix(&hex[4..6], 16).ok()?,
    }))
}

pub(super) fn pdf_text_align(value: &Value) -> Option<PdfTextAlign> {
    match value {
        Value::String(value) => match value.as_str() {
            "left" | "start" => Some(PdfTextAlign::Left),
            "center" => Some(PdfTextAlign::Center),
            "right" | "end" => Some(PdfTextAlign::Right),
            "justify" => Some(PdfTextAlign::Justify),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn pdf_cell_alignment(align: Option<PdfTextAlign>) -> (Option<Align>, bool) {
    match align {
        Some(PdfTextAlign::Left) => (Some(Align::Left), false),
        Some(PdfTextAlign::Center) => (Some(Align::Center), false),
        Some(PdfTextAlign::Right) => (Some(Align::Right), false),
        Some(PdfTextAlign::Justify) => (Some(Align::Left), true),
        None => (None, false),
    }
}

pub(super) fn design_number(design: &DesignModel, key: &str) -> Option<f64> {
    match design.get(key) {
        Some(Value::Number(value)) => Some(*value),
        _ => None,
    }
}

pub(super) fn design_color(design: &DesignModel, key: &str) -> Option<Color> {
    value_color(design.get(key)?)
}

pub(super) fn resolved_params(
    template: Template,
    dark: bool,
    page_size: Option<(f64, f64)>,
    margin: Option<f64>,
    style: &StyleOverrides,
) -> P {
    let mut params = params(template);
    params.design = style.design.clone();
    if let Some(width) = style.page_width_pt {
        params.geo.page_w = width;
    }
    if let Some(height) = style.page_height_pt {
        params.geo.page_h = height;
    }
    if let Some([top, right, bottom, left]) = style.margins_pt {
        params.geo.mt = top;
        params.geo.mr = right;
        params.geo.mb = bottom;
        params.geo.ml = left;
    }
    params.geo.columns = style
        .layout
        .body_columns
        .map(usize::from)
        .unwrap_or(params.geo.columns);
    params.geo.gutter = style.layout.body_gap_pt.unwrap_or(params.geo.gutter);
    if let Some(body) = style
        .layout
        .regions
        .values()
        .find(|region| region.role == Some(RegionRole::Body))
    {
        if let Some([x, y, width, height]) = body.rect_pt {
            params.geo.ml = x;
            params.geo.mr = params.geo.page_w - x - width;
            params.geo.mt = y;
            params.geo.mb = params.geo.page_h - y - height;
        }
        if let Some(columns) = body.columns {
            params.geo.columns = usize::from(columns);
        }
        if let Some(gap) = body.gap_pt {
            params.geo.gutter = gap;
        }
    }
    if let Some(color) = style.palette.ink {
        params.pal.ink = pdf_color(color);
    }
    if let Some(color) = style.palette.accent {
        params.pal.accent = pdf_color(color);
    }
    if let Some(color) = style.palette.soft {
        params.pal.soft = pdf_color(color);
    }
    if let Some(color) = style.palette.rule {
        params.pal.rule = pdf_color(color);
    }
    for component in ["body", "paragraph"] {
        if let Some(size) = design_number(&style.design, &format!("style.{component}.size_pt")) {
            params.body_size = size;
        }
        if let Some(ratio) =
            design_number(&style.design, &format!("style.{component}.leading_ratio"))
        {
            params.lead = params.body_size * ratio;
        }
        if let Some(gap) =
            design_number(&style.design, &format!("style.{component}.space_after_pt"))
        {
            params.para_gap = gap;
        }
        if let Some(indent) = design_number(&style.design, &format!("style.{component}.indent_pt"))
        {
            params.indent_pt = Some(indent);
            params.indent_first = indent > 0.0;
        }
        if let Some(align) = style
            .design
            .get(&format!("style.{component}.align"))
            .and_then(pdf_text_align)
        {
            params.justify = matches!(align, PdfTextAlign::Justify);
            params.alignment = Some(align);
        }
        if let Some(color) = design_color(&style.design, &format!("style.{component}.color")) {
            params.pal.ink = color;
        }
    }
    for (component, field) in [
        ("h1", &mut params.h1),
        ("h2", &mut params.h2),
        ("h3", &mut params.h3),
    ] {
        if let Some(size) = design_number(&style.design, &format!("style.{component}.size_pt")) {
            *field = size;
        }
    }
    if let Some(color) = design_color(&style.design, "style.h1.color") {
        params.pal.accent = color;
    }
    if let Some(color) = design_color(&style.design, "style.figure-caption.color") {
        params.pal.soft = color;
    }
    params.background_override = style
        .palette
        .background
        .map(pdf_color)
        .or_else(|| design_color(&style.design, "style.page.background"));
    params.section_break = style.layout.flow == Some(LayoutFlow::SectionBreak);
    for region in style.layout.regions.values() {
        let Some(rect) = region.rect_pt else { continue };
        match region.role {
            Some(RegionRole::Cover) => params.cover_region = Some(rect),
            Some(RegionRole::Header) => params.header_region = Some(rect),
            Some(RegionRole::Footer) => params.footer_region = Some(rect),
            Some(RegionRole::Body) | None => {}
        }
    }
    if params.cover_region.is_some() {
        params.cover = true;
    }

    // Flags escritos tienen prioridad sobre las dimensiones y márgenes `.durt`.
    if let Some((width, height)) = page_size {
        params.geo.page_w = width;
        params.geo.page_h = height;
    }
    if let Some(margin) = margin {
        params.geo.ml = margin;
        params.geo.mr = margin;
        params.geo.mt = margin;
        params.geo.mb = margin;
    }
    if dark {
        params.dark = true;
        params.pal = Pal {
            ink: (0.90, 0.93, 0.97),
            accent: (0.36, 0.67, 0.98),
            soft: (0.69, 0.75, 0.83),
            rule: (0.34, 0.42, 0.52),
        };
    }
    params
}

pub(super) fn cover_geo(params: &P) -> Geo {
    if let Some([x, y, width, height]) = params.cover_region {
        Geo {
            page_w: params.geo.page_w,
            page_h: params.geo.page_h,
            columns: 1,
            gutter: 0.0,
            ml: x,
            mr: params.geo.page_w - x - width,
            mt: y,
            mb: params.geo.page_h - y - height,
        }
    } else {
        Geo {
            page_w: params.geo.page_w,
            page_h: params.geo.page_h,
            columns: 1,
            gutter: 0.0,
            ml: params.geo.ml,
            mr: params.geo.mr,
            mt: params.geo.mt,
            mb: params.geo.mb,
        }
    }
}

pub(super) fn hex_of(c: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c.0 * 255.0).round() as u8,
        (c.1 * 255.0).round() as u8,
        (c.2 * 255.0).round() as u8
    )
}

// ============================================================================
// flujo: segmentos, palabras, líneas
// ============================================================================
