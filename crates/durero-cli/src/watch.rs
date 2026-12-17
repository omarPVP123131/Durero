//! `durero watch` — recompila al guardar (HER-05).
//!
//! Sondeo de `mtime` (no hay `inotify` sin dependencias): cada `interval_ms`
//! mira si el `.dur` cambió y, si cambió, vuelve a ejecutar el pipeline
//! completo (`run`). Con `--times N` se detiene tras N compilaciones (útil en
//! pruebas y CI); sin límite, corre hasta Ctrl-C.

use std::path::Path;
use std::time::{Duration, SystemTime};

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).ok().and_then(|m| m.modified().ok())
}

/// Bucle de vigilancia. Devuelve el número de recompilaciones hechas.
/// `recompile` debe devolver 0 si la compilación fue bien.
pub fn watch(
    path: &Path,
    interval_ms: u64,
    times: Option<usize>,
    mut recompile: impl FnMut() -> i32,
) -> usize {
    let mut last = mtime(path);
    let mut done = 0usize;
    loop {
        std::thread::sleep(Duration::from_millis(interval_ms));
        let now = mtime(path);
        if now.is_some() && now != last {
            last = now;
            done += 1;
            let code = recompile();
            println!(
                "[watch] recompilado {} ({})",
                path.display(),
                if code == 0 { "ok" } else { "error" }
            );
            if let Some(n) = times {
                if done >= n {
                    return done;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_detecta_cambios_de_mtime() {
        let dir = std::env::temp_dir().join(format!("durero-watch-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("x.dur");
        std::fs::write(&f, "v1").unwrap();
        let mut calls = 0;
        // simulamos: tras la primera espera, tocamos el archivo con otra fecha
        let h = std::thread::spawn({
            let f = f.clone();
            move || {
                std::thread::sleep(Duration::from_millis(120));
                std::fs::write(&f, "v2").unwrap();
            }
        });
        let n = watch(&f, 40, Some(1), || {
            calls += 1;
            0
        });
        h.join().unwrap();
        assert_eq!(n, 1);
        assert_eq!(calls, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
