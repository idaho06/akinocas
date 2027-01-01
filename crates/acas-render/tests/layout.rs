//! Formula layout with formulary.

use acas_expr::build::*;
use acas_expr::{Expr, NumberStyle, Path};
use acas_render::{DisplayItem, DisplayList, LoadedFont, MathFont, render};
use insta::assert_snapshot;
use skrifa::MetadataProvider;
use skrifa::raw::{FontRef, TableProvider};

const SIZE: f32 = 20.0;

fn load(font: &MathFont) -> LoadedFont {
    LoadedFont::new(*font).expect("bundled font loads")
}

fn lay(expr: &Expr, selection: Option<&Path>, font: &MathFont) -> DisplayList {
    render(expr, selection, &load(font), SIZE, &NumberStyle::default()).expect("lays out")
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
    let font = load(&MathFont::default());
    let expr = add(vec![pow(sym("x"), int(2)), int(1)]);
    let small = render(&expr, None, &font, 10.0, &NumberStyle::default()).expect("lays out");
    let large = render(&expr, None, &font, 40.0, &NumberStyle::default()).expect("lays out");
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

/// The display list as text, one item per line, every length rounded to a tenth of a pixel so
/// the snapshot does not depend on the platform's float rounding.
fn dump(list: &DisplayList) -> String {
    let mut out = format!(
        "width {:.1} ascent {:.1} descent {:.1}\n",
        list.width, list.ascent, list.descent
    );
    for item in &list.items {
        let line = match *item {
            DisplayItem::Glyph { id, x, y, size } => {
                format!("glyph {id} at ({x:.1}, {y:.1}) size {size:.1}")
            }
            DisplayItem::Rule { x, y, w, h } => format!("rule ({x:.1}, {y:.1}) {w:.1} x {h:.1}"),
            DisplayItem::Background { x, y, w, h } => {
                format!("background ({x:.1}, {y:.1}) {w:.1} x {h:.1}")
            }
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[test]
fn the_corpus_layout_in_the_default_font() {
    let font = MathFont::default();
    let text: String = corpus()
        .iter()
        .map(|expr| {
            format!(
                "== {}\n{}",
                acas_expr::print_canonical(expr),
                dump(&lay(expr, None, &font))
            )
        })
        .collect();
    assert_snapshot!(text, @"
    == x
    width 11.2 ascent 9.6 descent 0.2
    glyph 3354 at (0.0, 0.0) size 20.0
    == x^2 + 1
    width 52.5 ascent 16.6 descent 0.8
    glyph 3354 at (0.0, 0.0) size 20.0
    glyph 4275 at (11.2, -7.2) size 14.0
    glyph 1196 at (23.8, 0.0) size 20.0
    glyph 1138 at (42.6, 0.0) size 20.0
    == (a + b)/2
    width 44.7 ascent 26.9 descent 12.8
    glyph 3326 at (0.0, -12.8) size 20.0
    glyph 1196 at (15.5, -12.8) size 20.0
    glyph 3327 at (34.4, -12.8) size 20.0
    glyph 1139 at (17.4, 12.8) size 20.0
    rule (0.0, -5.8) 44.7 x 1.4
    == sqrt(x)
    width 27.1 ascent 20.5 descent 4.8
    glyph 1657 at (0.0, -0.5) size 20.0
    rule (15.9, -18.9) 11.2 x 1.4
    glyph 3354 at (15.9, 0.0) size 20.0
    == sin(2*x)
    width 61.4 ascent 17.0 descent 6.7
    glyph 274 at (0.0, 0.0) size 20.0
    glyph 263 at (7.9, 0.0) size 20.0
    glyph 269 at (13.6, 0.0) size 20.0
    glyph 1 at (25.1, 0.0) size 20.0
    glyph 1301 at (25.1, 0.2) size 20.0
    glyph 1139 at (32.7, 0.0) size 20.0
    glyph 1 at (42.6, 0.0) size 20.0
    glyph 3354 at (42.6, 0.0) size 20.0
    glyph 1313 at (53.8, 0.2) size 20.0
    == y = -x
    width 61.3 ascent 9.6 descent 4.4
    glyph 3355 at (0.0, 0.0) size 20.0
    glyph 1202 at (15.8, 0.0) size 20.0
    glyph 1197 at (35.7, 0.0) size 20.0
    glyph 3354 at (50.1, 0.0) size 20.0
    == [1, 2, 3]
    width 60.1 ascent 14.5 descent 4.2
    glyph 1066 at (0.0, 0.2) size 20.0
    glyph 1138 at (7.0, 0.0) size 20.0
    glyph 1048 at (16.9, 0.0) size 20.0
    glyph 1139 at (25.1, 0.0) size 20.0
    glyph 1048 at (35.0, 0.0) size 20.0
    glyph 1140 at (43.2, 0.0) size 20.0
    glyph 1067 at (53.1, 0.2) size 20.0
    == [[1, 0], [0, 1]]
    width 71.6 ascent 29.0 descent 18.7
    glyph 1306 at (0.0, 0.2) size 20.0
    glyph 1138 at (17.9, -10.1) size 20.0
    glyph 1137 at (43.8, -10.1) size 20.0
    glyph 1137 at (17.9, 12.4) size 20.0
    glyph 1138 at (43.8, 12.4) size 20.0
    glyph 1318 at (61.7, 0.2) size 20.0
    == n!
    width 17.0 ascent 13.4 descent 0.2
    glyph 3341 at (0.0, 0.0) size 20.0
    glyph 1054 at (11.3, 0.0) size 20.0
    == 2.5
    width 24.7 ascent 12.9 descent 0.3
    glyph 1139 at (0.0, 0.0) size 20.0
    glyph 1052 at (9.9, 0.0) size 20.0
    glyph 1142 at (14.8, 0.0) size 20.0
    ");
}

#[test]
fn a_piecewise_is_laid_out_as_a_braced_table_taller_than_a_line() {
    let cases = func("piecewise", vec![sym("m"), eq(sym("r"), int(1)), sym("f")]);
    for font in MathFont::bundled() {
        let list = lay(&cases, None, font);
        assert!(list.width > 0.0, "{}: width", font.name);
        // Two rows stacked, so the formula is taller than one line of text.
        assert!(
            list.ascent + list.descent > 2.0 * SIZE,
            "{}: height {}",
            font.name,
            list.ascent + list.descent
        );
        // Selecting a value and selecting a condition each highlight one subexpression.
        for path in [vec![0], vec![1], vec![2]] {
            let list = lay(&cases, Some(&Path(path.clone())), font);
            assert_eq!(backgrounds(&list).len(), 1, "{}: path {path:?}", font.name);
        }
    }
}

#[test]
fn the_condition_operators_have_a_glyph_in_every_font() {
    let condition = acas_expr::parse_canonical("x > 0 and y > 0 or z > 0").expect("parses");
    for font in MathFont::bundled() {
        let face = FontRef::new(font.bytes).expect("bundled font parses");
        let drawn = glyphs(&lay(&condition, None, font));
        for symbol in ['∧', '∨'] {
            let id = face.charmap().map(symbol).map(|id| id.to_u32());
            assert!(
                drawn.iter().any(|&(g, ..)| Some(u32::from(g)) == id),
                "{}: {symbol}",
                font.name
            );
        }
    }
}

/// The distance from the first `minus` glyph to the glyph after it.
fn gap_after(list: &DisplayList, minus: u16) -> f32 {
    let glyphs = glyphs(list);
    let at = glyphs
        .iter()
        .position(|&(id, ..)| id == minus)
        .expect("a minus");
    glyphs[at + 1].1 - glyphs[at].1
}

#[test]
fn the_minus_of_an_interval_bound_is_spaced_as_a_sign() {
    let font = MathFont::default();
    let sign = lay(&neg(sym("inf")), None, &font);
    let minus = glyphs(&sign)[0].0;
    let declared = acas_expr::parse_canonical("x :∈ Real (-inf, 0)").expect("parses");
    let interval = lay(&declared, None, &font);
    assert!((gap_after(&interval, minus) - gap_after(&sign, minus)).abs() < 0.1);
}
