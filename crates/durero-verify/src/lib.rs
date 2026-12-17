//! `durero-verify` — la verificación del documento.
//!
//! 1. escribe el módulo sintetizado y lo pasa por Ábada in-process
//!    (`check_project` → `lower_module` → `ir::link::link`);
//! 2. **re-mapea los diagnósticos E0xxx al `.dur`**: cada diagnóstico de
//!    Ábada cita una línea del módulo sintetizado; el mapa de spans de
//!    `durero-synth` la traduce a la línea del documento del autor
//!    (`D01xx` con `--> archivo.dur:línea`);
//! 3. evalúa las interpolaciones (oráculo exacto) y los contratos
//!    editoriales (`D0210` si alguno es falso → bloqueo de salida).

use abada_checker::app::check;
use abada_checker::app::env::Env;
use abada_checker::app::link;
use abada_checker::domain::diag::Diagnostic;
use abada_checker::ir::interp::{self, Val};
use abada_checker::ir::lower::lower_module;
use abada_checker::ir::IrModule;
use durero_doc::Document;
use durero_synth::Synthesis;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Verified {
    pub values: BTreeMap<String, String>,
    pub contract_results: Vec<ContractResult>,
}

pub struct ContractResult {
    pub n: usize,
    pub name: Option<String>,
    pub expr: String,
    pub dur_line: u32,
    pub ok: bool,
}

pub enum VerifyOutcome {
    Ok(Verified),
    /// Ábada rechazó el módulo: diagnósticos ya re-mapeados al .dur.
    Rejected {
        diags: Vec<Diagnostic>,
        dur_lines: Vec<u32>,
        raw: String,
    },
    /// Un contrato editorial es falso → NO se emite.
    ContractViolated {
        results: Vec<ContractResult>,
    },
    /// Fallo de evaluación (interpolación inexistente, contrato no Boolean…)
    EvalError {
        code: &'static str,
        msg: String,
        dur_line: Option<u32>,
    },
}

/// Re-mapea el diagnóstico: sustituye la línea del módulo sintetizado por la
/// del `.dur` en el span y en el contexto renderizado.
fn remap(d: &Diagnostic, line_map: &[u32]) -> (Diagnostic, u32) {
    let mut out = d.clone();
    let mut dur_line = 0u32;
    if let Some(sp) = d.span {
        if sp.line >= 1 {
            let idx = (sp.line - 1) as usize;
            dur_line = line_map.get(idx).copied().unwrap_or(0);
        }
    }
    if let Some(sp) = out.span {
        // el span pasa a apuntar a la línea del .dur; se conserva la línea
        // original en la nota para depurar
        let mapped = if dur_line > 0 { dur_line } else { sp.line };
        out.span = Some(abada_checker::domain::diag::Span::new(mapped, sp.col));
    }
    (out, dur_line)
}

pub fn verify(doc: &Document, syn: &Synthesis, dur_path: &str, work_dir: &Path) -> VerifyOutcome {
    if let Err(e) = std::fs::create_dir_all(work_dir) {
        return VerifyOutcome::EvalError {
            code: "D0100",
            msg: format!("no se pudo crear {}: {}", work_dir.display(), e),
            dur_line: None,
        };
    }
    let aba_path = work_dir.join(format!("{}.aba", syn.module));
    if let Err(e) = std::fs::write(&aba_path, &syn.source) {
        return VerifyOutcome::EvalError {
            code: "D0100",
            msg: format!("no se pudo escribir el módulo sintetizado: {}", e),
            dur_line: None,
        };
    }

    // 1b) `import` de módulos de usuario: Ábada los busca como hermanos del
    // módulo principal (`<root>.aba` en el mismo directorio). El .dur vive en
    // otro sitio: se copian junto al módulo sintetizado los que existan
    // (si falta alguno, Ábada emite su E0100 con el nombre que falta).
    let dur_dir = Path::new(dur_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    for seg in imports_of(&syn.source) {
        let root = seg.split('.').next().unwrap_or(&seg);
        if root == "std" || root == syn.module {
            continue;
        }
        let src_path = dur_dir.join(format!("{}.aba", root));
        if let Ok(text) = std::fs::read_to_string(&src_path) {
            let _ = std::fs::write(work_dir.join(format!("{}.aba", root)), text);
        }
    }

    // 1) Ábada: check + lower + link
    let ir = match load_ir(&aba_path) {
        Ok(ir) => ir,
        Err(diags) => {
            let mut mapped = Vec::new();
            let mut lines = Vec::new();
            let mut raw = String::new();
            for d in &diags {
                let (md, dl) = remap(d, &syn.line_map);
                raw.push_str(&d.render());
                raw.push('\n');
                mapped.push(md);
                lines.push(dl);
            }
            return VerifyOutcome::Rejected {
                diags: mapped,
                dur_lines: lines,
                raw,
            };
        }
    };

    // 2) interpolaciones: const del IR (fmt_dec) o función sin parámetros
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    for (name, dur_line) in &syn.interps {
        if let Some((_, dv)) = ir.consts.iter().find(|(n, _)| n == name) {
            values.insert(name.clone(), abada_checker::ir::kernel::fmt_dec(dv.m, dv.s));
            continue;
        }
        match ir.find(name) {
            Some(f) if f.params.is_empty() => match interp::Interp::run_entry(&ir, name, &[]) {
                Ok(v) => {
                    let shown = match &v {
                        Val::ResOk(inner) => inner.show(),
                        other => other.show(),
                    };
                    values.insert(name.clone(), shown);
                }
                Err(e) => {
                    return VerifyOutcome::EvalError {
                        code: "D0110",
                        msg: format!(
                            "la interpolación {{{}}} no se pudo evaluar: {}",
                            name, e.msg
                        ),
                        dur_line: Some(*dur_line),
                    };
                }
            },
            Some(f) => {
                return VerifyOutcome::EvalError {
                    code: "D0111",
                    msg: format!(
                        "{{{}}} es una función con {} parámetro(s): no puede interpolarse",
                        name,
                        f.params.len()
                    ),
                    dur_line: Some(*dur_line),
                };
            }
            None => {
                return VerifyOutcome::EvalError {
                    code: "D0111",
                    msg: format!(
                        "{{{}}} no existe en el documento (no es const, binding ni función del bloque calc)",
                        name
                    ),
                    dur_line: Some(*dur_line),
                };
            }
        }
    }

    // 3) contratos editoriales
    let mut results: Vec<ContractResult> = Vec::new();
    for c in &syn.contracts {
        match interp::Interp::run_entry(&ir, &c.fn_name, &[]) {
            Ok(Val::Bool(ok)) => results.push(ContractResult {
                n: c.n,
                name: c.name.clone(),
                expr: c.expr.clone(),
                dur_line: c.dur_line,
                ok,
            }),
            Ok(other) => {
                return VerifyOutcome::EvalError {
                    code: "D0120",
                    msg: format!(
                        "el contrato {} no evalúa a Boolean (dio {})",
                        c.n,
                        other.show()
                    ),
                    dur_line: Some(c.dur_line),
                };
            }
            Err(e) => {
                return VerifyOutcome::EvalError {
                    code: "D0120",
                    msg: format!("el contrato {} falló al evaluar: {}", c.n, e.msg),
                    dur_line: Some(c.dur_line),
                };
            }
        }
    }
    if results.iter().any(|r| !r.ok) {
        return VerifyOutcome::ContractViolated { results };
    }

    let _ = doc;
    let _ = dur_path;
    VerifyOutcome::Ok(Verified {
        values,
        contract_results: results,
    })
}

/// `import a.b.*;` → ["a.b.*"] del módulo sintetizado.
fn imports_of(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in source.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("import ") {
            if let Some(seg) = rest.strip_suffix(';') {
                out.push(seg.trim().to_string());
            }
        }
    }
    out
}

