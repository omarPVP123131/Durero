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
pub mod fonts;
pub mod hyphen;
pub mod img;
pub mod mathset;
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
        Font::TemplateHeading => Some(1),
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
            Font::TemplateHeading => &self.heading,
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
    h1_upper: bool,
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

fn params(t: Template) -> P {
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
            h1_upper: false,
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
            h1_upper: true,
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
            h1_upper: false,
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
            h1_upper: false,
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
            h1_upper: false,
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
            h1_upper: false,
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
            h1_upper: false,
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
            h1_upper: false,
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
            h1_upper: false,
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
            h1_upper: true,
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

fn resolved_number(style: &ResolvedStyle, property: &str) -> Option<f64> {
    match style.properties.get(property) {
        Some(Value::Number(value)) => Some(*value),
        _ => None,
    }
}

fn value_color(value: &Value) -> Option<Color> {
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

fn pdf_text_align(value: &Value) -> Option<PdfTextAlign> {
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

fn pdf_cell_alignment(align: Option<PdfTextAlign>) -> (Option<Align>, bool) {
    match align {
        Some(PdfTextAlign::Left) => (Some(Align::Left), false),
        Some(PdfTextAlign::Center) => (Some(Align::Center), false),
        Some(PdfTextAlign::Right) => (Some(Align::Right), false),
        Some(PdfTextAlign::Justify) => (Some(Align::Left), true),
        None => (None, false),
    }
}

fn design_number(design: &DesignModel, key: &str) -> Option<f64> {
    match design.get(key) {
        Some(Value::Number(value)) => Some(*value),
        _ => None,
    }
}

fn design_color(design: &DesignModel, key: &str) -> Option<Color> {
    value_color(design.get(key)?)
}

fn resolved_params(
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

fn cover_geo(params: &P) -> Geo {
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

fn hex_of(c: Color) -> String {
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
    style_within: Option<String>,
    style_occurrence: u32,
    style_is_last: bool,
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
        style_within: source.style_within.clone(),
        style_occurrence: source.style_occurrence,
        style_is_last: source.style_is_last,
    }
}

#[derive(Clone)]
enum Seg {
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
}

#[derive(Clone)]
struct LineLay {
    spans: Vec<(f64, Seg)>,
    h: f64,
}

#[derive(Clone)]
struct FootNote {
    num: u32,
    text: String,
}

fn seg_w(ctx: &Ctx, seg: &Seg) -> f64 {
    match seg {
        Seg::Txt { text, font, size } => fonts::text_w(text, *size, *font),
        Seg::Math { node, size } => mathset::inline_width(node, ctx.values, *size, &ctx.mf),
        Seg::Note { n, size } => fonts::text_w(&format!("[{}]", n), *size, Font::Helv),
        Seg::Link {
            text, font, size, ..
        } => fonts::text_w(text, *size, *font),
        Seg::Ref {
            text, font, size, ..
        } => fonts::text_w(text, *size, *font),
    }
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
        });
        c.segs.push(seg);
        c.w += w;
    }
    fn add_text(&mut self, text: &str, font: Font, size: f64) {
        let mut first = true;
        for part in text.split(' ') {
            if !first {
                self.close();
            }
            first = false;
            if part.is_empty() {
                continue;
            }
            let w = fonts::text_w(part, size, font);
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
            Inline::Text(t) => sink.add_text(t, font, size),
            Inline::Code(c) => {
                let cs = size * 0.92;
                let code_font = ctx.mono_font.unwrap_or(Font::Helv);
                let w = fonts::text_w(c, cs, code_font);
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
                sink.add_text(&shown, font, size);
            }
            Inline::Ref { label, .. } => {
                let shown = ctx
                    .labels
                    .get(label)
                    .cloned()
                    .unwrap_or_else(|| format!("\u{ab}{label}\u{bb}"));
                let w = fonts::text_w(&shown, size, font);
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
                let w = fonts::text_w(&format!("[{}]", n), ns, Font::Helv);
                sink.add(Seg::Note { n, size: ns }, w);
            }
            Inline::Cite { key, locator, .. } => {
                let shown = doc::cite_display(key, locator, ctx.template, ctx.numbering, &ctx.refs);
                sink.add_text(&shown, font, size);
            }
        }
    }
}

/// Rompe un flujo en líneas del ancho dado. Con `justify`, reparte el sobrante
/// entre los huecos (tope de 2 espacios por hueco, como un `\spaceskip` con
/// tolerancia) — la última línea nunca se estira.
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
        let extra = if justify && gaps > 0 {
            ((line_w - cur_w) / gaps as f64).clamp(0.0, space_w * 2.0)
        } else {
            0.0
        };
        let mut spans: Vec<(f64, Seg)> = Vec::new();
        let mut x = 0.0f64;
        for (i, w) in cur.iter().enumerate() {
            for seg in &w.segs {
                let sw = seg_w(ctx, seg);
                spans.push((x, seg.clone()));
                x += sw;
            }
            if i + 1 < cur.len() {
                x += space_w + extra;
            }
        }
        LineLay { spans, h: lead }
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
        let dash_w = fonts::text_w("-", size, font);
        let mut best: Option<usize> = None;
        for &p in &pts {
            let head = &full[..p];
            let hw = fonts::text_w(head, size, font) + dash_w;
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
            w: fonts::text_w(head, size, font) + dash_w,
            chars: None,
        };
        hw_word.segs.push(dash);
        let tail_word = Word {
            segs: vec![Seg::Txt {
                text: tail.to_string(),
                font,
                size,
            }],
            w: fonts::text_w(tail, size, font),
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

    for w in words {
        let gap = if cur.is_empty() { 0.0 } else { space_w };
        let line_w = width_of(out.len());
        if !cur.is_empty() && cur_w + gap + w.w > line_w {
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

    // TIP-11: control de la línea final huérfana (runt). Si la última línea se
    // queda con una sola palabra y la anterior tiene ≥ 3, se le pasa la última
    // palabra de la anterior y se rehacen las dos.
    if lines_words.len() >= 2 {
        let last = lines_words.len() - 1;
        let runt = lines_words[last].len() <= 1;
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
        gap: f64,
        color: Option<Color>,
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

fn starts_with_refs(inls: &[Inline]) -> bool {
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
fn push_lines(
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
fn push_lines_tag(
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
    for (i, mut l) in lines.into_iter().enumerate() {
        let xo = if i == 0 { x_off + first_line_x } else { x_off };
        if xo != 0.0 {
            for (x, _) in l.spans.iter_mut() {
                *x += xo;
            }
        }
        out.push(El::Line {
            spans: l.spans,
            h: l.h,
            size,
            gap: if i + 1 == n { gap_last } else { 0.0 },
            color,
            drop: if i == 0 { drop.clone() } else { None },
            tag,
        });
    }
}

fn heading_els(out: &mut Out, ctx: &Ctx, h: &doc::Heading) {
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
        });
    let mut title = doc::plain_text_in(&h.content, ctx.values, ctx.labels);
    if p.numbered {
        if let Some(n) = &h.number {
            title = format!("{}  {}", n, title);
        }
    }
    if p.h1_upper && h.level == 1 {
        title = title.to_uppercase();
    }
    let bold = ctx
        .heading_font
        .unwrap_or_else(|| p.body_font.family_bold());
    let italic = ctx
        .heading_font
        .unwrap_or_else(|| p.body_font.family_italic());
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
            p.body_font.family_bold()
        } else {
            p.body_font.family_regular()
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
    let mut sink = WordSink::new();
    // los encabezados van en plano (sin notas al pie)
    let mut no_notes = Vec::new();
    walk_inlines(ctx, &h.content, font, size, &mut sink, &mut no_notes);
    sink.close();
    let mut words = sink.words;
    if p.numbered || title != doc::plain_text_in(&h.content, ctx.values, ctx.labels) {
        // el título con su número/case: reconstruido como texto plano
        let mut s2 = WordSink::new();
        s2.add_text(&title, font, size);
        s2.close();
        words = s2.words;
    }
    let mut lines = break_lines(
        ctx,
        &words,
        col_w,
        lead,
        false,
        fonts::text_w(" ", size, font),
    );
    if h.level == 1 && p.ieee {
        // IEEE: el título de sección va centrado y en versalitas
        let mut s2 = WordSink::new();
        s2.add_text(&title.to_uppercase(), font, size);
        s2.close();
        lines = break_lines(
            ctx,
            &s2.words,
            col_w,
            lead,
            false,
            fonts::text_w(" ", size, font),
        );
    }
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

fn paragraph_els(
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
fn paragraph_els_in_region(
    out: &mut Out,
    ctx: &Ctx,
    notes: &mut Vec<FootNote>,
    para: &doc::Paragraph,
    drop_cap: bool,
    font_override: Option<Font>,
    x_offset: f64,
    width: f64,
) {
    let mut local_params = ctx.p.clone();
    let paragraph_label = para.theorem.as_ref().and_then(|mark| mark.label.as_deref());
    let paragraph_style = local_params.design.resolve_style(StyleContext {
        component: "paragraph",
        label: paragraph_label,
        heading_level: None,
        within: ctx.style_within.as_deref(),
        occurrence: ctx.style_occurrence,
        is_last: ctx.style_is_last,
    });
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
    if let Some(color) = paragraph_style
        .properties
        .get("color")
        .and_then(value_color)
    {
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
    let space_w = fonts::text_w(" ", p.body_size, body_font);

    // ---- capitular: se decide antes de romper, porque estrecha 2 líneas -----
    let mut drop: Option<DropCap> = None;
    let mut narrow: Vec<f64> = Vec::new();
    if drop_cap && !is_refs {
        if let Some(Seg::Txt { text, .. }) = words[0].segs.first_mut() {
            let mut chars = text.chars();
            if let Some(c0) = chars.next() {
                if c0.is_alphanumeric() {
                    let rest: String = chars.collect();
                    let cap_size = p.body_size * 2.9;
                    let cap_font = body_font.family_bold();
                    let cap_w = fonts::text_w(&c0.to_string(), cap_size, cap_font);
                    let cw = fonts::text_w(&c0.to_string(), p.body_size, body_font.family_bold());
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

    let mut lines = break_lines_narrow(ctx, &words, col_w, p.lead, p.justify, space_w, &narrow);
    if lines.is_empty() {
        return;
    }
    let mut first_x = 0.0f64;
    if let Some(d) = &drop {
        // la capitular ocupa 2 líneas: las dos primeras se sangran a su derecha
        first_x = fonts::text_w(&d.text, d.size, d.font) + 3.5;
        // la capitular asoma por encima de la línea: se baja la línea lo justo
        let shift = (d.size * 0.74 - p.body_size * 0.86).max(0.0);
        out.vspace(shift);
        if lines.len() > 1 {
            for (x, _) in lines[1].spans.iter_mut() {
                *x += first_x;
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
        None,
        drop,
        first_x,
    );
}

fn code_block_els(out: &mut Out, ctx: &Ctx, code: &doc::CodeBlock) {
    let font = ctx.mono_font.unwrap_or(Font::Courier);
    let size = (ctx.p.body_size * 0.9).clamp(8.0, 10.0);
    let width = ctx.p.geo.col_w() - 16.0;
    let line_height = size * 1.35;
    out.vspace(4.0);
    let mut rendered_any = false;
    for source_line in code.code.split('\n') {
        let expanded = source_line.replace('\t', "    ");
        let mut chunk = String::new();
        let mut chunk_width = 0.0;
        let mut chunks = Vec::new();
        for ch in expanded.chars() {
            let char_width = fonts::text_w(&ch.to_string(), size, font);
            if !chunk.is_empty() && chunk_width + char_width > width {
                chunks.push(std::mem::take(&mut chunk));
                chunk_width = 0.0;
            }
            chunk.push(ch);
            chunk_width += char_width;
        }
        if !chunk.is_empty() || chunks.is_empty() {
            chunks.push(chunk);
        }
        for text in chunks {
            let seg = if text.is_empty() {
                Vec::new()
            } else {
                vec![(0.0, Seg::Txt { text, font, size })]
            };
            out.push(El::Line {
                spans: seg,
                h: line_height,
                size,
                gap: 0.0,
                color: Some(ctx.p.pal.ink),
                drop: None,
                tag: Tag::P,
            });
            rendered_any = true;
        }
    }
    if !rendered_any {
        out.push(El::Line {
            spans: Vec::new(),
            h: line_height,
            size,
            gap: 0.0,
            color: Some(ctx.p.pal.ink),
            drop: None,
            tag: Tag::P,
        });
    }
    out.vspace(6.0);
}

fn semantic_text_box_els(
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
    out.vspace(3.0);
    out.rule(0.0, width, 0.7, ctx.p.pal.accent);
    out.vspace(3.0);
    if let Some(title) = title {
        let para = doc::Paragraph {
            content: vec![Inline::Bold(title.to_vec())],
            theorem: None,
            span: span.clone(),
        };
        paragraph_els_in_region(out, ctx, notes, &para, false, None, indent, width - indent);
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
        paragraph_els_in_region(out, ctx, notes, &para, false, None, indent, width - indent);
    }
    out.vspace(2.0);
    out.rule(0.0, width, 0.7, ctx.p.pal.accent);
    out.vspace(5.0);
}

fn list_els(out: &mut Out, ctx: &Ctx, notes: &mut Vec<FootNote>, l: &doc::ListBlock) {
    let p = ctx.p;
    let col_w = p.geo.col_w();
    let space_w = fonts::text_w(" ", p.body_size, p.body_font);
    for (k, item) in l.items.iter().enumerate() {
        let marker = if l.ordered {
            format!("{}.", k + 1)
        } else {
            "•".to_string()
        };
        let mfont = if l.ordered { p.body_font } else { Font::Helv };
        let mw = fonts::text_w(&marker, p.body_size, mfont) + 5.0;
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
                gap: if i + 1 == n { 2.5 } else { 0.0 },
                color: (p.design.version == 2).then_some(p.pal.ink),
                drop: None,
                tag: Tag::P,
            });
        }
    }
    out.vspace(3.0);
}

fn math_els(out: &mut Out, ctx: &Ctx, m: &doc::MathBlock) {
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

fn numeric_parts(s: &str) -> Option<(&str, &str)> {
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

fn table_els(out: &mut Out, ctx: &Ctx, t: &doc::TableBlock, occurrences: TableOccurrences) {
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
    let head_font = resolved_number(&table_head_style, "weight")
        .map(|weight| if weight >= 600.0 { bold_font } else { regular })
        .unwrap_or(bold_font);
    let head_size = resolved_number(&table_head_style, "size_pt").unwrap_or(size);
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
                    decimal_left[c] = decimal_left[c].max(fonts::text_w(whole, row_size, row_font));
                }
            }
        }
    }

    // reparto water-fill de anchos
    let mut natural = vec![0.0f64; ncol];
    for (c, h) in header_txt.iter().enumerate() {
        natural[c] = fonts::text_w(h, head_size, head_font);
    }
    for (row_index, row) in rows_txt.iter().enumerate() {
        let row_style = &row_styles[row_index];
        let row_size = resolved_number(row_style, "size_pt").unwrap_or(size);
        let row_font = resolved_number(row_style, "weight")
            .map(|weight| if weight >= 600.0 { bold_font } else { regular })
            .unwrap_or(regular);
        for (c, cell) in row.iter().enumerate() {
            natural[c] = natural[c].max(fonts::text_w(cell, row_size, row_font));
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
                    row_align: Option<Align>,
                    row_justify: bool,
                    out: &mut Out,
                    _no_notes: &mut Vec<FootNote>| {
        let row_line_h = text_size + 3.0;
        let row_space_w = fonts::text_w(" ", text_size, font);
        let wrapped: Vec<Vec<LineLay>> = cells
            .iter()
            .enumerate()
            .map(|(c, cell)| {
                let mut sink = WordSink::new();
                sink.add_text(cell, font, text_size);
                sink.close();
                break_lines(
                    ctx,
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
                        .map(|(sx, s)| *sx + seg_w(ctx, s))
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
                                        (decimal_left[c] - fonts::text_w(whole, text_size, font))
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
            out.push(El::Line {
                spans,
                h: row_line_h,
                size: text_size,
                gap: if li + 1 == nlines { 2.0 } else { 0.0 },
                color: row_color,
                drop: None,
                tag: if bold { Tag::TH } else { Tag::TD },
            });
        }
    };
    out.push(El::TableHeaderStart);
    emit_row(
        &header_txt,
        true,
        head_font,
        head_size,
        Some(head_color),
        head_align,
        head_justify,
        out,
        &mut no_notes,
    );
    out.rule(0.0, col_w, 0.5, p.pal.rule);
    out.push(El::TableBodyStart);
    for (index, row) in rows_txt.iter().enumerate() {
        let row_style = &row_styles[index];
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
            row_align,
            row_justify,
            out,
            &mut no_notes,
        );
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
}

fn figure_els(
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
                        fonts::text_w(" ", cap_size, font),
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
            .unwrap_or_else(|| ctx.caption_font.unwrap_or(p.body_font));
        let bfont = ctx
            .caption_font
            .unwrap_or_else(|| p.body_font.family_bold());
        let space_w = fonts::text_w(" ", cap_size, caption_font);
        let mut words: Vec<Word> = Vec::new();
        {
            let lw = fonts::text_w(&label, cap_size, bfont);
            words.push(Word {
                segs: vec![Seg::Txt {
                    text: label.clone(),
                    font: bfont,
                    size: cap_size,
                }],
                w: lw,
                chars: None,
            });
        }
        let mut rest = words_of(ctx, &cap_inls, caption_font, cap_size, notes);
        if let Some(first) = rest.first_mut() {
            let sw = fonts::text_w(" ", cap_size, caption_font);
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
                gap: if i + 1 == n {
                    resolved_number(&figure_text_style, "space_after_pt")
                        .unwrap_or(p.para_gap + 5.0)
                } else {
                    0.0
                },
                color: caption_color,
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

fn cover_els(doc: &Document, ctx: &Ctx, numbering: &Numbering, extra: Vec<El>) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    out.vspace(22.0);
    // cejilla de revista
    {
        let mut s = WordSink::new();
        let t = "INFORME VERIFICADO";
        s.add(
            Seg::Txt {
                text: t.to_string(),
                font: Font::HelvBold,
                size: 8.0,
            },
            fonts::text_w(t, 8.0, Font::HelvBold),
        );
        s.close();
        let lines = break_lines(
            ctx,
            &s.words,
            cw,
            11.0,
            false,
            fonts::text_w(" ", 8.0, Font::Helv),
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
    out.vspace(8.0);
    out.rule(0.0, cw, 0.8, p.pal.ink);
    out.vspace(16.0);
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
        let title_font = resolved_number(&title_style, "weight")
            .map(|weight| {
                if weight >= 600.0 {
                    Font::TimesBold
                } else {
                    Font::Times
                }
            })
            .unwrap_or_else(|| ctx.heading_font.unwrap_or(Font::TimesBold));
        let mut size = resolved_number(&title_style, "size_pt").unwrap_or(44.0f64);
        let title_color = title_style
            .properties
            .get("color")
            .and_then(value_color)
            .unwrap_or(p.pal.ink);
        let title_leading = resolved_number(&title_style, "leading_ratio").unwrap_or(1.06);
        let title_alignment = title_style.properties.get("align").and_then(pdf_text_align);
        loop {
            let mut s = WordSink::new();
            s.add_text(&title.to_uppercase(), title_font, size);
            s.close();
            let words = s.words.clone();
            let mut lines = break_lines(
                ctx,
                &words,
                cw,
                size * title_leading,
                false,
                fonts::text_w(" ", size, title_font),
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
                            .map(|(x, span)| *x + seg_w(ctx, span))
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
        let t = by.join(" · ").to_uppercase();
        let size = resolved_number(&byline_style, "size_pt").unwrap_or(9.6);
        let font = if resolved_number(&byline_style, "weight").is_some_and(|weight| weight < 600.0)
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
            fonts::text_w(&t, size, font),
        );
        s.close();
        let mut lines = break_lines(
            ctx,
            &s.words,
            cw,
            resolved_number(&byline_style, "leading_ratio").unwrap_or(14.0 / 9.6) * size,
            false,
            fonts::text_w(" ", size, font),
        );
        if matches!(alignment, Some(PdfTextAlign::Center | PdfTextAlign::Right)) {
            let center = matches!(alignment, Some(PdfTextAlign::Center));
            for line in &mut lines {
                let width = line
                    .spans
                    .iter()
                    .map(|(x, segment)| *x + seg_w(ctx, segment))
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
        let toc_title_size = resolved_number(&toc_style, "size_pt").unwrap_or(8.2);
        let toc_color = toc_style
            .properties
            .get("color")
            .and_then(value_color)
            .unwrap_or(p.pal.accent);
        let t = "EN ESTE NÚMERO";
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
            fonts::text_w(t, toc_title_size, toc_title_font),
        );
        s.close();
        let toc_leading = resolved_number(&toc_style, "leading_ratio").unwrap_or(12.0 / 8.2);
        let mut lines = break_lines(
            ctx,
            &s.words,
            cw,
            toc_title_size * toc_leading,
            false,
            fonts::text_w(" ", toc_title_size, toc_title_font),
        );
        if let Some(align) = toc_style.properties.get("align").and_then(pdf_text_align) {
            if matches!(align, PdfTextAlign::Center | PdfTextAlign::Right) {
                let center = matches!(align, PdfTextAlign::Center);
                for line in &mut lines {
                    let used = line
                        .spans
                        .iter()
                        .map(|(x, segment)| *x + seg_w(ctx, segment))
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
        let half = toc.len().div_ceil(2);
        for (i, e) in toc.iter().enumerate() {
            let colx = if i < half { 0.0 } else { cw / 2.0 + 12.0 };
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
            out.push(El::Line {
                spans: vec![(
                    colx,
                    Seg::Txt {
                        text: entry,
                        font,
                        size,
                    },
                )],
                h: size * 1.64,
                size,
                gap: 0.0,
                color: Some(
                    toc_style
                        .properties
                        .get("color")
                        .and_then(value_color)
                        .unwrap_or(if e.level == 1 { p.pal.ink } else { p.pal.soft }),
                ),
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
            fonts::text_w(&note, 7.4, Font::HelvItalic),
        );
        s.close();
        let lines = break_lines(
            ctx,
            &s.words,
            cw,
            10.5,
            false,
            fonts::text_w(" ", 7.4, Font::Helv),
        );
        push_lines(&mut out, lines, 7.4, 0.0, 0.0, Some(p.pal.soft), None, 0.0);
    }
    out.els
}

/// Cabecera de la primera página para `article`: título, línea de autor y TOC.
fn article_head_els(doc: &Document, ctx: &Ctx, numbering: &Numbering) -> Vec<El> {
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
        let size = 24.0;
        let title_font = ctx.heading_font.unwrap_or(Font::HelvBold);
        let mut s = WordSink::new();
        s.add_text(&title, title_font, size);
        s.close();
        let lines = break_lines(
            ctx,
            &s.words,
            cw,
            size * 1.16,
            false,
            fonts::text_w(" ", size, title_font),
        );
        push_lines(&mut out, lines, size, 0.0, 6.0, None, None, 0.0);
    }
    let mut by = Vec::new();
    if let Some(a) = &doc.meta.author {
        by.push(doc::plain_text_in(a, ctx.values, ctx.labels));
    }
    if let Some(d) = &doc.meta.date {
        by.push(doc::plain_text_in(d, ctx.values, ctx.labels));
    }
    if !by.is_empty() {
        let mut s = WordSink::new();
        let t = by.join(" · ");
        s.add(
            Seg::Txt {
                text: t.clone(),
                font: Font::Helv,
                size: 10.5,
            },
            fonts::text_w(&t, 10.5, Font::Helv),
        );
        s.close();
        let lines = break_lines(
            ctx,
            &s.words,
            cw,
            13.5,
            false,
            fonts::text_w(" ", 10.5, Font::Helv),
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
        let mut s = WordSink::new();
        s.add(
            Seg::Txt {
                text: "Índice".to_string(),
                font: Font::HelvBold,
                size: 13.5,
            },
            fonts::text_w("Índice", 13.5, Font::HelvBold),
        );
        s.close();
        let lines = break_lines(ctx, &s.words, cw, 17.0, false, 3.0);
        push_lines(&mut out, lines, 13.5, 0.0, 4.0, None, None, 0.0);
        for e in &numbering.toc {
            let indent = 14.0 * (e.level.saturating_sub(1) as f64);
            let ttl = doc::plain_text_in(&e.title, ctx.values, ctx.labels);
            let entry = format!("{}  {}", e.number, ttl);
            let w = fonts::text_w(&entry, 10.0, Font::Helv);
            let _ = w;
            out.push(El::Line {
                spans: vec![(
                    indent,
                    Seg::Txt {
                        text: entry,
                        font: Font::Helv,
                        size: 10.0,
                    },
                )],
                h: 15.0,
                size: 10.0,
                gap: 0.0,
                color: None,
                drop: None,
                tag: Tag::P,
            });
        }
        out.vspace(12.0);
    }
    out.els
}

/// Cabecera APA: título centrado negrita, autor y afiliación/fecha centrados.
fn apa_head_els(doc: &Document, ctx: &Ctx) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    let center_text = |txt: &str, font: Font, size: f64, lead: f64, gap: f64, out: &mut Out| {
        let mut s = WordSink::new();
        s.add_text(txt, font, size);
        s.close();
        let words = s.words;
        let sw = fonts::text_w(" ", size, font);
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
fn ieee_head_els(doc: &Document, ctx: &Ctx) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    let center_text = |txt: &str, font: Font, size: f64, lead: f64, gap: f64, out: &mut Out| {
        let mut s = WordSink::new();
        s.add_text(txt, font, size);
        s.close();
        let sw = fonts::text_w(" ", size, font);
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
fn book_head_els(doc: &Document, ctx: &Ctx) -> Vec<El> {
    let p = ctx.p;
    let cw = p.geo.content_w();
    let mut out = Out::new();
    let center_text = |txt: &str, font: Font, size: f64, lead: f64, gap: f64, out: &mut Out| {
        let mut s = WordSink::new();
        s.add_text(txt, font, size);
        s.close();
        let sw = fonts::text_w(" ", size, font);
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

fn book_toc_els(_doc: &Document, ctx: &Ctx, numbering: &Numbering) -> Vec<El> {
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
        fonts::text_w("Índice", 15.0, Font::TimesBold),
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
            gap: 0.0,
            color: None,
            drop: None,
            tag: Tag::P,
        });
    }
    out.vspace(10.0);
    out.els
}

// ============================================================================
// paginación
// ============================================================================

#[derive(Clone)]
enum PK {
    Line {
        spans: Vec<(f64, Seg)>,
        size: f64,
        color: Option<Color>,
        drop: Option<DropCap>,
        tag: Tag,
    },
    Math(MathEl),
    Img {
        idx: usize,
        w: f64,
        h: f64,
    },
    Rect {
        w: f64,
        h: f64,
        color: Color,
    },
}

#[derive(Clone)]
struct Placed {
    x: f64,
    y: f64, // línea base (texto/math) o borde superior (img/rect)
    kind: PK,
}

struct Page {
    placed: Vec<Placed>,
    bg: Option<Color>,
    cover: bool,
    reserve: f64,
}

impl Page {
    fn new() -> Page {
        Page {
            placed: Vec::new(),
            bg: None,
            cover: false,
            reserve: 0.0,
        }
    }
}

struct Cursor {
    page: usize,
    col: usize,
    y: f64,
}

/// Posición de un ancla tras paginar (para `{ref}` y bookmarks, RFC-0007).
#[derive(Clone, Copy)]
struct AnchorPos {
    page: usize,
    col: usize,
    y: f64,
}

fn replay_table_header(header: &[El], pages: &mut [Page], cur: &mut Cursor, geo: Geo) {
    let colx = geo.col_x(cur.col);
    for el in header {
        match el {
            El::VSpace(v) => cur.y -= v,
            El::Rule {
                x,
                w,
                h,
                color,
                gap,
            } => {
                pages[cur.page].placed.push(Placed {
                    x: colx + x,
                    y: cur.y - h,
                    kind: PK::Rect {
                        w: *w,
                        h: *h,
                        color: *color,
                    },
                });
                cur.y -= h + gap;
            }
            El::Line {
                spans,
                h,
                size,
                gap,
                color,
                drop,
                tag,
            } => {
                let baseline = cur.y - size * 0.86;
                pages[cur.page].placed.push(Placed {
                    x: colx,
                    y: baseline,
                    kind: PK::Line {
                        spans: spans.clone(),
                        size: *size,
                        color: *color,
                        drop: drop.clone(),
                        tag: *tag,
                    },
                });
                cur.y -= h + gap;
            }
            _ => {}
        }
    }
}

fn paginate(
    flows: &[Flow],
    reserve: &BTreeMap<usize, f64>,
    note_page: &mut BTreeMap<u32, usize>,
    anchors: &mut BTreeMap<String, AnchorPos>,
) -> Vec<Page> {
    note_page.clear();
    anchors.clear();
    let mut pages: Vec<Page> = Vec::new();
    for flow in flows {
        let mut table_header: Vec<El> = Vec::new();
        let mut collecting_table_header = false;
        let mut in_table_body = false;
        if flow.new_page_before || pages.is_empty() {
            let mut pg = Page::new();
            pg.bg = flow.bg;
            pg.cover = flow.cover;
            pages.push(pg);
        }
        let geo = flow.geo;
        let top_first = flow.top.unwrap_or(geo.page_h - geo.mt);
        let start_page = pages.len() - 1;
        let mut cur = Cursor {
            page: start_page,
            col: 0,
            y: top_first,
        };
        let mut spanning_columns = false;
        let mut span_columns: Option<(usize, usize)> = None;
        let mut column_floor = BTreeMap::<(usize, usize), f64>::new();
        let page_top_of = |cur_page: usize| -> f64 {
            if cur_page == start_page {
                top_first
            } else {
                geo.page_h - geo.mt
            }
        };

        for el in &flow.els {
            match el {
                El::ColumnStart(column) => {
                    let target = usize::from(*column).saturating_sub(1);
                    match target.cmp(&cur.col) {
                        std::cmp::Ordering::Less => {
                            let mut pg = Page::new();
                            pg.bg = flow.bg;
                            pg.cover = flow.cover;
                            pages.push(pg);
                            cur.page = pages.len() - 1;
                            cur.col = target;
                            cur.y = page_top_of(cur.page);
                        }
                        std::cmp::Ordering::Greater => {
                            cur.col = target;
                            cur.y = column_floor
                                .get(&(cur.page, target))
                                .copied()
                                .unwrap_or_else(|| page_top_of(cur.page));
                        }
                        std::cmp::Ordering::Equal => {}
                    }
                    continue;
                }
                El::ColumnSpanStart => {
                    if cur.col > 0 {
                        let mut pg = Page::new();
                        pg.bg = flow.bg;
                        pg.cover = flow.cover;
                        pages.push(pg);
                        cur.page = pages.len() - 1;
                        cur.col = 0;
                        cur.y = page_top_of(cur.page);
                    }
                    let last = geo.columns.saturating_sub(1);
                    span_columns = Some((0, last));
                    spanning_columns = geo.columns > 1;
                    continue;
                }
                El::ColumnSpanRangeStart { column, span } => {
                    let first = usize::from(*column).saturating_sub(1);
                    match first.cmp(&cur.col) {
                        std::cmp::Ordering::Less => {
                            let mut pg = Page::new();
                            pg.bg = flow.bg;
                            pg.cover = flow.cover;
                            pages.push(pg);
                            cur.page = pages.len() - 1;
                            cur.col = first;
                            cur.y = page_top_of(cur.page);
                        }
                        std::cmp::Ordering::Greater => {
                            cur.col = first;
                            cur.y = column_floor
                                .get(&(cur.page, first))
                                .copied()
                                .unwrap_or_else(|| page_top_of(cur.page));
                        }
                        std::cmp::Ordering::Equal => {}
                    }
                    let last = first
                        .saturating_add(usize::from(*span).max(1))
                        .min(geo.columns)
                        .saturating_sub(1);
                    span_columns = Some((first, last));
                    spanning_columns = last > first;
                    continue;
                }
                El::ColumnSpanEnd => {
                    spanning_columns = false;
                    let (first, last) = span_columns
                        .take()
                        .unwrap_or((0, geo.columns.saturating_sub(1)));
                    for column in first..=last {
                        column_floor.insert((cur.page, column), cur.y);
                    }
                    cur.col = first;
                    continue;
                }
                El::TableHeaderStart => {
                    table_header.clear();
                    collecting_table_header = true;
                    in_table_body = false;
                    continue;
                }
                El::TableBodyStart => {
                    collecting_table_header = false;
                    in_table_body = true;
                    continue;
                }
                El::TableEnd => {
                    collecting_table_header = false;
                    in_table_body = false;
                    table_header.clear();
                    continue;
                }
                _ => {}
            }
            if collecting_table_header {
                table_header.push(el.clone());
            }
            if matches!(el, El::PageBreak) {
                let at_top = cur.y == page_top_of(cur.page);
                if !at_top {
                    let mut pg = Page::new();
                    pg.bg = flow.bg;
                    pg.cover = flow.cover;
                    pages.push(pg);
                    cur.page = pages.len() - 1;
                    cur.col = 0;
                    cur.y = geo.page_h - geo.mt;
                }
                continue;
            }
            // altura necesaria
            let (need, gap) = match el {
                El::Line { h, gap, .. } => (*h, *gap),
                El::Math { m, gap } => (m.height + m.depth, *gap),
                El::Img { h, gap, .. } => (*h, *gap),
                El::Rule { h, gap, .. } => (*h, *gap),
                El::VSpace(v) => (*v, 0.0),
                El::PageBreak
                | El::TableHeaderStart
                | El::TableBodyStart
                | El::TableEnd
                | El::ColumnStart(_)
                | El::ColumnSpanStart
                | El::ColumnSpanRangeStart { .. }
                | El::ColumnSpanEnd
                | El::Anchor { .. } => (0.0, 0.0),
            };
            let page_reserve = |p_idx: usize| reserve.get(&p_idx).copied().unwrap_or(0.0);
            let bottom = geo.mb + page_reserve(cur.page);
            // salto de columna / página si no cabe
            let h_total = need + gap;
            let previous_page = cur.page;
            if cur.y - h_total < bottom {
                // ¿cabe en la columna siguiente?
                if !spanning_columns && cur.col + 1 < geo.columns {
                    cur.col += 1;
                    cur.y = column_floor
                        .get(&(cur.page, cur.col))
                        .copied()
                        .unwrap_or_else(|| page_top_of(cur.page));
                } else {
                    // nueva página
                    let mut pg = Page::new();
                    pg.bg = flow.bg;
                    pg.cover = flow.cover;
                    pages.push(pg);
                    cur.page = pages.len() - 1;
                    cur.col = span_columns.map_or(0, |(first, _)| first);
                    cur.y = page_top_of(cur.page);
                }
            }
            if in_table_body && cur.page != previous_page {
                replay_table_header(&table_header, &mut pages, &mut cur, geo);
            }
            let colx = geo.col_x(cur.col);
            // si tras saltar sigue sin caber (elemento enorme), se coloca igual
            match el {
                El::Anchor { key } => {
                    // el ancla apunta a la posición actual (página + columna + y)
                    anchors.insert(
                        key.clone(),
                        AnchorPos {
                            page: cur.page,
                            col: cur.col,
                            y: cur.y,
                        },
                    );
                }
                El::VSpace(v) => {
                    cur.y -= v;
                }
                El::PageBreak
                | El::TableHeaderStart
                | El::TableBodyStart
                | El::TableEnd
                | El::ColumnStart(_)
                | El::ColumnSpanStart
                | El::ColumnSpanRangeStart { .. }
                | El::ColumnSpanEnd => {}
                El::Rule { x, w, h, color, .. } => {
                    pages[cur.page].placed.push(Placed {
                        x: colx + x,
                        y: cur.y - h,
                        kind: PK::Rect {
                            w: *w,
                            h: *h,
                            color: *color,
                        },
                    });
                    cur.y -= h + gap;
                }
                El::Line {
                    spans,
                    h,
                    size,
                    gap,
                    color,
                    drop,
                    tag,
                } => {
                    // anotar notas de esta línea en la página
                    for (_, seg) in spans {
                        if let Seg::Note { n, .. } = seg {
                            note_page.insert(*n, cur.page);
                        }
                    }
                    let baseline = cur.y - size * 0.86;
                    pages[cur.page].placed.push(Placed {
                        x: colx,
                        y: baseline,
                        kind: PK::Line {
                            spans: spans.clone(),
                            size: *size,
                            color: *color,
                            drop: drop.clone(),
                            tag: *tag,
                        },
                    });
                    cur.y -= h + gap;
                }
                El::Math { m, gap } => {
                    let baseline = cur.y - m.height;
                    pages[cur.page].placed.push(Placed {
                        x: colx + m.x,
                        y: baseline,
                        kind: PK::Math(m.clone()),
                    });
                    cur.y -= m.height + m.depth + gap;
                }
                El::Img { idx, x, w, h, gap } => {
                    pages[cur.page].placed.push(Placed {
                        x: colx + x,
                        y: cur.y,
                        kind: PK::Img {
                            idx: *idx,
                            w: *w,
                            h: *h,
                        },
                    });
                    cur.y -= h + gap;
                }
            }
        }
    }
    pages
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
    size: f64,
    color: Color,
    x: f64,
    y: f64,
    text: String,
}

struct Stream {
    buf: Vec<u8>,
    /// Caracteres que se dibujan (para el subset de fuente).
    used: std::collections::BTreeSet<char>,
    unicode_mode: bool,
    role_unicode_mode: bool,
    page_index: usize,
    unicode_texts: Vec<UnicodeTextOp>,
    unsupported_base_chars: std::collections::BTreeSet<char>,
}

impl Stream {
    fn new(unicode_mode: bool, role_unicode_mode: bool, page_index: usize) -> Stream {
        Stream {
            buf: Vec::new(),
            used: std::collections::BTreeSet::new(),
            unicode_mode,
            role_unicode_mode,
            page_index,
            unicode_texts: Vec::new(),
            unsupported_base_chars: std::collections::BTreeSet::new(),
        }
    }
    fn s(&mut self, t: &str) {
        self.buf.extend_from_slice(t.as_bytes());
    }
    fn marked_begin(&mut self, tag: &str, mcid: u32, actual_text: Option<&str>) {
        if let Some(text) = actual_text {
            let mut utf16 = vec![0xFE, 0xFF];
            for unit in text.encode_utf16() {
                utf16.extend_from_slice(&unit.to_be_bytes());
            }
            let hex = hex_bytes(&utf16);
            self.s(&format!(
                "/{} <</MCID {} /ActualText <{}>>> BDC\n",
                tag, mcid, hex
            ));
        } else {
            self.s(&format!("/{} <</MCID {}>> BDC\n", tag, mcid));
        }
    }
    fn color(&mut self, c: Color) {
        self.s(&format!("{:.3} {:.3} {:.3} rg ", c.0, c.1, c.2));
    }
    fn text(&mut self, font: Font, size: f64, color: Color, x: f64, y: f64, text: &str) {
        if self.unicode_mode && font == Font::Courier {
            self.unsupported_base_chars.extend(
                text.chars()
                    .filter(|ch| fonts::winansi(*ch) == b'?' && *ch != '?'),
            );
        }
        let role_font = matches!(
            font,
            Font::TemplateBody | Font::TemplateHeading | Font::TemplateCaption | Font::TemplateMono
        );
        if (self.unicode_mode || (self.role_unicode_mode && role_font))
            && !matches!(font, Font::Symbol | Font::Courier)
        {
            self.used.extend(text.chars());
            let index = self.unicode_texts.len();
            let marker = format!("DUREROCID{:04X}{:08X}", self.page_index, index);
            self.unicode_texts.push(UnicodeTextOp {
                marker: marker.clone(),
                font,
                size,
                color,
                x,
                y,
                text: text.to_string(),
            });
            self.s(&format!("@@{marker}@@"));
            return;
        }
        if font != Font::Symbol && !(self.unicode_mode && font == Font::Courier) {
            self.used.extend(text.chars());
        }
        self.s("BT ");
        self.color(color);
        self.s(&format!(
            "{} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm ",
            font.res(),
            size,
            x,
            y
        ));
        if fonts::has_kern(text, font) {
            // kerning real: [(tramo) k (tramo)] TJ (RFC-0003)
            self.s("[");
            for (run, k) in fonts::tj_runs(text, font) {
                let esc = fonts::pdf_escape(&fonts::winansi_bytes(&run));
                self.buf.push(b'(');
                self.buf.extend_from_slice(&esc);
                self.buf.push(b')');
                if k != 0.0 {
                    self.s(&format!(" {:.0}", k));
                }
            }
            self.s("] TJ ET\n");
        } else {
            let bytes = fonts::winansi_bytes(text);
            let esc = fonts::pdf_escape(&bytes);
            self.buf.push(b'(');
            self.buf.extend_from_slice(&esc);
            self.s(") Tj ET\n");
        }
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Color) {
        self.s("q ");
        self.color(color);
        self.s(&format!("{:.2} {:.2} {:.2} {:.2} re f Q\n", x, y, w, h));
    }

    fn stroke_color(&mut self, color: Color) {
        self.s(&format!("{:.3} {:.3} {:.3} RG ", color.0, color.1, color.2));
    }

    fn region(&mut self, region: &PdfRegionPaint, page_height: f64, fallback: Color) {
        let [x, top, width, height] = region.rect;
        let bottom = page_height - top - height;
        self.s("q ");
        if let Some(fill) = region.fill {
            self.color(fill);
            self.s(&format!("{x:.2} {bottom:.2} {width:.2} {height:.2} re f "));
        }
        if region.stroke_width > 0.0 {
            self.stroke_color(region.stroke.unwrap_or(fallback));
            self.s(&format!("{:.2} w ", region.stroke_width));
            match region.border_side.as_str() {
                "top" => self.s(&format!(
                    "{x:.2} {:.2} m {:.2} {:.2} l S ",
                    page_height - top,
                    x + width,
                    page_height - top
                )),
                "right" => self.s(&format!(
                    "{:.2} {bottom:.2} m {:.2} {:.2} l S ",
                    x + width,
                    x + width,
                    page_height - top
                )),
                "bottom" => self.s(&format!(
                    "{x:.2} {bottom:.2} m {:.2} {bottom:.2} l S ",
                    x + width
                )),
                "left" => self.s(&format!(
                    "{x:.2} {bottom:.2} m {x:.2} {:.2} l S ",
                    page_height - top
                )),
                _ => self.s(&format!("{x:.2} {bottom:.2} {width:.2} {height:.2} re S ")),
            }
        }
        self.s("Q\n");
    }

    fn ornament(&mut self, ornament: &PdfOrnament, page_height: f64) {
        let [x, top, width, height] = ornament.rect;
        let bottom = page_height - top - height;
        let has_fill = ornament.fill.is_some();
        let has_stroke = ornament.stroke.is_some();
        self.s("q ");
        if let Some(fill) = ornament.fill {
            self.color(fill);
        }
        if let Some(stroke) = ornament.stroke {
            self.stroke_color(stroke);
            self.s(&format!("{:.2} w ", ornament.stroke_width));
        }
        match ornament.kind.as_str() {
            "line" => {
                self.s(&format!(
                    "{x:.2} {:.2} m {:.2} {:.2} l S\n",
                    page_height - top,
                    x + width,
                    page_height - top - height
                ));
            }
            "rect" => {
                self.s(&format!("{x:.2} {bottom:.2} {width:.2} {height:.2} re "));
                self.s(match (has_fill, has_stroke) {
                    (true, true) => "B\n",
                    (true, false) => "f\n",
                    (false, true) => "S\n",
                    (false, false) => "n\n",
                });
            }
            "circle" => {
                let radius = width.min(height) / 2.0;
                let cx = x + width / 2.0;
                let cy = bottom + height / 2.0;
                let k = radius * 0.552_284_749_8;
                self.s(&format!(
                    "{:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ",
                    cx + radius, cy,
                    cx + radius, cy + k, cx + k, cy + radius, cx, cy + radius,
                    cx - k, cy + radius, cx - radius, cy + k, cx - radius, cy,
                    cx - radius, cy - k, cx - k, cy - radius, cx, cy - radius,
                    cx + k, cy - radius, cx + radius, cy - k, cx + radius, cy
                ));
                self.s(match (has_fill, has_stroke) {
                    (true, true) => "B\n",
                    (true, false) => "f\n",
                    (false, true) => "S\n",
                    (false, false) => "n\n",
                });
            }
            _ => {}
        }
        self.s("Q\n");
    }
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

fn actual_text_line(spans: &[(f64, Seg)], drop: Option<&DropCap>) -> Option<String> {
    let mut actual = drop.map_or_else(String::new, |cap| cap.text.clone());
    let mut previous_right: Option<f64> = None;
    for (x, segment) in spans {
        let (text, width) = match segment {
            Seg::Txt { text, font, size }
            | Seg::Link {
                text, font, size, ..
            }
            | Seg::Ref {
                text, font, size, ..
            } => (text.as_str(), fonts::text_w(text, *size, *font)),
            Seg::Note { n, size } => {
                let text = format!("[{n}]");
                let width = fonts::text_w(&text, *size, Font::Helv);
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
    ttf: Option<&ttf::Ttf>,
    previous_right: &mut Option<f64>,
    font: Font,
    size: f64,
    color: Color,
    x: f64,
    y: f64,
    text: &str,
) {
    let needs_space = unicode_mode
        && !matches!(font, Font::Symbol | Font::Courier)
        && !text.chars().next().is_some_and(char::is_whitespace)
        && previous_right.is_some_and(|right| x - right > 0.5);
    if needs_space {
        let space_width = ttf.and_then(|font| font.char_em(' ')).unwrap_or(0.25) * size;
        stream.text(font, size, color, x - space_width, y, &format!(" {text}"));
    } else {
        stream.text(font, size, color, x, y, text);
    }
    *previous_right = Some(x + fonts::text_w(text, size, font));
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
    )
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
        style_within: None,
        style_occurrence: 0,
        style_is_last: false,
    };
    let mut notes: Vec<FootNote> = Vec::new();
    let mut images: Vec<img::Image> = Vec::new();

    // ---- corrientes (flows) ------------------------------------------------
    let body_geo = p.geo;
    let mut flows: Vec<Flow> = Vec::new();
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
        let routed = body_els(doc, &ctx, &mut notes, &mut images, base_dir);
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
        let cover_content = cover_els(doc, &ctx, numbering, routed.cover);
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
        let routed = body_els(doc, &ctx, &mut notes, &mut images, base_dir);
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
            _ => (article_head_els(doc, &ctx, numbering), true),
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
        let mut routed = body_els(doc, &ctx, &mut notes, &mut images, base_dir);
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

    emit(
        doc, &p, &ctx, &pages, &nums, &notes, &images, &anchors, legacy_ttf, font_chain, role_fonts,
    )
}

/// RFC-0004: bloque `references … end` → lista de referencias compuesta en el
/// estilo de la plantilla (APA: alfabética por clave, `(Autor, año)`; IEEE y
/// article: por orden de cita, numeradas).
fn references_els(out: &mut Out, ctx: &Ctx, d: &Document, numbering: &Numbering) {
    let p = ctx.p;
    let col_w = p.geo.col_w();
    let title = match ctx.template {
        Template::Ieee => "References",
        _ => "Referencias",
    };
    let body_font = p.body_font;
    let tfont = ctx.heading_font.unwrap_or_else(|| body_font.family_bold());
    let tsize = if p.body_size >= 11.0 { 13.0 } else { 11.5 };
    out.vspace(8.0);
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
        fonts::text_w(" ", tsize, tfont),
    );
    push_lines(out, lines, tsize, 0.0, 4.0, None, None, 0.0);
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
        let space_w = fonts::text_w(" ", entry_params.body_size, body_font);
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
                6.0
            } else if p.double_space {
                0.0
            } else {
                5.0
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
struct StyleOccurrence {
    index: u32,
    total: u32,
}

impl StyleOccurrence {
    fn is_last(self) -> bool {
        self.index != 0 && self.index == self.total
    }
}

#[derive(Clone, Copy, Default)]
struct TableOccurrences {
    head: StyleOccurrence,
    caption: Option<StyleOccurrence>,
    first_row: u32,
    rows_total: u32,
}

fn apply_resolved_pdf_style(params: &mut P, style: &ResolvedStyle) {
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
struct BodyElements {
    body: Vec<El>,
    cover: Vec<El>,
    unsupported_regions: BTreeSet<String>,
    unsupported_placements: BTreeSet<String>,
}

fn body_els(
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
        let block_span = block_style.column_span.unwrap_or(1);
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
            style_within: within,
            style_occurrence: occurrence,
            style_is_last,
        };
        let ctx = &block_ctx;
        match block {
            Block::Heading(h) => {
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
                semantic_text_box_els(
                    &mut out,
                    ctx,
                    notes,
                    n.title.as_deref(),
                    &n.paragraphs,
                    &n.span,
                    false,
                );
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
    // fuera de la zona visual de las diapositivas se omite la nota editorial.
    if ctx.template != Template::Slides {
        out.vspace(10.0);
        let note = format!("Documento verificado por Durero {} sobre Ábada rc.1: los valores se calcularon y verificaron antes de componerse; ninguno se transcribió a mano.", env!("CARGO_PKG_VERSION"));
        let font = ctx.p.body_font.family_italic();
        let words = words_of(ctx, &[Inline::Text(note.to_string())], font, 8.2, notes);
        let lines = break_lines(
            ctx,
            &words,
            ctx.p.geo.col_w(),
            11.0,
            false,
            fonts::text_w(" ", 8.2, font),
        );
        push_lines(
            &mut out,
            lines,
            8.2,
            0.0,
            0.0,
            Some(ctx.p.pal.soft),
            None,
            0.0,
        );
    }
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

// ============================================================================
// TIP-16: inspector tipográfico — salud de la composición
// ============================================================================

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
        let cover_content = cover_els(doc, &ctx, numbering, routed.cover);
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

#[allow(clippy::too_many_arguments)] // Emisión coordina recursos independientes del documento y de página.
fn emit(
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
    let show_running = doc.template == Template::Magazine || p.header_region.is_some();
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
        if show_head_rule && !page.cover {
            let (x, rule_y, width) = header_box
                .map(|(x, _, width, rule_y)| (x, rule_y, width))
                .unwrap_or((p.geo.ml, p.geo.page_h - p.geo.mt + 18.0, p.geo.content_w()));
            st.rect(x, rule_y, width, 0.5, p.pal.rule);
        }
        if show_running && !page.cover {
            let head = title_txt.to_uppercase();
            let (x, baseline, width, rule_y) = header_box.unwrap_or((
                p.geo.ml,
                p.geo.page_h - p.geo.mt + 22.0,
                p.geo.content_w(),
                p.geo.page_h - p.geo.mt + 18.0,
            ));
            st.text(Font::Helv, 7.2, p.pal.soft, x, baseline, &head);
            let page_number = if p.header_region.is_some() {
                pi + 1
            } else {
                pi
            };
            let rr = format!("{}", page_number); // número de página a la derecha
            let w = fonts::text_w(&rr, 7.2, Font::HelvBold);
            st.text(
                Font::HelvBold,
                7.2,
                p.pal.accent,
                x + width - w,
                baseline,
                &rr,
            );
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
                        actual_text_line(spans, drop.as_ref())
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
                            Seg::Txt {
                                text,
                                font,
                                size: ssz,
                            } => {
                                draw_text_span(
                                    &mut st,
                                    unicode_mode,
                                    ttf,
                                    &mut previous_span_right,
                                    *font,
                                    *ssz,
                                    col,
                                    pl.x + sx,
                                    pl.y,
                                    text,
                                );
                            }
                            Seg::Math { node, size: ssz } => {
                                let bx = mathset::layout(node, ctx.values, *ssz, &ctx.mf);
                                draw_math(&mut st, &bx, *font_of(ctx), pl.x + sx, pl.y, p.pal.ink);
                                previous_span_right = Some(pl.x + sx + bx.width);
                            }
                            Seg::Note { n, size: ssz } => {
                                let txt = format!("[{}]", n);
                                draw_text_span(
                                    &mut st,
                                    unicode_mode,
                                    ttf,
                                    &mut previous_span_right,
                                    Font::Helv,
                                    *ssz,
                                    p.pal.accent,
                                    pl.x + sx,
                                    pl.y + size * 0.36,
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
                                    unicode_mode,
                                    ttf,
                                    &mut previous_span_right,
                                    *font,
                                    *ssz,
                                    p.pal.accent,
                                    pl.x + sx,
                                    pl.y,
                                    text,
                                );
                                let w = fonts::text_w(text, *ssz, *font);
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
                                    unicode_mode,
                                    ttf,
                                    &mut previous_span_right,
                                    *font,
                                    *ssz,
                                    p.pal.accent,
                                    pl.x + sx,
                                    pl.y,
                                    text,
                                );
                                let w = fonts::text_w(text, *ssz, *font);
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
                    draw_math(&mut st, &bx, *font_of(ctx), pl.x, pl.y, p.pal.ink);
                    if let Some(num) = &m.num {
                        let col_w = p.geo.col_w();
                        let nw = fonts::text_w(num, 10.0, p.body_font);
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
                        st.text(Font::Helv, NOTE_SIZE, p.pal.ink, p.geo.ml, y, &line);
                        y -= NOTE_LEAD;
                    }
                }
            }
        }
        // folio (en magazine vive en la cornisa: no se duplica abajo)
        if !page.cover && (!show_running || p.footer_region.is_some()) {
            let folio = format!("{} / {}", pi + 1, n_pages);
            let fw = fonts::text_w(&folio, 8.0, Font::Helv);
            let (fx, fy) = p
                .footer_region
                .map(|[x, y, width, height]| {
                    (x + (width - fw) / 2.0, p.geo.page_h - y - height * 0.5)
                })
                .unwrap_or(((p.geo.page_w - fw) / 2.0, p.geo.mb / 2.0));
            st.text(Font::Helv, 8.0, p.pal.soft, fx, fy, &folio);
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
                for (font_index, run_text) in runs {
                    let encoded = cid_maps[*font_index].encode(run_text)?;
                    let resource_index = *font_index;
                    replacement.push_str(&format!(
                        "BT {:.3} {:.3} {:.3} rg /F{} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm <{}> Tj ET\n",
                        op.color.0,
                        op.color.1,
                        op.color.2,
                        15 + resource_index,
                        op.size,
                        x,
                        op.y,
                        hex_bytes(&encoded)
                    ));
                    for ch in run_text.chars() {
                        let advance =
                            unicode_face_fonts[*font_index].char_em(ch).ok_or_else(|| {
                                format!(
                                    "PDF Unicode: U+{:04X} perdió su GID al componer el run",
                                    ch as u32
                                )
                            })?;
                        x += advance * op.size;
                    }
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
                    let (base, encoding) = spec.split_once(' ').unwrap();
                    objs.push(
                        format!(
                            "<</Type /Font /Subtype /Type1 /BaseFont {} /Encoding {}{}>>",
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
                    let (base, enc) = spec.split_once(' ').unwrap();
                    objs.push(
                        format!(
                            "<</Type /Font /Subtype /Type1 /BaseFont {} /Encoding {}{}>>",
                            base, enc, tu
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
    for (pi, _page) in pages.iter().enumerate() {
        let mut res = if role_unicode_mode {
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
        if !role_subsets.is_empty() && !has_unicode_fonts {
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
            let esc = String::from_utf8_lossy(&fonts::pdf_escape(&fonts::winansi_bytes(&shown)))
                .to_string();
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
                "<</Title ({}) /Parent {} 0 R /Dest {}",
                esc, outline_root_id, dest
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
            " /Title ({})",
            info_esc(&doc::plain_text_in(t, ctx.values, ctx.labels))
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
        let icc_profile: Vec<u8> = srgb_icc();
        let mut icc = Vec::new();
        icc.extend_from_slice(
            format!(
                "<</N 3 /Alternate /DeviceRGB /Filter /FlateDecode /Length {}>>\nstream\n",
                zlib::compress(&icc_profile).len()
            )
            .as_bytes(),
        );
        icc.extend_from_slice(&zlib::compress(&icc_profile));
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

// PDF-10: perfil ICC mínimo de sRGB (cabecera 128 B + 3 tags: desc, wtpt,
// cprt). No es el perfil completo de 3 KB, pero declara espacio RGB de 3
// componentes y satisface la exigencia de OutputIntent de PDF/A-2b.
// La constante anterior es un marcador de tamaño; el perfil real se compone
// en `srgb_icc()` para que la cabecera y la tabla de tags cuadren.
/// Perfil ICC mínimo, generado (cabecera + tabla de 3 tags + datos).
fn srgb_icc() -> Vec<u8> {
    let mut p: Vec<u8> = vec![0u8; 128];
    let tag_count = 2u32; // wtpt + cprt (desc opcional)
    let table_size = 4 + 12 * tag_count as usize;
    p.resize(128 + table_size, 0); // cabecera + tabla de tags
    let wtpt_off = 128 + table_size;
    let cprt_off = wtpt_off + 20;
    let cprt = b"sRGB IEC61966-2.1\0";
    let total = cprt_off + 4 + cprt.len();
    p[0..4].copy_from_slice(&(total as u32).to_be_bytes());
    p[4..8].copy_from_slice(b"ADBE");
    p[8..12].copy_from_slice(&0x0210_0000u32.to_be_bytes());
    p[12..16].copy_from_slice(b"mntr");
    p[16..20].copy_from_slice(b"RGB ");
    p[20..24].copy_from_slice(b"XYZ ");
    p[36..40].copy_from_slice(b"acsp");
    p[128..132].copy_from_slice(&tag_count.to_be_bytes());
    // tag 1: wtpt (XYZ blanco D65: 0.9505, 1.0, 1.089)
    p[132..136].copy_from_slice(b"wtpt");
    p[136..140].copy_from_slice(&(wtpt_off as u32).to_be_bytes());
    p[140..144].copy_from_slice(&20u32.to_be_bytes());
    // wtpt: tipo 'XYZ ' + X, Y, Z en fixed 1.15.16 (s15Fixed16Number)
    let xyz = |v: f64| -> [u8; 4] { ((v * 65536.0).round() as i32).to_be_bytes() };
    p.extend_from_slice(b"XYZ ");
    p.extend_from_slice(&xyz(0.9505));
    p.extend_from_slice(&xyz(1.0));
    p.extend_from_slice(&xyz(1.089));
    // tag 2: cprt
    p[144..148].copy_from_slice(b"cprt");
    p[148..152].copy_from_slice(&(cprt_off as u32).to_be_bytes());
    p[152..156].copy_from_slice(&((4 + cprt.len()) as u32).to_be_bytes());
    p.extend_from_slice(b"text");
    p.extend_from_slice(cprt);
    p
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
            st.text(g.font, g.size, color, x + g.x, baseline + g.y, &g.text);
        }
    }
    for b in &bx.bars {
        st.rect(x + b.x, baseline + b.y - 0.3, b.w, 0.6, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durt_v2_estilos_de_region_se_emiten_en_el_pdf() {
        let source = r##"durt_version = 2
region.body.rect_pt = [40, 50, 500, 700]
region.body.role = "body"
region.body.background = "#F4F1E8"
region.body.border_color = "#E85D3F"
region.body.border_width_pt = 2
region.body.border_side = "left"
"##;
        let style = durero_template::parse("region.durt", source)
            .unwrap()
            .validate()
            .unwrap()
            .style_overrides();
        let mut document = doc::parse("title Región\n\nTexto de prueba.\n").unwrap();
        let numbering = doc::number_document(&mut document);
        let pdf = render_with_style(
            &document,
            &BTreeMap::new(),
            &numbering,
            None,
            None,
            false,
            None,
            None,
            &style,
        );
        let decoded = decode_pdf_streams(&pdf);
        let content = String::from_utf8_lossy(&decoded);
        assert!(
            content.contains("40.00 91.89 500.00 700.00 re f"),
            "{content}"
        );
        assert!(
            content.contains("40.00 91.89 m 40.00 791.89 l S"),
            "{content}"
        );
        assert!(content.contains("0.910 0.365 0.247 RG"), "{content}");
    }

    fn decode_pdf_streams(pdf: &[u8]) -> Vec<u8> {
        let mut decoded = Vec::new();
        let mut remaining = pdf;
        while let Some(start) = remaining
            .windows(7)
            .position(|window| window == b"stream\n")
        {
            let body = &remaining[start + 7..];
            let Some(end) = body.windows(10).position(|window| window == b"\nendstream") else {
                break;
            };
            if let Ok(content) = zlib::decompress(&body[..end]) {
                decoded.extend_from_slice(&content);
                decoded.push(b'\n');
            }
            remaining = &body[end + 10..];
        }
        decoded
    }

    #[test]
    fn durt_v2_adornos_se_emiten_en_los_streams_pdf() {
        let source = r##"durt_version = 2
ornament.paper.kind = "rect"
ornament.paper.rect_pt = [10, 10, 40, 20]
ornament.paper.fill = "#F4F1E8"
ornament.paper.layer = "background"
ornament.rule.kind = "line"
ornament.rule.rect_pt = [30, 40, 80, 0]
ornament.rule.stroke = "#E85D3F"
ornament.rule.stroke_width_pt = 2
ornament.rule.layer = "foreground"
ornament.dot.kind = "circle"
ornament.dot.rect_pt = [50, 50, 20, 20]
ornament.dot.fill = "#132238"
"##;
        let style = durero_template::parse("ornaments.durt", source)
            .unwrap()
            .validate()
            .unwrap()
            .style_overrides();
        let mut document = doc::parse("title Adornos\n\nContenido de prueba.\n").unwrap();
        let numbering = doc::number_document(&mut document);
        let pdf = render_with_style(
            &document,
            &BTreeMap::new(),
            &numbering,
            None,
            None,
            false,
            None,
            None,
            &style,
        );
        let mut decoded = Vec::new();
        let mut remaining = pdf.as_slice();
        while let Some(start) = remaining
            .windows(7)
            .position(|window| window == b"stream\n")
        {
            let body = &remaining[start + 7..];
            let Some(end) = body.windows(10).position(|window| window == b"\nendstream") else {
                break;
            };
            if let Ok(content) = zlib::decompress(&body[..end]) {
                decoded.extend_from_slice(&content);
                decoded.push(b'\n');
            }
            remaining = &body[end + 10..];
        }
        let content = String::from_utf8_lossy(&decoded);
        assert!(content.contains("40.00 20.00 re f"), "{content}");
        assert!(content.contains("110.00 801.89 l S"), "{content}");
        assert!(content.contains(" c f"), "{content}");
    }

    fn ctx<'a>(
        p: &'a P,
        labels: &'a BTreeMap<String, String>,
        numbering: &'a Numbering,
        values: &'a BTreeMap<String, String>,
    ) -> Ctx<'a> {
        Ctx {
            values,
            labels,
            p,
            mf: MathFonts::serif(),
            refs: BTreeMap::new(),
            numbering,
            template: Template::Article,
            heading_font: None,
            caption_font: None,
            mono_font: None,
            style_within: None,
            style_occurrence: 0,
            style_is_last: false,
        }
    }

    fn word(t: &str) -> Word {
        let font = Font::Times;
        let size = 10.5;
        Word {
            segs: vec![Seg::Txt {
                text: t.to_string(),
                font,
                size,
            }],
            w: fonts::text_w(t, size, font),
            chars: None,
        }
    }

    fn words_of(ws: &[&str]) -> Vec<Word> {
        ws.iter().map(|w| word(w)).collect()
    }

    fn palabras_de(l: &LineLay) -> usize {
        l.spans
            .iter()
            .filter(|(_, s)| matches!(s, Seg::Txt { .. }))
            .count()
    }

    /// TIP-11: ninguna línea final queda con una sola palabra si la anterior
    /// tiene tres o más y la palabra cabe en la última línea.
    #[test]
    fn v2_proyecta_tipografia_y_tokens_al_compositor_pdf() {
        let source = r##"durt_version = 2
extends = "article"
token.color.ink = "#132238"
token.space.unit_pt = 4
style.body.size_pt = 10.5
style.body.leading_ratio = 1.4
style.body.color = "$token.color.ink"
style.h1.size_pt = 32
style.h1.color = "$token.color.ink"
style.list.size_pt = 12
style.list.leading_ratio = 1.5
style.list.indent_pt = 9
style.list.align = "justify"
style.list.color = "$token.color.ink"
"##;
        let template = durero_template::parse("pdf-style.durt", source)
            .unwrap()
            .validate()
            .unwrap();
        let style = template.style_overrides();
        let mut p = resolved_params(Template::Article, false, None, None, &style);
        assert_eq!(p.body_size, 10.5);
        assert!((p.lead - 14.7).abs() < 0.001);
        assert_eq!(p.h1, 32.0);
        assert_eq!(
            p.pal.ink,
            pdf_color(Rgb {
                red: 0x13,
                green: 0x22,
                blue: 0x38
            })
        );
        assert_eq!(p.pal.accent, p.pal.ink);

        let list_style = style.design.resolve_style(StyleContext {
            component: "list",
            label: None,
            heading_level: None,
            within: None,
            occurrence: 1,
            is_last: false,
        });
        apply_resolved_pdf_style(&mut p, &list_style);
        assert_eq!(p.body_size, 12.0);
        assert_eq!(p.lead, 18.0);
        assert_eq!(p.indent_pt, Some(9.0));
        assert!(p.justify);
        assert_eq!(
            p.pal.ink,
            pdf_color(Rgb {
                red: 0x13,
                green: 0x22,
                blue: 0x38
            })
        );
    }

    #[test]
    fn plantilla_aplica_geometria_paleta_y_prioridad_de_flags_en_pdf() {
        let style = StyleOverrides {
            page_width_pt: Some(420.0),
            page_height_pt: Some(700.0),
            margins_pt: Some([30.0, 40.0, 50.0, 60.0]),
            palette: durero_template::PaletteOverrides {
                ink: Some(Rgb {
                    red: 0x11,
                    green: 0x22,
                    blue: 0x33,
                }),
                accent: Some(Rgb {
                    red: 0xaa,
                    green: 0xbb,
                    blue: 0xcc,
                }),
                background: Some(Rgb {
                    red: 0xff,
                    green: 0xee,
                    blue: 0xdd,
                }),
                soft: None,
                rule: None,
            },
            ..StyleOverrides::default()
        };
        let p = resolved_params(Template::Article, false, None, None, &style);
        assert_eq!((p.geo.page_w, p.geo.page_h), (420.0, 700.0));
        assert_eq!(
            (p.geo.mt, p.geo.mr, p.geo.mb, p.geo.ml),
            (30.0, 40.0, 50.0, 60.0)
        );
        assert_eq!(p.pal.ink, pdf_color(style.palette.ink.unwrap()));
        assert_eq!(p.pal.accent, pdf_color(style.palette.accent.unwrap()));
        assert_eq!(
            p.background_override,
            Some(pdf_color(style.palette.background.unwrap()))
        );

        let flagged = resolved_params(
            Template::Article,
            false,
            Some((300.0, 500.0)),
            Some(18.0),
            &style,
        );
        assert_eq!((flagged.geo.page_w, flagged.geo.page_h), (300.0, 500.0));
        assert_eq!(
            (
                flagged.geo.mt,
                flagged.geo.mr,
                flagged.geo.mb,
                flagged.geo.ml
            ),
            (18.0, 18.0, 18.0, 18.0)
        );

        let dark = resolved_params(Template::Article, true, None, None, &style);
        assert!(dark.dark);
        assert_eq!(dark.pal.accent, (0.36, 0.67, 0.98));
    }

    #[test]
    fn placement_de_columna_tres_se_resuelve_y_rutea_sin_diagnostico() {
        let source = r##"durt_version = 2
extends = "article"
layout.body.columns = 3
selector.third-column.component = "paragraph"
selector.third-column.occurrence = "first"
selector.third-column.column = 3
"##;
        let style = durero_template::parse("placement-column-3.durt", source)
            .unwrap()
            .validate()
            .unwrap()
            .style_overrides();
        let mut document =
            doc::parse("Un párrafo en la tercera columna.\n\nOtro párrafo.").unwrap();
        let numbering = doc::number_document(&mut document);
        let p = resolved_params(document.template, false, None, None, &style);
        let values = BTreeMap::new();
        let ctx = ctx(&p, &numbering.labels, &numbering, &values);
        let mut notes = Vec::new();
        let mut images = Vec::new();
        let routed = body_els(&document, &ctx, &mut notes, &mut images, None);
        assert!(routed.unsupported_placements.is_empty());
        assert!(routed
            .body
            .iter()
            .any(|element| matches!(element, El::ColumnStart(3))));
    }

    #[test]
    fn placement_order_reordena_los_slots_body_segun_su_orden_numerico() {
        let source = r##"durt_version = 2
extends = "article"
selector.a.component = "paragraph"
selector.a.occurrence = "first"
selector.a.order = 20
selector.b.component = "paragraph"
selector.b.occurrence = "last"
selector.b.order = 10
"##;
        let style = durero_template::parse("placement-order-body.durt", source)
            .unwrap()
            .validate()
            .unwrap()
            .style_overrides();
        let mut document = doc::parse("ORDEN A\n\nORDEN B").unwrap();
        let numbering = doc::number_document(&mut document);
        let p = resolved_params(document.template, false, None, None, &style);
        let values = BTreeMap::new();
        let ctx = ctx(&p, &numbering.labels, &numbering, &values);
        let mut notes = Vec::new();
        let mut images = Vec::new();
        let routed = body_els(&document, &ctx, &mut notes, &mut images, None);
        assert!(routed.unsupported_placements.is_empty());
        let text = routed
            .body
            .iter()
            .filter_map(|element| match element {
                El::Line { spans, .. } => Some(
                    spans
                        .iter()
                        .filter_map(|(_, segment)| match segment {
                            Seg::Txt { text, .. }
                            | Seg::Link { text, .. }
                            | Seg::Ref { text, .. } => Some(text.as_str()),
                            Seg::Math { .. } | Seg::Note { .. } => None,
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                ),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            text.find("ORDEN B").unwrap() < text.find("ORDEN A").unwrap(),
            "{text}"
        );
    }

    #[test]
    fn placement_de_span_parcial_se_resuelve_y_rutea_sin_diagnostico() {
        let source = r##"durt_version = 2
extends = "article"
layout.body.columns = 4
selector.partial.component = "paragraph"
selector.partial.occurrence = "first"
selector.partial.column = 2
selector.partial.column_span = 2
"##;
        let style = durero_template::parse("placement-partial-span.durt", source)
            .unwrap()
            .validate()
            .unwrap()
            .style_overrides();
        let mut document =
            doc::parse("Un párrafo que ocupa las columnas dos y tres.\n\nOtro párrafo.").unwrap();
        let numbering = doc::number_document(&mut document);
        let p = resolved_params(document.template, false, None, None, &style);
        let values = BTreeMap::new();
        let ctx = ctx(&p, &numbering.labels, &numbering, &values);
        let mut notes = Vec::new();
        let mut images = Vec::new();
        let routed = body_els(&document, &ctx, &mut notes, &mut images, None);
        assert!(routed.unsupported_placements.is_empty());
        assert!(routed
            .body
            .iter()
            .any(|element| matches!(element, El::ColumnSpanRangeStart { column: 2, span: 2 })));
        assert!(routed
            .body
            .iter()
            .any(|element| matches!(element, El::ColumnSpanEnd)));
    }

    #[test]
    fn placement_de_componentes_lleva_contenido_semantico_a_la_portada() {
        let source = r##"durt_version = 2
extends = "article"
region.cover.rect_pt = [40, 40, 500, 720]
region.cover.role = "cover"
region.body.rect_pt = [46, 50, 503, 742]
region.body.role = "body"
region.body.columns = 2
selector.cover-lead.component = "paragraph"
selector.cover-lead.occurrence = "first"
selector.cover-lead.region = "cover"
selector.cover-lead.order = 20
selector.cover-quote.component = "quote"
selector.cover-quote.occurrence = "first"
selector.cover-quote.region = "cover"
selector.cover-quote.order = 10
selector.full-figure.component = "figure"
selector.full-figure.column_span = 2
"##;
        let style = durero_template::parse("placement-cover.durt", source)
            .unwrap()
            .validate()
            .unwrap()
            .style_overrides();
        let mut document = doc::parse(
            r#"title Portada editorial

Una entradilla que debe vivir en portada.

quote
Una cita destacada para la portada.
end

section Contenido

El cuerpo continúa en su región.

figure
caption Figura que debe cruzar las dos columnas.
end
"#,
        )
        .unwrap();
        let numbering = doc::number_document(&mut document);
        let p = resolved_params(document.template, false, None, None, &style);
        let values = BTreeMap::new();
        let ctx = ctx(&p, &numbering.labels, &numbering, &values);
        let mut notes = Vec::new();
        let mut images = Vec::new();
        let routed = body_els(&document, &ctx, &mut notes, &mut images, None);
        let text = |elements: &[El]| {
            let mut out = String::new();
            for element in elements {
                if let El::Line { spans, .. } = element {
                    for (_, segment) in spans {
                        match segment {
                            Seg::Txt { text, .. }
                            | Seg::Link { text, .. }
                            | Seg::Ref { text, .. } => {
                                out.push_str(text);
                                out.push(' ');
                            }
                            Seg::Math { .. } | Seg::Note { .. } => {}
                        }
                    }
                }
            }
            out
        };
        let cover_text = text(&routed.cover);
        let body_text = text(&routed.body);
        assert!(
            cover_text.contains("entradilla que debe vivir en portada"),
            "cover={cover_text:?} body={body_text:?}"
        );
        assert!(cover_text.contains("cita destacada para la portada"));
        assert!(
            cover_text.find("cita destacada para la portada").unwrap()
                < cover_text
                    .find("entradilla que debe vivir en portada")
                    .unwrap()
        );
        assert!(!body_text.contains("entradilla que debe vivir en portada"));
        assert!(!body_text.contains("cita destacada para la portada"));
        assert!(body_text.contains("cuerpo continúa en su región"));
        assert!(routed.unsupported_regions.is_empty());
        assert!(routed.unsupported_placements.is_empty());
        assert!(routed
            .body
            .iter()
            .any(|element| matches!(element, El::ColumnSpanStart)));
        assert!(routed
            .body
            .iter()
            .any(|element| matches!(element, El::ColumnSpanEnd)));
    }

    #[test]
    fn bloque_que_cruza_columnas_reserva_el_mismo_hueco_en_ambas() {
        let line = |text: String| El::Line {
            spans: vec![(
                0.0,
                Seg::Txt {
                    text,
                    font: Font::Helv,
                    size: 10.0,
                },
            )],
            h: 14.0,
            size: 10.0,
            gap: 0.0,
            color: None,
            drop: None,
            tag: Tag::P,
        };
        let mut els = vec![
            El::ColumnSpanStart,
            line("panorámico".into()),
            El::ColumnSpanEnd,
        ];
        els.extend((0..30).map(|index| line(format!("contenido {index}"))));
        let pages = paginate(
            &[Flow {
                els,
                geo: Geo {
                    page_w: 300.0,
                    page_h: 300.0,
                    columns: 2,
                    gutter: 10.0,
                    ml: 20.0,
                    mr: 20.0,
                    mt: 20.0,
                    mb: 20.0,
                },
                bg: None,
                new_page_before: true,
                top: None,
                cover: false,
            }],
            &BTreeMap::new(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        );
        let span_y = pages[0]
            .placed
            .iter()
            .find_map(|placed| {
                match &placed.kind {
                PK::Line { spans, .. }
                    if spans.iter().any(|(_, segment)| {
                        matches!(segment, Seg::Txt { text, .. } if text == "panorámico")
                    }) =>
                {
                    Some(placed.y)
                }
                _ => None,
            }
            })
            .unwrap();
        let second_column_y = pages[0]
            .placed
            .iter()
            .filter(|placed| placed.x >= 150.0)
            .map(|placed| placed.y)
            .collect::<Vec<_>>();
        assert!(!second_column_y.is_empty());
        assert!(second_column_y.iter().all(|y| *y < span_y));
    }

    #[test]
    fn placement_column_2_ubica_el_bloque_en_la_segunda_columna() {
        let line = |text: &str| El::Line {
            spans: vec![(
                0.0,
                Seg::Txt {
                    text: text.into(),
                    font: Font::Helv,
                    size: 10.0,
                },
            )],
            h: 14.0,
            size: 10.0,
            gap: 0.0,
            color: None,
            drop: None,
            tag: Tag::P,
        };
        let pages = paginate(
            &[Flow {
                els: vec![line("izquierda"), El::ColumnStart(2), line("derecha")],
                geo: Geo {
                    page_w: 300.0,
                    page_h: 300.0,
                    columns: 2,
                    gutter: 10.0,
                    ml: 20.0,
                    mr: 20.0,
                    mt: 20.0,
                    mb: 20.0,
                },
                bg: None,
                new_page_before: true,
                top: None,
                cover: false,
            }],
            &BTreeMap::new(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        );
        assert_eq!(pages[0].placed.len(), 2);
        assert_eq!(pages[0].placed[0].x, 20.0);
        assert_eq!(pages[0].placed[1].x, 155.0);
    }

    #[test]
    fn placement_column_3_ubica_el_bloque_en_tercera_columna() {
        let line = |text: &str| El::Line {
            spans: vec![(
                0.0,
                Seg::Txt {
                    text: text.into(),
                    font: Font::Helv,
                    size: 10.0,
                },
            )],
            h: 14.0,
            size: 10.0,
            gap: 0.0,
            color: None,
            drop: None,
            tag: Tag::P,
        };
        let pages = paginate(
            &[Flow {
                els: vec![line("primera"), El::ColumnStart(3), line("tercera")],
                geo: Geo {
                    page_w: 400.0,
                    page_h: 300.0,
                    columns: 3,
                    gutter: 10.0,
                    ml: 20.0,
                    mr: 20.0,
                    mt: 20.0,
                    mb: 20.0,
                },
                bg: None,
                new_page_before: true,
                top: None,
                cover: false,
            }],
            &BTreeMap::new(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        );
        assert_eq!(pages[0].placed.len(), 2);
        assert_eq!(pages[0].placed[0].x, 20.0);
        assert!((pages[0].placed[1].x - (20.0 + 2.0 * ((360.0 - 20.0) / 3.0 + 10.0))).abs() < 0.01);
    }

    #[test]
    fn span_parcial_deja_el_bloque_y_el_flujo_en_el_tramo_seleccionado() {
        let line = |text: &str| El::Line {
            spans: vec![(
                0.0,
                Seg::Txt {
                    text: text.into(),
                    font: Font::Helv,
                    size: 10.0,
                },
            )],
            h: 14.0,
            size: 10.0,
            gap: 0.0,
            color: None,
            drop: None,
            tag: Tag::P,
        };
        let pages = paginate(
            &[Flow {
                els: vec![
                    line("columna uno"),
                    El::ColumnSpanRangeStart { column: 2, span: 2 },
                    line("tramo dos a tres"),
                    El::ColumnSpanEnd,
                    line("continúa debajo"),
                ],
                geo: Geo {
                    page_w: 400.0,
                    page_h: 300.0,
                    columns: 4,
                    gutter: 10.0,
                    ml: 20.0,
                    mr: 20.0,
                    mt: 20.0,
                    mb: 20.0,
                },
                bg: None,
                new_page_before: true,
                top: None,
                cover: false,
            }],
            &BTreeMap::new(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        );
        let placed = &pages[0].placed;
        assert_eq!(placed.len(), 3);
        let span_x = 20.0 + (360.0 - 30.0) / 4.0 + 10.0;
        assert!((placed[1].x - span_x).abs() < 0.01);
        assert!((placed[2].x - span_x).abs() < 0.01);
        assert!(placed[2].y < placed[1].y);
    }

    #[test]
    fn overflow_de_span_parcial_pagina_en_el_mismo_tramo_sin_solapar_siguiente_bloque() {
        let line = |text: String| El::Line {
            spans: vec![(
                0.0,
                Seg::Txt {
                    text,
                    font: Font::Helv,
                    size: 10.0,
                },
            )],
            h: 14.0,
            size: 10.0,
            gap: 0.0,
            color: None,
            drop: None,
            tag: Tag::P,
        };
        let mut elements = vec![El::ColumnSpanRangeStart { column: 2, span: 2 }];
        elements.extend((0..12).map(|index| line(format!("tramo {index}"))));
        elements.push(El::ColumnSpanEnd);
        elements.push(line("después del tramo".into()));
        let pages = paginate(
            &[Flow {
                els: elements,
                geo: Geo {
                    page_w: 240.0,
                    page_h: 100.0,
                    columns: 3,
                    gutter: 10.0,
                    ml: 20.0,
                    mr: 20.0,
                    mt: 10.0,
                    mb: 10.0,
                },
                bg: None,
                new_page_before: true,
                top: None,
                cover: false,
            }],
            &BTreeMap::new(),
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        );
        assert!(pages.len() >= 2);
        let all_lines = pages
            .iter()
            .enumerate()
            .flat_map(|(page, data)| {
                data.placed
                    .iter()
                    .filter_map(move |placed| match &placed.kind {
                        PK::Line { spans, .. } => {
                            let text = spans
                                .iter()
                                .filter_map(|(_, segment)| match segment {
                                    Seg::Txt { text, .. } => Some(text.as_str()),
                                    Seg::Link { text, .. } | Seg::Ref { text, .. } => {
                                        Some(text.as_str())
                                    }
                                    Seg::Math { .. } | Seg::Note { .. } => None,
                                })
                                .collect::<String>();
                            Some((page, placed.x, placed.y, text))
                        }
                        _ => None,
                    })
            })
            .collect::<Vec<_>>();
        assert_eq!(all_lines.len(), 13);
        let expected_x = 20.0 + (200.0 - 20.0) / 3.0 + 10.0;
        assert!(all_lines
            .iter()
            .all(|(_, x, _, _)| (*x - expected_x).abs() < 0.01));
        let span_last = all_lines
            .iter()
            .find(|(_, _, _, text)| text.contains("tramo 11"))
            .unwrap();
        let following = all_lines.last().unwrap();
        assert!(following.2 < span_last.2 || following.0 > span_last.0);
    }

    #[test]
    fn pdf_usa_region_body_columnas_y_gutter_tipados() {
        let mut style = StyleOverrides::default();
        style.layout.body_columns = Some(3);
        style.layout.body_gap_pt = Some(17.0);
        style.layout.regions.insert(
            "body".into(),
            durero_template::RegionOverrides {
                role: Some(RegionRole::Body),
                rect_pt: Some([60.0, 70.0, 400.0, 650.0]),
                columns: Some(2),
                gap_pt: Some(11.0),
            },
        );
        let p = resolved_params(Template::Article, false, None, None, &style);
        assert!((p.geo.ml - 60.0).abs() < 0.01);
        assert!((p.geo.mr - 135.28).abs() < 0.01);
        assert!((p.geo.mt - 70.0).abs() < 0.01);
        assert!((p.geo.mb - 121.89).abs() < 0.01);
        assert_eq!((p.geo.columns, p.geo.gutter), (2, 11.0));
        assert_eq!(p.geo.col_w(), (400.0 - 11.0) / 2.0);

        let cli_margin = resolved_params(Template::Article, false, None, Some(24.0), &style);
        assert_eq!(
            (
                cli_margin.geo.ml,
                cli_margin.geo.mr,
                cli_margin.geo.mt,
                cli_margin.geo.mb
            ),
            (24.0, 24.0, 24.0, 24.0)
        );
    }

    #[test]
    fn rechaza_regiones_fuera_de_la_pagina_efectiva_y_marcos_sin_area() {
        let mut style = StyleOverrides::default();
        style.layout.regions.insert(
            "body".into(),
            durero_template::RegionOverrides {
                role: Some(RegionRole::Body),
                rect_pt: Some([100.0, 20.0, 600.0, 500.0]),
                ..Default::default()
            },
        );
        assert!(validate_style_layout(Template::Article, None, None, &style)
            .unwrap_err()
            .contains("region.body.rect_pt"));

        style.layout.regions.clear();
        style.margins_pt = Some([420.0, 400.0, 420.0, 400.0]);
        assert!(validate_style_layout(Template::Article, None, None, &style)
            .unwrap_err()
            .contains("no deja área"));
    }

    #[test]
    fn rechaza_adornos_fuera_de_pagina_efectiva_por_flag() {
        let source = r##"durt_version = 2
page.width_pt = 612
page.height_pt = 792
ornament.mark.kind = "rect"
ornament.mark.rect_pt = [500, 700, 100, 80]
ornament.mark.fill = "#123456"
"##;
        let style = durero_template::parse("effective-ornament.durt", source)
            .unwrap()
            .validate()
            .unwrap()
            .style_overrides();
        let error = validate_style_layout(Template::Article, Some((419.53, 595.28)), None, &style)
            .unwrap_err();
        assert!(error.contains("ornament.mark.rect_pt"), "{error}");
    }

    #[test]
    fn pdf_resuelve_regiones_de_maestro_y_salto_de_seccion() {
        let mut style = StyleOverrides::default();
        style.layout.flow = Some(LayoutFlow::SectionBreak);
        style.layout.regions.insert(
            "cover".into(),
            durero_template::RegionOverrides {
                role: Some(RegionRole::Cover),
                rect_pt: Some([20.0, 30.0, 500.0, 700.0]),
                ..Default::default()
            },
        );
        style.layout.regions.insert(
            "header".into(),
            durero_template::RegionOverrides {
                role: Some(RegionRole::Header),
                rect_pt: Some([40.0, 25.0, 510.0, 24.0]),
                ..Default::default()
            },
        );
        style.layout.regions.insert(
            "footer".into(),
            durero_template::RegionOverrides {
                role: Some(RegionRole::Footer),
                rect_pt: Some([40.0, 800.0, 510.0, 20.0]),
                ..Default::default()
            },
        );
        let p = resolved_params(Template::Article, false, None, None, &style);
        assert!(p.section_break && p.cover);
        assert_eq!(p.cover_region, Some([20.0, 30.0, 500.0, 700.0]));
        assert_eq!(p.header_region, Some([40.0, 25.0, 510.0, 24.0]));
        assert_eq!(p.footer_region, Some([40.0, 800.0, 510.0, 20.0]));
        let cover = cover_geo(&p);
        assert_eq!((cover.ml, cover.mt), (20.0, 30.0));
        assert!((cover.mr - 75.28).abs() < 0.01);
        assert!((cover.mb - 111.89).abs() < 0.01);

        let mut document =
            doc::parse("title Flujo\n\nsection Una\n\nTexto uno.\n\nsection Dos\n\nTexto dos.\n")
                .unwrap();
        let numbering = doc::number_document(&mut document);
        let values = BTreeMap::new();
        let ctx = Ctx {
            values: &values,
            labels: &numbering.labels,
            p: &p,
            mf: MathFonts::sans(),
            refs: doc::reference_map(&document),
            numbering: &numbering,
            template: document.template,
            heading_font: None,
            caption_font: None,
            mono_font: None,
            style_within: None,
            style_occurrence: 0,
            style_is_last: false,
        };
        let mut notes = Vec::new();
        let mut images = Vec::new();
        let elements = body_els(&document, &ctx, &mut notes, &mut images, None).body;
        assert_eq!(
            elements
                .iter()
                .filter(|element| matches!(element, El::PageBreak))
                .count(),
            1,
            "solo los límites entre secciones fuerzan salto"
        );
        let flow = Flow {
            els: elements,
            geo: p.geo,
            bg: None,
            new_page_before: true,
            top: None,
            cover: false,
        };
        let mut note_page = BTreeMap::new();
        let mut anchors = BTreeMap::new();
        assert_eq!(
            paginate(&[flow], &BTreeMap::new(), &mut note_page, &mut anchors).len(),
            2,
            "dos secciones deben empezar en páginas distintas"
        );

        let continuous = resolved_params(
            Template::Article,
            false,
            None,
            None,
            &StyleOverrides::default(),
        );
        assert!(!continuous.section_break);
    }

    #[test]
    fn tip11_evita_la_linea_final_con_una_palabra() {
        let p = params(Template::Article);
        let values = BTreeMap::new();
        let labels = BTreeMap::new();
        let numbering = Numbering::default();
        let c = ctx(&p, &labels, &numbering, &values);

        let ws = words_of(&["aaa", "bbb", "ccc", "ddd", "eee", "fff", "ggg"]);
        // ancho que cabe 4 palabras (3 huecos) pero no la 5ª → última línea quedaría con 3.
        let w1 = ws[0].w;
        let space = fonts::text_w(" ", 10.5, Font::Times);
        let max_w = w1 * 4.0 + space * 3.0 + 1.0;
        let lines = break_lines(&c, &ws, max_w, 14.0, false, space);
        assert!(lines.len() >= 2, "debe haber al menos dos líneas");
        let last_n = palabras_de(lines.last().unwrap());
        assert!(
            last_n >= 2,
            "la última línea no debe quedar con {} palabra(s)",
            last_n
        );
    }

    #[test]
    fn ttf_emite_fuente_type0_y_preserva_unicode_no_winansi() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
        if !path.exists() {
            eprintln!("skip: fixture TTF no encontrada");
            return;
        }
        let mut document = doc::parse("title Prueba Unicode\n\nTexto: á Ω Ж y Latin Extended Ā.\n")
            .expect("documento de fixture válido");
        let numbering = doc::number_document(&mut document);
        let pdf = render_with_style_and_fonts(
            &document,
            &BTreeMap::new(),
            &numbering,
            None,
            Some(&path),
            false,
            None,
            None,
            &StyleOverrides::default(),
            LocalFontBytes::default(),
        )
        .expect("glifos Unicode presentes en el fixture");
        let raw = String::from_utf8_lossy(&pdf);
        assert!(raw.contains("/Subtype /Type0"));
        assert!(raw.contains("/Encoding /Identity-H"));
        assert!(raw.contains("/Subtype /CIDFontType2"));
        assert!(raw.contains("/CIDToGIDMap"));
        assert!(raw.contains("/ToUnicode"));
    }

    #[test]
    fn cadena_unicode_emite_un_recurso_type0_por_fuente_que_aporta_glifos() {
        let primary = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
        let fallback = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-assets/fonts/IPAGothic.ttf");
        if !primary.exists() || !fallback.exists() {
            panic!("faltan fixtures locales de fallback Latin/CJK");
        }
        let primary = std::fs::read(primary).unwrap();
        let fallback = std::fs::read(fallback).unwrap();
        let mut document = doc::parse("title Mixed scripts\n\nLatin: á. CJK: 中.\n").unwrap();
        let numbering = doc::number_document(&mut document);
        let pdf = render_with_font_chain(
            &document,
            &BTreeMap::new(),
            &numbering,
            None,
            &[primary.as_slice(), fallback.as_slice()],
        )
        .unwrap();
        let pdf_again = render_with_font_chain(
            &document,
            &BTreeMap::new(),
            &numbering,
            None,
            &[primary.as_slice(), fallback.as_slice()],
        )
        .unwrap();
        assert_eq!(pdf, pdf_again, "fallback PDF debe ser determinista");
        let raw = String::from_utf8_lossy(&pdf);
        assert_eq!(raw.matches("/Subtype /Type0").count(), 2);
        assert!(raw.contains("/F15 ") && raw.contains("/F16 "));
        assert_eq!(raw.matches("/Subtype /CIDFontType2").count(), 2);
    }

    #[test]
    fn fallback_durt_por_rol_emite_fuentes_unicode_y_actualtext() {
        let primary_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
        let fallback_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-assets/fonts/IPAGothic.ttf");
        if !primary_path.exists() || !fallback_path.exists() {
            panic!("faltan fixtures locales Latin/CJK");
        }
        let primary = std::fs::read(primary_path).unwrap();
        let fallback = std::fs::read(fallback_path).unwrap();
        let fallback_slices = [fallback.as_slice()];
        let mut document = doc::parse("title Mixed roles\n\nLatin á and CJK 中.\n").unwrap();
        let numbering = doc::number_document(&mut document);
        let pdf = render_with_style_and_fonts(
            &document,
            &BTreeMap::new(),
            &numbering,
            None,
            None,
            false,
            None,
            None,
            &StyleOverrides::default(),
            LocalFontBytes {
                body: Some(primary.as_slice()),
                body_fallbacks: &fallback_slices,
                ..LocalFontBytes::default()
            },
        )
        .unwrap();
        let pdf_again = render_with_style_and_fonts(
            &document,
            &BTreeMap::new(),
            &numbering,
            None,
            None,
            false,
            None,
            None,
            &StyleOverrides::default(),
            LocalFontBytes {
                body: Some(primary.as_slice()),
                body_fallbacks: &fallback_slices,
                ..LocalFontBytes::default()
            },
        )
        .unwrap();
        assert_eq!(pdf, pdf_again, "fallback .durt debe ser determinista");
        let raw = String::from_utf8_lossy(&pdf);
        assert_eq!(raw.matches("/Subtype /Type0").count(), 2);
        assert!(raw.contains("/F15 15 0 R") && raw.contains("/F16 21 0 R"));
        assert!(raw.contains("/ToUnicode 18 0 R"));

        let mut missing = doc::parse("title Missing fallback\n\nEmoji: 🫠\n").unwrap();
        let missing_numbering = doc::number_document(&mut missing);
        let missing_error = render_with_style_and_fonts(
            &missing,
            &BTreeMap::new(),
            &missing_numbering,
            None,
            None,
            false,
            None,
            None,
            &StyleOverrides::default(),
            LocalFontBytes {
                body: Some(primary.as_slice()),
                body_fallbacks: &fallback_slices,
                ..LocalFontBytes::default()
            },
        )
        .unwrap_err();
        assert!(missing_error.contains("error[D0903]"), "{missing_error}");

        let mut marks = doc::parse("title Unsupported marks\n\nCafe\u{301}\n").unwrap();
        let marks_numbering = doc::number_document(&mut marks);
        let marks_error = render_with_style_and_fonts(
            &marks,
            &BTreeMap::new(),
            &marks_numbering,
            None,
            None,
            false,
            None,
            None,
            &StyleOverrides::default(),
            LocalFontBytes {
                body: Some(primary.as_slice()),
                body_fallbacks: &fallback_slices,
                ..LocalFontBytes::default()
            },
        )
        .unwrap_err();
        assert!(marks_error.contains("error[D0902]"), "{marks_error}");
    }

    #[test]
    fn ttf_rechaza_caracter_sin_glifo_en_vez_de_sustituirlo() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
        if !path.exists() {
            return;
        }
        let mut document = doc::parse("title Missing glyph\n\nCJK: 中\n").unwrap();
        let numbering = doc::number_document(&mut document);
        let error = render_with_style_and_fonts(
            &document,
            &BTreeMap::new(),
            &numbering,
            None,
            Some(&path),
            false,
            None,
            None,
            &StyleOverrides::default(),
            LocalFontBytes::default(),
        )
        .unwrap_err();
        assert!(error.contains("U+4E2D"), "{error}");
    }

    /// TIP-11 no altera la partición cuando la última línea ya está bien.
    #[test]
    fn tip11_no_toca_una_distribucion_sana() {
        let p = params(Template::Article);
        let values = BTreeMap::new();
        let labels = BTreeMap::new();
        let numbering = Numbering::default();
        let c = ctx(&p, &labels, &numbering, &values);
        let ws = words_of(&["uno", "dos", "tres", "cuatro", "cinco", "seis"]);
        let space = fonts::text_w(" ", 10.5, Font::Times);
        let max_w = ws[0].w * 3.0 + space * 2.0 + 1.0;
        let lines = break_lines(&c, &ws, max_w, 14.0, false, space);
        let total: usize = lines.iter().map(palabras_de).sum();
        assert_eq!(total, 6, "no se pierde ninguna palabra");
    }
}
