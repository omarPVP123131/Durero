//! `durero lsp` — servidor LSP mínimo sobre stdio (HER-12..15).
//!
//! Protocolo `Content-Length: N\r\n\r\n{json}` (JSON-RPC 2.0). Sin
//! dependencias: el JSON se lee y escribe a mano (solo lo que el LSP necesita:
//! cadenas, números, objetos y arrays planos).
//!
//! Fases: HER-12 `initialize` + `completion`; HER-13 `publishDiagnostics`;
//! HER-14 `definition`; HER-15 `formatting`.

use std::io::{BufRead, BufReader, Write};

/// Sugerencias de completado: palabra clave + detalle.
pub fn completion_items() -> Vec<(&'static str, &'static str)> {
    vec![
        ("title", "título del documento"),
        ("author", "autoría"),
        ("date", "fecha del documento (AAAA-MM-DD)"),
        ("template", "plantilla editorial: article | magazine | apa | ieee | book | slides | poster-a0 | poster-a1 | letter | memo"),
        ("section", "encabezado de nivel 1"),
        ("subsection", "encabezado de nivel 2"),
        ("subsubsection", "encabezado de nivel 3"),
        ("label", "nombre estable para {ref:nombre}"),
        ("calc", "bloque de cálculo (Ábada)"),
        ("assert", "contrato editorial"),
        ("math", "ecuación en bloque"),
        ("table", "tabla"),
        ("figure", "flotante con leyenda"),
        ("references", "bibliografía"),
        ("quote", "cita en bloque (RFC-0013)"),
        ("note", "aviso editorial con título opcional (RFC-0013)"),
        ("code", "código literal, sin ejecución ni resaltado (RFC-0013)"),
        ("caption", "leyenda de figura"),
        ("source", "ruta de la imagen de una figura"),
        ("alt", "texto alternativo de una figura"),
        ("end", "cierra el bloque"),
    ]
}

/// Escapa una cadena como literal JSON.
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Extrae un valor de cadena de un objeto JSON plano: `"clave":"valor"`.
pub fn json_str(body: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let i = body.find(&needle)?;
    let rest = &body[i + needle.len()..];
    let colon = rest.find(':')?;
    let rest = &rest[colon + 1..];
    let q = rest.find('"')?;
    let mut out = String::new();
    let mut chars = rest[q + 1..].chars();
    let mut escaped = false;
    for c in chars.by_ref() {
        if escaped {
            out.push(match c {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'u' => 'u',
                other => other,
            });
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

/// Extrae un entero de un objeto JSON plano: `"clave":42`.
pub fn json_int(body: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{}\"", key);
    let i = body.find(&needle)?;
    let rest = &body[i + needle.len()..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    let num: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    num.parse().ok()
}

/// Lee un mensaje LSP (cabeceras + cuerpo) de `r`. Devuelve `None` en EOF.
pub fn read_message(r: &mut impl BufRead) -> Option<String> {
    let mut len: usize = 0;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let t = line.trim_end();
        if t.is_empty() {
            break;
        }
        if let Some(v) = t.strip_prefix("Content-Length:") {
            len = v.trim().parse().ok()?;
        }
    }
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).to_string())
}

/// Escribe un mensaje LSP en `w`.
pub fn write_message(w: &mut impl Write, body: &str) -> std::io::Result<()> {
    write!(w, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    w.flush()
}

/// `initialize` → capabilities mínimas.
pub fn reply_initialize(id: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"capabilities\":{{\"textDocumentSync\":1,\"completionProvider\":{{\"triggerCharacters\":[\"{{\"]}},\"definitionProvider\":true,\"documentFormattingProvider\":true}},\"serverInfo\":{{\"name\":\"durero\",\"version\":{}}}}}}}",
        id,
        json_escape(env!("CARGO_PKG_VERSION"))
    )
}

/// `textDocument/completion` → lista de palabras clave.
pub fn reply_completion(id: &str) -> String {
    let items: Vec<String> = completion_items()
        .iter()
        .map(|(k, d)| {
            format!(
                "{{\"label\":{},\"kind\":14,\"detail\":{}}}",
                json_escape(k),
                json_escape(d)
            )
        })
        .collect();
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"isIncomplete\":false,\"items\":[{}]}}}}",
        id,
        items.join(",")
    )
}

