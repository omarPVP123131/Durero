//! `durero-verify` — caso de uso de verificación y puerto hacia Ábada.
//!
//! El crate no importa tipos de Ábada: usa el ejecutable oficial mediante un
//! adaptador de proceso con protocolo JSON/CLI, traduce diagnósticos al `.dur`
//! y evalúa interpolaciones/contratos con el mismo motor que se empaqueta.

mod engine;

use durero_doc::{Block, Document, Inline};
use durero_synth::Synthesis;
pub use engine::EngineDiagnostic;
use engine::{AbadaEngine, CheckError};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub struct Verified {
    pub values: BTreeMap<String, String>,
    pub contract_results: Vec<ContractResult>,
    pub type_contract_results: Vec<TypeContractResult>,
    pub table_total_results: Vec<TableTotalResult>,
}

pub struct ContractResult {
    pub n: usize,
    pub name: Option<String>,
    pub expr: String,
    pub dur_line: u32,
    pub dur_col: u32,
    pub ok: bool,
}

#[derive(Debug)]
pub struct TypeContractResult {
    pub n: usize,
    pub target: String,
    pub expected_type: String,
    pub actual_shape: String,
    pub dur_line: u32,
    pub dur_col: u32,
    pub ok: bool,
}

#[derive(Clone, Debug)]
pub struct TableTotalResult {
    pub table: String,
    pub direction: String,
    pub index: usize,
    pub calculated: String,
    pub declared: String,
    pub dur_line: u32,
}

static NEXT_ABADA_WORKDIR: AtomicU64 = AtomicU64::new(0);

struct AbadaWorkdir(PathBuf);

