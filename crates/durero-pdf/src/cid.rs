//! Deterministic Unicode-to-CID primitives for PDF Type 0/CIDFont resources.
//!
//! This module deliberately handles one Unicode scalar per CID. It does not
//! perform normalization, bidi, ligature substitution, or mark positioning.

use crate::ttf::Ttf;
use std::collections::{BTreeMap, BTreeSet};

const MAX_CIDS: usize = 65_535;

/// The selected source face and glyph for one Unicode scalar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphSelection {
    pub font_index: usize,
    pub gid: u16,
}

/// A contiguous text run assigned to one face in a fallback chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontRun {
    pub font_index: usize,
    pub text: String,
}

/// Ordered local TrueType faces for a semantic font role. The first face with
/// a non-.notdef cmap entry wins independently for each scalar.
#[derive(Clone, Copy, Debug)]
pub struct FontChain<'a> {
    fonts: &'a [Ttf],
}

impl<'a> FontChain<'a> {
    pub fn new(fonts: &'a [Ttf]) -> Result<Self, String> {
        if fonts.is_empty() {
            return Err("font chain must contain a primary face".into());
        }
        Ok(Self { fonts })
    }

    pub fn fonts(&self) -> &'a [Ttf] {
        self.fonts
    }

    pub fn resolve(&self, ch: char) -> Result<GlyphSelection, String> {
        for (font_index, font) in self.fonts.iter().enumerate() {
            if let Some(gid) = font.glyph_id(ch).filter(|gid| *gid != 0) {
                validate_scalar_for_base(ch)?;
                return Ok(GlyphSelection { font_index, gid });
            }
        }
        Err(format!(
            "error[D0903]: U+{:04X} no tiene glifo en la cadena de fuentes configurada",
            ch as u32
        ))
    }

    /// Resolve text per scalar and coalesce adjacent characters that select
    /// the same face. The Unicode scalar sequence itself is unchanged.
    pub fn runs(&self, text: &str) -> Result<Vec<FontRun>, String> {
        let mut runs: Vec<FontRun> = Vec::new();
        for ch in text.chars() {
            let selected = self.resolve(ch)?;
            if let Some(last) = runs
                .last_mut()
                .filter(|run| run.font_index == selected.font_index)
            {
                last.text.push(ch);
            } else {
                runs.push(FontRun {
                    font_index: selected.font_index,
                    text: ch.to_string(),
                });
            }
        }
        Ok(runs)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CidEntry {
    pub cid: u16,
    pub codepoint: u32,
    pub gid: u16,
    pub width_1000_em: u16,
}

/// A stable, per-font CID assignment. Input order does not affect the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CidMap {
    entries: Vec<CidEntry>,
    by_char: BTreeMap<char, u16>,
}

impl CidMap {
    /// Assign CIDs in Unicode scalar order. CID 0 is reserved for `.notdef`.
    pub fn build(font: &Ttf, chars: impl IntoIterator<Item = char>) -> Result<Self, String> {
        let chars: BTreeSet<char> = chars.into_iter().collect();
        if chars.len() > MAX_CIDS {
            return Err(format!(
                "PDF Type 0: {} caracteres exceden el máximo de {} CIDs por recurso",
                chars.len(),
                MAX_CIDS
            ));
        }
        let mut entries = Vec::with_capacity(chars.len());
        let mut by_char = BTreeMap::new();
        for (index, ch) in chars.into_iter().enumerate() {
            let gid = font.glyph_id(ch).filter(|gid| *gid != 0).ok_or_else(|| {
                format!(
                    "error[D0903]: U+{:04X} no tiene glifo en la fuente/fallback PDF configurados",
                    ch as u32
                )
            })?;
            validate_scalar_for_base(ch)?;
            let cid = u16::try_from(index + 1)
                .map_err(|_| "PDF Type 0: desbordamiento de CID".to_string())?;
            let width_1000_em = ((f64::from(font.advance(gid)) * 1000.0
                / f64::from(font.units_per_em))
            .round()) as u16;
            entries.push(CidEntry {
                cid,
                codepoint: ch as u32,
                gid,
                width_1000_em,
            });
            by_char.insert(ch, cid);
        }
        Ok(Self { entries, by_char })
    }

