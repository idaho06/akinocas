//! A math font is loaded once and reused for every layout; the app re-lays out on every
//! keystroke.

use acas_expr::NumberStyle;
use acas_expr::build::*;
use acas_render::{LoadedFont, MathFont, RenderError, render};

#[test]
fn every_bundled_font_loads() {
    for font in MathFont::bundled() {
        let loaded = LoadedFont::new(*font).unwrap_or_else(|e| panic!("{}: {e}", font.name));
        assert_eq!(loaded.font(), font);
    }
}

#[test]
fn bytes_that_are_not_a_math_font_are_an_error() {
    let broken = MathFont {
        name: "Broken",
        file: "broken.otf",
        bytes: b"not a font",
    };
    match LoadedFont::new(broken) {
        Err(RenderError::Font { name, .. }) => assert_eq!(name, "Broken"),
        Err(other) => panic!("wrong error: {other}"),
        Ok(_) => panic!("loaded a broken font"),
    }
}

#[test]
fn one_loaded_font_lays_out_many_formulas_the_same_way() {
    let loaded = LoadedFont::new(MathFont::default()).expect("loads");
    let expr = add(vec![pow(sym("x"), int(2)), int(1)]);
    let first = render(&expr, None, &loaded, 20.0, &NumberStyle::default()).expect("lays out");
    let _other = render(
        &div(sym("a"), sym("b")),
        None,
        &loaded,
        20.0,
        &NumberStyle::default(),
    )
    .expect("lays out");
    let again = render(&expr, None, &loaded, 20.0, &NumberStyle::default()).expect("lays out");
    assert_eq!(first, again);
}

#[test]
fn the_debug_form_names_the_font() {
    let loaded = LoadedFont::new(MathFont::LATIN_MODERN_MATH).expect("loads");
    assert!(format!("{loaded:?}").contains("Latin Modern Math"));
}
