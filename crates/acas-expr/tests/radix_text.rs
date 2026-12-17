//! Canonical-style text in another base, for a reply that shows a result next to its base-10
//! canonical text: the same syntax as canonical text with every number written in the base
//! (digits above 9 upper case, a leading `0` before a letter). Base 10 prints exactly as
//! `print_canonical`; canonical text itself never changes.

use acas_expr::{Expr, NumberStyle, parse_canonical, print_canonical, print_canonical_in};
use num_rational::BigRational;

fn expr(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn text(source: &str, radix: u32) -> String {
    print_canonical_in(&expr(source), &NumberStyle::new(radix, 6))
}

#[test]
fn integers_and_exponents_are_written_in_the_base() {
    assert_eq!(text("32", 2), "100000");
    assert_eq!(text("-5", 2), "-101");
    assert_eq!(text("x^4 - 1", 2), "x^100 - 1");
    assert_eq!(text("255", 16), "0FF");
    assert_eq!(text("35", 36), "0Z");
}

#[test]
fn the_book_factorization_in_base_two() {
    assert_eq!(
        text("(x + 1)*(x - 1)*(x^2 + 1)", 2),
        "(x + 1)*(x - 1)*(x^10 + 1)"
    );
}

#[test]
fn a_fraction_is_written_with_both_parts_in_the_base() {
    let third = Expr::Rational(BigRational::new(1.into(), 3.into()));
    assert_eq!(print_canonical_in(&third, &NumberStyle::new(2, 6)), "1/11");
    assert_eq!(text("x/3", 2), "x/11");
}

#[test]
fn a_decimal_is_written_in_the_base_with_the_digits_of_the_style() {
    assert_eq!(text("1.5", 2), "1.1");
    assert_eq!(
        print_canonical_in(&expr("0.333333"), &NumberStyle::new(2, 6)),
        "0.0101010"
    );
    assert_eq!(
        print_canonical_in(&expr("1.41421"), &NumberStyle::new(2, 6)),
        "1.01101"
    );
}

#[test]
fn names_and_functions_are_untouched() {
    for source in ["x2 + a_1", "sin(x) + x10", "pi*e"] {
        assert_eq!(text(source, 2), print_canonical(&expr(source)), "{source}");
    }
}

#[test]
fn base_ten_prints_as_print_canonical() {
    for source in [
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
        let e = expr(source);
        assert_eq!(
            print_canonical_in(&e, &NumberStyle::default()),
            print_canonical(&e),
            "{source}"
        );
    }
}
