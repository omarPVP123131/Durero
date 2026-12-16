//! `durero` 0.0.1 — el binario del documento verificado.
//!
//!   durero informe.dur            → verifica, evalúa contratos → HTML + PDF
//!   durero informe.dur --html     → solo HTML
//!   durero informe.dur --no-pdf   → sin PDF
//!   durero informe.dur --out dir  → directorio de salida
//!
//! Pipeline (crates): doc (parse) → synth (módulo Ábada + mapa de spans)
//! → verify (Ábada in-process, oráculo, contratos, re-mapeo E0xxx → .dur)
//! → pdf/HTML (los números son los demostrados; nunca transcripción a mano).

use durero_doc as doc;
use durero_synth as synth;
use durero_verify as verify;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        eprintln!(
            "durero 0.0.1 — documentos verificados\n\n\
             uso: durero <archivo.dur> [--html | --no-pdf] [--out <dir>]\n\n\
             · calc … end   bloque de cálculo: Ábada literal (RFC-0003), sin azúcar\n\
             · assert …     contrato editorial: si es falso NO se emite el documento\n\
             · {{nombre}}     interpolación de un valor verificado\n\
             · {{nombre:,}}   el mismo valor con separador de miles\n\
             · section / subsection / subsubsection   encabezados\n\
             · title / author / date   información del documento\n\
             · - item  ·  1. item  ·  table … end   listas y tablas\n\
             La especificación: docs/SPEC.md · la gramática: grammar.ebnf"
        );
        std::process::exit(if args.is_empty() { 1 } else { 0 });
    }
    let path = args[0].clone();
    let only_html = args.iter().any(|a| a == "--html");
    let no_pdf = args.iter().any(|a| a == "--no-pdf");
    let out_dir = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    std::process::exit(run(&path, only_html, no_pdf, out_dir));
}

fn run(path: &str, only_html: bool, no_pdf: bool, out_dir: Option<PathBuf>) -> i32 {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("durero: no se pudo leer {}: {}", path, e);
            return 1;
        }
    };
    let parsed = match doc::parse(&src) {
        Ok(d) => d,
        Err(e) => {
            eprintln!(
                "error[D0900]: error de sintaxis del documento\n  --> {}:{}:{}\n   |\n   | {}\n",
                path, e.span.line, e.span.col, e.msg
            );
            return 1;
        }
    };

    let syn = synth::synthesize(&parsed);
    // directorio de trabajo por proceso: dos `durero` en paralelo (p. ej. los
    // tests) no deben pisarse el módulo sintetizado.
    let work_dir = std::env::temp_dir().join(format!("durero-work-{}", std::process::id()));

    let verified = match verify::verify(&parsed, &syn, path, &work_dir) {
        verify::VerifyOutcome::Ok(v) => v,
        verify::VerifyOutcome::Rejected { diags, dur_lines, raw: _ } => {
            eprintln!("error[D0101]: el documento no verifica — Ábada rechazó los números\n");
            for (d, dl) in diags.iter().zip(dur_lines.iter()) {
                let mut out = d.render();
                // el render de Ábada habla del módulo sintetizado; se ancla al .dur
                if *dl > 0 {
                    out = out.replace(
                        &format!("--> {}", syn.module),
                        &format!("--> {} (línea del .dur)", path),
                    );
                    // reescribir la línea del span en el encabezado `--> contexto:l:c`
                    out = relabel_span_line(&out, *dl);
                }
                eprintln!("{}", out.trim_end());
                eprintln!();
            }
            eprintln!("El documento NO se emite.");
            return 1;
        }
        verify::VerifyOutcome::ContractViolated { results } => {
            eprintln!("error[D0210]: contrato editorial violado — el documento NO se emite\n");
            for r in results.iter().filter(|r| !r.ok) {
                eprintln!("  · contrato {} ({}:{}): {}  →  FALSA", r.n, path, r.dur_line, r.expr);
            }
            eprintln!("\nCorrige el valor, el cálculo o la aserción. El PDF no se genera.");
            return 1;
        }
        verify::VerifyOutcome::EvalError { code, msg, dur_line } => {
            match dur_line {
                Some(l) => eprintln!("error[{}]: {}\n  --> {}:{}", code, msg, path, l),
                None => eprintln!("error[{}]: {}", code, msg),
            }
            return 1;
        }
    };

    println!("[ok] verificado por Ábada ({} funciones en el módulo sintetizado)", syn.source.matches("function ").count());
    for r in &verified.contract_results {
        println!("[ok] contrato {} cumple ({}:{}): {}", r.n, path, r.dur_line, r.expr);
    }

    // render
    let dir = out_dir.unwrap_or_else(|| {
        Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."))
    });
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("durero: no se pudo crear el directorio {}: {}", dir.display(), e);
        return 1;
    }
    let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("documento");

    let html = render_html(&parsed, &verified.values, &syn);
    let html_path = dir.join(format!("{}.html", stem));
    if let Err(e) = std::fs::write(&html_path, &html) {
        eprintln!("durero: no se pudo escribir {}: {}", html_path.display(), e);
        return 1;
    }
    println!("[ok] HTML emitido: {}", html_path.display());

    if !only_html && !no_pdf {
        let pdf_bytes = durero_pdf::render(&parsed, &verified.values);
        let pdf_path = dir.join(format!("{}.pdf", stem));
        if let Err(e) = std::fs::write(&pdf_path, &pdf_bytes) {
            eprintln!("durero: no se pudo escribir {}: {}", pdf_path.display(), e);
            return 1;
        }
        println!("[ok] PDF emitido: {}", pdf_path.display());
    }

    println!(
        "[ok] documento verificado: {} interpolación(es), {} contrato(s), 0 transcripciones a mano",
        syn.interps.len(),
        syn.contracts.len()
    );
    0
}

