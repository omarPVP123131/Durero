//! `durero-pdf::fonts` — las fuentes base del PDF y sus tablas de anchos.
//!
//! Las 14 fuentes base (Helvetica, Times, Symbol, …) no se incrustan: el
//! lector las trae. Aquí viven sus anchos AFM (para envolver líneas con
//! exactitud), la codificación WinAnsi (tildes del español) y la tabla de la
//! fuente Symbol para la matemática.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Helv,
    HelvBold,
    HelvItalic,
    HelvBoldItalic,
    Times,
    TimesBold,
    TimesItalic,
    TimesBoldItalic,
    Symbol,
}

impl Font {
    /// Nombre del recurso en la página (`/F1`…).
    pub fn res(&self) -> &'static str {
        match self {
            Font::Helv => "/F1",
            Font::HelvBold => "/F2",
            Font::HelvItalic => "/F3",
            Font::HelvBoldItalic => "/F4",
            Font::Times => "/F5",
            Font::TimesBold => "/F6",
            Font::TimesItalic => "/F7",
            Font::TimesBoldItalic => "/F8",
            Font::Symbol => "/F9",
        }
    }
    /// Nombre BaseFont.
    pub fn base(&self) -> &'static str {
        match self {
            Font::Helv => "Helvetica",
            Font::HelvBold => "Helvetica-Bold",
            Font::HelvItalic => "Helvetica-Oblique",
            Font::HelvBoldItalic => "Helvetica-BoldOblique",
            Font::Times => "Times-Roman",
            Font::TimesBold => "Times-Bold",
            Font::TimesItalic => "Times-Italic",
            Font::TimesBoldItalic => "Times-BoldItalic",
            Font::Symbol => "Symbol",
        }
    }
    pub fn is_bold(&self) -> bool {
        matches!(self, Font::HelvBold | Font::HelvBoldItalic | Font::TimesBold | Font::TimesBoldItalic)
    }
    pub fn family_bold(&self) -> Font {
        match self {
            Font::Helv | Font::HelvItalic | Font::HelvBold | Font::HelvBoldItalic => Font::HelvBold,
            _ => Font::TimesBold,
        }
    }
    pub fn family_regular(&self) -> Font {
        match self {
            Font::Helv | Font::HelvBold | Font::HelvItalic | Font::HelvBoldItalic => Font::Helv,
            _ => Font::Times,
        }
    }
    pub fn family_italic(&self) -> Font {
        match self {
            Font::Helv | Font::HelvBold | Font::HelvItalic | Font::HelvBoldItalic => Font::HelvItalic,
            _ => Font::TimesItalic,
        }
    }
}

/// Anchos AFM de Helvetica (ASCII 32..126), unidades por 1000.
#[rustfmt::skip]
const W_HELV: [u16; 95] = [
    278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278,
    556,556,556,556,556,556,556,556,556,556,278,278,584,584,584,556,
    1015,667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,278,278,278,469,556,
    333,556,556,500,556,556,278,556,556,222,222,500,222,833,556,556,
    556,556,333,500,278,556,500,722,500,500,500,334,260,334,584,
];

/// Anchos AFM de Times-Roman (ASCII 32..126), unidades por 1000.
#[rustfmt::skip]
const W_TIMES: [u16; 95] = [
    250,333,408,500,500,833,778,180,333,333,500,564,250,333,250,278,
    500,500,500,500,500,500,500,500,500,500,278,278,564,564,564,444,
    921,722,667,667,722,611,556,722,722,333,389,722,611,889,722,722,
    556,722,667,556,611,722,722,944,722,722,611,333,278,333,469,500,
    333,444,500,444,500,444,333,500,500,278,278,500,278,778,500,500,
    500,500,333,389,278,500,500,722,500,500,444,480,200,480,541,
];

/// Anchos AFM de Times-Bold (ASCII 32..126), unidades por 1000.
#[rustfmt::skip]
const W_TIMES_BOLD: [u16; 95] = [
    250,333,555,500,500,1000,833,278,333,333,500,570,250,333,250,278,
    500,500,500,500,500,500,500,500,500,500,333,333,570,570,570,500,
    930,722,667,722,722,667,611,778,778,389,500,778,667,944,722,778,
    611,778,722,556,667,722,722,1000,722,722,667,333,278,333,581,500,
    333,500,556,444,556,444,333,500,556,278,333,556,278,833,556,500,
    556,556,444,389,333,556,500,722,500,500,444,394,220,394,520,
];

fn accent_base(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'O',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ç' => 'c',
        'Ç' => 'C',
        '¿' => '?',
        '¡' => '!',
        '«' | '»' => '"',
        '“' | '”' => '"',
        '‘' | '’' => '\'',
        '—' | '–' => '-',
        '…' => '.',
        '·' => '.',
        '°' => 'o',
        '²' => '2',
        '³' => '3',
        '×' => 'x',
        '±' => '+',
        '√' => 'v',
        '∑' | 'Σ' => 'S',
        _ => '?',
    }
}

