//! `durero-pdf::img` — las imágenes de un `figure`.
//!
//! · **JPEG** → se incrusta tal cual con `/DCTDecode` (el PDF lo entiende).
//! · **PNG** → si `magick`/`convert` está en el PATH se convierte a JPEG;
//!   si no, la figura se compone sin imagen y lo dice su rótulo.
//! · **SVG** → se rasteriza con `magick` a `WIDTH×HEIGHT` en el color de
//!   tinta de la plantilla (fondo blanco). Sin `magick` no hay imagen.
//!
//! El proceso es determinista: misma entrada → mismos bytes.

use std::path::Path;
use std::process::Command;

/// Una imagen lista para incrustar.
pub struct Image {
    /// bytes del JPEG (el objeto XObject /Subtype /Image /Filter /DCTDecode)
    pub jpeg: Vec<u8>,
    pub w: u32,
    pub h: u32,
    /// componentes por píxel (1 = gris, 3 = RGB)
    pub comps: u8,
}

/// Lee los atributos SOF de un JPEG: (ancho, alto, nº de componentes).
pub fn jpeg_info(bytes: &[u8]) -> Option<(u32, u32, u8)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    while i + 9 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            i += 2;
            continue;
        }
        let len = ((bytes[i + 2] as usize) << 8) | bytes[i + 3] as usize;
        // SOF0..SOF15 excepto DHT(C4), JPG(C8), DAC(CC)
        if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
            let h = ((bytes[i + 5] as u32) << 8) | bytes[i + 6] as u32;
            let w = ((bytes[i + 7] as u32) << 8) | bytes[i + 8] as u32;
            let comps = bytes[i + 9];
            return Some((w, h, comps));
        }
        i += 2 + len;
    }
    None
}

fn magick() -> Option<&'static str> {
    for tool in ["magick", "convert"] {
        if Command::new(tool).arg("-version").output().map(|o| o.status.success()).unwrap_or(false) {
            return Some(tool);
        }
    }
    None
}

fn run_magick(args: &[&str]) -> bool {
    match magick() {
        Some(tool) => Command::new(tool).args(args).output().map(|o| o.status.success()).unwrap_or(false),
        None => false,
    }
}

/// Carga una imagen: JPEG directo; PNG o SVG mediante ImageMagick.
/// `svg_ink` = color hex de la tinta de la plantilla (para SVG monocromo).
pub fn load(path: &Path, svg_ink: &str) -> Option<Image> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let raw = std::fs::read(path).ok()?;
    match ext.as_str() {
        "jpg" | "jpeg" => {
            let (w, h, comps) = jpeg_info(&raw)?;
            Some(Image { jpeg: raw, w, h, comps })
        }
        "png" | "svg" | "webp" | "gif" | "bmp" => {
            let tmp = std::env::temp_dir().join(format!(
                "durero-img-{}-{}.jpg",
                std::process::id(),
                path.file_stem().and_then(|s| s.to_str()).unwrap_or("img")
            ));
            let tmp_s = tmp.to_str()?;
            let res_s = path.to_str()?;
            let density = if ext == "svg" { Some("300") } else { None };
            let mut args: Vec<&str> = Vec::new();
            if let Some(d) = density {
                args.extend(["-density", d]);
            }
            let bg = "white";
            let fill = if ext == "svg" { svg_ink } else { "black" };
            // fondo blanco + tinta de la plantilla para SVG (símbolos en negro/blanco/color)
            args.extend([res_s, "-background", bg, "-alpha", "remove"]);
            if ext == "svg" {
                args.extend(["-colorize", "100", "-fill", fill]);
            }
            args.extend(["-flatten", "-quality", "92", tmp_s]);
            let ok = run_magick(&args);
            let _ = &fill;
            if !ok {
                let _ = std::fs::remove_file(&tmp);
                return None;
            }
            let jpeg = std::fs::read(&tmp).ok()?;
            let _ = std::fs::remove_file(&tmp);
            let (w, h, comps) = jpeg_info(&jpeg)?;
            Some(Image { jpeg, w, h, comps })
        }
        _ => None,
    }
}