/// Diagnósticos de un texto `.dur`: errores del parser (severity 1) y avisos
/// de errata (W0100, severity 2), con línea 0-based como pide el LSP.
pub fn diagnostics_json(text: &str) -> String {
    let mut items: Vec<String> = Vec::new();
    match crate::doc::parse(text) {
        Err(e) => {
            let line = e.span.line.saturating_sub(1);
            let col = e.span.col.saturating_sub(1);
            items.push(format!(
                "{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"severity\":1,\"source\":\"durero\",\"code\":\"D0900\",\"message\":{}}}",
                line, col, line, col + 1, json_escape(&e.msg)
            ));
        }
        Ok(_doc) => {
            // avisos de palabra clave que parece errata (no bloquean)
            for (ln, word, sug) in crate::doc::keyword_warnings(text) {
                items.push(format!(
                    "{{\"range\":{{\"start\":{{\"line\":{},\"character\":0}},\"end\":{{\"line\":{},\"character\":{}}}}},\"severity\":2,\"source\":\"durero\",\"code\":\"W0100\",\"message\":{}}}",
                    ln.saturating_sub(1),
                    ln.saturating_sub(1),
                    word.len(),
                    json_escape(&format!("«{}» parece un error de palabra clave — ¿quisiste decir `{}`?", word, sug))
                ));
            }
        }
    }
    format!("[{}]", items.join(","))
}

/// Notificación `textDocument/publishDiagnostics` para una URI.
pub fn publish_diagnostics(uri: &str, text: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\"params\":{{\"uri\":{},\"diagnostics\":{}}}}}",
        json_escape(uri),
        diagnostics_json(text)
    )
}

/// Línea (0-based) donde está `label <nombre>` en el texto, si existe.
pub fn find_label_line(text: &str, name: &str) -> Option<i64> {
    for (i, line) in text.lines().enumerate() {
        let t = line.trim_end();
        if let Some(rest) = t.strip_prefix("label ") {
            if rest.trim() == name {
                return Some(i as i64);
            }
        }
    }
    None
}

/// La etiqueta citada como `{ref:nombre}` en la línea `ln` que contiene la
/// columna `ch`, si la hay.
pub fn ref_label_at(text: &str, ln: i64, ch: i64) -> Option<String> {
    let line = text.lines().nth(ln as usize)?;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '{' {
            // busca el cierre '}' en la misma línea, sin anidar
            let mut j = i + 1;
            let mut inner = String::new();
            while j < chars.len() && chars[j] != '}' && chars[j] != '{' {
                inner.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == '}' {
                if let Some(rest) = inner.strip_prefix("ref:") {
                    let name = rest.trim().to_string();
                    let start = i as i64;
                    let end = j as i64;
                    if ch >= start && ch <= end + 1 {
                        return Some(name);
                    }
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    // si la columna no cae dentro, vale la primera etiqueta de la línea
    let mut i = 0usize;
    while i + 5 < chars.len() {
        let w: String = chars[i..(i + 5).min(chars.len())].iter().collect();
        if w == "{ref:" {
            let rest: String = chars[i + 5..].iter().take_while(|c| **c != '}').collect();
            return Some(rest.trim().to_string());
        }
        i += 1;
    }
    None
}

/// Estado del servidor entre mensajes: los documentos abiertos.
#[derive(Default)]
pub struct State {
    pub docs: std::collections::BTreeMap<String, String>,
}

/// `textDocument/definition`: `{ref:etiqueta}` → la línea del `label`.
pub fn reply_definition(id: &str, body: &str, st: &State) -> String {
    let uri = json_str(body, "uri").unwrap_or_default();
    let ln = json_int(body, "line").unwrap_or(0);
    let ch = json_int(body, "character").unwrap_or(0);
    let none = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":null}}", id);
    let text = match st.docs.get(&uri) {
        Some(t) => t,
        None => return none,
    };
    let label = match ref_label_at(text, ln, ch) {
        Some(l) => l,
        None => return none,
    };
    match find_label_line(text, &label) {
        Some(target) => format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"uri\":{},\"range\":{{\"start\":{{\"line\":{},\"character\":0}},\"end\":{{\"line\":{},\"character\":{}}}}}}}}}",
            id,
            json_escape(&uri),
            target,
            target,
            5 + label.chars().count() as i64
        ),
        None => none,
    }
}

/// `textDocument/formatting`: devuelve un único TextEdit que reemplaza todo el
/// documento por su versión de `durero fmt` (si no hay cambios, lista vacía).
pub fn reply_formatting(id: &str, body: &str, st: &State) -> String {
    let uri = json_str(body, "uri").unwrap_or_default();
    let empty = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":[]}}", id);
    let text = match st.docs.get(&uri) {
        Some(t) => t,
        None => return empty,
    };
    let (formatted, n) = crate::fmt::format(text);
    if n == 0 || formatted == *text {
        return empty;
    }
    let lines: Vec<&str> = text.lines().collect();
    let last_line = lines.len().saturating_sub(1) as i64;
    let last_char = lines.last().map(|l| l.chars().count()).unwrap_or(0) as i64;
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":[{{\"range\":{{\"start\":{{\"line\":0,\"character\":0}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":{}}}]}}",
        id,
        last_line,
        last_char,
        json_escape(&formatted)
    )
}

