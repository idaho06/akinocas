//! The value of a decimal literal (ADR 0030 §3, §4; implementation-plan R1a).

use acas_expr::Decimal;
use num_bigint::BigInt;
use num_rational::BigRational;

fn decimal(mantissa: i64, exp10: i32) -> Decimal {
    Decimal {
        mantissa: BigInt::from(mantissa),
        exp10,
    }
}

fn ratio(numer: i64, denom: i64) -> BigRational {
    BigRational::new(BigInt::from(numer), BigInt::from(denom))
}

#[test]
fn the_value_is_exact_and_in_lowest_terms() {
    assert_eq!(decimal(150, -2).value(), Some(ratio(3, 2)));
    assert_eq!(decimal(25, 0).value(), Some(ratio(25, 1)));
    assert_eq!(decimal(3, 2).value(), Some(ratio(300, 1)));
    assert_eq!(decimal(-125, -3).value(), Some(ratio(-1, 8)));
    assert_eq!(decimal(0, -5).value(), Some(ratio(0, 1)));
}

#[test]
fn the_value_exists_up_to_the_cap() {
    let big = decimal(1, Decimal::MAX_EXP10).value().expect("at the cap");
    assert_eq!(
        big,
        BigRational::from_integer(BigInt::from(10).pow(100_000))
    );
    let small = decimal(1, -Decimal::MAX_EXP10).value().expect("at the cap");
    assert_eq!(
        small.recip(),
        BigRational::from_integer(BigInt::from(10).pow(100_000))
    );
}

#[test]
fn the_value_is_none_past_the_cap() {
    assert_eq!(decimal(1, Decimal::MAX_EXP10 + 1).value(), None);
    assert_eq!(decimal(1, -Decimal::MAX_EXP10 - 1).value(), None);
    assert_eq!(decimal(1, i32::MAX).value(), None);
    assert_eq!(decimal(1, i32::MIN).value(), None);
}

#[test]
fn the_cap_is_one_hundred_thousand() {
    assert_eq!(Decimal::MAX_EXP10, 100_000);
}

#[test]
fn to_f64_is_the_nearest_double() {
    assert_eq!(decimal(15, -1).to_f64(), 1.5);
    assert_eq!(decimal(2, 3).to_f64(), 2000.0);
    assert_eq!(decimal(-125, -3).to_f64(), -0.125);
    assert_eq!(decimal(1, -1).to_f64(), 0.1);
}

#[test]
fn to_f64_saturates_without_blowing_up() {
    assert_eq!(decimal(1, 400).to_f64(), f64::INFINITY);
    assert_eq!(decimal(-1, 400).to_f64(), f64::NEG_INFINITY);
    assert_eq!(decimal(1, -400).to_f64(), 0.0);
    // Even far past the lexer's cap: no huge string, no hang.
    assert_eq!(decimal(1, i32::MAX).to_f64(), f64::INFINITY);
    assert_eq!(decimal(1, i32::MIN).to_f64(), 0.0);
}
