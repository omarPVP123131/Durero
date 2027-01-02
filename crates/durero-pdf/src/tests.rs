use super::*;

#[test]
fn hanging_indent_se_aplica_solo_a_parrafos_etiquetados() {
    let style = durero_template::parse(
        "hanging.durt",
        "durt_version = 2\nextends = \"article\"\nstyle.hanging.hanging_indent_pt = 18\nselector.hanging.component = \"paragraph\"\nselector.hanging.label = \"thm:target\"\nselector.hanging.style = \"hanging\"\n",
    )
    .unwrap()
    .validate()
    .unwrap()
    .style_overrides();
    let mut document = doc::parse(
        "[theorem] Alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega.\nlabel thm:target\n\nUnlabeled alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega.\n",
    )
    .unwrap();
    let numbering = doc::number_document(&mut document);
    let paragraphs = document
        .blocks
        .iter()
        .filter_map(|block| match block {
            doc::Block::Paragraph(paragraph) => Some(paragraph),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(paragraphs.len(), 2);

    let mut p = params(Template::Article);
    p.design = style.design.clone();
    let values = BTreeMap::new();
    let ctx = ctx(&p, &numbering.labels, &numbering, &values);
    let mut notes = Vec::new();
    let mut labeled = Out::new();
    paragraph_els(&mut labeled, &ctx, &mut notes, paragraphs[0], false, None);
    let labeled_x = labeled
        .els
        .iter()
        .filter_map(|el| match el {
            El::Line { spans, .. } => spans.first().map(|(x, _)| *x),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(labeled_x.len() >= 2);
    assert!(labeled_x[0].abs() < 1e-9);
    assert!((labeled_x[1] - 18.0).abs() < 1e-9);

    let mut unlabeled = Out::new();
    paragraph_els(&mut unlabeled, &ctx, &mut notes, paragraphs[1], false, None);
    let unlabeled_x = unlabeled
        .els
        .iter()
        .filter_map(|el| match el {
            El::Line { spans, .. } => spans.first().map(|(x, _)| *x),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(unlabeled_x.len() >= 2);
    assert!(unlabeled_x.iter().all(|x| x.abs() < 1e-9));
}

#[test]
fn book_pdf_emite_el_encabezado_corriente_de_seccion() {
    let mut document = doc::parse(
        "title Book Header\ntemplate book\n\nsection Chapter Alpha\n\nsubsection Section Beta\n\nTexto del capítulo.\n",
    )
    .unwrap();
    let numbering = doc::number_document(&mut document);
    let pdf = render(&document, &BTreeMap::new(), &numbering);
    let decoded = decode_pdf_streams(&pdf);
    let content = String::from_utf8_lossy(&decoded);
    assert!(
        content.contains("(1.1  SE)"),
        "el running head del folio impar usa la última subsección: {content}"
    );
}

#[test]
fn encabezados_corrientes_book_siguen_marcas_de_capitulo_y_seccion() {
    let pages = (0..4).map(|_| Page::new()).collect::<Vec<_>>();
    let mut anchors = BTreeMap::new();
    anchors.insert(
        "\0durero-running:1:Capítulo Uno".to_string(),
        AnchorPos {
            page: 0,
            col: 0,
            y: 720.0,
        },
    );
    anchors.insert(
        "\0durero-running:2:Sección Uno".to_string(),
        AnchorPos {
            page: 0,
            col: 0,
            y: 690.0,
        },
    );
    anchors.insert(
        "\0durero-running:2:Sección Dos".to_string(),
        AnchorPos {
            page: 2,
            col: 0,
            y: 680.0,
        },
    );
    assert_eq!(
        emitter::section_running_heads(&pages, &anchors, "Libro"),
        ["Sección Uno", "Capítulo Uno", "Sección Dos", "Capítulo Uno"]
    );
}

#[test]
fn book_folio_alterna_entre_los_margenes_exteriores() {
    let p = params(Template::Book);
    let width = 24.0;
    let odd_x = emitter::folio_x(&p, Template::Book, 1, width);
    let even_x = emitter::folio_x(&p, Template::Book, 2, width);
    let next_odd_x = emitter::folio_x(&p, Template::Book, 3, width);
    assert!((odd_x - (p.geo.page_w - p.geo.mr - width)).abs() < 1e-9);
    assert!((even_x - p.geo.ml).abs() < 1e-9);
    assert!((next_odd_x - odd_x).abs() < 1e-9);

    let article = params(Template::Article);
    assert!(
        (emitter::folio_x(&article, Template::Article, 1, width)
            - (article.geo.page_w - width) / 2.0)
            .abs()
            < 1e-9
    );

    let mut region_book = p.clone();
    region_book.footer_region = Some([100.0, 20.0, 180.0, 16.0]);
    assert!((emitter::folio_x(&region_book, Template::Book, 2, width) - 178.0).abs() < 1e-9);
}

#[test]
fn small_caps_convierte_minusculas_a_mayusculas_al_78_por_ciento() {
    let p = params(Template::Article);
    let numbering = Numbering::default();
    let values = BTreeMap::new();
    let ctx = ctx(&p, &numbering.labels, &numbering, &values);
    let words = small_caps_words(&ctx, "aB ß3", Font::Times, 10.0);
    assert_eq!(words.len(), 2);
    let first: Vec<_> = words[0]
        .segs
        .iter()
        .map(|seg| match seg {
            Seg::Txt { text, size, .. } => (text.as_str(), *size),
            _ => panic!("se esperaba texto"),
        })
        .collect();
    assert_eq!(
        first.iter().map(|(text, _)| *text).collect::<Vec<_>>(),
        ["A", "B"]
    );
    assert!((first[0].1 - 7.8).abs() < 1e-9);
    assert_eq!(first[1].1, 10.0);
    let second: Vec<_> = words[1]
        .segs
        .iter()
        .map(|seg| match seg {
            Seg::Txt { text, size, .. } => (text.as_str(), *size),
            _ => panic!("se esperaba texto"),
        })
        .collect();
    assert_eq!(
        second.iter().map(|(text, _)| *text).collect::<Vec<_>>(),
        ["S", "S", "3"]
    );
    assert!(second[..2]
        .iter()
        .all(|(_, size)| (*size - 7.8).abs() < 1e-9));
    assert_eq!(second[2].1, 10.0);
    assert_eq!(words[1].gap, Some((Font::Times, 10.0)));
}

#[test]
fn ieee_aplica_versalitas_reales_a_h1_y_no_a_las_mayusculas() {
    let mut document = doc::parse("template ieee\n\nsection Mixta Case\n").unwrap();
    let numbering = doc::number_document(&mut document);
    let pdf = render(&document, &BTreeMap::new(), &numbering);
    let content = decode_pdf_streams(&pdf);
    let content = String::from_utf8_lossy(&content);
    assert!(
        content.contains("10.40 Tf"),
        "las mayúsculas conservan talla completa: {content}"
    );
    assert!(
        content.contains("8.11 Tf"),
        "las minúsculas suben a versalitas al 78 %"
    );
}

#[test]
fn pdf_emite_ligaduras_y_conserva_la_codificacion_original() {
    let mut document = doc::parse("template article\n\noffice file flow.\n").unwrap();
    let numbering = doc::number_document(&mut document);
    let pdf = render(&document, &BTreeMap::new(), &numbering);
    let content = decode_pdf_streams(&pdf);
    let content = String::from_utf8_lossy(&content);
    assert!(content.contains("\\035"), "se usa el glifo fi: {content}");
    assert!(content.contains("\\036"), "se usa el glifo fl: {content}");
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(
        pdf.contains("/Differences [29 /fi 30 /fl]"),
        "las fuentes base declaran la codificación de las ligaduras"
    );
}

#[test]
fn apendice_de_verificacion_es_opcional_y_comienza_en_pagina_nueva() {
    let mut document = doc::parse("title Prueba\n\nTexto principal.\n").unwrap();
    let numbering = doc::number_document(&mut document);
    let values = BTreeMap::new();
    let style = StyleOverrides::default();
    let normal = render_with_style_and_fonts(
        &document,
        &values,
        &numbering,
        None,
        None,
        false,
        None,
        None,
        &style,
        LocalFontBytes::default(),
    )
    .unwrap();
    let report = vec!["QXZ".to_string()];
    let with_report = render_with_style_and_fonts_and_report(
        &document,
        &values,
        &numbering,
        None,
        None,
        false,
        None,
        None,
        &style,
        LocalFontBytes::default(),
        Some(&report),
    )
    .unwrap();
    let page_count = |pdf: &[u8]| {
        let raw = String::from_utf8_lossy(pdf);
        let pages = raw.split("/Type /Pages /Kids [").nth(1).unwrap();
        pages
            .split("/Count ")
            .nth(1)
            .unwrap()
            .split('>')
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap()
    };
    assert_eq!(page_count(&normal), 1);
    assert_eq!(page_count(&with_report), 2);
    let content = decode_pdf_streams(&with_report);
    assert!(
        String::from_utf8_lossy(&content).contains("(QXZ)"),
        "{}",
        String::from_utf8_lossy(&content)
    );
}

#[test]
fn output_profile_srgb_incluye_colorantes_y_curvas_completos() {
    let profile = icc::srgb_profile();
    assert_eq!(
        u32::from_be_bytes(profile[0..4].try_into().unwrap()) as usize,
        profile.len()
    );
    assert_eq!(&profile[16..20], b"RGB ");
    assert_eq!(&profile[20..24], b"XYZ ");
    let count = u32::from_be_bytes(profile[128..132].try_into().unwrap()) as usize;
    let tags = (0..count)
        .map(|index| {
            let start = 132 + 12 * index;
            let name = profile[start..start + 4].to_vec();
            let offset =
                u32::from_be_bytes(profile[start + 4..start + 8].try_into().unwrap()) as usize;
            let length =
                u32::from_be_bytes(profile[start + 8..start + 12].try_into().unwrap()) as usize;
            assert!(offset + length <= profile.len());
            name
        })
        .collect::<BTreeSet<_>>();
    for tag in [
        b"rXYZ".to_vec(),
        b"gXYZ".to_vec(),
        b"bXYZ".to_vec(),
        b"rTRC".to_vec(),
        b"gTRC".to_vec(),
        b"bTRC".to_vec(),
    ] {
        assert!(
            tags.contains(&tag),
            "falta {}",
            String::from_utf8_lossy(&tag)
        );
    }
}

#[test]
fn metricas_de_fuente_local_aplican_kerning_y_ancho_pdf_cuantizado() {
    const FONT: &[u8] = include_bytes!("../../../test-assets/fonts/LiberationSans-Regular.ttf");
    let roles = RoleFonts {
        body: vec![ttf::Ttf::parse(FONT).unwrap()],
        ..RoleFonts::default()
    };
    let face = &roles.body[0];
    let width = role_text_w(Some(&roles), "AV", 10.0, Font::TemplateBody);
    let advance = |ch| ((face.char_em(ch).unwrap() * 1000.0).round() / 1000.0) * 10.0;
    let expected = advance('A') + advance('V') + face.kern_em('A', 'V') * 10.0;
    assert!((width - expected).abs() < 1e-9);
    assert!(width < advance('A') + advance('V'));
}

#[test]
fn bold_de_fuente_heading_local_se_sintetiza_sin_cambiar_recurso() {
    let mut stream = Stream::new(false, false, 0);
    stream.text(
        Font::TemplateHeadingBold,
        24.0,
        (0.08, 0.10, 0.13),
        10.0,
        20.0,
        "Portix",
    );
    let operators = String::from_utf8(stream.buf).unwrap();
    assert!(operators.contains("/F11 24.00 Tf"));
    assert!(operators.contains("2 Tr"));
    assert!(operators.contains("0 Tr ET"));
}

#[test]
fn portada_v2_respeta_caja_de_titulo_autor_y_indice_compartido() {
    let style = durero_template::parse(
        "cover-v2.durt",
        r##"durt_version = 2
extends = "article"
style.title.size_pt = 31
style.title.weight = 700
style.title.color = "#14253D"
style.byline.size_pt = 9
"##,
    )
    .unwrap()
    .validate()
    .unwrap()
    .style_overrides();
    let mut document = doc::parse(
            "template magazine\ntitle Portix de prueba\nauthor Ana Rivera\n\nsection Primera\n\nTexto uno.\n\nsection Segunda\n\nTexto dos.\n",
        )
        .unwrap();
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
    assert!(content.contains("Portix"), "v2 retains title casing");
    assert!(
        !content.contains("PORTIX"),
        "v2 must not uppercase the title"
    );
    assert!(
        !content.contains("INFORME VERIFICADO"),
        "v2 has no legacy kicker"
    );
    assert!(
        content.to_lowercase().contains("ndice"),
        "v2 emits an index label"
    );
    assert!(content.contains("Ana Rivera"), "v2 retains author casing");
    assert!(
        !content.contains("ANA RIVERA"),
        "v2 must not uppercase the author"
    );
}

#[test]
fn metricas_de_rol_local_usan_los_avances_ttf_incrustados() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
    let bytes = std::fs::read(path).unwrap();
    let roles = RoleFonts::parse(LocalFontBytes {
        body: Some(&bytes),
        ..LocalFontBytes::default()
    })
    .unwrap();
    let text = "«Que ningún";
    let actual = role_text_w(Some(&roles), text, 13.0, Font::TemplateBody);
    let mut expected = 0.0;
    let mut previous = None;
    for ch in text.chars() {
        let face = &roles.body[0];
        expected += (face.char_em(ch).unwrap() * 1000.0).round() / 1000.0 * 13.0;
        if let Some(previous) = previous {
            expected += face.kern_em(previous, ch) * 13.0;
        }
        previous = Some(ch);
    }
    assert!((actual - expected).abs() < 0.001);
    assert!(actual > 0.0, "the embedded face has a usable advance");
}

#[test]
fn cabecera_de_tabla_emite_fondo_de_alto_completo() {
    let source = r##"durt_version = 2
style.table-head.color = "#F4F1E8"
style.table-head.background = "#14253D"
"##;
    let style = durero_template::parse("table-head.durt", source)
        .unwrap()
        .validate()
        .unwrap()
        .style_overrides();
    let mut document = doc::parse(
        "title Tabla\n\ntable\nIndicador | Resultado\n:--- | ---:\nPruebas | 3175\nend\n",
    )
    .unwrap();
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
    assert!(content.contains("0.078 0.145 0.239 rg"), "{content}");
    assert!(content.contains("0.957 0.945 0.910 rg"), "{content}");
}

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
        role_fonts: None,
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
        gap: None,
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
    let mut document = doc::parse("Un párrafo en la tercera columna.\n\nOtro párrafo.").unwrap();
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
                        Seg::Txt { text, .. } | Seg::Link { text, .. } | Seg::Ref { text, .. } => {
                            Some(text.as_str())
                        }
                        Seg::Space { .. } | Seg::Math { .. } | Seg::Note { .. } => None,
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
                        Seg::Txt { text, .. } | Seg::Link { text, .. } | Seg::Ref { text, .. } => {
                            out.push_str(text);
                        }
                        Seg::Space { .. } => out.push(' '),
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
        tracking_pt: 0.0,
        gap: 0.0,
        color: None,
        background: None,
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
        .find_map(|placed| match &placed.kind {
            PK::Line { spans, .. }
                if spans.iter().any(
                    |(_, segment)| matches!(segment, Seg::Txt { text, .. } if text == "panorámico"),
                ) =>
            {
                Some(placed.y)
            }
            _ => None,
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
fn keep_together_mueve_bloque_a_columna_siguiente_si_no_cabe() {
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
        tracking_pt: 0.0,
        gap: 0.0,
        color: None,
        background: None,
        drop: None,
        tag: Tag::P,
    };
    let pages = paginate(
        &[Flow {
            els: vec![
                line("primero"),
                El::VSpace(230.0),
                El::KeepTogetherStart,
                line("encabezado"),
                line("su texto"),
                El::KeepTogetherEnd,
            ],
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
    assert_eq!(pages[0].placed.len(), 3);
    assert_eq!(pages[0].placed[1].x, 155.0);
    assert_eq!(pages[0].placed[2].x, 155.0);
    assert_eq!(pages[0].placed[1].y - pages[0].placed[2].y, 14.0);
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
        tracking_pt: 0.0,
        gap: 0.0,
        color: None,
        background: None,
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
        tracking_pt: 0.0,
        gap: 0.0,
        color: None,
        background: None,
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
        tracking_pt: 0.0,
        gap: 0.0,
        color: None,
        background: None,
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
        tracking_pt: 0.0,
        gap: 0.0,
        color: None,
        background: None,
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
                                Seg::Space { .. } => Some(" "),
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
    let error =
        validate_style_layout(Template::Article, Some((419.53, 595.28)), None, &style).unwrap_err();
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
        role_fonts: None,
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
fn optical_scale_ajusta_titulares_pdf_solo_si_se_configura() {
    assert!(durero_template::parse(
        "optica-invalida.durt",
        "durt_version = 2\nextends = \"article\"\nstyle.h1.optical_scale = 1.3\n",
    )
    .unwrap()
    .validate()
    .is_err());
    let style = durero_template::parse(
        "optica.durt",
        "durt_version = 2\nextends = \"article\"\nstyle.h1.optical_scale = 1.1\n",
    )
    .unwrap()
    .validate()
    .unwrap()
    .style_overrides();
    let mut document = doc::parse("section Óptica de display\n\nContenido.\n").unwrap();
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
        content.contains("18.70 Tf"),
        "el H1 de 17 pt se escala 1.1x: {content}"
    );

    let plain = durero_template::parse(
        "optica-default.durt",
        "durt_version = 2\nextends = \"article\"\n",
    )
    .unwrap()
    .validate()
    .unwrap()
    .style_overrides();
    let mut document = doc::parse("section Óptica de display\n\nContenido.\n").unwrap();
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
        &plain,
    );
    let decoded = decode_pdf_streams(&pdf);
    let content = String::from_utf8_lossy(&decoded);
    assert!(
        content.contains("17.00 Tf"),
        "sin optical_scale no cambia el H1: {content}"
    );
}

#[test]
fn tracking_se_mide_y_emite_segun_el_estilo_pdf() {
    let p = params(Template::Article);
    let numbering = Numbering::default();
    let values = BTreeMap::new();
    let plain_ctx = ctx(&p, &numbering.labels, &numbering, &values);
    let mut tracked_params = p.clone();
    tracked_params.tracking_pt = 0.5;
    let tracked_ctx = ctx(&tracked_params, &numbering.labels, &numbering, &values);
    assert!(
        (tracked_ctx.text_w("abc", 10.0, Font::Helv)
            - plain_ctx.text_w("abc", 10.0, Font::Helv)
            - 1.0)
            .abs()
            < 1e-8
    );
    assert!(
        (tracked_ctx.text_w(" ", 10.0, Font::Helv) - plain_ctx.text_w(" ", 10.0, Font::Helv) - 0.5)
            .abs()
            < 1e-8
    );
    assert_eq!(
        tracked_ctx.text_w("fi", 10.0, Font::Helv) - plain_ctx.text_w("fi", 10.0, Font::Helv),
        0.0,
        "la ligadura cuenta como un glifo para el tracking"
    );

    let style = durero_template::parse(
        "tracking.durt",
        "durt_version = 2\nextends = \"article\"\nstyle.title.tracking_pt = 0.75\nstyle.paragraph.tracking_pt = 0.5\n",
    )
    .unwrap()
    .validate()
    .unwrap()
    .style_overrides();
    let mut document = doc::parse("title Tracking\n\nTexto con tracking aplicado.\n").unwrap();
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
        content.contains("0.750 Tc"),
        "tracking del título: {content}"
    );
    assert!(
        content.contains("0.500 Tc"),
        "tracking del párrafo: {content}"
    );
}

#[test]
fn break_lines_elige_saltos_por_coste_global_de_raggedness() {
    let p = params(Template::Article);
    let numbering = Numbering::default();
    let values = BTreeMap::new();
    let ctx = ctx(&p, &numbering.labels, &numbering, &values);
    let font = Font::Helv;
    let words = [40.0, 40.0, 20.0, 50.0, 30.0]
        .into_iter()
        .enumerate()
        .map(|(i, w)| Word {
            segs: vec![Seg::Txt {
                text: char::from(b'a' + i as u8).to_string(),
                font,
                size: 10.0,
            }],
            w,
            chars: None,
            gap: None,
        })
        .collect::<Vec<_>>();
    let lines = break_lines(&ctx, &words, 100.0, 12.0, false, 6.0);
    let actual: Vec<Vec<String>> = lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .filter_map(|(_, seg)| match seg {
                    Seg::Txt { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect()
        })
        .collect();
    assert_eq!(actual, vec![vec!["a"], vec!["b", "c"], vec!["d", "e"]]);
}

#[test]
fn comillas_y_rayas_se_alinean_opticamente_en_los_margenes() {
    let p = params(Template::Article);
    let numbering = Numbering::default();
    let values = BTreeMap::new();
    let ctx = ctx(&p, &numbering.labels, &numbering, &values);
    let font = Font::Helv;
    let size = 10.0;

    let mut quoted = WordSink::new();
    quoted.add_text("“alpha beta gamma delta", font, size, &ctx);
    quoted.close();
    let space = ctx.text_w(" ", size, font);
    let lines = break_lines(&ctx, &quoted.words, 120.0, 12.0, false, space);
    assert!(
        lines[0].spans[0].0 < 0.0,
        "la comilla de apertura debe colgar a la izquierda"
    );

    for ending in ["”", "—"] {
        let text = format!("alpha beta gamma{ending} delta");
        let mut sink = WordSink::new();
        sink.add_text(&text, font, size, &ctx);
        sink.close();
        let measure = sink.words[..3].iter().map(|word| word.w).sum::<f64>() + 2.0 * space;
        let lines = break_lines(&ctx, &sink.words, measure, 12.0, true, space);
        assert!(lines.len() >= 2);
        let visual_end = lines[0]
            .spans
            .iter()
            .map(|(x, seg)| x + seg_w(&ctx, seg))
            .fold(0.0_f64, f64::max);
        assert!(
            visual_end > measure,
            "{ending} debe sobresalir ópticamente: {visual_end} > {measure}"
        );
        let extracted: String = lines[0]
            .spans
            .iter()
            .filter_map(|(_, seg)| match seg {
                Seg::Txt { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            extracted.ends_with(ending),
            "el texto debe conservar {ending}"
        );
    }
}

#[test]
fn puntuacion_final_protruye_al_margen_en_lineas_justificadas() {
    let p = params(Template::Article);
    let numbering = Numbering::default();
    let values = BTreeMap::new();
    let ctx = ctx(&p, &numbering.labels, &numbering, &values);
    let font = Font::Helv;
    let size = 10.0;
    let mut sink = WordSink::new();
    sink.add_text("alpha beta gamma, delta", font, size, &ctx);
    sink.close();
    let words = sink.words;
    let space = ctx.text_w(" ", size, font);
    let measure = words[..3].iter().map(|word| word.w).sum::<f64>() + 2.0 * space;
    let lines = break_lines(&ctx, &words, measure, 12.0, true, space);
    assert!(lines.len() >= 2);
    let visual_end = lines[0]
        .spans
        .iter()
        .map(|(x, seg)| x + seg_w(&ctx, seg))
        .fold(0.0_f64, f64::max);
    assert!(
        visual_end > measure,
        "la coma debe sobrepasar levemente el margen: {visual_end} > {measure}"
    );

    let mut plain_sink = WordSink::new();
    plain_sink.add_text("alpha beta gamma delta", font, size, &ctx);
    plain_sink.close();
    let plain_words = plain_sink.words;
    let plain_measure = plain_words[..3].iter().map(|word| word.w).sum::<f64>() + 2.0 * space;
    let plain_lines = break_lines(&ctx, &plain_words, plain_measure, 12.0, true, space);
    let plain_end = plain_lines[0]
        .spans
        .iter()
        .map(|(x, seg)| x + seg_w(&ctx, seg))
        .fold(0.0_f64, f64::max);
    assert!((plain_end - plain_measure).abs() < 1e-8);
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
fn tip11_evitar_linea_final_de_dos_palabras() {
    let p = params(Template::Article);
    let values = BTreeMap::new();
    let labels = BTreeMap::new();
    let numbering = Numbering::default();
    let c = ctx(&p, &labels, &numbering, &values);
    let ws = words_of(&[
        "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho",
    ]);
    let space = fonts::text_w(" ", 10.5, Font::Times);
    let word_width = ws[0].w;
    let max_w = word_width * 6.0 + space * 5.0 + 1.0;
    let lines = break_lines(&c, &ws, max_w, 14.0, false, space);
    assert!(lines.len() >= 2);
    assert!(
        palabras_de(lines.last().unwrap()) >= 3,
        "dos palabras finales crearían viuda: {:?}",
        lines.iter().map(palabras_de).collect::<Vec<_>>()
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