    pub fn entries(&self) -> &[CidEntry] {
        &self.entries
    }

    pub fn cid(&self, ch: char) -> Option<u16> {
        self.by_char.get(&ch).copied()
    }

    /// Identity-H codes are big-endian 16-bit CIDs.
    pub fn encode(&self, text: &str) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(text.len() * 2);
        for ch in text.chars() {
            let cid = self.cid(ch).ok_or_else(|| {
                format!("PDF Unicode: U+{:04X} no está en el subset CID", ch as u32)
            })?;
            out.extend_from_slice(&cid.to_be_bytes());
        }
        Ok(out)
    }

    /// Stream bytes for `/CIDToGIDMap`; CID 0 maps to GID 0.
    pub fn cid_to_gid_stream(&self) -> Vec<u8> {
        let max_cid = self.entries.last().map_or(0, |entry| entry.cid) as usize;
        let mut stream = vec![0; (max_cid + 1) * 2];
        for entry in &self.entries {
            stream[entry.cid as usize * 2..entry.cid as usize * 2 + 2]
                .copy_from_slice(&entry.gid.to_be_bytes());
        }
        stream
    }

    /// PDF `/W` array using explicit per-CID widths, scaled to 1000 em.
    pub fn widths_array(&self) -> String {
        if self.entries.is_empty() {
            return "[]".to_string();
        }
        let widths = self
            .entries
            .iter()
            .map(|entry| entry.width_1000_em.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        format!("[1 [{}]]", widths)
    }

    /// A `/ToUnicode` CMap mapping two-byte CIDs to exact UTF-16BE scalars.
    pub fn to_unicode_cmap(&self) -> String {
        let mut out = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CIDSystemInfo <</Registry (Adobe) /Ordering (UCS) /Supplement 0>> def\n\
             /CMapName /Durero-Identity-UCS def\n/CMapType 2 def\n\
             1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        for chunk in self.entries.chunks(100) {
            out.push_str(&format!("{} beginbfchar\n", chunk.len()));
            for entry in chunk {
                out.push_str(&format!(
                    "<{:04X}> <{}>\n",
                    entry.cid,
                    utf16be_hex(char::from_u32(entry.codepoint).expect("valid scalar"))
                ));
            }
            out.push_str("endbfchar\n");
        }
        out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        out
    }
}

fn validate_scalar_for_base(ch: char) -> Result<(), String> {
    let cp = ch as u32;
    let combining = matches!(
        cp,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20FF
            | 0xFE20..=0xFE2F
    );
    let complex_script = matches!(
        cp,
        0x0590..=0x08FF
            | 0x0900..=0x0DFF
            | 0x0F00..=0x0FFF
            | 0x1000..=0x109F
            | 0x1780..=0x17FF
            | 0x1A20..=0x1AAF
            | 0xA800..=0xABFF
            | 0x11000..=0x11FFF
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFF
            | 0x1EE00..=0x1EEFF
    );
    let sequence_control = matches!(
        cp,
        0x200C..=0x200F
            | 0xFE00..=0xFE0F
            | 0x1F1E6..=0x1F1FF
            | 0x1F3FB..=0x1F3FF
            | 0xE0100..=0xE01EF
    );
    if combining || complex_script || sequence_control {
        return Err(format!(
            "error[D0902]: U+{cp:04X} requiere shaping/posicionamiento Unicode no disponible en esta versión; se difiere a Sprint 18"
        ));
    }
    Ok(())
}

