//! Parser base para `.durt` v1. Este crate es deliberadamente independiente:
//! no evalúa código ni introduce dependencias de runtime.

use std::collections::{BTreeMap, HashSet};
use std::fmt;

pub const MAX_TEMPLATE_BYTES: usize = 64 * 1024;
pub const MAX_PHYSICAL_LINES: usize = 512;
pub const MAX_LINE_BYTES: usize = 1024;
pub const MAX_ASSIGNMENTS: usize = 256;
pub const MAX_KEY_BYTES: usize = 64;
pub const MAX_TEXT_BYTES: usize = 256;
pub const MAX_REGIONS: usize = 32;
pub const MAX_FONT_BYTES: usize = 8 * 1024 * 1024;

const V2_MAX_TEMPLATE_BYTES: usize = 256 * 1024;
const V2_MAX_PHYSICAL_LINES: usize = 2_048;
const V2_MAX_LINE_BYTES: usize = 2_048;
const V2_MAX_ASSIGNMENTS: usize = 4_096;
const V2_MAX_KEY_BYTES: usize = 128;
const V2_MAX_TEXT_BYTES: usize = 512;
const V2_MAX_REGIONS: usize = 64;

/// Valores escalares permitidos por la gramática `.durt` v1.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    String(String),
    Bool(bool),
    Number(f64),
    NumberList(Vec<f64>),
    StringList(Vec<String>),
    BoolList(Vec<bool>),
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

/// Modelo que ha superado el esquema de claves y tipos de `.durt` v1.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub file: String,
    pub version: u8,
    entries: BTreeMap<String, Assignment>,
}

/// Modelo normalizado compartido: valores validados y referencias a tokens resueltas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesignModel {
    pub version: u8,
    values: BTreeMap<String, Value>,
}

/// Contexto semántico mínimo para resolver una regla declarativa.
#[derive(Clone, Copy, Debug, Default)]
pub struct StyleContext<'a> {
    pub component: &'a str,
    pub label: Option<&'a str>,
    pub heading_level: Option<u8>,
    pub within: Option<&'a str>,
    pub occurrence: u32,
    pub is_last: bool,
}

/// Estilo por componente ya cascado, más placement semántico opcional.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedStyle {
    pub properties: BTreeMap<String, Value>,
    pub region: Option<String>,
    pub order: Option<i32>,
    pub column: Option<u8>,
    pub column_span: Option<u8>,
}

impl DesignModel {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.values.iter().map(|(key, value)| (key.as_str(), value))
    }

    /// Propiedades de un estilo nombrado ya aplanadas por herencia.
    pub fn named_style(&self, name: &str) -> BTreeMap<String, Value> {
        fn collect(
            model: &DesignModel,
            name: &str,
            out: &mut BTreeMap<String, Value>,
            depth: usize,
        ) {
            if depth >= 8 {
                return;
            }
            if let Some(Value::String(parent)) = model.get(&format!("style.{name}.extends")) {
                collect(model, parent, out, depth + 1);
            }
            let prefix = format!("style.{name}.");
            for (key, value) in model.iter() {
                if let Some(property) = key.strip_prefix(&prefix) {
                    if property != "extends" {
                        out.insert(property.to_owned(), value.clone());
                    }
                }
            }
        }
        let mut out = BTreeMap::new();
        collect(self, name, &mut out, 0);
        out
    }

    /// Resuelve estilo base → herencia → selectores en orden creciente de
    /// especificidad/prioridad, sin depender del orden textual del archivo.
    pub fn resolve_style(&self, context: StyleContext<'_>) -> ResolvedStyle {
        let mut resolved = ResolvedStyle {
            properties: self.named_style(context.component),
            ..ResolvedStyle::default()
        };
        if let Some(Value::String(region)) =
            self.get(&format!("placement.{}.region", context.component))
        {
            resolved.region = Some(region.clone());
        }
        if let Some(Value::Number(order)) =
            self.get(&format!("placement.{}.order", context.component))
        {
            resolved.order = Some(*order as i32);
        }
        if let Some(Value::Number(column)) =
            self.get(&format!("placement.{}.column", context.component))
        {
            resolved.column = Some(*column as u8);
        }
        if let Some(Value::Number(span)) =
            self.get(&format!("placement.{}.column_span", context.component))
        {
            resolved.column_span = Some(*span as u8);
        }
        let selector_names: std::collections::BTreeSet<_> = self
            .values
            .keys()
            .filter_map(|key| {
                key.strip_prefix("selector.")?
                    .split_once('.')
                    .map(|(name, _)| name.to_owned())
            })
            .collect();
        let mut matched = Vec::<(usize, i32, String)>::new();
        for name in selector_names {
            let value = |field: &str| self.get(&format!("selector.{name}.{field}"));
            let string = |field: &str| match value(field) {
                Some(Value::String(v)) => Some(v.as_str()),
                _ => None,
            };
            if string("component").is_some_and(|component| component != context.component) {
                continue;
            }
            if string("label").is_some_and(|label| Some(label) != context.label) {
                continue;
            }
            if string("within").is_some_and(|selector| {
                !context.within.is_some_and(|path| {
                    path.split_whitespace().any(|ancestor| ancestor == selector)
                })
            }) {
                continue;
            }
            if let Some(Value::Number(level)) = value("heading_level") {
                if context.heading_level != Some(*level as u8) {
                    continue;
                }
            }
            if let Some(Value::String(occurrence)) = value("occurrence") {
                let matches = match occurrence.as_str() {
                    "odd" => context.occurrence % 2 == 1,
                    "even" => context.occurrence % 2 == 0,
                    "first" => context.occurrence == 1,
                    "last" => context.is_last,
                    index => index.parse::<u32>().ok() == Some(context.occurrence),
                };
                if !matches {
                    continue;
                }
            }
            let specificity = [
                "component",
                "label",
                "heading_level",
                "within",
                "occurrence",
            ]
            .iter()
            .filter(|field| value(field).is_some())
            .count();
            let priority = match value("priority") {
                Some(Value::Number(n)) => *n as i32,
                _ => 0,
            };
            matched.push((specificity, priority, name));
        }
        matched.sort();
        for (_, _, name) in matched {
            if let Some(Value::String(style)) = self.get(&format!("selector.{name}.style")) {
                resolved.properties.extend(self.named_style(style));
            }
            if let Some(Value::String(region)) = self.get(&format!("selector.{name}.region")) {
                resolved.region = Some(region.clone());
            }
            if let Some(Value::Number(order)) = self.get(&format!("selector.{name}.order")) {
                resolved.order = Some(*order as i32);
            }
            if let Some(Value::Number(column)) = self.get(&format!("selector.{name}.column")) {
                resolved.column = Some(*column as u8);
            }
            if let Some(Value::Number(span)) = self.get(&format!("selector.{name}.column_span")) {
                resolved.column_span = Some(*span as u8);
            }
        }
        resolved
    }
}

impl Template {
    /// Proyecta el esquema validado a un modelo inmutable y resuelve referencias estáticas.
    pub fn design_model(&self) -> DesignModel {
        let values = self
            .entries
            .iter()
            .map(|(key, assignment)| {
                let value = resolve_design_value(&self.entries, key)
                    .unwrap_or_else(|| assignment.value.clone());
                (key.clone(), value)
            })
            .collect();
        DesignModel {
            version: self.version,
            values,
        }
    }

    /// Tokens compartidos de composición de página y paleta ya normalizados.
    pub fn style_overrides(&self) -> StyleOverrides {
        let design = self.design_model();
        let number = |key: &str| match design.get(key) {
            Some(Value::Number(value)) => Some(*value),
            _ => None,
        };
        let color = |key: &str| {
            let token = match key {
                "palette.ink" => "token.color.ink",
                "palette.accent" => "token.color.accent",
                "palette.background" => "token.color.paper",
                "palette.soft" => "token.color.muted",
                "palette.rule" => "token.color.rule",
                _ => key,
            };
            match design.get(key).or_else(|| design.get(token)) {
                Some(Value::String(value)) => parse_rgb(value),
                _ => None,
            }
        };
        let margins_pt = match design.get("page.margin_pt") {
            Some(Value::NumberList(values)) if values.len() == 4 => {
                Some([values[0], values[1], values[2], values[3]])
            }
            _ => None,
        };
        let mut regions = BTreeMap::new();
        for key in self.entries.keys() {
            let parts: Vec<_> = key.split('.').collect();
            if parts.len() != 3 || parts[0] != "region" {
                continue;
            }
            let Some(value) = design.get(key) else {
                continue;
            };
            let region = regions
                .entry(parts[1].to_owned())
                .or_insert_with(RegionOverrides::default);
            match (parts[2], value) {
                ("rect_pt", Value::NumberList(values)) if values.len() == 4 => {
                    region.rect_pt = Some([values[0], values[1], values[2], values[3]]);
                }
                ("role", Value::String(role)) => {
                    region.role = RegionRole::from_name(role);
                }
                ("columns", Value::Number(value)) => region.columns = Some(*value as u8),
                ("gap_pt", Value::Number(value)) => region.gap_pt = Some(*value),
                _ => {}
            }
        }
        let flow = match design.get("layout.flow") {
            Some(Value::String(value)) => LayoutFlow::from_name(value),
            _ => None,
        };
        let font_path = |role: &str| {
            let legacy_key = format!("font.{role}");
            let file_key = format!("font.{role}.file");
            match design.get(&file_key).or_else(|| design.get(&legacy_key)) {
                Some(Value::String(value)) => Some(value.clone()),
                _ => None,
            }
        };
        let font_fallbacks = |role: &str| {
            let key = format!("font.{role}.fallbacks");
            match design.get(&key) {
                Some(Value::StringList(paths)) => paths.clone(),
                Some(Value::String(value)) => value
                    .split(';')
                    .map(str::trim)
                    .filter(|path| !path.is_empty())
                    .map(str::to_owned)
                    .collect(),
                _ => Vec::new(),
            }
        };
        StyleOverrides {
            base_profile: self.base_profile().map(str::to_owned),
            design: design.clone(),
            page_width_pt: number("page.width_pt"),
            page_height_pt: number("page.height_pt"),
            margins_pt,
            fonts: FontOverrides {
                body: font_path("body"),
                body_fallbacks: font_fallbacks("body"),
                heading: font_path("heading"),
                heading_fallbacks: font_fallbacks("heading"),
                caption: font_path("caption"),
                caption_fallbacks: font_fallbacks("caption"),
                mono: font_path("mono"),
                mono_fallbacks: font_fallbacks("mono"),
            },
            layout: LayoutOverrides {
                body_columns: number("layout.body.columns").map(|value| value as u8),
                body_gap_pt: number("layout.body.gap_pt"),
                flow,
                regions,
            },
            palette: PaletteOverrides {
                ink: color("palette.ink"),
                accent: color("palette.accent"),
                background: color("palette.background"),
                soft: color("palette.soft"),
                rule: color("palette.rule"),
            },
        }
    }

