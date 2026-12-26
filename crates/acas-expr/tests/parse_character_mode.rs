//! Character mode and known names.
//!
//! Function names are only checked through `split_character_mode` here; definitions (`:=`)
//! are parsed in word mode.

use acas_expr::build::*;
use acas_expr::names::{
    BUILTIN_FUNCTIONS, CHARACTER_MODE_GREEK, GREEK_NAMES, UserName, UserNames,
    is_character_mode_name, split_character_mode,
};
use acas_expr::parser::{ImplicitMul, InputMode, ParseContext, parse};
use acas_expr::{Expr, ParseErrorKind};

mod common;
use common::{leak, parse_ok, user_names, word_ctx, x, y};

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
    user_names(names)
}

fn char_ctx(user: UserNames) -> ParseContext<'static> {
    ParseContext {
        user_names: leak(user),
        ..Default::default()
    }
}

/// Character mode (the default), no user names.
fn c(input: &str) -> Expr {
    parse_ok(input, &char_ctx(none()))
}

/// Word mode.
fn w(input: &str) -> Expr {
    parse_ok(input, &word_ctx())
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
        "sin", "sinh", "max", "taylor", "pi", "e", "inf", "alpha", "mu", "omega", "ab", "Si",
        "Zeta", "lambda",
    ] {
        assert!(is_character_mode_name(name, &u), "{name}");
    }
    for name in [
        "xi", "nu", "eta", "chi", "psi", "zeta", "rho", "x", "abc", "sen", "tg", "Sx", "si",
    ] {
        assert!(!is_character_mode_name(name, &u), "{name}");
    }
}

#[test]
fn greek_tables() {
    assert_eq!(GREEK_NAMES.len(), 24);
    assert_eq!(CHARACTER_MODE_GREEK.len(), 13);
    assert!(CHARACTER_MODE_GREEK.iter().all(|g| GREEK_NAMES.contains(g)));
    assert_eq!(BUILTIN_FUNCTIONS.len(), 53);
}

// ---- Longest match against known names ----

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
    assert_eq!(split("sinhx", &none()), ["sinh", "x"]);
    assert_eq!(split("sinx", &none()), ["sin", "x"]);
    assert_eq!(split("exp", &none()), ["exp"]);
    assert_eq!(split("asinx", &none()), ["asin", "x"]);
}

#[test]
fn n2_known_name_after_variables() {
    // the split case
    assert_eq!(split("xsin", &none()), ["x", "sin"]);
    assert_eq!(split("ypi", &none()), ["y", "pi"]);
}

#[test]
fn n2_user_names_are_known() {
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

// ---- Names with `_` are never split ----

#[test]
fn n3_underscore_names_are_whole() {
    assert_eq!(split("v_0", &none()), ["v_0"]);
    assert_eq!(split("my_rate", &none()), ["my_rate"]);
    assert_eq!(split("xy_1", &none()), ["xy_1"]);
}

// ---- Digits after letters are a number factor ----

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

// ---- parsing in character mode ----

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
    assert_eq!(c("2tau"), mul(vec![int(2), sym("tau")]));
    assert_eq!(c("mu"), sym("mu"));
    assert_eq!(c("2xi"), mul(vec![int(2), x(), sym("i")]));
}

#[test]
fn n6_greek_names_outside_the_twelve_are_not_split_out() {
    // `chi` is one of them (and also a built-in function): not a known name in character
    // mode, so `2chi` = 2·c·h·i and `chix` = c·h·i·x.
    assert!(!is_character_mode_name("chi", &none()));
    assert_eq!(split("chi", &none()), ["c", "h", "i"]);
    assert_eq!(split("2chi", &none()), ["2", "c", "h", "i"]);
    assert_eq!(split("chix", &none()), ["c", "h", "i", "x"]);
    assert_eq!(c("2chi"), mul(vec![int(2), sym("c"), sym("h"), sym("i")]));
    assert_eq!(c("2chi"), c("2*c*h*i"));
    assert_eq!(c("chix"), c("c*h*i*x"));
    // `step` is not a Greek name: it stays a known name in character mode.
    assert!(is_character_mode_name("step", &none()));
    assert_eq!(split("stepx", &none()), ["step", "x"]);
}

#[test]
fn n6_chi_before_a_paren_is_the_call_in_character_mode_too() {
    // Before `(` the name stays whole, so `chi(1, x, 3)` is the function call in character
    // mode exactly as in word mode, with or without a space before `(` (as `sin (2)`).
    assert_eq!(c("chi(1,x,3)"), func("chi", vec![int(1), x(), int(3)]));
    assert_eq!(c("chi(1,x,3)"), w("chi(1,x,3)"));
    assert_eq!(c("chi (1,x,3)"), func("chi", vec![int(1), x(), int(3)]));
    assert_eq!(c("chi(1,2,3)"), func("chi", vec![int(1), int(2), int(3)]));
    // A wrong argument count is the ArgumentCount error in both modes.
    let ctx = char_ctx(none());
    for input in ["chi(x)", "chi(1,x)"] {
        let err = parse(input, &ctx).unwrap_err();
        assert!(
            matches!(err.kind, ParseErrorKind::ArgumentCount { .. }),
            "{input}: {err:?}"
        );
        assert_eq!(err.kind, parse(input, &word_ctx()).unwrap_err().kind);
    }
    // Anywhere else the letters split: `chi` alone, `2chi` and `chix` are products.
    assert_eq!(c("chi"), mul(vec![sym("c"), sym("h"), sym("i")]));
    assert_eq!(c("2chi"), mul(vec![int(2), sym("c"), sym("h"), sym("i")]));
    assert_eq!(c("chix"), mul(vec![sym("c"), sym("h"), sym("i"), x()]));
    // Word mode is unchanged.
    assert_eq!(w("chi"), sym("chi"));
    assert_eq!(w("2chi"), mul(vec![int(2), sym("chi")]));
}

#[test]
fn word_mode_keeps_chi_whole() {
    assert_eq!(w("chi"), sym("chi"));
    assert_eq!(w("2chi"), mul(vec![int(2), sym("chi")]));
    assert_eq!(w("chi(1,2,3)"), func("chi", vec![int(1), int(2), int(3)]));
}

#[test]
fn digits_after_letters_multiply() {
    // X2 = x·2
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
    // the juxtaposed product binds before `/`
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
    // Stored by name
    assert_eq!(c("2πr"), mul(vec![int(2), sym("pi"), sym("r")]));
    assert_eq!(c("αβ"), mul(vec![sym("alpha"), sym("beta")]));
}

#[test]
fn errors_point_into_the_original_input() {
    let e = parse("xy)", &char_ctx(none())).expect_err("stray )");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 2..3);
}

// ---- Word mode keeps runs whole ----

#[test]
fn word_mode_keeps_names_whole() {
    assert_eq!(w("2xy"), mul(vec![int(2), sym("xy")])); // row 1
    assert_eq!(w("pix"), sym("pix")); // row 3
    assert_eq!(w("alphabeta"), sym("alphabeta")); // row 4
    assert_eq!(w("x2"), sym("x2"));
    assert_eq!(w("xi"), sym("xi"));
}

#[test]
fn lambda_is_one_name() {
    assert_eq!(c("2lambda"), c("2*λ"));
    assert_eq!(split("lambdax", &none()), ["lambda", "x"]);
    let e = c("lambda^2 - 1");
    assert_eq!(
        acas_expr::parse_canonical(&acas_expr::print_canonical(&e)),
        Ok(e)
    );
}