/// En el render de Ábada el encabezado es `--> contexto:línea:col`; se
/// sustituye la línea por la del `.dur`.
fn relabel_span_line(rendered: &str, dur_line: u32) -> String {
    let mut out = String::new();
    for line in rendered.lines() {
        if let Some(idx) = line.find("--> ") {
            // forma: "-- > mod > fn x > stmt:12:3"
            let head = &line[..idx];
            let target = &line[idx + 4..];
            if let Some(colon) = target.rfind(':') {
                if let Some(colon2) = target[..colon].rfind(':') {
                    let ctx = &target[..colon2];
                    let col = &target[colon + 1..];
                    out.push_str(&format!("{}--> {}:{}:{}", head, ctx, dur_line, col));
                    out.push('\n');
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Render de una secuencia en línea → HTML: texto, marcas e interpolaciones.
fn inline_html(inlines: &[doc::Inline], values: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for inl in inlines {
        match inl {
            doc::Inline::Text(t) => out.push_str(&html_escape(t)),
            doc::Inline::Code(c) => out.push_str(&format!("<code>{}</code>", html_escape(c))),
            doc::Inline::Bold(v) => {
                out.push_str(&format!("<strong>{}</strong>", inline_html(v, values)))
            }
            doc::Inline::Italic(v) => {
                out.push_str(&format!("<em>{}</em>", inline_html(v, values)))
            }
            doc::Inline::Link { text, href } => {
                out.push_str(&format!(
                    "<a href=\"{}\">{}</a>",
                    html_escape(href),
                    inline_html(text, values)
                ))
            }
            doc::Inline::Interp { name, thousands, .. } => {
                let raw = values.get(name).cloned().unwrap_or_else(|| "¿?".into());
                out.push_str(&format!(
                    "<span class=\"v\">{}</span>",
                    html_escape(&doc::present(&raw, *thousands))
                ));
            }
        }
    }
    out
}

fn render_html(
    docm: &doc::Document,
    values: &BTreeMap<String, String>,
    syn: &synth::Synthesis,
) -> String {
    let mut body = String::new();

    if let Some(t) = &docm.meta.title {
        body.push_str(&format!("<h1 class=\"doc\">{}</h1>\n", inline_html(t, values)));
    }
    let mut by: Vec<String> = Vec::new();
    if let Some(a) = &docm.meta.author {
        by.push(inline_html(a, values));
    }
    if let Some(d) = &docm.meta.date {
        by.push(inline_html(d, values));
    }
    if !by.is_empty() {
        body.push_str(&format!("<p class=\"byline\">{}</p>\n", by.join(" · ")));
    }

    for block in &docm.blocks {
        match block {
            doc::Block::Heading(h) => {
                let tag = format!("h{}", h.level + 1);
                body.push_str(&format!(
                    "<{0}>{1}</{0}>\n",
                    tag,
                    inline_html(&h.content, values)
                ));
            }
            doc::Block::Paragraph(p) => {
                body.push_str(&format!("<p>{}</p>\n", inline_html(&p.content, values)));
            }
            doc::Block::List(l) => {
                let tag = if l.ordered { "ol" } else { "ul" };
                body.push_str(&format!("<{tag}>\n"));
                for item in &l.items {
                    body.push_str(&format!("<li>{}</li>\n", inline_html(item, values)));
                }
                body.push_str(&format!("</{tag}>\n"));
            }
            doc::Block::Table(t) => {
                body.push_str("<table>\n<thead>\n<tr>");
                for (c, cell) in t.header.iter().enumerate() {
                    let al = match t.align.get(c).copied().unwrap_or(doc::Align::Left) {
                        doc::Align::Left => "",
                        doc::Align::Right => " class=\"r\"",
                        doc::Align::Center => " class=\"c\"",
                    };
                    body.push_str(&format!("<th{al}>{}</th>", inline_html(cell, values)));
                }
                body.push_str("</tr>\n</thead>\n<tbody>\n");
                for row in &t.rows {
                    body.push_str("<tr>");
                    for (c, cell) in row.iter().enumerate() {
                        let al = match t.align.get(c).copied().unwrap_or(doc::Align::Left) {
                            doc::Align::Left => "",
                            doc::Align::Right => " class=\"r\"",
                            doc::Align::Center => " class=\"c\"",
                        };
                        body.push_str(&format!("<td{al}>{}</td>", inline_html(cell, values)));
                    }
                    body.push_str("</tr>\n");
                }
                body.push_str("</tbody>\n</table>\n");
            }
            doc::Block::Calc(_) | doc::Block::Assert(_) => {}
        }
    }

    let contracts: Vec<String> = syn
        .contracts
        .iter()
        .map(|c| format!("<li><code>{}</code></li>", html_escape(&c.expr)))
        .collect();
    let vars: Vec<String> = syn
        .interps
        .iter()
        .map(|(name, _)| {
            format!(
                "<tr><td><code>{}</code></td><td>{}</td></tr>",
                html_escape(name),
                html_escape(values.get(name).map(|s| s.as_str()).unwrap_or("?")),
            )
        })
        .collect();

    format!(
        "<!doctype html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n\
<title>Documento verificable</title>\n<style>{}</style>\n</head>\n<body>\n\
<main>\n{}</main>\n\
<footer>\n<details><summary>Verificación (Durero 0.0.1 · Ábada rc.1)</summary>\n\
<p>Los valores de este documento no se transcribieron: fueron calculados y verificados por Ábada antes de componerse.</p>\n\
<table><thead><tr><th>valor</th><th>rénder exacto</th></tr></thead><tbody>{}</tbody></table>\n\
<p>Contratos editoriales (si alguno hubiera fallado, este documento no existiría):</p><ul>{}</ul>\n\
</details>\n</footer>\n</body>\n</html>\n",
        CSS,
        body,
        vars.join("\n"),
        contracts.join("\n"),
    )
}

const CSS: &str = r#"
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
code { font-family: ui-monospace, Consolas, monospace; font-size: .9em; background: #f0f0ee; padding: .05em .25em; border-radius: 3px; }
a { color: #1a4d8f; }
footer { max-width: 700px; margin: 2rem auto 0; padding: 0 1.5rem 4rem; font-size: .82rem; color: #555; font-family: ui-sans-serif, system-ui, sans-serif; }
details { border-top: 1px solid #ddd; padding: 1rem 0; }
summary { cursor: pointer; font-weight: 600; }
"#;
