//! Publicación transaccional (con rollback) de HTML, PDF y activos locales.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static STAGE_ID: AtomicU64 = AtomicU64::new(0);

pub struct Artifact<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
}

/// Escribe primero todos los bytes en un staging privado dentro del destino.
/// Después respalda los destinos previos y publica con rename; ante un error,
/// elimina lo nuevo y restaura los archivos anteriores.
pub fn publish(dir: &Path, artifacts: &[Artifact<'_>]) -> io::Result<()> {
    if artifacts.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;

    let mut names = BTreeSet::new();
    let mut relative_paths = Vec::with_capacity(artifacts.len());
    for artifact in artifacts {
        let relative = output_relative_path(artifact.name)?;
        if !names.insert(relative.clone()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("nombre de salida duplicado: {:?}", artifact.name),
            ));
        }
        relative_paths.push(relative);
    }
    for (index, path) in relative_paths.iter().enumerate() {
        if relative_paths
            .iter()
            .skip(index + 1)
            .any(|other| other.starts_with(path) || path.starts_with(other))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("colisión entre nombres de salida: {}", path.display()),
            ));
        }
    }

    let stage = create_stage(dir)?;
    let result = stage_and_publish(dir, &stage, artifacts);
    let backups_remain = match fs::read_dir(&stage) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .any(|entry| entry.file_name().to_string_lossy().starts_with("old-")),
        Err(_) => result.is_err(),
    };
    if result.is_ok() || !backups_remain {
        let _ = fs::remove_dir_all(&stage);
    }
    match (result, backups_remain) {
        (Err(error), true) => Err(io::Error::new(
            error.kind(),
            format!(
                "{error}; no se pudo restaurar un artefacto previo, respaldo conservado en {}",
                stage.display()
            ),
        )),
        (result, _) => result,
    }
}

fn output_relative_path(name: &str) -> io::Result<PathBuf> {
    let parts: Vec<&str> = name.split('/').collect();
    if name.is_empty()
        || name.contains('\\')
        || name.contains('\0')
        || parts
            .iter()
            .any(|part| part.is_empty() || *part == "." || *part == "..")
        || parts.first().is_some_and(|part| part.contains(':'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("nombre de salida inválido: {name:?}"),
        ));
    }
    Ok(parts.into_iter().collect())
}

fn ensure_parent_directories(root: &Path, relative: &Path) -> io::Result<()> {
    let mut current = root.to_path_buf();
    if let Some(parent) = relative.parent() {
        for component in parent.components() {
            let std::path::Component::Normal(name) = component else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "directorio de salida contiene un componente inválido",
                ));
            };
            current.push(name);
            match fs::symlink_metadata(&current) {
                Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!(
                            "el directorio de salida no es un directorio regular: {}",
                            current.display()
                        ),
                    ));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(&current)?,
                Err(error) => return Err(error),
            }
        }
    }
    Ok(())
}

fn create_stage(dir: &Path) -> io::Result<PathBuf> {
    for _ in 0..100 {
        let id = STAGE_ID.fetch_add(1, Ordering::Relaxed);
        let stage = dir.join(format!(".durero-stage-{}-{id}", std::process::id()));
        match fs::create_dir(&stage) {
            Ok(()) => return Ok(stage),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no se pudo reservar un directorio de staging único",
    ))
}

