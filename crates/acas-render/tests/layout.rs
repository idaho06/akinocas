//! Formula layout with formulary (implementation-plan P2.6; architecture.md §4.5).

use acas_expr::build::*;
use acas_expr::{Expr, Path};
use acas_render::{DisplayItem, DisplayList, MathFont, render};
use skrifa::raw::{FontRef, TableProvider};

const SIZE: f32 = 20.0;

fn lay(expr: &Expr, selection: Option<&Path>, font: &MathFont) -> DisplayList {
    render(expr, selection, font, SIZE).expect("lays out")
}

/// A small corpus that exercises the main MathML shapes.
fn corpus() -> Vec<Expr> {
    vec![
        sym("x"),
        add(vec![pow(sym("x"), int(2)), int(1)]),
        div(add(vec![sym("a"), sym("b")]), int(2)),
        func("sqrt", vec![sym("x")]),
        call("sin", vec![mul(vec![int(2), sym("x")])]),
        eq(sym("y"), neg(sym("x"))),
        vector(vec![int(1), int(2), int(3)]),
        matrix(vec![vec![int(1), int(0)], vec![int(0), int(1)]]),
        fact(sym("n")),
        dec(25, -1),
    ]
}

fn glyphs(list: &DisplayList) -> Vec<(u16, f32, f32, f32)> {
    list.items
        .iter()
        .filter_map(|item| match *item {
            DisplayItem::Glyph { id, x, y, size } => Some((id, x, y, size)),
            _ => None,
        })
        .collect()
}

fn backgrounds(list: &DisplayList) -> Vec<(f32, f32, f32, f32)> {
    list.items
        .iter()
        .filter_map(|item| match *item {
            DisplayItem::Background { x, y, w, h } => Some((x, y, w, h)),
            _ => None,
        })
        .collect()
}

#[test]
fn sizes_are_positive_in_every_font() {
    for font in MathFont::bundled() {
        for expr in corpus() {
            let list = lay(&expr, None, font);
            assert!(list.width > 0.0, "{}: {expr:?} width", font.name);
            assert!(list.ascent > 0.0, "{}: {expr:?} ascent", font.name);
            assert!(list.descent >= 0.0, "{}: {expr:?} descent", font.name);
            assert!(!glyphs(&list).is_empty(), "{}: {expr:?} glyphs", font.name);
        }
    }
}

#[test]
fn every_glyph_id_exists_in_the_font() {
    for font in MathFont::bundled() {
        let count = FontRef::new(font.bytes)
            .and_then(|f| f.maxp())
            .expect("maxp")
            .num_glyphs();
        for expr in corpus() {
            for (id, ..) in glyphs(&lay(&expr, None, font)) {
                assert!(
                    id < count,
                    "{}: glyph {id} of {expr:?} >= {count}",
                    font.name
                );
            }
        }
    }
}

#[test]
fn glyphs_sit_inside_the_box() {
    let font = MathFont::default();
    for expr in corpus() {
        let list = lay(&expr, None, &font);
        for (id, x, y, _) in glyphs(&list) {
            assert!(
                x >= -0.01 * SIZE && x <= list.width,
                "{expr:?}: glyph {id} x={x}"
            );
            assert!(
                y >= -list.ascent - 0.01 && y <= list.descent + 0.01,
                "{expr:?}: glyph {id} y={y}"
            );
        }
    }
}

#[test]
fn a_plain_symbol_is_at_the_requested_size() {
    let list = lay(&sym("x"), None, &MathFont::default());
    let g = glyphs(&list);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].3, SIZE);
}

#[test]
fn an_exponent_is_smaller() {
    let list = lay(&pow(sym("x"), int(2)), None, &MathFont::default());
    let sizes: Vec<_> = glyphs(&list).iter().map(|g| g.3).collect();
    assert_eq!(sizes.len(), 2);
    assert!(sizes[1] < sizes[0], "{sizes:?}");
}

#[test]
fn layout_scales_with_size() {
    let font = MathFont::default();
    let expr = add(vec![pow(sym("x"), int(2)), int(1)]);
    let small = render(&expr, None, &font, 10.0).expect("lays out");
    let large = render(&expr, None, &font, 40.0).expect("lays out");
    let ratio = large.width / small.width;
    assert!((ratio - 4.0).abs() < 0.05, "width ratio {ratio}");
}

#[test]
fn a_fraction_has_a_rule() {
    let list = lay(&div(sym("a"), sym("b")), None, &MathFont::default());
    assert!(
        list.items
            .iter()
            .any(|i| matches!(i, DisplayItem::Rule { w, h, .. } if *w > 0.0 && *h > 0.0))
    );
}

#[test]
fn no_selection_no_background() {
    for expr in corpus() {
        assert!(backgrounds(&lay(&expr, None, &MathFont::default())).is_empty());
    }
}

#[test]
fn a_selection_has_one_background_behind_its_glyphs() {
    // `a + b`, select `b` (child 1).
    let expr = add(vec![sym("a"), sym("b")]);
    let list = lay(&expr, Some(&Path(vec![1])), &MathFont::default());
    let bgs = backgrounds(&list);
    assert_eq!(bgs.len(), 1, "{:?}", list.items);
    let (bx, by, bw, bh) = bgs[0];
    assert!(bw > 0.0 && bh > 0.0);

    let g = glyphs(&list);
    assert_eq!(g.len(), 3, "a, +, b");
    let inside = |x: f32| x >= bx - 0.01 && x < bx + bw;
    assert!(!inside(g[0].1), "`a` is not highlighted");
    assert!(inside(g[2].1), "`b` is highlighted");
    assert!(
        by < 0.0 && by + bh > 0.0,
        "the background spans the baseline"
    );

    let bg_index = list
        .items
        .iter()
        .position(|i| matches!(i, DisplayItem::Background { .. }))
        .expect("background");
    let b_index = list
        .items
        .iter()
        .rposition(|i| matches!(i, DisplayItem::Glyph { .. }))
        .expect("glyph b");
    assert!(bg_index < b_index, "the background is painted first");
}

#[test]
fn selecting_the_root_highlights_everything() {
    let expr = add(vec![sym("a"), sym("b")]);
    let list = lay(&expr, Some(&Path::root()), &MathFont::default());
    let bgs = backgrounds(&list);
    assert_eq!(bgs.len(), 1);
    let (bx, _, bw, _) = bgs[0];
    for (id, x, ..) in glyphs(&list) {
        assert!(x >= bx - 0.01 && x < bx + bw, "glyph {id} outside");
    }
}

#[test]
fn every_bundled_font_loads() {
    for font in MathFont::bundled() {
        assert!(render(&sym("x"), None, font, SIZE).is_ok(), "{}", font.name);
    }
}
