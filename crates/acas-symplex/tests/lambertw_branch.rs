//! The branches of the Lambert W function: `LambertW(z, k)` is typed as the engine prints it,
//! has its numeric value and comes back from Solve as the same call.

mod common;
use common::*;

use acas_engine::{EngineOp, SimplifyOptions};
use acas_expr::{Name, print_canonical};

fn approximated(text: &str) -> String {
    canonical_one(run_default(EngineOp::Approximate {
        expr: typed(text),
        digits: 10,
    }))
}

fn simplified(text: &str) -> String {
    canonical_one(run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }))
}

#[test]
fn a_branch_has_its_numeric_value() {
    assert_eq!(approximated("LambertW(-1/4, -1)"), "-2.153292364");
    assert_eq!(approximated("LambertW(-1/4)"), "-0.3574029562");
}

#[test]
fn a_branch_stays_the_same_call() {
    assert_eq!(simplified("LambertW(a, -1)"), "LambertW(a, -1)");
    assert_eq!(simplified("LambertW(a)"), "LambertW(a)");
    assert_eq!(simplified("LambertW(a, 0)"), "LambertW(a)");
}

#[test]
fn solve_answers_with_branches_that_can_be_typed() {
    for (equation, expected) in [
        ("x*exp(x) = a", ["x = LambertW(a)", "x = LambertW(a, -1)"]),
        (
            "x*exp(x) = -1/4",
            ["x = LambertW(-1/4)", "x = LambertW(-1/4, -1)"],
        ),
    ] {
        let op = EngineOp::Solve {
            expr: typed(equation),
            vars: vec![Name::new("x")],
        };
        let results = run_default(op).expect("solve").results;
        let texts: Vec<String> = results.iter().map(print_canonical).collect();
        assert_eq!(texts, expected, "{equation}");
        for (text, result) in texts.iter().zip(&results) {
            assert_eq!(&typed(text), result, "{text}");
        }
    }
}