fn utf16be_hex(ch: char) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut units = [0u16; 2];
    let mut out = String::with_capacity(8);
    for unit in ch.encode_utf16(&mut units).iter() {
        for shift in [12, 8, 4, 0] {
            out.push(HEX[((unit >> shift) & 0xF) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn fixture_font() -> Option<Ttf> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-assets/fonts/LiberationSans-Regular.ttf");
        Ttf::open(&path).ok()
    }

    #[test]
    fn fallback_chain_selects_first_face_with_coverage_and_keeps_runs_stable() {
        let primary = Path::new("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf");
        let fallback = Path::new("/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf");
        if !primary.exists() || !fallback.exists() {
            eprintln!("skip: system Latin/CJK fallback fonts missing");
            return;
        }
        let fonts = [Ttf::open(primary).unwrap(), Ttf::open(fallback).unwrap()];
        let chain = FontChain::new(&fonts).unwrap();
        assert_eq!(chain.resolve('á').unwrap().font_index, 0);
        assert_eq!(chain.resolve('中').unwrap().font_index, 1);
        let runs = chain.runs("Latin 中 Latin").unwrap();
        assert_eq!(runs.len(), 3);
        assert_eq!(
            runs[0],
            FontRun {
                font_index: 0,
                text: "Latin ".into()
            }
        );
        assert_eq!(
            runs[1],
            FontRun {
                font_index: 1,
                text: "中".into()
            }
        );
        assert_eq!(
            runs[2],
            FontRun {
                font_index: 0,
                text: " Latin".into()
            }
        );
    }

    #[test]
    fn cid_mapping_is_order_independent_and_roundtrips_supplementary_unicode() {
        let Some(font) = fixture_font() else {
            eprintln!("skip: Unicode fixture font missing");
            return;
        };
        let chars = ['A', 'é', 'Ω', 'Ж', '中', '😀'];
        // The fixture intentionally does not guarantee coverage of every
        // script; exercise supplementary mapping only when its cmap has it.
        let covered: Vec<char> = chars
            .into_iter()
            .filter(|ch| font.glyph_id(*ch).is_some_and(|gid| gid != 0))
            .collect();
        let a = CidMap::build(&font, covered.iter().copied()).unwrap();
        let b = CidMap::build(&font, covered.iter().rev().copied()).unwrap();
        assert_eq!(a, b);
        for ch in covered {
            let cid = a.cid(ch).unwrap();
            assert_eq!(a.encode(&ch.to_string()).unwrap(), cid.to_be_bytes());
            assert!(a
                .to_unicode_cmap()
                .contains(&format!("<{cid:04X}> <{}>", utf16be_hex(ch))));
        }
        let map = a.cid_to_gid_stream();
        for entry in a.entries() {
            let offset = usize::from(entry.cid) * 2;
            assert_eq!(&map[offset..offset + 2], &entry.gid.to_be_bytes());
        }
        assert!(a.widths_array().starts_with("[1 ["));
    }

    #[test]
    fn supplementary_scalars_use_a_valid_utf16_surrogate_pair() {
        assert_eq!(utf16be_hex('😀'), "D83DDE00");
        assert_eq!(utf16be_hex('𐐷'), "D801DC37");
    }

    #[test]
    fn rejects_scripts_and_mark_sequences_outside_base_shaping() {
        assert!(validate_scalar_for_base('א').unwrap_err().contains("D0902"));
        assert!(validate_scalar_for_base('َ').unwrap_err().contains("D0902"));
        assert!(validate_scalar_for_base('́').unwrap_err().contains("D0902"));
        assert!(validate_scalar_for_base('Ω').is_ok());
        assert!(validate_scalar_for_base('中').is_ok());
    }

    #[test]
    fn missing_glyph_is_an_error_not_a_replacement() {
        let Some(font) = fixture_font() else {
            return;
        };
        let absent = char::from_u32(0x10FFFF).unwrap();
        if font.glyph_id(absent).is_none_or(|gid| gid == 0) {
            let error = CidMap::build(&font, [absent]).unwrap_err();
            assert!(error.contains("U+10FFFF"));
            assert!(error.contains("D0903"));
        }
    }
}
