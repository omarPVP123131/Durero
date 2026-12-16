//! Pruebas de integración del binario: las tres compuertas y el determinismo,
//! con la sintaxis `.dur` v0.3.
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_durero"))
}

fn tmpdir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("durero-it-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const DOC_OK: &str = r#"title Presupuesto

calc
unit USD;

type Tasa     = Decimal<3, 2>       where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto    = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;

const IVA      : Tasa     = 0.16;
const subtotal : Subtotal = 1250.00;

function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

El total con IVA es {total} sobre un subtotal de {subtotal}.

assert total = 1450.00
"#;

#[test]
fn el_documento_verifica_y_emite_pdf_determinista() {
    let d = tmpdir("ok");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();

    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let pdf1 = std::fs::read(d.join("doc.pdf")).unwrap();
    assert!(pdf1.starts_with(b"%PDF-1.4"));

    // segunda corrida → mismo PDF byte a byte
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    let pdf2 = std::fs::read(d.join("doc.pdf")).unwrap();
    assert_eq!(pdf1, pdf2, "el PDF debe ser determinista byte a byte");
}

#[test]
fn contrato_editorial_violado_bloquea_la_salida() {
    let d = tmpdir("violado");
    let f = d.join("doc.dur");
    // subtotal 1250.01 → total 1450.01 → el assert `total = 1450.00` es FALSO
    std::fs::write(&f, DOC_OK.replace("1250.00;", "1250.01;")).unwrap();

    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0210"), "se esperaba D0210, hay: {}", err);
    assert!(!d.join("doc.pdf").exists(), "NO debe existir PDF cuando el contrato falla");
}

#[test]
fn error_de_unidades_de_abada_rechaza_y_cita_el_dur() {
    let d = tmpdir("unidades");
    let f = d.join("doc.dur");
    let src = "title Informe\n\ncalc\nunit kg;\nunit m;\ntype Masa = Decimal<8, 3>[kg] where 0.000 .. 99999.999;\ntype Long = Decimal<8, 3>[m] where 0.000 .. 99999.999;\nconst masa : Masa = 10.000;\nconst long : Long = 5.000;\nfunction suma() -> Masa is\nbegin\n    return masa + long;\nend suma;\nend\n\nLa suma es {suma}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0101"), "se esperaba D0101: {}", err);
    assert!(err.contains("E0301"), "se esperaba E0301 (unidades): {}", err);
    // `return masa + long;` es la línea 12 del .dur
    assert!(err.contains(":12:"), "el span debe citar la línea 12 del .dur: {}", err);
    assert!(!d.join("doc.pdf").exists());
}

#[test]
fn interpolacion_inexistente_da_d0111() {
    let d = tmpdir("d0111");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\n\nHola {no_existe}.\n").unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0111"), "se esperaba D0111: {}", err);
}

#[test]
fn calc_sin_end_es_error_de_sintaxis_d0900() {
    let d = tmpdir("d0900");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\n\ncalc\nconst x : Conteo = 1;\n").unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0900") || err.to_lowercase().contains("calc"), "sintaxis: {}", err);
}

const DOC_MATH: &str = r#"title Matemáticas

section Introducción
label intro

En {ref:res} está la fórmula {ref:eq:comp}.

section Resultado
label res

math
A = P (1 + r/n)^{n t}
end
label eq:comp

El interés simple sería $I = P r t$, y no cambia {base}.
"#;

#[test]
fn math_numeracion_y_referencias_funcionan() {
    let d = tmpdir("math");
    let f = d.join("doc.dur");
    let src = format!(
        "{}\ncalc\ntype P = Decimal<10, 2> where 0.00 .. 99999999.99;\nconst base : P = 1000.00;\nend\n",
        DOC_MATH
    );
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("Índice"), "debe haber índice");
    assert!(html.contains("<span class=\"n\">1</span>"), "numeración 1");
    assert!(html.contains("<span class=\"n\">2</span>"), "numeración 2");
    assert!(html.contains("href=\"#res\">2</a>"), "referencia a sección resuelta a 2");
    assert!(html.contains("href=\"#eq:comp\">(1)</a>"), "referencia a ecuación resuelta a (1)");
    assert!(html.contains("class=\"eq\""), "bloque math presente");
    assert!(html.contains("<sup>"), "exponentes presentes");
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(
        pdf.windows(10).any(|w| w == b"/F9 11 0 R"),
        "fuente Symbol declarada en los recursos (/F9 → objeto 11)"
    );
}

