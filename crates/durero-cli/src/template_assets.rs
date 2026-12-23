//! Resolución acotada de activos locales declarados por un `.durt` validado.
//! No interpreta fuentes; conserva bytes para evitar reabrir una ruta tras el preflight.

use durero_template::{Diagnostic, Template, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Read, Take};
use std::path::{Component, Path, PathBuf};

pub const MAX_ASSETS: usize = 16;
pub const MAX_ASSET_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_TOTAL_ASSET_BYTES: usize = 32 * 1024 * 1024;
const FONT_ROLES: [&str; 4] = ["body", "heading", "caption", "mono"];

#[derive(Debug)]
pub struct ResolvedAsset {
    pub canonical_path: PathBuf,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct ResolvedAssets {
    by_role: BTreeMap<String, usize>,
    files: Vec<ResolvedAsset>,
}

impl ResolvedAssets {
    pub fn get(&self, role: &str) -> Option<&ResolvedAsset> {
        self.by_role
            .get(role)
            .and_then(|index| self.files.get(*index))
    }

    pub fn total_bytes(&self) -> usize {
        self.files.iter().map(|asset| asset.bytes.len()).sum()
    }

    pub fn all_paths_are_canonical(&self) -> bool {
        self.files
            .iter()
            .all(|asset| asset.canonical_path.is_absolute())
    }
}

/// Resuelve cada fuente relativa desde el directorio canónico del `.durt`.
/// El archivo abierto se limita a 8 MiB; activos únicos, a 16 y 32 MiB totales.
pub fn resolve(
    template_path: &Path,
    template: &Template,
) -> Result<ResolvedAssets, Vec<Diagnostic>> {
    let template_canonical = fs::canonicalize(template_path).map_err(|error| {
        vec![diagnostic(
            template,
            1,
            "",
            format!("no se pudo resolver el archivo de plantilla: {error}"),
        )]
    })?;
    let template_meta = fs::metadata(&template_canonical).map_err(|error| {
        vec![diagnostic(
            template,
            1,
            "",
            format!("no se pudo leer el archivo de plantilla: {error}"),
        )]
    })?;
    if !template_meta.is_file() {
        return Err(vec![diagnostic(
            template,
            1,
            "",
            "la ruta de plantilla no es un archivo regular".into(),
        )]);
    }
    let root = template_canonical
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();

    let mut result = ResolvedAssets::default();
    let mut unique = HashMap::<PathBuf, usize>::new();
    let mut total_bytes = 0usize;

    let mut font_assets = Vec::<(String, String)>::new();
    for role in FONT_ROLES {
        let primary_key = format!("font.{role}");
        if let Some(Value::String(path)) = template.get(&primary_key) {
            font_assets.push((primary_key, path.clone()));
        }
        let fallback_key = format!("font.{role}.fallbacks");
        if let Some(Value::String(paths)) = template.get(&fallback_key) {
            for (index, path) in paths.split(';').map(str::trim).enumerate() {
                if !path.is_empty() {
                    font_assets.push((
                        format!("font.{role}.fallback.{}", index + 1),
                        path.to_owned(),
                    ));
                }
            }
        }
    }

    for (key, declared) in font_assets {
        let line = template.line(&key).unwrap_or_else(|| {
            let role = key.split('.').nth(1).unwrap_or("");
            template
                .line(&format!("font.{role}.fallbacks"))
                .unwrap_or(1)
        });
        let key = key.as_str();
        let normalized = declared.replace('\\', "/");
        let relative = Path::new(&normalized);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                "la ruta de activo debe ser relativa y no contener traversal".into(),
            )]);
        }

        let joined = root.join(relative);
        let canonical = fs::canonicalize(&joined).map_err(|error| {
            vec![diagnostic(
                template,
                line,
                key,
                format!("no se pudo resolver el activo {declared:?}: {error}"),
            )]
        })?;
        if !canonical.starts_with(&root) {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                "el activo resuelto queda fuera del directorio de la plantilla".into(),
            )]);
        }
        if let Some(index) = unique.get(&canonical).copied() {
            result.by_role.insert(key.to_owned(), index);
            continue;
        }
        if unique.len() >= MAX_ASSETS {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                format!("no se permiten más de {MAX_ASSETS} activos"),
            )]);
        }

        let path_metadata = fs::metadata(&canonical).map_err(|error| {
            vec![diagnostic(
                template,
                line,
                key,
                format!("no se pudo inspeccionar el activo {declared:?}: {error}"),
            )]
        })?;
        if !path_metadata.is_file() {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                "el activo debe ser un archivo regular".into(),
            )]);
        }
        if path_metadata.len() > MAX_ASSET_BYTES {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                format!("el activo excede el límite de {MAX_ASSET_BYTES} bytes"),
            )]);
        }

        let file = File::open(&canonical).map_err(|error| {
            vec![diagnostic(
                template,
                line,
                key,
                format!("no se pudo abrir el activo {declared:?}: {error}"),
            )]
        })?;
        let metadata = file.metadata().map_err(|error| {
            vec![diagnostic(
                template,
                line,
                key,
                format!("no se pudo inspeccionar el activo {declared:?}: {error}"),
            )]
        })?;
        if !metadata.is_file() {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                "el activo debe ser un archivo regular".into(),
            )]);
        }
        if metadata.len() > MAX_ASSET_BYTES {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                format!("el activo excede el límite de {MAX_ASSET_BYTES} bytes"),
            )]);
        }

        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        let mut bounded: Take<File> = file.take(MAX_ASSET_BYTES + 1);
        bounded.read_to_end(&mut bytes).map_err(|error| {
            vec![diagnostic(
                template,
                line,
                key,
                format!("no se pudo leer el activo {declared:?}: {error}"),
            )]
        })?;
        if bytes.len() as u64 > MAX_ASSET_BYTES {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                format!("el activo excede el límite de {MAX_ASSET_BYTES} bytes"),
            )]);
        }
        durero_pdf::ttf::Ttf::parse(&bytes).map_err(|error| {
            vec![diagnostic(
                template,
                line,
                key,
                format!("fuente TrueType no utilizable: {error}"),
            )]
        })?;
        total_bytes = total_bytes.checked_add(bytes.len()).ok_or_else(|| {
            vec![diagnostic(
                template,
                line,
                key,
                "desbordamiento al sumar tamaños de activos".into(),
            )]
        })?;
        if total_bytes > MAX_TOTAL_ASSET_BYTES {
            return Err(vec![diagnostic(
                template,
                line,
                key,
                format!("los activos exceden el límite total de {MAX_TOTAL_ASSET_BYTES} bytes"),
            )]);
        }

        let index = result.files.len();
        result.files.push(ResolvedAsset {
            canonical_path: canonical.clone(),
            bytes,
        });
        unique.insert(canonical, index);
        result.by_role.insert(key.to_owned(), index);
    }

    Ok(result)
}

