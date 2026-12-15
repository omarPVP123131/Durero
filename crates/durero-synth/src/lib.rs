//! `durero-synth` — síntesis del módulo Ábada a partir del documento.
//!
//! Dialecto mixto (decisión de la conversación):
//!   · declaraciones Ábada literales: unit / type / const / function / property
//!   · azúcar de binding:  `nombre : Tipo = expr;`  →  function nombre() -> Tipo
//!   · cada `~~~assert~~~` se vuelve `_c_N() -> Boolean`.
//!
//! Además construye el **mapa de spans**: por cada línea del módulo .aba
//! sintetizado, la línea del `.dur` de la que proviene. `durero-verify` lo
//! usa para re-mapear los diagnósticos E0xxx al documento del autor.

use durero_doc::{AssertBlock, Block, CalcBlock, Document};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct Binding {
    pub name: String,
    pub ty: String,
    pub expr: String,
    pub dur_line: u32,
}

#[derive(Clone, Debug)]
pub struct Contract {
    pub n: usize,
    pub expr: String,
    pub fn_name: String,
    pub static_contract: bool,
    pub dur_line: u32,
}

#[derive(Clone, Debug)]
pub struct Synthesis {
    pub module: String,
    pub source: String,
    pub bindings: Vec<Binding>,
    /// nombres interpolados, con su línea en el .dur
    pub interps: Vec<(String, u32)>,
    pub contracts: Vec<Contract>,
    /// por cada línea (1-based) del `.aba` sintetizado: línea del `.dur`.
    /// 0 = línea de infraestructura (cabecera, separadores…).
    pub line_map: Vec<u32>,
}

pub const MODULE_NAME: &str = "documento_durero";

fn is_literal_decl(line: &str) -> bool {
    let t = line.trim_start();
    for kw in [
        "unit ", "type ", "const ", "function ", "export function ", "property ", "var ",
        "let ", "return ", "if ", "for ", "while ", "case ", "begin", "end ", "module ",
        "import ",
    ] {
        if t.starts_with(kw) {
            return true;
        }
    }
    false
}

fn try_sugar(line: &str) -> Option<(String, String, String)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with("--") || is_literal_decl(t) {
        return None;
    }
    let (lhs, rhs) = t.split_once('=')?;
    let (name, ty) = lhs.split_once(':')?;
    let name = name.trim();
    let ty = ty.trim();
    let expr = rhs.trim().trim_end_matches(';').trim();
    if !is_ident(name) || ty.is_empty() || expr.is_empty() {
        return None;
    }
    Some((name.to_string(), ty.to_string(), expr.to_string()))
}

fn is_ident(s: &str) -> bool {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    cs.all(|c| c.is_alphanumeric() || c == '_')
}

fn collect_zero_arg_fns(calc_sources: &[&str]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for src in calc_sources {
        let mut rest = *src;
        while let Some(pos) = rest.find("function ") {
            let after = &rest[pos + "function ".len()..];
            let name: String =
                after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let after_name = after[name.len()..].trim_start();
            if !after_name.starts_with('<') && after_name.starts_with("()") && is_ident(&name) {
                out.insert(name);
            }
            rest = &rest[pos + 1..];
        }
    }
    out
}

