//! The `.` between two operands is the product, as `*` is: it is no decimal point when no digit
//! follows it, and a number's own point is unchanged. After a number the dot is the product
//! only with a space before it.

use acas_expr::build::*;
use acas_expr::lexer::LexErrorKind;
use acas_expr::parser::{InputMode, ParseContext};
use acas_expr::{Expr, ParseError, ParseErrorKind};

mod common;
use common::{parse_err, parse_ok, word_ctx};

fn p(input: &str) -> Expr {
    parse_ok(input, &word_ctx())
}

fn err(input: &str) -> ParseError {
    parse_err(input, &word_ctx())
}

#[test]
fn a_dot_between_names_is_a_product() {
    assert_eq!(p("m.m"), p("m*m"));
    assert_eq!(p("a.b.c"), p("a*b*c"));
    assert_eq!(p("a. b"), p("a*b"));
    assert_eq!(p("a .b"), p("a*b"));
}

#[test]
fn a_dot_between_matrices_and_parentheses_is_a_product() {
    assert_eq!(
        p("[[1, 2], [3, 4]].[[0, 1], [1, 0]]"),
        p("[[1, 2], [3, 4]]*[[0, 1], [1, 0]]")
    );
    assert_eq!(p("(a+b).(c+d)"), p("(a+b)*(c+d)"));
    assert_eq!(p("m.[1, 2]"), p("m*[1, 2]"));
}

#[test]
fn the_dot_binds_like_the_star() {
    assert_eq!(p("a.b^2"), p("a*b^2"));
    assert_eq!(p("a+b.c"), p("a+b*c"));
    assert_eq!(p("a/b.c"), p("a/b*c"));
}

#[test]
fn the_dot_also_works_in_character_mode() {
    let ctx = ParseContext {
        input_mode: InputMode::Character,
        ..Default::default()
    };
    assert_eq!(parse_ok("m.m", &ctx), parse_ok("m*m", &ctx));
}

#[test]
fn a_decimal_point_is_unchanged() {
    assert_eq!(p("1.5"), dec(15, -1));
    assert_eq!(p(".5"), dec(5, -1));
    assert_eq!(p("2*.5"), p("2*0.5"));
}

#[test]
fn a_dot_after_a_number_and_a_space_is_a_product() {
    assert_eq!(p("2 . [1, 2]"), p("2*[1, 2]"));
    assert_eq!(p("2.5 . [1, 2]"), p("2.5*[1, 2]"));
    assert_eq!(p("2 . x"), p("2*x"));
    assert_eq!(p("2 .  x"), p("2*x"));
    assert_eq!(
        p("[[1, 2], [3, 4]]^-1 . [5, 6]"),
        p("[[1, 2], [3, 4]]^-1*[5, 6]")
    );
}

#[test]
fn a_dot_touching_a_number_is_no_product() {
    for input in ["2.[1, 2]", "2.5.[1, 2]", "2. [1, 2]", "2.x"] {
        assert_eq!(
            err(input).kind,
            ParseErrorKind::Lex(LexErrorKind::BadNumber),
            "{input}"
        );
    }
}

#[test]
fn a_space_dot_digit_is_still_a_decimal_point() {
    assert_eq!(p("2 .5"), p("2*0.5"));
}

#[test]
fn a_dot_that_is_neither_still_fails() {
    for input in ["1.", "1.x", ".", ".a", "a.", "2.[1, 2]"] {
        parse_err(input, &word_ctx());
    }
    assert_eq!(
        err("1.x").kind,
        ParseErrorKind::Lex(LexErrorKind::BadNumber)
    );
}

#[test]
fn a_dot_after_a_superscript_power_is_a_product() {
    // A superscript holds no decimal point, so the dot after it cannot be one.
    assert_eq!(p("m².v"), p("m^2*v"));
    assert_eq!(p("m³. v"), p("m^3*v"));
    assert_eq!(p("m².(a+b)"), p("m^2*(a+b)"));
    assert_eq!(p("m².[1, 2]"), p("m^2*[1, 2]"));
    let ctx = ParseContext::default();
    assert_eq!(parse_ok("m².v", &ctx), parse_ok("m^2*v", &ctx));
}

#[test]
fn a_dot_after_a_typed_exponent_is_no_product() {
    for input in ["m^2.v", "m^-1.v", "x^2."] {
        assert_eq!(
            err(input).kind,
            ParseErrorKind::Lex(LexErrorKind::BadNumber),
            "{input}"
        );
    }
}