/// Atiende un mensaje: devuelve las respuestas/notificaciones a escribir.
/// Puede ser vacío (notificación sin efecto) o varias (p. ej. diagnósticos).
pub fn handle(body: &str, st: &mut State) -> Vec<String> {
    let method = match json_str(body, "method") {
        Some(m) => m,
        None => return Vec::new(),
    };
    // notificaciones con efecto: abrir y cambiar el documento
    if method == "textDocument/didOpen" || method == "textDocument/didChange" {
        let uri = match json_str(body, "uri") {
            Some(u) => u,
            None => return Vec::new(),
        };
        let text = json_str(body, "text").unwrap_or_default();
        st.docs.insert(uri.clone(), text.clone());
        return vec![publish_diagnostics(&uri, &text)];
    }
    if method == "textDocument/didClose" {
        if let Some(uri) = json_str(body, "uri") {
            st.docs.remove(&uri);
            return vec![format!(
                "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\"params\":{{\"uri\":{},\"diagnostics\":[]}}}}",
                json_escape(&uri)
            )];
        }
        return Vec::new();
    }
    let id = match json_int(body, "id") {
        Some(n) => n.to_string(),
        None => return Vec::new(),
    };
    let reply = match method.as_str() {
        "initialize" => reply_initialize(&id),
        "textDocument/completion" => reply_completion(&id),
        "textDocument/definition" => reply_definition(&id, body, st),
        "textDocument/formatting" => reply_formatting(&id, body, st),
        "shutdown" => format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":null}}", id),
        _ => format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"error\":{{\"code\":-32601,\"message\":\"método no implementado\"}}}}",
            id
        ),
    };
    vec![reply]
}

