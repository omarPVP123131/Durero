//! `durero-pdf::subset` — subconjunto de una fuente TrueType para incrustar
//! (TIP-34) y tabla WinAnsi → Unicode para `/ToUnicode`.
//!
//! Estrategia: **se conservan los glyph ids originales** (así los glifos
//! compuestos — `á`, `ñ`, `ü`… — siguen apuntando a sus componentes sin
//! reescribir nada) y se recorta lo que ocupa: `glyf` solo lleva los glifos
//! usados y sus componentes, `loca` se regenera en formato largo, `cmap` se
//! rehace mínima (un segmento por carácter) y conserva `post` original para
//! que la codificación simple WinAnsi pueda resolver nombres de glifo (incluidas
//! las tildes) al renderizar el TrueType incrustado.
//! `head`, `hhea`, `maxp`, `hmtx` y `name` se copian tal cual.
//!
//! La salida es un TTF válido (directorio, checksums y `checkSumAdjustment`
//! incluidos) que se incrusta como `/FontFile2`.

use super::ttf::Ttf;

/// WinAnsiEncoding (cp1252) → Unicode, para los bytes 0x20..=0xFF.
pub fn winansi_char(b: u8) -> Option<char> {
    match b {
        0x20..=0x7E => Some(b as char),
        0xA0..=0xFF => char::from_u32(b as u32),
        0x80 => Some('€'),
        0x82 => Some('‚'),
        0x83 => Some('ƒ'),
        0x84 => Some('„'),
        0x85 => Some('…'),
        0x86 => Some('†'),
        0x87 => Some('‡'),
        0x88 => Some('ˆ'),
        0x89 => Some('‰'),
        0x8A => Some('Š'),
        0x8B => Some('‹'),
        0x8C => Some('Œ'),
        0x8E => Some('Ž'),
        0x91 => Some('‘'),
        0x92 => Some('’'),
        0x93 => Some('“'),
        0x94 => Some('”'),
        0x95 => Some('•'),
        0x96 => Some('–'),
        0x97 => Some('—'),
        0x98 => Some('˜'),
        0x99 => Some('™'),
        0x9A => Some('š'),
        0x9B => Some('›'),
        0x9C => Some('œ'),
        0x9E => Some('ž'),
        0x9F => Some('Ÿ'),
        _ => None,
    }
}

/// Fuente TrueType lista para incrustar en el PDF.
#[derive(Clone, Debug)]
pub struct Subset {
    /// TTF subconjunto (bytes completos)
    pub bytes: Vec<u8>,
    /// nombre PostScript sin el prefijo de subconjunto (p. ej. «LiberationSans»)
    pub ps_name: String,
    /// prefijo de 6 letras (determinista, del contenido)
    pub tag: String,
    pub first_char: u8,
    pub last_char: u8,
    /// anchos en milésimas de em, para FirstChar..=LastChar
    pub widths: Vec<u16>,
    pub bbox: [i16; 4],
    pub ascent: i16,
    pub descent: i16,
    pub cap_height: i16,
    /// (código WinAnsi, Unicode) de cada carácter presente
    pub to_unicode: Vec<(u8, u32)>,
}

fn be16(b: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([b[o], b[o + 1]])
}

fn put16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn put32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_be_bytes());
}

/// Offsets de los componentes de un glifo compuesto (numberOfContours < 0).
fn component_gids(g: &[u8]) -> Vec<u16> {
    let mut out = Vec::new();
    if g.len() < 10 || (be16(g, 0) as i16) >= 0 {
        return out;
    }
    let mut p = 10usize;
    loop {
        if p + 4 > g.len() {
            break;
        }
        let flags = be16(g, p);
        let gid = be16(g, p + 2);
        out.push(gid);
        p += 4;
        p += if flags & 0x0001 != 0 { 4 } else { 2 }; // ARG_1_AND_2_ARE_WORDS
        if flags & 0x0008 != 0 {
            p += 2; // WE_HAVE_A_SCALE
        } else if flags & 0x0040 != 0 {
            p += 4; // X_AND_Y_SCALE
        } else if flags & 0x0080 != 0 {
            p += 8; // TWO_BY_TWO
        }
        if flags & 0x0020 == 0 {
            break; // MORE_COMPONENTS
        }
    }
    out
}

