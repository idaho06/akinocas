//! Numbers typed in another base (`ParseContext::radix_in`): a token that starts with a digit
//! is a number and continues over the characters that are digits of the base and one point; a
//! token that starts with a letter is a name; a decimal digit the base does not have is an
//! error; a letter that is not a digit of the base ends the number. Exponent notation is read
//! only in base 10. The canonical parse never reads another base.

use acas_expr::lexer::LexErrorKind;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{ParseErrorKind, parse_canonical, print_canonical};

fn ctx(radix_in: u32) -> ParseContext<'static> {
    ParseContext {
        radix_in,
        ..ParseContext::default()
    }
}

/// The canonical text of `text` read in base `radix`.
fn read(text: &str, radix: u32) -> String {
    match parse(text, &ctx(radix)) {
        Ok(expr) => print_canonical(&expr),
        Err(error) => panic!("{text} in base {radix}: {error}"),
    }
}

fn error_kind(text: &str, radix: u32) -> ParseErrorKind {
    match parse(text, &ctx(radix)) {
        Ok(expr) => panic!("{text} in base {radix} parsed: {}", print_canonical(&expr)),
        Err(error) => error.kind,
    }
}

#[test]
fn the_default_context_reads_base_ten() {
    assert_eq!(ParseContext::default().radix_in, 10);
    assert_eq!(read("10", 10), "10");
    assert_eq!(
        print_canonical(&parse("101", &ParseContext::default()).unwrap()),
        "101"
    );
}

// ---- hexadecimal ----

#[test]
fn hexadecimal_integers() {
    for (text, expected) in [
        ("10", "16"),
        ("0ff", "255"),
        ("0FF", "255"),
        ("0Ff", "255"),
        ("1a", "26"),
        ("1A", "26"),
        ("7", "7"),
        ("100", "256"),
        ("0", "0"),
    ] {
        assert_eq!(read(text, 16), expected, "{text}");
    }
}

#[test]
fn a_token_that_starts_with_a_letter_is_a_name() {
    // In base 16 `ff` is still the product f·f, `a` the name a.
    assert_eq!(read("ff", 16), read("ff", 10));
    assert_eq!(read("a", 16), "a");
    assert_eq!(read("abc", 16), read("abc", 10));
    assert_eq!(read("x2", 16), read("x2", 10));
}

#[test]
fn a_letter_that_is_not_a_digit_ends_the_number() {
    assert_eq!(read("1g", 16), read("1*g", 10));
    assert_eq!(read("2x", 16), read("2*x", 10));
    assert_eq!(read("3pi", 16), read("3*pi", 10));
    assert_eq!(read("101a", 2), read("5*a", 10));
}

#[test]
fn a_number_then_a_letter_digit_is_one_number() {
    // 2a is forty-two in hexadecimal, never 2·a.
    assert_eq!(read("2a", 16), "42");
    assert_eq!(read("2e", 16), "46");
}

#[test]
fn a_fraction_is_read_in_the_base() {
    assert_eq!(read("10.8", 16), "16.5");
    assert_eq!(read("0.8", 16), "0.5");
    assert_eq!(read("1.1", 2), "1.5");
    assert_eq!(read("0.01", 2), "0.25");
}

#[test]
fn a_fraction_that_is_not_a_finite_decimal_is_an_exact_quotient() {
    // 0.1 in base 3 is 1/3.
    assert_eq!(read("0.1", 3), "1/3");
    assert_eq!(read("1.1", 3), "4/3");
}

// ---- other bases ----

#[test]
fn binary_octal_and_base_thirty_six() {
    assert_eq!(read("101", 2), "5");
    assert_eq!(read("100000", 2), "32");
    assert_eq!(read("777", 8), "511");
    assert_eq!(read("0zz", 36), "1295");
    assert_eq!(read("10", 36), "36");
    assert_eq!(read("1Z", 36), "71");
}

#[test]
fn a_whole_expression_is_read_in_the_base() {
    assert_eq!(read("101 + 11", 2), "5 + 3");
    assert_eq!(read("x^10 - 1", 2), read("x^2 - 1", 10));
    assert_eq!(read("(x + 1)*(x + 1)", 16), read("(x + 1)*(x + 1)", 10));
    assert_eq!(read("[1, 10, 11]", 2), read("[1, 2, 3]", 10));
}

#[test]
fn a_number_larger_than_a_machine_word_is_exact() {
    let text = format!("1{}", "0".repeat(70));
    let expected = num_bigint::BigInt::from(2).pow(70u32).to_string();
    assert_eq!(read(&text, 2), expected);
}

// ---- errors ----

#[test]
fn a_digit_the_base_does_not_have_is_an_error() {
    for (text, radix) in [
        ("12", 2),
        ("2", 2),
        ("19", 8),
        ("108", 8),
        ("1.2", 2),
        ("101.012", 2),
    ] {
        assert_eq!(
            error_kind(text, radix),
            ParseErrorKind::Lex(LexErrorKind::InvalidDigit { base: radix }),
            "{text} in base {radix}"
        );
    }
}

#[test]
fn the_error_underlines_the_whole_number() {
    let error = parse("x + 102", &ctx(2)).expect_err("refused");
    assert_eq!(error.span, 4..7, "{error:?}");
}

#[test]
fn the_error_names_the_base() {
    let error = parse("12", &ctx(2)).expect_err("refused");
    let message = error.to_string();
    assert!(message.contains("base 2"), "{message}");
}

// ---- exponent notation ----

#[test]
fn exponent_notation_is_read_only_in_base_ten() {
    assert_eq!(read("2e3", 10), "2e3");
    // In base 2 `e` is not a digit, so it ends the number.
    assert_eq!(read("1e1", 2), read("1*e*1", 10));
    // In base 16 `e` is a digit.
    assert_eq!(read("1e3", 16), "483");
}

// ---- the canonical parse ----

#[test]
fn the_canonical_parse_is_always_base_ten() {
    assert_eq!(print_canonical(&parse_canonical("10").unwrap()), "10");
    assert_eq!(print_canonical(&parse_canonical("101").unwrap()), "101");
}

// ---- unchanged behaviour ----

#[test]
fn base_ten_is_unchanged_whatever_the_digits() {
    for text in [
        "10",
        "1.5",
        "2e3",
        "1e-2",
        ".5",
        "007",
        "3x",
        "2pi",
        "12345678901234567890",
    ] {
        let in_ten = parse(text, &ParseContext::default()).map(|e| print_canonical(&e));
        let explicit = parse(text, &ctx(10)).map(|e| print_canonical(&e));
        assert_eq!(in_ten, explicit, "{text}");
    }
}

// ---- the fraction cap in another base ----

#[test]
fn a_radix_fraction_at_the_cap_parses() {
    // base 16 = 2^4: 25_000 fraction digits give a power of ten of exactly 100_000
    let input = format!("0.{}", "1".repeat(25_000));
    assert!(parse(&input, &ctx(16)).is_ok());
}

#[test]
fn a_radix_fraction_past_the_cap_is_too_large() {
    // 100_000 fraction digits in base 16 would give a power of ten of 400_000
    let input = format!("0.{}", "1".repeat(100_000));
    assert_eq!(
        error_kind(&input, 16),
        ParseErrorKind::Lex(LexErrorKind::NumberTooLarge)
    );
}