impl AbadaWorkdir {
    fn create(root: &Path) -> Result<Self, String> {
        fs::create_dir_all(root)
            .map_err(|e| format!("no se pudo crear {}: {e}", root.display()))?;
        for _ in 0..100 {
            let sequence = NEXT_ABADA_WORKDIR.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!("abada-{}-{sequence}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("no se pudo crear {}: {e}", path.display())),
            }
        }
        Err("no se pudo asignar un directorio de trabajo único para Ábada".into())
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for AbadaWorkdir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub enum VerifyOutcome {
    Ok(Verified),
    /// Ábada rechazó el módulo: diagnósticos ya re-mapeados al `.dur`.
    Rejected {
        diags: Vec<EngineDiagnostic>,
        dur_lines: Vec<u32>,
        raw: String,
    },
    /// Un contrato editorial es falso → NO se emite; conserva los valores
    /// calculados para que `--trace-valores` pueda explicar el rechazo.
    ContractViolated {
        results: Vec<ContractResult>,
        values: BTreeMap<String, String>,
    },
    /// La forma de tipo observada no coincide con un `assert tipo`.
    TypeContractViolated {
        results: Vec<TypeContractResult>,
    },
    /// Fallo de evaluación o del adaptador de ejecución.
    EvalError {
        code: &'static str,
        msg: String,
        dur_line: Option<u32>,
    },
}

pub fn verify(doc: &Document, syn: &Synthesis, dur_path: &str, work_dir: &Path) -> VerifyOutcome {
    if let Some(error) = syn.string_predicate_errors.first() {
        return eval_error("D0120", error.message.clone(), Some(error.dur_line));
    }
    let _workdir = match AbadaWorkdir::create(work_dir) {
        Ok(workdir) => workdir,
        Err(e) => return eval_error("D0100", e, None),
    };
    let work_dir = _workdir.path();

    let mut source = syn.source.clone();
    let mut line_map = syn.line_map.clone();
    let getters = append_constant_getters(&mut source, &mut line_map, syn);
    let aba_path = work_dir.join(format!("{}.aba", syn.module));
    if let Err(e) = fs::write(&aba_path, &source) {
        return eval_error(
            "D0100",
            format!("no se pudo escribir el módulo sintetizado: {e}"),
            None,
        );
    }
    let imported_sources = match copy_imports(&source, &syn.module, dur_path, work_dir) {
        Ok(imports) => imports,
        Err(e) => return eval_error("D0100", e, None),
    };

    let engine = match AbadaEngine::discover() {
        Ok(engine) => engine,
        Err(e) => return eval_error("D0100", e, None),
    };
    match engine.check(&aba_path, work_dir) {
        Ok(()) => {}
        Err(CheckError::Engine(e)) => return eval_error("D0100", e, None),
        Err(CheckError::Rejected(mut diags)) => {
            let mut dur_lines = Vec::with_capacity(diags.len());
            for diagnostic in &mut diags {
                if remap_imported_diagnostic(diagnostic, &imported_sources) {
                    // 0 indica a la CLI que conserve el span nativo del `.aba`.
                    dur_lines.push(0);
                    continue;
                }
                let parser_span = nested_parser_span(&diagnostic.detail);
                let original = diagnostic
                    .line
                    .or_else(|| parser_span.map(|(line, _)| line))
                    .unwrap_or(0);
                if diagnostic.line.is_none() {
                    if let Some((_, col)) = parser_span {
                        diagnostic.col = Some(col);
                        if diagnostic.context.is_empty() {
                            diagnostic.context = syn.module.clone();
                        }
                    }
                }
                let line = original
                    .checked_sub(1)
                    .and_then(|i| line_map.get(i as usize).copied())
                    .unwrap_or(0);
                diagnostic.line = (line > 0).then_some(line);
                dur_lines.push(line);
            }
            let raw = format_diagnostics(&diags);
            return VerifyOutcome::Rejected {
                diags,
                dur_lines,
                raw,
            };
        }
    }

    let functions = match engine.functions(&aba_path, work_dir) {
        Ok(functions) => functions,
        Err(e) => return eval_error("D0100", e, None),
    };

    let mut type_results = Vec::with_capacity(syn.type_contracts.len());
    for contract in &syn.type_contracts {
        let expected_shape = match decimal_type_shape(&contract.expected_type) {
            Some(shape) => shape,
            None => {
                return eval_error(
                    "D0121",
                    format!(
                    "el contrato de tipo {} requiere una forma Decimal<precisión, escala> válida",
                    contract.n
                ),
                    Some(contract.dur_line),
                )
            }
        };
        if !valid_identifier(&contract.target) {
            return eval_error(
                "D0121",
                format!(
                    "el destino del contrato de tipo {} debe ser un identificador",
                    contract.n
                ),
                Some(contract.dur_line),
            );
        }
        let function_name = getters.get(&contract.target).unwrap_or(&contract.target);
        let info = match functions.get(function_name) {
            Some(info) if info.arity == 0 => info,
            Some(info) => {
                return eval_error(
                    "D0121",
                    format!(
                        "el destino {} del contrato de tipo requiere {} argumentos",
                        contract.target, info.arity
                    ),
                    Some(contract.dur_line),
                )
            }
            None => {
                return eval_error(
                    "D0121",
                    format!(
                        "el destino {} del contrato de tipo no existe o no tiene tipo exportado",
                        contract.target
                    ),
                    Some(contract.dur_line),
                )
            }
        };
        type_results.push(TypeContractResult {
            n: contract.n,
            target: contract.target.clone(),
            expected_type: contract.expected_type.clone(),
            actual_shape: info.return_shape.clone(),
            dur_line: contract.dur_line,
            dur_col: contract.dur_col,
            ok: info.return_shape == expected_shape,
        });
    }
    if type_results.iter().any(|result| !result.ok) {
        return VerifyOutcome::TypeContractViolated {
            results: type_results,
        };
    }

    let mut values = BTreeMap::new();
    for interpolation in &syn.interps {
        let name = interpolation.name.as_str();
        let dur_line = interpolation.dur_line;
        let function_name = if let Some(getter) = getters.get(name) {
            getter.clone()
        } else if let Some(info) = functions.get(name) {
            if info.arity != 0 {
                return eval_error(
                    "D0111",
                    format!(
                        "{{{name}}} es una función con {} parámetro(s): no puede interpolarse",
                        info.arity
                    ),
                    Some(dur_line),
                );
            }
            name.to_owned()
        } else {
            return eval_error("D0111", format!("{{{name}}} no existe en el documento (no es const, binding ni función del bloque calc)"), Some(dur_line));
        };
        let info = match functions.get(&function_name) {
            Some(info) => info,
            None => {
                return eval_error(
                    "D0100",
                    format!("Ábada no publicó el getter sintetizado {function_name}"),
                    Some(dur_line),
                )
            }
        };
        let value = match engine.execute(&aba_path, &function_name, work_dir) {
            Ok(value) => value,
            Err(e) => {
                return eval_error(
                    "D0110",
                    format!("la interpolación {{{name}}} no se pudo evaluar: {e}"),
                    Some(dur_line),
                )
            }
        };
        values.insert(name.to_owned(), unwrap_ok_result(value, &info.return_shape));
    }

    let mut results = Vec::with_capacity(syn.contracts.len());
    for contract in &syn.contracts {
        let info = match functions.get(&contract.fn_name) {
            Some(info) if info.arity == 0 => info,
            Some(info) => {
                return eval_error(
                    "D0120",
                    format!(
                        "el contrato {} requiere {} argumentos",
                        contract.n, info.arity
                    ),
                    Some(contract.dur_line),
                )
            }
            None => {
                return eval_error(
                    "D0120",
                    format!(
                        "Ábada no encontró el contrato sintetizado {}",
                        contract.fn_name
                    ),
                    Some(contract.dur_line),
                )
            }
        };
        let value = match engine.execute(&aba_path, &contract.fn_name, work_dir) {
            Ok(value) => value,
            Err(e) => {
                return eval_error(
                    "D0120",
                    format!("el contrato {} falló al evaluar: {e}", contract.n),
                    Some(contract.dur_line),
                )
            }
        };
        match value.as_str() {
            "true" => results.push(ContractResult {
                n: contract.n,
                name: contract.name.clone(),
                expr: contract.expr.clone(),
                dur_line: contract.dur_line,
                dur_col: contract.dur_col,
                ok: true,
            }),
            "false" => results.push(ContractResult {
                n: contract.n,
                name: contract.name.clone(),
                expr: contract.expr.clone(),
                dur_line: contract.dur_line,
                dur_col: contract.dur_col,
                ok: false,
            }),
            other => {
                return eval_error(
                    "D0120",
                    format!(
                        "el contrato {} no evalúa a Boolean (dio {})",
                        contract.n, other
                    ),
                    Some(contract.dur_line),
                )
            }
        }
        let _ = info;
    }
    if results.iter().any(|result| !result.ok) {
        return VerifyOutcome::ContractViolated { results, values };
    }

    let table_total_results = match check_table_totals(doc, &values) {
        Ok(results) => results,
        Err(error) => return eval_error(error.code, error.message, Some(error.dur_line)),
    };

    VerifyOutcome::Ok(Verified {
        values,
        contract_results: results,
        type_contract_results: type_results,
        table_total_results,
    })
}

struct TableTotalError {
    code: &'static str,
    message: String,
    dur_line: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExactDecimal {
    coefficient: i128,
    scale: u32,
}

impl ExactDecimal {
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let (negative, unsigned) = match text.as_bytes()[0] {
            b'-' => (true, &text[1..]),
            b'+' => (false, &text[1..]),
            _ => (false, text),
        };
        let mut parts = unsigned.split('.');
        let whole = parts.next()?;
        let fractional = parts.next();
        if parts.next().is_some()
            || whole.is_empty()
            || !whole.bytes().all(|byte| byte.is_ascii_digit())
            || fractional.is_some_and(|part| {
                part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit())
            })
        {
            return None;
        }
        let scale = fractional.map_or(0, |part| part.len() as u32);
        let mut digits = String::with_capacity(whole.len() + scale as usize);
        digits.push_str(whole);
        if let Some(fractional) = fractional {
            digits.push_str(fractional);
        }
        let mut coefficient = digits.parse::<i128>().ok()?;
        if negative {
            coefficient = coefficient.checked_neg()?;
        }
        Some(Self { coefficient, scale })
    }

    fn add(self, other: Self) -> Option<Self> {
        let scale = self.scale.max(other.scale);
        let left = self.coefficient.checked_mul(pow10(scale - self.scale)?)?;
        let right = other.coefficient.checked_mul(pow10(scale - other.scale)?)?;
        Some(Self {
            coefficient: left.checked_add(right)?,
            scale,
        })
    }

    fn equivalent(mut self, mut other: Self) -> bool {
        while self.scale > 0 && self.coefficient % 10 == 0 {
            self.coefficient /= 10;
            self.scale -= 1;
        }
        while other.scale > 0 && other.coefficient % 10 == 0 {
            other.coefficient /= 10;
            other.scale -= 1;
        }
        self == other
    }

    fn display(self) -> String {
        let negative = self.coefficient < 0;
        let digits = self.coefficient.unsigned_abs().to_string();
        if self.scale == 0 {
            return format!("{}{}", if negative { "-" } else { "" }, digits);
        }
        let scale = self.scale as usize;
        let padded = if digits.len() <= scale {
            format!("{}{}", "0".repeat(scale + 1 - digits.len()), digits)
        } else {
            digits
        };
        let split = padded.len() - scale;
        let whole = &padded[..split];
        let fractional = padded[split..].trim_end_matches('0');
        let sign = if negative { "-" } else { "" };
        if fractional.is_empty() {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}.{fractional}")
        }
    }
}