#[test]
fn referencia_a_etiqueta_inexistente_es_d0900() {
    let d = tmpdir("ref404");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\n\nVer {ref:no_existe}.\n").unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0900"), "se esperaba D0900: {}", err);
    assert!(err.contains("no_existe"), "debe citar la etiqueta: {}", err);
}

#[test]
fn comando_matematico_desconocido_es_d0900() {
    let d = tmpdir("mathbad");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\n\nmath\nx = \\foo{y}\nend\n").unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0900"), "se esperaba D0900: {}", err);
}

// ============================================================================
// v1.0 — contratos con nombre, plantillas, figuras, notas al pie, import
// ============================================================================

#[test]
fn contrato_con_nombre_aparece_en_d0210() {
    let d = tmpdir("named");
    let f = d.join("doc.dur");
    let src = "title T\n\ncalc\ntype C = Decimal<9, 0> where 1 .. 999999999;\nconst a : C = 10;\nend\nassert suma_diez: a = 11\n\nNo sale.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0210"), "{}", err);
    assert!(err.contains("«suma_diez»"), "el contrato debe citarse por nombre: {}", err);
    assert!(!d.join("doc.pdf").exists());
}

#[test]
fn plantilla_magazine_pone_clase_y_portada() {
    let d = tmpdir("mag");
    let f = d.join("doc.dur");
    let src = "title Revista\n\ncalc\ntype C = Decimal<9, 0> where 1 .. 999999999;\nconst a : C = 1;\nend\nassert a_ok: a = 1\n\ntemplate magazine\n\nsection Uno\n\nEl valor es {a}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("body class=\"template-magazine\""), "clase de plantilla en el HTML");
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    assert!(pdf.windows(9).any(|w| w == b"/Times-Ro"), "la portada usa Times");
}

#[test]
fn plantilla_desconocida_es_d0900() {
    let d = tmpdir("badtpl");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\ntemplate latex\n\nHola.\n").unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0900") && err.contains("latex"), "{}", err);
}

#[test]
fn nota_al_pie_se_numera_y_sale_en_html() {
    let d = tmpdir("fn");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\n\nUna frase[^Primera nota.] y otra[^Segunda nota.].\n").unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("id=\"fn-1\"") && html.contains("id=\"fn-2\""), "dos notas numeradas");
    assert!(html.contains("Primera nota.") && html.contains("Segunda nota."));
}

#[test]
fn figure_se_numera_y_sale_en_html() {
    let d = tmpdir("fig");
    let f = d.join("doc.dur");
    let src = "title T\n\nsection S\n\nfigure\ncaption Cifra de prueba\nwidth 0.5\nend\nlabel fig:uno\n\nEn {ref:fig:uno}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("<figure>"), "bloque figure");
    assert!(html.contains("Figura 1"), "rótulo numerado");
    assert!(html.contains("href=\"#fig:uno\">1</a>"), "referencia a la figura resuelta a 1: {}", html);
}

#[test]
fn import_de_stdlib_dentro_de_calc_verifica() {
    let d = tmpdir("imp");
    let f = d.join("doc.dur");
    let src = "title T\n\ncalc\nimport std.stat.*;\nexport function p50() -> Decimal<12, 6> is\nbegin\n    var v : Matrix<3, 1, Decimal<12, 6>> = [1.000000; 2.000000; 9.000000];\n    return percentil(v, 50);\nend p50;\nend\nassert mediana_es_dos: p50 = 2.000000\n\nLa mediana es {p50}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("2.000000"), "el percentil viene de std.stat");
}

#[test]
fn png_se_incrusta_sin_imagemagick() {
    // RFC-0001: un PNG 8 bits RGB se incrusta tal cual (/FlateDecode + Predictor 15)
    let d = tmpdir("png");
    // PNG mínimo 2x2 RGB, hecho a mano (zlib válido: filas con filtro 0)
    let png: Vec<u8> = {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut chunk = |typ: &[u8], data: &[u8]| {
            v.extend_from_slice(&(data.len() as u32).to_be_bytes());
            v.extend_from_slice(typ);
            v.extend_from_slice(data);
            // CRC: lo calculamos abajo; para el test basta con que png_passthrough no lo mire,
            // pero los visores sí: CRC real de zlib sobre typ+data
            v.extend_from_slice(&crc32(&[typ, data].concat()).to_be_bytes());
        };
        // IHDR: 2x2, 8 bits, color type 2 (RGB)
        chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 2, 8, 2, 0, 0, 0]);
        // IDAT: zlib de 2 filas: [0, 255,0,0, 0,255,0] y [0, 0,0,255, 255,255,255]
        let raw: [u8; 14] = [0, 255, 0, 0, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255];
        chunk(b"IDAT", &zlib_stored(&raw));
        chunk(b"IEND", &[]);
        v
    };
    std::fs::write(d.join("fig.png"), &png).unwrap();
    let src = "title T\n\nfigure\ncaption Prueba\nsource fig.png\nwidth 0.5\nend\n";
    std::fs::write(d.join("doc.dur"), src).unwrap();
    let out = bin().arg(d.join("doc.dur")).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let s = String::from_utf8_lossy(&pdf);
    assert!(s.contains("/FlateDecode") && s.contains("/Predictor 15"), "PNG nativo en el PDF");
    assert!(!s.contains("/DCTDecode"), "no pasa por JPEG");
}

