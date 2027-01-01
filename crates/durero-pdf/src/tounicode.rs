//! `durero-pdf::tounicode` — mapas `/ToUnicode` para las fuentes base (PDF-12).
//!
//! Las 9 fuentes editoriales (Helvetica ×4, Times ×4 con `WinAnsiEncoding`, y
//! Symbol), más Courier para código literal,
//! no se incrustan: el lector usa su tabla de glifos. Sin `/ToUnicode`, copiar
//! texto de un PDF saca `—`, `–`, `«»`, `€` y las letras griegas/matemáticas de
//! Symbol mal o como `?`. Aquí se generan los CMap que mapean cada byte usado
//! por esas fuentes a su carácter Unicode real.

use super::subset::winansi_char;

/// Todos los pares (código WinAnsi, Unicode) que la codificación define.
pub fn winansi_pairs() -> Vec<(u8, u32)> {
    let mut out = Vec::new();
    for b in 0x20u8..=0xFF {
        if let Some(c) = winansi_char(b) {
            out.push((b, c as u32));
        }
    }
    out
}

/// Tabla Symbol (código → carácter), la misma que usa `fonts::symbol_byte`.
pub fn symbol_pairs() -> Vec<(u8, u32)> {
    let mut out: Vec<(u8, u32)> = super::fonts::symbol_map()
        .iter()
        .map(|(c, b)| (*b, *c as u32))
        .collect();
    out.sort_by_key(|(b, _)| *b);
    out
}

fn cmap(name: &str, pairs: &[(u8, u32)]) -> String {
    let mut s = String::new();
    s.push_str("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n");
    s.push_str("/CIDSystemInfo <</Registry (Adobe) /Ordering (UCS) /Supplement 0>> def\n");
    s.push_str(&format!("/CMapName /{} def\n/CMapType 2 def\n", name));
    s.push_str("1 begincodespacerange\n<00> <FF>\nendcodespacerange\n");
    for chunk in pairs.chunks(100) {
        s.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (b, cp) in chunk {
            if *cp <= 0xFFFF {
                s.push_str(&format!("<{:02X}> <{:04X}>\n", b, cp));
            } else {
                let u = *cp - 0x10000;
                s.push_str(&format!(
                    "<{:02X}> <{:04X}{:04X}>\n",
                    b,
                    0xD800 + (u >> 10),
                    0xDC00 + (u & 0x3FF)
                ));
            }
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s
}

/// CMap WinAnsi → Unicode (lo comparten F1..F8), incluyendo las ligaduras
/// tipográficas, que se extraen como sus dos letras originales.
pub fn winansi_cmap() -> String {
    let base = cmap("Durero-WinAnsi-UCS", &winansi_pairs());
    base.replace(
        "endcmap",
        "2 beginbfchar\n<1D> <00660069>\n<1E> <0066006C>\nendbfchar\nendcmap",
    )
}

/// CMap de la fuente Symbol → Unicode (F9).
pub fn symbol_cmap() -> String {
    cmap("Durero-Symbol-UCS", &symbol_pairs())
}

/// Pares `<código> <unicode>` de un CMap de `beginbfchar` (para `pdfinfo
/// --tounicode` y las pruebas): devuelve (código, unicode) en orden.
pub fn parse_bfchar(cmap_text: &str) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in cmap_text.lines() {
        let t = line.trim();
        if t.ends_with("beginbfchar") {
            inside = true;
            continue;
        }
        if t == "endbfchar" {
            inside = false;
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(rest) = t.strip_prefix('<') {
            if let Some((a, b)) = rest.split_once("> <") {
                if let Some(b) = b.strip_suffix('>') {
                    // Esta vista de pares representa un único scalar Unicode;
                    // los destinos UTF-16 de varios scalars (p. ej. `fi`) se
                    // mantienen en el CMap, pero no se truncan a su primer byte.
                    if b.len() == 4 {
                        if let (Ok(c0), Ok(c1)) =
                            (u32::from_str_radix(a, 16), u32::from_str_radix(b, 16))
                        {
                            out.push((c0, c1));
                        }
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PDF-12: el mapa WinAnsi cubre los signos que el texto copiado perdía.
    #[test]
    fn mapa_winansi_cubre_rayas_comillas_y_euro() {
        let pairs = winansi_pairs();
        assert!(pairs.len() >= 200, "pares: {}", pairs.len());
        let has = |b: u8, cp: u32| pairs.iter().any(|(bb, c)| *bb == b && *c == cp);
        assert!(has(0x97, 0x2014), "— (U+2014)");
        assert!(has(0x96, 0x2013), "– (U+2013)");
        assert!(has(0xAB, 0x00AB), "«");
        assert!(has(0xBB, 0x00BB), "»");
        assert!(has(0x80, 0x20AC), "€ (U+20AC)");
        assert!(has(0x85, 0x2026), "… (U+2026)");
        assert!(has(0xF1, 0x00F1), "ñ");
        let cm = winansi_cmap();
        assert!(cm.contains("<97> <2014>"), "{}", cm);
        assert!(cm.contains("<80> <20AC>"));
        assert!(
            cm.contains("<1D> <00660069>"),
            "fi se copia como dos letras"
        );
        assert!(
            cm.contains("<1E> <0066006C>"),
            "fl se copia como dos letras"
        );
        assert!(cm.contains("beginbfchar") && cm.contains("endbfchar"));
        // la cabecera del CMap queda bien formada
        assert!(cm.starts_with("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n"));
        assert!(cm.trim_end().ends_with("end\nend"));
    }

    /// PDF-12: el mapa de Symbol devuelve griegas y operadores.
    #[test]
    fn mapa_symbol_devuelve_griegas_y_operadores() {
        let pairs = symbol_pairs();
        assert!(pairs.iter().any(|(b, cp)| *b == 0x61 && *cp == 0x03B1), "α");
        assert!(pairs.iter().any(|(b, cp)| *b == 0x57 && *cp == 0x03A9), "Ω");
        assert!(pairs.iter().any(|(b, cp)| *b == 0xAE && *cp == 0x2192), "→");
        assert!(pairs.iter().any(|(b, cp)| *b == 0xA3 && *cp == 0x2264), "≤");
        let cm = symbol_cmap();
        assert!(cm.contains("<61> <03B1>"));
        assert!(cm.contains("<AE> <2192>"));
    }

    #[test]
    fn parse_bfchar_lee_los_pares() {
        let p = parse_bfchar(&winansi_cmap());
        assert!(p.iter().any(|(b, cp)| *b == 0x97 && *cp == 0x2014));
        assert_eq!(p.len(), winansi_pairs().len());
        assert!(!p.iter().any(|(b, _)| matches!(*b, 0x1D | 0x1E)));
    }
}
