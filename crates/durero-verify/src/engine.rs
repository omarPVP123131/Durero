//! Puerto y adaptador de proceso para el ejecutable oficial `abada_checker`.
//! El protocolo usa `--json` para diagnósticos, `--emit-json` para metadatos
//! del IR y `--exec` para evaluar funciones sin argumentos.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const MAX_CAPTURE_BYTES: usize = 1024 * 1024;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineDiagnostic {
    pub code: String,
    pub title: String,
    pub context: String,
    pub line: Option<u32>,
    pub col: Option<u32>,
    pub detail: String,
    pub notes: Vec<String>,
    pub help: String,
}

impl EngineDiagnostic {
    pub fn render(&self) -> String {
        let mut out = format!("error[{}]: {}\n", self.code, self.title);
        match self.line {
            Some(line) => out.push_str(&format!(
                "  --> {}:{}:{}\n",
                self.context,
                line,
                self.col.unwrap_or(1)
            )),
            None => out.push_str(&format!("  --> {}\n", self.context)),
        }
        out.push_str("   |\n");
        out.push_str(&format!("   | {}\n", self.detail));
        for note in &self.notes {
            out.push_str(&format!("   nota: {}\n", note));
        }
        out.push_str(&format!("   ayuda: {}\n", self.help));
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionInfo {
    pub arity: usize,
    pub return_shape: String,
}

#[derive(Clone, Debug)]
pub struct AbadaEngine {
    program: OsString,
}

impl AbadaEngine {
    pub fn discover() -> Result<Self, String> {
        if let Some(path) = std::env::var_os("DURERO_ABADA_BIN") {
            if path.is_empty() {
                return Err("DURERO_ABADA_BIN está definido pero vacío".into());
            }
            return Ok(Self { program: path });
        }

        let exe_name = if cfg!(windows) {
            "abada_checker.exe"
        } else {
            "abada_checker"
        };
        if let Ok(current) = std::env::current_exe() {
            if let Some(parent) = current.parent() {
                let sibling = parent.join(exe_name);
                if sibling.is_file() {
                    return Ok(Self {
                        program: sibling.into_os_string(),
                    });
                }
            }
        }

        // `Command` resuelve el nombre mediante PATH cuando no es una ruta.
        Ok(Self {
            program: OsString::from(exe_name),
        })
    }

    pub fn check(&self, path: &Path, cwd: &Path) -> Result<(), CheckError> {
        let output = self
            .run([OsString::from("--json"), path.as_os_str().to_owned()], cwd)
            .map_err(CheckError::Engine)?;
        let stdout = String::from_utf8(output.stdout)
            .map_err(|_| CheckError::Engine("Ábada produjo stdout que no es UTF-8".into()))?;
        let diagnostics = parse_diagnostics(&stdout)
            .map_err(|e| CheckError::Engine(format!("protocolo --json de Ábada inválido: {e}")))?;
        if output.status.success() {
            if diagnostics.is_empty() {
                return Ok(());
            }
            return Err(CheckError::Engine(
                "abada_checker terminó con éxito pero devolvió diagnósticos de rechazo".into(),
            ));
        }
        if diagnostics.is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(CheckError::Engine(format!(
                "abada_checker terminó con {} sin diagnósticos JSON: {}",
                status_code(output.status),
                stderr.trim()
            )));
        }
        Err(CheckError::Rejected(diagnostics))
    }

    pub fn functions(
        &self,
        path: &Path,
        cwd: &Path,
    ) -> Result<BTreeMap<String, FunctionInfo>, String> {
        let output = self.run(
            [OsString::from("--emit-json"), path.as_os_str().to_owned()],
            cwd,
        )?;
        if !output.status.success() {
            return Err(format!(
                "abada_checker --emit-json terminó con {}: {}",
                status_code(output.status),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let text = String::from_utf8(output.stdout)
            .map_err(|_| "--emit-json de Ábada no es UTF-8".to_string())?;
        let value = json::parse(&text).map_err(|e| format!("JSON de --emit-json inválido: {e}"))?;
        let mut result = BTreeMap::new();
        let funcs = value
            .get("functions")
            .and_then(Json::as_array)
            .ok_or_else(|| "--emit-json no incluye el arreglo functions".to_string())?;
        for function in funcs {
            let name = function
                .get("name")
                .and_then(Json::as_str)
                .ok_or_else(|| "función sin name en --emit-json".to_string())?;
            let params = function
                .get("params")
                .and_then(Json::as_array)
                .ok_or_else(|| format!("función {name} sin params en --emit-json"))?;
            let return_shape = function
                .get("ret")
                .and_then(Json::as_str)
                .ok_or_else(|| format!("función {name} sin ret en --emit-json"))?;
            result.insert(
                name.to_owned(),
                FunctionInfo {
                    arity: params.len(),
                    return_shape: return_shape.to_owned(),
                },
            );
        }
        Ok(result)
    }

    pub fn execute(&self, path: &Path, function: &str, cwd: &Path) -> Result<String, String> {
        let output = self.run(
            [
                OsString::from("--exec"),
                path.as_os_str().to_owned(),
                OsString::from(function),
                OsString::from("[]"),
            ],
            cwd,
        )?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "abada_checker --exec {function} terminó con {}: {}",
                status_code(output.status),
                stderr.trim()
            ));
        }
        let mut value = String::from_utf8(output.stdout)
            .map_err(|_| format!("--exec {function} produjo una salida que no es UTF-8"))?;
        if value.ends_with('\n') {
            value.pop();
            if value.ends_with('\r') {
                value.pop();
            }
        }
        Ok(value)
    }

    fn run<const N: usize>(&self, args: [OsString; N], cwd: &Path) -> Result<Captured, String> {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|e| {
            format!("no se pudo ejecutar abada_checker ({:?}): {e}; instala la release fijada o define DURERO_ABADA_BIN", self.program)
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "no se pudo capturar stdout de Ábada".to_string())?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "no se pudo capturar stderr de Ábada".to_string())?;
        let out_reader = thread::spawn(move || drain_bounded(stdout));
        let err_reader = thread::spawn(move || drain_bounded(stderr));
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child
                .try_wait()
                .map_err(|e| format!("no se pudo esperar a Ábada: {e}"))?
            {
                break status;
            }
            if start.elapsed() >= COMMAND_TIMEOUT {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_reader.join();
                let _ = err_reader.join();
                return Err(format!(
                    "abada_checker excedió el límite de {} segundos",
                    COMMAND_TIMEOUT.as_secs()
                ));
            }
            thread::sleep(Duration::from_millis(10));
        };
        let stdout = out_reader
            .join()
            .map_err(|_| "falló el lector de stdout de Ábada".to_string())??;
        let stderr = err_reader
            .join()
            .map_err(|_| "falló el lector de stderr de Ábada".to_string())??;
        Ok(Captured {
            status,
            stdout,
            stderr,
        })
    }
}

