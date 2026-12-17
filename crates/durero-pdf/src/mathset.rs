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

use crate::fonts::{self, Font};

/// Las tres voces de una fórmula: recta (números y operadores), itálica
/// (letras) y Symbol (griegas, Σ Π ∫ √ ≤ ≥ ≠ → ∞ ∂ ⋅). Las plantillas
/// serif cambian la voz recta e itálica a Times; Symbol es siempre la misma.
#[derive(Clone, Copy)]
pub struct MathFonts {
    pub reg: Font,
    pub ital: Font,
    pub sym: Font,
}

impl MathFonts {
    pub fn sans() -> MathFonts {
        MathFonts {
            reg: Font::Helv,
            ital: Font::HelvItalic,
            sym: Font::Symbol,
        }
    }
    pub fn serif() -> MathFonts {
        MathFonts {
            reg: Font::Times,
            ital: Font::TimesItalic,
            sym: Font::Symbol,
        }
    }
    pub fn from_regular(reg: Font) -> MathFonts {
        MathFonts {
            reg,
            ital: reg.family_italic(),
            sym: Font::Symbol,
        }
    }
}

/// Un glifo colocado (x desde el inicio de la fórmula, y desde la línea base).
#[derive(Clone)]
pub struct Glyph {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub size: f64,
    pub font: Font,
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
        'α' => ("a", false),
        'β' => ("b", false),
        'γ' => ("g", false),
        'δ' => ("d", false),
        'ε' => ("e", false),
        'ζ' => ("z", false),
        'η' => ("h", false),
        'θ' => ("q", false),
        'ι' => ("i", false),
        'κ' => ("k", false),
        'λ' => ("l", false),
        'μ' => ("m", false),
        'ν' => ("n", false),
        'ξ' => ("x", false),
        'ο' => ("o", false),
        'π' => ("p", false),
        'ρ' => ("r", false),
        'σ' => ("s", false),
        'ς' => ("V", false),
        'τ' => ("t", false),
        'υ' => ("u", false),
        'φ' => ("f", false),
        'χ' => ("c", false),
        'ψ' => ("y", false),
        'ω' => ("w", false),
        'Γ' => ("G", true),
        'Δ' => ("D", true),
        'Θ' => ("Q", true),
        'Λ' => ("L", true),
        'Ξ' => ("X", true),
        'Π' => ("P", true),
        'Σ' => ("S", true),
        'Υ' => ("U", true),
        'Φ' => ("F", true),
        'Ψ' => ("Y", true),
        'Ω' => ("W", true),
        _ => return None,
    })
}

const BASE: f64 = 11.0;

