//! Parser base para `.durt` v1. Este crate es deliberadamente independiente:
//! no evalúa código ni introduce dependencias de runtime.

use std::fmt;

/// Asignación sin interpretar, conservada con su ubicación de origen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assignment {
    pub key: String,
    pub raw_value: String,
    pub line: usize,
}

/// Resultado sintáctico del archivo. La validación tipada del esquema se añade
/// en capas posteriores; las asignaciones conservan el orden de entrada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedTemplate {
    pub file: String,
    pub assignments: Vec<Assignment>,
}

/// Error localizado en el archivo de plantilla.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: String,
    pub line: usize,
    pub key: Option<String>,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: ", self.file, self.line)?;
        if let Some(key) = &self.key {
            write!(f, "{}: ", key)?;
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for Diagnostic {}

/// Parsea la forma básica `clave = valor` y exige `durt_version = 1` como
/// primera asignación. Los comentarios completos `# ...` y líneas vacías se
/// ignoran. En esta fase los valores permanecen como texto crudo.
pub fn parse(file: impl Into<String>, source: &str) -> Result<ParsedTemplate, Vec<Diagnostic>> {
    let file = file.into();
    let mut assignments = Vec::new();
    let mut diagnostics = Vec::new();

    for (index, raw_line) in source.lines().enumerate() {
        let line_no = index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((raw_key, raw_value)) = line.split_once('=') else {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: None,
                message: "se esperaba `clave = valor`".into(),
            });
            continue;
        };
        let key = raw_key.trim();
        if key.is_empty() || !key.is_ascii() {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: None,
                message: "la clave debe ser ASCII y no vacía".into(),
            });
            continue;
        }
        let value = raw_value.trim();
        if value.is_empty() {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: Some(key.to_owned()),
                message: "falta el valor de la asignación".into(),
            });
            continue;
        }
        assignments.push(Assignment {
            key: key.to_owned(),
            raw_value: value.to_owned(),
            line: line_no,
        });
    }

    if assignments
        .first()
        .map(|a| (a.key.as_str(), a.raw_value.as_str()))
        != Some(("durt_version", "1"))
    {
        diagnostics.push(Diagnostic {
            file: file.clone(),
            line: assignments.first().map(|a| a.line).unwrap_or(1),
            key: Some("durt_version".into()),
            message: "la primera asignación debe ser `durt_version = 1`".into(),
        });
    }

    if diagnostics.is_empty() {
        Ok(ParsedTemplate { file, assignments })
    } else {
        Err(diagnostics)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_encabezado_y_asignaciones_con_linea() {
        let parsed = parse(
            "marca.durt",
            "# versión\ndurt_version = 1\nextends = \"article\"\n",
        )
        .unwrap();
        assert_eq!(parsed.file, "marca.durt");
        assert_eq!(parsed.assignments.len(), 2);
        assert_eq!(parsed.assignments[0].key, "durt_version");
        assert_eq!(parsed.assignments[1].line, 3);
        assert_eq!(parsed.assignments[1].raw_value, "\"article\"");
    }

    #[test]
    fn error_sintactico_conserva_archivo_y_linea() {
        let errors = parse("mal.durt", "durt_version = 1\npage.width_pt\n").unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].file, "mal.durt");
        assert_eq!(errors[0].line, 2);
        assert!(errors[0].to_string().contains("mal.durt:2"));
    }

    #[test]
    fn exige_version_como_primera_asignacion() {
        let errors = parse("mal.durt", "extends = \"article\"\ndurt_version = 1\n").unwrap_err();
        assert!(errors
            .iter()
            .any(|e| e.message.contains("primera asignación")));
    }
}
