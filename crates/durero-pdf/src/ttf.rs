//! `durero-pdf::ttf` — lector mínimo de fuentes TrueType (`.ttf`), TIP-33.
//!
//! Lee solo lo que hace falta para **incrustar** una fuente en el PDF:
//! `head` (unitsPerEm, índices de `loca`), `hhea`/`hmtx` (ascendente,
//! descendente, anchos), `maxp` (numGlyphs), `cmap` (subtabla format 4:
//! Unicode → glyph id), `loca`+`glyf` (los contornos de cada glifo, para el
//! subconjunto).
//!
//! No rasteriza, no aplica hinting ni tablas OpenType avanzadas: el glifo se
//! copia tal cual del archivo original al PDF, que es lo que pide un
//! `/FontFile2` con `/Subtype /TrueType`.

use std::collections::BTreeMap;

/// Error de lectura con el nombre de la tabla que falló.
pub type Tres<T> = Result<T, String>;

#[derive(Clone, Debug)]
pub struct Ttf {
    data: Vec<u8>,
    tables: BTreeMap<[u8; 4], (usize, usize)>,
    pub units_per_em: u16,
    pub ascent: i16,
    pub descent: i16,
    pub num_glyphs: u16,
    num_h_metrics: u16,
    /// `loca` formato corto (offsets/2) o largo
    loca_short: bool,
}