#[test]
fn guionado_y_kerning_en_columnas() {
    // RFC-0002/0003: la revista parte palabras en columna y emite TJ con kerning
    let d = tmpdir("hyphen");
    let mut src = String::from("title AVANCE DE PRUEBA\n\ntemplate ieee\n\nsection Sección\n\n");
    src.push_str("La constitucionalidad extraordinaria del proyecto transporte informa a la comunidad.\n\n");
    src.push_str("El informe de la revista vuelve sobre la seguridad del transporte público municipal.\n\n");
    src.push_str("AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE.\n");
    std::fs::write(d.join("doc.dur"), &src).unwrap();
    let out = bin().arg(d.join("doc.dur")).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let s = String::from_utf8_lossy(&pdf);
    assert!(s.contains(" TJ"), "kerning en TJ");
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    // zlib con bloques "stored" (sin compresión): válido y trivial
    let mut out = vec![0x78, 0x01];
    let mut i = 0;
    while i < raw.len() {
        let n = (raw.len() - i).min(65535);
        let last = if i + n >= raw.len() { 1u8 } else { 0u8 };
        out.push(last);
        out.extend_from_slice(&(n as u16).to_le_bytes());
        out.extend_from_slice(&(!(n as u16)).to_le_bytes());
        out.extend_from_slice(&raw[i..i + n]);
        i += n;
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    out.extend_from_slice(&((b << 16) | a).to_be_bytes());
    out
}

#[test]
fn check_no_emite_artefactos() {
    // OUT-12: --check verifica y sale 0 sin escribir HTML ni PDF
    let d = tmpdir("check");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let out = bin().arg(&f).arg("--check").arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(!d.join("doc.pdf").exists(), "--check no debe emitir PDF");
    assert!(!d.join("doc.html").exists(), "--check no debe emitir HTML");
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("--check"), "{s}");
}

#[test]
fn stats_y_timings_y_version() {
    let d = tmpdir("stats");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let out = bin().arg(&f).arg("--stats").arg("--timings").arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("[stats]") && s.contains("palabras"), "{s}");
    assert!(s.contains("[time] parse") && s.contains("[time] total"), "{s}");
    let v = bin().arg("--version").output().unwrap();
    assert!(String::from_utf8_lossy(&v.stdout).contains("durero 0.0.2"));
}

#[test]
fn aviso_w0100_de_palabra_mal_escrita_no_bloquea() {
    let d = tmpdir("warn");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\n\nseccion Uno\n\nEl total es 5.\n").unwrap();
    let out = bin().arg(&f).arg("--check").arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success(), "un aviso no debe bloquear");
    let e = String::from_utf8_lossy(&out.stderr);
    assert!(e.contains("W0100") && e.contains("section"), "{e}");
}

#[test]
fn etiqueta_duplicada_es_d0900() {
    let d = tmpdir("dup");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\n\nsection A\nlabel x\n\nsection B\nlabel x\n").unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let e = String::from_utf8_lossy(&out.stderr);
    assert!(e.contains("D0900") && e.contains("duplicada"), "{e}");
    assert!(!d.join("doc.pdf").exists());
}

#[test]
fn pdfinfo_cuenta_paginas_y_fuentes() {
    let d = tmpdir("pdfinfo");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    let info = bin().arg("pdfinfo").arg(d.join("doc.pdf")).output().unwrap();
    assert!(info.status.success());
    let s = String::from_utf8_lossy(&info.stdout);
    assert!(s.contains("páginas: 1"), "{s}");
    assert!(s.contains("Helvetica"), "{s}");
    assert!(s.contains("fuentes: 9"), "{s}");
}
