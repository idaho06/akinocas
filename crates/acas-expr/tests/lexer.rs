//! Lexer tokens and spans.

use acas_expr::lexer::{LexError, LexErrorKind, Token, TokenKind, lex};
use num_bigint::BigInt;

use TokenKind::*;

fn kinds(input: &str) -> Vec<TokenKind> {
    lex(input, 10)
        .unwrap_or_else(|e| panic!("lex({input:?}, 10) failed: {e}"))
        .into_iter()
        .map(|t| t.kind)
        .collect()
}

fn int(n: u64) -> TokenKind {
    Int(BigInt::from(n))
}

fn dec(mantissa: u64, exp10: i32) -> TokenKind {
    Decimal(acas_expr::Decimal {
        mantissa: BigInt::from(mantissa),
        exp10,
    })
}

fn name(s: &str) -> TokenKind {
    Name(s.to_string())
}

fn err(input: &str) -> LexError {
    match lex(input, 10) {
        Ok(tokens) => panic!("lex({input:?}, 10) should fail, got {tokens:?}"),
        Err(e) => e,
    }
}

// ---- Whitespace ----

#[test]
fn l1_empty_and_blank_input_give_no_tokens() {
    assert_eq!(kinds(""), vec![]);
    assert_eq!(kinds("   \t "), vec![]);
}

#[test]
fn l1_whitespace_separates_tokens() {
    assert_eq!(kinds("x y"), vec![name("x"), name("y")]);
    assert_eq!(kinds("2 3"), vec![int(2), int(3)]);
}

#[test]
fn l1_space_before_flag() {
    let tokens = lex(" 2x  y*z", 10).expect("lexes");
    let flags: Vec<bool> = tokens.iter().map(|t| t.space_before).collect();
    // first token: always false; "x" follows "2" directly; "y" after spaces; "*" and "z" tight
    assert_eq!(flags, vec![false, false, true, false, false]);
}

// ---- Numbers ----

#[test]
fn l2_integers() {
    assert_eq!(kinds("0"), vec![int(0)]);
    assert_eq!(kinds("123"), vec![int(123)]);
    assert_eq!(
        kinds("123456789012345678901234567890"),
        vec![Int("123456789012345678901234567890"
            .parse::<BigInt>()
            .expect("big"))]
    );
}

#[test]
fn l2_decimals_are_kept_as_typed() {
    assert_eq!(kinds("1.5"), vec![dec(15, -1)]);
    assert_eq!(kinds(".5"), vec![dec(5, -1)]);
    assert_eq!(kinds("1.50"), vec![dec(150, -2)]);
    assert_eq!(kinds("0.1"), vec![dec(1, -1)]);
    assert_eq!(kinds("10.25"), vec![dec(1025, -2)]);
}

#[test]
fn l2_scientific_notation() {
    assert_eq!(kinds("2e3"), vec![dec(2, 3)]);
    assert_eq!(kinds("2e+3"), vec![dec(2, 3)]);
    assert_eq!(kinds("1.5e3"), vec![dec(15, 2)]);
    assert_eq!(kinds("1.5e-3"), vec![dec(15, -4)]);
    assert_eq!(kinds(".5e2"), vec![dec(5, 1)]);
}

#[test]
fn l2_e_without_exponent_digits_is_a_name() {
    assert_eq!(kinds("2e"), vec![int(2), name("e")]);
    assert_eq!(kinds("2ex"), vec![int(2), name("ex")]);
    assert_eq!(kinds("2e-x"), vec![int(2), name("e"), Minus, name("x")]);
    assert_eq!(kinds("2 e 3"), vec![int(2), name("e"), int(3)]);
    assert_eq!(kinds("2E3"), vec![int(2), name("E3")]);
}

#[test]
fn l2_scientific_number_then_name() {
    assert_eq!(kinds("2e3x"), vec![dec(2, 3), name("x")]);
}

#[test]
fn l2_number_then_name() {
    assert_eq!(kinds("2x"), vec![int(2), name("x")]);
    assert_eq!(kinds("1.5y"), vec![dec(15, -1), name("y")]);
}

#[test]
fn l2_dot_without_digits_is_an_error() {
    assert_eq!(err("1.").kind, LexErrorKind::BadNumber);
    assert_eq!(err("1.x").kind, LexErrorKind::BadNumber);
    assert_eq!(err(".").kind, LexErrorKind::BadNumber);
}

#[test]
fn l2_exponent_out_of_range_is_an_error() {
    assert_eq!(err("1e99999999999").kind, LexErrorKind::BadNumber);
}

// The power of ten is at most ±100000.

