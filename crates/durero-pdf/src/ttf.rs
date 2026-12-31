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
    /// Kerning legado `kern` formato 0, en unidades de la fuente.
    kern_pairs: BTreeMap<(u16, u16), i16>,
    /// Flags de embedding de `OS/2`.
    fs_type: u16,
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
            if tables.insert(tag, (off, len)).is_some() {
                return Err(format!(
                    "ttf: tabla duplicada {}",
                    String::from_utf8_lossy(&tag)
                ));
            }
        }
        for tag in [b"CFF ", b"CFF2"] {
            if tables.contains_key(tag) {
                return Err(format!(
                    "ttf: contornos {} no soportados",
                    String::from_utf8_lossy(tag)
                ));
            }
        }
        for tag in [b"fvar", b"gvar", b"avar", b"HVAR", b"VVAR", b"MVAR"] {
            if tables.contains_key(tag) {
                return Err(format!(
                    "ttf: fuente variable no soportada (tabla {})",
                    String::from_utf8_lossy(tag)
                ));
            }
        }
        for tag in [
            b"COLR", b"CPAL", b"CBDT", b"CBLC", b"sbix", b"SVG ", b"EBDT", b"EBLC", b"EBSC",
            b"bdat", b"bloc",
        ] {
            if tables.contains_key(tag) {
                return Err(format!(
                    "ttf: fuentes de color/bitmap no soportadas (tabla {})",
                    String::from_utf8_lossy(tag)
                ));
            }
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
        if num_glyphs == 0 {
            return Err("ttf: maxp declara cero glifos".into());
        }
        if num_h_metrics == 0 || num_h_metrics > num_glyphs {
            return Err("ttf: número de métricas hhea inválido".into());
        }
        let hmtx_min = 4usize
            .checked_mul(num_h_metrics as usize)
            .and_then(|size| size.checked_add(2 * (num_glyphs - num_h_metrics) as usize))
            .ok_or_else(|| "ttf: tamaño hmtx desbordado".to_string())?;
        if tables[b"hmtx"].1 < hmtx_min {
            return Err("ttf: hmtx truncada".into());
        }
        let loca_short = match loca_format {
            0 => true,
            1 => false,
            _ => return Err("ttf: indexToLocFormat debe ser 0 o 1".into()),
        };
        let loca_entry_size = if loca_short { 2usize } else { 4usize };
        let loca_required = loca_entry_size * (num_glyphs as usize + 1);
        if tables[b"loca"].1 < loca_required {
            return Err("ttf: loca truncada".into());
        }
        let (loca_offset, _) = tables[b"loca"];
        let glyf_len = tables[b"glyf"].1;
        let mut previous = 0usize;
        for index in 0..=num_glyphs as usize {
            let offset = loca_offset + index * loca_entry_size;
            let current = if loca_short {
                u16::from_be_bytes([bytes[offset], bytes[offset + 1]]) as usize * 2
            } else {
                u32::from_be_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                ]) as usize
            };
            if current < previous || current > glyf_len {
                return Err("ttf: offsets de loca no son monótonos o exceden glyf".into());
            }
            previous = current;
        }
        validate_cmap(bytes, tables[b"cmap"], num_glyphs)?;
        if let Some((name_offset, name_len)) = tables.get(b"name").copied() {
            validate_name_table(bytes, name_offset, name_len)?;
        }
        let (os2_offset, os2_len) = tables.get(b"OS/2").copied().ok_or_else(|| {
            "ttf: falta la tabla OS/2 requerida para validar embedding".to_string()
        })?;
        if os2_len < 10 {
            return Err("ttf: OS/2 truncada antes de fsType".into());
        }
        let fs_type = u16::from_be_bytes([bytes[os2_offset + 8], bytes[os2_offset + 9]]);
        let prohibited = fs_type & (0x0002 | 0x0100 | 0x0200);
        if prohibited != 0 {
            return Err(format!(
                "ttf: embedding/subsetting prohibido por OS/2.fsType 0x{fs_type:04X}"
            ));
        }
        let kern_pairs = tables
            .get(b"kern")
            .map(|(offset, length)| parse_kern_table(bytes, *offset, *length))
            .unwrap_or_default();
        Ok(Ttf {
            data: bytes.to_vec(),
            tables,
            units_per_em,
            ascent,
            descent,
            num_glyphs,
            num_h_metrics,
            kern_pairs,
            fs_type,
            loca_short,
        })
    }

    /// Bytes completos del archivo (para el subconjunto).
    pub fn raw(&self) -> &[u8] {
        &self.data
    }

    /// Flags de embedding leídos de `OS/2.fsType`.
    pub fn fs_type(&self) -> u16 {
        self.fs_type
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

    /// Kerning horizontal entre dos caracteres, en em (negative = closer).
    pub fn kern_em(&self, left: char, right: char) -> f64 {
        let (Some(left), Some(right)) = (self.glyph_id(left), self.glyph_id(right)) else {
            return 0.0;
        };
        self.kern_pairs.get(&(left, right)).copied().unwrap_or(0) as f64 / self.units_per_em as f64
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
                    let glyph = g0 + (cp - s);
                    return (glyph < u32::from(self.num_glyphs)).then_some(glyph as u16);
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
                    let glyph = c.wrapping_add(d as u16);
                    return (glyph < self.num_glyphs).then_some(glyph);
                }
                let addr = ro + 2 * s + r as usize + 2 * (c - s0) as usize;
                if addr + 2 > self.data.len() {
                    return None;
                }
                let g = u16::from_be_bytes([self.data[addr], self.data[addr + 1]]);
                let glyph = if g == 0 { 0 } else { g.wrapping_add(d as u16) };
                return (glyph < self.num_glyphs).then_some(glyph);
            }
        }
        None
    }

    /// Datos de contorno (`glyf`) de un glifo, o `None` si es una referencia
    /// vacía (glifo sin contorno, como el espacio).
    pub fn glyph_data(&self, gid: u16) -> Option<&[u8]> {
        let (_, ll) = self.tables[b"loca"];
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
    }

    /// Rango [a, b) del glifo en `glyf`, en bytes.
    fn glyph_range(&self, gid: u16) -> Option<(usize, usize)> {
        if gid >= self.num_glyphs {
            return None;
        }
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

fn validate_cmap(bytes: &[u8], (offset, length): (usize, usize), num_glyphs: u16) -> Tres<()> {
    let cmap = bytes
        .get(offset..offset.checked_add(length).ok_or("ttf: cmap desbordada")?)
        .ok_or("ttf: cmap fuera del archivo")?;
    if cmap.len() < 4 {
        return Err("ttf: cmap truncada".into());
    }
    let version = u16::from_be_bytes([cmap[0], cmap[1]]);
    let count = u16::from_be_bytes([cmap[2], cmap[3]]) as usize;
    if version != 0
        || 4usize
            .checked_add(8 * count)
            .is_none_or(|end| end > cmap.len())
    {
        return Err("ttf: directorio cmap inválido o truncado".into());
    }
    let mut usable = false;
    for index in 0..count {
        let record = 4 + index * 8;
        let platform = u16::from_be_bytes([cmap[record], cmap[record + 1]]);
        let encoding = u16::from_be_bytes([cmap[record + 2], cmap[record + 3]]);
        let relative = u32::from_be_bytes([
            cmap[record + 4],
            cmap[record + 5],
            cmap[record + 6],
            cmap[record + 7],
        ]) as usize;
        let start = relative;
        if start.checked_add(2).is_none_or(|end| end > cmap.len()) {
            return Err("ttf: subtabla cmap fuera de límites".into());
        }
        let format = u16::from_be_bytes([cmap[start], cmap[start + 1]]);
        let unicode = platform == 0 || platform == 3 && matches!(encoding, 1 | 10);
        if !unicode || !matches!(format, 4 | 12) {
            continue;
        }
        if format == 4 {
            if start.checked_add(7).is_none_or(|end| end > cmap.len()) {
                return Err("ttf: cmap format 4 truncado".into());
            }
            let sub_len = u16::from_be_bytes([cmap[start + 2], cmap[start + 3]]) as usize;
            let segment_count_x2 = u16::from_be_bytes([cmap[start + 6], cmap[start + 7]]) as usize;
            if segment_count_x2 == 0 || segment_count_x2 % 2 != 0 {
                return Err("ttf: cmap format 4 tiene segmentCount inválido".into());
            }
            let segments = segment_count_x2 / 2;
            let required = 16usize
                .checked_add(
                    8usize
                        .checked_mul(segments)
                        .ok_or("ttf: cmap format 4 desbordada")?,
                )
                .ok_or("ttf: cmap format 4 desbordada")?;
            if sub_len < required
                || start
                    .checked_add(sub_len)
                    .is_none_or(|end| end > cmap.len())
            {
                return Err("ttf: subtabla cmap format 4 truncada".into());
            }
            let end_codes = start + 14;
            let start_codes = end_codes + 2 * segments + 2;
            let range_offsets = start_codes + 4 * segments;
            for segment in 0..segments {
                let end = u16::from_be_bytes([
                    cmap[end_codes + segment * 2],
                    cmap[end_codes + segment * 2 + 1],
                ]);
                let first = u16::from_be_bytes([
                    cmap[start_codes + segment * 2],
                    cmap[start_codes + segment * 2 + 1],
                ]);
                let range = u16::from_be_bytes([
                    cmap[range_offsets + segment * 2],
                    cmap[range_offsets + segment * 2 + 1],
                ]) as usize;
                if first > end {
                    return Err("ttf: rango cmap format 4 invertido".into());
                }
                if range != 0 {
                    let last = range_offsets + segment * 2 + range + 2 * (end - first) as usize + 2;
                    if last > start + sub_len {
                        return Err("ttf: idRangeOffset cmap format 4 fuera de límites".into());
                    }
                }
            }
        } else {
            if start.checked_add(16).is_none_or(|end| end > cmap.len()) {
                return Err("ttf: cmap format 12 truncado".into());
            }
            let sub_len = u32::from_be_bytes([
                cmap[start + 4],
                cmap[start + 5],
                cmap[start + 6],
                cmap[start + 7],
            ]) as usize;
            let groups = u32::from_be_bytes([
                cmap[start + 12],
                cmap[start + 13],
                cmap[start + 14],
                cmap[start + 15],
            ]) as usize;
            let groups_len = 12usize
                .checked_mul(groups)
                .and_then(|size| size.checked_add(16))
                .ok_or("ttf: cmap format 12 desbordada")?;
            if sub_len < groups_len
                || start
                    .checked_add(sub_len)
                    .is_none_or(|end| end > cmap.len())
            {
                return Err("ttf: subtabla cmap format 12 truncada".into());
            }
            let mut previous_end = None;
            for group in 0..groups {
                let record = start + 16 + group * 12;
                let first = u32::from_be_bytes([
                    cmap[record],
                    cmap[record + 1],
                    cmap[record + 2],
                    cmap[record + 3],
                ]);
                let last = u32::from_be_bytes([
                    cmap[record + 4],
                    cmap[record + 5],
                    cmap[record + 6],
                    cmap[record + 7],
                ]);
                let first_glyph = u32::from_be_bytes([
                    cmap[record + 8],
                    cmap[record + 9],
                    cmap[record + 10],
                    cmap[record + 11],
                ]);
                let last_glyph = first_glyph.checked_add(last.saturating_sub(first));
                if first > last
                    || last > 0x10ffff
                    || previous_end.is_some_and(|end| first <= end)
                    || last_glyph.is_none_or(|glyph| glyph >= u32::from(num_glyphs))
                {
                    return Err("ttf: grupo cmap format 12 fuera de rango".into());
                }
                previous_end = Some(last);
            }
        }
        usable = true;
    }
    if !usable {
        return Err("ttf: no hay cmap Unicode compatible format 4 o 12".into());
    }
    Ok(())
}

fn validate_name_table(bytes: &[u8], offset: usize, length: usize) -> Tres<()> {
    let name = bytes
        .get(offset..offset.checked_add(length).ok_or("ttf: name desbordada")?)
        .ok_or("ttf: name fuera del archivo")?;
    if name.len() < 6 {
        return Err("ttf: name truncada".into());
    }
    let count = u16::from_be_bytes([name[2], name[3]]) as usize;
    let strings = u16::from_be_bytes([name[4], name[5]]) as usize;
    let records_end = 6usize
        .checked_add(count.checked_mul(12).ok_or("ttf: name desbordada")?)
        .ok_or("ttf: name desbordada")?;
    if records_end > name.len() || strings < records_end || strings > name.len() {
        return Err("ttf: directorio name inválido".into());
    }
    for index in 0..count {
        let record = 6 + index * 12;
        let byte_len = u16::from_be_bytes([name[record + 8], name[record + 9]]) as usize;
        let string_offset = u16::from_be_bytes([name[record + 10], name[record + 11]]) as usize;
        if strings
            .checked_add(string_offset)
            .and_then(|start| start.checked_add(byte_len))
            .is_none_or(|end| end > name.len())
        {
            return Err("ttf: string de tabla name fuera de límites".into());
        }
    }
    Ok(())
}

fn parse_kern_table(data: &[u8], offset: usize, length: usize) -> BTreeMap<(u16, u16), i16> {
    let mut pairs = BTreeMap::new();
    let Some(end) = offset.checked_add(length).filter(|end| *end <= data.len()) else {
        return pairs;
    };
    if length < 4 || u16::from_be_bytes([data[offset], data[offset + 1]]) != 0 {
        return pairs;
    }
    let subtables = u16::from_be_bytes([data[offset + 2], data[offset + 3]]) as usize;
    let mut pos = offset + 4;
    for _ in 0..subtables {
        if pos + 6 > end {
            break;
        }
        let sub_len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        let coverage = u16::from_be_bytes([data[pos + 4], data[pos + 5]]);
        let Some(sub_end) = pos.checked_add(sub_len).filter(|sub_end| *sub_end <= end) else {
            break;
        };
        let format = coverage >> 8;
        let horizontal = coverage & 1 != 0;
        if format == 0 && horizontal && sub_len >= 14 {
            let pair_count = u16::from_be_bytes([data[pos + 6], data[pos + 7]]) as usize;
            let pairs_start = pos + 14;
            let required = pairs_start.saturating_add(pair_count.saturating_mul(6));
            if required <= sub_end {
                for index in 0..pair_count {
                    let pair = pairs_start + index * 6;
                    let left = u16::from_be_bytes([data[pair], data[pair + 1]]);
                    let right = u16::from_be_bytes([data[pair + 2], data[pair + 3]]);
                    let value = i16::from_be_bytes([data[pair + 4], data[pair + 5]]);
                    pairs.insert((left, right), value);
                }
            }
        }
        if sub_len < 6 {
            break;
        }
        pos = sub_end;
    }
    pairs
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
        assert!(f.kern_em('A', 'V') < 0.0, "Liberation Sans AV kerning");
        // el glifo 'A' tiene contorno (glyf no vacío) y el espacio no
        let gid_a = f.glyph_id('A').unwrap();
        assert!(
            f.glyph_data(gid_a).map(|d| !d.is_empty()).unwrap_or(false),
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
    fn fixture_valida_embedding_y_rechaza_fs_type_prohibido() {
        const FONT: &[u8] = include_bytes!("../../../test-assets/fonts/LiberationSans-Regular.ttf");
        let parsed = Ttf::parse(FONT).expect("fixture TrueType");
        assert_eq!(parsed.fs_type(), 0);

        let table_count = u16::from_be_bytes([FONT[4], FONT[5]]) as usize;
        let os2_offset = (0..table_count)
            .map(|index| 12 + index * 16)
            .find(|offset| &FONT[*offset..*offset + 4] == b"OS/2")
            .map(|offset| {
                u32::from_be_bytes([
                    FONT[offset + 8],
                    FONT[offset + 9],
                    FONT[offset + 10],
                    FONT[offset + 11],
                ]) as usize
            })
            .expect("directorio contiene OS/2");
        for prohibited in [0x0002u16, 0x0100, 0x0200] {
            let mut bytes = FONT.to_vec();
            bytes[os2_offset + 8..os2_offset + 10].copy_from_slice(&prohibited.to_be_bytes());
            let error = Ttf::parse(&bytes).unwrap_err();
            assert!(error.contains("fsType"), "{error}");
        }
    }

    #[test]
    fn cmap_corrupto_se_rechaza_sin_panico() {
        const FONT: &[u8] = include_bytes!("../../../test-assets/fonts/LiberationSans-Regular.ttf");
        let table_count = u16::from_be_bytes([FONT[4], FONT[5]]) as usize;
        let cmap_record = (0..table_count)
            .map(|index| 12 + index * 16)
            .find(|offset| &FONT[*offset..*offset + 4] == b"cmap")
            .expect("directorio contiene cmap");
        let mut bytes = FONT.to_vec();
        let cmap_offset = u32::from_be_bytes([
            bytes[cmap_record + 8],
            bytes[cmap_record + 9],
            bytes[cmap_record + 10],
            bytes[cmap_record + 11],
        ]) as usize;
        bytes[cmap_offset + 8..cmap_offset + 12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(Ttf::parse(&bytes).unwrap_err().contains("cmap"));
    }

    #[test]
    fn rechaza_tablas_de_fuentes_variables_color_y_cff() {
        const FONT: &[u8] = include_bytes!("../../../test-assets/fonts/LiberationSans-Regular.ttf");
        let table_count = u16::from_be_bytes([FONT[4], FONT[5]]) as usize;
        let name_record = (0..table_count)
            .map(|index| 12 + index * 16)
            .find(|offset| &FONT[*offset..*offset + 4] == b"name")
            .expect("directorio contiene name");
        for (tag, expected) in [
            (*b"fvar", "variable"),
            (*b"COLR", "color/bitmap"),
            (*b"CFF2", "CFF2"),
        ] {
            let mut bytes = FONT.to_vec();
            bytes[name_record..name_record + 4].copy_from_slice(&tag);
            let error = Ttf::parse(&bytes).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn cmap_format12_con_glyph_desbordado_se_rechaza_sin_panico() {
        const FONT: &[u8] = include_bytes!("../../../test-assets/fonts/LiberationSans-Regular.ttf");
        let table_count = u16::from_be_bytes([FONT[4], FONT[5]]) as usize;
        let cmap_record = (0..table_count)
            .map(|index| 12 + index * 16)
            .find(|offset| &FONT[*offset..*offset + 4] == b"cmap")
            .expect("directorio contiene cmap");
        let cmap_offset = u32::from_be_bytes([
            FONT[cmap_record + 8],
            FONT[cmap_record + 9],
            FONT[cmap_record + 10],
            FONT[cmap_record + 11],
        ]) as usize;
        let appended_relative = FONT.len() - cmap_offset;
        let appended_subtable = [
            0, 12, 0, 0, 0, 0, 0, 28, 0, 0, 0, 0, 0, 0, 0, 1, // header, one group
            0, 0, 0, 0, 0, 0, 0, 1, 255, 255, 255, 255, // start=0, end=1, glyph=UINT32_MAX
        ];
        let mut bytes = FONT.to_vec();
        bytes.extend_from_slice(&appended_subtable);
        bytes[cmap_record + 12..cmap_record + 16]
            .copy_from_slice(&((appended_relative + appended_subtable.len()) as u32).to_be_bytes());
        let first_encoding = cmap_offset + 4;
        bytes[first_encoding..first_encoding + 4].copy_from_slice(&[0, 0, 0, 4]);
        bytes[first_encoding + 4..first_encoding + 8]
            .copy_from_slice(&(appended_relative as u32).to_be_bytes());
        assert!(Ttf::parse(&bytes).unwrap_err().contains("cmap"));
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