fn stage_and_publish(dir: &Path, stage: &Path, artifacts: &[Artifact<'_>]) -> io::Result<()> {
    stage_and_publish_with_renamer(dir, stage, artifacts, &mut |source, destination| {
        fs::rename(source, destination)
    })
}

fn stage_and_publish_with_renamer<F>(
    dir: &Path,
    stage: &Path,
    artifacts: &[Artifact<'_>],
    rename: &mut F,
) -> io::Result<()>
where
    F: FnMut(&Path, &Path) -> io::Result<()>,
{
    let mut staged = Vec::with_capacity(artifacts.len());
    let mut backups = Vec::<(PathBuf, PathBuf)>::new();
    let mut published = Vec::<PathBuf>::new();

    for (index, artifact) in artifacts.iter().enumerate() {
        let staged_path = stage.join(format!("new-{index}"));
        fs::write(&staged_path, artifact.bytes)?;
        let relative = output_relative_path(artifact.name)?;
        staged.push((staged_path, dir.join(relative)));
    }

    // Crea solo directorios regulares dentro del destino; no sigue symlinks.
    for (_, destination) in &staged {
        let relative = destination.strip_prefix(dir).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "destino fuera del directorio de salida",
            )
        })?;
        ensure_parent_directories(dir, relative)?;
    }

    // Detecta destinos no reemplazables antes de mover cualquier archivo previo.
    for (_, destination) in &staged {
        match fs::symlink_metadata(destination) {
            Ok(metadata) if metadata.is_dir() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("el destino es un directorio: {}", destination.display()),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }

    for (index, (_, destination)) in staged.iter().enumerate() {
        match fs::symlink_metadata(destination) {
            Ok(_) => {
                let backup = stage.join(format!("old-{index}"));
                if let Err(error) = rename(destination, &backup) {
                    return Err(rollback_error(error, &backups));
                }
                backups.push((backup, destination.clone()));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(rollback_error(error, &backups)),
        }
    }

    for (staged_path, destination) in &staged {
        if let Err(error) = rename(staged_path, destination) {
            for path in &published {
                let _ = fs::remove_file(path);
            }
            return Err(rollback_error(error, &backups));
        }
        published.push(destination.clone());
    }
    Ok(())
}

fn rollback_error(error: io::Error, backups: &[(PathBuf, PathBuf)]) -> io::Error {
    match restore_backups(backups) {
        Ok(()) => error,
        Err(rollback) => io::Error::new(
            error.kind(),
            format!("{error}; rollback de destinos anteriores falló: {rollback}"),
        ),
    }
}

fn restore_backups(backups: &[(PathBuf, PathBuf)]) -> io::Result<()> {
    let mut first_error = None;
    for (backup, destination) in backups.iter().rev() {
        if let Err(error) = fs::rename(backup, destination) {
            first_error.get_or_insert(error);
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "durero-output-{label}-{}-{}",
            std::process::id(),
            STAGE_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn publica_varios_archivos_y_reemplaza_despues_de_staging() {
        let dir = temp_dir("publish");
        fs::write(dir.join("doc.pdf"), b"old").unwrap();
        publish(
            &dir,
            &[
                Artifact {
                    name: "doc.html",
                    bytes: b"new html",
                },
                Artifact {
                    name: "doc.pdf",
                    bytes: b"new pdf",
                },
                Artifact {
                    name: "fonts/durero-font-body.ttf",
                    bytes: b"font bytes",
                },
            ],
        )
        .unwrap();
        assert_eq!(fs::read(dir.join("doc.html")).unwrap(), b"new html");
        assert_eq!(fs::read(dir.join("doc.pdf")).unwrap(), b"new pdf");
        assert_eq!(
            fs::read(dir.join("fonts/durero-font-body.ttf")).unwrap(),
            b"font bytes"
        );
        assert!(fs::read_dir(&dir).unwrap().all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".durero-stage-")));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn destino_directorio_no_publica_ni_mueve_artefactos_previos() {
        let dir = temp_dir("directory-target");
        fs::write(dir.join("doc.html"), b"old html").unwrap();
        fs::create_dir(dir.join("doc.pdf")).unwrap();
        assert!(publish(
            &dir,
            &[
                Artifact {
                    name: "doc.html",
                    bytes: b"new html",
                },
                Artifact {
                    name: "doc.pdf",
                    bytes: b"new pdf",
                },
            ],
        )
        .is_err());
        assert_eq!(fs::read(dir.join("doc.html")).unwrap(), b"old html");
        assert!(dir.join("doc.pdf").is_dir());
        assert!(fs::read_dir(&dir).unwrap().all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".durero-stage-")));
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn no_sigue_symlink_en_el_directorio_de_fuentes_de_salida() {
        use std::os::unix::fs::symlink;

        let dir = temp_dir("output-symlink-parent");
        let outside = temp_dir("output-symlink-outside");
        symlink(&outside, dir.join("fonts")).unwrap();
        assert!(publish(
            &dir,
            &[Artifact {
                name: "fonts/durero-font-body.ttf",
                bytes: b"font bytes",
            }],
        )
        .is_err());
        assert!(!outside.join("durero-font-body.ttf").exists());
        let _ = fs::remove_file(dir.join("fonts"));
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(outside);
    }

    #[test]
    fn rollback_restaurar_pdf_html_y_fuentes_tras_fallo_de_publicacion_parcial() {
        let dir = temp_dir("rollback-font-assets");
        let artifacts = [
            Artifact {
                name: "doc.html",
                bytes: b"new html",
            },
            Artifact {
                name: "doc.pdf",
                bytes: b"new pdf",
            },
            Artifact {
                name: "fonts/durero-font-body.ttf",
                bytes: b"new body font",
            },
            Artifact {
                name: "fonts/durero-font-heading.ttf",
                bytes: b"new heading font",
            },
        ];
        fs::create_dir(dir.join("fonts")).unwrap();
        for (name, old) in [
            ("doc.html", b"old html".as_slice()),
            ("doc.pdf", b"old pdf".as_slice()),
            ("fonts/durero-font-body.ttf", b"old body font".as_slice()),
            (
                "fonts/durero-font-heading.ttf",
                b"old heading font".as_slice(),
            ),
        ] {
            fs::write(dir.join(name), old).unwrap();
        }
        let stage = dir.join(".durero-test-stage");
        fs::create_dir(&stage).unwrap();
        let mut rename_calls = 0usize;
        let mut fail_once = true;
        let result =
            stage_and_publish_with_renamer(&dir, &stage, &artifacts, &mut |source, destination| {
                let call = rename_calls;
                rename_calls += 1;
                if call == 6 && fail_once {
                    fail_once = false;
                    return Err(io::Error::new(
                        io::ErrorKind::Other,
                        "fallo de publicación inyectado",
                    ));
                }
                fs::rename(source, destination)
            });
        assert!(result.is_err());
        for (name, old) in [
            ("doc.html", b"old html".as_slice()),
            ("doc.pdf", b"old pdf".as_slice()),
            ("fonts/durero-font-body.ttf", b"old body font".as_slice()),
            (
                "fonts/durero-font-heading.ttf",
                b"old heading font".as_slice(),
            ),
        ] {
            assert_eq!(fs::read(dir.join(name)).unwrap(), old, "{name}");
        }
        fs::remove_dir_all(stage).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rechaza_nombres_de_salida_que_escapan_o_se_duplican() {
        let dir = temp_dir("invalid-name");
        assert!(publish(
            &dir,
            &[Artifact {
                name: "../escape.pdf",
                bytes: b"no",
            }],
        )
        .is_err());
        assert!(publish(
            &dir,
            &[
                Artifact {
                    name: "doc.html",
                    bytes: b"html",
                },
                Artifact {
                    name: "doc.pdf",
                    bytes: b"pdf",
                },
                Artifact {
                    name: "fonts/durero-font-body.ttf",
                    bytes: b"font one",
                },
                Artifact {
                    name: "fonts/durero-font-body.ttf",
                    bytes: b"font two",
                },
            ],
        )
        .is_err());
        assert!(publish(
            &dir,
            &[
                Artifact {
                    name: "fonts",
                    bytes: b"not a directory",
                },
                Artifact {
                    name: "fonts/durero-font-body.ttf",
                    bytes: b"font bytes",
                },
            ],
        )
        .is_err());
        assert!(!dir.join("escape.pdf").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