    /// Valor validado para una clave conocida.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.get(key).map(|assignment| &assignment.value)
    }

    /// Perfil integrado heredado, si `extends` estaba declarado.
    pub fn base_profile(&self) -> Option<&str> {
        match self.get("extends") {
            Some(Value::String(name)) => Some(name),
            _ => None,
        }
    }

    /// Línea fuente de una clave validada, para errores del preflight de activos.
    pub fn line(&self, key: &str) -> Option<usize> {
        self.entries.get(key).map(|assignment| assignment.line)
    }
}

/// Color RGB sin texto arbitrario: todos sus componentes son bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

/// Tokens de paleta declarados; `None` significa heredar del perfil base.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaletteOverrides {
    pub ink: Option<Rgb>,
    pub accent: Option<Rgb>,
    pub background: Option<Rgb>,
    pub soft: Option<Rgb>,
    pub rule: Option<Rgb>,
}

/// Flujo de contenido definido por el esquema `.durt` v1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutFlow {
    Continuous,
    SectionBreak,
}

impl LayoutFlow {
    fn from_name(value: &str) -> Option<Self> {
        match value {
            "continuous" => Some(Self::Continuous),
            "section-break" => Some(Self::SectionBreak),
            _ => None,
        }
    }
}

/// Rol semántico de una región de página.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionRole {
    Cover,
    Header,
    Body,
    Footer,
}

impl RegionRole {
    fn from_name(value: &str) -> Option<Self> {
        match value {
            "cover" => Some(Self::Cover),
            "header" => Some(Self::Header),
            "body" => Some(Self::Body),
            "footer" => Some(Self::Footer),
            _ => None,
        }
    }
}

/// Geometría tipada de una región `.durt`; el parser valida completitud y rango.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RegionOverrides {
    pub role: Option<RegionRole>,
    /// Coordenadas [x, y, ancho, alto], en puntos PDF/CSS.
    pub rect_pt: Option<[f64; 4]>,
    pub columns: Option<u8>,
    pub gap_pt: Option<f64>,
}

/// Overrides de layout presentes en `.durt`; `None` representa herencia.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutOverrides {
    pub body_columns: Option<u8>,
    pub body_gap_pt: Option<f64>,
    pub flow: Option<LayoutFlow>,
    pub regions: BTreeMap<String, RegionOverrides>,
}

/// Rutas locales declaradas para roles de fuente; ausencia significa heredar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontOverrides {
    pub body: Option<String>,
    pub body_fallbacks: Vec<String>,
    pub heading: Option<String>,
    pub heading_fallbacks: Vec<String>,
    pub caption: Option<String>,
    pub caption_fallbacks: Vec<String>,
    pub mono: Option<String>,
    pub mono_fallbacks: Vec<String>,
}

/// Overrides de estilo declarativos extraídos de un `Template` validado.
/// Los campos ausentes se heredan del perfil base.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleOverrides {
    pub base_profile: Option<String>,
    pub design: DesignModel,
    pub page_width_pt: Option<f64>,
    pub page_height_pt: Option<f64>,
    /// Orden: superior, derecho, inferior, izquierdo.
    pub margins_pt: Option<[f64; 4]>,
    pub fonts: FontOverrides,
    pub layout: LayoutOverrides,
    pub palette: PaletteOverrides,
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

#[derive(Clone, Copy)]
struct TemplateLimits {
    bytes: usize,
    lines: usize,
    line_bytes: usize,
    assignments: usize,
    key_bytes: usize,
    text_bytes: usize,
    regions: usize,
}

fn limits_for(version: u8) -> TemplateLimits {
    if version == 2 {
        TemplateLimits {
            bytes: V2_MAX_TEMPLATE_BYTES,
            lines: V2_MAX_PHYSICAL_LINES,
            line_bytes: V2_MAX_LINE_BYTES,
            assignments: V2_MAX_ASSIGNMENTS,
            key_bytes: V2_MAX_KEY_BYTES,
            text_bytes: V2_MAX_TEXT_BYTES,
            regions: V2_MAX_REGIONS,
        }
    } else {
        TemplateLimits {
            bytes: MAX_TEMPLATE_BYTES,
            lines: MAX_PHYSICAL_LINES,
            line_bytes: MAX_LINE_BYTES,
            assignments: MAX_ASSIGNMENTS,
            key_bytes: MAX_KEY_BYTES,
            text_bytes: MAX_TEXT_BYTES,
            regions: MAX_REGIONS,
        }
    }
}

fn declared_version(source: &str) -> u8 {
    for raw_line in source.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, raw_value)) = line.split_once('=') else {
            return 1;
        };
        if key.trim() != "durt_version" {
            return 1;
        }
        return match parse_number(raw_value.trim()) {
            Ok(2.0) => 2,
            _ => 1,
        };
    }
    1
}

/// Parsea `clave = valor` y exige `durt_version` como primera asignación.
/// Los valores se convierten a escalares tipados; comentarios `#` fuera de
/// strings y líneas vacías se ignoran. v1 mantiene sus límites originales.
pub fn parse_bytes(
    file: impl Into<String>,
    bytes: &[u8],
) -> Result<ParsedTemplate, Vec<Diagnostic>> {
    let file = file.into();
    if bytes.len() > V2_MAX_TEMPLATE_BYTES {
        return Err(vec![Diagnostic {
            file,
            line: 1,
            key: None,
            message: format!("plantilla excede el límite de {V2_MAX_TEMPLATE_BYTES} bytes"),
        }]);
    }
    let source = std::str::from_utf8(bytes).map_err(|error| {
        let line = bytes[..error.valid_up_to()]
            .iter()
            .filter(|b| **b == b'\n')
            .count()
            + 1;
        vec![Diagnostic {
            file: file.clone(),
            line,
            key: None,
            message: "el archivo no es UTF-8 válido".into(),
        }]
    })?;
    parse(file, source)
}

pub fn parse(file: impl Into<String>, source: &str) -> Result<ParsedTemplate, Vec<Diagnostic>> {
    let file = file.into();
    let version = declared_version(source);
    let limits = limits_for(version);
    if source.len() > limits.bytes {
        return Err(vec![Diagnostic {
            file,
            line: 1,
            key: None,
            message: format!("plantilla excede el límite de {} bytes", limits.bytes),
        }]);
    }
    if source.starts_with('\u{feff}') {
        return Err(vec![Diagnostic {
            file,
            line: 1,
            key: None,
            message: "BOM UTF-8 no permitido".into(),
        }]);
    }
    if let Some(index) = source.find('\0') {
        let line = source[..index].bytes().filter(|b| *b == b'\n').count() + 1;
        return Err(vec![Diagnostic {
            file,
            line,
            key: None,
            message: "byte NUL no permitido".into(),
        }]);
    }
    if source.lines().count() > limits.lines {
        return Err(vec![Diagnostic {
            file,
            line: limits.lines + 1,
            key: None,
            message: format!("la plantilla excede {} líneas físicas", limits.lines),
        }]);
    }
    let mut assignments = Vec::new();
    let mut diagnostics = Vec::new();

    for (index, raw_line) in source.lines().enumerate() {
        let line_no = index + 1;
        if raw_line.trim_end_matches('\r').len() > limits.line_bytes {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: None,
                message: format!("la línea excede {} bytes", limits.line_bytes),
            });
            continue;
        }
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
        if key.len() > limits.key_bytes {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: None,
                message: format!("la clave excede {} bytes", limits.key_bytes),
            });
            continue;
        }
        if assignments.len() >= limits.assignments {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: Some(key.to_owned()),
                message: format!("la plantilla excede {} asignaciones", limits.assignments),
            });
            continue;
        }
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
        let parsed_value = match parse_value(value, version) {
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
        let text_too_long = match &parsed_value {
            Value::String(text) => text.len() > limits.text_bytes,
            Value::StringList(values) => values.iter().any(|text| text.len() > limits.text_bytes),
            _ => false,
        };
        if text_too_long {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: Some(key.to_owned()),
                message: format!("el texto excede {} bytes", limits.text_bytes),
            });
            continue;
        }
        assignments.push(Assignment {
            key: key.to_owned(),
            raw_value: value.to_owned(),
            value: parsed_value,
            line: line_no,
        });
    }

    if assignments.first().map(|a| a.key.as_str()) != Some("durt_version") {
        diagnostics.push(Diagnostic {
            file: file.clone(),
            line: assignments.first().map(|a| a.line).unwrap_or(1),
            key: Some("durt_version".into()),
            message: "la primera asignación debe ser `durt_version = 1` o `durt_version = 2`"
                .into(),
        });
    }

    if diagnostics.is_empty() {
        Ok(ParsedTemplate { file, assignments })
    } else {
        Err(diagnostics)
    }
}

impl ParsedTemplate {
    /// Valida claves, unicidad y tipos; conserva asignaciones fuente para
    /// diagnósticos posteriores y acceso al modelo ya tipado.
    pub fn validate(self) -> Result<Template, Vec<Diagnostic>> {
        let version = self
            .assignments
            .first()
            .map(|assignment| match &assignment.value {
                Value::Number(version) if *version == 2.0 => 2,
                _ => 1,
            })
            .unwrap_or(1);
        let mut diagnostics = Vec::new();
        let mut seen = HashSet::new();
        let mut entries = BTreeMap::new();

        for assignment in self.assignments {
            if !seen.insert(assignment.key.clone()) {
                diagnostics.push(Diagnostic {
                    file: self.file.clone(),
                    line: assignment.line,
                    key: Some(assignment.key.clone()),
                    message: "clave duplicada".into(),
                });
                continue;
            }
            let Some(expected) = value_kind_for_version(&assignment.key, version) else {
                diagnostics.push(Diagnostic {
                    file: self.file.clone(),
                    line: assignment.line,
                    key: Some(assignment.key.clone()),
                    message: format!("clave desconocida para el esquema `.durt` v{version}"),
                });
                continue;
            };
            let is_v2_reference = version == 2
                && matches!(&assignment.value, Value::String(value) if value.starts_with('$'))
                && assignment.key != "durt_version";
            if !is_v2_reference && !matches_kind(&assignment.value, expected) {
                diagnostics.push(Diagnostic {
                    file: self.file.clone(),
                    line: assignment.line,
                    key: Some(assignment.key.clone()),
                    message: format!("tipo incorrecto; se esperaba {expected}"),
                });
                continue;
            }
            if assignment.key == "durt_version"
                && assignment.value != Value::Number(f64::from(version))
            {
                diagnostics.push(Diagnostic {
                    file: self.file.clone(),
                    line: assignment.line,
                    key: Some(assignment.key.clone()),
                    message: "versión de esquema no soportada (se requiere 1 o 2)".into(),
                });
                continue;
            }
            if assignment.key == "extends" {
                let Value::String(name) = &assignment.value else {
                    unreachable!("el tipo ya se validó")
                };
                if !is_base_profile(name) {
                    diagnostics.push(Diagnostic {
                        file: self.file.clone(),
                        line: assignment.line,
                        key: Some(assignment.key.clone()),
                        message: format!("perfil base desconocido: {name:?}"),
                    });
                    continue;
                }
            }
            entries.insert(assignment.key.clone(), assignment);
        }

        if version == 1 {
            validate_semantics(&self.file, &entries, &mut diagnostics);
        } else {
            validate_v2_semantics(&self.file, &entries, &mut diagnostics);
        }

        if diagnostics.is_empty() {
            Ok(Template {
                file: self.file,
                version,
                entries,
            })
        } else {
            Err(diagnostics)
        }
    }
}