/// Bucle del servidor: stdin → stdout hasta EOF o `exit`.
pub fn serve() -> i32 {
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut st = State::default();
    while let Some(body) = read_message(&mut reader) {
        if let Some(m) = json_str(&body, "method") {
            if m == "exit" {
                break;
            }
            if m == "initialized" {
                continue;
            }
        }
        for reply in handle(&body, &mut st) {
            if write_message(&mut out, &reply).is_err() {
                return 0;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonrpc_initialize_y_completion() {
        let mut st = State::default();
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{}}}"#;
        let reply = handle(init, &mut st).remove(0);
        assert!(reply.contains("\"id\":1"));
        assert!(reply.contains("completionProvider") && reply.contains("definitionProvider"));
        assert!(
            reply.contains("documentFormattingProvider")
                && reply.contains("\"textDocumentSync\":1")
        );
        assert!(reply.contains("\"name\":\"durero\""));
        let comp = r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///x.dur"},"position":{"line":0,"character":3}}}"#;
        let r = handle(comp, &mut st).remove(0);
        assert!(r.contains("\"label\":\"section\"") && r.contains("\"label\":\"calc\""));
        assert_eq!(r.matches("\"label\":").count(), 21);
        // notificación sin efecto: sin respuesta
        let notif = r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#;
        assert!(handle(notif, &mut st).is_empty());
    }

    #[test]
    fn diagnostico_en_linea_al_abrir_documento_roto() {
        let mut st = State::default();
        let msg = r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///malo.dur","languageId":"durero","version":1,"text":"title T\n\nauthor\n"}}}"#;
        let out = handle(msg, &mut st);
        assert_eq!(out.len(), 1);
        let n = &out[0];
        assert!(n.contains("textDocument/publishDiagnostics"));
        assert!(n.contains("\"severity\":1") && n.contains("\"source\":\"durero\""));
        assert!(
            n.contains("\"line\":2"),
            "la línea del error (0-based): {}",
            n
        );
        // un documento sano: diagnostics vacío
        let ok = r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///ok.dur","languageId":"durero","version":1,"text":"title T\n\nHola.\n"}}}"#;
        let out2 = handle(ok, &mut st);
        assert!(out2[0].contains("\"diagnostics\":[]"), "{}", out2[0]);
    }

    #[test]
    fn definicion_encuentra_el_label_de_un_ref() {
        let mut st = State::default();
        let text = "title T\n\nsection Uno\nlabel sec:uno\n\nVer {ref:sec:uno} aquí.\n";
        let open = format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{{\"textDocument\":{{\"uri\":\"file:///a.dur\",\"languageId\":\"durero\",\"version\":1,\"text\":{}}}}}}}",
            json_escape(text)
        );
        handle(&open, &mut st);
        let def = r#"{"jsonrpc":"2.0","id":5,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///a.dur"},"position":{"line":5,"character":8}}}"#;
        let r = handle(def, &mut st).remove(0);
        assert!(r.contains("\"id\":5"), "{}", r);
        assert!(
            r.contains("\"line\":3"),
            "el label está en la línea 4 (0-based 3): {}",
            r
        );
        assert!(r.contains("file:///a.dur"));
        // una etiqueta inexistente → result null
        let def2 = r#"{"jsonrpc":"2.0","id":6,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///a.dur"},"position":{"line":5,"character":8}}}"#;
        let mut st2 = State::default();
        let mut txt = text.to_string();
        txt.push_str("Otra {ref:no:existe}.\n");
        let open2 = format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{{\"textDocument\":{{\"uri\":\"file:///b.dur\",\"languageId\":\"durero\",\"version\":1,\"text\":{}}}}}}}",
            json_escape(&txt)
        );
        handle(&open2, &mut st2);
        let def3 = r#"{"jsonrpc":"2.0","id":7,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///b.dur"},"position":{"line":6,"character":8}}}"#;
        assert!(handle(def3, &mut st2).remove(0).contains("\"result\":null"));
        let _ = def2;
    }

    #[test]
    fn did_change_actualiza_diagnosticos_y_did_close_los_limpia() {
        let mut st = State::default();
        let open = r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///live.dur","languageId":"durero","version":1,"text":"title T\n\nHola.\n"}}}"#;
        assert!(handle(open, &mut st)[0].contains("\"diagnostics\":[]"));

        let change = r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///live.dur","version":2},"contentChanges":[{"text":"title T\n\nauthor\n"}]}}"#;
        let changed = handle(change, &mut st);
        assert_eq!(changed.len(), 1);
        assert!(changed[0].contains("\"code\":\"D0900\""), "{changed:?}");
        assert!(st.docs["file:///live.dur"].contains("author"));

        let close = r#"{"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///live.dur"}}}"#;
        let closed = handle(close, &mut st);
        assert_eq!(closed.len(), 1);
        assert!(closed[0].contains("\"diagnostics\":[]"), "{closed:?}");
        assert!(!st.docs.contains_key("file:///live.dur"));
    }

    #[test]
    fn formato_devuelve_el_texto_de_fmt() {
        let mut st = State::default();
        let text = "title   T  \n\n\n\nsection  Uno \n";
        let open = format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{{\"textDocument\":{{\"uri\":\"file:///f.dur\",\"languageId\":\"durero\",\"version\":1,\"text\":{}}}}}}}",
            json_escape(text)
        );
        handle(&open, &mut st);
        let fmt = r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///f.dur"},"options":{"tabSize":4,"insertSpaces":true}}}"#;
        let r = handle(fmt, &mut st).remove(0);
        assert!(r.contains("\"id\":4"));
        let (want, _) = crate::fmt::format(text);
        assert!(
            r.contains(&json_escape(&want)),
            "el newText es fmt(texto): {}",
            r
        );
        // documento ya formateado → sin edits
        let clean = "title T\n\nHola.\n";
        let open2 = format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{{\"textDocument\":{{\"uri\":\"file:///g.dur\",\"languageId\":\"durero\",\"version\":1,\"text\":{}}}}}}}",
            json_escape(clean)
        );
        handle(&open2, &mut st);
        let fmt2 = r#"{"jsonrpc":"2.0","id":5,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///g.dur"},"options":{"tabSize":4,"insertSpaces":true}}}"#;
        assert!(handle(fmt2, &mut st).remove(0).contains("\"result\":[]"));
    }

    #[test]
    fn json_escape_y_lectura_de_mensajes() {
        assert_eq!(json_escape("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        let mut cur = std::io::Cursor::new(b"Content-Length: 2\r\n\r\n{}".to_vec());
        let m = read_message(&mut cur).unwrap();
        assert_eq!(m, "{}");
    }
}
