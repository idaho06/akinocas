//! A sign that follows a sign: the printers never write two minus signs in a row (`--5`) or a
//! `+` before a term that starts with a minus (`x + -547/39`); the second sign goes in
//! parentheses. Trees the parser produces still read back as themselves, and the negative numeric
//! literals the engine can hand over (`Int(-5)`, a negative `Rational`, a negative `Decimal`)
//! print like the negations they stand for.

use acas_expr::build::*;
use acas_expr::{
    Decimal, Expr, MathTheme, parse_canonical, print_canonical, print_latex, print_mathml,
};
use num_bigint::BigInt;
use num_rational::BigRational;

fn x() -> Expr {
    sym("x")
}

/// The negative integer `-n` as a literal.
fn lit(n: i64) -> Expr {
    Expr::Int(BigInt::from(n))
}

/// The negative fraction `p/q` (`p < 0`) as one rational literal.
fn frac(p: i64, q: i64) -> Expr {
    Expr::Rational(BigRational::new(BigInt::from(p), BigInt::from(q)))
}

/// The negative decimal `-2.5` as a literal.
fn neg_decimal() -> Expr {
    Expr::Decimal(Decimal {
        mantissa: BigInt::from(-25),
        exp10: -1,
    })
}

/// `-547/39` as the parser reads it: a negation inside the numerator.
fn parsed_fraction() -> Expr {
    div(neg(int(547)), int(39))
}

/// The canonical text of `expr`.
fn canonical(expr: &Expr) -> String {
    print_canonical(expr)
}

/// The MathML body of `expr`, nothing selected.
fn mathml(expr: &Expr) -> String {
    print_mathml(expr, None, &MathTheme::default())
}

/// Prints `expr`, checks the text, and checks that it reads back as `expr`.
fn round_trips(expr: Expr, text: &str) {
    assert_eq!(canonical(&expr), text);
    assert_eq!(parse_canonical(text), Ok(expr), "{text}");
}

#[test]
fn a_negation_of_a_negation_is_parenthesised() {
    round_trips(neg(neg(int(5))), "-(-5)");
    round_trips(neg(neg(x())), "-(-x)");
    round_trips(neg(parsed_fraction()), "-(-547/39)");
}

#[test]
fn a_sum_term_that_starts_with_a_minus_is_parenthesised() {
    round_trips(add(vec![x(), parsed_fraction()]), "x + (-547/39)");
    round_trips(
        add(vec![x(), mul(vec![neg(int(2)), sym("y")])]),
        "x + (-2*y)",
    );
}

#[test]
fn a_subtraction_term_and_a_leading_negative_term_keep_their_layout() {
    round_trips(add(vec![x(), neg(int(5))]), "x - 5");
    round_trips(add(vec![x(), neg(parsed_fraction())]), "x - (-547/39)");
    round_trips(add(vec![parsed_fraction(), x()]), "-547/39 + x");
    round_trips(neg(x()), "-x");
}

#[test]
fn a_negative_literal_prints_like_a_negation() {
    assert_eq!(canonical(&neg(lit(-5))), "-(-5)");
    assert_eq!(canonical(&neg(frac(-1, 2))), "-(-1/2)");
    assert_eq!(canonical(&add(vec![x(), lit(-3)])), "x - 3");
    assert_eq!(canonical(&add(vec![x(), frac(-547, 39)])), "x - 547/39");
    assert_eq!(canonical(&add(vec![x(), neg_decimal()])), "x - 2.5");
    assert_eq!(canonical(&add(vec![lit(-3), x()])), "-3 + x");
    assert_eq!(canonical(&mul(vec![int(2), lit(-3)])), "2*(-3)");
    assert_eq!(canonical(&pow(lit(-2), int(2))), "(-2)^2");
    assert_eq!(canonical(&pow(x(), lit(-2))), "x^-2");
}

#[test]
fn the_printed_literal_text_reads_back_and_prints_the_same() {
    for expr in [
        add(vec![x(), lit(-3)]),
        add(vec![x(), frac(-547, 39)]),
        neg(lit(-5)),
        mul(vec![int(2), lit(-3)]),
        pow(lit(-2), int(2)),
    ] {
        let text = canonical(&expr);
        let reread = parse_canonical(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(canonical(&reread), text);
    }
}

#[test]
fn latex_parenthesises_a_sign_after_a_sign() {
    assert_eq!(print_latex(&neg(neg(int(5)))), "-(-5)");
    assert_eq!(print_latex(&neg(lit(-5))), "-(-5)");
    assert_eq!(
        print_latex(&add(vec![x(), lit(-3)])),
        print_latex(&add(vec![x(), neg(int(3))]))
    );
    assert_eq!(print_latex(&pow(lit(-2), int(2))), "(-2)^{2}");
}

#[test]
fn mathml_parenthesises_a_sign_after_a_sign() {
    for expr in [neg(neg(int(5))), neg(lit(-5))] {
        let body = mathml(&expr);
        assert!(
            !body.contains("<mo>−</mo><mrow><mo>−</mo>") && !body.contains("<mn>-"),
            "two signs in a row: {body}"
        );
        assert!(body.contains("<mo>(</mo>"), "no parentheses: {body}");
    }
    assert_eq!(
        mathml(&add(vec![x(), lit(-3)])),
        mathml(&add(vec![x(), neg(int(3))]))
    );
    assert!(mathml(&pow(lit(-2), int(2))).contains("<mo>(</mo>"));
}
