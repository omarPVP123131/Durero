//! Parser base para `.durt` v1. Este crate es deliberadamente independiente:
//! no evalúa código ni introduce dependencias de runtime.

use std::fmt;

/// Valores escalares permitidos por la gramática `.durt` v1.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    String(String),
    Bool(bool),
    Number(f64),
    NumberList(Vec<f64>),
}

/// Asignación tipada, conservada con su texto y ubicación de origen.
#[derive(Clone, Debug, PartialEq)]
pub struct Assignment {
    pub key: String,
    pub raw_value: String,
    pub value: Value,
    pub line: usize,
}

/// Resultado sintáctico del archivo. La validación tipada del esquema se añade
/// en capas posteriores; las asignaciones conservan el orden de entrada.
#[derive(Clone, Debug, PartialEq)]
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

/// Parsea `clave = valor` y exige `durt_version = 1` como primera asignación.
/// Los valores se convierten a escalares tipados; comentarios `#` fuera de
/// strings y líneas vacías se ignoran.
pub fn parse(file: impl Into<String>, source: &str) -> Result<ParsedTemplate, Vec<Diagnostic>> {
    let file = file.into();
    let mut assignments = Vec::new();
    let mut diagnostics = Vec::new();

    for (index, raw_line) in source.lines().enumerate() {
        let line_no = index + 1;
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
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
        let parsed_value = match parse_value(value) {
            Ok(value) => value,
            Err(message) => {
                diagnostics.push(Diagnostic {
                    file: file.clone(),
                    line: line_no,
                    key: Some(key.to_owned()),
                    message,
                });
                continue;
            }
        };
        assignments.push(Assignment {
            key: key.to_owned(),
            raw_value: value.to_owned(),
            value: parsed_value,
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

fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if quoted {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
        } else if ch == '"' {
            quoted = true;
        } else if ch == '#' {
            return &line[..index];
        }
    }
    line
}

fn parse_value(raw: &str) -> Result<Value, String> {
    if raw.starts_with('"') {
        return parse_string(raw).map(Value::String);
    }
    match raw {
        "true" => return Ok(Value::Bool(true)),
        "false" => return Ok(Value::Bool(false)),
        _ => {}
    }
    if raw.starts_with('[') || raw.ends_with(']') {
        if !(raw.starts_with('[') && raw.ends_with(']')) {
            return Err("lista numérica sin corchete de cierre/apertura".into());
        }
        let inner = &raw[1..raw.len() - 1];
        if inner.trim().is_empty() {
            return Ok(Value::NumberList(Vec::new()));
        }
        let mut values = Vec::new();
        for item in inner.split(',') {
            let item = item.trim();
            if item.is_empty() {
                return Err("elemento vacío en lista numérica".into());
            }
            values.push(parse_number(item)?);
        }
        return Ok(Value::NumberList(values));
    }
    parse_number(raw).map(Value::Number)
}

fn parse_string(raw: &str) -> Result<String, String> {
    if raw.len() < 2 || !raw.ends_with('"') {
        return Err("cadena sin comilla doble de cierre".into());
    }
    let body = &raw[1..raw.len() - 1];
    let mut chars = body.chars();
    let mut out = String::with_capacity(body.len());
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                _ => return Err("escape no permitido; solo se admiten `\\\\` y `\\\"`".into()),
            }
        } else if ch == '"' {
            return Err("comilla interior sin escape en cadena".into());
        } else if ch.is_control() {
            return Err("carácter de control no permitido en cadena".into());
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_number(raw: &str) -> Result<f64, String> {
    let bytes = raw.as_bytes();
    let mut digits = 0usize;
    let mut dots = 0usize;
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            b'+' | b'-' if index == 0 => {}
            b'0'..=b'9' => digits += 1,
            b'.' => dots += 1,
            _ => return Err(format!("número decimal inválido: {raw:?}")),
        }
    }
    if digits == 0 || dots > 1 {
        return Err(format!("número decimal inválido: {raw:?}"));
    }
    let number = raw
        .parse::<f64>()
        .map_err(|_| format!("número decimal inválido: {raw:?}"))?;
    if !number.is_finite() {
        return Err("el número debe ser finito".into());
    }
    Ok(number)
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
        assert_eq!(parsed.assignments[1].value, Value::String("article".into()));
    }

    #[test]
    fn tipa_strings_booleanos_numeros_y_listas_y_respeta_comentarios() {
        let source = r#"durt_version = 1
note = "quote: \" and slash: \\ # inside" # outside
flag = true
page.width_pt = 612.5
page.margin_pt = [1, 2.5, -3, 4]
"#;
        let parsed = parse("tipos.durt", source).unwrap();
        assert_eq!(
            parsed.assignments[1].value,
            Value::String("quote: \" and slash: \\ # inside".into())
        );
        assert_eq!(parsed.assignments[2].value, Value::Bool(true));
        assert_eq!(parsed.assignments[3].value, Value::Number(612.5));
        assert_eq!(
            parsed.assignments[4].value,
            Value::NumberList(vec![1.0, 2.5, -3.0, 4.0])
        );
    }

    #[test]
    fn rechaza_escapes_y_numeros_no_decimales_o_no_finitos() {
        for value in [r#""bad\n""#, "NaN", "1e3", "[1,]"] {
            let source = format!("durt_version = 1\nvalue = {value}\n");
            assert!(parse("bad.durt", &source).is_err(), "aceptó {value}");
        }
        let unescaped_quote = "durt_version = 1\nvalue = \"unescaped \" quote\"\n";
        assert!(parse("bad.durt", unescaped_quote).is_err());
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
