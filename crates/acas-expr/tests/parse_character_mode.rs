//! Character mode and known names (input-syntax.md N1–N6, §3 table; implementation-plan P1.6).
//!
//! Function names are only checked through `split_character_mode` here: applying them (F1, F2)
//! is P1.7. Definitions (`:=`, N7) are P1.7 as well.

use acas_expr::build::*;
use acas_expr::names::{
    BUILTIN_FUNCTIONS, CHARACTER_MODE_GREEK, GREEK_NAMES, UserName, UserNames,
    is_character_mode_name, split_character_mode,
};
use acas_expr::parser::{ImplicitMul, InputMode, ParseContext, parse};
use acas_expr::{Expr, ParseErrorKind, is_normal_form};

/// Splits `word` in character mode and returns the parts as text.
fn split<'a>(word: &'a str, user: &UserNames) -> Vec<&'a str> {
    split_character_mode(word, user)
        .into_iter()
        .map(|r| &word[r])
        .collect()
}

fn none() -> UserNames {
    UserNames::new()
}

fn with_user(names: &[(&str, UserName)]) -> UserNames {
    let mut u = UserNames::new();
    for (n, k) in names {
        u.define(*n, *k);
    }
    u
}

fn char_ctx(user: UserNames) -> ParseContext {
    ParseContext {
        user_names: user,
        ..Default::default()
    }
}

fn word_ctx() -> ParseContext {
    ParseContext {
        input_mode: InputMode::Word,
        ..Default::default()
    }
}

fn parse_ok(input: &str, ctx: &ParseContext) -> Expr {
    let e = parse(input, ctx).unwrap_or_else(|err| panic!("parse({input:?}) failed: {err}"));
    assert!(
        is_normal_form(&e),
        "parse({input:?}) not in normal form: {e:?}"
    );
    e
}

/// Character mode (the default), no user names.
fn c(input: &str) -> Expr {
    parse_ok(input, &char_ctx(none()))
}

/// Word mode.
fn w(input: &str) -> Expr {
    parse_ok(input, &word_ctx())
}

fn x() -> Expr {
    sym("x")
}
fn y() -> Expr {
    sym("y")
}

// ---- known-name tables ----

#[test]
fn character_mode_is_the_default() {
    assert_eq!(ParseContext::default().input_mode, InputMode::Character);
}

#[test]
fn known_names_in_character_mode() {
    let u = with_user(&[("ab", UserName::Variable)]);
    for name in [
        "sin", "sinh", "max", "taylor", "pi", "e", "inf", "alpha", "mu", "omega", "ab",
    ] {
        assert!(is_character_mode_name(name, &u), "{name}");
    }
    for name in [
        "xi", "nu", "eta", "lambda", "rho", "x", "abc", "arcsin", "Si",
    ] {
        assert!(!is_character_mode_name(name, &u), "{name}");
    }
}

#[test]
fn greek_tables() {
    assert_eq!(GREEK_NAMES.len(), 24);
    assert_eq!(CHARACTER_MODE_GREEK.len(), 12);
    assert!(CHARACTER_MODE_GREEK.iter().all(|g| GREEK_NAMES.contains(g)));
    assert_eq!(BUILTIN_FUNCTIONS.len(), 39);
}

// ---- N2: longest match against known names ----

#[test]
fn n2_unknown_letters_are_single_variables() {
    assert_eq!(split("xy", &none()), ["x", "y"]);
    assert_eq!(split("abc", &none()), ["a", "b", "c"]);
}

#[test]
fn n2_known_names_are_matched() {
    assert_eq!(split("pix", &none()), ["pi", "x"]);
    assert_eq!(split("alphabeta", &none()), ["alpha", "beta"]);
    assert_eq!(split("mutau", &none()), ["mu", "tau"]);
    assert_eq!(split("pie", &none()), ["pi", "e"]);
    assert_eq!(split("infx", &none()), ["inf", "x"]);
    assert_eq!(split("ex", &none()), ["e", "x"]);
}

#[test]
fn n2_longest_match_wins() {
    // §3 table row 5
    assert_eq!(split("sinhx", &none()), ["sinh", "x"]);
    assert_eq!(split("sinx", &none()), ["sin", "x"]);
    assert_eq!(split("exp", &none()), ["exp"]);
    assert_eq!(split("asinx", &none()), ["asin", "x"]);
}

#[test]
fn n2_known_name_after_variables() {
    // §3 table row 8 (the split; applying sin is P1.7)
    assert_eq!(split("xsin", &none()), ["x", "sin"]);
    assert_eq!(split("ypi", &none()), ["y", "pi"]);
}

#[test]
fn n2_user_names_are_known() {
    // §3 table row 6
    let u = with_user(&[("ab", UserName::Variable)]);
    assert_eq!(split("abc", &u), ["ab", "c"]);
    let f = with_user(&[("rate", UserName::Function { arity: 1 })]);
    assert_eq!(split("2", &f), ["2"]);
    assert_eq!(split("ratex", &f), ["rate", "x"]);
}