/// Ancho de un carácter en una fuente y tamaño, en puntos.
pub fn char_w(c: char, font: Font) -> f64 {
    if font == Font::Symbol {
        // el llamador debe usar symbol_byte; estimación razonable
        return 600.0;
    }
    // anchos que no salen de la tabla: raya y semirraya (em/en dash)
    match c {
        '—' => {
            let w = 1000.0;
            return match font {
                Font::HelvBold | Font::HelvBoldItalic => w * 1.07,
                _ => w,
            };
        }
        '–' => {
            let w = 500.0;
            return match font {
                Font::HelvBold | Font::HelvBoldItalic => w * 1.07,
                _ => w,
            };
        }
        _ => {}
    }
    let table = match font {
        Font::Helv | Font::HelvBold | Font::HelvItalic | Font::HelvBoldItalic => &W_HELV,
        Font::Times | Font::TimesItalic => &W_TIMES,
        Font::TimesBold | Font::TimesBoldItalic => &W_TIMES_BOLD,
        Font::Symbol => &W_HELV,
    };
    let base = if (c as u32) >= 32 && (c as u32) <= 126 {
        table[(c as usize) - 32] as f64
    } else {
        let b = accent_base(c) as usize;
        if b >= 32 && b <= 126 { table[b - 32] as f64 } else { 500.0 }
    };
    match font {
        Font::HelvBold | Font::HelvBoldItalic => base * 1.07,
        Font::TimesBold | Font::TimesBoldItalic => base * 1.02,
        _ => base,
    }
}

/// Ancho de una cadena en una fuente y tamaño, en puntos.
pub fn text_w(s: &str, size: f64, font: Font) -> f64 {
    s.chars().map(|c| char_w(c, font)).sum::<f64>() * size / 1000.0
}

/// WinAnsi (Latin-1 + signos tipográficos). Carácter no mapeable → '?'.
pub fn winansi(c: char) -> u8 {
    let cp = c as u32;
    if cp == 0x0A { return b' '; }
    if cp < 0x80 { return cp as u8; }
    if (0xA0..=0xFF).contains(&cp) { return cp as u8; }
    match c {
        '€' => 0x80, '‚' => 0x82, 'ƒ' => 0x83, '„' => 0x84, '…' => 0x85,
        '†' => 0x86, '‡' => 0x87, 'ˆ' => 0x88, '‰' => 0x89, 'Š' => 0x8A,
        '‹' => 0x8B, 'Œ' => 0x8C, 'Ž' => 0x8E, '‘' => 0x91, '’' => 0x92,
        '“' => 0x93, '”' => 0x94, '•' => 0x95, '–' => 0x96, '—' => 0x97,
        '˜' => 0x98, '™' => 0x99, 'š' => 0x9A, '›' => 0x9B, 'œ' => 0x9C,
        'ž' => 0x9E, 'Ÿ' => 0x9F,
        _ => b'?',
    }
}

/// Bytes de la fuente Symbol (Adobe) para caracteres matemáticos.
pub fn symbol_byte(c: char) -> u8 {
    match c {
        'α' => 0x61, 'β' => 0x62, 'γ' => 0x67, 'δ' => 0x64, 'ε' => 0x65,
        'ζ' => 0x7A, 'η' => 0x68, 'θ' => 0x71, 'ι' => 0x69, 'κ' => 0x6B,
        'λ' => 0x6C, 'μ' => 0x6D, 'ν' => 0x6E, 'ξ' => 0x78, 'ο' => 0x6F,
        'π' => 0x70, 'ρ' => 0x72, 'σ' => 0x73, 'ς' => 0x56, 'τ' => 0x74,
        'υ' => 0x75, 'φ' => 0x66, 'χ' => 0x63, 'ψ' => 0x79, 'ω' => 0x77,
        'Γ' => 0x47, 'Δ' => 0x44, 'Θ' => 0x51, 'Λ' => 0x4C, 'Ξ' => 0x58,
        'Π' => 0x50, 'Σ' => 0x53, 'Υ' => 0x55, 'Φ' => 0x46, 'Ψ' => 0x59,
        'Ω' => 0x57,
        '√' => 0xD6, '≤' => 0xA3, '≥' => 0xB3, '≠' => 0xB9, '→' => 0xAE,
        '∞' => 0xA5, '∂' => 0xB6, '⋅' => 0xD7, '×' => 0xB4, '±' => 0xB1,
        _ => 0x3F,
    }
}

/// Bytes WinAnsi de una cadena, con la sustitución honesta de glifos que
/// WinAnsi no cubre (`→` → `->`, etc.).
pub fn winansi_bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '→' => out.extend_from_slice(b"->"),
            '←' => out.extend_from_slice(b"<-"),
            '⇒' => out.extend_from_slice(b"=>"),
            '≈' => out.extend_from_slice(b"~="),
            '≤' => out.extend_from_slice(b"<="),
            '≥' => out.extend_from_slice(b">="),
            '≠' => out.extend_from_slice(b"!="),
            '√' => out.push(b'v'),
            'Σ' => out.push(b'S'),
            '∞' => out.extend_from_slice(b"inf"),
            _ => out.push(winansi(c)),
        }
    }
    out
}

/// Escapa los bytes para una cadena literal PDF `(…)`.
pub fn pdf_escape(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 8);
    for &b in bytes {
        match b {
            b'(' => out.extend_from_slice(b"\\("),
            b')' => out.extend_from_slice(b"\\)"),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x20..=0x7E => out.push(b),
            _ => out.extend_from_slice(format!("\\{:03o}", b).as_bytes()),
        }
    }
    out
}