fn pow10(exponent: u32) -> Option<i128> {
    (0..exponent).try_fold(1_i128, |value, _| value.checked_mul(10))
}

fn cell_text(cell: &[Inline], values: &BTreeMap<String, String>) -> Option<String> {
    fn append(
        inlines: &[Inline],
        values: &BTreeMap<String, String>,
        output: &mut String,
    ) -> Option<()> {
        for inline in inlines {
            match inline {
                Inline::Text(text) | Inline::Code(text) => output.push_str(text),
                Inline::Bold(children) | Inline::Italic(children) => {
                    append(children, values, output)?;
                }
                Inline::Link { text, .. } => append(text, values, output)?,
                Inline::Interp { name, .. } => output.push_str(values.get(name)?),
                Inline::Ref { .. }
                | Inline::Math { .. }
                | Inline::Footnote { .. }
                | Inline::Cite { .. } => return None,
            }
        }
        Some(())
    }

    let mut output = String::new();
    append(cell, values, &mut output)?;
    Some(output.trim().to_owned())
}

fn table_total_error(table_label: &str, message: String, line: u32) -> TableTotalError {
    TableTotalError {
        code: "D0122",
        message: format!("{table_label}: {message}"),
        dur_line: line,
    }
}

fn check_table_totals(
    doc: &Document,
    values: &BTreeMap<String, String>,
) -> Result<Vec<TableTotalResult>, TableTotalError> {
    let mut results = Vec::new();
    let mut table_ordinal = 0usize;
    for block in &doc.blocks {
        let Block::Table(table) = block else {
            continue;
        };
        table_ordinal += 1;
        let label = table
            .number
            .as_ref()
            .map(|number| format!("Tabla {number}"))
            .unwrap_or_else(|| format!("tabla {table_ordinal}"));
        let total_columns: Vec<usize> = table
            .header
            .iter()
            .enumerate()
            .filter_map(|(index, cell)| {
                cell_text(cell, values)
                    .filter(|text| text.trim().eq_ignore_ascii_case("Total"))
                    .map(|_| index)
            })
            .collect();

        // Un encabezado `Total` señala una suma horizontal por cada fila.
        if total_columns.len() > 1 {
            return Err(table_total_error(
                &label,
                "solo puede haber una columna con encabezado `Total`".into(),
                table.span.line,
            ));
        }
        for &total_column in &total_columns {
            if total_column <= 1 {
                return Err(table_total_error(
                    &label,
                    "la columna `Total` requiere una etiqueta y al menos una columna sumable antes de ella".into(),
                    table.span.line,
                ));
            }
            for (row_index, row) in table.rows.iter().enumerate() {
                let total_text = cell_text(&row[total_column], values).ok_or_else(|| {
                    table_total_error(
                        &label,
                        format!("fila {}, celda Total no evaluable", row_index + 1),
                        table.span.line,
                    )
                })?;
                let total = ExactDecimal::parse(&total_text).ok_or_else(|| {
                    table_total_error(
                        &label,
                        format!(
                            "fila {}, `Total` no es un decimal: `{total_text}`",
                            row_index + 1
                        ),
                        table.span.line,
                    )
                })?;
                let mut sum = ExactDecimal {
                    coefficient: 0,
                    scale: 0,
                };
                for (column, cell) in row.iter().enumerate().take(total_column).skip(1) {
                    let text = cell_text(cell, values).ok_or_else(|| {
                        table_total_error(
                            &label,
                            format!(
                                "fila {}, columna {} no evaluable",
                                row_index + 1,
                                column + 1
                            ),
                            table.span.line,
                        )
                    })?;
                    let value = ExactDecimal::parse(&text).ok_or_else(|| {
                        table_total_error(
                            &label,
                            format!(
                                "fila {}, columna {} no es un decimal: `{text}`",
                                row_index + 1,
                                column + 1
                            ),
                            table.span.line,
                        )
                    })?;
                    sum = sum.add(value).ok_or_else(|| {
                        table_total_error(
                            &label,
                            "la suma excede el rango decimal exacto admitido".into(),
                            table.span.line,
                        )
                    })?;
                }
                if !sum.equivalent(total) {
                    return Err(TableTotalError {
                        code: "D0212",
                        message: format!(
                            "{label}: suma de fila {} incorrecta; se esperaba {} y la celda `Total` contiene {}",
                            row_index + 1,
                            sum.display(),
                            total.display()
                        ),
                        dur_line: table.span.line,
                    });
                }
                results.push(TableTotalResult {
                    table: label.clone(),
                    direction: "fila".into(),
                    index: row_index + 1,
                    calculated: sum.display(),
                    declared: total.display(),
                    dur_line: table.span.line,
                });
            }
        }

        // Una fila final cuyo primer rótulo sea `Total` señala sumas verticales.
        if let Some((row_index, total_row)) = table.rows.iter().enumerate().last() {
            let row_label = total_row
                .first()
                .and_then(|cell| cell_text(cell, values))
                .unwrap_or_default();
            if row_label.eq_ignore_ascii_case("Total") {
                for column in 1..table.header.len() {
                    let total_text = cell_text(&total_row[column], values).ok_or_else(|| {
                        table_total_error(
                            &label,
                            format!("fila Total, columna {} no evaluable", column + 1),
                            table.span.line,
                        )
                    })?;
                    let Some(total) = ExactDecimal::parse(&total_text) else {
                        // Las columnas de texto pueden quedar vacías en la fila Total.
                        continue;
                    };
                    let mut sum = ExactDecimal {
                        coefficient: 0,
                        scale: 0,
                    };
                    for (data_row_index, row) in table.rows[..row_index].iter().enumerate() {
                        let text = cell_text(&row[column], values).ok_or_else(|| {
                            table_total_error(
                                &label,
                                format!(
                                    "fila {}, columna {} no evaluable",
                                    data_row_index + 1,
                                    column + 1
                                ),
                                table.span.line,
                            )
                        })?;
                        let value = ExactDecimal::parse(&text).ok_or_else(|| {
                            table_total_error(
                                &label,
                                format!(
                                    "fila {}, columna {} no es un decimal: `{text}`",
                                    data_row_index + 1,
                                    column + 1
                                ),
                                table.span.line,
                            )
                        })?;
                        sum = sum.add(value).ok_or_else(|| {
                            table_total_error(
                                &label,
                                "la suma excede el rango decimal exacto admitido".into(),
                                table.span.line,
                            )
                        })?;
                    }
                    if !sum.equivalent(total) {
                        return Err(TableTotalError {
                            code: "D0212",
                            message: format!(
                                "{label}: suma de columna {} incorrecta; se esperaba {} y la fila `Total` contiene {}",
                                column + 1,
                                sum.display(),
                                total.display()
                            ),
                            dur_line: table.span.line,
                        });
                    }
                    results.push(TableTotalResult {
                        table: label.clone(),
                        direction: "columna".into(),
                        index: column + 1,
                        calculated: sum.display(),
                        declared: total.display(),
                        dur_line: table.span.line,
                    });
                }
            }
        }
    }
    Ok(results)
}