#[derive(Debug)]
pub enum CheckError {
    Rejected(Vec<EngineDiagnostic>),
    Engine(String),
}

struct Captured {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn status_code(status: ExitStatus) -> String {
    status
        .code()
        .map(|n| n.to_string())
        .unwrap_or_else(|| "señal".into())
}

fn drain_bounded<R: Read>(mut reader: R) -> Result<Vec<u8>, String> {
    let mut output = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("no se pudo leer salida de Ábada: {e}"))?;
        if n == 0 {
            break;
        }
        let keep = n.min(MAX_CAPTURE_BYTES.saturating_sub(output.len()));
        output.extend_from_slice(&buf[..keep]);
    }
    if output.len() == MAX_CAPTURE_BYTES {
        return Err(format!(
            "salida de Ábada excede el límite de {MAX_CAPTURE_BYTES} bytes"
        ));
    }
    Ok(output)
}

fn parse_diagnostics(source: &str) -> Result<Vec<EngineDiagnostic>, String> {
    let value = json::parse(source)?;
    let items = value
        .as_array()
        .ok_or_else(|| "la raíz debe ser un arreglo".to_string())?;
    items
        .iter()
        .map(|item| {
            let string = |key: &str| {
                item.get(key)
                    .and_then(Json::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| format!("diagnóstico sin campo string {key}"))
            };
            let number = |key: &str| -> Result<Option<u32>, String> {
                match item.get(key) {
                    Some(Json::Null) => Ok(None),
                    Some(Json::Number(n)) => {
                        n.parse().map(Some).map_err(|_| format!("{key} no es u32"))
                    }
                    _ => Err(format!("diagnóstico sin campo numérico/null {key}")),
                }
            };
            let notes = item
                .get("notes")
                .and_then(Json::as_array)
                .ok_or_else(|| "diagnóstico sin arreglo notes".to_string())?
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| "note no es string".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(EngineDiagnostic {
                code: string("code")?,
                title: string("title")?,
                context: string("context")?,
                line: number("line")?,
                col: number("col")?,
                detail: string("detail")?,
                notes,
                help: string("help")?,
            })
        })
        .collect()
}

