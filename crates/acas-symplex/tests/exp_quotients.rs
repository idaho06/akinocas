//! Quotients of related exponentials: powers of one base whose exponents are rational multiples
//! of each other cancel as powers of one unknown in Simplify, Factor and Solve. A quotient that
//! such a reading does not shorten keeps its form, and a cancelled pole stays no solution.

mod common;
use common::*;

use acas_engine::{EngineOp, FactorAmount, SimplifyOptions};
use acas_expr::{Name, print_canonical};

fn simplified(text: &str) -> String {
    let output = run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
    .unwrap_or_else(|error| panic!("{text}: {error:?}"));
    print_canonical(&output.results[0])
}

/// The canonical text of `text` as typed.
fn canonical(text: &str) -> String {
    print_canonical(&typed(text))
}

#[test]
fn reciprocal_exponentials_add_to_one() {
    assert_eq!(simplified("1/(1 + e^x) + 1/(1 + e^(-x))"), "1");
}

#[test]
fn a_quotient_of_multiples_of_an_exponent_cancels() {
    for (input, expected) in [
        ("(e^(2x) - 1)/(e^x - 1)", "e^x + 1"),
        ("(e^x - 1)/(e^(x/2) - 1)", "e^(x/2) + 1"),
        ("(4^x - 1)/(2^x - 1)", "2^x + 1"),
    ] {
        assert_eq!(simplified(input), canonical(expected), "{input}");
    }
}

#[test]
fn a_quotient_that_does_not_shorten_keeps_its_form() {
    for (input, expected) in [
        ("1/(1 + e^(-x))", "1/(e^-x + 1)"),
        ("1/(1 + e^x) + 1/(1 + e^y)", "1/(e^x + 1) + 1/(e^y + 1)"),
    ] {
        assert_eq!(simplified(input), expected, "{input}");
    }
}

#[test]
fn simplifying_twice_gives_the_same_text() {
    for input in [
        "1/(1 + e^x) + 1/(1 + e^(-x)) + x",
        "(e^(3x) - 1)/(e^x - 1)",
        "e^x/(e^(2x) + 1) + e^(-x)",
    ] {
        let once = simplified(input);
        assert_eq!(simplified(&once), once, "{input}");
    }
}

#[test]
fn factor_cancels_related_exponentials() {
    let text = "(e^(2x) - 1)/(e^x + 1)";
    let output = run_default(EngineOp::Factor {
        expr: typed(text),
        amount: FactorAmount::Rational,
        vars: Vec::new(),
    })
    .unwrap_or_else(|error| panic!("{text}: {error:?}"));
    assert_eq!(print_canonical(&output.results[0]), canonical("e^x - 1"));
}

#[test]
fn a_cancelled_pole_is_no_solution() {
    let op = EngineOp::Solve {
        expr: typed("(e^(2x) - 1)/(e^x - 1) = 2"),
        vars: vec![Name::new("x")],
    };
    let (results, _, _) = answer(op, Default::default());
    assert!(
        results.iter().all(|result| result != "x = 0"),
        "{results:?}"
    );
}
