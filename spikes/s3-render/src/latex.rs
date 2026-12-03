//! latex-rust → display list (same coordinates as [`crate::layout`]).

use latex_rust::{BoxContent, Dim, MathBox};

use crate::layout::{DisplayList, Item};

/// Parses LaTeX math, lays it out in display style with latex-rust and flattens the box tree at
/// em size `size`. Errors: parse or layout errors of latex-rust.
pub fn latex_list(
    font: &latex_rust::MathFont,
    latex: &str,
    size: f32,
) -> Result<DisplayList, String> {
    let source = normalize_hex_colors(latex);
    let node = latex_rust::parse(&source).map_err(|e| e.to_string())?;
    let root = latex_rust::layout(&node, font, latex_rust::MathStyle::Display)
        .map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    walk(&root, 0.0, 0.0, size, &mut items);
    Ok(DisplayList {
        width: dim(&root.width) * size,
        ascent: dim(&root.height) * size,
        descent: dim(&root.depth) * size,
        items,
    })
}

/// latex-rust's parser only accepts color options as `[HTML]{rrggbb}`, not the CSS `{#rrggbb}`
/// spelling; rewrites the hex argument of the color commands so both forms parse.
fn normalize_hex_colors(latex: &str) -> String {
    let mut out = String::with_capacity(latex.len());
    let mut rest = latex;
    while let Some(pos) = rest.find('\\') {
        let (before, after_backslash) = rest.split_at(pos);
        out.push_str(before);
        let name_len = after_backslash[1..]
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(after_backslash.len() - 1);
        let (cmd, tail) = after_backslash.split_at(1 + name_len);
        let hex = if matches!(&cmd[1..], "color" | "textcolor" | "colorbox" | "fcolorbox") {
            hex_color_arg(tail)
        } else {
            None
        };
        out.push_str(cmd);
        match hex {
            Some((spaces, hex)) => {
                out.push_str(&tail[..spaces]);
                out.push_str("[HTML]{");
                out.push_str(hex);
                out.push('}');
                rest = &tail[spaces + hex.len() + 3..]; // past `{#`, the hex digits and `}`
            }
            None => rest = tail,
        }
    }
    out.push_str(rest);
    out
}

/// The leading `{#rrggbb}` of `tail` (after optional spaces), as `(space count, hex digits)`.
fn hex_color_arg(tail: &str) -> Option<(usize, &str)> {
    let spaces = tail.len() - tail.trim_start_matches(' ').len();
    let body = tail[spaces..].strip_prefix("{#")?;
    let close = body.find('}')?;
    let hex = &body[..close];
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some((spaces, hex))
    } else {
        None
    }
}

/// A `Dim` (em) as the `f32` it denotes.
fn dim(d: &Dim) -> f32 {
    f32::from_bits(d.to_ieee32_bits())
}

/// Draws `bx` with its left edge at `origin_x` and its parent's baseline at `parent_baseline`,
/// appending items in tree order (pre-order, children left to right / top to bottom).
fn walk(bx: &MathBox, origin_x: f32, parent_baseline: f32, size: f32, out: &mut Vec<Item>) {
    let baseline = parent_baseline - dim(&bx.shift) * size;
    let width = dim(&bx.width) * size;
    let height = dim(&bx.height) * size;
    let depth = dim(&bx.depth) * size;
    match &bx.content {
        BoxContent::Empty | BoxContent::Kern(_) => {}
        BoxContent::Glyph {
            glyph_id, scale, ..
        } => out.push(Item::Glyph {
            id: *glyph_id,
            x: origin_x,
            y: baseline,
            size: size * dim(scale),
        }),
        BoxContent::Rule => {
            let w = width;
            let h = height + depth;
            if w != 0.0 && h != 0.0 {
                out.push(Item::Rule {
                    x: origin_x,
                    y: baseline - height,
                    w,
                    h,
                });
            }
        }
        BoxContent::HList(kids) => {
            let mut x = origin_x;
            for kid in kids {
                walk(kid, x, baseline, size, out);
                x += dim(&kid.width) * size;
            }
        }
        BoxContent::VList(kids) => {
            let Some(first) = kids.first() else { return };
            walk(first, origin_x, baseline, size, out);
            let mut y_below = dim(&first.depth) * size;
            for k in &kids[1..] {
                let child_base = baseline + y_below + dim(&k.height) * size;
                walk(k, origin_x, child_base, size, out);
                y_below += (dim(&k.height) + dim(&k.depth)) * size;
            }
        }
        BoxContent::Overlap(kids) => {
            for kid in kids {
                walk(kid, origin_x, baseline, size, out);
            }
        }
        BoxContent::Color(_, inner) => walk(inner, origin_x, baseline, size, out),
        BoxContent::BackColor(_, inner) => {
            out.push(Item::Background {
                x: origin_x,
                y: baseline - height,
                w: width,
                h: height + depth,
            });
            walk(inner, origin_x, baseline, size, out);
        }
        BoxContent::Line {
            x1,
            y1,
            x2,
            y2,
            thickness,
        } => {
            let x1p = origin_x + dim(x1) * size;
            let y1p = baseline - dim(y1) * size;
            let x2p = origin_x + dim(x2) * size;
            let y2p = baseline - dim(y2) * size;
            let t = dim(thickness) * size;
            if y1 == y2 {
                out.push(Item::Rule {
                    x: x1p.min(x2p),
                    y: y1p - t / 2.0,
                    w: (x2p - x1p).abs(),
                    h: t,
                });
            } else if x1 == x2 {
                out.push(Item::Rule {
                    x: x1p - t / 2.0,
                    y: y1p.min(y2p),
                    w: t,
                    h: (y2p - y1p).abs(),
                });
            }
            // Diagonal lines are skipped: a display list of axis-aligned rules cannot
            // represent them (spike limitation).
        }
        BoxContent::Frame {
            thickness, inner, ..
        } => {
            let t = dim(thickness) * size;
            let top = baseline - height;
            let h = height + depth;
            out.push(Item::Rule {
                x: origin_x,
                y: top,
                w: width,
                h: t,
            });
            out.push(Item::Rule {
                x: origin_x,
                y: top + h - t,
                w: width,
                h: t,
            });
            out.push(Item::Rule {
                x: origin_x,
                y: top,
                w: t,
                h,
            });
            out.push(Item::Rule {
                x: origin_x + width - t,
                y: top,
                w: t,
                h,
            });
            walk(inner, origin_x, baseline, size, out);
        }
    }
}
