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

/// Modelo que ha superado el esquema de claves y tipos de `.durt` v1.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub file: String,
    entries: BTreeMap<String, Assignment>,
}

impl Template {
    /// Tokens compartidos de composición de página y paleta ya normalizados.
    pub fn style_overrides(&self) -> StyleOverrides {
        let number = |key: &str| match self.get(key) {
            Some(Value::Number(value)) => Some(*value),
            _ => None,
        };
        let color = |key: &str| match self.get(key) {
            Some(Value::String(value)) => parse_rgb(value),
            _ => None,
        };
        let margins_pt = match self.get("page.margin_pt") {
            Some(Value::NumberList(values)) if values.len() == 4 => {
                Some([values[0], values[1], values[2], values[3]])
            }
            _ => None,
        };
        let mut regions = BTreeMap::new();
        for (key, assignment) in &self.entries {
            let parts: Vec<_> = key.split('.').collect();
            if parts.len() != 3 || parts[0] != "region" {
                continue;
            }
            let region = regions
                .entry(parts[1].to_owned())
                .or_insert_with(RegionOverrides::default);
            match (parts[2], &assignment.value) {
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
        let flow = match self.get("layout.flow") {
            Some(Value::String(value)) => LayoutFlow::from_name(value),
            _ => None,
        };
        let font_path = |key: &str| match self.get(key) {
            Some(Value::String(value)) => Some(value.clone()),
            _ => None,
        };
        let font_fallbacks = |key: &str| match self.get(key) {
            Some(Value::String(value)) => value
                .split(';')
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
                .collect(),
            _ => Vec::new(),
        };
        StyleOverrides {
            base_profile: self.base_profile().map(str::to_owned),
            page_width_pt: number("page.width_pt"),
            page_height_pt: number("page.height_pt"),
            margins_pt,
            fonts: FontOverrides {
                body: font_path("font.body"),
                body_fallbacks: font_fallbacks("font.body.fallbacks"),
                heading: font_path("font.heading"),
                heading_fallbacks: font_fallbacks("font.heading.fallbacks"),
                caption: font_path("font.caption"),
                caption_fallbacks: font_fallbacks("font.caption.fallbacks"),
                mono: font_path("font.mono"),
                mono_fallbacks: font_fallbacks("font.mono.fallbacks"),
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

/// Parsea `clave = valor` y exige `durt_version = 1` como primera asignación.
/// Los valores se convierten a escalares tipados; comentarios `#` fuera de
/// strings y líneas vacías se ignoran.
pub fn parse_bytes(
    file: impl Into<String>,
    bytes: &[u8],
) -> Result<ParsedTemplate, Vec<Diagnostic>> {
    let file = file.into();
    if bytes.len() > MAX_TEMPLATE_BYTES {
        return Err(vec![Diagnostic {
            file,
            line: 1,
            key: None,
            message: format!("plantilla excede el límite de {MAX_TEMPLATE_BYTES} bytes"),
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
    if source.len() > MAX_TEMPLATE_BYTES {
        return Err(vec![Diagnostic {
            file,
            line: 1,
            key: None,
            message: format!("plantilla excede el límite de {MAX_TEMPLATE_BYTES} bytes"),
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
    if source.lines().count() > MAX_PHYSICAL_LINES {
        return Err(vec![Diagnostic {
            file,
            line: MAX_PHYSICAL_LINES + 1,
            key: None,
            message: format!("la plantilla excede {MAX_PHYSICAL_LINES} líneas físicas"),
        }]);
    }
    let mut assignments = Vec::new();
    let mut diagnostics = Vec::new();

    for (index, raw_line) in source.lines().enumerate() {
        let line_no = index + 1;
        if raw_line.trim_end_matches('\r').len() > MAX_LINE_BYTES {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: None,
                message: format!("la línea excede {MAX_LINE_BYTES} bytes"),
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
        if key.len() > MAX_KEY_BYTES {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: None,
                message: format!("la clave excede {MAX_KEY_BYTES} bytes"),
            });
            continue;
        }
        if assignments.len() >= MAX_ASSIGNMENTS {
            diagnostics.push(Diagnostic {
                file: file.clone(),
                line: line_no,
                key: Some(key.to_owned()),
                message: format!("la plantilla excede {MAX_ASSIGNMENTS} asignaciones"),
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
        if let Value::String(text) = &parsed_value {
            if text.len() > MAX_TEXT_BYTES {
                diagnostics.push(Diagnostic {
                    file: file.clone(),
                    line: line_no,
                    key: Some(key.to_owned()),
                    message: format!("el texto excede {MAX_TEXT_BYTES} bytes"),
                });
                continue;
            }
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
            message: "la primera asignación debe ser `durt_version = 1`".into(),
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
            let Some(expected) = value_kind(&assignment.key) else {
                diagnostics.push(Diagnostic {
                    file: self.file.clone(),
                    line: assignment.line,
                    key: Some(assignment.key.clone()),
                    message: "clave desconocida para el esquema `.durt` v1".into(),
                });
                continue;
            };
            if !matches_kind(&assignment.value, expected) {
                diagnostics.push(Diagnostic {
                    file: self.file.clone(),
                    line: assignment.line,
                    key: Some(assignment.key.clone()),
                    message: format!("tipo incorrecto; se esperaba {expected}"),
                });
                continue;
            }
            if assignment.key == "durt_version" && assignment.value != Value::Number(1.0) {
                diagnostics.push(Diagnostic {
                    file: self.file.clone(),
                    line: assignment.line,
                    key: Some(assignment.key.clone()),
                    message: "versión de esquema no soportada (se requiere 1)".into(),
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

        validate_semantics(&self.file, &entries, &mut diagnostics);

        if diagnostics.is_empty() {
            Ok(Template {
                file: self.file,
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
    Number,
    NumberList,
}

impl fmt::Display for ValueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ValueKind::String => "cadena",
            ValueKind::Number => "número",
            ValueKind::NumberList => "lista numérica",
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
            | (Value::Number(_), ValueKind::Number)
            | (Value::NumberList(_), ValueKind::NumberList)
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
            r#"durt_version = 2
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