fn eval_error(code: &'static str, msg: String, dur_line: Option<u32>) -> VerifyOutcome {
    VerifyOutcome::EvalError {
        code,
        msg,
        dur_line,
    }
}

fn format_diagnostics(diags: &[EngineDiagnostic]) -> String {
    diags
        .iter()
        .map(EngineDiagnostic::render)
        .collect::<Vec<_>>()
        .join("\n")
}

fn unwrap_ok_result(value: String, return_shape: &str) -> String {
    if !return_shape.starts_with("res(") && !return_shape.starts_with("resmat(") {
        return value;
    }
    let Some(inner) = value.strip_prefix("Ok(").and_then(|s| s.strip_suffix(')')) else {
        return value;
    };
    inner.to_owned()
}

struct ImportedSource {
    original: PathBuf,
    copied: PathBuf,
}

/// Conserva la API local: `import a.b.*;` busca `a.aba` junto al `.dur`.
/// Devuelve el vínculo entre cada copia temporal y su fuente para reubicar
/// diagnósticos de Ábada sin mostrar rutas de workdir que se borran al salir.
fn copy_imports(
    source: &str,
    module: &str,
    dur_path: &str,
    work_dir: &Path,
) -> Result<Vec<ImportedSource>, String> {
    let dur_dir = Path::new(dur_path)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut copied = Vec::new();
    for import in imports_of(source) {
        let root = import.split('.').next().unwrap_or(&import);
        if root == "std" || root == module {
            continue;
        }
        let src = dur_dir.join(format!("{root}.aba"));
        if src.is_file() {
            let text = fs::read_to_string(&src).map_err(|e| {
                format!("no se pudo leer el módulo importado {}: {e}", src.display())
            })?;
            let destination = work_dir.join(format!("{root}.aba"));
            fs::write(&destination, text).map_err(|e| {
                format!(
                    "no se pudo copiar el módulo importado {}: {e}",
                    src.display()
                )
            })?;
            copied.push(ImportedSource {
                original: src,
                copied: destination,
            });
        }
    }
    Ok(copied)
}