#[derive(Clone, Copy)]
enum ValueKind {
    String,
    Bool,
    Number,
    NumberList,
    StringList,
}

impl fmt::Display for ValueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ValueKind::String => "cadena",
            ValueKind::Bool => "booleano",
            ValueKind::Number => "número",
            ValueKind::NumberList => "lista numérica",
            ValueKind::StringList => "lista de cadenas",
        })
    }
}

fn value_kind(key: &str) -> Option<ValueKind> {
    match key {
        "durt_version"
        | "page.width_pt"
        | "page.height_pt"
        | "layout.body.columns"
        | "layout.body.gap_pt" => Some(ValueKind::Number),
        "extends"
        | "palette.ink"
        | "palette.accent"
        | "palette.background"
        | "palette.soft"
        | "palette.rule"
        | "layout.flow"
        | "font.body"
        | "font.heading"
        | "font.caption"
        | "font.mono"
        | "font.body.fallbacks"
        | "font.heading.fallbacks"
        | "font.caption.fallbacks"
        | "font.mono.fallbacks" => Some(ValueKind::String),
        "page.margin_pt" => Some(ValueKind::NumberList),
        _ => {
            let parts: Vec<&str> = key.split('.').collect();
            if parts.len() == 3 && parts[0] == "region" {
                match parts[2] {
                    "rect_pt" => Some(ValueKind::NumberList),
                    "role" => Some(ValueKind::String),
                    "columns" | "gap_pt" => Some(ValueKind::Number),
                    _ => None,
                }
            } else {
                None
            }
        }
    }
}

fn value_kind_for_version(key: &str, version: u8) -> Option<ValueKind> {
    if version == 1 {
        return value_kind(key);
    }
    if key.starts_with("font.") && key.ends_with(".fallbacks") {
        return Some(ValueKind::StringList);
    }
    if let Some(kind) = value_kind(key) {
        return Some(kind);
    }
    let parts: Vec<_> = key.split('.').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || !valid_identifier(part, 32))
    {
        return None;
    }
    match parts.as_slice() {
        ["token", category, _name] if matches!(*category, "color" | "space" | "size") => {
            Some(if *category == "color" {
                ValueKind::String
            } else {
                ValueKind::Number
            })
        }
        ["font", role, prop] if matches!(*role, "body" | "heading" | "caption" | "mono") => {
            match *prop {
                "file" | "style" | "color" | "align" => Some(ValueKind::String),
                "fallbacks" => Some(ValueKind::StringList),
                "weight" | "size_pt" | "leading_ratio" | "tracking_pt" | "indent_pt"
                | "space_before_pt" | "space_after_pt" => Some(ValueKind::Number),
                _ => None,
            }
        }
        ["style", _name, prop] => match *prop {
            "extends" | "color" | "background" | "border_color" | "border_side" | "align"
            | "fit" => Some(ValueKind::String),
            "size_pt" | "weight" | "leading_ratio" | "tracking_pt" | "optical_scale"
            | "indent_pt" | "hanging_indent_pt" | "space_before_pt" | "space_after_pt"
            | "border_width_pt" | "radius_pt" | "width_pt" => Some(ValueKind::Number),
            "padding_pt" | "margin_pt" => Some(ValueKind::NumberList),
            _ => None,
        },
        ["selector", _name, prop] => match *prop {
            "component" | "label" | "within" | "occurrence" | "style" | "region" => {
                Some(ValueKind::String)
            }
            "heading_level" | "order" | "column" | "column_span" | "priority" => {
                Some(ValueKind::Number)
            }
            _ => None,
        },
        ["placement", component, prop] if v2_component(component) => match *prop {
            "region" => Some(ValueKind::String),
            "order" | "column" | "column_span" => Some(ValueKind::Number),
            _ => None,
        },
        ["layout", region, prop] if valid_identifier(region, 32) => match *prop {
            "mode" => Some(ValueKind::String),
            "columns" => Some(ValueKind::Number),
            "gap_pt" => Some(ValueKind::Number),
            _ => None,
        },
        ["ornament", _name, prop] => match *prop {
            "kind" | "fill" | "stroke" | "layer" | "asset" | "fit" => Some(ValueKind::String),
            "rect_pt" => Some(ValueKind::NumberList),
            "stroke_width_pt" => Some(ValueKind::Number),
            _ => None,
        },
        ["region", _id, prop] => match *prop {
            "rect_pt" | "padding_pt" | "margin_pt" => Some(ValueKind::NumberList),
            "role" | "master" | "background" | "border_color" | "border_side" => {
                Some(ValueKind::String)
            }
            "columns" | "gap_pt" | "border_width_pt" | "order" => Some(ValueKind::Number),
            "overlay" => Some(ValueKind::Bool),
            _ => None,
        },
        _ => None,
    }
}