#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(m) => m.get(key),
            _ => None,
        }
    }
    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(v) => Some(v),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(v) => Some(v),
            _ => None,
        }
    }
}

mod json {
    use super::{BTreeMap, Json};

    pub fn parse(source: &str) -> Result<Json, String> {
        let mut parser = Parser {
            bytes: source.as_bytes(),
            at: 0,
        };
        let value = parser.value()?;
        parser.ws();
        if parser.at != parser.bytes.len() {
            return Err(format!("contenido extra en byte {}", parser.at));
        }
        Ok(value)
    }

    struct Parser<'a> {
        bytes: &'a [u8],
        at: usize,
    }

    impl Parser<'_> {
        fn ws(&mut self) {
            while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
                self.at += 1;
            }
        }
        fn value(&mut self) -> Result<Json, String> {
            self.ws();
            match self.bytes.get(self.at).copied() {
                Some(b'n') => {
                    self.word(b"null")?;
                    Ok(Json::Null)
                }
                Some(b't') => {
                    self.word(b"true")?;
                    Ok(Json::Bool(true))
                }
                Some(b'f') => {
                    self.word(b"false")?;
                    Ok(Json::Bool(false))
                }
                Some(b'"') => self.string().map(Json::String),
                Some(b'[') => self.array(),
                Some(b'{') => self.object(),
                Some(b'-' | b'0'..=b'9') => self.number(),
                _ => Err(format!("valor JSON inválido en byte {}", self.at)),
            }
        }
        fn word(&mut self, word: &[u8]) -> Result<(), String> {
            if self.bytes.get(self.at..self.at + word.len()) == Some(word) {
                self.at += word.len();
                Ok(())
            } else {
                Err(format!("token JSON inválido en byte {}", self.at))
            }
        }
        fn string(&mut self) -> Result<String, String> {
            self.at += 1;
            let mut out = String::new();
            while let Some(&b) = self.bytes.get(self.at) {
                self.at += 1;
                match b {
                    b'"' => return Ok(out),
                    b'\\' => {
                        let escape = *self
                            .bytes
                            .get(self.at)
                            .ok_or_else(|| "escape JSON incompleto".to_string())?;
                        self.at += 1;
                        match escape {
                            b'"' => out.push('"'),
                            b'\\' => out.push('\\'),
                            b'/' => out.push('/'),
                            b'b' => out.push('\u{0008}'),
                            b'f' => out.push('\u{000c}'),
                            b'n' => out.push('\n'),
                            b'r' => out.push('\r'),
                            b't' => out.push('\t'),
                            b'u' => {
                                let first = self.hex4()?;
                                let scalar = if (0xD800..=0xDBFF).contains(&first) {
                                    if self.bytes.get(self.at..self.at + 2) != Some(b"\\u") {
                                        return Err("surrogate JSON sin pareja".into());
                                    }
                                    self.at += 2;
                                    let second = self.hex4()?;
                                    if !(0xDC00..=0xDFFF).contains(&second) {
                                        return Err("pareja surrogate JSON inválida".into());
                                    }
                                    0x10000
                                        + (((first - 0xD800) as u32) << 10)
                                        + (second - 0xDC00) as u32
                                } else {
                                    first as u32
                                };
                                out.push(
                                    char::from_u32(scalar)
                                        .ok_or_else(|| "escape Unicode inválido".to_string())?,
                                );
                            }
                            _ => return Err(format!("escape JSON inválido: {}", escape as char)),
                        }
                    }
                    0x00..=0x1f => return Err("carácter de control crudo en string JSON".into()),
                    0x20..=0x7f => out.push(b as char),
                    _ => {
                        self.at -= 1;
                        let tail = std::str::from_utf8(&self.bytes[self.at..])
                            .map_err(|e| e.to_string())?;
                        let ch = tail
                            .chars()
                            .next()
                            .ok_or_else(|| "UTF-8 incompleto".to_string())?;
                        out.push(ch);
                        self.at += ch.len_utf8();
                    }
                }
            }
            Err("string JSON sin cierre".into())
        }
        fn hex4(&mut self) -> Result<u16, String> {
            let bytes = self
                .bytes
                .get(self.at..self.at + 4)
                .ok_or_else(|| "escape Unicode incompleto".to_string())?;
            let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
            let value =
                u16::from_str_radix(text, 16).map_err(|_| "escape Unicode inválido".to_string())?;
            self.at += 4;
            Ok(value)
        }
        fn number(&mut self) -> Result<Json, String> {
            let start = self.at;
            while self
                .bytes
                .get(self.at)
                .is_some_and(|b| matches!(b, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'))
            {
                self.at += 1;
            }
            let value = std::str::from_utf8(&self.bytes[start..self.at])
                .map_err(|e| e.to_string())?
                .to_owned();
            if value.parse::<f64>().is_err() {
                return Err("número JSON inválido".into());
            }
            Ok(Json::Number(value))
        }
        fn array(&mut self) -> Result<Json, String> {
            self.at += 1;
            self.ws();
            let mut values = Vec::new();
            if self.bytes.get(self.at) == Some(&b']') {
                self.at += 1;
                return Ok(Json::Array(values));
            }
            loop {
                values.push(self.value()?);
                self.ws();
                match self.bytes.get(self.at) {
                    Some(b',') => self.at += 1,
                    Some(b']') => {
                        self.at += 1;
                        break;
                    }
                    _ => return Err(format!("se esperaba , o ] en byte {}", self.at)),
                }
            }
            Ok(Json::Array(values))
        }
        fn object(&mut self) -> Result<Json, String> {
            self.at += 1;
            self.ws();
            let mut values = BTreeMap::new();
            if self.bytes.get(self.at) == Some(&b'}') {
                self.at += 1;
                return Ok(Json::Object(values));
            }
            loop {
                self.ws();
                if self.bytes.get(self.at) != Some(&b'"') {
                    return Err(format!("se esperaba clave string en byte {}", self.at));
                }
                let key = self.string()?;
                self.ws();
                if self.bytes.get(self.at) != Some(&b':') {
                    return Err(format!("se esperaba : en byte {}", self.at));
                }
                self.at += 1;
                let value = self.value()?;
                values.insert(key, value);
                self.ws();
                match self.bytes.get(self.at) {
                    Some(b',') => self.at += 1,
                    Some(b'}') => {
                        self.at += 1;
                        break;
                    }
                    _ => return Err(format!("se esperaba , o }} en byte {}", self.at)),
                }
            }
            Ok(Json::Object(values))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_parser_decodes_escapes_nested_arrays_and_unicode() {
        let parsed =
            json::parse(r#"[{"detail":"línea\n\u00e1","line":12,"notes":["uno","dos"]}]"#).unwrap();
        let item = &parsed.as_array().unwrap()[0];
        assert_eq!(item.get("detail").and_then(Json::as_str), Some("línea\ná"));
        assert_eq!(item.get("line"), Some(&Json::Number("12".into())));
        assert_eq!(item.get("notes").and_then(Json::as_array).unwrap().len(), 2);
    }

    #[test]
    fn diagnostic_json_maps_expected_fields() {
        let parsed = parse_diagnostics(r#"[{"code":"E0900","title":"Sintaxis","context":"m","line":4,"col":2,"detail":"mal","notes":[],"help":"fix"}]"#).unwrap();
        assert_eq!(parsed[0].line, Some(4));
        assert!(parsed[0].render().contains("m:4:2"));
    }
}
