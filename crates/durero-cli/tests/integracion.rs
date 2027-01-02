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

fn template_fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn font_fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-assets/fonts")
        .join(name)
}

fn pdf_utf16_hex(text: &str) -> String {
    let mut encoded = String::from("<FEFF");
    for unit in text.encode_utf16() {
        encoded.push_str(&format!("{unit:04X}"));
    }
    encoded.push('>');
    encoded
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl JsonParser<'_> {
    fn whitespace(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn string(&mut self) -> Result<(), String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err("se esperaba string".into());
        }
        self.pos += 1;
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'"' => {
                    self.pos += 1;
                    return Ok(());
                }
                b'\\' => {
                    self.pos += 1;
                    let escaped = *self.bytes.get(self.pos).ok_or("escape incompleto")?;
                    if escaped == b'u' {
                        self.pos += 1;
                        for _ in 0..4 {
                            if !self.bytes.get(self.pos).is_some_and(u8::is_ascii_hexdigit) {
                                return Err("escape unicode inválido".into());
                            }
                            self.pos += 1;
                        }
                    } else if b"\"\\/bfnrt".contains(&escaped) {
                        self.pos += 1;
                    } else {
                        return Err("escape JSON inválido".into());
                    }
                }
                byte if byte < 0x20 => return Err("control sin escapar".into()),
                _ => self.pos += 1,
            }
        }
        Err("string sin cerrar".into())
    }

    fn value(&mut self) -> Result<(), String> {
        self.whitespace();
        match self.bytes.get(self.pos).copied() {
            Some(b'{') => {
                self.pos += 1;
                self.whitespace();
                if self.bytes.get(self.pos) == Some(&b'}') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.string()?;
                    self.whitespace();
                    if self.bytes.get(self.pos) != Some(&b':') {
                        return Err("objeto sin dos puntos".into());
                    }
                    self.pos += 1;
                    self.value()?;
                    self.whitespace();
                    match self.bytes.get(self.pos) {
                        Some(b',') => {
                            self.pos += 1;
                            self.whitespace();
                        }
                        Some(b'}') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => return Err("objeto sin separador/cierre".into()),
                    }
                }
            }
            Some(b'[') => {
                self.pos += 1;
                self.whitespace();
                if self.bytes.get(self.pos) == Some(&b']') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.value()?;
                    self.whitespace();
                    match self.bytes.get(self.pos) {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => return Err("array sin separador/cierre".into()),
                    }
                }
            }
            Some(b'"') => self.string(),
            Some(b'-' | b'0'..=b'9') => {
                let start = self.pos;
                if self.bytes[self.pos] == b'-' {
                    self.pos += 1;
                }
                match self.bytes.get(self.pos) {
                    Some(b'0') => self.pos += 1,
                    Some(b'1'..=b'9') => {
                        self.pos += 1;
                        while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                            self.pos += 1;
                        }
                    }
                    _ => return Err("número JSON inválido".into()),
                }
                if self.bytes.get(self.pos) == Some(&b'.') {
                    self.pos += 1;
                    let digits = self.pos;
                    while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                        self.pos += 1;
                    }
                    if digits == self.pos {
                        return Err("fracción vacía".into());
                    }
                }
                if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
                    self.pos += 1;
                    if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                        self.pos += 1;
                    }
                    let digits = self.pos;
                    while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                        self.pos += 1;
                    }
                    if digits == self.pos {
                        return Err("exponente vacío".into());
                    }
                }
                if self.pos == start {
                    Err("número vacío".into())
                } else {
                    Ok(())
                }
            }
            Some(_) => {
                for literal in [b"true".as_slice(), b"false", b"null"] {
                    if self.bytes[self.pos..].starts_with(literal) {
                        self.pos += literal.len();
                        return Ok(());
                    }
                }
                Err("valor JSON inválido".into())
            }
            None => Err("JSON vacío".into()),
        }
    }
}

fn assert_json_object(src: &str) {
    let mut parser = JsonParser {
        bytes: src.as_bytes(),
        pos: 0,
    };
    parser.whitespace();
    assert_eq!(
        parser.bytes.get(parser.pos),
        Some(&b'{'),
        "no es objeto JSON"
    );
    parser
        .value()
        .unwrap_or_else(|error| panic!("JSON inválido ({error}): {src}"));
    parser.whitespace();
    assert_eq!(parser.pos, parser.bytes.len(), "contenido tras JSON: {src}");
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
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf1 = std::fs::read(d.join("doc.pdf")).unwrap();
    assert!(pdf1.starts_with(b"%PDF-1.4"));
    let pdf_text = contenido(&pdf1);
    // El PDF puede dividir una palabra en varios operandos de `TJ` para
    // aplicar kerning; se comprueba su representación en el stream, no una
    // secuencia contigua que no existe necesariamente en los bytes.
    assert!(
        pdf_text.contains("(T) 99(as) 1(a)"),
        "la nota debe listar el tipo Tasa en los operandos de texto: {pdf_text}"
    );
    assert!(
        pdf_text.contains("99999999.99"),
        "la nota debe listar la cota: {pdf_text}"
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(
        !html.contains("intervalo declarado"),
        "la nota técnica es solo PDF"
    );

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
    assert!(
        !d.join("doc.pdf").exists(),
        "NO debe existir PDF cuando el contrato falla"
    );
}

#[test]
fn contrato_de_tipo_violado_bloquea_la_emision_y_muestra_el_shape() {
    let d = tmpdir("tipo-violado");
    let f = d.join("doc.dur");
    let src = "title Tipo\n\ncalc\ntype A = Decimal<8, 2> where 0.00 .. 999999.99;\nconst x : A = 2.00;\nend\n\nassert tipo: x : Decimal<8,1>\n";
    std::fs::write(&f, src).unwrap();

    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0211"), "se esperaba D0211: {}", err);
    assert!(
        err.contains("esc(s=2)"),
        "debe mostrar el shape real: {}",
        err
    );
    assert!(
        err.contains("assert tipo"),
        "debe citar el contrato: {}",
        err
    );
    assert!(
        !d.join("doc.pdf").exists(),
        "no debe emitir PDF si falla el tipo"
    );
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
    assert!(
        err.contains("E0301"),
        "se esperaba E0301 (unidades): {}",
        err
    );
    // `return masa + long;` es la línea 12 del .dur
    assert!(
        err.contains(":12:"),
        "el span debe citar la línea 12 del .dur: {}",
        err
    );
    assert!(!d.join("doc.pdf").exists());
}

#[test]
fn error_de_import_usuario_cita_el_archivo_aba_y_su_linea() {
    let d = tmpdir("import-aba");
    let f = d.join("doc.dur");
    let imported = d.join("utilx.aba");
    std::fs::write(
        &f,
        "title T\n\ncalc\nimport utilx.*;\nend\n\nTexto de prueba.\n",
    )
    .unwrap();
    std::fs::write(
        &imported,
        "module utilx;\nexport function broken( -> Boolean is\nbegin\n    return true;\nend broken;\n",
    )
    .unwrap();

    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0101"), "se esperaba D0101: {err}");
    assert!(err.contains("E0100"), "se esperaba E0100: {err}");
    assert!(
        err.contains(&format!("{}:2:25", imported.display())),
        "el span debe apuntar al `.aba` original: {err}"
    );
    assert!(err.contains("  2 | export function broken( -> Boolean is"));
    assert!(err.lines().any(|line| line.trim_end().ends_with('^')));
    assert!(
        !err.contains("durero-work-"),
        "no debe exponer una ruta temporal: {err}"
    );
    assert!(!d.join("doc.pdf").exists());
}

#[test]
fn error_sintactico_en_calc_muestra_columna_y_fragmento() {
    let d = tmpdir("calc-span");
    let f = d.join("doc.dur");
    std::fs::write(
        &f,
        "title T\n\ncalc\nfunction broken() -> Boolean is\nbegin\n    return );\nend broken;\nend\n",
    )
    .unwrap();

    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0101"), "se esperaba D0101: {err}");
    assert!(err.contains("E0100"), "se esperaba E0100: {err}");
    assert!(
        err.contains(&format!("{} (línea del .dur):6:12", f.display())),
        "el span debe apuntar a línea 6, columna 12 del `.dur`: {err}"
    );
    assert!(
        err.contains("  6 |     return );"),
        "falta el source excerpt: {err}"
    );
    let caret = err
        .lines()
        .find(|line| line.trim_start().starts_with('|') && line.trim_end().ends_with('^'))
        .expect("el excerpt debe incluir caret");
    assert_eq!(caret.find('^'), Some(16), "caret desalineado: {caret:?}");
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
    assert!(
        err.contains("D0900") || err.to_lowercase().contains("calc"),
        "sintaxis: {}",
        err
    );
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
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("Índice"), "debe haber índice");
    assert!(html.contains("<span class=\"n\">1</span>"), "numeración 1");
    assert!(html.contains("<span class=\"n\">2</span>"), "numeración 2");
    assert!(
        html.contains("href=\"#res\">2</a>"),
        "referencia a sección resuelta a 2"
    );
    assert!(
        html.contains("href=\"#eq:comp\">(2.1)</a>"),
        "referencia a ecuación resuelta a (2.1)"
    );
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
fn referencia_rota_en_caption_de_figura_es_d0900_con_linea() {
    let d = tmpdir("ref-figure-caption");
    let f = d.join("doc.dur");
    std::fs::write(
        &f,
        "title T\n\nfigure Figura\ncaption Véase {ref:fantasma}.\nend\n",
    )
    .unwrap();
    let out = bin().arg(&f).arg("--check").output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0900"), "{err}");
    assert!(
        err.contains("doc.dur:4:"),
        "span de la referencia rota: {err}"
    );
    assert!(err.contains("fantasma"), "{err}");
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
    assert!(
        err.contains("«suma_diez»"),
        "el contrato debe citarse por nombre: {}",
        err
    );
    assert!(!d.join("doc.pdf").exists());
}

#[test]
fn bloque_assert_informa_cada_contrato_falso() {
    let d = tmpdir("assert-block");
    let f = d.join("doc.dur");
    let src = "title T\n\ncalc\ntype C = Decimal<4, 2> where 0.00 .. 99.99;\nconst a : C = 2.00;\nend\n\nassert\npositivo: a > 0.00\nmenor_que_cero: a < 0.00\ndistinto: a /= 2.00\nend\n";
    std::fs::write(&f, src).unwrap();

    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("D0210"), "{err}");
    assert!(err.contains("«menor_que_cero»"), "{err}");
    assert!(err.contains("«distinto»"), "{err}");
    assert!(
        !err.contains("«positivo»"),
        "el contrato verdadero no es fallo: {err}"
    );
    assert!(!d.join("doc.pdf").exists());
}

#[test]
fn plantilla_magazine_pone_clase_y_portada() {
    let d = tmpdir("mag");
    let f = d.join("doc.dur");
    let src = "title Revista\n\ncalc\ntype C = Decimal<9, 0> where 1 .. 999999999;\nconst a : C = 1;\nend\nassert a_ok: a = 1\n\ntemplate magazine\n\nsection Uno\n\nEl valor es {a}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(
        html.contains("body class=\"template-magazine theme-light\""),
        "clases de plantilla y tema por defecto en el HTML"
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    assert!(
        pdf.windows(9).any(|w| w == b"/Times-Ro"),
        "la portada usa Times"
    );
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
    std::fs::write(
        &f,
        "title T\n\nUna frase[^Primera nota.] y otra[^Segunda nota.].\n",
    )
    .unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(
        html.contains("id=\"fn-1\"") && html.contains("id=\"fn-2\""),
        "dos notas numeradas"
    );
    assert!(html.contains("Primera nota.") && html.contains("Segunda nota."));
}

#[test]
fn figure_se_numera_y_sale_en_html() {
    let d = tmpdir("fig");
    let f = d.join("doc.dur");
    let src = "title T\n\nsection S\n\nfigure\ncaption Cifra de prueba\nwidth 0.5\nend\nlabel fig:uno\n\nEn {ref:fig:uno}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("<figure>"), "bloque figure");
    assert!(html.contains("Figura 1"), "rótulo numerado");
    assert!(
        html.contains("href=\"#fig:uno\">1</a>"),
        "referencia a la figura resuelta a 1: {}",
        html
    );
}

#[test]
fn import_de_stdlib_dentro_de_calc_verifica() {
    let d = tmpdir("imp");
    let f = d.join("doc.dur");
    let src = "title T\n\ncalc\nimport std.stat.*;\nexport function p50() -> Decimal<12, 6> is\nbegin\n    var v : Matrix<3, 1, Decimal<12, 6>> = [1.000000; 2.000000; 9.000000];\n    return percentil(v, 50);\nend p50;\nend\nassert mediana_es_dos: p50 = 2.000000\n\nLa mediana es {p50}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("2.000000"), "el percentil viene de std.stat");
}

#[test]
fn png_se_incrusta_sin_imagemagick() {
    // RFC-0001: un PNG 8 bits RGB se incrusta tal cual (/FlateDecode + Predictor 15)
    let d = tmpdir("png");
    // PNG mínimo RGB: se incrusta por el camino nativo, sin conversores externos.
    let png = png_rgb_2x2();
    std::fs::write(d.join("fig.png"), &png).unwrap();
    let src = "title T\n\nfigure\ncaption Prueba\nsource fig.png\nwidth 0.5\nend\n";
    std::fs::write(d.join("doc.dur"), src).unwrap();
    let out = bin()
        .arg(d.join("doc.dur"))
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let s = String::from_utf8_lossy(&pdf);
    assert!(
        s.contains("/FlateDecode") && s.contains("/Predictor 15"),
        "PNG nativo en el PDF"
    );
    assert!(!s.contains("/DCTDecode"), "no pasa por JPEG");
}

#[test]
fn guionado_y_kerning_en_columnas() {
    // RFC-0002/0003: la revista parte palabras en columna y emite TJ con kerning
    let d = tmpdir("hyphen");
    let mut src = String::from("title AVANCE DE PRUEBA\n\ntemplate ieee\n\nsection Sección\n\n");
    src.push_str(
        "La constitucionalidad extraordinaria del proyecto transporte informa a la comunidad.\n\n",
    );
    src.push_str(
        "El informe de la revista vuelve sobre la seguridad del transporte público municipal.\n\n",
    );
    src.push_str("AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE AVANCE.\n");
    std::fs::write(d.join("doc.dur"), &src).unwrap();
    let out = bin()
        .arg(d.join("doc.dur"))
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    // PDF-04: los contenidos van en Flate; se descomprimen con el zlib propio
    let s = contenido(&pdf);
    assert!(s.contains(" TJ"), "kerning en TJ");
}

