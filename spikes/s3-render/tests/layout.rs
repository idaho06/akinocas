//! S3.3: formulary and latex-rust output converted to our display list.
//!
//! These tests check the conversion only. Whether a highlight moves glyphs is a property of the
//! libraries, measured by the geometry probe (`just spike s3-render --geometry`), not asserted here.

use latex_rust::{BoxContent, MathBox};
use s3_render::FONTS;
use s3_render::corpus::{CORPUS, doc, with_highlight};
use s3_render::latex::latex_list;
use s3_render::layout::{DisplayList, Item, formulary_list};

const SIZE: f32 = 20.0;
const EPS: f32 = 1e-3;

fn fm_font() -> formulary::MathFont<'static> {
    formulary::MathFont::new(FONTS[0].1, 0).unwrap()
}

fn lx_font() -> latex_rust::MathFont {
    latex_rust::MathFont::from_bytes(FONTS[0].1).unwrap()
}

fn glyphs(list: &DisplayList) -> Vec<(u16, f32, f32, f32)> {
    list.items
        .iter()
        .filter_map(|i| match *i {
            Item::Glyph { id, x, y, size } => Some((id, x, y, size)),
            _ => None,
        })
        .collect()
}

fn count(list: &DisplayList, pred: fn(&Item) -> bool) -> usize {
    list.items.iter().filter(|i| pred(i)).count()
}

fn is_rule(i: &Item) -> bool {
    matches!(i, Item::Rule { .. })
}

fn is_background(i: &Item) -> bool {
    matches!(i, Item::Background { .. })
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= EPS * (1.0 + a.abs().max(b.abs()))
}

/// Every number of an item, for comparing two lists.
fn numbers(item: &Item) -> Vec<f32> {
    match *item {
        Item::Glyph { id, x, y, size } => vec![f32::from(id), x, y, size],
        Item::Rule { x, y, w, h } => vec![-1.0, x, y, w, h],
        Item::Background { x, y, w, h } => vec![-2.0, x, y, w, h],
    }
}

fn assert_scaled(small: &DisplayList, big: &DisplayList, k: f32, what: &str) {
    assert_eq!(small.items.len(), big.items.len(), "{what}");
    assert!(close(small.width * k, big.width), "{what}: width");
    assert!(close(small.ascent * k, big.ascent), "{what}: ascent");
    assert!(close(small.descent * k, big.descent), "{what}: descent");
    for (a, b) in small.items.iter().zip(&big.items) {
        let (na, nb) = (numbers(a), numbers(b));
        assert_eq!(na[0], nb[0], "{what}: item kind/id");
        for (x, y) in na[1..].iter().zip(&nb[1..]) {
            assert!(close(x * k, *y), "{what}: {a:?} vs {b:?}");
        }
    }
}

fn dim(d: &latex_rust::Dim) -> f32 {
    f32::from_bits(d.to_ieee32_bits())
}

fn tree_glyphs(bx: &MathBox) -> usize {
    match &bx.content {
        BoxContent::Glyph { .. } => 1,
        BoxContent::HList(kids) | BoxContent::VList(kids) | BoxContent::Overlap(kids) => {
            kids.iter().map(tree_glyphs).sum()
        }
        BoxContent::Color(_, inner)
        | BoxContent::BackColor(_, inner)
        | BoxContent::Frame { inner, .. } => tree_glyphs(inner),
        _ => 0,
    }
}

// ---- formulary -------------------------------------------------------------------------------

#[test]
fn formulary_single_glyph_sits_on_the_baseline_at_the_origin() {
    let list = formulary_list(&fm_font(), &doc("<mi>x</mi>"), SIZE).unwrap();
    let g = glyphs(&list);
    assert_eq!(g.len(), 1);
    assert_eq!((g[0].1, g[0].2, g[0].3), (0.0, 0.0, SIZE));
    assert!(list.width > 0.0 && list.ascent > 0.0);
    assert_eq!(list.items.len(), 1);
}

#[test]
fn formulary_list_keeps_every_item_of_formulary() {
    let font = fm_font();
    for f in CORPUS {
        let mathml = f.mathml_doc();
        let ours = formulary_list(&font, &mathml, SIZE).unwrap();
        let tree = formulary::parse(&mathml).unwrap();
        let theirs = formulary::layout(&tree, &font, &formulary::LayoutOptions { font_size: SIZE });
        assert_eq!(ours.items.len(), theirs.items.len(), "{}", f.name);
        assert_eq!(
            (ours.width, ours.ascent, ours.descent),
            (theirs.width, theirs.ascent, theirs.descent),
            "{}",
            f.name
        );
        for (a, b) in ours.items.iter().zip(&theirs.items) {
            let same = match (a, b) {
                (
                    Item::Glyph { id, x, y, size },
                    formulary::Item::Glyph {
                        id: i2,
                        x: x2,
                        y: y2,
                        size: s2,
                        ..
                    },
                ) => *id == i2.0 && x == x2 && y == y2 && size == s2,
                (
                    Item::Rule { x, y, w, h },
                    formulary::Item::Rule {
                        x: x2,
                        y: y2,
                        w: w2,
                        h: h2,
                        ..
                    },
                )
                | (
                    Item::Background { x, y, w, h },
                    formulary::Item::Background {
                        x: x2,
                        y: y2,
                        w: w2,
                        h: h2,
                        ..
                    },
                ) => x == x2 && y == y2 && w == w2 && h == h2,
                _ => false,
            };
            assert!(same, "{}: {a:?} vs {b:?}", f.name);
        }
    }
}

