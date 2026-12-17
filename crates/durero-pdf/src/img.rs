//! `durero-pdf::img` — las imágenes de un `figure`.
//!
//! · **JPEG** → se incrusta tal cual con `/DCTDecode` (el PDF lo entiende).
//! · **PNG** (8 bits, sin entrelazar, gris o RGB, sin alfa) → **se incrusta tal
//!   cual** con `/FlateDecode` + `/Predictor 15` (el predictor PNG): el PDF
//!   lleva los mismos `IDAT` del archivo y **no hace falta ImageMagick**
//!   (RFC-0001). PNG con alfa/paleta y SVG se convierten con `magick` si está.
//! · **SVG** → se rasteriza con `magick` a `WIDTH×HEIGHT` en el color de
//!   tinta de la plantilla (fondo blanco). Sin `magick` no hay imagen.
//!
//! El proceso es determinista: misma entrada → mismos bytes.

use std::path::Path;
use std::process::Command;

/// Cómo se decodifica el flujo de la imagen en el PDF.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// `/DCTDecode` (JPEG)
    Jpeg,
    /// `/FlateDecode` + `/Predictor 15` (PNG incrustado tal cual)
    Png,
}

/// Una imagen lista para incrustar.
pub struct Image {
    /// bytes del flujo (JPEG entero, o la concatenación de los IDAT del PNG)
    pub data: Vec<u8>,
    pub w: u32,
    pub h: u32,
    /// componentes por píxel (1 = gris, 3 = RGB)
    pub comps: u8,
    pub kind: Kind,
}

/// Metadatos de un PNG que se puede incrustar tal cual (RFC-0001):
/// devuelve `(w, h, comps, bytes_idat)` si es 8 bits, sin entrelazar, sin alfa.
///
/// El predictor de PNG usa por fila 1 byte de filtro + `comps` bytes por píxel,
/// que es exactamente `/Predictor 15 /Colors comps /BitsPerComponent 8 /Columns w`
/// del PDF. Los `IDAT` se copian en orden: el zlib stream es la concatenación.
pub fn png_passthrough(bytes: &[u8]) -> Option<(u32, u32, u8, Vec<u8>)> {
    if bytes.len() < 8 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut i = 8usize;
    let mut dims: Option<(u32, u32, u8)> = None;
    let mut idat: Vec<u8> = Vec::new();
    while i + 8 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let typ = &bytes[i + 4..i + 8];
        let data_start = i + 8;
        let data_end = data_start.checked_add(len)?;
        if data_end + 4 > bytes.len() {
            return None;
        }
        match typ {
            b"IHDR" => {
                if len < 13 {
                    return None;
                }
                let d = &bytes[data_start..data_start + 13];
                let w = u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
                let h = u32::from_be_bytes([d[4], d[5], d[6], d[7]]);
                let depth = d[8];
                let ctype = d[9];
                let interlace = d[12];
                if depth != 8 || interlace != 0 {
                    return None;
                }
                let comps = match ctype {
                    0 => 1u8,         // gris
                    2 => 3u8,         // RGB
                    _ => return None, // paleta (3) y alfa (4/6) van por magick
                };
                dims = Some((w, h, comps));
            }
            b"tRNS" => return None, // transparencia: no soportada en passthrough
            b"IDAT" => idat.extend_from_slice(&bytes[data_start..data_end]),
            b"IEND" => break,
            _ => {}
        }
        i = data_end + 4; // datos + CRC
    }
    let (w, h, comps) = dims?;
    if idat.is_empty() || w == 0 || h == 0 {
        return None;
    }
    Some((w, h, comps, idat))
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
    ["magick", "convert"].into_iter().find(|tool| {
        Command::new(tool)
            .arg("-version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

fn run_magick(args: &[&str]) -> bool {
    match magick() {
        Some(tool) => Command::new(tool)
            .args(args)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false),
        None => false,
    }
}

/// Carga una imagen: JPEG directo; PNG o SVG mediante ImageMagick.
/// `svg_ink` = color hex de la tinta de la plantilla (para SVG monocromo).
pub fn load(path: &Path, svg_ink: &str) -> Option<Image> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let raw = std::fs::read(path).ok()?;
    match ext.as_str() {
        "jpg" | "jpeg" => {
            let (w, h, comps) = jpeg_info(&raw)?;
            Some(Image {
                data: raw,
                w,
                h,
                comps,
                kind: Kind::Jpeg,
            })
        }
        "png" => {
            if let Some((w, h, comps, idat)) = png_passthrough(&raw) {
                return Some(Image {
                    data: idat,
                    w,
                    h,
                    comps,
                    kind: Kind::Png,
                });
            }
            // PNG con alfa/paleta/entrelazado: camino ImageMagick
            convert_with_magick(path, ext.as_str(), svg_ink)
        }
        "svg" | "webp" | "gif" | "bmp" => convert_with_magick(path, ext.as_str(), svg_ink),
        _ => None,
    }
}

/// Convierte cualquier formato que ImageMagick entienda a JPEG (camino de
/// respaldo: PNG con alfa/paleta, SVG, webp, gif, bmp).
#[cfg(test)]
mod tests {
    use super::{jpeg_info, png_passthrough};

    #[test]
    fn fuzz_truncados_y_bytes_arbitrarios_no_panean() {
        // Incluye firmas reconocibles y longitudes de chunk/segmento extremos;
        // se recorren todos los prefijos para cubrir los cortes en cada campo.
        let seeds: &[&[u8]] = &[
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00",
            b"\xff\xd8\xff\xc0\x00\x11\x08\x00\x01\x00\x01\x03\x01\x11\x00\x02\x11\x01\x03\x11\x01",
            b"\x89PNG\xff\xff\xff\xffIHDR",
            b"\xff\xd8\xff\xc0\xff\xff",
        ];
        for seed in seeds {
            for end in 0..=seed.len() {
                let bytes = &seed[..end];
                assert!(
                    std::panic::catch_unwind(|| {
                        let _ = png_passthrough(bytes);
                        let _ = jpeg_info(bytes);
                    })
                    .is_ok(),
                    "panic con prefijo de {end} byte(s)"
                );
            }
        }

        // LCG fijo: mantiene el corpus repetible en local y en CI.
        let mut state = 0xD1B5_4A32_D192_ED03u64;
        for case in 0..2048usize {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let len = (state as usize) % 513;
            let mut bytes = Vec::with_capacity(len);
            for _ in 0..len {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                bytes.push((state >> 32) as u8);
            }
            if case % 3 == 0 && len >= 2 {
                bytes[0..2].copy_from_slice(&[0xFF, 0xD8]);
            } else if case % 3 == 1 && len >= 8 {
                bytes[0..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
            }
            assert!(
                std::panic::catch_unwind(|| {
                    let _ = png_passthrough(&bytes);
                    let _ = jpeg_info(&bytes);
                })
                .is_ok(),
                "panic en caso determinista {case}"
            );
        }
    }
}

#[allow(clippy::items_after_test_module)] // kept with its related decoder tests
fn convert_with_magick(path: &Path, ext: &str, svg_ink: &str) -> Option<Image> {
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
    Some(Image {
        data: jpeg,
        w,
        h,
        comps,
        kind: Kind::Jpeg,
    })
}