/// Descomprime todos los streams `/Filter /FlateDecode` de un PDF (los
/// contenidos de página) con el `zlib` propio, y los devuelve como texto.
fn contenido(pdf: &[u8]) -> String {
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(p) = find_from(pdf, b"/Filter /FlateDecode", i) {
        let st = match find_from(pdf, b"stream\n", p) {
            Some(x) => x + 7,
            None => break,
        };
        let en = match find_from(pdf, b"\nendstream", st) {
            Some(x) => x,
            None => break,
        };
        if let Ok(raw) = durero_pdf::zlib::decompress(&pdf[st..en]) {
            out.extend_from_slice(&raw);
        }
        i = en + 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn find_from(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from >= hay.len() || needle.is_empty() {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

// ---- Sprint 2: citas, PDF navegable, informe tipográfico, --embed ----

const DOC_CITAS: &str = r#"title Citas y bibliografia
author Ana Prueba
date 2026-12-16

section Introduccion
label sec:intro

Como dice el informe[@perez2024], la seguridad importa[@garcia2023, p. 12]. Y otra vez[@perez2024].

section Metodo

Ver {ref:sec:intro} y el [sitio de Portix](https://portix.example/docs).

references
perez2024: Pérez, J. Seguridad verificable. Editorial Norte, 2024.
garcia2023: García, M. Documentos que se comprueban. Ediciones Sur, 2023.
end
"#;

#[test]
fn pdf_navegable_enlaces_marcadores_e_info() {
    let d = tmpdir("nav");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_CITAS).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let s = String::from_utf8_lossy(&pdf);
    // PDF-14: enlace externo como anotación /URI
    assert!(s.contains("/Subtype /Link"), "anotación de enlace");
    assert!(
        s.contains("/S /URI /URI (https://portix.example/docs)"),
        "URI externa"
    );
    // PDF-05: referencia cruzada interna como /Dest
    assert!(s.contains("/Dest ["), "destino interno");
    // PDF-06: marcadores
    assert!(
        s.contains("/Outlines") && s.contains("/PageMode /UseOutlines"),
        "outlines"
    );
    assert!(
        s.contains("/First ")
            && s.contains(&format!("/Title {}", pdf_utf16_hex("1  Introduccion"))),
        "el marcador del capítulo usa UTF-16BE con BOM"
    );
    // PDF-07: /Info con metadatos y fecha del documento
    assert!(s.contains("/Producer (Durero "), "productor");
    assert!(
        s.contains(&format!("/Title {}", pdf_utf16_hex("Citas y bibliografia"))),
        "el título del documento usa UTF-16BE con BOM"
    );
    assert!(s.contains("/Author (Ana Prueba)"), "autor");
    assert!(s.contains("/CreationDate (D:20261216000000Z)"), "fecha");
    assert!(
        s.contains("/Info ") && s.contains("/Root "),
        "trailer con Info y Root"
    );
    // citas en texto: [1], [2, p. 12] y sección Referencias
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("class=\"cite\""), "cita en HTML");
    assert!(
        html.contains("id=\"ref-perez2024\""),
        "entrada de referencias con ancla"
    );
    assert!(
        html.contains("<section class=\"references\">"),
        "sección de referencias"
    );
    // determinismo byte a byte
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        pdf,
        std::fs::read(d.join("doc.pdf")).unwrap(),
        "PDF determinista"
    );
}

#[test]
fn cita_sin_referencia_es_d0901() {
    let d = tmpdir("bib09");
    let f = d.join("doc.dur");
    std::fs::write(
        &f,
        "title T\n\nsection S\n\nEsto cita[@noexiste] sin bibliografía.\n",
    )
    .unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success(), "debe fallar");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("D0901"),
        "código propio de cita sin referencia: {}",
        err
    );
    assert!(err.contains("noexiste"), "{}", err);
    assert!(err.contains(":5:"), "línea exacta: {}", err);
    assert!(
        !d.join("doc.pdf").exists() && !d.join("doc.html").exists(),
        "no emite nada"
    );
}

#[test]
fn plantilla_apa_e_ieee_cambian_la_cita() {
    for (tpl, esperado) in [("apa", "(Pérez, 2024)"), ("ieee", "[1]")] {
        let d = tmpdir(&format!("cite-{}", tpl));
        let f = d.join("doc.dur");
        let src = format!("title T\ndate 2026-12-16\ntemplate {}\n\nsection S\n\nSegún[@perez2024] importa.\n\nreferences\nperez2024: Pérez, J. Seguridad verificable. Editorial Norte, 2024.\nend\n", tpl);
        std::fs::write(&f, &src).unwrap();
        let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
        assert!(
            out.status.success(),
            "{} stderr: {}",
            tpl,
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
        assert!(
            html.contains(esperado),
            "{} debe mostrar {} — hay: {}",
            tpl,
            esperado,
            &html[..html.len().min(600)]
        );
    }
}

#[test]
fn informe_tipografico_no_cambia_el_pdf() {
    let d = tmpdir("typor");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_CITAS).unwrap();
    let out = bin()
        .arg(&f)
        .arg("--out")
        .arg(&d)
        .arg("--typography-report")
        .output()
        .unwrap();
    assert!(out.status.success());
    let so = String::from_utf8_lossy(&out.stdout);
    assert!(so.contains("[typography]"), "sale el informe: {}", so);
    assert!(
        so.contains("páginas") && so.contains("líneas de cuerpo"),
        "{}",
        so
    );
    let pdf1 = std::fs::read(d.join("doc.pdf")).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        pdf1,
        std::fs::read(d.join("doc.pdf")).unwrap(),
        "--typography-report no altera el PDF"
    );
}

#[test]
fn embed_convierte_figuras_en_data_uri() {
    let d = tmpdir("embed");
    // PNG 1x1 válido (sin ImageMagick: bytes a mano)
    let png: Vec<u8> = vec![
        0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0,
        0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 13, b'I', b'D', b'A',
        b'T', 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89,
        0x99, 0x3d, 0x1d, 0, 0, 0, 0, 73, b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82,
    ];
    std::fs::create_dir_all(d.join("figs")).unwrap();
    std::fs::write(d.join("figs/p.png"), &png).unwrap();
    let src =
        "title T\n\ndate 2026-12-16\n\nsection S\n\nfigure\nsource figs/p.png\nwidth 0.5\nend\n";
    let f = d.join("doc.dur");
    std::fs::write(&f, src).unwrap();
    let out = bin()
        .arg(&f)
        .arg("--out")
        .arg(&d)
        .arg("--embed")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(
        html.contains("src=\"data:image/png;base64,"),
        "figura incrustada como data URI"
    );
    assert!(
        !html.contains("figs/p.png"),
        "sin ruta externa cuando se incrusta"
    );
    // sin --embed vuelve la ruta
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    let html2 = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(
        html2.contains("figs/p.png"),
        "sin --embed se referencia la ruta"
    );
}

#[test]
fn revista_portix_con_tres_citas_compila_en_apa_e_ieee() {
    // criterio de aceptación de RFC-0004
    let base =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/portix-magazine.dur");
    let src = std::fs::read_to_string(&base).expect("leer portix-magazine.dur");
    assert!(
        src.contains("[@portix-readme]")
            && src.contains("[@rfc-0024]")
            && src.contains("[@plan-seguridad]")
    );
    for tpl in ["apa", "ieee", "magazine"] {
        let d = tmpdir(&format!("revista-{}", tpl));
        let f = d.join("portix-magazine.dur");
        let adapted = src.replace("template magazine", &format!("template {}", tpl));
        std::fs::write(&f, &adapted).unwrap();
        let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
        assert!(
            out.status.success(),
            "{} stderr: {}",
            tpl,
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(d.join("portix-magazine.html")).unwrap();
        assert!(
            html.contains("class=\"references\""),
            "{}: sección de referencias",
            tpl
        );
        assert!(
            html.contains("ref-portix-readme"),
            "{}: ancla de la referencia",
            tpl
        );
        if tpl == "apa" {
            assert!(html.contains("(Portix OS, 2026)"), "APA autor-año");
        } else {
            assert!(html.contains("[1]"), "{}: cita numérica", tpl);
        }
    }
}

#[test]
fn flate_comprime_los_contenidos() {
    // PDF-04: el contenido de página va en /Filter /FlateDecode y pesa menos
    let d = tmpdir("flate");
    let f = d.join("doc.dur");
    let mut src = String::from("title Revista de prueba\n\ntemplate ieee\n\n");
    for i in 1..=6 {
        src.push_str(&format!("section Seccion {}\n\n", i));
        src.push_str("La constitucion garantiza la publicidad de las normas y la seguridad juridica de los ciudadanos en todo el territorio nacional. La administracion sirve con objetividad los intereses generales y actua conforme a los principios de eficacia. ");
        src.push_str("El informe anual de la revista vuelve sobre la seguridad del transporte publico municipal y sus efectos en la vida cotidiana de las personas.\n\n");
    }
    std::fs::write(&f, &src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    let n_content = raw.matches("/Filter /FlateDecode /Length").count();
    assert!(
        n_content >= 1,
        "cada página comprime su contenido: {}",
        n_content
    );
    let text = contenido(&pdf);
    assert!(
        text.contains("BT "),
        "el contenido descomprimido es un stream de página: {} bytes",
        text.len()
    );
    assert!(text.contains("TJ"), "con kerning: hay TJ");
    assert!(!text.contains("endstream"), "sin basura del contenedor");
    // el PDF comprimido pesa bastante menos que sus contenidos en claro
    assert!(
        pdf.len() < text.len(),
        "PDF {} B debe pesar menos que su contenido en claro {} B",
        pdf.len(),
        text.len()
    );
}

#[test]
fn ren07_pdfinfo_informa_del_ahorro_de_flate() {
    // REN-07: `pdfinfo` mide contenido en claro vs comprimido (con el zlib propio)
    let d = tmpdir("ren07");
    let f = d.join("doc.dur");
    let mut src = String::from("title Revista de prueba\n\ntemplate ieee\n\nsection Uno\n\n");
    for _ in 0..12 {
        src.push_str("La constitucion garantiza la publicidad de las normas y la seguridad juridica de los ciudadanos en todo el territorio nacional. ");
    }
    std::fs::write(&f, &src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    let info = bin()
        .arg("pdfinfo")
        .arg(d.join("doc.pdf"))
        .output()
        .unwrap();
    assert!(info.status.success());
    let s = String::from_utf8_lossy(&info.stdout);
    let line = s
        .lines()
        .find(|l| l.starts_with("contenido:"))
        .unwrap_or_else(|| panic!("sin línea de contenido: {s}"));
    assert!(line.contains("Flate"), "{line}");
    assert!(line.contains('%'), "porcentaje de ahorro: {line}");
    // el ahorro debe ser real (negativo = comprimido pesa menos)
    let pct: f64 = line
        .rsplit('(')
        .next()
        .and_then(|x| x.split('%').next())
        .and_then(|x| x.trim().parse().ok())
        .unwrap_or(0.0);
    assert!(
        pct < -30.0,
        "el texto repetido debe comprimir >30 %: {line}"
    );
}

#[test]
fn pdf_etiquetado_declara_estructura() {
    // PDF-09a: Tagged PDF — /MarkInfo, /StructTreeRoot y BDC/EMC de los encabezados
    let d = tmpdir("tagged");
    let f = d.join("doc.dur");
    std::fs::write(
        &f,
        "title Etiquetado\n\ndate 2026-12-16\n\nsection Uno\n\nTexto del primer apartado con algo de prosa para que haya linea.\n\nsubsection Uno y medio\n\nMas prosa del subapartado.\n\nsection Dos\n\nOtra seccion con su texto.\n",
    )
    .unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("/MarkInfo <</Marked true>>"), "MarkInfo");
    assert!(raw.contains("/StructTreeRoot"), "StructTreeRoot");
    assert!(
        raw.contains("/Type /StructTreeRoot"),
        "objeto raíz del árbol"
    );
    assert!(raw.contains("/S /Document"), "elemento Document");
    assert!(raw.contains("/S /H1"), "encabezado H1 en el árbol");
    assert!(raw.contains("/S /H2"), "encabezado H2 en el árbol");
    let text = contenido(&pdf);
    assert!(
        text.contains("/H1 <</MCID "),
        "BDC de H1 en el contenido: {:.160}",
        text
    );
    assert!(text.contains("/H2 <</MCID "), "BDC de H2 en el contenido");
    assert!(text.contains("EMC"), "EMC cierra cada marcado");
    // cada BDC tiene su EMC
    assert_eq!(
        text.matches(" BDC").count(),
        text.matches("EMC").count(),
        "BDC/EMC equilibrados"
    );
}

#[test]
fn pdf_etiquetado_parrafos_figuras_y_parent_tree() {
    // PDF-09b: todas las líneas van marcadas (P/H), las figuras como Figure,
    // y el ParentTree mapea página → MCID → StructElem
    let d = tmpdir("tagged2");
    let png = png_rgb_2x2();
    std::fs::write(d.join("p.png"), &png).unwrap();
    let src = "title Etiquetado\n\ndate 2026-12-16\n\nsection Uno\n\nProsa del apartado con su texto suficiente para una linea.\n\nfigure\nsource p.png\nwidth 0.4\ncaption Una figura\nend\n\nMas prosa despues de la figura.\n";
    let f = d.join("doc.dur");
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("/S /P"), "párrafos etiquetados");
    assert!(raw.contains("/S /Figure"), "figura como Figure");
    assert!(raw.contains("/S /H1"), "encabezado H1");
    assert!(raw.contains("/ParentTree "), "referencia al ParentTree");
    assert!(raw.contains("/Type /StructTreeRoot /K"), "raíz");
    assert!(
        raw.contains("/ParentTreeNextKey 1"),
        "una página → una clave"
    );
    assert!(
        raw.contains("/StructParents 0"),
        "la página declara su clave"
    );
    // el ParentTree tiene /Nums con la lista de elementos de la página 0
    let pt = raw.find("/Nums [").expect("Nums");
    let head = &raw[pt..];
    assert!(
        head.starts_with("/Nums [0 ["),
        "Nums por página: {:.60}",
        head
    );
    let text = contenido(&pdf);
    assert!(text.contains("/P <</MCID 0>> BDC"), "BDC de párrafo");
    assert!(text.contains("/Figure <</MCID"), "BDC de figura");
    assert_eq!(
        text.matches(" BDC").count(),
        text.matches("EMC").count(),
        "BDC/EMC equilibrados"
    );
    // la xref sigue consistente: cada objeto apuntado empieza por «N 0 obj»
    let xp = {
        let i = pdf.windows(9).rposition(|w| w == b"startxref").unwrap();
        let rest = &pdf[i + 9..];
        let s = rest
            .iter()
            .skip_while(|c| **c == b'\n')
            .take_while(|c| c.is_ascii_digit())
            .copied()
            .collect::<Vec<u8>>();
        String::from_utf8_lossy(&s).parse::<usize>().unwrap()
    };
    let tail = &pdf[xp..];
    let tr = tail.windows(7).position(|w| w == b"trailer").unwrap();
    for (k, line) in String::from_utf8_lossy(&tail[..tr])
        .lines()
        .skip(2)
        .enumerate()
    {
        if line.len() < 17 {
            continue;
        }
        if let Ok(off) = line[..10].parse::<usize>() {
            if off > 0 {
                let want = format!("{} 0 obj", k);
                assert!(
                    pdf[off..].starts_with(want.as_bytes()),
                    "xref: objeto {} mal apuntado",
                    k
                );
            }
        }
    }
}

#[test]
fn pdf_a_declara_output_intent_y_id() {
    // PDF-10: PDF/A-2b básico — /OutputIntents con sRGB, /ID determinista
    let d = tmpdir("pdfa");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    assert!(
        raw.contains("/OutputIntents ["),
        "OutputIntents en el catálogo"
    );
    assert!(
        raw.contains("/Type /OutputIntent") && raw.contains("/S /GTS_PDFA1"),
        "intención PDF/A"
    );
    assert!(raw.contains("sRGB IEC61966-2.1"), "identificador sRGB");
    assert!(
        raw.contains("/N 3 /Alternate /DeviceRGB"),
        "perfil ICC de 3 componentes"
    );
    // el perfil descomprime y es un ICC de verdad (cabecera acsp)
    let needle = b"/N 3 /Alternate /DeviceRGB";
    let p = pdf
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("perfil ICC");
    let st = pdf[p..]
        .windows(7)
        .position(|w| w == b"stream\n")
        .map(|x| p + x + 7)
        .unwrap();
    let ln: usize = String::from_utf8_lossy(&pdf[p..p + 100])
        .split("/Length ")
        .nth(1)
        .unwrap()
        .split('>')
        .next()
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let icc = durero_pdf::zlib::decompress(&pdf[st..st + ln]).expect("ICC descomprime");
    assert!(
        icc.len() > 128 && &icc[36..40] == b"acsp",
        "cabecera ICC: {} bytes",
        icc.len()
    );
    // /ID determinista: mismo PDF → mismo ID; y 32 hex por entrada
    let ids: Vec<&str> = raw
        .split("/ID [<")
        .nth(1)
        .unwrap()
        .split('>')
        .take(1)
        .collect();
    assert_eq!(ids[0].len(), 32, "ID de 32 hex: {}", ids[0]);
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        pdf,
        std::fs::read(d.join("doc.pdf")).unwrap(),
        "determinista con /ID"
    );
}

