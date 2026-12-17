//! `durero fmt` — formateador del dialecto `.dur` (HER-04).
//!
//! Conservador por diseño: no reordena ni reinterpreta nada; solo normaliza lo
//! que no cambia el significado y que el parser ya tolera:
//!   · quita espacios al final de cada línea (y líneas que solo son espacios),
//!   · colapsa más de una línea en blanco seguida en una,
//!   · deja una sola espacio tras la palabra clave de directiva cuando hay
//!     varias (`section   Hola` → `section Hola`; la prosa indentada no se toca),
//!   · termina el archivo en exactamente un salto de línea.
//!
//! Es **idempotente**: `fmt(fmt(x)) == fmt(x)` y no cambia el AST.

/// Palabras clave de directiva (columna 1) a las que se normaliza el espacio
/// posterior. Las 14 de SPEC §1 más `template` y `title/author/date`.
const KEYWORDS: [&str; 16] = [
    "title",
    "author",
    "date",
    "template",
    "section",
    "subsection",
    "subsubsection",
    "label",
    "calc",
    "assert",
    "math",
    "table",
    "figure",
    "references",
    "end",
    "caption",
];

fn is_keyword(w: &str) -> bool {
    KEYWORDS.contains(&w)
}

/// Formatea un documento `.dur` y devuelve `(texto, líneas_cambiadas)`.
pub fn format(src: &str) -> (String, usize) {
    let mut out: Vec<String> = Vec::new();
    let mut changed = 0usize;
    let mut blank_run = 0usize;
    for raw in src.lines() {
        let trimmed_end = raw.trim_end();
        // líneas que solo son espacios → línea en blanco
        let mut line = trimmed_end.to_string();
        if trimmed_end.trim().is_empty() {
            line = String::new();
        } else if !line.starts_with(' ') && !line.starts_with('\t') {
            // directiva en columna 1: normalizar el espacio tras la palabra clave
            let mut parts = line.splitn(2, ' ');
            let kw = parts.next().unwrap_or("");
            if is_keyword(kw) {
                if let Some(rest) = parts.next() {
                    let rest_t = rest.trim_start();
                    if !rest_t.is_empty() {
                        let norm = format!("{} {}", kw, rest_t);
                        if norm != line {
                            line = norm;
                        }
                    }
                }
            }
            line = line.trim_end().to_string();
        }
        if line != raw {
            changed += 1;
        }
        if line.is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                changed += 1;
                continue;
            }
        } else {
            blank_run = 0;
        }
        out.push(line);
    }
    // quitar líneas en blanco del principio y del final
    while out.first().map(|l| l.is_empty()).unwrap_or(false) {
        out.remove(0);
        changed += 1;
    }
    while out.last().map(|l| l.is_empty()).unwrap_or(false) {
        out.pop();
        changed += 1;
    }
    let mut text = out.join("\n");
    text.push('\n');
    if !src.ends_with('\n') {
        changed += 1;
    }
    (text, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_es_idempotente() {
        let src = "title   Mi documento\t \n\n\n\nsection   Uno  \n\n\nEl texto   con   espacios.   \n\n\n";
        let (a, n) = format(src);
        assert!(n > 0, "debe cambiar algo");
        let (b, n2) = format(&a);
        assert_eq!(a, b, "fmt(fmt(x)) == fmt(x)");
        assert_eq!(n2, 0, "segunda pasada sin cambios");
        assert_eq!(
            a,
            "title Mi documento\n\nsection Uno\n\nEl texto   con   espacios.\n"
        );
    }

    #[test]
    fn fmt_no_toca_la_prosa_indentada() {
        let src = "section Uno\n\n  texto indentado  \n";
        let (a, _) = format(src);
        // la prosa conserva su sangría; solo se le quita el espacio final
        assert!(a.contains("  texto indentado\n"), "{:?}", a);
    }
}
