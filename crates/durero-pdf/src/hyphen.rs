//! `durero-pdf::hyphen` — puntos de corte de sílaba del español (RFC-0002).
//!
//! No es un diccionario: es un **silabeador por reglas** suficiente para el
//! castellano. `puntos("transporte")` devuelve los índices de byte donde puede
//! partirse la palabra (`trans-por-te`). Quien llama decide si el corte cabe y
//! añade el guion; aquí solo viven las reglas.
//!
//! Reglas:
//! · diptongos (vocal débil átona + vocal) y triptongos no se parten;
//! · dos vocales fuertes, o una débil con tilde (`í`, `ú`), sí se parten;
//! · `ch`, `ll`, `rr` son inseparables;
//! · los grupos consonánticos que pueden empezar sílaba (`pr pl br bl fr fl tr
//!   dr cr cl gr gl`) se van con la vocal siguiente; el resto se parte entre
//!   consonantes (`C-C`);
//! · con tres o más consonantes, el corte se hace antes del último grupo
//!   válido (o antes de la última consonante si no lo hay);
//! · ni la primera ni la última sílaba pueden quedar de una sola letra.

/// ¿Vocal? (incluye las acentuadas y la diéresis)
fn es_vocal(c: char) -> bool {
    matches!(
        c,
        'a' | 'e'
            | 'i'
            | 'o'
            | 'u'
            | 'á'
            | 'é'
            | 'í'
            | 'ó'
            | 'ú'
            | 'ü'
            | 'A'
            | 'E'
            | 'I'
            | 'O'
            | 'U'
            | 'Á'
            | 'É'
            | 'Í'
            | 'Ó'
            | 'Ú'
            | 'Ü'
    )
}

/// Vocal débil átona: forma diptongo con casi todo.
fn debil(c: char) -> bool {
    matches!(c, 'i' | 'u' | 'ü' | 'I' | 'U' | 'Ü')
}

/// Vocal fuerte no acentuada (las tónicas con tilde rompen el diptongo).
fn fuerte(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'o' | 'A' | 'E' | 'O')
}

/// ¿Las dos vocales forman una sola sílaba (diptongo)?
fn hay_diptongo(a: char, b: char) -> bool {
    // la débil con tilde (í, ú) y cualquier vocal acentuada rompen el diptongo
    if matches!(a, 'í' | 'ú' | 'Í' | 'Ú') || matches!(b, 'í' | 'ú' | 'Í' | 'Ú') {
        return false;
    }
    (debil(a) && (fuerte(b) || debil(b))) || ((fuerte(a) || debil(a)) && debil(b))
}

/// ¿El grupo de dos consonantes puede empezar sílaba (`pr`, `tr`, `cl`…)?
fn grupo_valido(a: char, b: char) -> bool {
    let a = a.to_ascii_lowercase();
    let b = b.to_ascii_lowercase();
    matches!(
        (a, b),
        ('p', 'r')
            | ('p', 'l')
            | ('b', 'r')
            | ('b', 'l')
            | ('f', 'r')
            | ('f', 'l')
            | ('t', 'r')
            | ('d', 'r')
            | ('c', 'r')
            | ('c', 'l')
            | ('g', 'r')
            | ('g', 'l')
    )
}

/// ¿Dígrafo inseparable (`ch`, `ll`, `rr`)?
fn digrafo(a: char, b: char) -> bool {
    let a = a.to_ascii_lowercase();
    let b = b.to_ascii_lowercase();
    matches!((a, b), ('c', 'h') | ('l', 'l') | ('r', 'r'))
}

/// ¿La palabra es candidata a guionado? (solo letras, ≥ 7 letras; así nunca se
/// parten URLs, números, código ni siglas)
pub fn elegible(texto: &str) -> bool {
    let n = texto.chars().count();
    n >= 7 && texto.chars().all(|c| c.is_alphabetic())
}