fn remap_imported_diagnostic(
    diagnostic: &mut EngineDiagnostic,
    imported_sources: &[ImportedSource],
) -> bool {
    let Some(imported) = imported_sources.iter().find(|imported| {
        diagnostic
            .detail
            .contains(&imported.copied.to_string_lossy().to_string())
    }) else {
        return false;
    };

    let copied = imported.copied.to_string_lossy();
    let original = imported.original.to_string_lossy().into_owned();
    diagnostic.detail = diagnostic.detail.replace(copied.as_ref(), &original);
    diagnostic.context = original;
    if let Some((line, col)) = nested_parser_span(&diagnostic.detail) {
        diagnostic.line = Some(line);
        diagnostic.col = Some(col);
    }
    true
}

fn nested_parser_span(detail: &str) -> Option<(u32, u32)> {
    for line in detail.lines() {
        let Some(span) = line.trim().strip_prefix("--> parser:") else {
            continue;
        };
        let (line, col) = span.split_once(':')?;
        let line = line.parse().ok()?;
        let col = col.split_whitespace().next()?.parse().ok()?;
        return Some((line, col));
    }
    None
}

fn imports_of(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("import ") {
            if let Some(import) = rest.strip_suffix(';') {
                let import = import.trim().to_owned();
                if !out.contains(&import) {
                    out.push(import);
                }
            }
        }
    }
    out
}

/// Añade wrappers tipados para las constantes interpoladas. El CLI upstream
/// ejecuta funciones, no constantes; el getter permite conservar el valor
/// exacto que antes se leía del IR in-process.
fn append_constant_getters(
    source: &mut String,
    line_map: &mut Vec<u32>,
    syn: &Synthesis,
) -> BTreeMap<String, String> {
    let constants = constant_types(&syn.source);
    let mut requested: Vec<(String, u32)> = syn
        .interps
        .iter()
        .map(|interp| (interp.name.clone(), interp.dur_line))
        .collect();
    for contract in &syn.type_contracts {
        if !requested.iter().any(|(name, _)| name == &contract.target) {
            requested.push((contract.target.clone(), contract.dur_line));
        }
    }
    let mut getters = BTreeMap::new();
    let mut added = Vec::new();
    for (index, (name, dur_line)) in requested.iter().enumerate() {
        let Some(ty) = constants.get(name) else {
            continue;
        };
        let mut suffix = index;
        let mut function = format!("_durero_value_{suffix}");
        while source.contains(&function) {
            suffix += syn.interps.len().max(1);
            function = format!("_durero_value_{suffix}");
        }
        added.push((function.clone(), name.clone(), ty.clone(), *dur_line));
        getters.insert(name.clone(), function);
    }
    for (function, name, ty, dur_line) in added {
        let lines = [
            format!("export function {function}() -> {ty} is"),
            "begin".to_owned(),
            format!("    return {name};"),
            format!("end {function};"),
            String::new(),
        ];
        if !source.ends_with('\n') {
            source.push('\n');
        }
        for line in lines {
            source.push_str(&line);
            source.push('\n');
            line_map.push(dur_line);
        }
    }
    getters
}

fn constant_types(source: &str) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    let mut statement = String::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if statement.is_empty() {
            if !trimmed.starts_with("const ") {
                continue;
            }
            statement.push_str(trimmed);
        } else {
            statement.push(' ');
            statement.push_str(trimmed);
        }
        let Some(end) = statement.find(';') else {
            continue;
        };
        let declaration = &statement[..end];
        if let Some(rest) = declaration.strip_prefix("const ") {
            if let Some((name, typed)) = rest.split_once(':') {
                if let Some((ty, _value)) = typed.split_once('=') {
                    let name = name.trim();
                    let ty = ty.trim();
                    if valid_identifier(name) && !ty.is_empty() {
                        result.insert(name.to_owned(), ty.to_owned());
                    }
                }
            }
        }
        statement.clear();
    }
    result
}

