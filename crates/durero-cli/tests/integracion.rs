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
