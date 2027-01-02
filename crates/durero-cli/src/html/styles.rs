//! Tokens, geometría y reglas CSS del render HTML.

use super::*;

pub(super) fn design_region_css(design: &template::DesignModel, scope: &str) -> String {
    let ids: std::collections::BTreeSet<String> = design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("region.")?
                .split_once('.')
                .map(|(id, _)| id.to_owned())
        })
        .collect();
    let mut css = String::new();
    for id in ids {
        let role = match design.get(&format!("region.{id}.role")) {
            Some(Value::String(role)) => role.as_str(),
            _ => continue,
        };
        let class = match role {
            "cover" => "durt-cover-region",
            "body" => "durt-body-region",
            "header" => "durt-header-region",
            "footer" => "durt-footer-region",
            _ => continue,
        };
        let side = match design.get(&format!("region.{id}.border_side")) {
            Some(Value::String(side)) => match side.as_str() {
                "top" | "right" | "bottom" | "left" => Some(side.as_str()),
                _ => None,
            },
            _ => None,
        };
        let mut declarations = BTreeMap::<&str, String>::new();
        if let Some(Value::String(color)) = design.get(&format!("region.{id}.background")) {
            if let Some(color) = parse_css_hex(color) {
                declarations.insert("background-color", color);
            }
        }
        if let Some(Value::Number(width)) = design.get(&format!("region.{id}.border_width_pt")) {
            declarations.insert(
                match side {
                    Some(side) => match side {
                        "top" => "border-top-width",
                        "right" => "border-right-width",
                        "bottom" => "border-bottom-width",
                        _ => "border-left-width",
                    },
                    None => "border-width",
                },
                format!("{width}pt"),
            );
            declarations.insert("border-style", "solid".into());
        }
        if let Some(Value::String(color)) = design.get(&format!("region.{id}.border_color")) {
            if let Some(color) = parse_css_hex(color) {
                declarations.insert(
                    match side {
                        Some(side) => match side {
                            "top" => "border-top-color",
                            "right" => "border-right-color",
                            "bottom" => "border-bottom-color",
                            _ => "border-left-color",
                        },
                        None => "border-color",
                    },
                    color,
                );
            }
        }
        if declarations.is_empty() {
            continue;
        }
        css.push_str(&format!("{scope} .{class} {{"));
        for (property, value) in declarations {
            css.push_str(&format!(" {property}: {value};"));
        }
        css.push('}');
    }
    css
}