/// Traduce identificadores de funciones sin parámetros a llamadas `f()`.
fn call_transform(expr: &str, zero_arg: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(expr.len() + 8);
    let chars: Vec<char> = expr.chars().collect();
    let mut i = 0usize;
    let mut in_str = false;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            let is_call = j < chars.len() && chars[j] == '(';
            let prev = if start > 0 { Some(chars[start - 1]) } else { None };
            let is_attr = prev == Some('\'');
            let is_member = prev == Some('.');
            out.push_str(&ident);
            if zero_arg.contains(&ident) && !is_call && !is_attr && !is_member {
                out.push_str("()");
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn synthesize(doc: &Document) -> Synthesis {
    let mut calc_srcs: Vec<&str> = Vec::new();
    for b in &doc.blocks {
        if let Block::Calc(CalcBlock { src, .. }) = b {
            calc_srcs.push(src.as_str());
        }
    }
    let mut zero_arg = collect_zero_arg_fns(&calc_srcs);

    let mut lines: Vec<String> = Vec::new();
    let mut line_map: Vec<u32> = Vec::new();
    let push_line = |text: String, dur_line: u32, lines: &mut Vec<String>, line_map: &mut Vec<u32>| {
        lines.push(text);
        line_map.push(dur_line);
    };

    let mut bindings: Vec<Binding> = Vec::new();
    let mut interps: Vec<(String, u32)> = Vec::new();
    let mut contracts: Vec<Contract> = Vec::new();

    push_line("-- módulo sintetizado por Durero 0.0.1 (se regenera; no editar)".into(), 0, &mut lines, &mut line_map);
    push_line(format!("module {};", MODULE_NAME), 0, &mut lines, &mut line_map);
    push_line(String::new(), 0, &mut lines, &mut line_map);

    // 1) bloques de cálculo: líneas Ábada literales se copian con su línea;
    //    el azúcar se expande (4-5 líneas) mapeadas a la línea del binding.
    for block in &doc.blocks {
        if let Block::Calc(CalcBlock { lines: calc_lines, .. }) = block {
            for cl in calc_lines {
                let line = &cl.text;
                let t = line.trim();
                if t.is_empty() {
                    push_line(String::new(), cl.dur_line, &mut lines, &mut line_map);
                    continue;
                }
                if let Some((name, ty, expr)) = try_sugar(line) {
                    let expr_aba = call_transform(&expr, &zero_arg);
                    bindings.push(Binding {
                        name: name.clone(),
                        ty: ty.clone(),
                        expr: expr.clone(),
                        dur_line: cl.dur_line,
                    });
                    zero_arg.insert(name.clone());
                    push_line(format!("function {}() -> {} is", name, ty), cl.dur_line, &mut lines, &mut line_map);
                    push_line("begin".into(), cl.dur_line, &mut lines, &mut line_map);
                    push_line(format!("    return {};", expr_aba), cl.dur_line, &mut lines, &mut line_map);
                    push_line(format!("end {};", name), cl.dur_line, &mut lines, &mut line_map);
                    push_line(String::new(), cl.dur_line, &mut lines, &mut line_map);
                } else {
                    push_line(line.to_string(), cl.dur_line, &mut lines, &mut line_map);
                }
            }
            push_line(String::new(), 0, &mut lines, &mut line_map);
        }
    }

    // 2) interpolaciones (nombre, línea del .dur) en orden de aparición
    for block in &doc.blocks {
        if let Block::Paragraph(p) = block {
            for seg in &p.segments {
                if let durero_doc::Segment::Interp { name, span, .. } = seg {
                    if !interps.iter().any(|(n, _)| n == name) {
                        interps.push((name.clone(), span.line));
                    }
                }
            }
        }
    }

    // 3) aserciones → funciones Boolean, mapeadas a la línea del fence
    for block in &doc.blocks {
        if let Block::Assert(AssertBlock { expr, static_contract, span }) = block {
            let n = contracts.len();
            let fn_name = format!("_c_{}", n);
            let aba_expr = call_transform(&expr.replace("==", "="), &zero_arg);
            contracts.push(Contract {
                n,
                expr: expr.clone(),
                fn_name: fn_name.clone(),
                static_contract: *static_contract,
                dur_line: span.line,
            });
            push_line(format!("-- contrato editorial {}: {}", n, expr), span.line, &mut lines, &mut line_map);
            push_line(format!("export function {}() -> Boolean is", fn_name), span.line, &mut lines, &mut line_map);
            push_line("begin".into(), span.line, &mut lines, &mut line_map);
            push_line(format!("    return {};", aba_expr), span.line, &mut lines, &mut line_map);
            push_line(format!("end {};", fn_name), span.line, &mut lines, &mut line_map);
            push_line(String::new(), span.line, &mut lines, &mut line_map);
        }
    }

    Synthesis {
        module: MODULE_NAME.to_string(),
        source: lines.join("\n"),
        bindings,
        interps,
        contracts,
        line_map,
    }
}