/// Construye el subconjunto para los caracteres `used` (ya en WinAnsi).
pub fn build(ttf: &Ttf, used: &std::collections::BTreeSet<char>, ps_fallback: &str) -> Subset {
    let mut byte_gids: Vec<(u8, u32, u16)> = Vec::new(); // (byte, Unicode, GID)
    for &ch in used {
        let byte = super::fonts::winansi(ch);
        if byte == b'?' && ch != '?' {
            continue;
        }
        if let Some(gid) = ttf.glyph_id(ch) {
            byte_gids.push((byte, ch as u32, gid));
        }
    }
    byte_gids.sort_by_key(|(byte, _, _)| *byte);
    byte_gids.dedup_by_key(|(byte, _, _)| *byte);
    let cmap_gids = byte_gids
        .iter()
        .map(|(_, codepoint, gid)| (*codepoint, *gid))
        .collect();
    build_with_glyphs(ttf, byte_gids, cmap_gids, ps_fallback)
}

/// Construye un subset para CIDs Unicode conservando GID originales.
/// Rechaza `.notdef`; el llamador debe aplicar fallback o emitir diagnóstico.
pub fn build_unicode(
    ttf: &Ttf,
    used: &std::collections::BTreeSet<char>,
    ps_fallback: &str,
) -> Result<Subset, String> {
    let mut cmap_gids = Vec::with_capacity(used.len());
    for &ch in used {
        let gid = ttf
            .glyph_id(ch)
            .filter(|gid| *gid != 0)
            .ok_or_else(|| format!("U+{:04X} no tiene glifo utilizable", ch as u32))?;
        cmap_gids.push((ch as u32, gid));
    }
    Ok(build_with_glyphs(ttf, Vec::new(), cmap_gids, ps_fallback))
}