fn diagnostic(template: &Template, line: usize, key: &str, message: String) -> Diagnostic {
    Diagnostic {
        file: template.file.clone(),
        line,
        key: (!key.is_empty()).then(|| key.to_owned()),
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_FONT: &[u8] =
        include_bytes!("../../../test-assets/fonts/LiberationSans-Regular.ttf");

    fn temp_root(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "durero-assets-{label}-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn parse_template(root: &Path, extra: &str) -> (PathBuf, Template) {
        let path = root.join("brand.durt");
        let source = format!("durt_version = 1\n{extra}");
        fs::write(&path, &source).unwrap();
        let model = durero_template::parse(path.display().to_string(), &source)
            .unwrap()
            .validate()
            .unwrap();
        (path, model)
    }

    #[test]
    fn resuelve_activo_relativo_y_normaliza_separadores() {
        let root = temp_root("relative");
        fs::create_dir_all(root.join("fonts")).unwrap();
        fs::write(root.join("fonts/body.ttf"), TEST_FONT).unwrap();
        let (template_path, model) = parse_template(&root, "font.body = \"fonts\\\\body.ttf\"\n");
        let assets = resolve(&template_path, &model).unwrap();
        assert_eq!(assets.files.len(), 1);
        let asset = assets.get("font.body").unwrap();
        assert_eq!(asset.bytes, TEST_FONT);
        assert!(asset
            .canonical_path
            .starts_with(root.canonicalize().unwrap()));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn resuelve_fallbacks_de_fuente_en_orden_y_cuenta_los_bytes() {
        let root = temp_root("role-fallbacks");
        fs::create_dir_all(root.join("fonts")).unwrap();
        fs::write(root.join("fonts/body.ttf"), TEST_FONT).unwrap();
        fs::write(root.join("fonts/cjk.ttf"), TEST_FONT).unwrap();
        let (template_path, model) = parse_template(
            &root,
            r#"font.body = "fonts/body.ttf"
font.body.fallbacks = "fonts/cjk.ttf"
"#,
        );
        let assets = resolve(&template_path, &model).unwrap();
        assert!(assets.get("font.body").is_some());
        assert!(assets.get("font.body.fallback.1").is_some());
        assert_eq!(assets.total_bytes(), TEST_FONT.len() * 2);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn reutiliza_una_lectura_para_el_mismo_activo_de_fuente() {
        let root = temp_root("deduplicated");
        fs::create_dir_all(root.join("fonts")).unwrap();
        fs::write(root.join("fonts/shared.ttf"), TEST_FONT).unwrap();
        let (template_path, model) = parse_template(
            &root,
            "font.body = \"fonts/shared.ttf\"\nfont.heading = \"fonts/shared.ttf\"\n",
        );
        let assets = resolve(&template_path, &model).unwrap();
        assert_eq!(assets.files.len(), 1);
        assert_eq!(assets.get("font.body").unwrap().bytes, TEST_FONT);
        assert_eq!(assets.get("font.heading").unwrap().bytes, TEST_FONT);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rechaza_activo_ausente_directorio_y_fuera_de_raiz() {
        let root = temp_root("missing");
        let (template_path, model) = parse_template(&root, "font.body = \"missing.ttf\"\n");
        let errors = resolve(&template_path, &model).unwrap_err();
        assert!(errors[0].message.contains("no se pudo resolver"));

        fs::create_dir(root.join("directory.ttf")).unwrap();
        let (template_path, model) = parse_template(&root, "font.body = \"directory.ttf\"\n");
        let errors = resolve(&template_path, &model).unwrap_err();
        assert!(errors[0].message.contains("archivo regular"));
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn rechaza_symlink_que_escapa_de_la_raiz_canonica() {
        use std::os::unix::fs::symlink;
        let root = temp_root("symlink");
        let outside = temp_root("outside");
        fs::write(outside.join("secret.ttf"), b"not a font").unwrap();
        symlink(outside.join("secret.ttf"), root.join("secret.ttf")).unwrap();
        let (template_path, model) = parse_template(&root, "font.body = \"secret.ttf\"\n");
        let errors = resolve(&template_path, &model).unwrap_err();
        assert!(errors[0].message.contains("fuera del directorio"));
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(outside);
    }

    #[test]
    fn rechaza_fuente_no_true_type_durante_el_preflight() {
        let root = temp_root("invalid-font-binary");
        fs::write(root.join("bad.ttf"), b"not a font").unwrap();
        let (template_path, model) = parse_template(&root, "font.body = \"bad.ttf\"\n");
        let errors = resolve(&template_path, &model).unwrap_err();
        assert_eq!(errors[0].key.as_deref(), Some("font.body"));
        assert!(errors[0].message.contains("TrueType no utilizable"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rechaza_activo_mayor_a_ocho_mib_sin_cargarlo_completo() {
        let root = temp_root("oversize");
        let path = root.join("large.ttf");
        let file = File::create(&path).unwrap();
        file.set_len(MAX_ASSET_BYTES + 1).unwrap();
        let (template_path, model) = parse_template(&root, "font.body = \"large.ttf\"\n");
        let errors = resolve(&template_path, &model).unwrap_err();
        assert!(errors[0].message.contains("excede el límite"));
        let _ = fs::remove_dir_all(root);
    }
}