fn valid_identifier(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value.as_bytes()[0].is_ascii_lowercase()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn v2_component(value: &str) -> bool {
    matches!(
        value,
        "page"
            | "body"
            | "title"
            | "byline"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "paragraph"
            | "list"
            | "quote"
            | "note"
            | "code"
            | "table"
            | "table-head"
            | "table-row"
            | "table-caption"
            | "figure"
            | "figure-caption"
            | "footnote"
            | "reference"
            | "link"
            | "math"
            | "header"
            | "footer"
            | "rule"
            | "toc"
            | "cover"
    )
}

fn resolve_design_value(entries: &BTreeMap<String, Assignment>, key: &str) -> Option<Value> {
    let mut value = entries.get(key)?.value.clone();
    let mut visited = HashSet::new();
    for _ in 0..8 {
        let Value::String(reference) = &value else {
            return Some(value);
        };
        let Some(token_key) = reference.strip_prefix('$') else {
            return Some(value);
        };
        if !visited.insert(token_key.to_owned()) {
            return None;
        }
        let token = entries.get(token_key)?;
        if !token_key.starts_with("token.") {
            return None;
        }
        value = token.value.clone();
    }
    None
}

fn validate_v2_semantics(
    file: &str,
    entries: &BTreeMap<String, Assignment>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let report = |key: &str, message: &str, diagnostics: &mut Vec<Diagnostic>| {
        diagnostics.push(Diagnostic {
            file: file.to_owned(),
            line: entries.get(key).map(|a| a.line).unwrap_or(1),
            key: Some(key.to_owned()),
            message: message.to_owned(),
        });
    };
    let number = |key: &str| match resolve_design_value(entries, key) {
        Some(Value::Number(n)) => Some(n),
        _ => None,
    };
    if let Some(Value::String(profile)) = entries.get("extends").map(|a| &a.value) {
        if !is_base_profile(profile) {
            report("extends", "perfil base desconocido", diagnostics);
        }
    }
    if let Some(Value::String(flow)) = entries.get("layout.flow").map(|a| &a.value) {
        if !matches!(flow.as_str(), "continuous" | "section-break") {
            report(
                "layout.flow",
                "flujo debe ser `continuous` o `section-break`",
                diagnostics,
            );
        }
    }

    // Keep all v1-compatible dimensions and palette semantics in v2 as well.
    for key in ["page.width_pt", "page.height_pt"] {
        if number(key).is_some_and(|n| !(72.0..=14_400.0).contains(&n)) {
            report(key, "dimensión debe estar entre 72 y 14400 pt", diagnostics);
        }
    }
    if let Some(Value::NumberList(margins)) = entries.get("page.margin_pt").map(|a| &a.value) {
        if margins.len() != 4
            || margins
                .iter()
                .any(|m| !m.is_finite() || *m < 0.0 || *m > 14_400.0)
        {
            report(
                "page.margin_pt",
                "se requieren cuatro márgenes no negativos en puntos",
                diagnostics,
            );
        } else if margins[0] + margins[2] >= number("page.height_pt").unwrap_or(792.0)
            || margins[1] + margins[3] >= number("page.width_pt").unwrap_or(612.0)
        {
            report(
                "page.margin_pt",
                "los márgenes deben dejar área de composición",
                diagnostics,
            );
        }
    }
    for (key, min, max) in [
        ("layout.body.columns", 1.0, 24.0),
        ("layout.body.gap_pt", 0.0, 144.0),
    ] {
        if let Some(n) = number(key) {
            if n.fract() != 0.0 && key.ends_with("columns") || !(min..=max).contains(&n) {
                report(key, "valor de layout fuera de rango", diagnostics);
            }
        }
    }

    let mut tokens = BTreeMap::<String, (&Value, &Assignment)>::new();
    let token_refs = entries.values().filter(|assignment| {
        matches!(&assignment.value, Value::String(value) if value.starts_with('$'))
    }).count();
    for (key, assignment) in entries {
        if key.starts_with("token.") {
            tokens.insert(key.clone(), (&assignment.value, assignment));
        }
        if key.starts_with("style.") && key.ends_with(".color")
            || key.starts_with("style.")
                && (key.ends_with(".background") || key.ends_with(".border_color"))
            || key.starts_with("ornament.") && (key.ends_with(".fill") || key.ends_with(".stroke"))
            || key.starts_with("region.")
                && (key.ends_with(".background") || key.ends_with(".border_color"))
        {
            if let Value::String(value) = &assignment.value {
                if !value.starts_with('$') && parse_rgb(value).is_none() {
                    report(
                        key,
                        "color debe ser #RRGGBB o una referencia a token",
                        diagnostics,
                    );
                }
            }
        }
        if key.starts_with("font.")
            && key.ends_with(".size_pt")
            && number(key).is_some_and(|n| !(4.0..=144.0).contains(&n))
        {
            report(
                key,
                "tamaño de fuente debe estar entre 4 y 144 pt",
                diagnostics,
            );
        }
        if key.starts_with("style.")
            && key.ends_with(".size_pt")
            && number(key).is_some_and(|n| !(4.0..=144.0).contains(&n))
        {
            report(
                key,
                "tamaño de fuente debe estar entre 4 y 144 pt",
                diagnostics,
            );
        }
        if key.ends_with(".leading_ratio") && number(key).is_some_and(|n| !(0.8..=3.0).contains(&n))
        {
            report(key, "leading_ratio debe estar entre 0.8 y 3.0", diagnostics);
        }
        if key.ends_with(".tracking_pt") && number(key).is_some_and(|n| !(-5.0..=20.0).contains(&n))
        {
            report(key, "tracking_pt debe estar entre -5 y 20 pt", diagnostics);
        }
        if key.ends_with(".optical_scale") && number(key).is_some_and(|n| !(0.8..=1.2).contains(&n))
        {
            report(key, "optical_scale debe estar entre 0.8 y 1.2", diagnostics);
        }
        if key.ends_with(".weight") {
            if let Some(n) = number(key) {
                if n.fract() != 0.0 || !(100.0..=900.0).contains(&n) || n % 100.0 != 0.0 {
                    report(key, "weight debe ser uno de 100, 200, …, 900", diagnostics);
                }
            }
        }
        let numeric_range = if key.ends_with(".heading_level") {
            Some((1.0, 6.0, true))
        } else if key.ends_with(".priority") {
            Some((0.0, 999.0, true))
        } else if key.ends_with(".column")
            || key.ends_with(".column_span")
            || key.ends_with(".columns")
        {
            Some((1.0, 24.0, true))
        } else if key.ends_with(".gap_pt")
            || key.ends_with(".border_width_pt")
            || key.ends_with(".hanging_indent_pt")
            || key.ends_with(".radius_pt")
            || key.ends_with(".stroke_width_pt")
        {
            Some((0.0, 144.0, false))
        } else if key.ends_with(".order") {
            Some((0.0, 100_000.0, true))
        } else {
            None
        };
        if let (Some(value), Some((min, max, integer))) = (number(key), numeric_range) {
            if value < min || value > max || (integer && value.fract() != 0.0) {
                report(
                    key,
                    "valor numérico fuera del rango del esquema",
                    diagnostics,
                );
            }
        }
        if key.ends_with(".padding_pt") || key.ends_with(".margin_pt") {
            if let Some(Value::NumberList(values)) = entries.get(key).map(|a| &a.value) {
                if values.len() != 4 || values.iter().any(|v| !v.is_finite() || *v < 0.0) {
                    report(key, "se requieren cuatro medidas no negativas", diagnostics);
                }
            }
        }
        if key.ends_with(".rect_pt") {
            if let Some(Value::NumberList(values)) = entries.get(key).map(|a| &a.value) {
                let line_ornament = key
                    .strip_prefix("ornament.")
                    .and_then(|rest| rest.split_once('.').map(|(id, _)| id))
                    .and_then(|id| entries.get(&format!("ornament.{id}.kind")))
                    .is_some_and(|assignment| assignment.value == Value::String("line".into()));
                let invalid_extent = if line_ornament {
                    values.get(2).is_some_and(|width| *width < 0.0)
                        || values.get(3).is_some_and(|height| *height < 0.0)
                        || (values.get(2) == Some(&0.0) && values.get(3) == Some(&0.0))
                } else {
                    values.get(2).is_some_and(|width| *width <= 0.0)
                        || values.get(3).is_some_and(|height| *height <= 0.0)
                };
                if values.len() != 4 || invalid_extent {
                    report(
                        key,
                        "rect_pt requiere [x, y, ancho, alto] con dimensiones válidas",
                        diagnostics,
                    );
                }
            }
        }
        if key.starts_with("region.") && key.ends_with(".role") {
            if let Value::String(role) = &assignment.value {
                if !matches!(role.as_str(), "cover" | "header" | "body" | "footer") {
                    report(key, "rol de región no admitido", diagnostics);
                }
            }
        }
        if key.starts_with("region.") && key.ends_with(".border_side") {
            if let Value::String(side) = &assignment.value {
                if !side.starts_with('$')
                    && !matches!(side.as_str(), "all" | "top" | "right" | "bottom" | "left")
                {
                    report(
                        key,
                        "border_side debe ser all, top, right, bottom o left",
                        diagnostics,
                    );
                }
            }
        }
        if key.starts_with("layout.") && key.ends_with(".mode") {
            if let Value::String(mode) = &assignment.value {
                if !matches!(
                    mode.as_str(),
                    "flow" | "columns" | "grid" | "stack" | "overlay"
                ) {
                    report(
                        key,
                        "modo debe ser flow, columns, grid, stack u overlay",
                        diagnostics,
                    );
                }
            }
        }
    }
    for (key, assignment) in entries {
        if key.starts_with("token.color.") {
            if let Value::String(color) = &assignment.value {
                if !color.starts_with('$') && parse_rgb(color).is_none() {
                    report(
                        key,
                        "token de color debe ser #RRGGBB o referencia",
                        diagnostics,
                    );
                }
            }
        }
        if key.starts_with("font.") && key.ends_with(".file") {
            if let Value::String(path) = &assignment.value {
                if !safe_relative_asset(path)
                    || !(path.to_ascii_lowercase().ends_with(".ttf")
                        || path.to_ascii_lowercase().ends_with(".otf"))
                {
                    report(
                        key,
                        "la fuente debe ser una ruta relativa local .ttf/.otf segura",
                        diagnostics,
                    );
                }
            }
        }
        if key.starts_with("font.") && key.ends_with(".fallbacks") {
            let role = key
                .strip_prefix("font.")
                .and_then(|rest| rest.strip_suffix(".fallbacks"))
                .unwrap_or("");
            let has_primary = entries.contains_key(&format!("font.{role}.file"))
                || entries.contains_key(&format!("font.{role}"));
            if !has_primary {
                report(
                    key,
                    "fallbacks requiere una fuente primaria para el rol",
                    diagnostics,
                );
            }
            if let Value::StringList(paths) = &assignment.value {
                if paths.len() > 8
                    || paths.iter().any(|path| {
                        !safe_relative_asset(path)
                            || !(path.to_ascii_lowercase().ends_with(".ttf")
                                || path.to_ascii_lowercase().ends_with(".otf"))
                    })
                {
                    report(
                        key,
                        "fallbacks requiere hasta ocho rutas locales .ttf/.otf seguras",
                        diagnostics,
                    );
                }
            }
        }
    }
    if tokens.len() > 256 || token_refs > 256 {
        report(
            "token",
            "se permiten hasta 256 tokens/referencias",
            diagnostics,
        );
    }
    let count_named = |prefix: &str| {
        entries
            .keys()
            .filter_map(|key| {
                let rest = key.strip_prefix(prefix)?;
                rest.split_once('.').map(|(name, _)| name)
            })
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    };
    let limits = limits_for(2);
    for (prefix, limit, label) in [
        ("region.", limits.regions, "regiones"),
        ("selector.", 256, "selectores"),
        ("ornament.", 32, "adornos"),
    ] {
        if count_named(prefix) > limit {
            report(
                prefix.trim_end_matches('.'),
                &format!("se permiten hasta {limit} {label}"),
                diagnostics,
            );
        }
    }

    // Resolve static references, with no interpolation into asset paths.
    for (key, assignment) in entries {
        let Value::String(reference) = &assignment.value else {
            continue;
        };
        if !reference.starts_with('$') {
            continue;
        }
        let is_asset = key.ends_with(".file") || key.ends_with(".asset");
        let mut current = reference.as_str();
        let mut visited = HashSet::new();
        let mut resolved = None;
        for _ in 0..8 {
            let Some(next_key) = current.strip_prefix('$') else {
                break;
            };
            if !visited.insert(next_key.to_owned()) {
                break;
            }
            match tokens.get(next_key) {
                Some((Value::String(next), _)) if next.starts_with('$') => current = next,
                Some((target, _)) => {
                    resolved = Some(*target);
                    break;
                }
                None => break,
            }
        }
        let expected = value_kind_for_version(key, 2);
        if is_asset
            || resolved.is_none()
            || expected.is_some_and(|kind| !matches_kind(resolved.unwrap(), kind))
        {
            diagnostics.push(Diagnostic {
                file: file.to_owned(),
                line: assignment.line,
                key: Some(key.clone()),
                message: if is_asset {
                    "no se permiten referencias de token en rutas de activos".into()
                } else {
                    "referencia de token inexistente, cíclica, demasiado profunda o de tipo incompatible".into()
                },
            });
        }
    }

    let names = |prefix: &str| -> std::collections::BTreeSet<String> {
        entries
            .keys()
            .filter_map(|key| {
                let rest = key.strip_prefix(prefix)?;
                let (name, _) = rest.split_once('.')?;
                Some(name.to_owned())
            })
            .collect()
    };
    let styles = names("style.");
    let regions = names("region.");
    let page_width = number("page.width_pt").unwrap_or(612.0);
    let page_height = number("page.height_pt").unwrap_or(792.0);
    let mut rects: Vec<(String, [f64; 4], String)> = Vec::new();
    for id in &regions {
        let rect_key = format!("region.{id}.rect_pt");
        let role_key = format!("region.{id}.role");
        if !valid_region_id(id) {
            report(&rect_key, "id de región inválido", diagnostics);
        }
        let rect = match entries.get(&rect_key).map(|a| &a.value) {
            Some(Value::NumberList(values)) if values.len() == 4 => {
                Some([values[0], values[1], values[2], values[3]])
            }
            _ => {
                report(
                    &rect_key,
                    "cada región requiere rect_pt = [x, y, ancho, alto]",
                    diagnostics,
                );
                None
            }
        };
        let role = match entries.get(&role_key).map(|a| &a.value) {
            Some(Value::String(role))
                if matches!(role.as_str(), "cover" | "header" | "body" | "footer") =>
            {
                Some(role.clone())
            }
            _ => {
                report(
                    &role_key,
                    "cada región requiere un role válido",
                    diagnostics,
                );
                None
            }
        };
        if let Some(rect) = rect {
            let [x, y, width, height] = rect;
            if !x.is_finite()
                || !y.is_finite()
                || !width.is_finite()
                || !height.is_finite()
                || x < 0.0
                || y < 0.0
                || width <= 0.0
                || height <= 0.0
                || x + width > page_width
                || y + height > page_height
            {
                report(
                    &rect_key,
                    "región fuera de página o con área no positiva",
                    diagnostics,
                );
            }
            if let Some(role) = role {
                let master_key = format!("region.{id}.master");
                let master = match entries.get(&master_key).map(|a| &a.value) {
                    Some(Value::String(master)) => master.clone(),
                    _ => role,
                };
                rects.push((id.clone(), rect, master));
            }
        }
        for suffix in ["columns", "gap_pt"] {
            let key = format!("region.{id}.{suffix}");
            if let Some(value) = number(&key) {
                let valid = if suffix == "columns" {
                    value.fract() == 0.0 && (1.0..=24.0).contains(&value)
                } else {
                    (0.0..=144.0).contains(&value)
                };
                if !valid {
                    report(&key, "valor de región fuera de rango", diagnostics);
                }
            }
        }
    }
    for i in 0..rects.len() {
        for j in i + 1..rects.len() {
            let (id_a, a, master_a) = &rects[i];
            let (id_b, b, master_b) = &rects[j];
            if master_a == master_b
                && a[0] < b[0] + b[2]
                && b[0] < a[0] + a[2]
                && a[1] < b[1] + b[3]
                && b[1] < a[1] + a[3]
            {
                let key = format!("region.{id_b}.rect_pt");
                report(
                    &key,
                    &format!("la región se solapa con {id_a:?} en el mismo maestro"),
                    diagnostics,
                );
            }
        }
    }
    let mut roles_seen = BTreeMap::<String, String>::new();
    for id in &regions {
        if let Some(Value::String(role)) = entries
            .get(&format!("region.{id}.role"))
            .map(|assignment| &assignment.value)
        {
            if let Some(previous) = roles_seen.insert(role.clone(), id.clone()) {
                report(
                    &format!("region.{id}.role"),
                    &format!("el rol {role:?} ya está asignado a la región {previous:?}"),
                    diagnostics,
                );
            }
        }
    }
    let selector_names = names("selector.");
    for selector in &selector_names {
        let prefix = format!("selector.{selector}.");
        let predicates = [
            "component",
            "label",
            "heading_level",
            "within",
            "occurrence",
        ]
        .iter()
        .filter(|name| entries.contains_key(&format!("{prefix}{name}")))
        .count();
        let actions = ["style", "region", "order", "column", "column_span"]
            .iter()
            .filter(|name| entries.contains_key(&format!("{prefix}{name}")))
            .count();
        if predicates == 0 || predicates > 4 || actions == 0 {
            report(
                &prefix,
                "selector requiere 1–4 predicados y al menos una acción",
                diagnostics,
            );
        }
    }
    for (key, assignment) in entries {
        let Value::String(value) = &assignment.value else {
            continue;
        };
        let invalid = if key.ends_with(".component") {
            !v2_component(value)
        } else if key.ends_with(".heading_level") {
            value.parse::<u8>().map_or(true, |n| !(1..=6).contains(&n))
        } else if key.ends_with(".occurrence") {
            !matches!(value.as_str(), "first" | "last" | "odd" | "even")
                && value.parse::<u32>().map_or(true, |n| n == 0)
        } else if key.ends_with(".style") {
            !styles.contains(value)
        } else if key.ends_with(".region") {
            !regions.contains(value)
        } else if key.ends_with(".align") {
            !matches!(
                value.as_str(),
                "left" | "center" | "right" | "justify" | "start" | "end"
            )
        } else {
            false
        };
        if invalid {
            report(
                key,
                "valor de selector/estilo/layout no definido por el esquema",
                diagnostics,
            );
        }
    }
    for (prefix, nameset) in [
        ("selector", selector_names),
        ("placement", names("placement.")),
    ] {
        for name in nameset {
            let base = format!("{prefix}.{name}");
            let region = match entries.get(&format!("{base}.region")).map(|a| &a.value) {
                Some(Value::String(region)) if regions.contains(region) => region.as_str(),
                _ => "body",
            };
            let column = number(&format!("{base}.column"));
            let span = number(&format!("{base}.column_span"));
            if column.is_none() && span.is_none() {
                continue;
            }
            let columns = number(&format!("region.{region}.columns"))
                .or_else(|| number("layout.body.columns"))
                .unwrap_or(1.0);
            let start = column.unwrap_or(1.0);
            let end = start + span.unwrap_or(1.0) - 1.0;
            if start < 1.0 || end > columns {
                report(
                    &format!("{base}.column"),
                    &format!(
                        "placement ocupa columnas {start:.0}–{end:.0}, pero la región {region:?} tiene {columns:.0} columna(s)"
                    ),
                    diagnostics,
                );
            }
        }
    }
    let ornaments = names("ornament.");
    let page_width = number("page.width_pt").unwrap_or(612.0);
    let page_height = number("page.height_pt").unwrap_or(792.0);
    for ornament in &ornaments {
        let prefix = format!("ornament.{ornament}.");
        let kind_key = format!("{prefix}kind");
        let kind = match entries.get(&kind_key).map(|assignment| &assignment.value) {
            Some(Value::String(kind))
                if matches!(kind.as_str(), "line" | "rect" | "circle" | "image") =>
            {
                kind.as_str()
            }
            _ => {
                report(
                    &kind_key,
                    "kind requiere line, rect, circle o image",
                    diagnostics,
                );
                continue;
            }
        };
        if kind == "image" {
            report(
                &kind_key,
                "ornament image no está implementado por ambos renderizadores",
                diagnostics,
            );
        }
        let rect_key = format!("{prefix}rect_pt");
        let rect = match entries.get(&rect_key).map(|assignment| &assignment.value) {
            Some(Value::NumberList(values)) if values.len() == 4 => {
                [values[0], values[1], values[2], values[3]]
            }
            _ => {
                report(
                    &rect_key,
                    "cada adorno requiere rect_pt = [x, y, ancho, alto]",
                    diagnostics,
                );
                continue;
            }
        };
        let [x, y, width, height] = rect;
        let valid_extent = if kind == "line" {
            width >= 0.0 && height >= 0.0 && (width > 0.0 || height > 0.0)
        } else {
            width > 0.0 && height > 0.0
        };
        if !x.is_finite()
            || !y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || x < 0.0
            || y < 0.0
            || x + width > page_width
            || y + height > page_height
            || !valid_extent
        {
            report(
                &rect_key,
                "adorno fuera de página o con área no válida",
                diagnostics,
            );
        }
        let fill = entries.contains_key(&format!("{prefix}fill"));
        let stroke = entries.contains_key(&format!("{prefix}stroke"));
        if kind != "line" && !fill && !stroke {
            report(
                &kind_key,
                "rect y circle requieren fill o stroke",
                diagnostics,
            );
        }
        if kind == "line" && !stroke {
            report(
                &format!("{prefix}stroke"),
                "line requiere stroke",
                diagnostics,
            );
        }
        if let Some(Value::String(layer)) = entries.get(&format!("{prefix}layer")).map(|a| &a.value)
        {
            if !matches!(layer.as_str(), "background" | "foreground") {
                report(
                    &format!("{prefix}layer"),
                    "layer debe ser background o foreground",
                    diagnostics,
                );
            }
        }
    }
    for style in &styles {
        let base_key = format!("style.{style}.extends");
        if !entries.contains_key(&base_key) {
            continue;
        }
        let mut current = style.as_str();
        let mut visited = HashSet::new();
        let mut invalid = false;
        for _ in 0..8 {
            if !visited.insert(current.to_owned()) {
                invalid = true;
                break;
            }
            let key = format!("style.{current}.extends");
            let Some(Value::String(parent)) = entries.get(&key).map(|a| &a.value) else {
                break;
            };
            if !styles.contains(parent) {
                invalid = true;
                break;
            }
            current = parent;
        }
        if !invalid {
            invalid = entries.contains_key(&format!("style.{current}.extends"));
        }
        if invalid {
            report(
                &base_key,
                "herencia de estilos inexistente, cíclica o superior a ocho niveles",
                diagnostics,
            );
        }
    }
}

fn parse_rgb(value: &str) -> Option<Rgb> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.as_bytes().iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    Some(Rgb {
        red: u8::from_str_radix(&hex[0..2], 16).ok()?,
        green: u8::from_str_radix(&hex[2..4], 16).ok()?,
        blue: u8::from_str_radix(&hex[4..6], 16).ok()?,
    })
}