#[test]
fn n2_unicode_greek_letters_are_single_letters() {
    assert_eq!(split("αβ", &none()), ["α", "β"]);
    assert_eq!(split("πr", &none()), ["π", "r"]);
}

// ---- N3: names with `_` are never split ----

#[test]
fn n3_underscore_names_are_whole() {
    assert_eq!(split("v_0", &none()), ["v_0"]);
    assert_eq!(split("my_rate", &none()), ["my_rate"]);
    assert_eq!(split("xy_1", &none()), ["xy_1"]);
}

// ---- N4: digits after letters are a number factor ----

#[test]
fn n4_digits_are_a_separate_factor() {
    assert_eq!(split("x2", &none()), ["x", "2"]);
    assert_eq!(split("x2y", &none()), ["x", "2", "y"]);
    assert_eq!(split("x12", &none()), ["x", "12"]);
}

#[test]
fn n4_user_names_may_contain_digits() {
    let u = with_user(&[("x2", UserName::Variable)]);
    assert_eq!(split("x2y", &u), ["x2", "y"]);
}

// ---- spans ----

#[test]
fn split_returns_byte_ranges() {
    assert_eq!(split_character_mode("pix", &none()), vec![0..2, 2..3]);
    assert_eq!(split_character_mode("αx", &none()), vec![0..2, 2..3]);
    assert_eq!(split_character_mode("x12", &none()), vec![0..1, 1..3]);
}

// ---- parsing in character mode (§3 table) ----

#[test]
fn table_rows_in_character_mode() {
    assert_eq!(c("2xy"), mul(vec![int(2), x(), y()])); // row 1
    assert_eq!(c("x y"), mul(vec![x(), y()])); // row 2
    assert_eq!(c("pix"), mul(vec![sym("pi"), x()])); // row 3
    assert_eq!(c("alphabeta"), mul(vec![sym("alpha"), sym("beta")])); // row 4
    assert_eq!(c("v_0 t"), mul(vec![sym("v_0"), sym("t")])); // row 7
}

#[test]
fn row6_user_defined_name() {
    let ctx = char_ctx(with_user(&[("ab", UserName::Variable)]));
    assert_eq!(parse_ok("abc", &ctx), mul(vec![sym("ab"), sym("c")]));
    assert_eq!(c("abc"), mul(vec![sym("a"), sym("b"), sym("c")]));
}

#[test]
fn greek_names_in_character_mode() {
    // N6
    assert_eq!(c("2tau"), mul(vec![int(2), sym("tau")]));
    assert_eq!(c("mu"), sym("mu"));
    assert_eq!(c("2xi"), mul(vec![int(2), x(), sym("i")]));
}

#[test]
fn digits_after_letters_multiply() {
    // N4: x2 = x·2
    assert_eq!(c("x2"), mul(vec![x(), int(2)]));
    assert_eq!(c("x2y"), mul(vec![x(), int(2), y()]));
}

#[test]
fn power_applies_to_the_last_part_only() {
    assert_eq!(c("xy^2"), mul(vec![x(), pow(y(), int(2))]));
    assert_eq!(
        c("2pir^2"),
        mul(vec![int(2), sym("pi"), pow(sym("r"), int(2))])
    );
}

#[test]
fn split_parts_are_implicit_factors_for_division() {
    // C2 example and §6 table row 4
    assert_eq!(c("2xy/3"), div(mul(vec![int(2), x(), y()]), int(3)));
    assert_eq!(c("a/bc"), mul(vec![div(sym("a"), sym("b")), sym("c")]));
    let tight = ParseContext {
        implicit_mul: ImplicitMul::Tight,
        ..Default::default()
    };
    assert_eq!(
        parse_ok("a/bc", &tight),
        div(sym("a"), mul(vec![sym("b"), sym("c")]))
    );
}

#[test]
fn unicode_greek_letters_split() {
    // N6a: stored by name
    assert_eq!(c("2πr"), mul(vec![int(2), sym("pi"), sym("r")]));
    assert_eq!(c("αβ"), mul(vec![sym("alpha"), sym("beta")]));
}

#[test]
fn errors_point_into_the_original_input() {
    let e = parse("xy)", &char_ctx(none())).expect_err("stray )");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 2..3);
}

// ---- N1: word mode keeps runs whole ----

#[test]
fn word_mode_keeps_names_whole() {
    assert_eq!(w("2xy"), mul(vec![int(2), sym("xy")])); // row 1
    assert_eq!(w("pix"), sym("pix")); // row 3
    assert_eq!(w("alphabeta"), sym("alphabeta")); // row 4
    assert_eq!(w("x2"), sym("x2"));
    assert_eq!(w("xi"), sym("xi"));
}
