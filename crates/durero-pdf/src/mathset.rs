//! `durero-pdf::mathset` — maquetación de fórmulas con las primas base del PDF.
//!
//! Sin fuentes matemáticas: letras en Helvetica-Oblique (F4), números y
//! operadores en Helvetica (F1), griegas por transliteración latina en
//! itálica, y exponentes/subíndices como primas del 66 %. Las fracciones se
//! dibujan con una raya fina apilada entre numerador y denominador, y las
//! raíces con el glifo `√`.
//!
//! Unicode solo cuando WinAnsi lo cubre: `·` (0xB7), `±` (0xB1), `×` (0xD7).
//! Para `<=`, `>=`, `!=` y `->` se usan sus formas ASCII: la fuente base no
//! tiene los glifos y preferimos un texto honesto a un glifo inventado.

use durero_doc::math::MathNode;
use std::collections::BTreeMap;

use crate::text_w;

pub const F_REG: &str = "/F1";
pub const F_ITAL: &str = "/F4";
/// Fuente Symbol (Adobe) para griegas, Σ Π ∫ √ ≤ ≥ ≠ → ∞ ∂ ⋅.
pub const F_SYM: &str = "/F5";

/// Un glifo colocado (x desde el inicio de la fórmula, y desde la línea base).
#[derive(Clone)]
pub struct Glyph {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub size: f64,
    pub font: &'static str,
}

/// Una raya fina horizontal (las fracciones).
#[derive(Clone)]
pub struct Bar {
    pub x: f64,
    pub y: f64,
    pub w: f64,
}

pub struct MathBox {
    pub glyphs: Vec<Glyph>,
    pub bars: Vec<Bar>,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
}

fn greek_glyph(c: char) -> Option<(&'static str, bool)> {
    Some(match c {
        'α' => ("a", false), 'β' => ("b", false), 'γ' => ("g", false),
        'δ' => ("d", false), 'ε' => ("e", false), 'ζ' => ("z", false),
        'η' => ("h", false), 'θ' => ("q", false), 'ι' => ("i", false),
        'κ' => ("k", false), 'λ' => ("l", false), 'μ' => ("m", false),
        'ν' => ("n", false), 'ξ' => ("x", false), 'ο' => ("o", false),
        'π' => ("p", false), 'ρ' => ("r", false), 'σ' => ("s", false),
        'ς' => ("V", false), 'τ' => ("t", false), 'υ' => ("u", false),
        'φ' => ("f", false), 'χ' => ("c", false), 'ψ' => ("y", false),
        'ω' => ("w", false),
        'Γ' => ("G", true), 'Δ' => ("D", true), 'Θ' => ("Q", true),
        'Λ' => ("L", true), 'Ξ' => ("X", true), 'Π' => ("P", true),
        'Σ' => ("S", true), 'Υ' => ("U", true), 'Φ' => ("F", true),
        'Ψ' => ("Y", true), 'Ω' => ("W", true),
        _ => return None,
    })
}

const BASE: f64 = 11.0;