fn matches_kind(value: &Value, expected: ValueKind) -> bool {
    matches!(
        (value, expected),
        (Value::String(_), ValueKind::String)
            | (Value::Bool(_), ValueKind::Bool)
            | (Value::Number(_), ValueKind::Number)
            | (Value::NumberList(_), ValueKind::NumberList)
            | (Value::StringList(_), ValueKind::StringList)
    )
}

fn is_base_profile(name: &str) -> bool {
    matches!(
        name,
        "article"
            | "magazine"
            | "apa"
            | "ieee"
            | "book"
            | "slides"
            | "poster-a0"
            | "poster-a1"
            | "letter"
            | "memo"
    )
}

fn validate_semantics(
    file: &str,
    entries: &BTreeMap<String, Assignment>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let number = |key: &str| match entries.get(key).map(|a| &a.value) {
        Some(Value::Number(n)) => Some(*n),
        _ => None,
    };
    let report = |key: &str, message: String, diagnostics: &mut Vec<Diagnostic>| {
        diagnostics.push(Diagnostic {
            file: file.to_owned(),
            line: entries.get(key).map(|a| a.line).unwrap_or(1),
            key: Some(key.to_owned()),
            message,
        });
    };

    let width = number("page.width_pt");
    let height = number("page.height_pt");
    for (key, value) in [("page.width_pt", width), ("page.height_pt", height)] {
        if let Some(value) = value {
            if !(72.0..=14_400.0).contains(&value) {
                report(
                    key,
                    "dimensión debe estar entre 72 y 14400 pt".into(),
                    diagnostics,
                );
            }
        }
    }

    if let Some(assignment) = entries.get("page.margin_pt") {
        if let Value::NumberList(margins) = &assignment.value {
            if margins.len() != 4 || margins.iter().any(|m| *m < 0.0 || *m > 14_400.0) {
                report(
                    "page.margin_pt",
                    "se requieren cuatro márgenes no negativos en puntos".into(),
                    diagnostics,
                );
            } else {
                if let Some(height) = height {
                    if margins[0] + margins[2] >= height {
                        report(
                            "page.margin_pt",
                            "márgenes superior e inferior deben dejar área de página".into(),
                            diagnostics,
                        );
                    }
                }
                if let Some(width) = width {
                    if margins[1] + margins[3] >= width {
                        report(
                            "page.margin_pt",
                            "márgenes derecho e izquierdo deben dejar área de página".into(),
                            diagnostics,
                        );
                    }
                }
            }
        }
    }

    for key in [
        "palette.ink",
        "palette.accent",
        "palette.background",
        "palette.soft",
        "palette.rule",
    ] {
        if let Some(assignment) = entries.get(key) {
            if let Value::String(color) = &assignment.value {
                let bytes = color.as_bytes();
                if bytes.len() != 7
                    || bytes[0] != b'#'
                    || !bytes[1..].iter().all(u8::is_ascii_hexdigit)
                {
                    report(
                        key,
                        "color debe usar el formato hexadecimal #RRGGBB".into(),
                        diagnostics,
                    );
                }
            }
        }
    }

    for key in ["layout.body.columns"] {
        if let Some(value) = number(key) {
            if value.fract() != 0.0 || !(1.0..=8.0).contains(&value) {
                report(
                    key,
                    "el número de columnas debe ser un entero entre 1 y 8".into(),
                    diagnostics,
                );
            }
        }
    }
    for key in ["layout.body.gap_pt"] {
        if let Some(value) = number(key) {
            if !(0.0..=144.0).contains(&value) {
                report(
                    key,
                    "la separación debe estar entre 0 y 144 pt".into(),
                    diagnostics,
                );
            }
        }
    }
    if let Some(assignment) = entries.get("layout.flow") {
        if let Value::String(flow) = &assignment.value {
            if !matches!(flow.as_str(), "continuous" | "section-break") {
                report(
                    "layout.flow",
                    "flujo debe ser `continuous` o `section-break`".into(),
                    diagnostics,
                );
            }
        }
    }

    for (role, primary_key) in [
        ("body", "font.body"),
        ("heading", "font.heading"),
        ("caption", "font.caption"),
        ("mono", "font.mono"),
    ] {
        let fallback_key = format!("font.{role}.fallbacks");
        let mut paths: Vec<(String, String)> = Vec::new();
        if let Some(assignment) = entries.get(primary_key) {
            if let Value::String(path) = &assignment.value {
                paths.push((primary_key.to_owned(), path.clone()));
            }
        }
        if let Some(assignment) = entries.get(&fallback_key) {
            if let Value::String(list) = &assignment.value {
                let fallback_paths: Vec<_> = list.split(';').map(str::trim).collect();
                if fallback_paths.len() > 8 {
                    report(
                        &fallback_key,
                        "se permiten como máximo ocho fuentes fallback por rol".into(),
                        diagnostics,
                    );
                }
                if fallback_paths.iter().any(|path| path.is_empty()) {
                    report(
                        &fallback_key,
                        "la lista de fallbacks usa rutas separadas por `;` y no admite elementos vacíos"
                            .into(),
                        diagnostics,
                    );
                }
                if !fallback_paths.is_empty() && !entries.contains_key(primary_key) {
                    report(
                        &fallback_key,
                        format!("font.{role} requiere una fuente primaria"),
                        diagnostics,
                    );
                }
                for (index, path) in fallback_paths.into_iter().enumerate() {
                    let key = format!("font.{role}.fallbacks[{}]", index + 1);
                    paths.push((key, path.to_owned()));
                }
            }
        }
        for (key, path) in paths {
            if !safe_relative_asset(&path)
                || !(path.to_ascii_lowercase().ends_with(".ttf")
                    || path.to_ascii_lowercase().ends_with(".otf"))
            {
                report(
                    &key,
                    "la fuente debe ser una ruta relativa local .ttf/.otf sin traversal ni URL"
                        .into(),
                    diagnostics,
                );
            }
        }
    }

    let mut region_ids = std::collections::BTreeSet::new();
    for key in entries.keys() {
        let parts: Vec<&str> = key.split('.').collect();
        if parts.len() == 3 && parts[0] == "region" {
            region_ids.insert(parts[1].to_owned());
        }
    }
    if region_ids.len() > MAX_REGIONS {
        report(
            "region",
            format!("no se permiten más de {MAX_REGIONS} regiones"),
            diagnostics,
        );
    }

    let mut rectangles: Vec<(String, [f64; 4], String, usize)> = Vec::new();
    let mut used_roles = std::collections::BTreeSet::new();
    for id in region_ids {
        let prefix = format!("region.{id}");
        let rect_key = format!("{prefix}.rect_pt");
        let role_key = format!("{prefix}.role");
        let first_key = entries
            .keys()
            .find(|key| key.starts_with(&format!("{prefix}.")))
            .cloned()
            .unwrap_or_else(|| prefix.clone());
        if !valid_region_id(&id) {
            report(&first_key, "id de región inválido".into(), diagnostics);
        }
        let rect = match entries.get(&rect_key).map(|a| &a.value) {
            Some(Value::NumberList(values)) if values.len() == 4 => {
                Some([values[0], values[1], values[2], values[3]])
            }
            Some(Value::NumberList(_)) => {
                report(
                    &rect_key,
                    "el rectángulo requiere [x, y, ancho, alto]".into(),
                    diagnostics,
                );
                None
            }
            _ => {
                report(
                    &rect_key,
                    "cada región requiere `rect_pt`".into(),
                    diagnostics,
                );
                None
            }
        };
        let role = match entries.get(&role_key).map(|a| &a.value) {
            Some(Value::String(role))
                if matches!(role.as_str(), "cover" | "header" | "body" | "footer") =>
            {
                if matches!(role.as_str(), "cover" | "header" | "body" | "footer")
                    && !used_roles.insert(role.clone())
                {
                    report(
                        &role_key,
                        format!("el rol {role:?} solo puede declararse una vez"),
                        diagnostics,
                    );
                }
                Some(role.clone())
            }
            Some(Value::String(_)) => {
                report(
                    &role_key,
                    "rol debe ser cover, header, body o footer".into(),
                    diagnostics,
                );
                None
            }
            _ => {
                report(&role_key, "cada región requiere `role`".into(), diagnostics);
                None
            }
        };
        if let Some(rect) = rect {
            let [x, y, w, h] = rect;
            if x < 0.0 || y < 0.0 || w <= 0.0 || h <= 0.0 {
                report(
                    &rect_key,
                    "x/y no pueden ser negativos y ancho/alto deben ser positivos".into(),
                    diagnostics,
                );
            }
            if x + w > 14_400.0 || y + h > 14_400.0 {
                report(
                    &rect_key,
                    "el rectángulo excede el máximo de página de 14400 pt".into(),
                    diagnostics,
                );
            }
            if width.is_some_and(|page_w| x + w > page_w)
                || height.is_some_and(|page_h| y + h > page_h)
            {
                report(
                    &rect_key,
                    "la región debe quedar dentro de la página".into(),
                    diagnostics,
                );
            }
            let columns_key = format!("{prefix}.columns");
            if let Some(value) = number(&columns_key) {
                if value.fract() != 0.0 || !(1.0..=8.0).contains(&value) {
                    report(
                        &columns_key,
                        "columnas debe ser un entero entre 1 y 8".into(),
                        diagnostics,
                    );
                }
                if role.as_deref() != Some("body") {
                    report(
                        &columns_key,
                        "solo el rol body admite columnas".into(),
                        diagnostics,
                    );
                }
            }
            let gap_key = format!("{prefix}.gap_pt");
            if let Some(value) = number(&gap_key) {
                if !(0.0..=144.0).contains(&value) {
                    report(
                        &gap_key,
                        "gap debe estar entre 0 y 144 pt".into(),
                        diagnostics,
                    );
                }
                if role.as_deref() != Some("body") {
                    report(&gap_key, "solo el rol body admite gap".into(), diagnostics);
                }
            }
            if let Some(role) = role {
                let line = entries.get(&rect_key).map(|a| a.line).unwrap_or(1);
                rectangles.push((id, rect, role, line));
            }
        }
    }

    for i in 0..rectangles.len() {
        for j in (i + 1)..rectangles.len() {
            let (id_a, a, _, _) = &rectangles[i];
            let (id_b, b, _, line) = &rectangles[j];
            if a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
            {
                diagnostics.push(Diagnostic {
                    file: file.to_owned(),
                    line: *line,
                    key: Some(format!("region.{id_b}.rect_pt")),
                    message: format!("la región se solapa con {id_a:?}"),
                });
            }
        }
    }
}