#[test]
fn pdf_xmp_determinista_desde_el_dur() {
    // PDF-08: /Metadata XMP con título, autor y fecha del documento (no del reloj)
    let d = tmpdir("xmp");
    let f = d.join("doc.dur");
    std::fs::write(
        &f,
        "title Revista XMP\nauthor Ana Prueba\ndate 2026-12-16\n\nsection S\n\nHola mundo.\n",
    )
    .unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    assert!(
        raw.contains("/Metadata "),
        "referencia al XMP en el catálogo"
    );
    assert!(
        raw.contains("/Type /Metadata /Subtype /XML"),
        "objeto de metadatos XML"
    );
    // el paquete XMP descomprime y lleva los campos
    let needle = b"/Type /Metadata /Subtype /XML";
    let p = pdf
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("objeto XMP");
    let st = pdf[p..]
        .windows(7)
        .position(|w| w == b"stream\n")
        .map(|x| p + x + 7)
        .unwrap();
    let ln: usize = String::from_utf8_lossy(&pdf[p..p + 140])
        .split("/Length ")
        .nth(1)
        .unwrap()
        .split('>')
        .next()
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let xmp = String::from_utf8(
        durero_pdf::zlib::decompress(&pdf[st..st + ln]).expect("XMP descomprime"),
    )
    .unwrap();
    assert!(
        xmp.contains("<x:xmpmeta") && xmp.contains("rdf:RDF"),
        "paquete XMP bien formado"
    );
    assert!(
        xmp.contains("<dc:title>") && xmp.contains("Revista XMP"),
        "título en XMP"
    );
    assert!(
        xmp.contains("<dc:creator>") && xmp.contains("Ana Prueba"),
        "autor en XMP"
    );
    assert!(
        xmp.contains("<xmp:CreateDate>2026-12-16T00:00:00Z</xmp:CreateDate>"),
        "fecha del .dur"
    );
    assert!(xmp.contains("Durero "), "productor");
    // determinista (mismo PDF → mismo XMP)
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    assert_eq!(pdf, std::fs::read(d.join("doc.pdf")).unwrap());
    // sin `date` no se inventa fecha de reloj
    let f2 = d.join("sin.dur");
    std::fs::write(&f2, "title Sin fecha\n\nsection S\n\nHola.\n").unwrap();
    let out = bin().arg(&f2).arg("--out").arg(&d).output().unwrap();
    assert!(out.status.success());
    let pdf2 = std::fs::read(d.join("sin.pdf")).unwrap();
    let x2_raw = String::from_utf8_lossy(&pdf2);
    assert!(
        !x2_raw.contains("CreateDate"),
        "no inventa fecha sin `date` en el .dur"
    );
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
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

/// PNG RGB 2x2 válido y generado en memoria para no depender de ImageMagick.
fn png_rgb_2x2() -> Vec<u8> {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |kind: &[u8], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        png.extend_from_slice(&crc32(&[kind, data].concat()).to_be_bytes());
    };
    chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 2, 8, 2, 0, 0, 0]);
    let pixels = [0, 255, 0, 0, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255];
    chunk(b"IDAT", &zlib_stored(&pixels));
    chunk(b"IEND", &[]);
    png
}

#[test]
fn template_file_se_valida_en_check_antes_de_crear_salidas() {
    let d = tmpdir("template-preflight");
    let source = d.join("doc.dur");
    let valid = d.join("valid.durt");
    let invalid = d.join("invalid.durt");
    std::fs::write(&source, DOC_OK).unwrap();
    std::fs::write(&valid, "durt_version = 1\nextends = \"article\"\n").unwrap();
    std::fs::write(&invalid, "durt_version = 1\nsurprise.key = 2\n").unwrap();

    let good_out = d.join("good-out");
    let success = bin()
        .arg("check")
        .arg(&source)
        .arg("--template-file")
        .arg(&valid)
        .arg("--out")
        .arg(&good_out)
        .output()
        .unwrap();
    assert!(
        success.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&success.stderr)
    );
    assert!(
        !good_out.exists(),
        "check no crea ni el directorio de salida"
    );

    let bad_out = d.join("bad-out");
    let failure = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&invalid)
        .arg("--out")
        .arg(&bad_out)
        .output()
        .unwrap();
    assert_eq!(failure.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&failure.stderr);
    assert!(stderr.contains("invalid.durt:2"), "{stderr}");
    assert!(stderr.contains("clave desconocida"), "{stderr}");
    assert!(!bad_out.exists(), "un .durt inválido no crea salida");

    let missing_value = bin().arg(&source).arg("--template-file").output().unwrap();
    assert_eq!(missing_value.status.code(), Some(2));
    let wrong_extension = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(d.join("template.txt"))
        .output()
        .unwrap();
    assert_eq!(wrong_extension.status.code(), Some(2));
}

#[test]
fn placement_span_fuera_de_reticula_falla_antes_de_emitir_salidas() {
    let d = tmpdir("durt-v2-span-overflow");
    let source = d.join("doc.dur");
    let style = d.join("tema.durt");
    let output = d.join("salida");
    std::fs::write(&source, DOC_OK).unwrap();
    std::fs::write(
        &style,
        "durt_version = 2\nextends = \"article\"\nlayout.body.columns = 4\nselector.bad.component = \"figure\"\nselector.bad.column = 4\nselector.bad.column_span = 2\n",
    )
    .unwrap();
    let result = bin()
        .arg("check")
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&output)
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("ocupa columnas 4–5"), "{stderr}");
    assert!(!output.exists());
}

#[test]
fn template_file_aplica_tokens_tipados_al_html_y_flags_de_geometria_al_final() {
    let d = tmpdir("template-style-html");
    let source = d.join("doc.dur");
    let style = template_fixture("tokens-compartidos.durt");
    std::fs::write(&source, DOC_OK).unwrap();
    let result = bin()
        .arg(&source)
        .arg("--html")
        .arg("--template-file")
        .arg(&style)
        .arg("--page-size")
        .arg("A4")
        .arg("--margin")
        .arg("12")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("body class=\"template-poster-a1 theme-light\""));
    assert!(html.contains("size: 500.00pt 700.00pt"), "{html}");
    assert!(
        html.contains("margin: 25.00pt 30.00pt 35.00pt 40.00pt"),
        "{html}"
    );
    for color in ["#123456", "#abcdef", "#fafbfc", "#667788", "#99aabb"] {
        assert!(html.contains(color), "missing {color}");
    }
    assert!(html.rfind("size: A4").unwrap() > html.find("size: 500.00pt").unwrap());
    assert!(html.rfind("margin: 12.00pt").unwrap() > html.find("margin: 25.00pt").unwrap());
}

#[test]
fn base_profile_durt_prevalece_y_tokens_llegan_a_pdf_y_html() {
    let d = tmpdir("template-base-profile");
    let source = d.join("doc.dur");
    let style = template_fixture("tokens-compartidos.durt");
    std::fs::write(&source, format!("template magazine\n{}", DOC_OK)).unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("body class=\"template-poster-a1 theme-light\""));
    assert!(html.contains("size: 500.00pt 700.00pt"));
    assert!(html.contains("color: #123456"));
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(pdf.contains("/MediaBox [0 0 500.00 700.00]"));

    let explicit_theme = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--theme")
        .arg("light")
        .arg("--page-size")
        .arg("A4")
        .arg("--margin")
        .arg("12")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(explicit_theme.status.success());
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("size: 500.00pt 700.00pt"));
    assert!(html.contains("size: A4"));
    assert!(html.contains("margin: 12.00pt"));
    assert!(!html.contains("color: #123456"));
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    assert!(String::from_utf8_lossy(&pdf).contains("/MediaBox [0 0 595.28 841.89]"));
}

#[test]
fn durt_v2_selectores_contextuales_etiquetan_html_y_compilan_pdf() {
    let d = tmpdir("durt-v2-selectors");
    let source = d.join("doc.dur");
    let style = d.join("tema.durt");
    std::fs::write(
        &source,
        "title Diseño propio\n\nassert columna_no_espuria: 1 = 1\n\nsection Principal\nlabel sec:parent\n\nTexto principal.\n\nsubsection Detalle\nlabel sec:child\n\nPárrafo dentro de la subsección.\n\nquote\nCita destinada a la segunda columna.\nend\n\nfigure\ncaption Figura contextual\nend\nlabel fig:one\n\ntable\ncaption Datos\nNombre | Valor\n:----- | -----:\nA | 1\nend\n",
    )
    .unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
extends = "article"
style.context.color = "#123456"
style.hero.width_pt = 240
style.finalrow.color = "#AA2244"
style.firstcaption.color = "#334455"
layout.body.columns = 2
selector.context.component = "paragraph"
selector.context.within = "sec:parent"
selector.context.style = "context"
selector.right-quote.component = "quote"
selector.right-quote.column = 2
selector.hidden-note.component = "note"
selector.hidden-note.column = 2
selector.figure.component = "figure"
selector.figure.label = "fig:one"
selector.figure.style = "hero"
selector.figure.column_span = 2
selector.finalrow.component = "table-row"
selector.finalrow.occurrence = "last"
selector.finalrow.style = "finalrow"
selector.firstcaption.component = "figure-caption"
selector.firstcaption.occurrence = "first"
selector.firstcaption.style = "firstcaption"
"##,
    )
    .unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("data-durt-component=\"paragraph\""));
    assert!(html.contains("data-durt-within=\"sec:parent sec:child\""));
    assert!(html.contains("data-durt-column=\"2\""));
    assert_eq!(html.matches("class=\"durt-column-reset\"").count(), 1);
    assert_eq!(html.matches("class=\"durt-column-step\"").count(), 1);
    assert!(html.contains("break-before: column"));
    assert!(html.contains("data-durt-component=\"figure-caption\""));
    assert!(html.contains("data-durt-column-span=\"all\""));
    assert!(html.contains("column-span: all; break-inside: avoid"));
    assert!(html.contains("data-durt-component=\"table-row\""));
    assert!(html.contains("[data-durt-within~=\"sec\\3a parent\"]"));
    assert!(html.contains("[data-durt-component=\"table-row\"][data-durt-last]"));
    assert!(html.contains("[data-durt-component=\"figure-caption\"][data-durt-first]"));
    assert!(html.contains("img { width: 240pt !important;"));
    assert!(html.contains("color: #aa2244"));
    assert!(html.contains("color: #334455"));
    assert!(std::fs::read(d.join("doc.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.4"));
}

#[test]
fn placement_column_3_se_proyecta_a_pdf_y_html() {
    let d = tmpdir("durt-v2-column-3");
    let source = d.join("doc.dur");
    let style = d.join("tema.durt");
    std::fs::write(
        &source,
        "Texto reservado para la tercera columna.\n\nOtro párrafo.",
    )
    .unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
extends = "article"
layout.body.columns = 3
selector.third-column.component = "paragraph"
selector.third-column.occurrence = "first"
selector.third-column.column = 3
"##,
    )
    .unwrap();

    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("data-durt-column=\"3\""));
    assert!(html.contains("class=\"durt-column-reset\""));
    assert_eq!(html.matches("class=\"durt-column-step\"").count(), 2);
    assert!(html.contains("break-before: page; page-break-before: always"));
    assert!(html.contains("break-before: column"));
    assert!(std::fs::read(d.join("doc.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.4"));
}

#[test]
fn placement_order_por_label_es_compartido_por_pdf_y_html() {
    let d = tmpdir("durt-v2-order-body");
    let source = d.join("doc.dur");
    let style = d.join("tema.durt");
    std::fs::write(
        &source,
        "figure\ncaption SLOT A\nend\nlabel fig:a\n\nfigure\ncaption SLOT B\nend\nlabel fig:b\n",
    )
    .unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
extends = "article"
selector.slot-a.label = "fig:a"
selector.slot-a.order = 20
selector.slot-b.label = "fig:b"
selector.slot-b.order = 10
"##,
    )
    .unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.find("SLOT B").unwrap() < html.find("SLOT A").unwrap());
    assert!(std::fs::read(d.join("doc.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.4"));
}

#[test]
fn placement_span_parcial_es_compartido_por_pdf_y_html() {
    let d = tmpdir("durt-v2-partial-span");
    let source = d.join("doc.dur");
    let style = d.join("tema.durt");
    std::fs::write(
        &source,
        "Este párrafo ocupará las columnas dos y tres.\n\nOtro párrafo.",
    )
    .unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
extends = "article"
layout.body.columns = 4
layout.body.gap_pt = 12
selector.partial.component = "paragraph"
selector.partial.occurrence = "first"
selector.partial.column = 2
selector.partial.column_span = 2
"##,
    )
    .unwrap();

    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("data-durt-column=\"2\" data-durt-column-span=\"2\""));
    assert!(html.contains("width: calc(50.0000% - 6.00pt); margin-left: calc(25.0000% + 3.00pt)"));
    assert!(std::fs::read(d.join("doc.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.4"));
}

#[test]
fn placement_de_parrafo_y_cita_en_portada_es_compartido_pdf_html() {
    let d = tmpdir("durt-placement-cover");
    let source = d.join("editorial.dur");
    let style = d.join("editorial.durt");
    std::fs::write(
        &source,
        "title Portix editorial\n\nauthor Equipo Portix\n\nUna entradilla seleccionada debe abrir la portada.\n\nquote\nLa promesa del proyecto, destacada como una cita.\nend\n\nsection Evidencia\n\nEl cuerpo continúa en la región editorial.\n",
    )
    .unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
extends = "article"
region.cover.rect_pt = [40, 40, 515, 720]
region.cover.role = "cover"
region.body.rect_pt = [46, 50, 503, 742]
region.body.role = "body"
region.body.columns = 2
region.body.gap_pt = 18
selector.lead.component = "paragraph"
selector.lead.occurrence = "first"
selector.lead.region = "cover"
selector.lead.order = 20
selector.pullquote.component = "quote"
selector.pullquote.occurrence = "first"
selector.pullquote.region = "cover"
selector.pullquote.order = 10
"##,
    )
    .unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );

    let html = std::fs::read_to_string(d.join("editorial.html")).unwrap();
    let cover_start = html.find("<section class=\"durt-cover-region\"").unwrap();
    let body_start = html.find("<section class=\"durt-body-region\"").unwrap();
    let cover_html = &html[cover_start..body_start];
    let body_html = &html[body_start..];
    assert!(cover_html.contains("Una entradilla seleccionada debe abrir la portada."));
    assert!(cover_html.contains("La promesa del proyecto, destacada como una cita."));
    assert!(
        cover_html
            .find("La promesa del proyecto, destacada como una cita.")
            .unwrap()
            < cover_html
                .find("Una entradilla seleccionada debe abrir la portada.")
                .unwrap()
    );
    assert!(!body_html.contains("Una entradilla seleccionada debe abrir la portada."));
    assert!(body_html.contains("El cuerpo continúa en la región editorial."));

    let pdf = std::fs::read(d.join("editorial.pdf")).unwrap();
    let pdf_text = contenido(&pdf);
    // El PDF se comprueba como artefacto generado; el texto de página usa
    // códigos CID y no puede validarse con una búsqueda ASCII en el stream.
    assert!(
        pdf_text.contains("BT"),
        "el PDF debe contener operaciones de texto"
    );
    let info = bin()
        .arg("pdfinfo")
        .arg(d.join("editorial.pdf"))
        .output()
        .unwrap();
    assert!(info.status.success());
    assert!(
        String::from_utf8_lossy(&info.stdout).contains("páginas: 2"),
        "la portada debe caber en una página y el cuerpo ocupar otra"
    );
}

#[test]
fn durt_v2_caja_de_region_se_renderiza_en_html_y_pdf() {
    let d = tmpdir("durt-v2-region-box");
    let source = d.join("doc.dur");
    let style = d.join("tema.durt");
    std::fs::write(&source, "title Caja de región\n\nTexto en el cuerpo.\n").unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
region.body.rect_pt = [40, 50, 500, 700]
region.body.role = "body"
region.body.background = "#F4F1E8"
region.body.border_color = "#E85D3F"
region.body.border_width_pt = 2
region.body.border_side = "left"
"##,
    )
    .unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("background-color: #f4f1e8"));
    assert!(html.contains("border-left-width: 2pt"));
    assert!(html.contains("border-left-color: #e85d3f"));
    assert!(std::fs::read(d.join("doc.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.4"));
}

