//! Superscript powers `²` and `³` (input-syntax.md L3a, L3b). Character mode (the default)
//! unless a test says otherwise.

use acas_expr::build::*;
use acas_expr::lexer::{LexErrorKind, TokenKind, lex};
use acas_expr::parser::{Entries, ParseContext};

use acas_expr::{Expr, Head, Hint, ParseError, ParseErrorKind, print_canonical};

mod common;
use common::{parse_err, parse_ok, word_ctx, x, y};

fn p(input: &str) -> Expr {
    parse_ok(input, &ParseContext::default())
}

fn err(input: &str) -> ParseError {
    parse_err(input, &ParseContext::default())
}

fn sin(arg: Expr) -> Expr {
    func("sin", vec![arg])
}

// ---- L3a: the lexer reads `²` as `^` `2` ----

#[test]
fn l3a_lexer_expands_a_superscript_into_caret_and_digit() {
    let tokens = lex("x²").expect("lexes");
    let kinds: Vec<&TokenKind> = tokens.iter().map(|t| &t.kind).collect();
    assert_eq!(
        kinds,
        [
            &TokenKind::Name("x".into()),
            &TokenKind::Caret,
            &TokenKind::Int(2u32.into())
        ]
    );
    // Both synthetic tokens underline the superscript character (2 bytes in UTF-8).
    assert_eq!(tokens[1].span, 1..3);
    assert_eq!(tokens[2].span, 1..3);
}

#[test]
fn l3a_cube_lexes_as_three() {
    let tokens = lex("y³").expect("lexes");
    assert_eq!(tokens[2].kind, TokenKind::Int(3u32.into()));
    assert_eq!(tokens[2].span, 1..3);
}

// ---- L3a: every rule for `^` applies ----

#[test]
fn l3a_square_and_cube() {
    assert_eq!(p("x²"), pow(x(), int(2)));
    assert_eq!(p("x³"), pow(x(), int(3)));
    assert_eq!(p("2²"), pow(int(2), int(2)));
    assert_eq!(p("x ²"), pow(x(), int(2)));
}

#[test]
fn l3a_same_tree_as_caret() {
    for (sup, caret) in [
        ("2x³", "2x^3"),
        ("x²y", "x^2y"),
        ("-x²", "-x^2"),
        ("(x+1)²", "(x+1)^2"),
        ("sin(x)²", "sin(x)^2"),
        ("x!²", "x!^2"),
        ("x^2²", "x^2^2"),
        ("x²+y³-1", "x^2+y^3-1"),
        ("1/x²", "1/x^2"),
    ] {
        assert_eq!(p(sup), p(caret), "{sup} vs {caret}");
    }
}

#[test]
fn l3a_examples_as_trees() {
    assert_eq!(p("x²y"), mul(vec![pow(x(), int(2)), y()]));
    assert_eq!(p("-x²"), neg(pow(x(), int(2))));
    assert_eq!(p("sin(x)²"), pow(sin(x()), int(2)));
}

#[test]
fn l3a_word_mode_too() {
    assert_eq!(parse_ok("rate²", &word_ctx()), pow(sym("rate"), int(2)));
}

#[test]
fn l3a_canonical_text_uses_caret() {
    assert_eq!(print_canonical(&p("2x²")), "2*x^2");
}

#[test]
fn l3a_power_after_simple_argument_is_the_f2a_error() {
    let e = err("sin x²");
    assert_eq!(e.kind, ParseErrorKind::AmbiguousArgument);
    assert_eq!(e.span, 0..7);
    assert_eq!(
        e.hint,
        Some(Hint::WriteEither("sin(x²)".into(), "sin(x)²".into()))
    );
}

#[test]
fn l3a_relation_operand_as_for_caret() {
    // #4: x = 3. Squaring an equation works as with `^2` (R2); a `<` cannot be squared.
    let mut entries = Entries::new();
    entries.insert(4, eq(x(), int(3)));
    entries.insert(5, node(Head::Lt, vec![x(), int(4)]));
    let ctx = ParseContext {
        entries: &entries,
        ..Default::default()
    };
    assert_eq!(parse_ok("#4²", &ctx), parse_ok("#4^2", &ctx));
    let e = parse_err("#5²", &ctx);
    assert_eq!(e.kind, ParseErrorKind::RelationOperand);
    assert_eq!(e.span, 0..2);
}

// ---- errors ----

#[test]
fn l3a_superscript_needs_a_base() {
    for input in ["²", "x+²", "(²)"] {
        assert_eq!(err(input).kind, ParseErrorKind::UnexpectedToken, "{input}");
    }
    assert_eq!(err("x^²").kind, ParseErrorKind::UnexpectedToken);
}

#[test]
fn l3b_superscript_followed_by_a_power_or_bang_is_ambiguous() {
    for (input, span) in [
        ("x²³", 1..5),
        ("x²²", 1..5),
        ("x²^3", 1..4),
        ("x²!", 1..4),
        ("x² ³", 1..6),
        ("x² ^3", 1..5),
    ] {
        let e = err(input);
        assert_eq!(
            e.kind,
            ParseErrorKind::Lex(LexErrorKind::AmbiguousSuperscript),
            "{input}"
        );
        assert_eq!(e.span, span, "{input}");
        assert_eq!(e.hint, None, "{input}");
    }
}

#[test]
fn l3b_a_superscript_followed_by_anything_else_is_fine() {
    assert_eq!(p("x² + 1"), p("x^2 + 1"));
    assert_eq!(p("x²(x+1)"), p("x^2(x+1)"));
}

#[test]
fn l3b_other_superscripts_are_unexpected() {
    for (input, c) in [("x¹", '¹'), ("x⁴", '⁴'), ("xⁿ", 'ⁿ'), ("x⁰", '⁰')] {
        assert_eq!(
            err(input).kind,
            ParseErrorKind::Lex(LexErrorKind::UnexpectedChar(c)),
            "{input}"
        );
    }
}