fn valid_region_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    matches!(bytes.next(), Some(b'a'..=b'z'))
        && id.len() <= 32
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn safe_relative_asset(path: &str) -> bool {
    if path.is_empty()
        || path.len() > MAX_TEXT_BYTES
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.starts_with('~')
        || path.contains(':')
    {
        return false;
    }
    path.as_bytes()
        .split(|byte| *byte == b'/' || *byte == 92)
        .all(|part| !part.is_empty() && part != b"." && part != b"..")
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

fn parse_value(raw: &str, version: u8) -> Result<Value, String> {
    if !(raw.starts_with('[') || raw.ends_with(']')) {
        return parse_scalar(raw);
    }
    if !(raw.starts_with('[') && raw.ends_with(']')) {
        return Err("lista sin corchete de cierre/apertura".into());
    }
    let inner = &raw[1..raw.len() - 1];
    if inner.trim().is_empty() {
        return Ok(Value::NumberList(Vec::new()));
    }
    if version == 1 {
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

    let items = split_list_items(inner)?;
    let parsed = items
        .iter()
        .map(|item| parse_scalar(item.trim()))
        .collect::<Result<Vec<_>, _>>()?;
    match parsed.first() {
        Some(Value::Number(_)) if parsed.iter().all(|value| matches!(value, Value::Number(_))) => {
            Ok(Value::NumberList(
                parsed
                    .into_iter()
                    .map(|value| match value {
                        Value::Number(value) => value,
                        _ => unreachable!(),
                    })
                    .collect(),
            ))
        }
        Some(Value::String(_)) if parsed.iter().all(|value| matches!(value, Value::String(_))) => {
            Ok(Value::StringList(
                parsed
                    .into_iter()
                    .map(|value| match value {
                        Value::String(value) => value,
                        _ => unreachable!(),
                    })
                    .collect(),
            ))
        }
        Some(Value::Bool(_)) if parsed.iter().all(|value| matches!(value, Value::Bool(_))) => {
            Ok(Value::BoolList(
                parsed
                    .into_iter()
                    .map(|value| match value {
                        Value::Bool(value) => value,
                        _ => unreachable!(),
                    })
                    .collect(),
            ))
        }
        _ => Err("las listas deben ser homogéneas y contener solo escalares".into()),
    }
}

fn parse_scalar(raw: &str) -> Result<Value, String> {
    if raw.starts_with('"') {
        return parse_string(raw).map(Value::String);
    }
    match raw {
        "true" => return Ok(Value::Bool(true)),
        "false" => return Ok(Value::Bool(false)),
        _ => {}
    }
    parse_number(raw).map(Value::Number)
}

fn split_list_items(inner: &str) -> Result<Vec<&str>, String> {
    let mut items = Vec::new();
    let mut start = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in inner.char_indices() {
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
        } else if ch == ',' {
            items.push(&inner[start..index]);
            start = index + ch.len_utf8();
        }
    }
    if quoted || escaped {
        return Err("cadena sin cierre en lista".into());
    }
    items.push(&inner[start..]);
    if items.iter().any(|item| item.trim().is_empty()) {
        return Err("elemento vacío en lista".into());
    }
    Ok(items)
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
    fn valida_esquema_y_expone_tokens_tipados() {
        let source = r##"durt_version = 1
extends = "article"
page.width_pt = 612
palette.ink = "#112233"
layout.body.columns = 2
"##;
        let template = parse("valida.durt", source).unwrap().validate().unwrap();
        assert_eq!(template.base_profile(), Some("article"));
        assert_eq!(template.get("page.width_pt"), Some(&Value::Number(612.0)));
        assert_eq!(
            template.get("layout.body.columns"),
            Some(&Value::Number(2.0))
        );
    }

    #[test]
    fn rechaza_claves_desconocidas_duplicadas_y_tipos_incorrectos() {
        let source = r#"durt_version = 1
page.width_pt = 612
page.width_pt = 600
surprise.key = true
palette.ink = 7
"#;
        let errors = parse("schema.durt", source)
            .unwrap()
            .validate()
            .unwrap_err();
        assert_eq!(errors.len(), 3);
        assert!(errors
            .iter()
            .any(|e| e.message == "clave duplicada" && e.line == 3));
        assert!(errors
            .iter()
            .any(|e| e.message.contains("clave desconocida") && e.line == 4));
        assert!(errors
            .iter()
            .any(|e| e.message.contains("tipo incorrecto") && e.line == 5));
    }

    #[test]
    fn version_y_perfil_base_desconocidos_se_rechazan() {
        let version = parse(
            "future.durt",
            r#"durt_version = 3
extends = "article"
"#,
        )
        .unwrap()
        .validate()
        .unwrap_err();
        assert!(version.iter().any(|e| e.message.contains("no soportada")));
        let base = parse(
            "base.durt",
            r#"durt_version = 1
extends = "unknown"
"#,
        )
        .unwrap()
        .validate()
        .unwrap_err();
        assert!(base
            .iter()
            .any(|e| e.message.contains("perfil base desconocido")));
    }

    #[test]
    fn v2_acepta_listas_homogeneas_tokens_y_estilos_tipados() {
        let source = r##"durt_version = 2
extends = "article"
token.color.ink = "#132238"
token.space.unit_pt = 4
style.title.size_pt = "$token.space.unit_pt"
page.margin_pt = [44, 42, 50, 42]
style.body.size_pt = 10.5
style.body.leading_ratio = 1.42
style.body.color = "$token.color.ink"
font.body.file = "fonts/Body.ttf"
font.body.fallbacks = ["fonts/Latin.ttf", "fonts/CJK.ttf"]
selector.hero.component = "figure"
selector.hero.label = "fig:main"
selector.hero.style = "body"
ornament.bar.kind = "rect"
ornament.bar.rect_pt = [42, 44, 180, 5]
ornament.bar.fill = "#E85D3F"
ornament.bar.layer = "foreground"
"##;
        let parsed = parse("v2.durt", source).unwrap();
        assert_eq!(
            parsed.assignments[10].value,
            Value::StringList(vec!["fonts/Latin.ttf".into(), "fonts/CJK.ttf".into()])
        );
        let template = parsed.validate().unwrap();
        assert_eq!(template.version, 2);
        assert_eq!(
            template.get("style.body.size_pt"),
            Some(&Value::Number(10.5))
        );
        let model = template.design_model();
        assert_eq!(model.version, 2);
        assert_eq!(model.get("style.title.size_pt"), Some(&Value::Number(4.0)));
        assert_eq!(
            model.get("style.body.color"),
            Some(&Value::String("#132238".into()))
        );
        let overrides = template.style_overrides();
        assert_eq!(overrides.palette.ink, parse_rgb("#132238"));
        assert_eq!(overrides.fonts.body.as_deref(), Some("fonts/Body.ttf"));
        assert_eq!(overrides.fonts.body_fallbacks.len(), 2);
    }

    #[test]
    fn modelo_v2_cascada_herencia_y_selector_de_label_deterministicamente() {
        let source = r##"durt_version = 2
extends = "article"
region.body.rect_pt = [40, 40, 532, 712]
region.body.role = "body"
style.figure.color = "#112233"
style.card.extends = "figure"
style.card.background = "#F4F1E8"
style.hero.extends = "card"
style.hero.border_width_pt = 2
style.last.border_width_pt = 3
style.context.background = "#DDEEFF"
selector.context.component = "figure"
selector.context.within = "sec:parent"
selector.context.style = "context"
selector.context.priority = 50
selector.figure.component = "figure"
selector.figure.style = "card"
selector.hero.component = "figure"
selector.hero.label = "fig:main"
selector.hero.style = "hero"
selector.hero.region = "body"
selector.hero.priority = 30
selector.last.component = "figure"
selector.last.occurrence = "last"
selector.last.style = "last"
"##;
        let model = parse("cascade.durt", source)
            .unwrap()
            .validate()
            .unwrap()
            .design_model();
        let style = model.resolve_style(StyleContext {
            component: "figure",
            label: Some("fig:main"),
            heading_level: None,
            within: Some("sec:parent sub:child"),
            occurrence: 1,
            is_last: true,
        });
        assert_eq!(
            style.properties.get("color"),
            Some(&Value::String("#112233".into()))
        );
        assert_eq!(
            style.properties.get("background"),
            Some(&Value::String("#DDEEFF".into()))
        );
        assert_eq!(
            style.properties.get("border_width_pt"),
            Some(&Value::Number(2.0))
        );
        assert_eq!(style.region.as_deref(), Some("body"));
    }

    #[test]
    fn v2_rechaza_listas_mixtas_referencias_rotas_y_versiones_desconocidas() {
        let mixed = "durt_version = 2\npage.margin_pt = [1, \"mixed\"]\n";
        assert!(parse("mixed-v2.durt", mixed).is_err());
        let dangling = r##"durt_version = 2
token.color.ink = "$token.color.missing"
style.body.color = "$token.color.ink"
"##;
        let errors = parse("dangling-v2.durt", dangling)
            .unwrap()
            .validate()
            .unwrap_err();
        assert!(errors
            .iter()
            .any(|error| error.message.contains("referencia de token")));
    }

    #[test]
    fn aplica_limites_de_codificacion_y_tamano() {
        let too_large = vec![b'a'; MAX_TEMPLATE_BYTES + 1];
        assert!(parse_bytes("large.durt", &too_large).unwrap_err()[0]
            .message
            .contains("excede el límite"));
        let invalid_utf8 = b"durt_version = 1\n\xff";
        let utf8_error = parse_bytes("utf8.durt", invalid_utf8).unwrap_err();
        assert_eq!(utf8_error[0].line, 2);
        assert!(parse("bom.durt", "\u{feff}durt_version = 1").is_err());
        assert!(parse("nul.durt", "durt_version = 1\nvalue = \"\0\"\n").is_err());

        let long_line = format!("durt_version = 1\n#{}\n", "x".repeat(MAX_LINE_BYTES));
        assert!(parse("line.durt", &long_line)
            .unwrap_err()
            .iter()
            .any(|e| e.message.contains("línea excede")));
        let at_line_limit = format!(
            "durt_version = 1\n{}",
            "#x\n".repeat(MAX_PHYSICAL_LINES - 1)
        );
        assert!(parse("line-limit.durt", &at_line_limit).is_ok());
        let many_lines = format!("durt_version = 1\n{}", "#x\n".repeat(MAX_PHYSICAL_LINES));
        assert!(parse("lines.durt", &many_lines)
            .unwrap_err()
            .iter()
            .any(|e| e.message.contains("líneas físicas")));

        let mut many_assignments = String::from("durt_version = 1\n");
        for i in 0..MAX_ASSIGNMENTS {
            many_assignments.push_str(&format!("key{i} = 1\n"));
        }
        assert!(parse("assignments.durt", &many_assignments)
            .unwrap_err()
            .iter()
            .any(|e| e.message.contains("asignaciones")));
        let too_long_text = format!(
            "durt_version = 1\nfont.body = \"{}\"\n",
            "a".repeat(MAX_TEXT_BYTES + 1)
        );
        assert!(parse("text.durt", &too_long_text)
            .unwrap_err()
            .iter()
            .any(|e| e.message.contains("texto excede")));
    }

    #[test]
    fn valida_geometria_regiones_fuentes_y_tokens() {
        let source = r##"durt_version = 1
page.width_pt = 612
page.height_pt = 792
page.margin_pt = [40, 40, 40, 40]
palette.ink = "#112233"
font.body = "fonts/Body.ttf"
layout.body.columns = 2
layout.body.gap_pt = 18
layout.flow = "continuous"
region.cover.rect_pt = [0, 0, 612, 100]
region.cover.role = "cover"
region.body.rect_pt = [0, 100, 612, 692]
region.body.role = "body"
region.body.columns = 2
region.body.gap_pt = 18
"##;
        let template = parse("layout.durt", source).unwrap().validate().unwrap();
        assert_eq!(template.base_profile(), None);

        let invalid = r##"durt_version = 1
page.width_pt = 71
page.height_pt = 792
page.margin_pt = [40, 40, 40, 40]
palette.ink = "red"
font.body = "../private.ttf"
layout.body.columns = 9
layout.body.gap_pt = 145
layout.flow = "float"
region.Body.rect_pt = [0, 0, 90, 800]
region.Body.role = "body"
"##;
        let errors = parse("bad-layout.durt", invalid)
            .unwrap()
            .validate()
            .unwrap_err();
        assert!(errors
            .iter()
            .any(|e| e.key.as_deref() == Some("page.width_pt")));
        assert!(errors
            .iter()
            .any(|e| e.key.as_deref() == Some("page.margin_pt")));
        assert!(errors
            .iter()
            .any(|e| e.key.as_deref() == Some("palette.ink")));
        assert!(errors.iter().any(|e| e.key.as_deref() == Some("font.body")));
        assert!(errors
            .iter()
            .any(|e| e.key.as_deref() == Some("layout.body.columns")));
        assert!(errors
            .iter()
            .any(|e| e.key.as_deref() == Some("layout.flow")));
        assert!(errors
            .iter()
            .any(|e| e.key.as_deref() == Some("region.Body.rect_pt")));
    }

    #[test]
    fn requiere_regiones_completas_y_sin_solapamiento() {
        let source = r##"durt_version = 1
page.width_pt = 300
page.height_pt = 400
region.cover.rect_pt = [0, 0, 200, 200]
region.cover.role = "cover"
region.body.rect_pt = [100, 100, 100, 100]
region.body.role = "body"
region.sidebar.role = "sidebar"
"##;
        let errors = parse("regions.durt", source)
            .unwrap()
            .validate()
            .unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains("se solapa")));
        assert!(errors
            .iter()
            .any(|e| e.key.as_deref() == Some("region.sidebar.rect_pt")));
    }

    #[test]
    fn proyecta_tokens_validados_a_overrides_de_pagina_y_paleta() {
        let source = r##"durt_version = 1
extends = "article"
page.width_pt = 595.28
page.height_pt = 841.89
page.margin_pt = [48, 48, 52, 52]
palette.ink = "#1A1A1A"
palette.accent = "#2676C9"
"##;
        let template = parse("tokens.durt", source).unwrap().validate().unwrap();
        let style = template.style_overrides();
        assert_eq!(style.base_profile.as_deref(), Some("article"));
        assert_eq!(style.page_width_pt, Some(595.28));
        assert_eq!(style.page_height_pt, Some(841.89));
        assert_eq!(style.margins_pt, Some([48.0, 48.0, 52.0, 52.0]));
        assert_eq!(
            style.palette.ink,
            Some(Rgb {
                red: 0x1a,
                green: 0x1a,
                blue: 0x1a,
            })
        );
        assert_eq!(
            style.palette.accent,
            Some(Rgb {
                red: 0x26,
                green: 0x76,
                blue: 0xc9,
            })
        );
        assert_eq!(style.palette.background, None);
    }

    #[test]
    fn proyecta_roles_de_fuente_tipados_sin_interpretar_rutas() {
        let template = parse(
            "fonts.durt",
            r#"durt_version = 1
font.body = "fonts/body.ttf"
font.body.fallbacks = "fonts/cjk.ttf; fonts/symbols.ttf"
font.heading = "fonts/head.otf"
font.caption = "captions.ttf"
font.mono = "code.ttf"
font.mono.fallbacks = "code-cjk.ttf"
"#,
        )
        .unwrap()
        .validate()
        .unwrap();
        let fonts = template.style_overrides().fonts;
        assert_eq!(fonts.body.as_deref(), Some("fonts/body.ttf"));
        assert_eq!(
            fonts.body_fallbacks,
            vec!["fonts/cjk.ttf", "fonts/symbols.ttf"]
        );
        assert_eq!(fonts.mono_fallbacks, vec!["code-cjk.ttf"]);
        assert_eq!(fonts.heading.as_deref(), Some("fonts/head.otf"));
        assert_eq!(fonts.caption.as_deref(), Some("captions.ttf"));
        assert_eq!(fonts.mono.as_deref(), Some("code.ttf"));

        let inherited = parse("empty.durt", "durt_version = 1\n")
            .unwrap()
            .validate()
            .unwrap()
            .style_overrides();
        assert_eq!(inherited.fonts, FontOverrides::default());

        let errors = parse(
            "fallback-without-primary.durt",
            r#"durt_version = 1
font.body.fallbacks = "fonts/cjk.ttf"
"#,
        )
        .unwrap()
        .validate()
        .unwrap_err();
        assert!(errors
            .iter()
            .any(|error| error.key.as_deref() == Some("font.body.fallbacks")));
    }

    #[test]
    fn extrae_layout_tipado_y_regiones_en_orden_determinista() {
        let template = parse(
            "layout.durt",
            r#"durt_version = 1
layout.body.columns = 3
layout.body.gap_pt = 18
layout.flow = "section-break"
region.body.rect_pt = [50, 60, 500, 700]
region.body.role = "body"
region.body.columns = 2
region.body.gap_pt = 14
region.header.rect_pt = [50, 20, 500, 30]
region.header.role = "header"
"#,
        )
        .unwrap()
        .validate()
        .unwrap();
        let style = template.style_overrides();
        assert_eq!(style.layout.body_columns, Some(3));
        assert_eq!(style.layout.body_gap_pt, Some(18.0));
        assert_eq!(style.layout.flow, Some(LayoutFlow::SectionBreak));
        assert_eq!(style.layout.regions.len(), 2);
        let body = &style.layout.regions["body"];
        assert_eq!(body.role, Some(RegionRole::Body));
        assert_eq!(body.rect_pt, Some([50.0, 60.0, 500.0, 700.0]));
        assert_eq!(body.columns, Some(2));
        assert_eq!(body.gap_pt, Some(14.0));
        assert_eq!(
            style
                .layout
                .regions
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            vec!["body", "header"]
        );
    }

    #[test]
    fn los_tokens_omitidos_se_conservan_como_herencia() {
        let template = parse(
            "partial.durt",
            r#"durt_version = 1
extends = "book"
"#,
        )
        .unwrap()
        .validate()
        .unwrap();
        let style = template.style_overrides();
        assert_eq!(style.base_profile.as_deref(), Some("book"));
        assert_eq!(style.page_width_pt, None);
        assert_eq!(style.page_height_pt, None);
        assert_eq!(style.margins_pt, None);
        assert_eq!(style.layout, LayoutOverrides::default());
        assert_eq!(style.palette, PaletteOverrides::default());
    }

    #[test]
    fn rechaza_fuentes_absolutas_remotas_con_traversal_o_extension_fuera_de_contrato() {
        for source in [
            r#"durt_version = 1
font.body = "https://example.invalid/body.ttf"
"#,
            r#"durt_version = 1
font.body = "/etc/body.ttf"
"#,
            r#"durt_version = 1
font.body = "../body.ttf"
"#,
            r#"durt_version = 1
font.body = "C:\\fonts\\body.ttf"
"#,
            r#"durt_version = 1
font.body = "body.woff"
"#,
        ] {
            let parsed = parse("unsafe-font.durt", source).unwrap();
            let errors = parsed.validate().unwrap_err();
            assert!(
                errors
                    .iter()
                    .any(|error| error.key.as_deref() == Some("font.body")),
                "debió rechazar la ruta: {source}"
            );
        }
    }

    #[test]
    fn v2_region_rechaza_color_filete_lado_y_roles_duplicados() {
        let source = r##"durt_version = 2
region.body.rect_pt = [40, 40, 500, 700]
region.body.role = "body"
region.body.background = "#bad"
region.body.border_side = "diagonal"
region.alternate.rect_pt = [0, 0, 20, 20]
region.alternate.role = "body"
"##;
        let errors = parse("invalid-region-style.durt", source)
            .unwrap()
            .validate()
            .unwrap_err();
        assert!(errors.iter().any(|error| {
            error.key.as_deref() == Some("region.body.background")
                && error.message.contains("color")
        }));
        assert!(errors.iter().any(|error| {
            error.key.as_deref() == Some("region.body.border_side")
                && error.message.contains("border_side")
        }));
        assert!(
            errors
                .iter()
                .any(|error| error.message.contains("ya está asignado")),
            "{errors:?}"
        );
    }

    #[test]
    fn v2_slots_rechazan_region_ausente_y_span_fuera_de_reticula() {
        let source = r##"durt_version = 2
layout.body.columns = 2
region.body.rect_pt = [40, 40, 500, 700]
region.body.role = "body"
selector.valid.component = "figure"
selector.valid.region = "body"
selector.valid.column = 1
selector.valid.column_span = 2
selector.overflow.component = "paragraph"
selector.overflow.region = "body"
selector.overflow.column = 2
selector.overflow.column_span = 2
selector.missing.component = "table"
selector.missing.region = "absent"
"##;
        let errors = parse("invalid-slot.durt", source)
            .unwrap()
            .validate()
            .unwrap_err();
        assert!(errors.iter().any(|error| {
            error.key.as_deref() == Some("selector.overflow.column")
                && error.message.contains("tiene 2 columna")
        }));
        assert!(errors.iter().any(|error| {
            error.key.as_deref() == Some("selector.missing.region")
                && error.message.contains("no definido")
        }));
        assert!(!errors
            .iter()
            .any(|error| error.key.as_deref() == Some("selector.valid.column")));
    }

    #[test]
    fn fixtures_de_contrato_reflejan_exito_y_diagnosticos() {
        let rfc_example = include_str!("../tests/fixtures/rfc-example.durt");
        assert!(parse("rfc-example.durt", rfc_example)
            .unwrap()
            .validate()
            .is_ok());

        let valid = include_str!("../tests/fixtures/custom-layout.durt");
        let template = parse("custom-layout.durt", valid)
            .unwrap()
            .validate()
            .unwrap();
        assert_eq!(template.base_profile(), Some("article"));
        assert_eq!(
            template.get("palette.accent"),
            Some(&Value::String("#2676C9".into()))
        );

        let duplicate = include_str!("../tests/fixtures/invalid-duplicate.durt");
        let errors = parse("invalid-duplicate.durt", duplicate)
            .unwrap()
            .validate()
            .unwrap_err();
        assert!(errors.iter().any(|e| e.message == "clave duplicada"));

        let unknown = include_str!("../tests/fixtures/invalid-key.durt");
        let errors = parse("invalid-key.durt", unknown)
            .unwrap()
            .validate()
            .unwrap_err();
        assert!(errors
            .iter()
            .any(|e| e.message.contains("clave desconocida")));

        let overlap = include_str!("../tests/fixtures/invalid-overlap.durt");
        let errors = parse("invalid-overlap.durt", overlap)
            .unwrap()
            .validate()
            .unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains("se solapa")));
    }

    #[test]
    fn diagnosticos_textuales_son_deterministas_y_localizados() {
        let source = include_str!("../tests/fixtures/invalid-key.durt");
        let errors = parse("invalid-key.durt", source)
            .unwrap()
            .validate()
            .unwrap_err();
        let render = || {
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\\n")
        };
        let output = render();
        assert_eq!(output, render());
        assert!(output.contains("invalid-key.durt:2"));
        assert!(output.contains("clave desconocida"));
        assert!(!output.contains("backtrace"));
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