fn load_ir(path: &Path) -> Result<IrModule, Vec<Diagnostic>> {
    let p = path.to_str().unwrap_or("");
    let project = link::discover(p).map_err(|e| vec![synthetic_diag(e)])?;
    let flat = link::flatten(&project.deps);
    let out = check::check_project(&project.main, &flat, false);
    if !out.ok {
        return Err(out.diags);
    }
    let env = check::project_env(&project.main, &flat).map_err(|d| vec![d])?;
    let main_ir = lower_module(&project.main, &env).map_err(|e| vec![synthetic_diag(e)])?;
    let mut dep_irs = Vec::new();
    for d in &flat {
        let e = Env::build(d).map_err(|dd| vec![dd])?;
        dep_irs.push(lower_module(d, &e).map_err(|e| vec![synthetic_diag(e)])?);
    }
    abada_checker::ir::link::link(main_ir, dep_irs).map_err(|e| vec![synthetic_diag(e)])
}

fn synthetic_diag(msg: String) -> Diagnostic {
    use abada_checker::domain::diag::{DiagCode, Diagnostic as D};
    D::new(DiagCode::E0100, msg).with_context("durero")
}

#[cfg(test)]
mod tests {
    use super::*;
    use durero_doc as doc;
    use durero_synth as synth;

    fn run(tag: &str, src: &str) -> VerifyOutcome {
        let d = doc::parse(src).unwrap();
        let syn = synth::synthesize(&d);
        // directorio propio por prueba: los tests corren en paralelo en el mismo proceso
        let wd =
            std::env::temp_dir().join(format!("durero-verify-test-{}-{}", std::process::id(), tag));
        verify(&d, &syn, "t.dur", &wd)
    }

    #[test]
    fn valores_y_contratos_verified() {
        let src = "title T\n\ncalc\ntype A = Decimal<3, 2> where 0.00 .. 100.00;\nconst a : A = 2.00;\nend\n\nEl valor {a}.\n\nassert positivo: a > 0.00\n";
        match run("ok", src) {
            VerifyOutcome::Ok(v) => {
                assert_eq!(v.values.get("a").map(|s| s.as_str()), Some("2.00"));
                assert_eq!(v.contract_results.len(), 1);
                assert!(v.contract_results[0].ok);
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            VerifyOutcome::Rejected { raw, .. } => panic!("rejected: {raw}"),
            _ => panic!("debió verificar"),
        }
    }

    #[test]
    fn contrato_falso_es_d0210() {
        let src = "title T\n\ncalc\ntype A = Decimal<3, 2> where 0.00 .. 100.00;\nconst a : A = 2.00;\nend\n\nassert falso: a > 5.00\n";
        match run("viol", src) {
            VerifyOutcome::ContractViolated { results } => {
                assert_eq!(results.len(), 1);
                assert_eq!(results[0].name.as_deref(), Some("falso"));
                assert!(!results[0].ok);
            }
            _ => panic!("debió violar el contrato"),
        }
    }
}