#[test]
fn formulary_fraction_puts_numerator_above_and_denominator_below_the_bar() {
    let list = formulary_list(
        &fm_font(),
        &doc("<mfrac><mn>1</mn><mn>2</mn></mfrac>"),
        SIZE,
    )
    .unwrap();
    let g = glyphs(&list);
    assert_eq!(g.len(), 2);
    let bar_y = list
        .items
        .iter()
        .find_map(|i| match *i {
            Item::Rule { y, .. } => Some(y),
            _ => None,
        })
        .expect("fraction bar");
    let (num, den) = if g[0].2 < g[1].2 {
        (g[0], g[1])
    } else {
        (g[1], g[0])
    };
    assert!(num.2 < bar_y && bar_y < den.2, "{list:?}");
    assert!(
        bar_y < 0.0,
        "the bar is on the math axis, above the baseline"
    );
}

#[test]
fn formulary_scales_linearly_with_size() {
    let font = fm_font();
    for f in CORPUS {
        let small = formulary_list(&font, &f.mathml_doc(), SIZE).unwrap();
        let big = formulary_list(&font, &f.mathml_doc(), 2.0 * SIZE).unwrap();
        assert_scaled(&small, &big, 2.0, f.name);
    }
}

#[test]
fn formulary_highlight_gives_exactly_one_background() {
    let font = fm_font();
    for f in CORPUS {
        let plain = formulary_list(&font, &f.mathml_doc(), SIZE).unwrap();
        assert_eq!(count(&plain, is_background), 0, "{}", f.name);
        let lit = formulary_list(&font, &doc(&with_highlight(f.mathml, 0).unwrap()), SIZE).unwrap();
        assert_eq!(count(&lit, is_background), 1, "{}", f.name);
    }
}

#[test]
fn formulary_malformed_xml_is_an_error() {
    assert!(formulary_list(&fm_font(), "<math><mi>x</math>", SIZE).is_err());
}

// ---- latex-rust ------------------------------------------------------------------------------

#[test]
fn latex_single_glyph_sits_on_the_baseline_at_the_origin() {
    let list = latex_list(&lx_font(), "x", SIZE).unwrap();
    let g = glyphs(&list);
    assert_eq!(g.len(), 1);
    assert_eq!((g[0].1, g[0].2), (0.0, 0.0));
    assert!(close(g[0].3, SIZE), "{g:?}");
    assert!(list.width > 0.0 && list.ascent > 0.0);
}

#[test]
fn latex_glyphs_of_a_sum_run_left_to_right_on_the_baseline() {
    let list = latex_list(&lx_font(), "x+1", SIZE).unwrap();
    let g = glyphs(&list);
    assert_eq!(g.len(), 3);
    assert!(g[0].1 < g[1].1 && g[1].1 < g[2].1, "{g:?}");
    assert!(g.iter().all(|g| g.2 == 0.0), "{g:?}");
}

#[test]
fn latex_fraction_puts_numerator_above_and_denominator_below_the_bar() {
    let list = latex_list(&lx_font(), r"\frac{1}{2}", SIZE).unwrap();
    let g = glyphs(&list);
    assert_eq!(g.len(), 2);
    assert_eq!(count(&list, is_rule), 1, "{list:?}");
    let bar_y = list
        .items
        .iter()
        .find_map(|i| match *i {
            Item::Rule { y, .. } => Some(y),
            _ => None,
        })
        .unwrap();
    let (num, den) = if g[0].2 < g[1].2 {
        (g[0], g[1])
    } else {
        (g[1], g[0])
    };
    assert!(num.2 < bar_y && bar_y < den.2, "{list:?}");
    assert!(
        bar_y < 0.0,
        "the bar is on the math axis, above the baseline"
    );
}

#[test]
fn latex_extents_are_the_root_box_times_size() {
    let font = lx_font();
    for f in CORPUS {
        let latex = f.latex().unwrap();
        let list = latex_list(&font, &latex, SIZE).unwrap();
        let tree = latex_rust::layout(
            &latex_rust::parse(&latex).unwrap(),
            &font,
            latex_rust::MathStyle::Display,
        )
        .unwrap();
        assert!(close(list.width, dim(&tree.width) * SIZE), "{}", f.name);
        assert!(close(list.ascent, dim(&tree.height) * SIZE), "{}", f.name);
        assert!(close(list.descent, dim(&tree.depth) * SIZE), "{}", f.name);
        assert_eq!(glyphs(&list).len(), tree_glyphs(&tree), "{}", f.name);
    }
}

#[test]
fn latex_scales_linearly_with_size() {
    let font = lx_font();
    for f in CORPUS {
        let latex = f.latex().unwrap();
        let small = latex_list(&font, &latex, SIZE).unwrap();
        let big = latex_list(&font, &latex, 2.0 * SIZE).unwrap();
        assert_scaled(&small, &big, 2.0, f.name);
    }
}

#[test]
fn latex_colorbox_gives_one_background_painted_before_its_glyph() {
    let list = latex_list(&lx_font(), r"x+\colorbox{#3a5f9f}{1}", SIZE).unwrap();
    assert_eq!(count(&list, is_background), 1, "{list:?}");
    let bg = list.items.iter().position(is_background).unwrap();
    let Item::Background { x, w, .. } = list.items[bg] else {
        unreachable!()
    };
    let one = glyphs(&list)[2];
    let one_at = list
        .items
        .iter()
        .position(|i| matches!(*i, Item::Glyph { x, .. } if x == one.1))
        .unwrap();
    assert!(bg < one_at, "background first (painter's order)");
    assert!(
        x <= one.1 && one.1 < x + w,
        "the background covers the glyph"
    );
}

#[test]
fn latex_parse_error_is_an_error() {
    assert!(latex_list(&lx_font(), r"\frac{1}", SIZE).is_err());
}