/// Índices de byte donde la palabra puede partirse (cortes legales).
///
/// `puntos("transporte") == [5, 8]` → `trans-por-te`.
pub fn puntos(palabra: &str) -> Vec<usize> {
    let chars: Vec<(usize, char)> = palabra.char_indices().collect();
    let n = chars.len();
    if n < 4 {
        return Vec::new();
    }
    // 1. núcleos vocálicos: [inicio, fin) en índices de char
    let mut nucleos: Vec<(usize, usize)> = Vec::new();
    let mut p = 0usize;
    while p < n {
        if es_vocal(chars[p].1) {
            let mut q = p + 1;
            while q < n && es_vocal(chars[q].1) && hay_diptongo(chars[q - 1].1, chars[q].1) {
                q += 1;
            }
            nucleos.push((p, q));
            p = q;
        } else {
            p += 1;
        }
    }
    // 2. corte entre cada par de núcleos consecutivos
    let mut cortes: Vec<usize> = Vec::new();
    for w in nucleos.windows(2) {
        let (_, ne) = w[0];
        let (ms, _) = w[1];
        let gs = ne;
        let ge = ms;
        let len = ge.saturating_sub(gs);
        let corte_char = if len == 0 {
            ms // hiato: la segunda vocal abre sílaba
        } else if len == 1 {
            gs // V - CV
        } else if len == 2 {
            if digrafo(chars[gs].1, chars[gs + 1].1) || grupo_valido(chars[gs].1, chars[gs + 1].1) {
                gs // V - CCV
            } else {
                gs + 1 // VC - CV
            }
        } else {
            // tres o más: se va a la derecha el sufijo de 2 si es grupo/dígrafo
            let a = chars[ge - 2].1;
            let b = chars[ge - 1].1;
            if digrafo(a, b) || grupo_valido(a, b) {
                ge - 2
            } else {
                ge - 1
            }
        };
        cortes.push(chars[corte_char].0);
    }
    // 3. regla ortotipográfica: ni 1 letra al principio ni 1 letra al final
    let total = n;
    let mut out: Vec<usize> = Vec::new();
    for c in cortes {
        let antes = chars.iter().filter(|(idx, _)| *idx < c).count();
        let despues = total - antes;
        if antes >= 2 && despues >= 2 && out.last().copied() != Some(c) {
            out.push(c);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn silabas(p: &str) -> String {
        let mut out = String::new();
        let mut prev = 0usize;
        for c in puntos(p) {
            out.push_str(&p[prev..c]);
            out.push('-');
            prev = c;
        }
        out.push_str(&p[prev..]);
        out
    }

    #[test]
    fn palabras_del_espanol() {
        assert_eq!(silabas("transporte"), "trans-por-te");
        assert_eq!(silabas("informacion"), "in-for-ma-cion");
        assert_eq!(silabas("construccion"), "cons-truc-cion");
        assert_eq!(silabas("madrid"), "ma-drid");
        assert_eq!(silabas("guerra"), "gue-rra");
        assert_eq!(silabas("campo"), "cam-po");
        assert_eq!(silabas("accion"), "ac-cion");
        assert_eq!(silabas("leccion"), "lec-cion");
        assert_eq!(silabas("piedad"), "pie-dad");
        assert_eq!(silabas("ciudad"), "ciu-dad");
        assert_eq!(silabas("caballete"), "ca-ba-lle-te");
        assert_eq!(silabas("perro"), "pe-rro");
        assert_eq!(silabas("avance"), "avan-ce");
        assert_eq!(silabas("alcohol"), "al-co-hol");
        assert_eq!(silabas("diccionario"), "dic-cio-na-rio");
    }

    #[test]
    fn no_se_parte_lo_que_no_se_debe() {
        // una sola sílaba o palabra corta
        assert!(puntos("sol").is_empty());
        assert!(puntos("guion").is_empty()); // triptongo, 5 letras
        assert!(puntos("hoy").is_empty());
        assert!(puntos("via").is_empty());
        // dígrafos jamás
        for c in puntos("caballo") {
            assert!(!(c >= 5 && c <= 5), "no se parte entre las dos eles");
        }
        // nunca queda una letra suelta a un lado
        for p in [
            "avance",
            "elefante",
            "información",
            "hipopótamo",
            "orquesta",
        ] {
            for c in puntos(p) {
                let antes = p[..c].chars().count();
                let despues = p.chars().count() - antes;
                assert!(antes >= 2 && despues >= 2, "{p} en {c}");
            }
        }
    }

    #[test]
    fn elegibilidad() {
        assert!(elegible("transporte"));
        assert!(!elegible("verde")); // 5 letras
        assert!(!elegible("https://ejemplo.mx/portix"));
        assert!(!elegible("12,5"));
        assert!(!elegible("snake_case")); // tiene _
                                          // acentuadas cuentan como letras
        assert!(elegible("información"));
    }
}