#[test]
fn l2_power_of_ten_at_the_cap_lexes() {
    assert_eq!(kinds("1e100000"), vec![dec(1, 100_000)]);
    assert_eq!(kinds("1e-100000"), vec![dec(1, -100_000)]);
    assert_eq!(kinds("1.5e-99999"), vec![dec(15, -100_000)]);
}

#[test]
fn l2_power_of_ten_past_the_cap_is_too_large() {
    for input in [
        "1e100001",
        "1e-100001",
        "1.5e-100000",
        "1e-2147483648",
        "1e2147483647",
    ] {
        let e = err(input);
        assert_eq!(e.kind, LexErrorKind::NumberTooLarge, "{input}");
        assert_eq!(e.span, 0..input.len(), "{input}");
    }
}

#[test]
fn l2_many_fraction_digits_count_against_the_cap() {
    let at_cap = format!("0.{}1", "0".repeat(99_999));
    assert_eq!(kinds(&at_cap), vec![dec(1, -100_000)]);
    let past_cap = format!("0.{}1", "0".repeat(100_000));
    assert_eq!(err(&past_cap).kind, LexErrorKind::NumberTooLarge);
}

// ---- Radix fraction caps ----
// In a base `2^a·5^b·rest` with `rest == 1` a fraction is a finite decimal whose power of ten
// is `max(a, b) · (fraction digits)`; the cap is checked from the digit count alone, before
// any big integer is built.

/// The error of lexing `input` in base `radix`, panicking if it lexes.
fn err_in(input: &str, radix: u32) -> LexError {
    match lex(input, radix) {
        Ok(tokens) => panic!("lex({input:?}, {radix}) should fail, got {tokens:?}"),
        Err(e) => e,
    }
}

#[test]
fn l2_radix_fraction_at_and_past_the_cap() {
    // base 16 = 2^4: 25_000 fraction digits give a power of ten of exactly 100_000 (at the
    // cap, so it lexes), 25_001 give 100_004 (past it).
    let at_cap = format!("0.{}", "1".repeat(25_000));
    let tokens = lex(&at_cap, 16).unwrap_or_else(|e| panic!("at the cap: {e}"));
    assert_eq!(tokens.len(), 1);
    assert!(
        matches!(&tokens[0].kind, Decimal(d) if d.exp10 == -100_000),
        "{:?}",
        tokens[0].kind
    );
    let past_cap = format!("0.{}", "1".repeat(25_001));
    let e = err_in(&past_cap, 16);
    assert_eq!(e.kind, LexErrorKind::NumberTooLarge);
    assert_eq!(e.span, 0..past_cap.len());
}

#[test]
fn l2_a_long_radix_fraction_is_refused_without_building_big_integers() {
    // 100_000 fraction digits in base 16 would mean a power of ten of 400_000: the number is
    // refused from the digit count alone, before the digit accumulation and the
    // denominator power run.
    let input = format!("0.{}", "1".repeat(100_000));
    let e = err_in(&input, 16);
    assert_eq!(e.kind, LexErrorKind::NumberTooLarge);
    assert_eq!(e.span, 0..input.len());
}

#[test]
fn l2_binary_fraction_cap() {
    // base 2 = 2^1: 100_000 fraction digits are at the cap, 100_001 past it
    let at_cap = format!("0.{}", "1".repeat(100_000));
    assert!(lex(&at_cap, 2).is_ok());
    let past_cap = format!("0.{}", "1".repeat(100_001));
    assert_eq!(err_in(&past_cap, 2).kind, LexErrorKind::NumberTooLarge);
}

// ---- Operators and punctuation ----

#[test]
fn l3_ascii_operators() {
    assert_eq!(
        kinds("+ - * / ^ ( ) [ ] , = := < > <= >= /= !"),
        vec![
            Plus, Minus, Star, Slash, Caret, LParen, RParen, LBracket, RBracket, Comma, Eq, Define,
            Lt, Gt, Le, Ge, Ne, Bang,
        ]
    );
}

#[test]
fn l3_two_char_operators_without_spaces() {
    assert_eq!(kinds("a<=b"), vec![name("a"), Le, name("b")]);
    assert_eq!(kinds("a/=b"), vec![name("a"), Ne, name("b")]);
    assert_eq!(kinds("a:=3"), vec![name("a"), Define, int(3)]);
    assert_eq!(kinds("a/b"), vec![name("a"), Slash, name("b")]);
    assert_eq!(kinds("a<b"), vec![name("a"), Lt, name("b")]);
}

#[test]
fn l3_unicode_synonyms() {
    assert_eq!(kinds("a·b"), vec![name("a"), Star, name("b")]);
    assert_eq!(kinds("a×b"), vec![name("a"), Star, name("b")]);
    assert_eq!(kinds("a−b"), vec![name("a"), Minus, name("b")]);
    assert_eq!(kinds("a≤b"), vec![name("a"), Le, name("b")]);
    assert_eq!(kinds("a≥b"), vec![name("a"), Ge, name("b")]);
    assert_eq!(kinds("a≠b"), vec![name("a"), Ne, name("b")]);
}