impl Ttf {
    /// Lee la cabecera y las tablas obligatorias. Devuelve `Err` con el
    /// nombre de la tabla si el archivo no es un TTF utilizable.
    pub fn parse(bytes: &[u8]) -> Tres<Ttf> {
        if bytes.len() < 12 {
            return Err("ttf: archivo demasiado corto".into());
        }
        let sfnt = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        // 0x00010000 (TrueType) o 'true' (Apple)
        if sfnt != 0x0001_0000 && &bytes[0..4] != b"true" {
            return Err(format!("ttf: versión sfnt no soportada (0x{:08X})", sfnt));
        }
        let n = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
        if bytes.len() < 12 + 16 * n {
            return Err("ttf: tabla de directorio truncada".into());
        }
        let mut tables: BTreeMap<[u8; 4], (usize, usize)> = BTreeMap::new();
        for i in 0..n {
            let o = 12 + 16 * i;
            let tag = [bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]];
            let off = u32::from_be_bytes([bytes[o + 8], bytes[o + 9], bytes[o + 10], bytes[o + 11]])
                as usize;
            let len =
                u32::from_be_bytes([bytes[o + 12], bytes[o + 13], bytes[o + 14], bytes[o + 15]])
                    as usize;
            if off
                .checked_add(len)
                .map(|e| e > bytes.len())
                .unwrap_or(true)
            {
                return Err(format!(
                    "ttf: tabla {} fuera del archivo",
                    String::from_utf8_lossy(&tag)
                ));
            }
            tables.insert(tag, (off, len));
        }
        for need in [
            b"head", b"hhea", b"hmtx", b"maxp", b"cmap", b"loca", b"glyf",
        ] {
            if !tables.contains_key(need) {
                return Err(format!(
                    "ttf: falta la tabla {}",
                    String::from_utf8_lossy(need)
                ));
            }
        }
        let head = tables[b"head"].0;
        if tables[b"head"].1 < 54 {
            return Err("ttf: head truncada".into());
        }
        let units_per_em = u16::from_be_bytes([bytes[head + 18], bytes[head + 19]]);
        let loca_format = i16::from_be_bytes([bytes[head + 50], bytes[head + 51]]);
        let hhea = tables[b"hhea"].0;
        if tables[b"hhea"].1 < 36 {
            return Err("ttf: hhea truncada".into());
        }
        let ascent = i16::from_be_bytes([bytes[hhea + 4], bytes[hhea + 5]]);
        let descent = i16::from_be_bytes([bytes[hhea + 6], bytes[hhea + 7]]);
        let num_h_metrics = u16::from_be_bytes([bytes[hhea + 34], bytes[hhea + 35]]);
        let maxp = tables[b"maxp"].0;
        if tables[b"maxp"].1 < 6 {
            return Err("ttf: maxp truncada".into());
        }
        let num_glyphs = u16::from_be_bytes([bytes[maxp + 4], bytes[maxp + 5]]);
        if units_per_em == 0 {
            return Err("ttf: unitsPerEm = 0".into());
        }
        Ok(Ttf {
            data: bytes.to_vec(),
            tables,
            units_per_em,
            ascent,
            descent,
            num_glyphs,
            num_h_metrics,
            loca_short: loca_format == 0,
        })
    }

    /// Bytes completos del archivo (para el subconjunto).
    pub fn raw(&self) -> &[u8] {
        &self.data
    }

    /// (offset, longitud) de una tabla, si existe.
    pub fn table_range(&self, tag: &[u8; 4]) -> Option<(usize, usize)> {
        self.tables.get(tag).copied()
    }

    /// Carga una fuente de un archivo.
    pub fn open(path: &std::path::Path) -> Tres<Ttf> {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("ttf: no se pudo leer {}: {}", path.display(), e))?;
        Ttf::parse(&bytes)
    }

    /// Ancho de avance de un glifo, en unidades de la fuente.
    pub fn advance(&self, gid: u16) -> u16 {
        let (off, _) = self.tables[b"hmtx"];
        let i = if gid < self.num_h_metrics {
            gid as usize
        } else {
            (self.num_h_metrics as usize).saturating_sub(1)
        };
        let p = off + 4 * i;
        u16::from_be_bytes([self.data[p], self.data[p + 1]])
    }

    /// Ancho de avance de un carácter (vía `cmap`), en unidades de la fuente.
    pub fn char_advance(&self, c: char) -> Option<u16> {
        let gid = self.glyph_id(c)?;
        Some(self.advance(gid))
    }

    /// Ancho de un carácter en em (0..1).
    pub fn char_em(&self, c: char) -> Option<f64> {
        self.char_advance(c)
            .map(|a| a as f64 / self.units_per_em as f64)
    }

    /// Glyph id para un carácter Unicode (subtablas `cmap` format 4 y 12).
    pub fn glyph_id(&self, c: char) -> Option<u16> {
        let cp = c as u32;
        let (cm, _) = self.tables[b"cmap"];
        let n = u16::from_be_bytes([self.data[cm + 2], self.data[cm + 3]]) as usize;
        let mut fmt4: Option<usize> = None;
        let mut fmt12: Option<usize> = None;
        for i in 0..n {
            let o = cm + 4 + 8 * i;
            let pid = u16::from_be_bytes([self.data[o], self.data[o + 1]]);
            let eid = u16::from_be_bytes([self.data[o + 2], self.data[o + 3]]);
            let off = u32::from_be_bytes([
                self.data[o + 4],
                self.data[o + 5],
                self.data[o + 6],
                self.data[o + 7],
            ]) as usize;
            let st = cm + off;
            if st + 2 > self.data.len() {
                continue;
            }
            let fmt = u16::from_be_bytes([self.data[st], self.data[st + 1]]);
            // preferimos (3,10) o (0,4/6) con Unicode completo; format 4 como respaldo
            if fmt == 12 && (pid == 3 && eid == 10 || pid == 0) {
                fmt12.get_or_insert(st);
            } else if fmt == 4 && (pid == 3 && eid == 1 || pid == 0) {
                fmt4.get_or_insert(st);
            }
        }
        if let Some(st) = fmt12 {
            let groups = u32::from_be_bytes([
                self.data[st + 12],
                self.data[st + 13],
                self.data[st + 14],
                self.data[st + 15],
            ]) as usize;
            for g in 0..groups {
                let o = st + 16 + 12 * g;
                let s = u32::from_be_bytes([
                    self.data[o],
                    self.data[o + 1],
                    self.data[o + 2],
                    self.data[o + 3],
                ]);
                let e = u32::from_be_bytes([
                    self.data[o + 4],
                    self.data[o + 5],
                    self.data[o + 6],
                    self.data[o + 7],
                ]);
                if cp >= s && cp <= e {
                    let g0 = u32::from_be_bytes([
                        self.data[o + 8],
                        self.data[o + 9],
                        self.data[o + 10],
                        self.data[o + 11],
                    ]);
                    return Some((g0 + (cp - s)) as u16);
                }
            }
        }
        let st = fmt4?;
        let seg_x2 = u16::from_be_bytes([self.data[st + 6], self.data[st + 7]]) as usize;
        let seg = seg_x2 / 2;
        let end = st + 14;
        let start = end + seg_x2 + 2;
        let delta = start + seg_x2;
        let ro = delta + seg_x2;
        if cp > 0xFFFF {
            return None;
        }
        let c = cp as u16;
        for s in 0..seg {
            let e = u16::from_be_bytes([self.data[end + 2 * s], self.data[end + 2 * s + 1]]);
            let s0 = u16::from_be_bytes([self.data[start + 2 * s], self.data[start + 2 * s + 1]]);
            if s0 <= c && c <= e {
                let d =
                    i16::from_be_bytes([self.data[delta + 2 * s], self.data[delta + 2 * s + 1]]);
                let r = u16::from_be_bytes([self.data[ro + 2 * s], self.data[ro + 2 * s + 1]]);
                if r == 0 {
                    return Some(c.wrapping_add(d as u16));
                }
                let addr = ro + 2 * s + r as usize + 2 * (c - s0) as usize;
                if addr + 2 > self.data.len() {
                    return None;
                }
                let g = u16::from_be_bytes([self.data[addr], self.data[addr + 1]]);
                return Some(if g == 0 { 0 } else { g.wrapping_add(d as u16) });
            }
        }
        None
    }

    /// Datos de contorno (`glyf`) de un glifo, o `None` si es una referencia
    /// vacía (glifo sin contorno, como el espacio).
    pub fn glyph_data(&self, gid: u16) -> Option<&[u8]> {
        let (lo, ll) = self.tables[b"loca"];
        let (go, _) = self.tables[b"glyf"];
        let (a, b) = self.glyph_range(gid)?;
        if a == b || 2 * gid as usize + 2 >= ll {
            return None;
        }
        let s = go + a;
        let e = go + b;
        if e <= self.data.len() && s < e {
            Some(&self.data[s..e])
        } else {
            None
        }
        .map(|sl| {
            let _ = lo;
            sl
        })
    }

    /// Rango [a, b) del glifo en `glyf`, en bytes.
    fn glyph_range(&self, gid: u16) -> Option<(usize, usize)> {
        let (lo, ll) = self.tables[b"loca"];
        let i = gid as usize;
        if self.loca_short {
            if 2 * i + 4 > ll {
                return None;
            }
            let a =
                u16::from_be_bytes([self.data[lo + 2 * i], self.data[lo + 2 * i + 1]]) as usize * 2;
            let b = u16::from_be_bytes([self.data[lo + 2 * i + 2], self.data[lo + 2 * i + 3]])
                as usize
                * 2;
            Some((a, b))
        } else {
            if 4 * i + 8 > ll {
                return None;
            }
            let a = u32::from_be_bytes([
                self.data[lo + 4 * i],
                self.data[lo + 4 * i + 1],
                self.data[lo + 4 * i + 2],
                self.data[lo + 4 * i + 3],
            ]) as usize;
            let b = u32::from_be_bytes([
                self.data[lo + 4 * i + 4],
                self.data[lo + 4 * i + 5],
                self.data[lo + 4 * i + 6],
                self.data[lo + 4 * i + 7],
            ]) as usize;
            Some((a, b))
        }
    }

    /// Tabla `name`: nombre de la familia (nameID 1) si existe.
    pub fn family_name(&self) -> Option<String> {
        let (off, len) = *self.tables.get(b"name")?;
        let count = u16::from_be_bytes([self.data[off + 2], self.data[off + 3]]) as usize;
        let strings = off + u16::from_be_bytes([self.data[off + 4], self.data[off + 5]]) as usize;
        for i in 0..count {
            let o = off + 6 + 12 * i;
            if o + 12 > off + len {
                break;
            }
            let pid = u16::from_be_bytes([self.data[o], self.data[o + 1]]);
            let nid = u16::from_be_bytes([self.data[o + 6], self.data[o + 7]]);
            let nlen = u16::from_be_bytes([self.data[o + 8], self.data[o + 9]]) as usize;
            let noff = u16::from_be_bytes([self.data[o + 10], self.data[o + 11]]) as usize;
            if nid == 1 && pid == 3 && strings + noff + nlen <= self.data.len() && nlen % 2 == 0 {
                let raw = &self.data[strings + noff..strings + noff + nlen];
                let mut s = String::new();
                for k in (0..nlen).step_by(2) {
                    let u = u16::from_be_bytes([raw[k], raw[k + 1]]);
                    if let Some(ch) = char::from_u32(u as u32) {
                        s.push(ch);
                    }
                }
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf";

    /// TIP-33: métricas exactas de una fuente del sistema (si está instalada).
    #[test]
    fn lee_liberation_sans() {
        let p = std::path::Path::new(LIB);
        if !p.exists() {
            eprintln!("(se salta: no está {})", LIB);
            return;
        }
        let f = Ttf::open(p).expect("parse Liberation Sans");
        assert_eq!(f.units_per_em, 2048);
        assert!(f.ascent > 0 && f.descent < 0);
        assert!(f.num_glyphs > 500);
        // 'A' = 1366 u, 'o' = 1139 u (medidos con hmtx/cmap del archivo)
        assert_eq!(f.char_advance('A'), Some(1366));
        assert_eq!(f.char_advance('o'), Some(1139));
        let em = f.char_em('A').unwrap();
        assert!((em - 1366.0 / 2048.0).abs() < 1e-9, "{}", em);
        // el glifo 'A' tiene contorno (glyf no vacío) y el espacio no
        let gid_a = f.glyph_id('A').unwrap();
        assert!(
            f.glyph_data(gid_a).map(|d| d.len() > 0).unwrap_or(false),
            "contorno de A"
        );
        let gid_sp = f.glyph_id(' ').unwrap();
        assert!(
            f.glyph_data(gid_sp).is_none() || f.glyph_data(gid_sp).unwrap().is_empty(),
            "espacio sin contorno"
        );
        assert!(
            f.family_name().unwrap_or_default().contains("Liberation"),
            "familia: {:?}",
            f.family_name()
        );
    }

    #[test]
    fn rechaza_lo_que_no_es_ttf() {
        assert!(Ttf::parse(b"").is_err());
        assert!(Ttf::parse(b"%PDF-1.4 hola").is_err());
        let mut basura = vec![0u8; 64];
        basura[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        assert!(
            Ttf::parse(&basura).is_err(),
            "directorio de tablas truncado"
        );
    }
}