#[test]
fn durt_v2_adornos_se_renderizan_en_html_y_pdf() {
    let d = tmpdir("durt-v2-ornaments");
    let source = d.join("doc.dur");
    let style = d.join("tema.durt");
    std::fs::write(
        &source,
        "title Adornos\n\nUna página para probar formas vectoriales.\n",
    )
    .unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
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
"##,
    )
    .unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(
        html.contains("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">")
    );
    assert!(html.contains("@media screen and (max-width: 830px)"));
    assert!(html.contains("body.template-article a.fnback { color: #64748b; }"));
    assert!(html.contains("durt-ornaments-background"));
    assert!(html
        .contains(".durt-body-region p { break-inside: avoid-column; page-break-inside: avoid; }"));
    assert!(html.contains("<rect x=\"10\" y=\"10\" width=\"40\" height=\"20\""));
    assert!(html.contains("durt-ornaments-foreground"));
    assert!(html.contains(".durt-ornaments{position:absolute;left:0;top:0;width:auto;height:auto;pointer-events:none}"));
    assert!(html
        .contains("@media print{main{position:relative}.durt-ornaments{position:absolute;inset:auto;left:0;top:0;width:auto;height:auto}}"));
    assert!(html.contains("<line x1=\"30\" y1=\"40\" x2=\"110\" y2=\"40\""));
    assert!(html.contains("<circle cx=\"60\" cy=\"60\" r=\"10\""));
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(pdf.starts_with("%PDF-1.4"));
    assert!(pdf.contains("/MediaBox [0 0 595.28 841.89]"));
}

#[test]
fn tokens_omitidos_heredan_del_perfil_base_integrado() {
    let d = tmpdir("template-base-defaults");
    let source = d.join("doc.dur");
    let style = template_fixture("perfil-base.durt");
    std::fs::write(&source, format!("template magazine\n{}", DOC_OK)).unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("doc.html")).unwrap();
    assert!(html.contains("body class=\"template-letter theme-light\""));
    assert!(html.contains("@page { size: A4; margin: 25mm 28mm; }"));
    assert!(!html.contains("size: 500.00pt"));
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    assert!(String::from_utf8_lossy(&pdf).contains("/MediaBox [0 0 595.28 841.89]"));
}

#[test]
fn layout_compartido_aplica_regiones_columnas_y_section_break_en_pdf_html() {
    let d = tmpdir("shared-layout");
    let source = d.join("layout.dur");
    let template = template_fixture("layout-compartido.durt");
    std::fs::write(
        &source,
        "title Diseño multipágina\nauthor Equipo\n\nsection Primera\n\nTexto de la primera sección.\n\nsection Segunda\n\nTexto de la segunda sección.\n",
    )
    .unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );

    let html = std::fs::read_to_string(d.join("layout.html")).unwrap();
    assert!(html.contains("<section class=\"durt-body-region\">"));
    assert!(html.contains("class=\"durt-header-region\">Diseño multipágina"));
    assert!(html.contains("class=\"durt-footer-region\">"));
    assert!(html.contains("position: static; display: block;"));
    assert!(!html.contains("position: fixed"));
    assert!(!html.contains("counter(page)"));
    assert!(html.contains("column-span: all; break-inside: avoid;"));
    assert!(html.contains(
        "@page durero-body { size: 500.00pt 700.00pt; margin: 20.00pt 40.00pt 60.00pt 40.00pt; }"
    ));
    assert!(html.contains("column-count: 2; column-gap: 18.00pt"));
    assert!(html.contains("h2:not(:first-of-type) { break-before: page"));

    let pdf = std::fs::read(d.join("layout.pdf")).unwrap();
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(pdf.contains("/MediaBox [0 0 500.00 700.00]"));
    assert_eq!(
        pdf.matches("/Type /Page ").count(),
        2,
        "cada sección en página propia"
    );
}

#[test]
fn header_html_se_ubica_tras_el_salto_inicial_y_no_emite_folio_fijo() {
    let d = tmpdir("header-flow-html");
    let source = d.join("header.dur");
    let style = d.join("header.durt");
    std::fs::write(
        &source,
        "title Encabezado sin solape\n\nPárrafo destinado a la segunda columna.\n",
    )
    .unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
extends = "article"
layout.body.columns = 2
region.cover.rect_pt = [40, 40, 420, 620]
region.cover.role = "cover"
region.body.rect_pt = [40, 50, 420, 590]
region.body.role = "body"
region.header.rect_pt = [40, 20, 450, 24]
region.header.role = "header"
selector.second-column.component = "paragraph"
selector.second-column.column = 2
"##,
    )
    .unwrap();

    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("header.html")).unwrap();
    let header = html.find("class=\"durt-header-region\"").unwrap();
    let step = html.find("class=\"durt-column-step\"").unwrap();
    let paragraph = html.find("data-durt-component=\"paragraph\"").unwrap();
    assert!(header < step && step < paragraph);
    assert!(!html.contains("class=\"durt-column-reset\""));
    assert!(html.contains(".durt-cover-region { page: durero-cover; break-after: page;"));
    assert!(html.contains(
        "@page durero-body { size: 595.28pt 841.89pt; margin: 20.00pt 135.28pt 201.89pt 40.00pt; }"
    ));
    assert!(html.contains("width: 420.00pt; height: 24.00pt; margin: 0.00pt 0 6.00pt 0.00pt;"));
    assert!(html.contains("position: static; display: block;"));
    assert!(!html.contains("position: fixed"));
    assert!(!html.contains("counter(page)"));
    assert!(html.contains("@media print { body > footer { display: none !important; } }"));
    assert!(html.contains(
        "@media screen { main { position: relative; display: flow-root; box-sizing: border-box; width: 595.28pt;"
    ));
    assert!(html.contains(
        "width: 420.00pt; min-height: 590.00pt; margin-top: 50.00pt; margin-left: 40.00pt;"
    ));
}

#[test]
fn template_layout_fuera_de_pagina_efectiva_falla_antes_de_emitir() {
    let d = tmpdir("template-layout-outside");
    let source = d.join("layout.dur");
    let style = d.join("outside.durt");
    std::fs::write(&source, DOC_OK).unwrap();
    std::fs::write(
        &style,
        "durt_version = 1\nextends = \"article\"\nregion.body.rect_pt = [40, 60, 700, 500]\nregion.body.role = \"body\"\n",
    )
    .unwrap();
    let output_dir = d.join("out");
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&output_dir)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("region.body.rect_pt"), "{stderr}");
    assert!(!output_dir.exists());

    let flagged = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(template_fixture("layout-compartido.durt"))
        .arg("--page-size")
        .arg("A5")
        .arg("--out")
        .arg(&output_dir)
        .output()
        .unwrap();
    assert_eq!(flagged.status.code(), Some(1));
    assert!(!output_dir.exists());
}

#[test]
fn region_cover_genera_portada_y_body_en_pdf_html() {
    let d = tmpdir("shared-cover");
    let source = d.join("cover.dur");
    let template = template_fixture("layout-portada.durt");
    std::fs::write(
        &source,
        "title Portada tipada\n\nauthor Equipo\n\nsection Contenido\n\nTexto del cuerpo.\n",
    )
    .unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(d.join("cover.html")).unwrap();
    assert!(html.contains("<section class=\"durt-cover-region\">"));
    assert!(html.contains("Portada tipada"));
    assert!(html.contains(
        "@page durero-cover { size: 500.00pt 700.00pt; margin: 40.00pt 40.00pt 40.00pt 40.00pt; }"
    ));
    let pdf = std::fs::read(d.join("cover.pdf")).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&pdf)
            .matches("/Type /Page ")
            .count(),
        2
    );
}

#[test]
fn durt_v2_file_y_fallbacks_tipados_se_publican_en_html_y_pdf() {
    let d = tmpdir("durt-v2-font-assets");
    let source = d.join("doc.dur");
    let style = d.join("fonts-v2.durt");
    let font_dir = d.join("fonts");
    std::fs::create_dir_all(&font_dir).unwrap();
    std::fs::copy(
        font_fixture("LiberationSans-Regular.ttf"),
        font_dir.join("body.ttf"),
    )
    .unwrap();
    std::fs::copy(
        font_fixture("LiberationSans-Regular.ttf"),
        font_dir.join("fallback.ttf"),
    )
    .unwrap();
    std::fs::write(&source, "title Tipografía v2\n\nTexto con acento: á.\n").unwrap();
    std::fs::write(
        &style,
        r##"durt_version = 2
font.body.file = "fonts/body.ttf"
font.body.fallbacks = ["fonts/fallback.ttf"]
"##,
    )
    .unwrap();
    let output_dir = d.join("out");
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&output_dir)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(output_dir.join("doc.html")).unwrap();
    assert!(html.contains("fonts/durero-font-body.ttf"));
    assert!(html.contains("fonts/durero-font-body-fallback-1.ttf"));
    assert_eq!(
        std::fs::read(output_dir.join("fonts/durero-font-body.ttf")).unwrap(),
        std::fs::read(font_dir.join("body.ttf")).unwrap()
    );
    assert_eq!(
        std::fs::read(output_dir.join("fonts/durero-font-body-fallback-1.ttf")).unwrap(),
        std::fs::read(font_dir.join("fallback.ttf")).unwrap()
    );
    let pdf = std::fs::read(output_dir.join("doc.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(String::from_utf8_lossy(&pdf).contains("/Subtype /Type0"));
}

#[test]
fn template_local_fonts_se_incrustan_por_rol_y_ttf_explicito_prevalece() {
    let d = tmpdir("template-local-fonts-pdf");
    let source = d.join("doc.dur");
    let template = d.join("fonts.durt");
    let font_dir = d.join("fonts");
    std::fs::create_dir_all(&font_dir).unwrap();
    for role in ["body", "heading", "caption", "mono"] {
        std::fs::copy(
            font_fixture("LiberationSans-Regular.ttf"),
            font_dir.join(format!("{role}.ttf")),
        )
        .unwrap();
    }
    std::fs::write(
        &source,
        "title PDF tipográfico\n\nsection Encabezado\n\nTexto con `código`.\n\nfigure\ncaption Pie de figura\nend\n",
    )
    .unwrap();
    std::fs::write(
        &template,
        "durt_version = 1\nfont.body = \"fonts/body.ttf\"\nfont.heading = \"fonts/heading.ttf\"\nfont.caption = \"fonts/caption.ttf\"\nfont.mono = \"fonts/mono.ttf\"\n",
    )
    .unwrap();

    let output_dir = d.join("out-local");
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--out")
        .arg(&output_dir)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(output_dir.join("doc.html")).unwrap();
    for (role, output_name, family) in [
        ("body", "fonts/durero-font-body.ttf", "DureroBody"),
        ("heading", "fonts/durero-font-heading.ttf", "DureroHeading"),
        ("caption", "fonts/durero-font-caption.ttf", "DureroCaption"),
        ("mono", "fonts/durero-font-mono.ttf", "DureroMono"),
    ] {
        assert!(html.contains(&format!("font-family: '{family}'")));
        assert!(html.contains(&format!("url('{output_name}')")));
        assert_eq!(
            std::fs::read(output_dir.join(output_name)).unwrap(),
            std::fs::read(font_dir.join(format!("{role}.ttf"))).unwrap()
        );
    }
    assert!(!html.contains("data:font/"));
    assert!(!html.contains("https://"));
    assert!(!html.contains("fonts/body.ttf"));
    for selector in [
        "body.template-article main",
        "body.template-article h1.doc",
        "body.template-article figure figcaption",
        "body.template-article code",
    ] {
        assert!(html.contains(selector), "missing role selector {selector}");
    }

    let repeat_dir = d.join("out-local-repeat");
    let repeated = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--out")
        .arg(&repeat_dir)
        .output()
        .unwrap();
    assert!(
        repeated.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&repeated.stderr)
    );
    for name in [
        "doc.html",
        "doc.pdf",
        "fonts/durero-font-body.ttf",
        "fonts/durero-font-heading.ttf",
        "fonts/durero-font-caption.ttf",
        "fonts/durero-font-mono.ttf",
    ] {
        assert_eq!(
            std::fs::read(output_dir.join(name)).unwrap(),
            std::fs::read(repeat_dir.join(name)).unwrap(),
            "same inputs yield identical {name}"
        );
    }

    let pdf = std::fs::read(output_dir.join("doc.pdf")).unwrap();
    let pdf_text = String::from_utf8_lossy(&pdf);
    for resource in ["/F10 ", "/F11 ", "/F12 ", "/F13 "] {
        assert!(
            pdf_text.contains(resource),
            "missing role resource {resource}"
        );
    }
    assert_eq!(pdf_text.matches("/FontFile2").count(), 4);
    assert_eq!(pdf_text.matches("/ToUnicode").count(), 14);
    for resource in ["/F10 15 0 R", "/F11 19 0 R", "/F12 23 0 R", "/F13 27 0 R"] {
        assert!(
            pdf_text.contains(resource),
            "role resource is bound to its object: {resource}"
        );
    }
    assert!(
        pdf_text.contains("/F13 27 0 R >> >> /StructParents"),
        "all local font resources must remain inside the page /Font dictionary"
    );
    assert!(
        !pdf_text.contains("/Font << /F1 3 0 R"),
        "a document using embedded role fonts must not expose unembedded Base-14 resources"
    );
    assert!(
        !pdf_text.contains("/F13 27 0 R > >>"),
        "no unmatched dictionary closer before the last local font"
    );

    let output_override = d.join("out-explicit");
    let explicit = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--ttf")
        .arg(font_fixture("LiberationSans-Regular.ttf"))
        .arg("--out")
        .arg(&output_override)
        .output()
        .unwrap();
    assert!(
        explicit.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&explicit.stderr)
    );
    let overridden = std::fs::read(output_override.join("doc.pdf")).unwrap();
    let overridden = String::from_utf8_lossy(&overridden);
    assert!(!overridden.contains("/F10 "));
    assert_eq!(overridden.matches("/FontFile2").count(), 1);

    let invalid_ttf = d.join("invalid.ttf");
    std::fs::write(&invalid_ttf, b"not a font").unwrap();
    let failed_dir = d.join("out-invalid-explicit");
    let failed = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--ttf")
        .arg(&invalid_ttf)
        .arg("--out")
        .arg(&failed_dir)
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("ttf: archivo demasiado corto"));
    assert!(
        !failed_dir.join("doc.pdf").exists(),
        "fuente inválida no publica PDF"
    );
    assert!(
        !failed_dir.join("doc.html").exists(),
        "fuente inválida no publica HTML"
    );
}

#[test]
fn template_preflight_resuelve_activos_y_no_toca_salidas_ante_fallo() {
    let d = tmpdir("template-assets");
    let source = d.join("doc.dur");
    let template = d.join("with-font.durt");
    std::fs::write(&source, DOC_OK).unwrap();
    std::fs::create_dir(d.join("fonts")).unwrap();
    std::fs::copy(
        font_fixture("LiberationSans-Regular.ttf"),
        d.join("fonts/body.ttf"),
    )
    .unwrap();
    std::fs::write(
        &template,
        "durt_version = 1\nfont.body = \"fonts/body.ttf\"\n",
    )
    .unwrap();

    let out_dir = d.join("out");
    let valid = bin()
        .arg("check")
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--out")
        .arg(&out_dir)
        .output()
        .unwrap();
    assert!(
        valid.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&valid.stderr)
    );
    assert!(!out_dir.exists(), "preflight check no crea el destino");

    let existing = d.join("existing");
    std::fs::create_dir_all(&existing).unwrap();
    std::fs::write(existing.join("doc.pdf"), b"old-pdf").unwrap();
    std::fs::write(existing.join("doc.html"), b"old-html").unwrap();
    std::fs::write(
        &template,
        "durt_version = 1\nfont.body = \"missing/body.ttf\"\n",
    )
    .unwrap();
    let invalid = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--out")
        .arg(&existing)
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&invalid.stderr);
    assert!(stderr.contains("no se pudo resolver"), "{stderr}");
    assert_eq!(std::fs::read(existing.join("doc.pdf")).unwrap(), b"old-pdf");
    assert_eq!(
        std::fs::read(existing.join("doc.html")).unwrap(),
        b"old-html"
    );

    std::fs::write(&source, "calc\n1 +\nend\n").unwrap();
    let order = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--out")
        .arg(&existing)
        .output()
        .unwrap();
    let order_stderr = String::from_utf8_lossy(&order.stderr);
    assert!(order_stderr.contains("error[PLA-24]"), "{order_stderr}");
    assert!(!order_stderr.contains("error[D0900]"), "{order_stderr}");
    assert_eq!(std::fs::read(existing.join("doc.pdf")).unwrap(), b"old-pdf");

    let oversized = d.join("oversized.durt");
    std::fs::write(&oversized, vec![b'x'; 64 * 1024 + 1]).unwrap();
    let oversized_out = d.join("oversized-out");
    let rejected = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&oversized)
        .arg("--out")
        .arg(&oversized_out)
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("excede el límite"));
    assert!(!oversized_out.exists());
}