/// Genera CSS solo desde tokens tipados; no evalúa ni interpola texto del `.durt`.
pub(super) fn template_style_css(
    style: &template::StyleOverrides,
    profile: doc::Template,
    theme_explicit: bool,
    page_size: Option<&str>,
    margin: Option<f64>,
) -> String {
    let mut css = String::new();
    if style
        .design
        .iter()
        .any(|(key, _)| key.starts_with("ornament."))
    {
        css.push_str(".durt-ornaments{position:absolute;left:0;top:0;width:auto;height:auto;pointer-events:none}.durt-ornaments-background{z-index:-1}.durt-ornaments-foreground{z-index:10}\n@media print{main{position:relative}.durt-ornaments{position:absolute;inset:auto;left:0;top:0;width:auto;height:auto}}\n");
    }
    let scope = format!("body.template-{}", profile.name());
    for (key, output_name, family) in TEMPLATE_FONT_OUTPUTS {
        let (primary, fallbacks) = match key {
            "font.body" => (style.fonts.body.as_ref(), &style.fonts.body_fallbacks),
            "font.heading" => (style.fonts.heading.as_ref(), &style.fonts.heading_fallbacks),
            "font.caption" => (style.fonts.caption.as_ref(), &style.fonts.caption_fallbacks),
            "font.mono" => (style.fonts.mono.as_ref(), &style.fonts.mono_fallbacks),
            _ => (None, &style.fonts.body_fallbacks),
        };
        if primary.is_none() {
            continue;
        }
        css.push_str(&format!(
            "@font-face {{ font-family: '{}'; src: url('{}') format('truetype'); font-weight: normal; font-style: normal; font-display: swap; }}",
            family, output_name
        ));
        let role = key.strip_prefix("font.").unwrap_or(key);
        let mut families = vec![format!("'{}'", family)];
        for index in 1..=fallbacks.len() {
            let fallback_family = format!("{}Fallback{}", family, index);
            let filename = format!("fonts/durero-font-{role}-fallback-{index}.ttf");
            css.push_str(&format!(
                "@font-face {{ font-family: '{}'; src: url('{}') format('truetype'); font-weight: normal; font-style: normal; font-display: swap; }}",
                fallback_family, filename
            ));
            families.push(format!("'{}'", fallback_family));
        }
        let generic = if key == "font.mono" {
            "monospace"
        } else {
            "sans-serif"
        };
        let stack = format!("{}, {}", families.join(", "), generic);
        let rule = match key {
            "font.body" => format!("{} main {{ font-family: {}; }}", scope, stack),
            "font.heading" => format!("{} h1.doc, {} h1:not(.doc), {} h2, {} h3, {} h4, {} .refhead {{ font-family: {}; }}", scope, scope, scope, scope, scope, scope, stack),
            "font.caption" => format!("{} figure figcaption, {} table caption {{ font-family: {}; }}", scope, scope, stack),
            "font.mono" => format!("{} code, {} pre {{ font-family: {}; }}", scope, scope, stack),
            _ => String::new(),
        };
        css.push_str(&rule);
    }
    let (base_width, base_height) = durero_pdf::default_page_size(profile);
    let (base_columns, base_gap) = durero_pdf::default_body_columns(profile);
    let default_margins = durero_pdf::default_page_margins(profile);
    let cli_size = match page_size {
        Some("A4") => Some((595.28, 841.89)),
        Some("A5") => Some((419.53, 595.28)),
        Some("B5") => Some((499.84, 708.66)),
        _ => None,
    };
    let width = cli_size
        .map(|size| size.0)
        .or(style.page_width_pt)
        .unwrap_or(base_width);
    let height = cli_size
        .map(|size| size.1)
        .or(style.page_height_pt)
        .unwrap_or(base_height);
    if style.page_width_pt.is_some() || style.page_height_pt.is_some() {
        css.push_str(&format!(
            "@page {{ size: {:.2}pt {:.2}pt; }}",
            style.page_width_pt.unwrap_or(base_width),
            style.page_height_pt.unwrap_or(base_height)
        ));
    }
    if let Some([top, right, bottom, left]) = style.margins_pt {
        css.push_str(&format!(
            "@page {{ margin: {:.2}pt {:.2}pt {:.2}pt {:.2}pt; }}",
            top, right, bottom, left
        ));
    }

    let region = |role| {
        style
            .layout
            .regions
            .values()
            .find(|region| region.role == Some(role))
    };
    let body_region = region(template::RegionRole::Body);
    let cover_region = region(template::RegionRole::Cover);
    let header_region = region(template::RegionRole::Header);
    let footer_region = region(template::RegionRole::Footer);
    let has_layout = style.layout.body_columns.is_some()
        || style.layout.body_gap_pt.is_some()
        || style.layout.flow.is_some()
        || !style.layout.regions.is_empty();

    let margins_for_rect = |[x, y, w, h]: [f64; 4]| [y, width - x - w, height - y - h, x];
    let body_margins = if let Some(margin) = margin {
        [margin; 4]
    } else if let Some(rect) = body_region.and_then(|region| region.rect_pt) {
        margins_for_rect(rect)
    } else {
        style.margins_pt.unwrap_or(default_margins)
    };
    // When the declared header sits above the body box, start the named page
    // at the header and let its in-flow height/margin reserve the body inset.
    // This avoids pulling a negative-margin header back onto the preceding
    // cover page in Chromium while preserving the body's declared top edge.
    let mut paged_body_margins = body_margins;
    if margin.is_none() {
        if let (Some([_, header_y, _, _]), Some([_, body_y, _, _])) = (
            header_region.and_then(|region| region.rect_pt),
            body_region.and_then(|region| region.rect_pt),
        ) {
            paged_body_margins[0] = header_y.min(body_y);
        }
    }
    if has_layout {
        css.push_str(&format!(
            "@page durero-body {{ size: {:.2}pt {:.2}pt; margin: {:.2}pt {:.2}pt {:.2}pt {:.2}pt; }}",
            width, height, paged_body_margins[0], paged_body_margins[1], paged_body_margins[2], paged_body_margins[3]
        ));
        let columns = body_region
            .and_then(|region| region.columns)
            .or(style.layout.body_columns)
            .map(usize::from)
            .unwrap_or(base_columns);
        let gap = body_region
            .and_then(|region| region.gap_pt)
            .or(style.layout.body_gap_pt)
            .unwrap_or(base_gap);
        css.push_str(&format!(
            ".durt-body-region {{ page: durero-body; column-count: {}; column-gap: {:.2}pt; }}",
            columns, gap
        ));
        css.push_str(
            ".durt-body-region [data-durt-column-span=\"all\"] { column-span: all; break-inside: avoid; page-break-inside: avoid; } .durt-body-region .durt-column-reset { display: block; height: 0; margin: 0; padding: 0; break-before: page; page-break-before: always; } .durt-body-region .durt-column-step { display: block; height: 0; margin: 0; padding: 0; break-before: column; } .durt-body-region [data-durt-column] { break-inside: avoid; page-break-inside: avoid; }",
        );
        for column in 1..=columns {
            for span in 2..=columns.saturating_sub(column - 1) {
                let width_percent = 100.0 * span as f64 / columns as f64;
                let width_gap = gap * (columns - span) as f64 / columns as f64;
                let offset_percent = 100.0 * (column as f64 - 1.0) / columns as f64;
                let offset_gap = gap * (column as f64 - 1.0) / columns as f64;
                css.push_str(&format!(
                    ".durt-body-region [data-durt-column=\"{column}\"][data-durt-column-span=\"{span}\"] {{ column-span: all; width: calc({width_percent:.4}% - {width_gap:.2}pt); margin-left: calc({offset_percent:.4}% + {offset_gap:.2}pt); box-sizing: border-box; break-inside: avoid; page-break-inside: avoid; }}"
                ));
            }
        }
    }
    if let Some([x, y, w, h]) = cover_region.and_then(|region| region.rect_pt) {
        let cover_margins = margins_for_rect([x, y, w, h]);
        css.push_str(&format!(
            "@page durero-cover {{ size: {:.2}pt {:.2}pt; margin: {:.2}pt {:.2}pt {:.2}pt {:.2}pt; }}.durt-cover-region {{ page: durero-cover; break-after: page; page-break-after: always; }}",
            width, height, cover_margins[0], cover_margins[1], cover_margins[2], cover_margins[3]
        ));
    }
    if let Some([x, y, w, h]) = header_region.and_then(|region| region.rect_pt) {
        // CSS paged-media counters/fixed descendants differ across browsers and
        // can paint over the cover. Keep the header in flow while preserving its
        // declared offset from the body region and reserving the body top inset.
        let [body_x, body_y, _, _] = body_region.and_then(|region| region.rect_pt).unwrap_or([
            body_margins[3],
            body_margins[0],
            0.0,
            0.0,
        ]);
        let page_top = paged_body_margins[0];
        let margin_top = (y - page_top).max(0.0);
        let margin_bottom = (body_y - y - h).max(0.0);
        // A header can start left of the body box by design, but its right
        // edge must not exceed the body's right edge. Otherwise the header
        // increases the region's scroll width and can be clipped by a border
        // or print viewport in Chromium.
        let body_horizontal_borders = style
            .layout
            .regions
            .iter()
            .find(|(_, region)| region.role == Some(template::RegionRole::Body))
            .map(|(id, _)| {
                let width = match style.design.get(&format!("region.{id}.border_width_pt")) {
                    Some(Value::Number(width)) => *width,
                    _ => 0.0,
                };
                match style.design.get(&format!("region.{id}.border_side")) {
                    Some(Value::String(side)) if side == "left" => (width, 0.0),
                    Some(Value::String(side)) if side == "right" => (0.0, width),
                    Some(Value::String(side)) if side == "top" || side == "bottom" => (0.0, 0.0),
                    _ => (width, width),
                }
            })
            .unwrap_or((0.0, 0.0));
        let header_width = body_region
            .and_then(|region| region.rect_pt)
            .map(|[body_x, _, body_width, _]| {
                let content_right = body_x + body_width - body_horizontal_borders.1;
                w.min((content_right - x - body_horizontal_borders.0).max(0.0))
            })
            .unwrap_or(w);
        css.push_str(&format!(
            ".durt-body-region .durt-header-region {{ position: static; display: block; box-sizing: border-box; width: {:.2}pt; height: {:.2}pt; margin: {:.2}pt 0 {:.2}pt {:.2}pt; column-span: all; break-inside: avoid; page-break-inside: avoid; }}",
            header_width, h, margin_top, margin_bottom, x - body_x
        ));
    }
    if let Some([_, _, _, h]) = footer_region.and_then(|region| region.rect_pt) {
        css.push_str(&format!(
            ".durt-body-region .durt-footer-region {{ position: static; display: block; box-sizing: border-box; width: 100%; min-height: {:.2}pt; margin-top: 12pt; text-align: center; column-span: all; break-inside: avoid; page-break-inside: avoid; }}",
            h
        ));
    }
    if style.layout.flow == Some(template::LayoutFlow::SectionBreak) {
        css.push_str(".durt-body-region h2:not(:first-of-type) { break-before: page; page-break-before: always; }");
    }
    if style.design.version == 2 {
        css.push_str(
            ".durt-body-region p { break-inside: avoid-column; page-break-inside: avoid; }",
        );
        css.push_str(&format!(
            "@media screen {{ main {{ position: relative; display: flow-root; box-sizing: border-box; width: {:.2}pt; max-width: none; margin: 0 auto; padding: 0; }} }}",
            width
        ));
        if let Some([x, y, w, h]) = cover_region.and_then(|region| region.rect_pt) {
            let right = width - x - w;
            let bottom = height - y - h;
            css.push_str(&format!(
                "@media screen {{ .durt-cover-region {{ display: block; box-sizing: border-box; width: {:.2}pt; height: {:.2}pt; margin: {:.2}pt {:.2}pt {:.2}pt {:.2}pt; }} }}",
                w, h, y, right, bottom, x
            ));
        }
        if let Some([x, y, w, h]) = body_region.and_then(|region| region.rect_pt) {
            css.push_str(&format!(
                "@media screen {{ .durt-body-region {{ box-sizing: border-box; width: {:.2}pt; min-height: {:.2}pt; margin-top: {:.2}pt; margin-left: {:.2}pt; }} }}",
                w, h, y, x
            ));
        }
    }
    css.push_str(&design_region_css(&style.design, &scope));
    if style.design.version == 2 {
        css.push_str(&format!(
            "{scope} .toc {{ font-size: 9pt; }} {scope} .toc-title {{ color: inherit; font-weight: 700; }} {scope} .toc a {{ color: inherit; }}"
        ));
        if let Some(accent) = style.palette.accent {
            let accent = css_rgb(accent);
            css.push_str(&format!(
                "{scope} blockquote.quote {{ border: 0; border-top: 0.70pt solid {accent}; border-bottom: 0.70pt solid {accent}; padding: 3pt 0 3pt 12pt; margin: 3pt 0 5pt; }}"
            ));
        }
    }

    // El modo oscuro explícito conserva su paleta de contraste; coincide con PDF.
    if !theme_explicit {
        let scope = format!("body.template-{}", profile.name());
        if let Some(color) = style.palette.background {
            css.push_str(&format!(
                "{} {{ background-color: {}; }}",
                scope,
                css_rgb(color)
            ));
        }
        if let Some(color) = style.palette.ink {
            css.push_str(&format!(
                "{}, {} main {{ color: {}; }}",
                scope,
                scope,
                css_rgb(color)
            ));
        }
        if let Some(color) = style.palette.accent {
            css.push_str(&format!(
                "{} h1.doc, {} h1:not(.doc), {} h2, {} h3, {} h4, {} a, {} .figlabel {{ color: {}; }}",
                scope, scope, scope, scope, scope, scope, scope, css_rgb(color)
            ));
        }
        if let Some(color) = style.palette.soft {
            css.push_str(&format!(
                "{} .byline, {} figcaption {{ color: {}; }}",
                scope,
                scope,
                css_rgb(color)
            ));
        }
        if let Some(color) = style.palette.rule {
            let color = css_rgb(color);
            css.push_str(&format!(
                "{} h1.doc, {} h2, {} figure, {} table, {} th, {} td, {} blockquote {{ border-color: {}; }}",
                scope, scope, scope, scope, scope, scope, scope, color
            ));
        }
    }
    css.push_str(&design_component_css(&style.design, &scope));
    if style.design.version == 2 {
        css.push_str("body.template-article a.fnback { color: #64748b; }");
    }
    if style.design.version == 2 {
        css.push_str("@media screen and (max-width: 830px) { main { width: 100%; margin: 0; } .durt-cover-region { width: calc(100% - 32px); height: auto; min-height: 0; margin: 48px 16px 0; } .durt-body-region { width: calc(100% - 32px); min-height: 0; margin: 24px 16px 0; column-count: 1; column-gap: 0; } .durt-body-region .durt-header-region, .durt-body-region .durt-footer-region { width: 100%; margin-left: 0; } .durt-ornaments { width: 100%; height: auto; } .durt-body-region p { text-align: left; } .durt-body-region h2:first-of-type { margin-top: 14px; } }");
    }
    css
}