/// Compone un nodo en una caja con la línea base en y = 0.
pub fn layout(
    node: &MathNode,
    values: &BTreeMap<String, String>,
    size: f64,
    mf: &MathFonts,
) -> MathBox {
    let lay = |n: &MathNode, s: f64| layout(n, values, s, mf);
    match node {
        MathNode::Row(items) => {
            let mut glyphs = Vec::new();
            let mut bars = Vec::new();
            let mut x = 0.0f64;
            let mut height = size * 0.70;
            let mut depth = size * 0.22;
            for n in items {
                let b = lay(n, size);
                glyphs.extend(b.glyphs.into_iter().map(|g| Glyph { x: g.x + x, ..g }));
                bars.extend(b.bars.into_iter().map(|r| Bar { x: r.x + x, ..r }));
                x += b.width;
                height = height.max(b.height);
                depth = depth.max(b.depth);
            }
            MathBox {
                glyphs,
                bars,
                width: x,
                height,
                depth,
            }
        }
        MathNode::Delimited { left, right, body } => {
            let inner = lay(body, size);
            let total = inner.height + inner.depth;
            let dsize = (total * 1.28).max(size * 1.25);
            let lw = if left == "." {
                0.0
            } else {
                fonts::text_w(left, dsize, mf.reg) * 0.8
            };
            let rw = if right == "." {
                0.0
            } else {
                fonts::text_w(right, dsize, mf.reg) * 0.8
            };
            let mut glyphs = Vec::new();
            let mut bars = inner
                .bars
                .into_iter()
                .map(|b| Bar { x: b.x + lw, ..b })
                .collect::<Vec<_>>();
            if left != "." {
                glyphs.push(Glyph {
                    x: 0.0,
                    y: 0.0,
                    text: left.clone(),
                    size: dsize,
                    font: mf.reg,
                });
            }
            glyphs.extend(inner.glyphs.into_iter().map(|g| Glyph { x: g.x + lw, ..g }));
            if right != "." {
                glyphs.push(Glyph {
                    x: lw + inner.width,
                    y: 0.0,
                    text: right.clone(),
                    size: dsize,
                    font: mf.reg,
                });
            }
            let _ = &mut bars;
            MathBox {
                glyphs,
                bars,
                width: lw + inner.width + rw,
                height: total / 2.0,
                depth: total / 2.0,
            }
        }
        MathNode::Grid { env, rows } => {
            let boxes: Vec<Vec<MathBox>> = rows
                .iter()
                .map(|row| row.iter().map(|n| lay(n, size)).collect())
                .collect();
            let ncols = boxes[0].len();
            let mut widths = vec![0.0f64; ncols];
            let mut row_heights = Vec::new();
            for row in &boxes {
                let mut rh = size * 0.8;
                for (i, cell) in row.iter().enumerate() {
                    widths[i] = widths[i].max(cell.width);
                    rh = rh.max(cell.height + cell.depth);
                }
                row_heights.push(rh);
            }
            let row_gap = size * 0.42;
            let col_gap = size * 0.72;
            let total_h: f64 =
                row_heights.iter().sum::<f64>() + row_gap * rows.len().saturating_sub(1) as f64;
            let matrix = env == "bmatrix" || env == "pmatrix";
            let delim_w = if matrix { size * 0.62 } else { 0.0 };
            let left_pad = if matrix { delim_w + size * 0.25 } else { 0.0 };
            let mut xstarts = Vec::new();
            let mut x = left_pad;
            for w in &widths {
                xstarts.push(x);
                x += *w + col_gap;
            }
            let content_w = if ncols == 0 {
                0.0
            } else {
                widths.iter().sum::<f64>() + col_gap * ncols.saturating_sub(1) as f64
            };
            let mut glyphs = Vec::new();
            let mut bars = Vec::new();
            let mut top = total_h / 2.0;
            for (ri, row) in boxes.iter().enumerate() {
                let rh = row_heights[ri];
                let baseline = top - rh / 2.0;
                for (ci, cell) in row.iter().enumerate() {
                    let dx = if env == "aligned" && ci == 0 {
                        widths[ci] - cell.width
                    } else {
                        (widths[ci] - cell.width) / 2.0
                    };
                    for g in &cell.glyphs {
                        glyphs.push(Glyph {
                            x: g.x + xstarts[ci] + dx,
                            y: g.y + baseline,
                            ..g.clone()
                        });
                    }
                    for b in &cell.bars {
                        bars.push(Bar {
                            x: b.x + xstarts[ci] + dx,
                            y: b.y + baseline,
                            w: b.w,
                        });
                    }
                }
                top -= rh + row_gap;
            }
            let width = left_pad + content_w + if matrix { delim_w + size * 0.25 } else { 0.0 };
            if matrix {
                let dsize = (total_h * 1.18).max(size * 1.5);
                let (l, r) = if env == "bmatrix" {
                    ("[", "]")
                } else {
                    ("(", ")")
                };
                glyphs.push(Glyph {
                    x: 0.0,
                    y: 0.0,
                    text: l.into(),
                    size: dsize,
                    font: mf.reg,
                });
                glyphs.push(Glyph {
                    x: width - delim_w,
                    y: 0.0,
                    text: r.into(),
                    size: dsize,
                    font: mf.reg,
                });
            }
            MathBox {
                glyphs,
                bars,
                width,
                height: total_h / 2.0,
                depth: total_h / 2.0,
            }
        }
        MathNode::Ident(s) => {
            let mut glyphs = Vec::new();
            let mut x = 0.0f64;
            for c in s.chars() {
                let (g, font, w) = if greek_glyph(c).is_some() {
                    (
                        c.to_string(),
                        mf.sym,
                        fonts::text_w("x", size, mf.reg) * 1.08,
                    )
                } else if c.is_uppercase() {
                    (
                        c.to_string(),
                        mf.reg,
                        fonts::text_w(&c.to_string(), size, mf.reg) * 1.04,
                    )
                } else {
                    (
                        c.to_string(),
                        mf.ital,
                        fonts::text_w(&c.to_string(), size, mf.reg) * 1.04,
                    )
                };
                glyphs.push(Glyph {
                    x,
                    y: 0.0,
                    text: g,
                    size,
                    font,
                });
                x += w;
            }
            MathBox {
                glyphs,
                bars: Vec::new(),
                width: x,
                height: size * 0.72,
                depth: size * 0.20,
            }
        }
        MathNode::Number(s) | MathNode::Op(s) => {
            let pad = if s == "+" || s == "=" || s.len() == 2 {
                1.5
            } else {
                0.0
            };
            let glyphs = vec![Glyph {
                x: 0.0,
                y: 0.0,
                text: s.clone(),
                size,
                font: mf.reg,
            }];
            MathBox {
                glyphs,
                bars: Vec::new(),
                width: fonts::text_w(s, size, mf.reg) + pad,
                height: size * 0.70,
                depth: size * 0.20,
            }
        }
        MathNode::Text(s) => MathBox {
            glyphs: vec![Glyph {
                x: 0.0,
                y: 0.0,
                text: s.clone(),
                size,
                font: mf.reg,
            }],
            bars: Vec::new(),
            width: fonts::text_w(s, size, mf.reg),
            height: size * 0.72,
            depth: size * 0.20,
        },
        MathNode::Greek(s) => {
            let ch = s.chars().next().unwrap_or('α');
            let glyphs = vec![Glyph {
                x: 0.0,
                y: 0.0,
                text: ch.to_string(),
                size,
                font: mf.sym,
            }];
            MathBox {
                glyphs,
                bars: Vec::new(),
                width: fonts::text_w("x", size, mf.reg) * 1.08,
                height: size * 0.72,
                depth: size * 0.20,
            }
        }
        MathNode::Symbol(s) => {
            let ch = s.chars().next().unwrap_or('·');
            let (g, font): (String, Font) = match ch {
                '×' => ("×".to_string(), mf.reg),
                '±' => ("±".to_string(), mf.reg),
                // ⋅ ≤ ≥ ≠ → ∞ ∂ van en Symbol
                _ => (s.clone(), mf.sym),
            };
            let w = if font == mf.sym {
                fonts::text_w("x", size, mf.reg) * 1.10
            } else {
                fonts::text_w(&g, size, mf.reg)
            };
            let glyphs = vec![Glyph {
                x: 1.5,
                y: 0.0,
                text: g,
                size,
                font,
            }];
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
            let glyphs = vec![Glyph {
                x: 0.0,
                y: 0.0,
                text: raw.clone(),
                size,
                font: mf.reg,
            }];
            MathBox {
                glyphs,
                bars: Vec::new(),
                width: fonts::text_w(&raw, size, mf.reg),
                height: size * 0.70,
                depth: size * 0.20,
            }
        }
        MathNode::Frac(a, b) => {
            let fs = size * 0.85;
            let na = lay(a, fs);
            let nb = lay(b, fs);
            let axis = size * 0.27;
            let gap = size * 0.18;
            let w = na.width.max(nb.width).max(size * 0.7) + 2.0;
            let mut glyphs = Vec::new();
            let mut bars = Vec::new();
            let ya = axis + gap + na.depth;
            for g in &na.glyphs {
                glyphs.push(Glyph {
                    x: g.x + (w - na.width) / 2.0,
                    y: g.y + ya,
                    ..g.clone()
                });
            }
            bars.extend(na.bars.iter().map(|r| Bar {
                x: r.x + (w - na.width) / 2.0,
                y: r.y + ya,
                w: r.w,
            }));
            let yb = axis - gap - nb.height;
            for g in &nb.glyphs {
                glyphs.push(Glyph {
                    x: g.x + (w - nb.width) / 2.0,
                    y: g.y + yb,
                    ..g.clone()
                });
            }
            bars.extend(nb.bars.iter().map(|r| Bar {
                x: r.x + (w - nb.width) / 2.0,
                y: r.y + yb,
                w: r.w,
            }));
            bars.push(Bar { x: 0.0, y: axis, w });
            let height = ya + na.height;
            let depth = (-yb + nb.depth).max(size * 0.35);
            MathBox {
                glyphs,
                bars,
                width: w,
                height,
                depth,
            }
        }
        MathNode::Sqrt(x) => {
            let inner = lay(x, size);
            let pad = size * 0.85;
            let mut glyphs = vec![Glyph {
                x: 0.0,
                y: 0.0,
                text: "√".to_string(),
                size: size * 1.02,
                font: mf.sym,
            }];
            glyphs.extend(inner.glyphs.iter().map(|g| Glyph {
                x: g.x + pad,
                ..g.clone()
            }));
            let bars = inner
                .bars
                .iter()
                .map(|r| Bar {
                    x: r.x + pad,
                    ..r.clone()
                })
                .collect();
            MathBox {
                glyphs,
                bars,
                width: inner.width + pad,
                height: (inner.height + size * 0.14).max(size * 0.8),
                depth: inner.depth,
            }
        }
        MathNode::Script { base, sup, sub } => {
            let b = lay(base, size);
            let ssize = size * 0.66;
            let mut glyphs = b.glyphs;
            let mut bars = b.bars;
            let mut w = b.width;
            let mut height = b.height;
            let mut depth = b.depth;
            if let Some(s) = sup {
                let sb = lay(s, ssize);
                let dy = size * 0.42;
                glyphs.extend(sb.glyphs.into_iter().map(|g| Glyph {
                    x: g.x + w - 0.5,
                    y: g.y + dy,
                    ..g
                }));
                bars.extend(sb.bars.into_iter().map(|r| Bar {
                    x: r.x + w - 0.5,
                    y: r.y + dy,
                    ..r
                }));
                w += sb.width + 0.5;
                height = height.max(dy + sb.height);
            }
            if let Some(s) = sub {
                let sb = lay(s, ssize);
                let dy = -(size * 0.20 + sb.height);
                glyphs.extend(sb.glyphs.into_iter().map(|g| Glyph {
                    x: g.x + w - 0.5,
                    y: g.y + dy,
                    ..g
                }));
                bars.extend(sb.bars.into_iter().map(|r| Bar {
                    x: r.x + w - 0.5,
                    y: r.y + dy,
                    ..r
                }));
                w += sb.width + 0.5;
                depth = depth.max(-dy + sb.depth);
            }
            MathBox {
                glyphs,
                bars,
                width: w,
                height,
                depth,
            }
        }
        MathNode::BigOp { kind, sup, sub } => {
            let g = match kind.as_str() {
                "sum" => "Σ",
                "prod" => "Π",
                _ => "∫",
            };
            let op_size = size * 1.45;
            let w_op = fonts::text_w("S", op_size, mf.reg) * 1.1;
            let mut glyphs = vec![Glyph {
                x: 0.0,
                y: 0.0,
                text: g.to_string(),
                size: op_size,
                font: mf.sym,
            }];
            let mut bars = Vec::new();
            let mut w = w_op;
            let mut height = op_size * 0.80;
            let mut depth = op_size * 0.26;
            let ssize = size * 0.62;
            if let Some(s) = sup {
                let sb = lay(s, ssize);
                let dy = op_size * 0.56;
                glyphs.extend(sb.glyphs.into_iter().map(|gl| Glyph {
                    x: gl.x + w,
                    y: gl.y + dy,
                    ..gl
                }));
                bars.extend(sb.bars.into_iter().map(|r| Bar {
                    x: r.x + w,
                    y: r.y + dy,
                    ..r
                }));
                w += sb.width;
                height = height.max(dy + sb.height);
            }
            if let Some(s) = sub {
                let sb = lay(s, ssize);
                let dy = -(op_size * 0.22 + sb.height);
                glyphs.extend(sb.glyphs.into_iter().map(|gl| Glyph {
                    x: gl.x,
                    y: gl.y + dy,
                    ..gl
                }));
                bars.extend(sb.bars.into_iter().map(|r| Bar {
                    x: r.x,
                    y: r.y + dy,
                    ..r
                }));
                depth = depth.max(-dy + sb.depth);
            }
            MathBox {
                glyphs,
                bars,
                width: w.max(w_op),
                height,
                depth,
            }
        }
    }
}

/// Ancho de un nodo (para componer `$…$` dentro de un párrafo).
pub fn inline_width(
    node: &MathNode,
    values: &BTreeMap<String, String>,
    size: f64,
    mf: &MathFonts,
) -> f64 {
    layout(node, values, size, mf).width
}

/// Linearización para texto alternativo y depuración.
pub fn plain(node: &MathNode, values: &BTreeMap<String, String>) -> String {
    durero_doc::math::to_plain(node, values)
}

/// Tamaño base de una fórmula en bloque.
pub fn display_size() -> f64 {
    BASE + 1.0
}