#[test]
fn check_no_emite_artefactos() {
    // OUT-12: --check verifica y sale 0 sin escribir HTML ni PDF
    let d = tmpdir("check");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let out = bin()
        .arg(&f)
        .arg("--check")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!d.join("doc.pdf").exists(), "--check no debe emitir PDF");
    assert!(!d.join("doc.html").exists(), "--check no debe emitir HTML");
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("--check"), "{s}");
}

#[test]
fn trace_valores_vuelca_el_oraculo_en_humano_y_en_json() {
    let d = tmpdir("trace-values");
    let f = d.join("doc.dur");
    let src = "title T\n\ncalc\ntype C = Decimal<4, 2> where 0.00 .. 99.99;\nconst a : C = 2.00;\nend\n\nEl valor es {a}.\n\nassert positivo: a > 0.00\n";
    std::fs::write(&f, src).unwrap();

    let human = bin()
        .arg(&f)
        .arg("--check")
        .arg("--trace-valores")
        .output()
        .unwrap();
    assert!(
        human.status.success(),
        "{}",
        String::from_utf8_lossy(&human.stderr)
    );
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(stderr.contains("[trace-valores]"), "{stderr}");
    assert!(stderr.contains("a = 2.00"), "{stderr}");
    assert!(stderr.contains("contrato «positivo»"), "{stderr}");

    let json = bin()
        .arg(&f)
        .arg("--check")
        .arg("--trace-valores")
        .arg("--format")
        .arg("json")
        .output()
        .unwrap();
    assert!(
        json.status.success(),
        "{}",
        String::from_utf8_lossy(&json.stderr)
    );
    let stdout = String::from_utf8(json.stdout).unwrap();
    assert_json_object(&stdout);
    assert!(
        stdout.contains(r#""oracle_values":[{"name":"a","value":"2.00"}]"#),
        "{stdout}"
    );

    let failing = d.join("failing.dur");
    std::fs::write(
        &failing,
        src.replace("assert positivo: a > 0.00", "assert positivo: a > 3.00"),
    )
    .unwrap();
    let failed = bin()
        .arg(&failing)
        .arg("--check")
        .arg("--trace-valores")
        .arg("--format")
        .arg("json")
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(
        failed.stdout.is_empty(),
        "no se emite reporte de éxito en fallo"
    );
    let failed_stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(failed_stderr.contains("a = 2.00"), "{failed_stderr}");
    assert!(failed_stderr.contains("FALSO"), "{failed_stderr}");
}

#[test]
fn diagnostics_exporta_catalogo_json_versionado_y_completo() {
    let out = bin()
        .arg("diagnostics")
        .arg("--format")
        .arg("json")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json = String::from_utf8(out.stdout).unwrap();
    assert_json_object(&json);
    assert!(json.contains(r#""schema_version": 1"#), "{json}");
    assert!(
        json.contains(r#""catalog": "durero-diagnostics""#),
        "{json}"
    );
    assert!(
        json.contains(r#""code": "D0210""#),
        "falta código Durero: {json}"
    );
    assert!(
        json.contains(r#""code": "W0100""#),
        "falta código de aviso: {json}"
    );
    assert!(
        json.contains(r#""code": "E0100""#),
        "falta código Ábada: {json}"
    );
    assert!(
        json.contains(r#""version": "v1.0.0-rc.1""#),
        "falta versión fijada: {json}"
    );

    let human = bin().arg("diagnostics").output().unwrap();
    assert!(human.status.success());
    assert!(String::from_utf8_lossy(&human.stdout).contains("## Durero — errores"));

    let invalid = bin().arg("diagnostics").arg("unexpected").output().unwrap();
    assert_eq!(invalid.status.code(), Some(2));
}

#[test]
fn reportes_json_v1_compilacion_check_y_pdfinfo() {
    let d = tmpdir("json-report");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();

    let compile = bin()
        .arg(&f)
        .arg("--format")
        .arg("json")
        .arg("--stats")
        .arg("--timings")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert_eq!(compile.status.code(), Some(0));
    let compile_json = String::from_utf8(compile.stdout).unwrap();
    assert_json_object(&compile_json);
    assert!(
        !compile_json.contains("oracle_values"),
        "campo opt-in: {compile_json}"
    );
    assert!(
        compile_json.contains("\"schema_version\":1"),
        "{compile_json}"
    );
    assert!(
        compile_json.contains("\"command\":\"compile\""),
        "{compile_json}"
    );
    assert!(
        compile_json.contains("\"stats\":{\"words\":"),
        "{compile_json}"
    );
    assert!(compile_json.contains("\"paragraphs\":1"), "{compile_json}");
    assert!(compile_json.contains("\"pages\":1"), "{compile_json}");
    assert!(
        compile_json.contains("\"timings_ms\":{") && compile_json.contains("\"total\":"),
        "{compile_json}"
    );
    for phase in ["parse", "synth", "verify", "html", "pdf", "total"] {
        assert!(
            compile_json.contains(&format!(r#""{phase}":"#)),
            "falta la fase {phase}: {compile_json}"
        );
    }
    assert!(
        compile_json.contains(r#""values":[{"name":"total","value":"1450.00","span":{"line":"#),
        "JSON debe incluir valores y sus spans: {compile_json}"
    );
    assert!(
        compile_json.contains(r#""contracts":[{"kind":"expression","number":0"#)
            && compile_json.contains(r#""column":1}"#),
        "JSON debe incluir contratos y ubicación: {compile_json}"
    );
    assert!(
        !compile_json.contains("[ok]"),
        "JSON stdout no mezcla salida humana"
    );

    let check = bin()
        .arg("check")
        .arg(&f)
        .arg("--format")
        .arg("json")
        .arg("--stats")
        .arg("--timings")
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(0));
    let check_json = String::from_utf8(check.stdout).unwrap();
    assert_json_object(&check_json);
    assert!(check_json.contains("\"command\":\"check\""), "{check_json}");
    assert!(check_json.contains("\"pages\":0"), "check no genera PDF");
    for phase in ["parse", "synth", "verify", "total"] {
        assert!(
            check_json.contains(&format!(r#""{phase}":"#)),
            "falta la fase {phase} en check: {check_json}"
        );
    }
    assert!(
        !check_json.contains(r#""pdf":"#),
        "check no ejecuta la capa PDF"
    );
    assert!(
        !check_json.contains(r#""html":"#),
        "check no ejecuta la capa HTML"
    );
    assert!(check_json.contains("\"values\":["), "{check_json}");
    assert!(check_json.contains("\"contracts\":["), "{check_json}");

    let type_file = d.join("type-contract.dur");
    std::fs::write(
        &type_file,
        "title Type\n\ncalc\ntype Money = Decimal<6, 2> where 0.00 .. 9999.99;\nconst amount : Money = 123.45;\nend\n\nAmount: {amount}.\n\nassert tipo: amount : Decimal<10,2>\nassert positivo: amount >= 0.00\n",
    )
    .unwrap();
    let type_report = bin()
        .arg(&type_file)
        .arg("--check")
        .arg("--format")
        .arg("json")
        .output()
        .unwrap();
    assert_eq!(type_report.status.code(), Some(0));
    let type_json = String::from_utf8(type_report.stdout).unwrap();
    assert_json_object(&type_json);
    assert!(type_json.contains(r#""kind":"type_shape""#), "{type_json}");
    assert!(
        type_json.contains(r#""actual_shape":"esc(s=2)""#),
        "{type_json}"
    );
    assert!(type_json.contains(r#""span":{"line":"#), "{type_json}");

    // El formato se admite antes del path o al final del comando.
    let pdfinfo = bin()
        .arg("pdfinfo")
        .arg("--format")
        .arg("json")
        .arg(d.join("doc.pdf"))
        .arg("--tounicode")
        .output()
        .unwrap();
    assert_eq!(pdfinfo.status.code(), Some(0));
    let pdf_json = String::from_utf8(pdfinfo.stdout).unwrap();
    assert_json_object(&pdf_json);
    for field in [
        "\"schema_version\":1",
        "\"command\":\"pdfinfo\"",
        "\"pdf_version\":\"1.4\"",
        "\"bytes\":",
        "\"pages\":1",
        "\"fonts\":[",
        "\"images\":",
        "\"content_streams\":{",
        "\"tounicode_maps\":[",
    ] {
        assert!(pdf_json.contains(field), "missing {field} in {pdf_json}");
    }
}

#[test]
fn codigos_de_salida_cli_tienen_clases_estables() {
    let missing_arg = bin().arg("check").output().unwrap();
    assert_eq!(missing_arg.status.code(), Some(2));

    let d = tmpdir("exit-codes");
    let bad = d.join("bad.dur");
    std::fs::write(&bad, "title T\n\nauthor\n").unwrap();
    let invalid_doc = bin().arg(&bad).arg("--check").output().unwrap();
    assert_eq!(invalid_doc.status.code(), Some(1));

    let invalid_flag = bin()
        .arg(&bad)
        .arg("--page-size")
        .arg("C4")
        .output()
        .unwrap();
    assert_eq!(invalid_flag.status.code(), Some(2));
    let invalid_format = bin()
        .arg(&bad)
        .arg("--format")
        .arg("yaml")
        .output()
        .unwrap();
    assert_eq!(invalid_format.status.code(), Some(2));
    let misplaced_format = bin()
        .arg("--format")
        .arg("json")
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(misplaced_format.status.code(), Some(2));
    let pdfinfo_usage = bin().arg("pdfinfo").output().unwrap();
    assert_eq!(pdfinfo_usage.status.code(), Some(2));
    let not_pdf = d.join("not.pdf");
    std::fs::write(&not_pdf, "not a PDF").unwrap();
    let pdfinfo_invalid = bin().arg("pdfinfo").arg(&not_pdf).output().unwrap();
    assert_eq!(pdfinfo_invalid.status.code(), Some(1));

    let missing_path = d.join("missing.dur");
    let missing_file = bin().arg(&missing_path).output().unwrap();
    assert_eq!(missing_file.status.code(), Some(3));
    let watch_missing = bin()
        .arg("watch")
        .arg(&missing_path)
        .arg("--times")
        .arg("1")
        .output()
        .unwrap();
    assert_eq!(watch_missing.status.code(), Some(3));

    let dirty_fmt = d.join("dirty.dur");
    std::fs::write(&dirty_fmt, "title   T  \n\n\n").unwrap();
    let fmt_check = bin()
        .arg("fmt")
        .arg(&dirty_fmt)
        .arg("--check")
        .output()
        .unwrap();
    assert_eq!(fmt_check.status.code(), Some(1));

    let good = d.join("good.dur");
    std::fs::write(&good, DOC_OK).unwrap();
    let not_dir = d.join("not-a-directory");
    std::fs::write(&not_dir, "file").unwrap();
    let output_error = bin()
        .arg(&good)
        .arg("--out")
        .arg(&not_dir)
        .output()
        .unwrap();
    assert_eq!(output_error.status.code(), Some(3));
}

#[test]
fn stats_y_timings_y_version() {
    let d = tmpdir("stats");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let out = bin()
        .arg(&f)
        .arg("--stats")
        .arg("--timings")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("[stats]") && s.contains("palabras"), "{s}");
    assert!(
        s.contains("[time] parse") && s.contains("[time] total"),
        "{s}"
    );
    let v = bin().arg("--version").output().unwrap();
    assert!(
        String::from_utf8_lossy(&v.stdout).contains(concat!("durero ", env!("CARGO_PKG_VERSION")))
    );
}

#[test]
fn aviso_w0100_de_palabra_mal_escrita_no_bloquea() {
    let d = tmpdir("warn");
    let f = d.join("doc.dur");
    std::fs::write(&f, "title T\n\nseccion Uno\n\nEl total es 5.\n").unwrap();
    let out = bin()
        .arg(&f)
        .arg("--check")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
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
    let info = bin()
        .arg("pdfinfo")
        .arg(d.join("doc.pdf"))
        .output()
        .unwrap();
    assert!(info.status.success());
    let s = String::from_utf8_lossy(&info.stdout);
    assert!(s.contains("páginas: 1"), "{s}");
    assert!(s.contains("Helvetica"), "{s}");
    assert!(s.contains("fuentes: 10"), "{s}");
}

#[test]
fn ttf_incrusta_subconjunto_con_tounicode() {
    const LIB: &str = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf";
    if !std::path::Path::new(LIB).exists() {
        eprintln!("(se salta: no está {})", LIB);
        return;
    }
    let d = tmpdir("ttf");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let out = bin()
        .arg(&f)
        .arg("--ttf")
        .arg(LIB)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let has = |needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);
    assert!(has(b"/Subtype /Type0"), "fuente compuesta Type 0 declarada");
    assert!(
        has(b"/Subtype /CIDFontType2"),
        "descendiente CIDFontType2 declarado"
    );
    assert!(has(b"/FontFile2 8 0 R"), "FontFile2 referenciado");
    assert!(has(b"/ToUnicode 9 0 R"), "ToUnicode referenciado");
    assert!(
        has(b"/Encoding /Identity-H"),
        "encoding Identity-H declarado"
    );
    assert!(has(b"/CIDToGIDMap 10 0 R"), "mapa CID a GID referenciado");
    assert!(
        has(b"+LiberationSans"),
        "nombre PostScript con prefijo de subset"
    );
    // el FontFile2 lleva un TTF real (magic 0x00010000) al descomprimirlo
    let head = b"<</Length1 ";
    let p = pdf
        .windows(head.len())
        .position(|w| w == head)
        .expect("dict del FontFile2");
    let rest = &pdf[p + head.len()..];
    let len1: usize =
        String::from_utf8_lossy(&rest[..rest.iter().position(|b| *b == b' ').unwrap()])
            .parse()
            .unwrap();
    // /Length del propio diccionario FontFile2 y el stream que le sigue
    let dlen: usize = {
        let lpos = rest.windows(8).position(|w| w == b"/Length ").unwrap();
        let tail = &rest[lpos + 8..];
        String::from_utf8_lossy(&tail[..tail.iter().position(|b| *b == b'>').unwrap()])
            .trim()
            .parse()
            .unwrap()
    };
    let sp = p + pdf[p..].windows(7).position(|w| w == b"stream\n").unwrap() + 7;
    let decoded =
        durero_pdf::zlib::decompress(&pdf[sp..sp + dlen]).map(|v| v[..len1.min(v.len())].to_vec());
    let decoded = decoded.expect("FontFile2 en Flate");
    assert_eq!(&decoded[..4], &[0, 1, 0, 0], "cabecera TTF 0x00010000");
    assert!(
        decoded.len() < 200_000,
        "el subconjunto pesa menos que la fuente entera: {}",
        decoded.len()
    );
    // sin --ttf no hay fuente incrustada (las 14 base, como antes)
    let d2 = tmpdir("ttf-sin");
    let f2 = d2.join("doc.dur");
    std::fs::write(&f2, DOC_OK).unwrap();
    let out2 = bin().arg(&f2).arg("--out").arg(&d2).output().unwrap();
    assert!(out2.status.success());
    let pdf2 = std::fs::read(d2.join("doc.pdf")).unwrap();
    assert!(
        !pdf2.windows(10).any(|w| w == b"/FontFile2"),
        "sin --ttf no se incrusta"
    );
}

#[test]
fn ttf_type0_mapea_y_conserva_texto_unicode_no_winansi() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
    if !font.exists() {
        return;
    }
    let d = tmpdir("ttf-type0-unicode");
    let source = d.join("doc.dur");
    let line = "Texto: á Ω Ж y Latin Extended Ā.";
    std::fs::write(&source, format!("title Unicode\n\n{line}\n")).unwrap();
    let out = bin()
        .arg(&source)
        .arg("--ttf")
        .arg(font)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    for expected in [
        b"/Subtype /Type0".as_slice(),
        b"/Encoding /Identity-H".as_slice(),
        b"/Subtype /CIDFontType2".as_slice(),
        b"/CIDToGIDMap 10 0 R".as_slice(),
    ] {
        assert!(pdf.windows(expected.len()).any(|window| window == expected));
    }
    let decoded = contenido(&pdf);
    for unicode in ["<00E1>", "<03A9>", "<0416>", "<0100>"] {
        assert!(decoded.contains(unicode), "falta mapeo Unicode {unicode}");
    }
    let mut actual_text = String::from("FEFF");
    for unit in line.encode_utf16() {
        actual_text.push_str(&format!("{unit:04X}"));
    }
    assert!(
        decoded.contains(&format!("/ActualText <{actual_text}>")),
        "ActualText UTF-16BE no preserva la secuencia: {decoded}"
    );
}

#[test]
fn durt_fallback_de_fuente_body_cubre_cjk_y_conserva_actualtext() {
    let cjk_font = font_fixture("IPAGothic.ttf");
    let primary_font = font_fixture("LiberationSans-Regular.ttf");
    assert!(
        cjk_font.exists() && primary_font.exists(),
        "faltan fixtures Latin/CJK"
    );
    let dir = tmpdir("durt-role-fallback-cjk");
    let fonts_dir = dir.join("fonts");
    std::fs::create_dir_all(&fonts_dir).unwrap();
    std::fs::copy(primary_font, fonts_dir.join("latin.ttf")).unwrap();
    std::fs::copy(cjk_font, fonts_dir.join("cjk.ttf")).unwrap();
    let source = dir.join("doc.dur");
    let template = dir.join("brand.durt");
    let output = dir.join("out");
    std::fs::write(&source, "title Script fallback\n\nLatin á and CJK 中.\n").unwrap();
    std::fs::write(
        &template,
        r#"durt_version = 1
font.body = "fonts/latin.ttf"
font.body.fallbacks = "fonts/cjk.ttf"
"#,
    )
    .unwrap();
    let result = bin()
        .arg(&source)
        .arg("--template-file")
        .arg(&template)
        .arg("--out")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output
        .join("fonts/durero-font-body-fallback-1.ttf")
        .exists());
    let html = std::fs::read_to_string(output.join("doc.html")).unwrap();
    assert!(html.contains("DureroBodyFallback1"));
    let pdf = std::fs::read(output.join("doc.pdf")).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    assert_eq!(raw.matches("/Subtype /Type0").count(), 2);
    let decoded = contenido(&pdf);
    assert!(decoded.contains("/ActualText <FEFF"));
    assert!(
        decoded.contains("4E2D"),
        "ActualText omitió el carácter CJK"
    );
}

#[test]
fn ttf_unicode_emite_d0903_si_falta_un_glifo_y_no_publica_pdf() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
    if !font.exists() {
        eprintln!("(se salta: no está {})", font.display());
        return;
    }
    let d = tmpdir("ttf-d0903");
    let source = d.join("doc.dur");
    std::fs::write(&source, "title Missing glyph\n\nTexto CJK: 中\n").unwrap();
    let out = bin()
        .arg(&source)
        .arg("--ttf")
        .arg(font)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "un glifo ausente debe bloquear emisión"
    );
    assert!(
        stderr.contains("D0903") && stderr.contains("U+4E2D"),
        "{stderr}"
    );
    assert!(
        stderr.contains("doc.dur:3:1"),
        "diagnóstico localizado: {stderr}"
    );
    assert!(!d.join("doc.pdf").exists(), "no debe quedar PDF parcial");
}

#[test]
fn unicode_sin_fuente_ttf_no_reemplaza_por_interrogacion() {
    let d = tmpdir("unicode-sin-ttf");
    let source = d.join("doc.dur");
    std::fs::write(&source, "title Unicode\n\nGreek: Ω\n").unwrap();
    let out = bin().arg(&source).arg("--out").arg(&d).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "sin fuente Unicode debe fallar");
    assert!(
        stderr.contains("D0903") && stderr.contains("U+03A9"),
        "{stderr}"
    );
    assert!(
        stderr.contains("doc.dur:3:1"),
        "diagnóstico localizado: {stderr}"
    );
    assert!(!d.join("doc.pdf").exists(), "no debe quedar PDF parcial");
}

#[test]
fn ttf_unicode_emite_d0902_para_marcas_no_posicionadas() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
    if !font.exists() {
        return;
    }
    let d = tmpdir("ttf-d0902");
    let source = d.join("doc.dur");
    std::fs::write(&source, "title Mark positioning\n\nTexto: a\u{301}\n").unwrap();
    let out = bin()
        .arg(&source)
        .arg("--ttf")
        .arg(font)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "shaping fuera de alcance debe bloquear emisión"
    );
    assert!(
        stderr.contains("D0902") && stderr.contains("shaping"),
        "{stderr}"
    );
    assert!(
        stderr.contains("doc.dur:3:1"),
        "diagnóstico localizado: {stderr}"
    );
    assert!(!d.join("doc.pdf").exists(), "no debe quedar PDF parcial");
}

#[test]
fn pdf_base_declara_tounicode_winansi_y_symbol() {
    let d = tmpdir("tounicode");
    let f = d.join("doc.dur");
    // texto con los signos que antes se copiaban mal: raya, comillas, euro, griega
    std::fs::write(
        &f,
        "title T\n\nsection Uno\n\nEl rango —de 2026— cuesta 12 € y mide «poco».\n",
    )
    .unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    // Las nueve fuentes editoriales y Courier para bloques literales referencian ToUnicode.
    let text = String::from_utf8_lossy(&pdf);
    assert_eq!(
        text.matches("/ToUnicode ").count(),
        10,
        "cada recurso base con su ToUnicode"
    );
    assert!(text.contains("/Type /CMap /CMapName /Durero-WinAnsi-UCS"));
    assert!(text.contains("/Type /CMap /CMapName /Durero-Symbol-UCS"));
    // pdfinfo --tounicode lista los dos mapas con los pares esperados
    let info = bin()
        .arg("pdfinfo")
        .arg(d.join("doc.pdf"))
        .arg("--tounicode")
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&info.stdout);
    assert!(s.contains("Durero-WinAnsi-UCS (218 pares)"), "{s}");
    assert!(
        s.contains("97→U+2014") && s.contains("80→U+20AC") && s.contains("AB→U+00AB"),
        "{s}"
    );
    assert!(s.contains("Durero-Symbol-UCS (46 pares)"), "{s}");
    // sin --tounicode no se lista
    let info2 = bin()
        .arg("pdfinfo")
        .arg(d.join("doc.pdf"))
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&info2.stdout).contains("tounicode:"));
}

#[test]
fn contenido_semantico_se_conserva_en_html_pdf_y_epub() {
    let d = tmpdir("semantic-content");
    let f = d.join("semantic.dur");
    let source = "title Semantic proof\n\nsection Result\nlabel result\n\nThis semantic sentence must be present in every emitted format.\n\nSee {ref:result}.\n";
    std::fs::write(&f, source).unwrap();

    let pdf_html = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(pdf_html.status.success(), "{:?}", pdf_html.stderr);
    let html = std::fs::read_to_string(d.join("semantic.html")).unwrap();
    assert!(html.contains("This semantic sentence must be present"));
    assert!(
        html.contains("href=\"#result\""),
        "reference is resolved in HTML"
    );
    let pdf = std::fs::read(d.join("semantic.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    let pdf_text = contenido(&pdf);
    // PDF strings are split into TJ kerning runs; check representative text
    // fragments rather than relying on one contiguous byte sequence.
    assert!(pdf_text.contains("(semant)") && pdf_text.contains("(ic)"));

    let epub_out = bin()
        .arg(&f)
        .arg("--epub")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(epub_out.status.success(), "{:?}", epub_out.stderr);
    let epub = std::fs::read(d.join("semantic-proof.epub")).unwrap();
    assert!(epub.windows(4).any(|w| w == b"PK\x03\x04"));
    assert!(epub
        .windows(b"This semantic sentence must be present".len())
        .any(|w| w == b"This semantic sentence must be present"));
    assert!(epub
        .windows(b"href=\"#result\"".len())
        .any(|w| w == b"href=\"#result\""));
}

#[test]
fn quote_y_note_tienen_render_semantico_y_estilo_en_pdf_html_epub() {
    let d = tmpdir("semantic-blocks");
    let f = d.join("blocks.dur");
    std::fs::write(
        &f,
        "title Bloques\n\nsection Contenido\n\nquote\nUna cita distinguible y multilínea.\nend\n\nnote Atención\nAviso editorial importante.\nend\n",
    )
    .unwrap();

    let output = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = std::fs::read_to_string(d.join("blocks.html")).unwrap();
    assert!(html.contains("<blockquote class=\"quote\">"));
    assert!(html.contains("<aside class=\"note\" role=\"note\">"));
    assert!(html.contains("blockquote.quote { border-left"));
    assert!(html.contains("aside.note { display: block; border-left"));
    assert!(html
        .contains("aside.note > strong { display: block; margin-bottom: .35rem; color: inherit;"));

    let pdf = std::fs::read(d.join("blocks.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    let pdf_text = contenido(&pdf);
    assert!(
        pdf_text.contains("[(U) 7(na)]") && pdf_text.contains("[(cit) 11(a)]"),
        "{pdf_text}"
    );
    assert!(
        pdf_text.contains("(viso)") && pdf_text.contains("[(edit) 12(or)"),
        "{pdf_text}"
    );

    let style = d.join("quote-style.durt");
    std::fs::write(
        &style,
        "durt_version = 2\nextends = \"article\"\npalette.accent = \"#E85D3F\"\nstyle.quote.color = \"#237A78\"\nstyle.quote.size_pt = 13\nstyle.quote.leading_ratio = 1.38\nstyle.note.color = \"#223344\"\nstyle.code.color = \"#223344\"\nstyle.footnote.color = \"#556677\"\n",
    )
    .unwrap();
    let styled_output = d.join("styled");
    let styled = bin()
        .arg(&f)
        .arg("--template-file")
        .arg(&style)
        .arg("--out")
        .arg(&styled_output)
        .output()
        .unwrap();
    assert!(
        styled.status.success(),
        "{}",
        String::from_utf8_lossy(&styled.stderr)
    );
    let styled_html = std::fs::read_to_string(styled_output.join("blocks.html")).unwrap();
    assert!(styled_html.contains("blockquote.quote { border: 0; border-top: 0.70pt solid #e85d3f;"));
    assert!(styled_html.contains(
        "body.template-article .theorem, body.template-article .note, body.template-article aside.note {"
    ));
    assert!(styled_html.contains(
        "body.template-article pre, body.template-article code, body.template-article .v {"
    ));
    assert!(styled_html.contains(
        "body.template-article .footnotes, body.template-article .footnotes a.fnback { color: #556677;}"
    ));
    assert!(styled_html.contains("body.template-article .toc a { color: inherit; }"));
    assert!(styled_html
        .contains("body.template-article .toc-title { color: inherit; font-weight: 700; }"));
    let styled_pdf = std::fs::read(styled_output.join("blocks.pdf")).unwrap();
    let styled_pdf_content = contenido(&styled_pdf);
    assert!(
        styled_pdf_content.contains("0.137 0.478 0.471 rg"),
        "{styled_pdf_content}"
    );
    assert!(
        styled_pdf_content.contains("13.00 Tf"),
        "{styled_pdf_content}"
    );

    let epub_output = bin()
        .arg(&f)
        .arg("--epub")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        epub_output.status.success(),
        "{}",
        String::from_utf8_lossy(&epub_output.stderr)
    );
    let epub = std::fs::read(d.join("bloques.epub")).unwrap();
    assert!(epub
        .windows(b"<blockquote class=\"quote\">".len())
        .any(|w| w == b"<blockquote class=\"quote\">"));
    assert!(epub
        .windows(b"<aside class=\"note\" role=\"note\">".len())
        .any(|w| w == b"<aside class=\"note\" role=\"note\">"));
}

#[test]
fn code_block_es_literal_monospace_escapado_y_sin_ejecucion() {
    let d = tmpdir("semantic-code");
    let f = d.join("code.dur");
    let source = "title Código literal\n\nsection Muestra\n\ncode rust\n  let x = \"<script>alert(1)</script>\";\n  println!(\"{x}\");\nend\n";
    std::fs::write(&f, source).unwrap();

    let output = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = std::fs::read_to_string(d.join("code.html")).unwrap();
    assert!(html.contains("<pre><code class=\"language-rust\">"));
    assert!(html.contains("  let x = \"&lt;script&gt;alert(1)&lt;/script&gt;\";"));
    assert!(html.contains("white-space: pre-wrap"));
    assert!(!html.contains("<script>alert(1)</script>"));

    let pdf = std::fs::read(d.join("code.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(pdf
        .windows(b"/BaseFont /Courier".len())
        .any(|w| w == b"/BaseFont /Courier"));
    assert!(pdf
        .windows(b"/F14 12 0 R".len())
        .any(|w| w == b"/F14 12 0 R"));
    let pdf_text = contenido(&pdf);
    assert!(
        pdf_text.contains("let x =") && pdf_text.contains("/F14 9.90 Tf"),
        "{pdf_text}"
    );

    let explicit_dir = d.join("explicit-ttf");
    let explicit = bin()
        .arg(&f)
        .arg("--ttf")
        .arg(font_fixture("LiberationSans-Regular.ttf"))
        .arg("--out")
        .arg(&explicit_dir)
        .output()
        .unwrap();
    assert!(
        explicit.status.success(),
        "{}",
        String::from_utf8_lossy(&explicit.stderr)
    );
    let explicit_pdf = std::fs::read(explicit_dir.join("code.pdf")).unwrap();
    assert!(explicit_pdf
        .windows(b"/BaseFont /Courier".len())
        .any(|w| w == b"/BaseFont /Courier"));
    assert!(explicit_pdf
        .windows(b"/F14 5 0 R".len())
        .any(|w| w == b"/F14 5 0 R"));
    assert!(explicit_pdf
        .windows(b"/ToUnicode 4 0 R".len())
        .any(|w| w == b"/ToUnicode 4 0 R"));

    let epub_output = bin()
        .arg(&f)
        .arg("--epub")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        epub_output.status.success(),
        "{}",
        String::from_utf8_lossy(&epub_output.stderr)
    );
    let epub = std::fs::read(d.join("c-digo-literal.epub")).unwrap();
    assert!(epub
        .windows(b"<pre><code class=\"language-rust\">".len())
        .any(|w| w == b"<pre><code class=\"language-rust\">"));
    assert!(epub
        .windows(b"&lt;script&gt;".len())
        .any(|w| w == b"&lt;script&gt;"));
}

#[test]
fn epub_tres_archivos_minimos() {
    let d = tmpdir("epub");
    let f = d.join("libro.dur");
    std::fs::write(
        &f,
        "title Libro de prueba\nauthor Ana Prueba\ndate 2026-12-15\ntemplate book\n\nsection Primera\n\nTexto uno.\n\nsection Segunda\n\nTexto dos.\n",
    )
    .unwrap();
    let out = bin()
        .arg(&f)
        .arg("--epub")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("EPUB emitido"),
        "{:?}",
        out.stdout
    );
    let ep = d.join("libro-de-prueba.epub");
    assert!(ep.exists(), "el EPUB se llama por el título");
    let z = std::fs::read(&ep).unwrap();
    assert_eq!(&z[..4], &[0x50, 0x4b, 0x03, 0x04], "es un ZIP");
    // mimetype: primera entrada, método 0 (stored), 30 bytes de cabecera
    assert_eq!(z[8], 0, "método stored en mimetype");
    assert_eq!(&z[30..38], b"mimetype");
    assert_eq!(&z[38..58], b"application/epub+zip");
    // sin compresión: la entrada ocupa exactamente lo que declara
    // (cabecera local: 18..22 = tamaño comprimido)
    let n = u32::from_le_bytes([z[18], z[19], z[20], z[21]]) as usize;
    assert_eq!(n, 20, "mimetype mide 20 bytes");
    // los tres archivos mínimos están dentro
    let has = |needle: &[u8]| z.windows(needle.len()).any(|w| w == needle);
    assert!(has(b"META-INF/container.xml"), "container.xml");
    assert!(has(b"OEBPS/content.opf"), "content.opf");
    assert!(has(b"OEBPS/nav.xhtml"), "nav.xhtml");
    assert!(has(b"<dc:title>Libro de prueba</dc:title>"));
    assert!(has(b"<dc:creator>Ana Prueba</dc:creator>"));
    assert!(has(b"application/oebps-package+xml"));
    assert!(
        has(b"OEBPS/text/sec1.xhtml") && has(b"OEBPS/text/sec2.xhtml"),
        "un XHTML por sección"
    );
    // el ZIP declara sus entradas en el EOCD y cierra bien
    assert_eq!(&z[z.len() - 22..z.len() - 18], &[0x50, 0x4b, 0x05, 0x06]);
    let count = u16::from_le_bytes([z[z.len() - 12], z[z.len() - 11]]);
    assert!(
        count as usize >= 7,
        "mimetype + container + opf + nav + title + sec1 + sec2 (y lo que añada OUT-06b): {}",
        count
    );
    // determinista: dos emisiones dan los mismos bytes
    let d2 = tmpdir("epub2");
    let f2 = d2.join("libro.dur");
    std::fs::copy(&f, &f2).unwrap();
    let out2 = bin()
        .arg(&f2)
        .arg("--epub")
        .arg("--out")
        .arg(&d2)
        .output()
        .unwrap();
    assert!(out2.status.success());
    let z2 = std::fs::read(d2.join("libro-de-prueba.epub")).unwrap();
    assert_eq!(z, z2, "EPUB determinista byte a byte");
}

#[test]
fn epub_incluye_figuras() {
    let d = tmpdir("epubfig");
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let png = root.join("examples/figs/suite-results.png");
    assert!(png.exists(), "falta {}", png.display());
    std::fs::create_dir_all(d.join("figs")).unwrap();
    std::fs::copy(&png, d.join("figs/suite.png")).unwrap();
    let f = d.join("libro.dur");
    std::fs::write(
        &f,
        "title Libro con figuras\ndate 2026-12-15\ntemplate book\n\nsection Primera\nlabel p1\n\nTexto.\n\nsubsection Detalle\n\nMás texto.\n\nfigure\ncaption Una figura\nsource figs/suite.png\nalt Una gráfica\nwidth 0.8\nend\n\nsection Segunda\n\nCierre.\n",
    )
    .unwrap();
    let out = bin()
        .arg(&f)
        .arg("--epub")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let z = std::fs::read(d.join("libro-con-figuras.epub")).unwrap();
    let has = |needle: &[u8]| z.windows(needle.len()).any(|w| w == needle);
    // la imagen viaja dentro en OEBPS/images y el XHTML la referencia
    assert!(has(b"OEBPS/images/suite.png"), "imagen empaquetada");
    assert!(has(b"src=\"images/suite.png\""), "el XHTML la referencia");
    assert!(
        has(b"<item id=\"img1\" href=\"images/suite.png\" media-type=\"image/png\"/>"),
        "está en el manifiesto"
    );
    // CSS de la plantilla y hoja enlazada
    assert!(has(b"OEBPS/style.css"), "style.css empaquetado");
    assert!(has(
        b"<item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>"
    ));
    assert!(has(
        b"<link rel=\"stylesheet\" type=\"text/css\" href=\"../style.css\"/>"
    ));
    // nav con el índice real: la subsección apunta a su capítulo y ancla
    assert!(
        has(b"<a href=\"text/sec1.xhtml#sec1\">1 Primera</a>"),
        "entrada de sección"
    );
    assert!(
        has(b"<a href=\"text/sec1.xhtml#sec-1-1\">1.1 Detalle</a>"),
        "entrada de subsección"
    );
    assert!(has(b"<a href=\"text/sec2.xhtml#sec2\">2 Segunda</a>"));
    // el ZIP sigue siendo válido y mimetype sigue primero y sin comprimir
    assert_eq!(&z[30..38], b"mimetype");
    assert_eq!(z[8], 0);
    assert_eq!(&z[z.len() - 22..z.len() - 18], &[0x50, 0x4b, 0x05, 0x06]);
}

#[test]
fn subcomando_check_verifica_sin_emitir() {
    let d = tmpdir("subcheck");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let out = bin()
        .arg("check")
        .arg(&f)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("comprobado") && s.contains("--check"), "{s}");
    assert!(
        !d.join("doc.pdf").exists() && !d.join("doc.html").exists(),
        "check no emite artefactos"
    );
    // con error de sintaxis: sale 1 y no emite
    let bad = d.join("malo.dur");
    std::fs::write(&bad, "title T\n\ncalc\n1 +\nend\n").unwrap();
    let out2 = bin()
        .arg("check")
        .arg(&bad)
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(!out2.status.success(), "un documento roto debe fallar");
    let e = String::from_utf8_lossy(&out2.stderr);
    assert!(e.contains("D0900") || e.contains("error"), "{e}");
    assert!(!d.join("malo.pdf").exists());
    // sin archivo: error de uso
    let out3 = bin().arg("check").output().unwrap();
    assert!(!out3.status.success());
    assert!(String::from_utf8_lossy(&out3.stderr).contains("uso: durero check"));
}

#[test]
fn fmt_normaliza_y_es_idempotente() {
    let d = tmpdir("fmt");
    let f = d.join("doc.dur");
    let messy = "title   Un título  \n\n\n\nsection   Uno  \n\n\nTexto con   espacios.   \n\n\n";
    std::fs::write(&f, messy).unwrap();
    // --check: sale 1 si cambiaría
    let c1 = bin().arg("fmt").arg(&f).arg("--check").output().unwrap();
    assert!(
        !c1.status.success(),
        "--check debe fallar en un documento sin formatear"
    );
    assert!(String::from_utf8_lossy(&c1.stderr).contains("no está formateado"));
    // fmt: normaliza y sale 0
    let out = bin().arg("fmt").arg(&f).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("formateado"));
    let a = std::fs::read_to_string(&f).unwrap();
    assert_eq!(
        a,
        "title Un título\n\nsection Uno\n\nTexto con   espacios.\n"
    );
    // idempotente: segundo fmt no cambia nada y --check sale 0
    let out2 = bin().arg("fmt").arg(&f).output().unwrap();
    assert!(out2.status.success());
    assert!(String::from_utf8_lossy(&out2.stdout).contains("(0 línea(s))"));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), a);
    let c2 = bin().arg("fmt").arg(&f).arg("--check").output().unwrap();
    assert!(c2.status.success());
    // lo formateado sigue compilando
    let chk = bin().arg("check").arg(&f).output().unwrap();
    assert!(
        chk.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&chk.stderr)
    );
    // sin archivo: error de uso
    let noarg = bin().arg("fmt").output().unwrap();
    assert!(!noarg.status.success());
    assert!(String::from_utf8_lossy(&noarg.stderr).contains("uso: durero fmt"));
}

#[test]
fn watch_recompila_al_cambiar() {
    use std::time::{Duration, Instant};
    let d = tmpdir("watch");
    let f = d.join("doc.dur");
    std::fs::write(&f, DOC_OK).unwrap();
    let mut child = bin()
        .arg("watch")
        .arg(&f)
        .arg("--interval")
        .arg("60")
        .arg("--times")
        .arg("2")
        .arg("--out")
        .arg(&d)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(350));
    std::fs::write(&f, format!("{}\n", DOC_OK)).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    std::fs::write(&f, format!("{}\n\n", DOC_OK)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("watch no terminó tras 2 compilaciones");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "watch sale 0 con --times cumplido");
    let mut out = String::new();
    use std::io::Read;
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    assert!(out.contains("[watch] vigilando"), "{out}");
    assert_eq!(out.matches("[watch] recompilado").count(), 2, "{out}");
    assert!(
        out.contains("PDF emitido"),
        "cada vuelta compone el PDF: {out}"
    );
    assert!(d.join("doc.pdf").exists());
}

#[test]
fn init_crea_un_documento_que_compila() {
    let d = tmpdir("init");
    let proj = d.join("nuevo");
    let out = bin().arg("init").arg(&proj).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(proj.join("main.dur").exists(), "crea main.dur");
    assert!(proj.join("README.md").exists(), "crea README.md");
    // el documento de partida compila
    let chk = bin()
        .arg("check")
        .arg(proj.join("main.dur"))
        .output()
        .unwrap();
    assert!(
        chk.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&chk.stderr)
    );
    // no sobrescribe si ya existe
    let again = bin().arg("init").arg(&proj).output().unwrap();
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("ya existe"));
}

fn lsp_msg(body: &str) -> String {
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body)
}

#[test]
fn lsp_completion_devuelve_palabras_clave() {
    use std::io::{Read, Write};
    let mut child = bin()
        .arg("lsp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    {
        let mut si = child.stdin.take().unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{}}}"#).as_bytes()).unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#).as_bytes())
            .unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///x.dur"},"position":{"line":0,"character":0}}}"#).as_bytes()).unwrap();
        si.write_all(
            lsp_msg(r#"{"jsonrpc":"2.0","id":3,"method":"shutdown","params":null}"#).as_bytes(),
        )
        .unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","method":"exit","params":null}"#).as_bytes())
            .unwrap();
    }
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let status = child.wait().unwrap();
    assert!(status.success(), "el servidor sale 0 con exit");
    assert!(out.contains("Content-Length:"), "responde en formato LSP");
    assert!(
        out.contains("\"id\":1") && out.contains("completionProvider"),
        "{out}"
    );
    assert!(
        out.contains("\"id\":2")
            && out.contains("\"label\":\"section\"")
            && out.contains("\"label\":\"label\"")
            && out.contains("\"label\":\"quote\"")
            && out.contains("\"label\":\"note\"")
            && out.contains("\"label\":\"code\""),
        "{out}"
    );
    assert!(
        out.contains("\"id\":3") && out.contains("\"result\":null"),
        "shutdown responde null"
    );
}

#[test]
fn lsp_diagnostico_en_linea() {
    use std::io::{Read, Write};
    let mut child = bin()
        .arg("lsp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    {
        let mut si = child.stdin.take().unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{}}}"#).as_bytes()).unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///malo.dur","languageId":"durero","version":1,"text":"title T\n\nauthor\n"}}}"#).as_bytes()).unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","method":"exit","params":null}"#).as_bytes())
            .unwrap();
    }
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let _ = child.wait();
    assert!(out.contains("textDocument/publishDiagnostics"), "{out}");
    assert!(out.contains("\"uri\":\"file:///malo.dur\""), "{out}");
    assert!(out.contains("\"severity\":1"), "{out}");
    assert!(
        out.contains("\"line\":2"),
        "el error de `author` está en la línea 3 (0-based 2): {out}"
    );
    assert!(out.contains("\"code\":\"D0900\""), "{out}");
}