pub(super) fn design_component_css(design: &template::DesignModel, scope: &str) -> String {
    let selectors: BTreeMap<&str, &str> = [
        ("page", "body"),
        ("body", "main"),
        ("title", "h1.doc"),
        ("byline", ".byline"),
        ("h1", "h2"),
        ("h2", "h3"),
        ("h3", "h4"),
        ("h4", "h4"),
        ("paragraph", "p"),
        ("list", "ul, ol"),
        ("quote", "blockquote"),
        ("note", ".theorem, .note, aside.note"),
        ("code", "pre, code, .v"),
        ("table", "table"),
        ("table-head", "thead th"),
        ("table-row", "tbody tr"),
        ("table-caption", "table caption"),
        ("figure", "figure"),
        ("figure-caption", "figcaption"),
        ("footnote", ".footnotes, .footnotes a.fnback"),
        ("reference", ".references"),
        ("link", "a"),
        ("math", ".eq"),
        ("header", ".durt-header-region"),
        ("footer", ".durt-footer-region"),
        ("rule", "hr"),
        ("toc", ".toc"),
        ("cover", ".durt-cover-region"),
    ]
    .into_iter()
    .collect();
    let mut grouped = BTreeMap::<String, BTreeMap<&'static str, String>>::new();
    for (key, value) in design.iter() {
        let Some(rest) = key.strip_prefix("style.") else {
            continue;
        };
        let Some((component, property)) = rest.split_once('.') else {
            continue;
        };
        let Some(base_selector) = selectors.get(component) else {
            continue;
        };
        let selector = if component == "page" {
            scope.to_owned()
        } else if property == "hanging_indent_pt" && component == "paragraph" {
            format!("{scope} {base_selector}[data-durt-label]")
        } else if matches!(property, "fit" | "width_pt") && component == "figure" {
            format!("{scope} {base_selector} img")
        } else {
            base_selector
                .split(", ")
                .map(|part| format!("{scope} {part}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let Some((property_name, mut css_value)) = design_property_css(property, value) else {
            continue;
        };
        if property == "width_pt" {
            css_value.push_str(" !important");
        }
        let declarations = grouped.entry(selector).or_default();
        declarations.insert(property_name, css_value);
        if property == "hanging_indent_pt" {
            if let Value::Number(indent) = value {
                declarations.insert("text-indent", format!("-{indent}pt"));
            }
        }
        if property == "border_width_pt" {
            declarations.insert("border-style", "solid".into());
        }
    }
    let mut selector_rules =
        Vec::<(usize, i32, String, String, BTreeMap<&'static str, String>)>::new();
    let selector_names: std::collections::BTreeSet<_> = design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("selector.")?
                .split_once('.')
                .map(|(name, _)| name.to_owned())
        })
        .collect();
    for name in selector_names {
        let mut predicates = Vec::new();
        for (field, attribute) in [
            ("component", "data-durt-component"),
            ("label", "data-durt-label"),
            ("within", "data-durt-within"),
        ] {
            if let Some(Value::String(value)) = design.get(&format!("selector.{name}.{field}")) {
                let operator = if field == "within" { "~=" } else { "=" };
                predicates.push(format!(
                    "[{attribute}{operator}\"{}\"]",
                    css_string_literal(value)
                ));
            }
        }
        if let Some(Value::Number(level)) = design.get(&format!("selector.{name}.heading_level")) {
            predicates.push(format!("[data-durt-heading-level=\"{:.0}\"]", level));
        }
        if let Some(Value::String(occurrence)) = design.get(&format!("selector.{name}.occurrence"))
        {
            let predicate = match occurrence.as_str() {
                "first" => "[data-durt-first]".to_owned(),
                "last" => "[data-durt-last]".to_owned(),
                "odd" | "even" => format!("[data-durt-occurrence-parity=\"{occurrence}\"]"),
                index => format!("[data-durt-occurrence=\"{index}\"]"),
            };
            predicates.push(predicate);
        }
        if predicates.is_empty() {
            continue;
        }
        let target = format!("{scope} {}", predicates.join(""));
        let paragraph_selector = matches!(
            design.get(&format!("selector.{name}.component")),
            Some(Value::String(component)) if component == "paragraph"
        );
        let selector_has_label = predicates
            .iter()
            .any(|predicate| predicate.starts_with("[data-durt-label="));
        let Some(Value::String(style_name)) = design.get(&format!("selector.{name}.style")) else {
            continue;
        };
        let figure_selector = matches!(
            design.get(&format!("selector.{name}.component")),
            Some(Value::String(component)) if component == "figure"
        );
        let mut declarations_by_target = BTreeMap::<String, BTreeMap<&'static str, String>>::new();
        for (property, value) in design.named_style(style_name) {
            if let Some((css_name, mut css_value)) = design_property_css(&property, &value) {
                if property == "width_pt" {
                    css_value.push_str(" !important");
                }
                let property_target =
                    if figure_selector && matches!(property.as_str(), "width_pt" | "fit") {
                        format!("{target} img")
                    } else if property == "hanging_indent_pt"
                        && paragraph_selector
                        && !selector_has_label
                    {
                        format!("{target}[data-durt-label]")
                    } else {
                        target.clone()
                    };
                let declarations = declarations_by_target.entry(property_target).or_default();
                declarations.insert(css_name, css_value);
                if property == "hanging_indent_pt" {
                    if let Value::Number(indent) = value {
                        declarations.insert("text-indent", format!("-{indent}pt"));
                    }
                }
                if property == "border_width_pt" {
                    declarations.insert("border-style", "solid".into());
                }
            }
        }
        if declarations_by_target.is_empty() {
            continue;
        }
        let specificity = [
            "component",
            "label",
            "heading_level",
            "within",
            "occurrence",
        ]
        .iter()
        .filter(|field| design.get(&format!("selector.{name}.{field}")).is_some())
        .count();
        let priority = match design.get(&format!("selector.{name}.priority")) {
            Some(Value::Number(n)) => *n as i32,
            _ => 0,
        };
        for (target, declarations) in declarations_by_target {
            selector_rules.push((specificity, priority, name.clone(), target, declarations));
        }
    }
    selector_rules.sort_by(|a, b| (a.0, a.1, &a.2, &a.3).cmp(&(b.0, b.1, &b.2, &b.3)));

    let mut css = String::new();
    for (selector, declarations) in grouped {
        css.push_str(&selector);
        css.push_str(" {");
        for (name, value) in declarations {
            css.push_str(&format!(" {name}: {value};"));
        }
        css.push('}');
    }
    for (_, _, _, selector, declarations) in selector_rules {
        css.push_str(&selector);
        css.push_str(" {");
        for (name, value) in declarations {
            css.push_str(&format!(" {name}: {value};"));
        }
        css.push('}');
    }
    css
}

pub(super) fn design_ornament_svg(
    design: &template::DesignModel,
    page_width: f64,
    page_height: f64,
    target_layer: &str,
) -> String {
    let names: std::collections::BTreeSet<String> = design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("ornament.")?
                .split_once('.')
                .map(|(name, _)| name.to_owned())
        })
        .collect();
    let mut shapes = String::new();
    for name in names {
        let layer = match design.get(&format!("ornament.{name}.layer")) {
            Some(Value::String(layer)) => layer.as_str(),
            _ => "foreground",
        };
        if layer != target_layer {
            continue;
        }
        let kind = match design.get(&format!("ornament.{name}.kind")) {
            Some(Value::String(kind)) => kind.as_str(),
            _ => continue,
        };
        let Some(Value::NumberList(rect)) = design.get(&format!("ornament.{name}.rect_pt")) else {
            continue;
        };
        if rect.len() != 4 {
            continue;
        }
        let [x, y, width, height] = [rect[0], rect[1], rect[2], rect[3]];
        let color = |property: &str| match design.get(&format!("ornament.{name}.{property}")) {
            Some(Value::String(value)) => parse_css_hex(value).unwrap_or_else(|| "none".into()),
            _ => "none".into(),
        };
        let fill = color("fill");
        let stroke = color("stroke");
        let stroke_width = match design.get(&format!("ornament.{name}.stroke_width_pt")) {
            Some(Value::Number(width)) => *width,
            _ => 1.0,
        };
        let shape = match kind {
            "line" => format!(
                "<line x1=\"{x}\" y1=\"{y}\" x2=\"{}\" y2=\"{}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"/>",
                x + width,
                y + height
            ),
            "rect" => format!(
                "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"/>",
            ),
            "circle" => format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"/>",
                x + width / 2.0,
                y + height / 2.0,
                width.min(height) / 2.0
            ),
            _ => continue,
        };
        shapes.push_str(&shape);
    }
    if shapes.is_empty() {
        return String::new();
    }
    format!(
        "<svg aria-hidden=\"true\" class=\"durt-ornaments durt-ornaments-{target_layer}\" viewBox=\"0 0 {page_width} {page_height}\" width=\"{page_width}pt\" height=\"{page_height}pt\" preserveAspectRatio=\"none\">{shapes}</svg>"
    )
}