/// Compone un nodo en una caja con la línea base en y = 0.
pub fn layout(node: &MathNode, values: &BTreeMap<String, String>, size: f64) -> MathBox {
    match node {
        MathNode::Row(items) => {
            let mut glyphs = Vec::new();
            let mut bars = Vec::new();
            let mut x = 0.0f64;
            let mut height = size * 0.70;
            let mut depth = size * 0.22;
            for n in items {
                let b = layout(n, values, size);
                glyphs.extend(b.glyphs.into_iter().map(|g| Glyph { x: g.x + x, ..g }));
                bars.extend(b.bars.into_iter().map(|r| Bar { x: r.x + x, ..r }));
                x += b.width;
                height = height.max(b.height);
                depth = depth.max(b.depth);
            }
            MathBox { glyphs, bars, width: x, height, depth }
        }
        MathNode::Ident(s) => {
            let mut glyphs = Vec::new();
            let mut x = 0.0f64;
            for c in s.chars() {
                let (g, font, w) = if greek_glyph(c).is_some() {
                    (c.to_string(), F_SYM, text_w("x", size, false) * 1.08)
                } else if c.is_uppercase() {
                    (c.to_string(), F_REG, text_w(&c.to_string(), size, false) * 1.04)
                } else {
                    (c.to_string(), F_ITAL, text_w(&c.to_string(), size, false) * 1.04)
                };
                glyphs.push(Glyph { x, y: 0.0, text: g, size, font });
                x += w;
            }
            MathBox { glyphs, bars: Vec::new(), width: x, height: size * 0.72, depth: size * 0.20 }
        }
        MathNode::Number(s) | MathNode::Op(s) => {
            let pad = if s == "+" || s == "=" || s.len() == 2 { 1.5 } else { 0.0 };
            let glyphs = vec![Glyph { x: 0.0, y: 0.0, text: s.clone(), size, font: F_REG }];
            MathBox {
                glyphs,
                bars: Vec::new(),
                width: text_w(s, size, false) + pad,
                height: size * 0.70,
                depth: size * 0.20,
            }
        }
        MathNode::Text(s) => MathBox {
            glyphs: vec![Glyph { x: 0.0, y: 0.0, text: s.clone(), size, font: F_REG }],
            bars: Vec::new(),
            width: text_w(s, size, false),
            height: size * 0.72,
            depth: size * 0.20,
        },
        MathNode::Greek(s) => {
            let ch = s.chars().next().unwrap_or('α');
            let glyphs = vec![Glyph { x: 0.0, y: 0.0, text: ch.to_string(), size, font: F_SYM }];
            MathBox {
                glyphs,
                bars: Vec::new(),
                width: text_w("x", size, false) * 1.08,
                height: size * 0.72,
                depth: size * 0.20,
            }
        }
        MathNode::Symbol(s) => {
            let ch = s.chars().next().unwrap_or('·');
            let (g, font): (String, &'static str) = match ch {
                '×' => ("×".to_string(), F_REG),
                '±' => ("±".to_string(), F_REG),
                // ⋅ ≤ ≥ ≠ → ∞ ∂ van en Symbol
                _ => (s.clone(), F_SYM),
            };
            let w = if font == F_SYM { text_w("x", size, false) * 1.10 } else { text_w(&g, size, false) };
            let glyphs = vec![Glyph { x: 1.5, y: 0.0, text: g, size, font }];
            MathBox {
                glyphs,
                bars: Vec::new(),
                width: w + 3.0,
                height: size * 0.66,
                depth: size * 0.18,
            }
        }
        MathNode::Space(em) => MathBox {
            glyphs: Vec::new(),
            bars: Vec::new(),
            width: (em * size).max(0.0),
            height: 0.0,
            depth: 0.0,
        },
        MathNode::Interp { name } => {
            let raw = values.get(name).cloned().unwrap_or_else(|| "?".to_string());
            let glyphs = vec![Glyph { x: 0.0, y: 0.0, text: raw.clone(), size, font: F_REG }];
            MathBox {
                glyphs,
                bars: Vec::new(),
                width: text_w(&raw, size, false),
                height: size * 0.70,
                depth: size * 0.20,
            }
        }
        MathNode::Frac(a, b) => {
            let fs = size * 0.85;
            let na = layout(a, values, fs);
            let nb = layout(b, values, fs);
            let axis = size * 0.27;
            let gap = size * 0.18;
            let w = na.width.max(nb.width).max(size * 0.7) + 2.0;
            let mut glyphs = Vec::new();
            let mut bars = Vec::new();
            let ya = axis + gap + na.depth;
            for g in &na.glyphs {
                glyphs.push(Glyph { x: g.x + (w - na.width) / 2.0, y: g.y + ya, ..g.clone() });
            }
            bars.extend(na.bars.iter().map(|r| Bar { x: r.x + (w - na.width) / 2.0, y: r.y + ya, w: r.w }));
            let yb = axis - gap - nb.height;
            for g in &nb.glyphs {
                glyphs.push(Glyph { x: g.x + (w - nb.width) / 2.0, y: g.y + yb, ..g.clone() });
            }
            bars.extend(nb.bars.iter().map(|r| Bar { x: r.x + (w - nb.width) / 2.0, y: r.y + yb, w: r.w }));
            bars.push(Bar { x: 0.0, y: axis, w });
            let height = ya + na.height;
            let depth = (-yb + nb.depth).max(size * 0.35);
            MathBox { glyphs, bars, width: w, height, depth }
        }
        MathNode::Sqrt(x) => {
            let inner = layout(x, values, size);
            let pad = size * 0.85;
            let mut glyphs = vec![Glyph { x: 0.0, y: 0.0, text: "√".to_string(), size: size * 1.02, font: F_SYM }];
            glyphs.extend(inner.glyphs.iter().map(|g| Glyph { x: g.x + pad, ..g.clone() }));
            let bars = inner.bars.iter().map(|r| Bar { x: r.x + pad, ..r.clone() }).collect();
            MathBox {
                glyphs,
                bars,
                width: inner.width + pad,
                height: (inner.height + size * 0.14).max(size * 0.8),
                depth: inner.depth,
            }
        }
        MathNode::Script { base, sup, sub } => {
            let b = layout(base, values, size);
            let ssize = size * 0.66;
            let mut glyphs = b.glyphs;
            let mut bars = b.bars;
            let mut w = b.width;
            let mut height = b.height;
            let mut depth = b.depth;
            if let Some(s) = sup {
                let sb = layout(s, values, ssize);
                let dy = size * 0.42;
                glyphs.extend(sb.glyphs.into_iter().map(|g| Glyph { x: g.x + w - 0.5, y: g.y + dy, ..g }));
                bars.extend(sb.bars.into_iter().map(|r| Bar { x: r.x + w - 0.5, y: r.y + dy, ..r }));
                w += sb.width + 0.5;
                height = height.max(dy + sb.height);
            }
            if let Some(s) = sub {
                let sb = layout(s, values, ssize);
                let dy = -(size * 0.20 + sb.height);
                glyphs.extend(sb.glyphs.into_iter().map(|g| Glyph { x: g.x + w - 0.5, y: g.y + dy, ..g }));
                bars.extend(sb.bars.into_iter().map(|r| Bar { x: r.x + w - 0.5, y: r.y + dy, ..r }));
                w += sb.width + 0.5;
                depth = depth.max(-dy + sb.depth);
            }
            MathBox { glyphs, bars, width: w, height, depth }
        }
        MathNode::BigOp { kind, sup, sub } => {
            let g = match kind.as_str() {
                "sum" => "Σ",
                "prod" => "Π",
                _ => "∫",
            };
            let op_size = size * 1.45;
            let w_op = text_w("S", op_size, false) * 1.1;
            let mut glyphs = vec![Glyph {
                x: 0.0,
                y: 0.0,
                text: g.to_string(),
                size: op_size,
                font: F_SYM,
            }];
            let mut bars = Vec::new();
            let mut w = w_op;
            let mut height = op_size * 0.80;
            let mut depth = op_size * 0.26;
            let ssize = size * 0.62;
            if let Some(s) = sup {
                let sb = layout(s, values, ssize);
                let dy = op_size * 0.56;
                glyphs.extend(sb.glyphs.into_iter().map(|gl| Glyph { x: gl.x + w, y: gl.y + dy, ..gl }));
                bars.extend(sb.bars.into_iter().map(|r| Bar { x: r.x + w, y: r.y + dy, ..r }));
                w += sb.width;
                height = height.max(dy + sb.height);
            }
            if let Some(s) = sub {
                let sb = layout(s, values, ssize);
                let dy = -(op_size * 0.22 + sb.height);
                glyphs.extend(sb.glyphs.into_iter().map(|gl| Glyph { x: gl.x, y: gl.y + dy, ..gl }));
                bars.extend(sb.bars.into_iter().map(|r| Bar { x: r.x, y: r.y + dy, ..r }));
                depth = depth.max(-dy + sb.depth);
            }
            MathBox { glyphs, bars, width: w.max(w_op), height, depth }
        }
    }
}

/// Ancho de un nodo (para componer `$…$` dentro de un párrafo).
pub fn inline_width(node: &MathNode, values: &BTreeMap<String, String>, size: f64) -> f64 {
    layout(node, values, size).width
}

/// Linearización para texto alternativo y depuración.
pub fn plain(node: &MathNode, values: &BTreeMap<String, String>) -> String {
    durero_doc::math::to_plain(node, values)
}

/// Tamaño base de una fórmula en bloque.
pub fn display_size() -> f64 {
    BASE + 1.0
}