fn build_with_glyphs(
    ttf: &Ttf,
    byte_gids: Vec<(u8, u32, u16)>,
    mut cmap_gids: Vec<(u32, u16)>,
    ps_fallback: &str,
) -> Subset {
    cmap_gids.sort_unstable_by_key(|(codepoint, _)| *codepoint);
    cmap_gids.dedup_by_key(|(codepoint, _)| *codepoint);
    // GIDs usados + componentes de compuestos (con cierre).
    let mut keep: std::collections::BTreeSet<u16> = std::collections::BTreeSet::new();
    keep.insert(0);
    let mut pending: Vec<u16> = cmap_gids.iter().map(|(_, gid)| *gid).collect();
    while let Some(g) = pending.pop() {
        if !keep.insert(g) {
            continue;
        }
        if let Some(d) = ttf.glyph_data(g) {
            for cg in component_gids(d) {
                if !keep.contains(&cg) {
                    pending.push(cg);
                }
            }
        }
    }

    // 3) glyf + loca (formato largo, ids originales, glifos no usados vacíos)
    let n_glyphs = ttf.num_glyphs as usize;
    let mut glyf: Vec<u8> = Vec::new();
    let mut loca: Vec<u32> = Vec::with_capacity(n_glyphs + 1);
    for gid in 0..n_glyphs {
        loca.push(glyf.len() as u32);
        if keep.contains(&(gid as u16)) {
            if let Some(d) = ttf.glyph_data(gid as u16) {
                glyf.extend_from_slice(d);
                while glyf.len() % 4 != 0 {
                    glyf.push(0);
                }
            }
        }
    }
    loca.push(glyf.len() as u32);
    let mut loca_b: Vec<u8> = Vec::with_capacity((n_glyphs + 1) * 4);
    for o in &loca {
        put32(&mut loca_b, *o);
    }

    // 4) cmap format 12: conserva puntos suplementarios y GIDs originales.
    let mut cmap: Vec<u8> = Vec::new();
    {
        let mut groups: Vec<(u32, u32, u32)> = Vec::new();
        for &(codepoint, gid) in &cmap_gids {
            if let Some(last) = groups.last_mut() {
                let expected_cp = last.1.saturating_add(1);
                let expected_gid = last.2.saturating_add(last.1 - last.0 + 1);
                if codepoint == expected_cp && u32::from(gid) == expected_gid {
                    last.1 = codepoint;
                    continue;
                }
            }
            groups.push((codepoint, codepoint, u32::from(gid)));
        }
        put16(&mut cmap, 0); // version
        put16(&mut cmap, 1); // numTables
        put16(&mut cmap, 3); // Windows
        put16(&mut cmap, 10); // UCS-4
        put32(&mut cmap, 12); // offset to format 12 subtable
        put16(&mut cmap, 12); // format
        put16(&mut cmap, 0); // reserved
        put32(&mut cmap, (16 + groups.len() * 12) as u32);
        put32(&mut cmap, 0); // language
        put32(&mut cmap, groups.len() as u32);
        for (first, last, first_gid) in groups {
            put32(&mut cmap, first);
            put32(&mut cmap, last);
            put32(&mut cmap, first_gid);
        }
    }

    // 5) tablas copiadas: head, hhea, maxp, hmtx, name, OS/2 (si está)
    let raw = ttf.raw();
    let tab = |tag: &[u8; 4]| -> Option<(usize, usize)> { ttf.table_range(tag) };
    let mut head = raw[tab(b"head").unwrap().0..tab(b"head").unwrap().0 + 54].to_vec();
    // indexToLocFormat = 1 (long), checkSumAdjustment se pone luego
    head[50..52].copy_from_slice(&1i16.to_be_bytes());
    head[8..12].copy_from_slice(&0u32.to_be_bytes());
    let hhea = raw[tab(b"hhea").unwrap().0..tab(b"hhea").unwrap().0 + 36].to_vec();
    let maxp = raw
        [tab(b"maxp").unwrap().0..tab(b"maxp").unwrap().0 + tab(b"maxp").unwrap().1.min(32)]
        .to_vec();
    let hmtx_range = tab(b"hmtx").unwrap();
    let hmtx = raw[hmtx_range.0..hmtx_range.0 + hmtx_range.1].to_vec();
    // Simple TrueType fonts in PDF resolve WinAnsi bytes through glyph names.
    // A synthetic `post` format 3 drops those names, so readers render common
    // accented characters as missing-glyph boxes even though `cmap` contains
    // the right Unicode→GID entries. Preserve the source post table: GIDs are
    // intentionally stable in this subset, including composite glyph parts.
    let post = ttf
        .table_range(b"post")
        .map(|(off, len)| ttf.raw()[off..off + len].to_vec())
        .unwrap_or_else(|| {
            let mut post = vec![0u8; 32];
            post[0..4].copy_from_slice(&0x0003_0000u32.to_be_bytes());
            post[8..10].copy_from_slice(&(-100i16).to_be_bytes());
            post[10..12].copy_from_slice(&50i16.to_be_bytes());
            post
        });

    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"cmap", cmap),
        (*b"glyf", glyf),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", hmtx),
        (*b"loca", loca_b),
        (*b"maxp", maxp),
        (*b"post", post),
    ];
    if let Some((o, l)) = tab(b"name") {
        tables.push((*b"name", raw[o..o + l].to_vec()));
    }
    if let Some((o, l)) = tab(b"OS/2") {
        tables.push((*b"OS/2", raw[o..o + l.min(96)].to_vec()));
    }
    tables.sort_by_key(|(t, _)| *t);

    // 6) directorio + tablas + checksums
    let n = tables.len() as u16;
    let mut sr = 1u16;
    let mut es = 0u16;
    while sr * 2 <= n {
        sr *= 2;
        es += 1;
    }
    let mut font: Vec<u8> = Vec::new();
    put32(&mut font, 0x0001_0000);
    put16(&mut font, n);
    put16(&mut font, sr * 16);
    put16(&mut font, es);
    put16(&mut font, n * 16 - sr * 16);
    let dir_off = font.len();
    font.resize(font.len() + 16 * tables.len(), 0);
    let check_sum = |d: &[u8]| -> u32 {
        let mut s = 0u32;
        let mut i = 0;
        while i < d.len() {
            let mut w = [0u8; 4];
            let k = (d.len() - i).min(4);
            w[..k].copy_from_slice(&d[i..i + k]);
            s = s.wrapping_add(u32::from_be_bytes(w));
            i += 4;
        }
        s
    };
    let head_index = tables.iter().position(|(t, _)| t == b"head").unwrap();
    let mut head_offset = 0usize;
    for (i, (tag, data)) in tables.iter().enumerate() {
        let off = font.len();
        if i == head_index {
            head_offset = off;
        }
        let csum = check_sum(data);
        font.extend_from_slice(data);
        while font.len() % 4 != 0 {
            font.push(0);
        }
        let rec = dir_off + 16 * i;
        font[rec..rec + 4].copy_from_slice(tag);
        font[rec + 4..rec + 8].copy_from_slice(&csum.to_be_bytes());
        font[rec + 8..rec + 12].copy_from_slice(&(off as u32).to_be_bytes());
        font[rec + 12..rec + 16].copy_from_slice(&(data.len() as u32).to_be_bytes());
    }
    // checkSumAdjustment = 0xB1B0AFBA − checksum(archivo)
    let total = check_sum(&font);
    let adj = 0xB1B0_AFBAu32.wrapping_sub(total);
    font[head_offset + 8..head_offset + 12].copy_from_slice(&adj.to_be_bytes());

    // 7) métricas para el PDF (1000 em)
    let upem = ttf.units_per_em as f64;
    let scale = |v: i32| -> i16 { ((v as f64) * 1000.0 / upem).round() as i16 };
    let first = byte_gids.first().map(|(b, _, _)| *b).unwrap_or(32);
    let last = byte_gids.last().map(|(b, _, _)| *b).unwrap_or(126);
    let mut widths: Vec<u16> = Vec::new();
    for b in first..=last {
        let w = byte_gids
            .iter()
            .find(|(bb, _, _)| *bb == b)
            .map(|(_, _, gid)| ((ttf.advance(*gid) as f64) * 1000.0 / upem).round() as u16)
            .unwrap_or(0);
        widths.push(w);
    }
    let bbox = [
        scale(be16(raw, 36) as i16 as i32),
        scale(be16(raw, 38) as i16 as i32),
        scale(be16(raw, 40) as i16 as i32),
        scale(be16(raw, 42) as i16 as i32),
    ];
    let ascent = scale(ttf.ascent as i32);
    let descent = scale(ttf.descent as i32);
    let cap_height = ((ascent as i32) * 7) / 10;
    let cap_height = cap_height as i16;
    // nombre PostScript sin espacios (de la familia, o el de reserva)
    let fam = ttf.family_name().unwrap_or_else(|| ps_fallback.to_string());
    let ps_name: String = fam
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let ps_name = if ps_name.is_empty() {
        ps_fallback.to_string()
    } else {
        ps_name
    };
    // etiqueta de 6 letras determinista (del propio subconjunto)
    let h = check_sum(&font).wrapping_mul(2654435761) ^ check_sum(&font[..font.len().min(3000)]);
    let mut tag = String::new();
    for i in 0..6 {
        let v = ((h >> (i * 4)) & 0xF) as u8;
        tag.push((b'A' + v) as char);
    }
    let to_unicode: Vec<(u8, u32)> = byte_gids.iter().map(|(b, cp, _)| (*b, *cp)).collect();
    Subset {
        bytes: font,
        ps_name,
        tag,
        first_char: first,
        last_char: last,
        widths,
        bbox,
        ascent,
        descent,
        cap_height,
        to_unicode,
    }
}