#[test]
fn lsp_definicion_de_etiqueta() {
    use std::io::{Read, Write};
    let mut child = bin()
        .arg("lsp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    {
        let mut si = child.stdin.take().unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{}}}"#).as_bytes()).unwrap();
        let open = r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///d.dur","languageId":"durero","version":1,"text":"title T\n\nsection Uno\nlabel sec:uno\n\nVer {ref:sec:uno} aquí.\n"}}}"#;
        si.write_all(lsp_msg(open).as_bytes()).unwrap();
        let def = r#"{"jsonrpc":"2.0","id":9,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///d.dur"},"position":{"line":5,"character":8}}}"#;
        si.write_all(lsp_msg(def).as_bytes()).unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","method":"exit","params":null}"#).as_bytes())
            .unwrap();
    }
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let _ = child.wait();
    assert!(out.contains("\"id\":9"), "{out}");
    // el resultado de definition es la línea del label (0-based 3)
    let i = out.find("\"id\":9").unwrap();
    let seg = &out[i..];
    assert!(
        seg.contains("\"line\":3"),
        "definition debe ir a la línea del label: {seg}"
    );
    assert!(seg.contains("file:///d.dur"), "{seg}");
}

#[test]
fn lsp_formato_al_guardar() {
    use std::io::{Read, Write};
    let mut child = bin()
        .arg("lsp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    {
        let mut si = child.stdin.take().unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{}}}"#).as_bytes()).unwrap();
        let open = r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///f.dur","languageId":"durero","version":1,"text":"title   T  \n\n\n\nsection  Uno \n"}}}"#;
        si.write_all(lsp_msg(open).as_bytes()).unwrap();
        let fmt = r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///f.dur"},"options":{"tabSize":4,"insertSpaces":true}}}"#;
        si.write_all(lsp_msg(fmt).as_bytes()).unwrap();
        si.write_all(lsp_msg(r#"{"jsonrpc":"2.0","method":"exit","params":null}"#).as_bytes())
            .unwrap();
    }
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let _ = child.wait();
    let i = out.find("\"id\":4").expect("respuesta de formatting");
    let seg = &out[i..];
    assert!(seg.contains("\"newText\":"), "{seg}");
    // el newText es el texto de `durero fmt`: title T\n\nsection Uno\n (escapado en JSON)
    assert!(seg.contains("title T\\n\\nsection Uno\\n"), "{seg}");
    assert!(seg.contains("\"line\":0,\"character\":0"), "{seg}");
}

