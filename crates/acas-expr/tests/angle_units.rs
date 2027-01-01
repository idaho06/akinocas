//! The angle-unit constants `deg` (also typed `°`) and `rad`: parsing in both input modes, the
//! reserved names, the canonical round trip, free variables and the display forms (a degree sign
//! after the last factor of a product, the word anywhere else).

use acas_expr::build::{add, div, int, mul, sym};
use acas_expr::names::{UserNames, split_character_mode};
use acas_expr::parser::{InputMode, ParseContext};
use acas_expr::{
    Expr, MathTheme, ParseErrorKind, free_variable_names, parse_canonical, print_canonical,
    print_latex, print_mathml,
};

mod common;
use common::{parse_err, parse_ok, word_ctx};

fn deg() -> Expr {
    sym("deg")
}

fn rad() -> Expr {
    sym("rad")
}

fn x() -> Expr {
    sym("x")
}

fn typed(input: &str, mode: InputMode) -> Expr {
    let ctx = match mode {
        InputMode::Word => word_ctx(),
        InputMode::Character => ParseContext::default(),
    };
    parse_ok(input, &ctx)
}

fn character(input: &str) -> Expr {
    typed(input, InputMode::Character)
}

fn word(input: &str) -> Expr {
    typed(input, InputMode::Word)
}

fn canonical(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("parse_canonical({text:?}): {e}"))
}

/// The MathML body of `expr`, without the `<math>` wrapper.
fn mathml(expr: &Expr) -> String {
    let doc = print_mathml(expr, None, &MathTheme::default());
    doc.strip_prefix(r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block">"#)
        .and_then(|d| d.strip_suffix("</math>"))
        .unwrap_or_else(|| panic!("not a block <math> document: {doc}"))
        .to_string()
}

// ---- parsing ----

#[test]
fn a_unit_after_a_number_is_a_factor_in_both_modes() {
    for input in ["30deg", "30 deg", "30°", "30 °"] {
        for mode in [InputMode::Character, InputMode::Word] {
            assert_eq!(typed(input, mode), mul(vec![int(30), deg()]), "{input}");
        }
    }
    for mode in [InputMode::Character, InputMode::Word] {
        assert_eq!(typed("3rad", mode), mul(vec![int(3), rad()]));
        assert_eq!(
            typed("(360+180)deg", mode),
            mul(vec![add(vec![int(360), int(180)]), deg()])
        );
    }
    assert_eq!(
        print_canonical(&character("1.5°")),
        "1.5*deg",
        "a decimal takes the unit too"
    );
}

#[test]
fn character_mode_splits_a_letter_run_around_the_unit() {
    assert_eq!(character("xdeg"), mul(vec![x(), deg()]));
    assert_eq!(character("2xdeg"), mul(vec![int(2), x(), deg()]));
    assert_eq!(character("x°"), mul(vec![x(), deg()]));
    assert_eq!(
        character("pi/6 rad"),
        mul(vec![div(sym("pi"), int(6)), rad()])
    );
    // An explicit product of the letters is still three names.
    assert_eq!(character("d*e*g"), mul(vec![sym("d"), sym("e"), sym("g")]));
}

#[test]
fn word_mode_reads_a_letter_run_as_one_name() {
    assert_eq!(word("xdeg"), sym("xdeg"));
    assert_eq!(word("x deg"), mul(vec![x(), deg()]));
    assert_eq!(word("x°"), mul(vec![x(), deg()]));
    assert_eq!(word("deg"), deg());
    assert_eq!(word("rad"), rad());
}

#[test]
fn the_unit_names_are_known_names_in_character_mode() {
    let user = UserNames::new();
    for name in ["deg", "rad"] {
        let parts = split_character_mode(name, &user);
        assert_eq!(parts.len(), 1, "{name}");
        assert_eq!(parts[0], 0..name.len(), "{name}");
    }
}

#[test]
fn the_unit_names_are_reserved() {
    let ctx = ParseContext::default();
    for name in ["deg", "rad"] {
        let e = parse_err(&format!("{name} := 1"), &ctx);
        assert_eq!(e.kind, ParseErrorKind::ReservedName, "{name}");
        assert_eq!(e.span, 0..name.len(), "{name}");
        let e = parse_err(&format!("f({name}) := 1"), &ctx);
        assert_eq!(
            e.kind,
            ParseErrorKind::ReservedName,
            "{name} as a parameter"
        );
        assert_eq!(e.span, 2..2 + name.len(), "{name} as a parameter");
    }
}

#[test]
fn the_units_are_not_free_variables() {
    let e = character("x + 30deg + 2rad + y°");
    let names: Vec<String> = free_variable_names(&e)
        .into_iter()
        .map(|n| n.as_str().to_owned())
        .collect();
    assert_eq!(names, ["x", "y"]);
}

// ---- canonical text ----

#[test]
fn the_canonical_text_is_ascii_and_round_trips() {
    for (text, expr) in [
        ("30*deg", mul(vec![int(30), deg()])),
        ("2*rad", mul(vec![int(2), rad()])),
        ("x*deg", mul(vec![x(), deg()])),
    ] {
        assert_eq!(canonical(text), expr, "{text}");
        assert_eq!(print_canonical(&expr), text);
    }
    assert_eq!(print_canonical(&character("30°")), "30*deg");
}

// ---- display ----

#[test]
fn latex_shows_the_degree_sign_after_the_last_factor_of_a_product() {
    assert_eq!(print_latex(&canonical("30*deg")), r"30{}^{\circ}");
    assert_eq!(print_latex(&canonical("x*deg")), r"x{}^{\circ}");
    // The empty base keeps a power in front from becoming a double superscript.
    assert_eq!(print_latex(&canonical("x^2*deg")), r"x^{2}{}^{\circ}");
}

#[test]
fn latex_shows_the_word_when_the_unit_is_not_the_last_factor_or_stands_alone() {
    assert_eq!(print_latex(&canonical("deg*x")), r"\mathrm{deg} \cdot x");
    assert_eq!(print_latex(&canonical("deg")), r"\mathrm{deg}");
    assert_eq!(print_latex(&canonical("deg^2")), r"\mathrm{deg}^{2}");
    assert_eq!(print_latex(&canonical("1/deg")), r"\frac{1}{\mathrm{deg}}");
}

#[test]
fn latex_shows_rad_as_a_word_after_a_thin_space() {
    assert_eq!(print_latex(&canonical("rad")), r"\mathrm{rad}");
    assert_eq!(print_latex(&canonical("3*rad")), r"3\,\mathrm{rad}");
    assert_eq!(print_latex(&canonical("x*rad")), r"x\,\mathrm{rad}");
}

#[test]
fn mathml_shows_the_degree_sign_after_the_last_factor_of_a_product() {
    assert_eq!(
        mathml(&canonical("30*deg")),
        "<mrow><mn>30</mn><mo>°</mo></mrow>"
    );
    assert_eq!(
        mathml(&canonical("x*deg")),
        "<mrow><mi>x</mi><mo>°</mo></mrow>"
    );
}

#[test]
fn mathml_shows_the_words_elsewhere() {
    assert_eq!(mathml(&canonical("deg")), "<mi>deg</mi>");
    assert_eq!(mathml(&canonical("rad")), "<mi>rad</mi>");
    assert_eq!(
        mathml(&canonical("3*rad")),
        "<mrow><mn>3</mn><mo>&#x2062;</mo><mi>rad</mi></mrow>"
    );
    assert_eq!(
        mathml(&canonical("deg*x")),
        "<mrow><mi>deg</mi><mo>·</mo><mi>x</mi></mrow>"
    );
}