impl Subset {
    /// CMap `/ToUnicode` que mapea los códigos WinAnsi usados a Unicode.
    pub fn tounicode_cmap(&self) -> String {
        let mut s = String::new();
        s.push_str("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n");
        s.push_str("/CIDSystemInfo <</Registry (Adobe) /Ordering (UCS) /Supplement 0>> def\n");
        s.push_str("/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n");
        s.push_str("1 begincodespacerange\n<00> <FF>\nendcodespacerange\n");
        for chunk in self.to_unicode.chunks(100) {
            s.push_str(&format!("{} beginbfchar\n", chunk.len()));
            for (b, cp) in chunk {
                if *cp <= 0xFFFF {
                    s.push_str(&format!("<{:02X}> <{:04X}>\n", b, cp));
                } else {
                    let u = *cp - 0x10000;
                    let hi = 0xD800 + (u >> 10);
                    let lo = 0xDC00 + (u & 0x3FF);
                    s.push_str(&format!("<{:02X}> <{:04X}{:04X}>\n", b, hi, lo));
                }
            }
            s.push_str("endbfchar\n");
        }
        s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const LIB: &str = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf";

    /// TIP-34: un subconjunto real de una fuente del sistema es un TTF válido
    /// que conserva los glyph ids de los caracteres usados (incl. compuestos).
    #[test]
    fn unicode_subset_preserves_non_winansi_cmap_entries() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
        if !path.exists() {
            eprintln!("(se salta: no está {})", path.display());
            return;
        }
        let source = Ttf::open(&path).unwrap();
        let used: BTreeSet<char> = ['A', 'á', 'Ω', 'Ж']
            .into_iter()
            .filter(|ch| source.glyph_id(*ch).is_some_and(|gid| gid != 0))
            .collect();
        assert!(used.contains(&'A'));
        let subset = build_unicode(&source, &used, "LiberationSans").unwrap();
        let parsed = Ttf::parse(&subset.bytes).unwrap();
        for ch in used {
            assert_eq!(
                parsed.glyph_id(ch),
                source.glyph_id(ch),
                "U+{:04X}",
                ch as u32
            );
        }
    }