#[test]
fn pre_commit_falla_si_no_formateado() {
    let d = tmpdir("precommit");
    // mini repo git con el hook copiado
    let git = |args: &[&str]| {
        let st = std::process::Command::new("git")
            .current_dir(&d)
            .args(args)
            .output()
            .unwrap();
        assert!(
            st.status.success(),
            "git {:?}: {}",
            args,
            String::from_utf8_lossy(&st.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@t"]);
    git(&["config", "user.name", "t"]);
    let hook = d.join("pre-commit");
    std::fs::copy(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/hooks/pre-commit"),
        &hook,
    )
    .unwrap();
    let f = d.join("doc.dur");
    // sin formatear: el hook falla
    std::fs::write(&f, "title   T  \n\n\n\nHola.\n").unwrap();
    git(&["add", "doc.dur"]);
    let out = std::process::Command::new("sh")
        .arg(&hook)
        .current_dir(&d)
        .env("DURERO_BIN", env!("CARGO_BIN_EXE_durero"))
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "el hook debe fallar con un .dur sin formatear"
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("no está formateado"));
    // formateado: el hook pasa
    let _ = bin().arg("fmt").arg(&f).output().unwrap();
    git(&["add", "doc.dur"]);
    let out2 = std::process::Command::new("sh")
        .arg(&hook)
        .current_dir(&d)
        .env("DURERO_BIN", env!("CARGO_BIN_EXE_durero"))
        .output()
        .unwrap();
    assert!(
        out2.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    // .dur que no verifica (autor sin texto): el hook falla aunque esté formateado
    std::fs::write(&f, "title T\n\nauthor\n").unwrap();
    git(&["add", "doc.dur"]);
    let out3 = std::process::Command::new("sh")
        .arg(&hook)
        .current_dir(&d)
        .env("DURERO_BIN", env!("CARGO_BIN_EXE_durero"))
        .output()
        .unwrap();
    assert!(
        !out3.status.success(),
        "un .dur que no verifica debe fallar el hook"
    );
    assert!(String::from_utf8_lossy(&out3.stderr).contains("no verifica"));
}

#[test]
fn template_slides_emite_pdf_16_9_y_una_pagina_por_seccion() {
    let d = tmpdir("slides");
    let f = d.join("presentacion.dur");
    let src = "title Presentación\nauthor Equipo\ntemplate slides\n\nsection Contexto\n\nPrimera diapositiva con texto grande.\n\nsection Resultados\n\nSegunda diapositiva con texto grande.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("presentacion.html")).unwrap();
    assert!(html.contains("class=\"template-slides theme-light\""));
    assert!(
        html.contains("13.333in 7.5in"),
        "HTML fija página panorámica 16:9"
    );
    assert!(
        html.contains("page-break-before: always"),
        "las secciones empiezan diapositiva"
    );
    let pdf = std::fs::read(d.join("presentacion.pdf")).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    assert!(
        raw.contains("/MediaBox [0 0 960.00 540.00]"),
        "MediaBox PDF 16:9: {}",
        raw.matches("/Type /Page ").count()
    );
    assert!(
        raw.matches("/Type /Page ").count() >= 2,
        "cada sección debe iniciar otra página"
    );
}

#[test]
fn poster_tamanos_a0_a1() {
    let d = tmpdir("poster");
    for (template, class, media, page_css) in [
        (
            "poster",
            "template-poster-a0",
            "/MediaBox [0 0 2383.94 3370.39]",
            "841mm 1189mm",
        ),
        (
            "poster-a0",
            "template-poster-a0",
            "/MediaBox [0 0 2383.94 3370.39]",
            "841mm 1189mm",
        ),
        (
            "poster-a1",
            "template-poster-a1",
            "/MediaBox [0 0 1683.78 2383.94]",
            "594mm 841mm",
        ),
    ] {
        let f = d.join(format!("{}.dur", template));
        let src = format!(
            "title Póster\ntemplate {}\n\nsection Introducción\n\nResultado verificado.\n",
            template
        );
        std::fs::write(&f, src).unwrap();
        let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
        assert!(
            out.status.success(),
            "{}: {}",
            template,
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(d.join(format!("{}.html", template))).unwrap();
        assert!(html.contains(&format!("class=\"{} theme-light\"", class)));
        assert!(html.contains(page_css), "@page correcto para {}", template);
        let pdf = std::fs::read(d.join(format!("{}.pdf", template))).unwrap();
        let pdf = String::from_utf8_lossy(&pdf);
        assert!(pdf.contains(media), "MediaBox esperado para {}", template);
    }
}

#[test]
fn letter_y_memo_renderizan() {
    let d = tmpdir("letter-memo");
    for (template, accent, font_marker) in [
        ("letter", "template-letter", "Georgia"),
        ("memo", "template-memo", "Arial"),
    ] {
        let f = d.join(format!("{}.dur", template));
        let src = format!("title Comunicación\nauthor Equipo Durero\ntemplate {}\n\nsection Asunto\n\nTexto de la comunicación verificada.\n", template);
        std::fs::write(&f, src).unwrap();
        let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
        assert!(
            out.status.success(),
            "{}: {}",
            template,
            String::from_utf8_lossy(&out.stderr)
        );
        let html = std::fs::read_to_string(d.join(format!("{}.html", template))).unwrap();
        assert!(html.contains(&format!("class=\"{} theme-light\"", accent)));
        assert!(html.contains("@page { size: A4;"));
        assert!(html.contains(font_marker));
        assert!(html.contains("Texto de la comunicación verificada."));
        let pdf = std::fs::read(d.join(format!("{}.pdf", template))).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(String::from_utf8_lossy(&pdf).contains("/MediaBox [0 0 595.28 841.89]"));
    }
}

#[test]
fn theme_dark_cambia_paleta_sin_cambiar_valores_verificados() {
    let d = tmpdir("theme");
    let f = d.join("doc.dur");
    let src = DOC_OK.replace("title Presupuesto", "title Presupuesto\ntemplate article");
    std::fs::write(&f, src).unwrap();
    let light = bin()
        .arg(&f)
        .arg("--out")
        .arg(&d)
        .arg("--theme")
        .arg("light")
        .output()
        .unwrap();
    assert!(
        light.status.success(),
        "{}",
        String::from_utf8_lossy(&light.stderr)
    );
    let light_html = std::fs::read(d.join("doc.html")).unwrap();
    let light_pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let dark = bin()
        .arg(&f)
        .arg("--out")
        .arg(&d)
        .arg("--theme")
        .arg("dark")
        .output()
        .unwrap();
    assert!(
        dark.status.success(),
        "{}",
        String::from_utf8_lossy(&dark.stderr)
    );
    let dark_html = std::fs::read(d.join("doc.html")).unwrap();
    let dark_pdf = std::fs::read(d.join("doc.pdf")).unwrap();
    let lh = String::from_utf8_lossy(&light_html);
    let dh = String::from_utf8_lossy(&dark_html);
    assert!(lh.contains("theme-light") && dh.contains("theme-dark"));
    assert!(dh.contains("#0e1520") && dh.contains("#8fc1ff"));
    assert!(
        lh.contains("1450.00") && dh.contains("1450.00"),
        "se conserva el valor calculado y renderizado"
    );
    assert_ne!(
        light_pdf, dark_pdf,
        "la paleta/fondo del PDF también cambia"
    );
    let invalid = bin().arg(&f).arg("--theme").arg("neon").output().unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("tema desconocido"));
}

#[test]
fn page_size_a5_b5_y_a4_default() {
    let d = tmpdir("page-size");
    let f = d.join("medida.dur");
    std::fs::write(&f, "title Tamaño\n\nPágina de prueba.\n").unwrap();
    let cases: &[(&[&str], &str, &str)] = &[
        (&[], "/MediaBox [0 0 595.28 841.89]", "A4"),
        (
            &["--page-size", "A5"],
            "/MediaBox [0 0 419.53 595.28]",
            "A5",
        ),
        (
            &["--page-size", "B5"],
            "/MediaBox [0 0 499.84 708.66]",
            "B5",
        ),
    ];
    for (args, media, css_size) in cases {
        let mut cmd = bin();
        cmd.arg(&f).arg("--out").arg(&d).args(*args);
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}: {}",
            css_size,
            String::from_utf8_lossy(&out.stderr)
        );
        let pdf = std::fs::read(d.join("medida.pdf")).unwrap();
        assert!(
            String::from_utf8_lossy(&pdf).contains(media),
            "MediaBox {}",
            css_size
        );
        if *css_size != "A4" {
            let html = std::fs::read_to_string(d.join("medida.html")).unwrap();
            assert!(html.contains(&format!("@page {{ size: {}; }}", css_size)));
        }
    }
    let bad = bin()
        .arg(&f)
        .arg("--page-size")
        .arg("Letter")
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("tamaño de página desconocido"));
}

