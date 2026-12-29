//! The postfix double factorial `n!!`: two adjacent marks are one operator, distinct from the
//! factorial of a factorial `(n!)!`, and every nesting of the two prints back as itself.

use acas_expr::parser::{InputMode, ParseContext};
use acas_expr::{MathTheme, print_canonical, print_latex, print_mathml};

mod common;
use common::{parse_err, parse_ok, word_ctx};

fn char_ctx() -> ParseContext<'static> {
    ParseContext {
        input_mode: InputMode::Character,
        ..Default::default()
    }
}

#[test]
fn every_nesting_prints_back_as_itself() {
    for text in [
        "n!!",
        "(n!)!",
        "(n!!)!",
        "(n!)!!",
        "(n!!)!!",
        "((n!)!)!",
        "4!!",
        "(n + 1)!!",
        "n!!^2",
        "(x^2)!!",
    ] {
        for ctx in [word_ctx(), char_ctx()] {
            assert_eq!(print_canonical(&parse_ok(text, &ctx)), text);
        }
    }
}

#[test]
fn two_adjacent_marks_are_not_two_factorials() {
    let ctx = word_ctx();
    assert_ne!(parse_ok("n!!", &ctx), parse_ok("(n!)!", &ctx));
    // A space keeps the marks apart.
    assert_eq!(parse_ok("n! !", &ctx), parse_ok("(n!)!", &ctx));
}

#[test]
fn three_adjacent_marks_are_refused() {
    let error = parse_err("n!!!", &word_ctx());
    assert!(error.to_string().contains("parentheses"), "{error}");
    parse_err("n!!!!", &word_ctx());
}

#[test]
fn a_relation_after_the_marks_is_an_equation() {
    let ctx = word_ctx();
    assert_eq!(print_canonical(&parse_ok("x!! = 1", &ctx)), "x!! = 1");
    assert_eq!(print_canonical(&parse_ok("x!=1", &ctx)), "x! = 1");
}

#[test]
fn the_rendered_forms_keep_the_two_apart() {
    let ctx = word_ctx();
    let double = parse_ok("n!!", &ctx);
    let twice = parse_ok("(n!)!", &ctx);
    assert_eq!(print_latex(&double), "n!!");
    assert_ne!(print_latex(&twice), "n!!");
    assert_ne!(
        print_mathml(&double, None, &MathTheme::default()),
        print_mathml(&twice, None, &MathTheme::default())
    );
}

#[test]
fn the_double_mark_sits_against_its_operand() {
    // A two-character operator has no entry in the operator dictionary of a renderer, which
    // then gives it the space of a binary operator.
    let mathml = print_mathml(&parse_ok("n!!", &word_ctx()), None, &MathTheme::default());
    assert!(
        mathml.contains(r#"<mo lspace="0" rspace="0">!!</mo>"#),
        "{mathml}"
    );
}