    #[test]
    fn subset_de_liberation_sans_es_valido() {
        if !std::path::Path::new(LIB).exists() {
            eprintln!("(se salta: no está {})", LIB);
            return;
        }
        let ttf = Ttf::open(std::path::Path::new(LIB)).unwrap();
        let mut used: BTreeSet<char> = "Hola, mundo. ¿Qué tal? áéíóú ñ—«»… üÜ ÁÉÍÓÚÑ ¡2026 A"
            .chars()
            .collect();
        used.insert('€');
        let sub = build(&ttf, &used, "LiberationSans");
        // es un TTF parseable, mucho menor que el original
        let back = Ttf::parse(&sub.bytes).expect("el subset se vuelve a leer");
        assert!(sub.bytes.len() < 300_000, "tamaño {}", sub.bytes.len());
        let (source_post, source_post_len) = ttf.table_range(b"post").unwrap();
        let (subset_post, subset_post_len) = back.table_range(b"post").unwrap();
        assert_eq!(
            &back.raw()[subset_post..subset_post + subset_post_len],
            &ttf.raw()[source_post..source_post + source_post_len],
            "preservar nombres PostScript de los glifos WinAnsi"
        );
        assert!(back.glyph_id('A').is_some(), "cmap conserva 'A'");
        // un carácter no usado ya no está en el cmap del subconjunto
        assert!(
            back.glyph_id('Z').is_none(),
            "solo lo usado viaja en el cmap"
        );
        // los glyph ids son los mismos que en el original (compuestos intactos)
        for c in [
            'H', 'o', 'l', 'a', 'á', 'é', 'í', 'ó', 'ú', 'ñ', 'ü', 'Á', 'É', 'Í', 'Ó', 'Ú', 'Ñ',
            'Ü', '¿', '¡', '—', '€',
        ] {
            assert_eq!(back.glyph_id(c), ttf.glyph_id(c), "gid de {:?}", c);
        }
        // el contorno de 'A' es idéntico byte a byte; el de 'á' también (compuesto)
        for c in ['A', 'á', 'É', '¿', '¡'] {
            let g = back.glyph_id(c).unwrap();
            let d1 = ttf.glyph_data(g).unwrap_or(&[]);
            let d2 = back.glyph_data(g).unwrap_or(&[]);
            assert_eq!(d1, d2, "contorno de {:?} intacto", c);
        }
        assert_eq!(back.units_per_em, 2048);
        assert_eq!(back.advance(back.glyph_id('A').unwrap()), 1366);
        assert_eq!(back.advance(back.glyph_id('o').unwrap()), 1139);
        // anchos en 1000 em y CMap ToUnicode
        let i = sub
            .to_unicode
            .iter()
            .position(|(_, cp)| *cp == 'A' as u32)
            .unwrap();
        let b = sub.to_unicode[i].0;
        let wi = (b - sub.first_char) as usize;
        assert!(
            (sub.widths[wi] as i32 - 667).abs() <= 1,
            "ancho de A ≈ 667: {}",
            sub.widths[wi]
        );
        let cm = sub.tounicode_cmap();
        assert!(
            cm.contains("beginbfchar") && cm.contains("<41> <0041>"),
            "ToUnicode de A: {}",
            &cm[cm.len().saturating_sub(400)..]
        );
        assert!(cm.contains("<F1> <00F1>"), "ToUnicode de ñ");
        assert_eq!(sub.tag.len(), 6);
        assert!(sub.ps_name.contains("Liberation"));
        // determinismo: dos construcciones dan los mismos bytes
        let sub2 = build(&ttf, &used, "LiberationSans");
        assert_eq!(sub.bytes, sub2.bytes);
    }

    #[test]
    fn winansi_a_unicode() {
        assert_eq!(winansi_char(0x41), Some('A'));
        assert_eq!(winansi_char(0xF1), Some('ñ'));
        assert_eq!(winansi_char(0x97), Some('—'));
        assert_eq!(winansi_char(0x80), Some('€'));
        assert_eq!(winansi_char(0x85), Some('…'));
        assert_eq!(winansi_char(0x05), None);
    }
}