#[test]
fn margin_cli_aplica_y_rechaza() {
    let d = tmpdir("margin");
    let f = d.join("margen.dur");
    std::fs::write(&f, "title Márgenes\n\nContenido de prueba del margen.\n").unwrap();
    let default = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(default.status.success());
    let pdf_default = std::fs::read(d.join("margen.pdf")).unwrap();
    let html_default = std::fs::read_to_string(d.join("margen.html")).unwrap();
    let custom = bin()
        .arg(&f)
        .arg("--out")
        .arg(&d)
        .arg("--margin")
        .arg("48")
        .output()
        .unwrap();
    assert!(
        custom.status.success(),
        "{}",
        String::from_utf8_lossy(&custom.stderr)
    );
    let pdf_custom = std::fs::read(d.join("margen.pdf")).unwrap();
    let html_custom = std::fs::read_to_string(d.join("margen.html")).unwrap();
    assert!(html_custom.contains("@page { margin: 48.00pt; }"));
    assert!(
        !html_default.contains("@page { margin:"),
        "el margen por defecto se conserva"
    );
    assert!(String::from_utf8_lossy(&pdf_custom).contains("/MediaBox [0 0 595.28 841.89]"));
    assert_ne!(
        pdf_default, pdf_custom,
        "el margen modifica la composición PDF"
    );
    for bad_value in ["0", "201", "nope"] {
        let bad = bin()
            .arg(&f)
            .arg("--margin")
            .arg(bad_value)
            .output()
            .unwrap();
        assert!(
            !bad.status.success(),
            "margen inválido {} debe rechazarse",
            bad_value
        );
    }
}

#[test]
fn aligned_y_matrices_renderizan() {
    let d = tmpdir("math-grid");
    let f = d.join("matrices.dur");
    let src = r#"title Sistemas lineales

section Sistema

math
\begin{aligned}
x & = 1 \\
y & = 2
\end{aligned}
end

math
\begin{bmatrix}1 & 2 \\ 3 & 4\end{bmatrix}
end

math
\begin{pmatrix}a & b \\ c & d\end{pmatrix}
end
"#;
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("matrices.html")).unwrap();
    assert_eq!(html.matches("<span class=\"math-grid\">").count(), 3);
    assert!(html.contains("math-matrix") && html.contains("math-left"));
    assert!(html.contains("<td>"));
    let pdf = std::fs::read(d.join("matrices.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));

    // La matriz no rectangular se diagnostica en parseo, antes de emitir.
    let bad = d.join("rota.dur");
    std::fs::write(
        &bad,
        "title Rota\n\nmath\n\\begin{bmatrix}1 & 2 \\\\ 3\\end{bmatrix}\nend\n",
    )
    .unwrap();
    let out = bin().arg(&bad).arg("--out").arg(&d).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no rectangular"));
    assert!(!d.join("rota.pdf").exists());
}

#[test]
fn ecuaciones_numeradas_por_seccion() {
    let d = tmpdir("eq-section");
    let f = d.join("eq.dur");
    let src = "title Ecuaciones\n\nsection Primera\n\nmath\nx=1\nend\nlabel eq:uno\n\nsection Segunda\n\nmath\ny=2\nend\nlabel eq:dos\n\nmath\nz=3\nend\nlabel eq:tres\n\nVer {ref:eq:uno}, {ref:eq:dos} y {ref:eq:tres}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("eq.html")).unwrap();
    for (label, number) in [
        ("eq:uno", "(1.1)"),
        ("eq:dos", "(2.1)"),
        ("eq:tres", "(2.2)"),
    ] {
        assert!(
            html.contains(&format!("href=\"#{}\">{}</a>", label, number)),
            "{} => {}",
            label,
            number
        );
        assert!(html.contains(&format!("<span class=\"mn\">{}</span>", number)));
    }
    assert!(std::fs::read(d.join("eq.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.4"));
}

#[test]
fn left_right_escalados_y_diagnosticados() {
    let d = tmpdir("left-right");
    let f = d.join("delims.dur");
    std::fs::write(
        &f,
        "title Delimitadores\n\nmath\n\\left(\\frac{a}{b}+\\sqrt{x}\\right)\nend\n",
    )
    .unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("delims.html")).unwrap();
    assert!(html.contains("class=\"math-delimited\""));
    assert!(html.contains("class=\"math-delim\">(</span>"));
    assert!(std::fs::read(d.join("delims.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.4"));
    for (name, math) in [("missing", r"\left[x+1"), ("mismatch", r"\left(x+1\right]")] {
        let bad = d.join(format!("{}.dur", name));
        std::fs::write(&bad, format!("title Bad\n\nmath\n{}\nend\n", math)).unwrap();
        let out = bin().arg(&bad).arg("--out").arg(&d).output().unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("D0900"));
        assert!(!d.join(format!("{}.pdf", name)).exists());
    }
}

#[test]
fn teoremas_y_definiciones_numerados() {
    let d = tmpdir("theorems");
    let f = d.join("teoremas.dur");
    let src = "title Fundamentos\n\nsection Bases\n\n[theorem] Todo número par es divisible por dos.\nlabel thm:par\n\n[lemma] La suma de pares es par.\nlabel lem:suma\n\n[definition] Un primo tiene exactamente dos divisores positivos.\nlabel def:primo\n\nsection Consecuencias\n\n[theorem] La suma de dos múltiplos de dos también es múltiplo de dos.\nlabel thm:sumapar\n\nUsamos {ref:thm:par}, {ref:lem:suma}, {ref:def:primo} y {ref:thm:sumapar}.\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("teoremas.html")).unwrap();
    for text in [
        "Teorema 1.1.",
        "Lema 1.1.",
        "Definición 1.1.",
        "Teorema 2.1.",
    ] {
        assert!(html.contains(text), "falta numeración {text}");
    }
    assert!(html.contains("href=\"#thm:par\">Teorema 1.1.</a>"));
    assert!(html.contains("id=\"lem:suma\""));
    assert!(std::fs::read(d.join("teoremas.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.4"));
}

#[test]
fn tabla_caption_y_source() {
    let d = tmpdir("table-caption");
    let f = d.join("tabla.dur");
    let src = "title Tabla con nota\n\nfigure\ncaption Gráfico previo\nend\n\ntable\ncaption Ventas por categoría\nsource Elaboración propia, datos verificados\nConcepto | Monto\n:------- | ----:\nCafé | 1250\nend\n";
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("tabla.html")).unwrap();
    assert!(html.contains("<caption><strong>Tabla 1.</strong> Ventas por categoría</caption>"));
    assert!(
        html.contains("class=\"table-source\">Fuente: Elaboración propia, datos verificados</p>")
    );
    assert!(
        html.contains("Figura 1"),
        "la numeración de figuras continúa independiente"
    );
    let pdf = std::fs::read(d.join("tabla.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    let epub = bin()
        .arg(&f)
        .arg("--epub")
        .arg("--out")
        .arg(&d)
        .output()
        .unwrap();
    assert!(
        epub.status.success(),
        "{}",
        String::from_utf8_lossy(&epub.stderr)
    );
    assert!(std::fs::read_dir(&d).unwrap().any(|e| e
        .unwrap()
        .path()
        .extension()
        .and_then(|x| x.to_str())
        == Some("epub")));
}

#[test]
fn tabla_larga_repite_cabecera_y_alinea_decimales() {
    let d = tmpdir("table-pages-decimals");
    let f = d.join("datos.dur");
    let mut src = String::from(
        "title Datos tabulares\n\ntable\nCABECERA_UNICA | Importe\n:--------------- | ---.---\n",
    );
    for i in 0..100 {
        let value = if i % 3 == 0 {
            "2.3"
        } else if i % 3 == 1 {
            "123.45"
        } else {
            "7"
        };
        src.push_str(&format!("Producto {:03} | {}\n", i, value));
    }
    src.push_str("end\n");
    std::fs::write(&f, src).unwrap();
    let out = bin().arg(&f).arg("--out").arg(&d).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(d.join("datos.html")).unwrap();
    assert!(html.contains("<th class=\"d\">Importe</th>"));
    assert!(html.contains("<span class=\"decimal-cell\">"));
    assert!(html.contains("style=\"width:3ch\""));
    let pdf = std::fs::read(d.join("datos.pdf")).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    assert!(
        raw.matches("/Type /Page ").count() >= 2,
        "la tabla supera una página"
    );
    let marker = b"/Filter /FlateDecode /Length ";
    let mut at = 0usize;
    let mut decoded = Vec::new();
    while at < pdf.len() {
        let rel = match pdf[at..].windows(marker.len()).position(|w| w == marker) {
            Some(x) => x,
            None => break,
        };
        let p = at + rel + marker.len();
        let digits = pdf[p..].iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 {
            break;
        }
        let len: usize = std::str::from_utf8(&pdf[p..p + digits])
            .unwrap()
            .parse()
            .unwrap();
        let stream_mark = b"stream\n";
        let st_rel = pdf[p + digits..]
            .windows(stream_mark.len())
            .position(|w| w == stream_mark)
            .unwrap();
        let st = p + digits + st_rel + stream_mark.len();
        let en = st + len;
        if en > pdf.len() {
            break;
        }
        if let Ok(bytes) = durero_pdf::zlib::decompress(&pdf[st..en]) {
            decoded.extend(bytes);
            decoded.push(b'\n');
        }
        at = en;
    }
    let decoded = String::from_utf8_lossy(&decoded);
    let repeated_header_tags = decoded.matches("/TH <</MCID").count();
    assert!(
        repeated_header_tags >= 2,
        "PDF debe marcar la cabecera en cada página posterior; repeticiones={repeated_header_tags}"
    );
}
