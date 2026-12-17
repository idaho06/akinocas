//! Arbitrary constants: `@` followed by ASCII digits is one name in both input modes. It is
//! never split, it prints as typed, and it is a valid name for files and settings.

use acas_expr::build::*;
use acas_expr::lexer::{LexErrorKind, TokenKind, lex};
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::{Expr, Name, free_variables, is_valid_name, print_canonical, print_latex};

fn kinds(input: &str) -> Vec<TokenKind> {
    lex(input, 10)
        .unwrap_or_else(|e| panic!("lex({input:?}, 10) failed: {e}"))
        .into_iter()
        .map(|t| t.kind)
        .collect()
}

fn name(s: &str) -> TokenKind {
    TokenKind::Name(s.to_string())
}

/// Parses `input` in character mode (the default) and in word mode; both must agree.
fn parse_both(input: &str) -> Expr {
    let character = parse(input, &ParseContext::default())
        .unwrap_or_else(|e| panic!("character mode, parse({input:?}): {e}"));
    let word = parse(
        input,
        &ParseContext {
            input_mode: InputMode::Word,
            ..Default::default()
        },
    )
    .unwrap_or_else(|e| panic!("word mode, parse({input:?}): {e}"));
    assert_eq!(character, word, "{input}: the two modes disagree");
    character
}

// ---- The lexer ----

#[test]
fn an_at_sign_and_digits_lex_as_one_name() {
    assert_eq!(kinds("@1"), vec![name("@1")]);
    assert_eq!(kinds("@23"), vec![name("@23")]);
    assert_eq!(kinds("@007"), vec![name("@007")]);
}

#[test]
fn the_name_stops_after_the_digits() {
    assert_eq!(kinds("@1x"), vec![name("@1"), name("x")]);
    // A `_` cannot continue the name or start another one.
    assert_eq!(
        lex("@1_2", 10).expect_err("@1_2").kind,
        LexErrorKind::UnexpectedChar('_')
    );
}

#[test]
fn an_at_sign_next_to_other_tokens() {
    assert_eq!(kinds("2@1"), vec![TokenKind::Int(2.into()), name("@1")]);
    assert_eq!(
        kinds("@1+@2"),
        vec![name("@1"), TokenKind::Plus, name("@2")]
    );
    assert_eq!(kinds("x@1"), vec![name("x"), name("@1")]);
}

#[test]
fn an_at_sign_without_digits_is_an_error() {
    assert_eq!(
        lex("@", 10).expect_err("a lone @").kind,
        LexErrorKind::UnexpectedChar('@')
    );
    let e = lex("@x", 10).expect_err("@ before a letter");
    assert_eq!(e.kind, LexErrorKind::UnexpectedChar('@'));
    assert_eq!(e.span, 0..1);
    assert!(lex("x@", 10).is_err());
}

// ---- Valid names ----

#[test]
fn arbitrary_constants_are_valid_names() {
    assert!(is_valid_name("@1"));
    assert!(is_valid_name("@23"));
    assert!(!is_valid_name("@"));
    assert!(!is_valid_name("@x"));
    assert!(!is_valid_name("@1x"));
    assert!(!is_valid_name("x@1"));
}

// ---- The parser ----

#[test]
fn a_lone_arbitrary_constant_is_a_symbol() {
    assert_eq!(parse_both("@1"), sym("@1"));
    assert_eq!(parse_both("@12"), sym("@12"));
}

#[test]
fn arbitrary_constants_in_arithmetic() {
    assert_eq!(parse_both("2@1"), mul(vec![int(2), sym("@1")]));
    assert_eq!(parse_both("@1+@2"), add(vec![sym("@1"), sym("@2")]));
    assert_eq!(parse_both("@1^2"), pow(sym("@1"), int(2)));
    assert_eq!(
        parse_both("1-2@1"),
        add(vec![int(1), neg(mul(vec![int(2), sym("@1")]))])
    );
}

#[test]
fn a_dependent_solution_reads_as_typed() {
    assert_eq!(parse_both("x = @1"), eq(sym("x"), sym("@1")));
    assert_eq!(
        parse_both("y = 27 - @1"),
        eq(sym("y"), add(vec![int(27), neg(sym("@1"))]))
    );
}

#[test]
fn character_mode_does_not_split_an_arbitrary_constant() {
    assert_eq!(
        parse("x@1", &ParseContext::default()).expect("parses"),
        mul(vec![sym("x"), sym("@1")])
    );
}

// ---- Printing and variables ----

#[test]
fn the_canonical_text_round_trips() {
    for text in ["@1", "2*@1", "@1 + @2", "x = @1", "y = 27 - @1"] {
        let e = parse_both(text);
        assert_eq!(print_canonical(&e), text);
        assert_eq!(parse_both(&print_canonical(&e)), e);
    }
}

#[test]
fn latex_keeps_the_at_sign_and_the_digits() {
    let latex = print_latex(&sym("@1"));
    assert!(latex.contains("@1"), "{latex}");
}

#[test]
fn an_arbitrary_constant_is_a_free_variable() {
    let free = free_variables(&parse_both("@1 + x"));
    let names: Vec<&str> = free.iter().map(Name::as_str).collect();
    assert_eq!(names, ["@1", "x"]);
}

#[cfg(feature = "serde")]
#[test]
fn an_arbitrary_constant_survives_serde() {
    let e = parse_both("x = @1");
    let json = serde_json::to_string(&e).expect("serializes");
    assert_eq!(json, "\"x = @1\"");
    let back: Expr = serde_json::from_str(&json).expect("reads back");
    assert_eq!(back, e);
}
