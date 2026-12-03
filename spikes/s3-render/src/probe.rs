//! Geometry probe (`just spike s3-render --geometry`): does a highlight move anything, and do the
//! extra `<mrow>`s change spacing? Library behaviour, so it is printed as findings, not asserted.

use crate::FONTS;
use crate::corpus::{CORPUS, doc, selectable_count, with_highlight};
use crate::latex::latex_list;
use crate::layout::{DisplayList, Item, formulary_list};

const SIZE: f32 = 20.0;

/// LaTeX highlight cases for latex-rust: plain, `\colorbox` (background), `\color` (text color).
const LATEX_CASES: &[(&str, &str, &str)] = &[
    ("x+1", r"x+\colorbox{#3a5f9f}{1}", r"x+{\color{#3a5f9f}1}"),
    (
        r"x^{2}+1",
        r"\colorbox{#3a5f9f}{x^{2}}+1",
        r"{\color{#3a5f9f}x^{2}}+1",
    ),
    (
        r"\frac{x+1}{x-1}",
        r"\frac{\colorbox{#3a5f9f}{x+1}}{x-1}",
        r"\frac{{\color{#3a5f9f}x+1}}{x-1}",
    ),
    (
        r"2 a + b",
        r"2 \colorbox{#3a5f9f}{a} + b",
        r"2 {\color{#3a5f9f}a} + b",
    ),
    (
        r"\sqrt{x^{2}+1}",
        r"\sqrt{\colorbox{#3a5f9f}{x^{2}+1}}",
        r"\sqrt{{\color{#3a5f9f}x^{2}+1}}",
    ),
    (
        r"\sum_{k=1}^{n} k",
        r"\colorbox{#3a5f9f}{\sum_{k=1}^{n} k}",
        r"{\color{#3a5f9f}\sum_{k=1}^{n} k}",
    ),
];

/// How far apart two layouts are, ignoring backgrounds.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Shift {
    /// The ink items (glyphs, rules) differ in number or kind.
    pub structure_differs: bool,
    /// Largest coordinate difference of an ink item.
    pub max_move: f32,
    /// Largest difference of width, ascent or descent.
    pub max_extent: f32,
}

fn ink(list: &DisplayList) -> Vec<(u8, u16, [f32; 4])> {
    list.items
        .iter()
        .filter_map(|i| match *i {
            Item::Glyph { id, x, y, size } => Some((0, id, [x, y, size, 0.0])),
            Item::Rule { x, y, w, h } => Some((1, 0, [x, y, w, h])),
            Item::Background { .. } => None,
        })
        .collect()
}

/// Compares two layouts of the same formula.
pub fn compare(a: &DisplayList, b: &DisplayList) -> Shift {
    let (ia, ib) = (ink(a), ink(b));
    let max_extent = [
        (a.width - b.width).abs(),
        (a.ascent - b.ascent).abs(),
        (a.descent - b.descent).abs(),
    ]
    .into_iter()
    .fold(0.0, f32::max);
    if ia.len() != ib.len() || ia.iter().zip(&ib).any(|(p, q)| (p.0, p.1) != (q.0, q.1)) {
        return Shift {
            structure_differs: true,
            max_move: f32::NAN,
            max_extent,
        };
    }
    let max_move = ia
        .iter()
        .zip(&ib)
        .flat_map(|(p, q)| p.2.iter().zip(&q.2).map(|(u, v)| (u - v).abs()))
        .fold(0.0, f32::max);
    Shift {
        structure_differs: false,
        max_move,
        max_extent,
    }
}

fn backgrounds(list: &DisplayList) -> usize {
    list.items
        .iter()
        .filter(|i| matches!(i, Item::Background { .. }))
        .count()
}

fn fmt_shift(s: Shift) -> String {
    if s.structure_differs {
        format!("ink differs (extent Δ {:.3})", s.max_extent)
    } else if s.max_move == 0.0 && s.max_extent == 0.0 {
        "identical".to_string()
    } else {
        format!("moved {:.1e}, extent Δ {:.1e}", s.max_move, s.max_extent)
    }
}

fn formulary_highlight(font: &formulary::MathFont) -> Result<(), String> {
    println!("\n## formulary: mathbackground on every selectable element (size {SIZE})");
    let (mut variants, mut changed, mut bad_bg) = (0, 0, 0);
    for f in CORPUS {
        let base = formulary_list(font, &f.mathml_doc(), SIZE)?;
        let mut worst = Shift::default();
        let mut moved = 0;
        for k in 0..selectable_count(f.mathml) {
            let body = with_highlight(f.mathml, k).ok_or("highlight index")?;
            let lit = formulary_list(font, &doc(&body), SIZE)?;
            variants += 1;
            if backgrounds(&lit) != 1 {
                bad_bg += 1;
            }
            let s = compare(&base, &lit);
            if s != Shift::default() {
                moved += 1;
                if s.structure_differs || s.max_move > worst.max_move || worst.max_move.is_nan() {
                    worst = s;
                }
            }
        }
        changed += moved;
        if moved > 0 {
            println!("  {:28} {moved} variant(s): {}", f.name, fmt_shift(worst));
        }
    }
    println!(
        "  {variants} variants, {changed} changed geometry, {bad_bg} without exactly one background"
    );
    Ok(())
}

fn formulary_minimal(font: &formulary::MathFont) -> Result<(), String> {
    println!("\n## formulary: wrapped vs minimal MathML (extra <mrow>s)");
    for f in CORPUS {
        let Some(minimal) = f.minimal else { continue };
        let wrapped = formulary_list(font, &f.mathml_doc(), SIZE)?;
        let plain = formulary_list(font, &doc(minimal), SIZE)?;
        println!("  {:28} {}", f.name, fmt_shift(compare(&plain, &wrapped)));
    }
    Ok(())
}

fn latex_highlight(font: &latex_rust::MathFont) {
    println!("\n## latex-rust: \\colorbox and \\color vs plain (size {SIZE})");
    for (plain, boxed, colored) in LATEX_CASES {
        let base = match latex_list(font, plain, SIZE) {
            Ok(l) => l,
            Err(e) => {
                println!("  {plain:28} plain: error {e}");
                continue;
            }
        };
        let show = |src: &str| match latex_list(font, src, SIZE) {
            Ok(l) => fmt_shift(compare(&base, &l)),
            Err(e) => format!("error {e}"),
        };
        println!(
            "  {plain:28} colorbox: {} | color: {}",
            show(boxed),
            show(colored)
        );
    }
}

/// Runs every probe for each font.
pub fn run() -> Result<(), String> {
    for (name, bytes) in FONTS {
        println!("\n# {name}");
        let fm = formulary::MathFont::new(bytes, 0).map_err(|e| format!("{e:?}"))?;
        let lx = latex_rust::MathFont::from_bytes(bytes).map_err(|e| format!("{e:?}"))?;
        formulary_highlight(&fm)?;
        formulary_minimal(&fm)?;
        latex_highlight(&lx);
    }
    Ok(())
}
