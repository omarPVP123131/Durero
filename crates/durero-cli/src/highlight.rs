//! `durero` — soporte de resaltado de sintaxis (HER-17).
//!
//! La gramática TextMate (`editors/vscode/durero.tmLanguage.json`) y el
//! `package.json` de la extensión de VS Code se validan aquí con un parseo
//! propio mínimo (sin `serde_json`): llaves equilibradas fuera de cadenas y
//! las palabras clave que declara cada regla `match`.

/// ¿Están equilibradas las llaves y corchetes de un JSON? (ignora cadenas).
#[allow(dead_code)] // lo usan las pruebas y herramientas futuras
pub fn balanced(json: &str) -> bool {
    let mut curly = 0i32;
    let mut square = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for c in json.chars() {
        if in_str {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => curly += 1,
            '}' => curly -= 1,
            '[' => square += 1,
            ']' => square -= 1,
            _ => {}
        }
        if curly < 0 || square < 0 {
            return false;
        }
    }
    curly == 0 && square == 0 && !in_str
}

/// Primeras palabras clave de los `"match": "^…"` de la gramática.
#[allow(dead_code)]
pub fn match_keywords(json: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim();
        if let Some(i) = t.find("\"match\":") {
            let rest = &t[i + 8..];
            if let Some(a) = rest.find('"') {
                let rest = &rest[a + 1..];
                if let Some(b) = rest.find('"') {
                    let pat = &rest[..b];
                    // "^section\b.*$" → "section"; "^(title|author|date)\b" → las tres
                    let pat = pat.strip_prefix('^').unwrap_or(pat);
                    let group = pat
                        .strip_prefix('(')
                        .and_then(|r| r.split(')').next())
                        .filter(|_| pat.starts_with('('));
                    let words: Vec<String> = match group {
                        Some(g) => g.split('|').map(|w| w.trim().to_string()).collect(),
                        None => vec![pat
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                            .collect()],
                    };
                    for word in words {
                        if !word.is_empty() && !out.contains(&word) {
                            out.push(word);
                        }
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAMMAR: &str = include_str!("../../../editors/vscode/durero.tmLanguage.json");
    const PACKAGE: &str = include_str!("../../../editors/vscode/package.json");

    #[test]
    fn grammar_textmate_es_valida_y_declara_los_keywords() {
        assert!(balanced(GRAMMAR), "llaves equilibradas");
        assert!(GRAMMAR.contains("\"scopeName\": \"source.durero\""));
        assert!(GRAMMAR.contains("\"fileTypes\": [\"dur\"]"));
        let kws = match_keywords(GRAMMAR);
        for k in [
            "section",
            "subsection",
            "subsubsection",
            "title",
            "author",
            "date",
            "template",
            "calc",
            "assert",
            "math",
            "table",
            "figure",
            "references",
            "quote",
            "note",
            "code",
            "label",
            "end",
        ] {
            assert!(
                kws.iter().any(|w| w == k),
                "falta `{}` en la gramática: {:?}",
                k,
                kws
            );
        }
        // marcas en línea
        assert!(GRAMMAR.contains("markup.bold.durero"));
        assert!(GRAMMAR.contains("support.function.ref.durero"));
        assert!(GRAMMAR.contains("support.function.cite.durero"));
        assert!(GRAMMAR.contains("markup.quote.footnote.durero"));
    }

    #[test]
    fn gramatica_tree_sitter_es_valida() {
        const TS: &str = include_str!("../../../editors/tree-sitter-durero/grammar.js");
        const Q: &str = include_str!("../../../editors/tree-sitter-durero/queries/highlights.scm");
        assert!(TS.contains("name: 'durero'"));
        for r in [
            "source_file",
            "comment_line",
            "heading_line",
            "label_line",
            "calc_block",
            "table_block",
            "figure_block",
            "references_block",
            "quote_block",
            "note_block",
            "code_block",
            "info_line",
            "paragraph",
            "interp",
            "ref",
            "cite",
            "footnote",
        ] {
            assert!(
                TS.contains(&format!("{}:", r)),
                "falta la regla {} en grammar.js",
                r
            );
        }
        for kw in [
            "kw_title",
            "kw_author",
            "kw_date",
            "kw_template",
            "kw_section",
            "kw_subsection",
            "kw_subsubsection",
            "kw_label",
            "kw_calc",
            "kw_assert",
            "kw_math",
            "kw_table",
            "kw_figure",
            "kw_references",
            "kw_quote",
            "kw_note",
            "kw_code",
            "kw_end",
        ] {
            assert!(TS.contains(kw), "falta {} en grammar.js", kw);
            assert!(Q.contains(kw), "falta {} en highlights.scm", kw);
        }
        // si hay node en el PATH, comprobar además la sintaxis de grammar.js
        if let Ok(out) = std::process::Command::new("node")
            .arg("--check")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../editors/tree-sitter-durero/grammar.js"
            ))
            .output()
        {
            assert!(
                out.status.success(),
                "node --check falla: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }

    #[test]
    fn package_json_apunta_a_la_gramatica() {
        assert!(balanced(PACKAGE));
        assert!(PACKAGE.contains("\"id\": \"durero\""));
        assert!(PACKAGE.contains("\".dur\""));
        assert!(PACKAGE.contains("source.durero"));
        assert!(PACKAGE.contains("./durero.tmLanguage.json"));
    }
}
