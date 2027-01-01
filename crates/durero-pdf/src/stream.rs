//! Emisión de operaciones gráficas y texto PDF de bajo nivel.

use super::*;

pub(super) struct Stream {
    pub(super) buf: Vec<u8>,
    /// Caracteres que se dibujan (para el subset de fuente).
    pub(super) used: std::collections::BTreeSet<char>,
    unicode_mode: bool,
    role_unicode_mode: bool,
    page_index: usize,
    pub(super) unicode_texts: Vec<UnicodeTextOp>,
    pub(super) unsupported_base_chars: std::collections::BTreeSet<char>,
}

impl Stream {
    pub(super) fn new(unicode_mode: bool, role_unicode_mode: bool, page_index: usize) -> Stream {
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
    pub(super) fn s(&mut self, t: &str) {
        self.buf.extend_from_slice(t.as_bytes());
    }
    pub(super) fn marked_begin(&mut self, tag: &str, mcid: u32, actual_text: Option<&str>) {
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
    pub(super) fn color(&mut self, c: Color) {
        self.s(&format!("{:.3} {:.3} {:.3} rg ", c.0, c.1, c.2));
    }
    pub(super) fn text(&mut self, font: Font, size: f64, color: Color, x: f64, y: f64, text: &str) {
        self.text_with_tracking(font, size, color, x, y, 0.0, text);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_with_tracking(
        &mut self,
        font: Font,
        size: f64,
        color: Color,
        x: f64,
        y: f64,
        tracking_pt: f64,
        text: &str,
    ) {
        if self.unicode_mode && font == Font::Courier {
            self.unsupported_base_chars.extend(
                text.chars()
                    .filter(|ch| fonts::winansi(*ch) == b'?' && *ch != '?'),
            );
        }
        let role_font = matches!(
            font,
            Font::TemplateBody
                | Font::TemplateHeading
                | Font::TemplateHeadingBold
                | Font::TemplateCaption
                | Font::TemplateMono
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
                synthetic_bold: font == Font::TemplateHeadingBold,
                size,
                color,
                x,
                y,
                tracking_pt,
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
        let synthetic_bold = font == Font::TemplateHeadingBold;
        if synthetic_bold {
            self.s(&format!(
                "{:.3} {:.3} {:.3} RG 0.35 w 2 Tr ",
                color.0, color.1, color.2
            ));
        }
        self.s(&format!("{} {:.2} Tf ", font.res(), size));
        if tracking_pt != 0.0 {
            self.s(&format!("{tracking_pt:.3} Tc "));
        }
        self.s(&format!("1 0 0 1 {:.2} {:.2} Tm ", x, y));
        if fonts::has_kern(text, font) {
            // kerning real: [(tramo) k (tramo)] TJ (RFC-0003)
            self.s("[");
            for (run, k) in fonts::tj_runs(text, font) {
                let esc = fonts::pdf_escape(&run);
                self.buf.push(b'(');
                self.buf.extend_from_slice(&esc);
                self.buf.push(b')');
                if k != 0.0 {
                    self.s(&format!(" {:.0}", k));
                }
            }
            if tracking_pt != 0.0 {
                self.s("0 Tc ");
            }
            self.s(if synthetic_bold {
                "] TJ 0 Tr ET\n"
            } else {
                "] TJ ET\n"
            });
        } else {
            let bytes = fonts::winansi_bytes_for_font(text, font);
            let esc = fonts::pdf_escape(&bytes);
            self.buf.push(b'(');
            self.buf.extend_from_slice(&esc);
            self.s(") Tj ");
            if tracking_pt != 0.0 {
                self.s("0 Tc ");
            }
            self.s(if synthetic_bold { "0 Tr ET\n" } else { "ET\n" });
        }
    }
    pub(super) fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Color) {
        self.s("q ");
        self.color(color);
        self.s(&format!("{:.2} {:.2} {:.2} {:.2} re f Q\n", x, y, w, h));
    }

    fn stroke_color(&mut self, color: Color) {
        self.s(&format!("{:.3} {:.3} {:.3} RG ", color.0, color.1, color.2));
    }

    pub(super) fn region(&mut self, region: &PdfRegionPaint, page_height: f64, fallback: Color) {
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

    pub(super) fn ornament(&mut self, ornament: &PdfOrnament, page_height: f64) {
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