fn design_property_css(property: &str, value: &Value) -> Option<(&'static str, String)> {
    let (name, css_value) = match (property, value) {
        ("size_pt", Value::Number(n)) => ("font-size", format!("{n}pt")),
        ("weight", Value::Number(n)) => ("font-weight", format!("{n:.0}")),
        ("leading_ratio", Value::Number(n)) => ("line-height", format!("{n}")),
        ("tracking_pt", Value::Number(n)) => ("letter-spacing", format!("{n}pt")),
        ("indent_pt", Value::Number(n)) => ("text-indent", format!("{n}pt")),
        ("hanging_indent_pt", Value::Number(n)) => ("padding-left", format!("{n}pt")),
        ("space_before_pt", Value::Number(n)) => ("margin-top", format!("{n}pt")),
        ("space_after_pt", Value::Number(n)) => ("margin-bottom", format!("{n}pt")),
        ("border_width_pt", Value::Number(n)) => ("border-width", format!("{n}pt")),
        ("radius_pt", Value::Number(n)) => ("border-radius", format!("{n}pt")),
        ("width_pt", Value::Number(n)) => ("width", format!("{n}pt")),
        ("padding_pt" | "margin_pt", Value::NumberList(values)) if values.len() == 4 => (
            if property == "padding_pt" {
                "padding"
            } else {
                "margin"
            },
            values
                .iter()
                .map(|n| format!("{n}pt"))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        ("color" | "background" | "border_color", Value::String(color)) => (
            match property {
                "color" => "color",
                "background" => "background-color",
                _ => "border-color",
            },
            parse_css_hex(color)?,
        ),
        ("align", Value::String(align)) => (
            "text-align",
            match align.as_str() {
                "left" | "center" | "right" | "justify" | "start" | "end" => align.clone(),
                _ => return None,
            },
        ),
        ("fit", Value::String(fit)) if matches!(fit.as_str(), "contain" | "cover") => {
            ("object-fit", fit.clone())
        }
        _ => return None,
    };
    Some((name, css_value))
}

fn css_string_literal(value: &str) -> String {
    let mut escaped = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
            escaped.push(ch);
        } else {
            escaped.push('\\');
            escaped.push_str(&format!("{:x} ", ch as u32));
        }
    }
    escaped
}