#[test]
fn l3_colon_alone_is_an_error() {
    assert_eq!(err("a : b").kind, LexErrorKind::UnexpectedChar(':'));
}

#[test]
fn l3_unknown_character_is_an_error_with_its_span() {
    let e = err("x + $");
    assert_eq!(e.kind, LexErrorKind::UnexpectedChar('$'));
    assert_eq!(e.span, 4..5);
}

// ---- Names ----

#[test]
fn l4_names_are_maximal_runs() {
    assert_eq!(kinds("xy"), vec![name("xy")]);
    assert_eq!(kinds("x2"), vec![name("x2")]);
    assert_eq!(kinds("v_0"), vec![name("v_0")]);
    assert_eq!(kinds("my_rate2"), vec![name("my_rate2")]);
    assert_eq!(kinds("sinx"), vec![name("sinx")]);
}

#[test]
fn l4_greek_letters_are_letters() {
    assert_eq!(kinds("α"), vec![name("α")]);
    assert_eq!(kinds("2πr"), vec![int(2), name("πr")]);
    assert_eq!(kinds("θ_1"), vec![name("θ_1")]);
}

#[test]
fn l4_underscore_cannot_start_a_name() {
    assert_eq!(err("_x").kind, LexErrorKind::UnexpectedChar('_'));
}

// A name is at most 255 characters.

#[test]
fn l4_a_name_at_the_length_cap_lexes() {
    assert_eq!(acas_expr::lexer::MAX_NAME_LEN, 255);
    let at_cap = "a".repeat(255);
    assert_eq!(kinds(&at_cap), vec![name(&at_cap)]);
    // Characters, not bytes: 255 Greek letters are 510 bytes.
    let greek = "α".repeat(255);
    assert_eq!(kinds(&greek), vec![name(&greek)]);
    let subscripts = format!("a{}", "_a".repeat(127));
    assert_eq!(kinds(&subscripts), vec![name(&subscripts)]);
}

#[test]
fn l4_a_name_past_the_length_cap_is_too_long() {
    let past_cap = "a".repeat(256);
    let e = err(&format!("1 + {past_cap}"));
    assert_eq!(e.kind, LexErrorKind::NameTooLong);
    assert_eq!(e.span, 4..260);
    assert_eq!(err(&"α".repeat(256)).kind, LexErrorKind::NameTooLong);
    let underscores = format!("a{}", "_".repeat(100_000));
    assert_eq!(err(&underscores).kind, LexErrorKind::NameTooLong);
}

#[test]
fn l4_function_call_shape() {
    assert_eq!(
        kinds("sin(x)"),
        vec![name("sin"), LParen, name("x"), RParen]
    );
}

// ---- Entry references ----

#[test]
fn l5_entry_references() {
    assert_eq!(kinds("#3"), vec![EntryRef(3)]);
    assert_eq!(kinds("#12 - 3"), vec![EntryRef(12), Minus, int(3)]);
    assert_eq!(kinds("2#3"), vec![int(2), EntryRef(3)]);
}

#[test]
fn l5_hash_without_digits_is_an_error() {
    let e = err("x + #");
    assert_eq!(e.kind, LexErrorKind::MissingEntryNumber);
    assert_eq!(e.span, 4..5);
    assert_eq!(err("#x").kind, LexErrorKind::MissingEntryNumber);
}

// ---- spans ----

#[test]
fn spans_are_byte_ranges() {
    let tokens = lex("12 + α·x2 <= #3", 10).expect("lexes");
    let spans: Vec<_> = tokens.iter().map(|t| t.span.clone()).collect();
    // "12" 0..2, "+" 3..4, "α" 5..7 (2 bytes), "·" 7..9 (2 bytes), "x2" 9..11,
    // "<=" 12..14, "#3" 15..17
    assert_eq!(spans, vec![0..2, 3..4, 5..7, 7..9, 9..11, 12..14, 15..17]);
}

#[test]
fn spans_of_numbers_include_the_exponent() {
    let tokens = lex("1.5e-3x", 10).expect("lexes");
    assert_eq!(tokens[0].span, 0..6);
    assert_eq!(tokens[1].span, 6..7);
}

#[test]
fn whole_token_value() {
    assert_eq!(
        lex("x", 10).expect("lexes"),
        vec![Token {
            kind: name("x"),
            span: 0..1,
            space_before: false,
        }]
    );
}

#[test]
fn lex_error_message_mentions_the_problem() {
    let msg = err("x $").to_string();
    assert!(msg.contains("unexpected character"), "{msg}");
}