fn valid_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c == '_' || c.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric())
}

/// Ábada expone Decimal<precisión, escala> como forma escalar por escala;
/// no incluye la precisión ni las cotas/unidades en el shape JSON.
fn decimal_type_shape(ty: &str) -> Option<String> {
    let inner = ty.trim().strip_prefix("Decimal<")?.strip_suffix('>')?;
    let (precision, scale) = inner.split_once(',')?;
    let precision: u32 = precision.trim().parse().ok()?;
    let scale: u32 = scale.trim().parse().ok()?;
    if precision == 0 || scale > precision {
        return None;
    }
    Some(format!("esc(s={scale})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use durero_doc as doc;
    use durero_synth as synth;

    fn source_and_synthesis(src: &str) -> (Document, Synthesis) {
        let document = doc::parse(src).unwrap();
        let synthesis = synth::synthesize(&document);
        (document, synthesis)
    }

    #[test]
    fn genera_getters_para_constantes_con_tipos_y_mapa_de_lineas() {
        let src = "title T\n\ncalc\ntype A = Decimal<3, 2> where 0.00 .. 100.00;\nconst a : A = 2.00;\nend\n\nEl valor {a}.\n";
        let (doc, mut syn) = source_and_synthesis(src);
        let mut module = syn.source.clone();
        let mut lines = syn.line_map.clone();
        let getters = append_constant_getters(&mut module, &mut lines, &syn);
        let getter = getters.get("a").unwrap();
        assert!(module.contains(&format!("export function {getter}() -> A is")));
        assert!(module.contains("return a;"));
        assert!(lines.len() >= module.lines().count());
        let _ = (&mut syn, doc);
    }

    #[test]
    fn constant_scanner_supports_multiline_declarations() {
        let types = constant_types("const amount : Decimal<8, 2>\n  = 12.00;\n");
        assert_eq!(
            types.get("amount").map(String::as_str),
            Some("Decimal<8, 2>")
        );
    }

    #[test]
    fn imports_deduplicate_and_ignore_std() {
        let imports =
            imports_of("import std.stat.*;\nimport finance.tax.*;\nimport finance.tax.*;\n");
        assert_eq!(imports, ["std.stat.*", "finance.tax.*"]);
    }

    #[test]
    fn result_unwrap_only_for_result_shapes() {
        assert_eq!(unwrap_ok_result("Ok(2.50)".into(), "res(s=2)"), "2.50");
        assert_eq!(unwrap_ok_result("Ok(2.50)".into(), "cstr"), "Ok(2.50)");
        assert_eq!(
            unwrap_ok_result("Err(E0601)".into(), "res(s=2)"),
            "Err(E0601)"
        );
    }

    fn verify_fixture(tag: &str, src: &str) -> VerifyOutcome {
        let (document, synthesis) = source_and_synthesis(src);
        let work = std::env::temp_dir().join(format!(
            "durero-verify-adapter-{}-{tag}",
            std::process::id()
        ));
        let outcome = verify(&document, &synthesis, "t.dur", &work);
        let _ = fs::remove_dir_all(work);
        outcome
    }

    #[test]
    fn process_adapter_evaluates_literal_string_predicates_in_contracts() {
        let src = r#"title T

assert
longitud: len("áé") = 2
subcadena: contiene("Durero", "rero")
end
"#;
        match verify_fixture("string-predicates", src) {
            VerifyOutcome::Ok(result) => {
                assert_eq!(result.contract_results.len(), 2);
                assert!(result.contract_results.iter().all(|contract| contract.ok));
                assert_eq!(result.contract_results[0].name.as_deref(), Some("longitud"));
                assert_eq!(
                    result.contract_results[1].name.as_deref(),
                    Some("subcadena")
                );
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            VerifyOutcome::Rejected { raw, .. } => panic!("rejected: {raw}"),
            other => panic!(
                "los predicados de texto literales debieron ser verdaderos: {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn malformed_string_predicate_reports_d0120_at_assert_line() {
        let src = r#"title T

assert texto: contiene("Durero")
"#;
        match verify_fixture("string-predicate-invalid", src) {
            VerifyOutcome::EvalError {
                code,
                msg,
                dur_line,
            } => {
                assert_eq!(code, "D0120");
                assert!(msg.contains("dos literales"));
                assert_eq!(dur_line, Some(3));
            }
            _ => panic!("la aridad incorrecta debe producir D0120"),
        }
    }

    #[test]
    fn table_row_sum_validates_interpolated_exact_values() {
        let src = r#"title T

calc
type N = Decimal<4, 2> where 0.00 .. 99.99;
const a : N = 2.10;
const b : N = 3.00;
const total : N = 5.10;
end

table
Concepto | A | B | Total
:--- | ---: | ---: | ---:
Uno | {a} | {b} | {total}
end
"#;
        match verify_fixture("table-row-sum", src) {
            VerifyOutcome::Ok(result) => {
                assert_eq!(result.values.get("a").map(String::as_str), Some("2.10"));
                assert_eq!(result.table_total_results.len(), 1);
                assert_eq!(result.table_total_results[0].direction, "fila");
                assert_eq!(result.table_total_results[0].calculated, "5.1");
                assert_eq!(result.table_total_results[0].declared, "5.1");
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            VerifyOutcome::Rejected { raw, .. } => panic!("rejected: {raw}"),
            other => panic!(
                "la suma horizontal válida se rechazó: {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn table_column_sum_validates_bottom_total_row() {
        let src = r#"title T

table
Producto | Enero | Febrero
:--- | ---: | ---:
Uno | 2.10 | 3
Dos | 4 | 5.00
Total | 6.10 | 8
end
"#;
        match verify_fixture("table-column-sum", src) {
            VerifyOutcome::Ok(result) => {
                assert_eq!(result.table_total_results.len(), 2);
                assert!(result
                    .table_total_results
                    .iter()
                    .all(|total| total.direction == "columna"));
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            VerifyOutcome::Rejected { raw, .. } => panic!("rejected: {raw}"),
            other => panic!(
                "la suma vertical válida se rechazó: {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn table_total_mismatch_reports_d0212_and_table_span() {
        let src = r#"title T

table
Concepto | A | B | Total
:--- | ---: | ---: | ---:
Uno | 2 | 3 | 6
end
"#;
        match verify_fixture("table-row-sum-bad", src) {
            VerifyOutcome::EvalError {
                code,
                msg,
                dur_line,
            } => {
                assert_eq!(code, "D0212");
                assert!(msg.contains("suma de fila 1 incorrecta"));
                assert_eq!(dur_line, Some(3));
            }
            other => panic!(
                "la suma incorrecta debía emitir D0212: {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn table_total_rejects_non_numeric_sum_cells_with_d0122() {
        let src = r#"title T

table
Concepto | A | Total
:--- | ---: | ---:
Uno | N/D | 5
end
"#;
        match verify_fixture("table-row-sum-nonnumeric", src) {
            VerifyOutcome::EvalError {
                code,
                msg,
                dur_line,
            } => {
                assert_eq!(code, "D0122");
                assert!(msg.contains("no es un decimal"));
                assert_eq!(dur_line, Some(3));
            }
            other => panic!(
                "la celda no numérica debía producir D0122: {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn ordinary_table_without_total_markers_is_not_checked() {
        let src = r#"title T

table
Concepto | Estado
:--- | :---
Uno | pendiente
end
"#;
        match verify_fixture("table-no-total-marker", src) {
            VerifyOutcome::Ok(_) => {}
            other => panic!(
                "una tabla sin marcador Total no debe inferir sumas: {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn process_adapter_evaluates_constant_and_contract() {
        let src = "title T\n\ncalc\ntype A = Decimal<3, 2> where 0.00 .. 100.00;\nconst a : A = 2.00;\nend\n\nEl valor {a}.\n\nassert positivo: a > 0.00\n";
        match verify_fixture("ok", src) {
            VerifyOutcome::Ok(result) => {
                assert_eq!(result.values.get("a").map(String::as_str), Some("2.00"));
                assert_eq!(result.contract_results.len(), 1);
                assert!(result.contract_results[0].ok);
                assert_eq!(result.contract_results[0].dur_col, 1);
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            VerifyOutcome::Rejected { raw, .. } => panic!("rejected: {raw}"),
            VerifyOutcome::ContractViolated { .. } => panic!("contrato inesperadamente falso"),
            VerifyOutcome::TypeContractViolated { .. } => {
                panic!("contrato de tipo inesperadamente falso")
            }
        }
    }

    #[test]
    fn type_contract_checks_decimal_shape_of_constant_and_function() {
        let src = "title T\n\ncalc\ntype Money = Decimal<14, 2> where 0.00 .. 999999999999.99;\nconst x : Money = 1.25;\nexport function total() -> Money is\nbegin\n    return x;\nend total;\nend\n\nassert tipo: x : Decimal<14,2>\nassert tipo: total : Decimal<8, 2>\n";
        match verify_fixture("type-ok", src) {
            VerifyOutcome::Ok(result) => {
                assert!(result.contract_results.is_empty());
                assert_eq!(result.type_contract_results.len(), 2);
                assert!(result
                    .type_contract_results
                    .iter()
                    .all(|contract| contract.ok));
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            VerifyOutcome::Rejected { raw, .. } => panic!("rejected: {raw}"),
            VerifyOutcome::ContractViolated { .. } => panic!("contrato boolean inesperado"),
            VerifyOutcome::TypeContractViolated { results } => {
                panic!("type contract failed: {results:?}")
            }
        }
    }

    #[test]
    fn type_contract_rejects_a_different_decimal_scale() {
        let src = "title T\n\ncalc\ntype Money = Decimal<14, 2> where 0.00 .. 999999999999.99;\nconst x : Money = 1.25;\nend\n\nassert tipo: x : Decimal<14,3>\n";
        match verify_fixture("type-bad", src) {
            VerifyOutcome::TypeContractViolated { results } => {
                assert_eq!(results.len(), 1);
                assert_eq!(results[0].expected_type, "Decimal<14,3>");
                assert_eq!(results[0].actual_shape, "esc(s=2)");
                assert!(!results[0].ok);
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            other => panic!(
                "se esperaba una infracción de tipo, se obtuvo {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn process_adapter_rejects_and_remaps_diagnostics() {
        let src = "title T\n\ncalc\ntype A = Decimal<3, 2> where 0.00 .. 1.00;\nconst a : A = 2.00;\nend\n";
        match verify_fixture("reject", src) {
            VerifyOutcome::Rejected {
                diags, dur_lines, ..
            } => {
                assert!(!diags.is_empty());
                assert_eq!(
                    diags[0].code,
                    "E0501",
                    "raw: {}",
                    format_diagnostics(&diags)
                );
                // Este diagnóstico semántico de la versión fijada no trae span;
                // los spans reales quedan cubiertos por el parser/protocolo unitario.
                assert_eq!(diags[0].line, None);
                assert_eq!(dur_lines[0], 0);
                assert!(diags[0].context.starts_with("documento_durero"));
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            _ => panic!("Ábada debió rechazar la constante fuera de rango"),
        }
    }

    #[test]
    fn import_error_points_to_original_aba_file_and_span() {
        let source = "title T\n\ncalc\nimport utilx.*;\nend\n\nTexto de prueba.\n";
        let (document, synthesis) = source_and_synthesis(source);
        let root =
            std::env::temp_dir().join(format!("durero-verify-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let dur_path = root.join("t.dur");
        let aba_path = root.join("utilx.aba");
        let work = root.join("work");
        fs::write(&dur_path, source).unwrap();
        fs::write(
            &aba_path,
            "module utilx;\nexport function broken( -> Boolean is\nbegin\n    return true;\nend broken;\n",
        )
        .unwrap();

        let result = verify(&document, &synthesis, dur_path.to_str().unwrap(), &work);
        match result {
            VerifyOutcome::Rejected {
                diags, dur_lines, ..
            } => {
                assert_eq!(diags[0].code, "E0100");
                assert_eq!(diags[0].context, aba_path.to_string_lossy());
                assert_eq!(diags[0].line, Some(2));
                assert_eq!(diags[0].col, Some(25));
                assert_eq!(dur_lines[0], 0, "el span del import no pertenece al .dur");
                assert!(diags[0]
                    .detail
                    .contains(&aba_path.to_string_lossy().to_string()));
                assert!(!diags[0].detail.contains("/work/abada-"));
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            _ => panic!("Ábada debió rechazar la sintaxis del módulo importado"),
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parser_span_de_calc_se_reubica_con_columna_al_dur() {
        let source = "title T\n\ncalc\nfunction broken() -> Boolean is\nbegin\n    return );\nend broken;\nend\n";
        let (_, synthesis) = source_and_synthesis(source);
        match verify_fixture("parser-span", source) {
            VerifyOutcome::Rejected {
                diags, dur_lines, ..
            } => {
                assert_eq!(diags[0].code, "E0100");
                assert_eq!(diags[0].context, synthesis.module);
                assert_eq!(diags[0].line, Some(6));
                assert_eq!(diags[0].col, Some(12));
                assert_eq!(dur_lines[0], 6);
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            _ => panic!("Ábada debió rechazar el `return )` inválido"),
        }
    }

    #[test]
    fn process_adapter_evaluates_multiple_named_contracts_in_assert_block() {
        let src = "title T\n\ncalc\ntype A = Decimal<4, 2> where 0.00 .. 99.99;\nconst a : A = 2.00;\nend\n\nassert\npositivo:\na > 0.00\nacotado: a < 3.00\nend\n";
        match verify_fixture("assert-block-multiple", src) {
            VerifyOutcome::Ok(verified) => {
                assert_eq!(verified.contract_results.len(), 2);
                assert_eq!(
                    verified.contract_results[0].name.as_deref(),
                    Some("positivo")
                );
                assert_eq!(
                    verified.contract_results[1].name.as_deref(),
                    Some("acotado")
                );
                assert!(verified.contract_results.iter().all(|contract| contract.ok));
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            VerifyOutcome::Rejected { raw, .. } => panic!("rejected: {raw}"),
            other => panic!(
                "se esperaba que ambos contratos cumplieran: {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn assert_block_false_reports_all_named_contracts() {
        let src = "title T\n\ncalc\ntype A = Decimal<4, 2> where 0.00 .. 99.99;\nconst a : A = 2.00;\nend\n\nEl valor es {a}.\n\nassert\npositivo: a > 0.00\nfallido: a > 5.00\nend\n";
        match verify_fixture("assert-block-false", src) {
            VerifyOutcome::ContractViolated { results, values } => {
                assert_eq!(values.get("a").map(String::as_str), Some("2.00"));
                assert_eq!(results.len(), 2);
                assert_eq!(results[0].name.as_deref(), Some("positivo"));
                assert_eq!(results[1].name.as_deref(), Some("fallido"));
                assert!(results[0].ok);
                assert!(!results[1].ok);
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            _ => panic!("el bloque debió reportar el contrato falso"),
        }
    }

    #[test]
    fn process_adapter_rejects_false_editorial_contract() {
        let src = "title T\n\ncalc\ntype A = Decimal<3, 2> where 0.00 .. 100.00;\nconst a : A = 2.00;\nend\n\nassert falso: a > 5.00\n";
        match verify_fixture("contract", src) {
            VerifyOutcome::ContractViolated { results, .. } => {
                assert_eq!(results.len(), 1);
                assert_eq!(results[0].name.as_deref(), Some("falso"));
                assert!(!results[0].ok);
            }
            VerifyOutcome::EvalError { code, msg, .. } => panic!("EvalError {code}: {msg}"),
            _ => panic!("debió violar el contrato"),
        }
    }
}