fn parse_css_hex(value: &str) -> Option<String> {
    let digits = value.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", digits.to_ascii_lowercase()))
}

fn css_rgb(color: template::Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
}

/// Tema oscuro común para las plantillas; la paleta PDF se configura por separado.
pub(super) fn theme_css(theme: &str) -> &'static str {
    if theme == "dark" {
        r#"
body.theme-dark { background: #0e1520; color: #e7edf5; color-scheme: dark; }
body.theme-dark main { color: #e7edf5; }
body.theme-dark h1, body.theme-dark h2, body.theme-dark h3, body.theme-dark strong { color: #8fc1ff; }
body.theme-dark a { color: #9bcaff; }
body.theme-dark table, body.theme-dark th, body.theme-dark td { border-color: #435166; }
body.theme-dark blockquote, body.theme-dark .byline { color: #b6c3d4; }
body.theme-dark footer { color: #c1ccda; }
"#
    } else {
        ""
    }
}

pub(super) fn margin_css(margin: Option<f64>) -> String {
    margin
        .map(|m| format!("@page {{ margin: {:.2}pt; }}", m))
        .unwrap_or_default()
}

pub(super) fn page_size_css(page_size: Option<&str>) -> &'static str {
    match page_size {
        Some("A4") => "@page { size: A4; }",
        Some("A5") => "@page { size: A5; }",
        Some("B5") => "@page { size: B5; }",
        _ => "",
    }
}

/// CSS extra por plantilla (SPEC §12).
pub(super) fn template_css(t: doc::Template) -> &'static str {
    match t {
        doc::Template::Article => "",
        doc::Template::Magazine => {
            r#"
body.template-magazine { background: #f3efe6; }
body.template-magazine main { max-width: 980px; columns: 2; column-gap: 2.6rem; font-family: 'Times New Roman', Times, Georgia, serif; }
body.template-magazine h1.doc { column-span: all; font-size: 3.6rem; line-height: 1.02; text-transform: uppercase; letter-spacing: -.01em; border-top: 10px solid #16130f; padding-top: .35em; color: #16130f; }
body.template-magazine .byline { column-span: all; text-transform: uppercase; letter-spacing: .12em; font-size: .72rem; font-weight: 700; border-top: 2px solid #b02323; width: 6rem; padding-top: .5rem; margin: 0 0 2.2rem; color: #16130f; }
body.template-magazine .toc { column-span: all; border-top: 3px solid #16130f; border-bottom: 1px solid #16130f; margin-top: 0; }
body.template-magazine h2 { color: #b02323; font-size: 1.55rem; text-transform: uppercase; letter-spacing: .02em; border-bottom: 2px solid #b02323; padding-bottom: .15em; margin-top: 1.2em; column-span: none; }
body.template-magazine h2 + p::first-letter { float: left; font-size: 3.9em; line-height: .82; padding: .05em .08em 0 0; color: #b02323; font-weight: 700; }
body.template-magazine p { text-align: justify; hyphens: auto; }
body.template-magazine figure { margin: 1.2rem 0; }
body.template-magazine figcaption { border-top: 1px solid #16130f; padding-top: .3rem; font-size: .82rem; }
body.template-magazine .figlabel { color: #b02323; font-weight: 700; text-transform: uppercase; letter-spacing: .04em; margin-right: .3em; }
"#
        }
        doc::Template::Apa => {
            r#"
body.template-apa { background: #fff; }
body.template-apa main { max-width: 720px; font-family: 'Times New Roman', Times, serif; font-size: 12pt; line-height: 2; }
body.template-apa h1.doc { text-align: center; font-size: 12pt; font-weight: 700; margin: 0 0 .5em; }
body.template-apa .byline { text-align: center; font-size: 12pt; margin-bottom: 2em; font-family: 'Times New Roman', Times, serif; }
body.template-apa h2, body.template-apa h3, body.template-apa h4 { font-size: 12pt; margin: 0; }
body.template-apa h2 { text-align: center; font-weight: 700; }
body.template-apa h3 { font-weight: 700; text-align: left; }
body.template-apa h4 { font-weight: 400; font-style: italic; }
body.template-apa p { text-align: left; text-indent: .5in; margin: 0; }
body.template-apa .toc, body.template-apa nav.toc { display: none; }
body.template-apa figcaption { font-size: 12pt; }
body.template-apa .figlabel { font-weight: 700; font-style: italic; }
"#
        }
        doc::Template::Ieee => {
            r#"
body.template-ieee { background: #fff; }
body.template-ieee main { max-width: 900px; columns: 2; column-gap: 1.6rem; font-family: 'Times New Roman', Times, serif; font-size: 10pt; }
body.template-ieee h1.doc { column-span: all; text-align: center; font-size: 24pt; font-family: 'Times New Roman', Times, serif; margin: .4em 0 .2em; }
body.template-ieee .byline { column-span: all; text-align: center; font-style: italic; font-size: 11pt; margin-bottom: 1.4em; font-family: 'Times New Roman', Times, serif; }
body.template-ieee h2 { text-align: center; font-size: 10pt; font-variant: small-caps; font-weight: 400; margin: .9em 0 .3em; }
body.template-ieee h3 { font-style: italic; font-weight: 400; font-size: 10pt; }
body.template-ieee h4 { font-style: italic; font-size: 10pt; }
body.template-ieee p { text-align: justify; text-indent: 1.2em; margin: 0 0 .35em; hyphens: auto; }
body.template-ieee .toc { display: none; }
body.template-ieee figure { margin: .8rem 0; }
body.template-ieee figcaption { font-size: 8pt; }
"#
        }
        doc::Template::Letter => {
            r#"
@page { size: A4; margin: 25mm 28mm; }
body.template-letter { background: #fff; color: #202833; }
body.template-letter main { max-width: 690px; margin: 3rem auto; font: 1.08rem/1.55 Georgia, 'Times New Roman', serif; }
body.template-letter h1.doc { color: #1f4772; font-size: 2rem; font-weight: 600; border-bottom: 1px solid #9aafc5; padding-bottom: .45em; margin-bottom: 1.3em; }
body.template-letter .byline { color: #52647a; margin: 0 0 2em; }
body.template-letter h2 { color: #1f4772; font-size: 1.2rem; }
"#
        }
        doc::Template::Memo => {
            r#"
@page { size: A4; margin: 22mm 24mm; }
body.template-memo { background: #fff; color: #202833; }
body.template-memo main { max-width: 760px; margin: 2.5rem auto; font: 1rem/1.5 Arial, Helvetica, sans-serif; }
body.template-memo h1.doc { color: #842f1f; font-size: 1.85rem; text-transform: uppercase; letter-spacing: .06em; border-bottom: 4px solid #842f1f; padding-bottom: .35em; }
body.template-memo .byline { border-top: 1px solid #d6d0cc; padding-top: .75em; margin-bottom: 1.5em; color: #515860; }
body.template-memo h2 { color: #842f1f; font-size: 1.15rem; }
"#
        }
        doc::Template::PosterA0 => {
            r#"
@page { size: 841mm 1189mm; margin: 0; }
body.template-poster-a0 { background: #f3f6fa; color: #142033; }
body.template-poster-a0 main { box-sizing: border-box; width: 100%; min-height: 100vh; padding: 5vh 6vw; font: 2.2rem/1.4 Arial, Helvetica, sans-serif; }
body.template-poster-a0 h1.doc { color: #174f91; font-size: 5rem; line-height: 1.08; border-bottom: 8px solid #2676c9; padding-bottom: .25em; }
body.template-poster-a0 h2 { color: #174f91; font-size: 3.4rem; border-bottom: 2px solid #bdd1e8; }
body.template-poster-a0 h3 { color: #2676c9; font-size: 2.6rem; }
body.template-poster-a0 footer { display: none; }
"#
        }
        doc::Template::PosterA1 => {
            r#"
@page { size: 594mm 841mm; margin: 0; }
body.template-poster-a1 { background: #f3f6fa; color: #142033; }
body.template-poster-a1 main { box-sizing: border-box; width: 100%; min-height: 100vh; padding: 5vh 6vw; font: 1.65rem/1.4 Arial, Helvetica, sans-serif; }
body.template-poster-a1 h1.doc { color: #174f91; font-size: 3.8rem; line-height: 1.08; border-bottom: 6px solid #2676c9; padding-bottom: .25em; }
body.template-poster-a1 h2 { color: #174f91; font-size: 2.7rem; border-bottom: 2px solid #bdd1e8; }
body.template-poster-a1 h3 { color: #2676c9; font-size: 2rem; }
body.template-poster-a1 footer { display: none; }
"#
        }
        doc::Template::Slides => {
            r#"
@page { size: 13.333in 7.5in; margin: 0; }
body.template-slides { background: #f4f7fb; color: #142033; }
body.template-slides main { box-sizing: border-box; width: 100%; min-height: 100vh; padding: 7vh 7vw; font-family: Arial, Helvetica, sans-serif; font-size: 1.55rem; line-height: 1.35; }
body.template-slides h1.doc { color: #174f91; font-size: clamp(2.8rem, 7vw, 5.5rem); line-height: 1.04; border-bottom: 5px solid #2676c9; padding-bottom: .28em; margin: 0 0 .35em; }
body.template-slides .byline { color: #52647a; font-size: 1.25rem; margin: 0 0 2.2em; }
body.template-slides h2 { color: #174f91; font-size: 2.6rem; border-bottom: 2px solid #bdd1e8; padding-bottom: .22em; margin: 0 0 .55em; break-before: page; page-break-before: always; }
body.template-slides h2:first-of-type { break-before: auto; page-break-before: auto; }
body.template-slides h3 { color: #2676c9; font-size: 1.8rem; }
body.template-slides p { max-width: 48em; margin: .4em 0 .8em; }
body.template-slides ul, body.template-slides ol { padding-left: 1.2em; }
body.template-slides li { margin: .25em 0; }
body.template-slides figure { text-align: center; }
body.template-slides img { max-height: 45vh; object-fit: contain; }
body.template-slides footer { display: none; }
"#
        }
        doc::Template::Book => {
            r#"
body.template-book { background: #fbf9f4; }
body.template-book main { max-width: 660px; font-family: Georgia, 'Times New Roman', serif; font-size: 1.08rem; line-height: 1.72; }
body.template-book h1.doc { text-align: center; font-size: 2.5rem; font-weight: 700; margin-top: 1.2em; }
body.template-book .byline { text-align: center; font-style: italic; margin-bottom: 3em; font-family: Georgia, serif; }
body.template-book h2 { font-size: 1.7rem; border-bottom: 1px solid #999; padding-bottom: .15em; }
body.template-book h2 + p::first-letter { float: left; font-size: 3.6em; line-height: .84; padding: .04em .07em 0 0; font-weight: 700; }
body.template-book p { text-align: justify; text-indent: 1.4em; hyphens: auto; }
body.template-book .toc { text-align: left; }
"#
        }
    }
}

pub(crate) const CSS: &str = r#"
body { margin: 0; background: #faf9f7; color: #1a1a1a; font-family: Georgia, 'Times New Roman', serif; }
main { max-width: 700px; margin: 0 auto; padding: 4rem 1.5rem 2rem; font-size: 1.05rem; line-height: 1.65; }
h1, h2, h3, h4 { font-family: Georgia, serif; line-height: 1.2; margin: 1.6em 0 .5em; }
h1.doc { font-size: 2.1rem; letter-spacing: -.01em; margin-top: 0; }
h2 { font-size: 1.5rem; } h3 { font-size: 1.2rem; } h4 { font-size: 1.02rem; }
p { text-align: justify; margin: 0 0 1em; }
.byline { color: #666; font-size: .9rem; margin-bottom: 2.5rem; font-family: ui-sans-serif, system-ui, sans-serif; }
.v { font-family: ui-monospace, 'SF Mono', Consolas, monospace; font-size: .93em; background: #eef0f3; padding: .05em .3em; border-radius: 3px; }
ul, ol { margin: 0 0 1em; padding-left: 1.4em; }
li { margin: .25em 0; }
table { border-collapse: collapse; margin: .8rem 0 1.2rem; width: 100%; font-size: .95rem; }
th { text-align: left; border-bottom: 1.5px solid #333; padding: .3rem .6rem; }
td { border-bottom: 1px solid #ddd; padding: .25rem .6rem; }
th.r, td.r { text-align: right; } th.c, td.c { text-align: center; }
th.d, td.d { text-align: right; font-variant-numeric: tabular-nums; }
.decimal-cell { display: inline-flex; white-space: nowrap; font-variant-numeric: tabular-nums; }
.dec-int { display: inline-block; text-align: right; }
.dec-dot { display: inline-block; width: 1ch; text-align: center; }
.dec-frac { display: inline-block; text-align: left; }
code { font-family: ui-monospace, Consolas, monospace; font-size: .9em; background: #f0f0ee; padding: .05em .25em; border-radius: 3px; }
pre { overflow-x: auto; white-space: pre-wrap; overflow-wrap: anywhere; background: #f3f4f6; border: 1px solid #e1e4e8; border-radius: 4px; padding: .8rem 1rem; margin: 1rem 0; line-height: 1.45; }
pre code { display: block; white-space: inherit; overflow-wrap: inherit; background: transparent; padding: 0; border-radius: 0; font-size: .9em; }
a { color: #1a4d8f; }
.toc { border-top: 1px solid #ddd; border-bottom: 1px solid #ddd; padding: 1rem 0 .6rem; margin: 2rem 0 2.5rem; font-size: .95rem; }
.toc-title { font-family: ui-sans-serif, system-ui, sans-serif; font-size: .78rem; text-transform: uppercase; letter-spacing: .08em; color: #777; margin-bottom: .5rem; }
.toc ol { list-style: none; margin: 0; padding: 0; }
.toc li { margin: .18em 0; }
.toc li.l2 { padding-left: 1.4em; } .toc li.l3 { padding-left: 2.8em; }
.toc a { text-decoration: none; color: #1a1a1a; }
.toc a:hover { color: #1a4d8f; }
.toc .n { display: inline-block; min-width: 2.2em; font-family: ui-monospace, Consolas, monospace; font-size: .85em; color: #666; }
.hn { font-variant-numeric: tabular-nums; color: #555; margin-right: .2em; }
a.ref { text-decoration: none; border-bottom: 1px dotted #1a4d8f; }
.eq { display: flex; align-items: center; justify-content: center; gap: 1rem; margin: 1.4rem 0; position: relative; }
.math-grid { display: inline-flex; align-items: center; vertical-align: middle; }
.math-matrix { display: inline-table; border-collapse: collapse; border: 0; margin: 0 .2em; }
.math-matrix tr, .math-matrix td { border: 0; padding: .08em .35em; }
.math-matrix .math-left { text-align: right; }
.math-delim { font-size: 1.35em; }
.eq .eqbody { flex: 1; text-align: center; font-size: 1.15rem; }
.eq .mn { position: absolute; right: 0; color: #555; font-family: ui-sans-serif, system-ui, sans-serif; font-size: .85rem; }
.m { font-family: Georgia, 'Times New Roman', serif; }
.m i { font-style: italic; }
.frac { display: inline-flex; flex-direction: column; vertical-align: middle; text-align: center; font-size: .85em; line-height: 1.1; }
.frac > span:first-child { border-bottom: .07em solid currentColor; padding: 0 .25em; }
.frac > span:last-child { padding: 0 .25em; }
.sqrt { white-space: nowrap; }
.theorem { border-left: 3px solid #8aa0bb; padding: .45em .8em; background: #f5f7fa; }
blockquote.quote { border-left: 3px solid #8aa0bb; margin: 1rem 0; padding: .15em 0 .15em 1rem; color: #424b55; }
aside.note { display: block; border-left: 4px solid #2676c9; background: #f3f6fa; margin: 1.2rem 0; padding: .7rem 1rem; }
aside.note > strong { display: block; margin-bottom: .35rem; color: inherit; font-family: ui-sans-serif, system-ui, sans-serif; }
aside.note > p:last-child { margin-bottom: 0; }
table caption { caption-side: top; text-align: left; font-weight: 400; margin-bottom: .35em; }
.table-source { font-size: .86em; color: #626b76; margin-top: .3em; }
.theorem strong { color: #174f91; }
figure { margin: 1.6rem 0; text-align: center; }
figure img { max-width: 100%; height: auto; }
figcaption { font-size: .88rem; color: #444; text-align: left; margin-top: .5rem; }
.figlabel { font-weight: 700; margin-right: .25em; }
sup.fnref { font-size: .7em; line-height: 0; }
sup.fnref a { text-decoration: none; }
.footnotes { margin-top: 3rem; font-size: .86rem; color: #333; }
.footnotes hr { border: 0; border-top: 1px solid #999; width: 30%; margin-left: 0; }
.footnotes ol { padding-left: 1.4em; }
.fnback { margin-left: .4em; text-decoration: none; color: #555; }
.cname { font-family: ui-sans-serif, system-ui, sans-serif; font-size: .78rem; color: #666; }
footer { max-width: 700px; margin: 2rem auto 0; padding: 0 1.5rem 4rem; font-size: .82rem; color: #555; font-family: ui-sans-serif, system-ui, sans-serif; }
@media print { body > footer { display: none !important; } }
details { border-top: 1px solid #ddd; padding: 1rem 0; }
summary { cursor: pointer; font-weight: 600; }
"#;
