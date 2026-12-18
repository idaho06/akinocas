//! Numbers written in another base: the typeset forms (LaTeX and MathML) take a
//! [`NumberStyle`] — the output base and the digits a decimal keeps — and write every integer
//! in it: plain integers, the parts of a fraction, exponents, vector cells. Digits above 9 are
//! upper-case letters, and a number that would start with a letter gets a leading `0`, so it
//! reads back as a number. Base 10 prints byte for byte as the printers without a style do, and
//! canonical text has no style at all.

use acas_expr::radix::{decimal_in_base, integer_in_base, working_digits, written_integer};
use acas_expr::{
    Decimal, Expr, MathTheme, NumberStyle, parse_canonical, print_canonical, print_canonical_in,
    print_latex, print_latex_in, print_mathml, print_mathml_in,
};
use num_bigint::BigInt;
use num_rational::BigRational;

fn big(text: &str) -> BigInt {
    text.parse().expect("an integer")
}

fn expr(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn latex(text: &str, radix: u32) -> String {
    print_latex_in(&expr(text), &NumberStyle::new(radix, 6))
}

fn mathml(text: &str, radix: u32) -> String {
    print_mathml_in(
        &expr(text),
        None,
        &MathTheme::default(),
        &NumberStyle::new(radix, 6),
    )
}

// ---- the style ----

#[test]
fn the_default_style_is_base_ten_with_six_digits() {
    let style = NumberStyle::default();
    assert_eq!((style.radix, style.digits), (10, 6));
}

#[test]
fn a_style_keeps_its_radix_in_two_to_thirty_six_and_its_digits_at_least_one() {
    assert_eq!(NumberStyle::new(16, 12).radix, 16);
    assert_eq!(NumberStyle::new(1, 6).radix, 2);
    assert_eq!(NumberStyle::new(0, 6).radix, 2);
    assert_eq!(NumberStyle::new(99, 6).radix, 36);
    assert_eq!(NumberStyle::new(10, 0).digits, 1);
}

// ---- integers ----

#[test]
fn integers_match_to_str_radix_in_upper_case() {
    let values = [
        "0",
        "1",
        "9",
        "10",
        "35",
        "36",
        "255",
        "65535",
        "12345678901234567890123456789012345678901234567890",
    ];
    for radix in 2..=36u32 {
        for value in values {
            let n = big(value);
            assert_eq!(
                integer_in_base(&n, radix),
                n.to_str_radix(radix).to_uppercase(),
                "{value} in base {radix}"
            );
        }
    }
}

#[test]
fn a_leading_letter_gets_a_zero() {
    assert_eq!(written_integer(&big("255"), 16), "0FF");
    assert_eq!(written_integer(&big("10"), 16), "0A");
    assert_eq!(written_integer(&big("35"), 36), "0Z");
    assert_eq!(written_integer(&big("16"), 16), "10");
    assert_eq!(written_integer(&big("0"), 16), "0");
    assert_eq!(written_integer(&big("5"), 16), "5");
    // No letters in base 10 or below.
    assert_eq!(written_integer(&big("255"), 10), "255");
    assert_eq!(written_integer(&big("5"), 2), "101");
}

// ---- decimals ----

fn decimal(mantissa: i64, exp10: i32) -> Decimal {
    Decimal {
        mantissa: BigInt::from(mantissa),
        exp10,
    }
}

#[test]
fn a_decimal_is_written_in_the_base() {
    assert_eq!(decimal_in_base(&decimal(15, -1), 2, 6), "1.1");
    assert_eq!(decimal_in_base(&decimal(5, -1), 2, 6), "0.1");
    assert_eq!(decimal_in_base(&decimal(25, -2), 2, 6), "0.01");
    assert_eq!(decimal_in_base(&decimal(155, -1), 16, 6), "0F.8");
    assert_eq!(decimal_in_base(&decimal(165, -1), 16, 6), "10.8");
}

#[test]
fn a_decimal_keeps_the_digits_counted_in_the_base_and_truncates() {
    // 1/3, √2 and -5 rounded in the output base 2 with 6 digits.
    assert_eq!(decimal_in_base(&decimal(333_333, -6), 2, 6), "0.0101010");
    assert_eq!(decimal_in_base(&decimal(141_421, -5), 2, 6), "1.01101");
    // A longer request shows more of the same value.
    assert_eq!(
        decimal_in_base(&decimal(333_333, -6), 2, 10),
        "0.01010101010"
    );
}

#[test]
fn a_decimal_that_is_a_whole_number_is_an_integer_in_the_base() {
    assert_eq!(decimal_in_base(&decimal(15, 0), 2, 6), "1111");
    assert_eq!(decimal_in_base(&decimal(3, 1), 2, 6), "11110");
}

#[test]
fn zero_digits_still_keeps_one_significant_digit() {
    // The public fn clamps `digits` to at least 1 like NumberStyle::new does, so a
    // non-terminating fraction is not silently dropped to the bare integer part.
    assert_eq!(decimal_in_base(&decimal(5, -1), 10, 0), "0.5");
    assert_eq!(decimal_in_base(&decimal(1, -1), 2, 0), "0.0001");
    assert_eq!(decimal_in_base(&decimal(333_333, -6), 2, 0), "0.01");
}

#[test]
fn a_huge_exponent_writes_the_compact_base_ten_text_in_any_base() {
    // Past the positional cap both signs take the `{mantissa}e{exp10}` text a positive
    // exponent already got, in canonical text in another base and in the typeset forms.
    assert_eq!(decimal_in_base(&decimal(1, 2_000), 2, 6), "1e2000");
    assert_eq!(decimal_in_base(&decimal(1, -2_000), 2, 6), "1e-2000");
    assert_eq!(decimal_in_base(&decimal(1, -2_000), 16, 6), "1e-2000");
    let in_base_two = Expr::Decimal(decimal(1, -2_000));
    assert_eq!(
        print_canonical_in(&in_base_two, &NumberStyle::new(2, 6)),
        "1e-2000"
    );
    // A directly built decimal with a billion-digit exponent stays short everywhere.
    let huge = Expr::Decimal(decimal(1, -1_000_000_000));
    assert_eq!(print_canonical(&huge), "1e-1000000000");
    assert_eq!(
        decimal_in_base(&decimal(1, -1_000_000_000), 2, 6),
        "1e-1000000000"
    );
    assert_eq!(
        print_latex_in(&huge, &NumberStyle::default()),
        "1e-1000000000"
    );
    let m = print_mathml_in(&huge, None, &MathTheme::default(), &NumberStyle::default());
    assert!(m.contains("<mn>1e-1000000000</mn>"), "{m}");
}

// ---- the digits the engine works with ----

#[test]
fn the_working_digits_cover_the_digits_in_the_base() {
    assert_eq!(working_digits(6, 10), 6, "base 10 is untouched");
    assert_eq!(working_digits(1, 10), 1);
    for radix in 2..=36u32 {
        for digits in [1u32, 6, 33, 100] {
            let working = working_digits(digits, radix);
            let needed = (f64::from(digits) * f64::from(radix).log10()).ceil() as u32;
            assert!(
                working >= needed,
                "{digits} digits in base {radix} need {needed}, got {working}"
            );
            assert!(
                working <= needed + 3,
                "not much more than needed: {working}"
            );
        }
    }
}

#[test]
fn the_working_digits_saturate_at_the_max_instead_of_overflowing() {
    assert_eq!(working_digits(u32::MAX, 36), u32::MAX);
    assert_eq!(working_digits(u32::MAX, 10), u32::MAX);
    // Ordinary counts are unchanged.
    assert_eq!(working_digits(6, 10), 6);
    assert_eq!(working_digits(10, 2), 6);
    assert_eq!(working_digits(30, 16), 39);
}

// ---- LaTeX ----

#[test]
fn latex_writes_integers_in_the_base() {
    assert_eq!(latex("32", 2), "100000");
    assert_eq!(latex("255", 16), "0FF");
    assert_eq!(latex("-5", 2), "-101");
    assert_eq!(latex("2*x", 2), "10 x");
}

#[test]
fn latex_writes_exponents_in_the_base() {
    assert_eq!(latex("x^4 - 1", 2), "x^{100} - 1");
    assert_eq!(latex("x^10", 2), "x^{1010}");
    assert_eq!(latex("2^10", 2), "10^{1010}");
}

#[test]
fn latex_writes_the_book_factorization() {
    assert_eq!(
        latex("(x + 1)*(x - 1)*(x^2 + 1)", 2),
        "(x + 1) (x - 1) (x^{10} + 1)"
    );
}

#[test]
fn latex_writes_both_parts_of_a_fraction() {
    let third = Expr::Rational(BigRational::new(1.into(), 3.into()));
    assert_eq!(
        print_latex_in(&third, &NumberStyle::new(2, 6)),
        r"\frac{1}{11}"
    );
    let inline = Expr::Rational(BigRational::new(10.into(), 3.into()));
    assert_eq!(
        print_latex_in(&inline, &NumberStyle::new(16, 6)),
        r"\frac{0A}{3}"
    );
}

#[test]
fn latex_writes_decimals_and_vector_cells() {
    assert_eq!(latex("1.5", 2), "1.1");
    let vector = latex("[1, 2, 3]", 2);
    assert!(
        vector.contains('1') && vector.contains("10") && vector.contains("11"),
        "{vector}"
    );
    assert!(!vector.contains('2') && !vector.contains('3'), "{vector}");
}

#[test]
fn names_and_function_names_are_not_numbers() {
    for text in ["x2 + a_1", "sin(x) + x10", "pi*e"] {
        assert_eq!(latex(text, 2), print_latex(&expr(text)), "{text}");
    }
}

// ---- MathML ----

#[test]
fn mathml_writes_integers_in_the_base() {
    let m = mathml("32", 2);
    assert!(m.contains("<mn>100000</mn>"), "{m}");
    assert!(!m.contains("<mn>32</mn>"), "{m}");
    let power = mathml("x^4", 2);
    assert!(power.contains("<mn>100</mn>"), "{power}");
}

#[test]
fn mathml_writes_both_parts_of_a_fraction() {
    let third = Expr::Rational(BigRational::new(1.into(), 3.into()));
    let m = print_mathml_in(&third, None, &MathTheme::default(), &NumberStyle::new(2, 6));
    assert!(m.contains("<mn>1</mn><mn>11</mn>"), "{m}");
}

#[test]
fn mathml_keeps_the_selection_highlight() {
    use acas_expr::Path;
    let theme = MathTheme::default();
    let style = NumberStyle::new(2, 6);
    let plain = print_mathml_in(&expr("x + 5"), Some(&Path(vec![1])), &theme, &style);
    assert!(plain.contains("mathbackground"), "{plain}");
    assert!(plain.contains("<mn>101</mn>"), "{plain}");
}

// ---- base ten and canonical text do not move ----

#[test]
fn base_ten_prints_as_the_printers_without_a_style() {
    for text in [
        "32",
        "x^4 - 1",
        "1.5",
        "1.50*x",
        "2e3",
        "-7/3*x^2",
        "[[1, 2], [3, 4]]",
        "sin(2*x) + sqrt(3)",
        "f(x) := x^2 + 10",
        "1e30",
    ] {
        let e = expr(text);
        assert_eq!(
            print_latex_in(&e, &NumberStyle::default()),
            print_latex(&e),
            "{text}"
        );
        assert_eq!(
            print_mathml_in(&e, None, &MathTheme::default(), &NumberStyle::default()),
            print_mathml(&e, None, &MathTheme::default()),
            "{text}"
        );
    }
}

#[test]
fn canonical_text_has_no_style_and_still_round_trips() {
    for text in ["32", "x^4 - 1", "1/3", "1.5"] {
        let e = expr(text);
        assert_eq!(parse_canonical(&print_canonical(&e)).expect("parses"), e);
    }
}
