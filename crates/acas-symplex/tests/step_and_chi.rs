//! Simplify and Approximate of `step` and `chi`: the unit step and the indicator of an open
//! interval, written with `sign`. Results are compared as canonical text; inputs are canonical
//! text too.

mod common;
use common::*;

use acas_engine::{Assumption, EngineOp, EvalSettings, SimplifyOptions};
use acas_expr::parse_canonical;

fn simplify(text: &str) -> String {
    let expr = parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    canonical_one(run_default(EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    }))
}

#[test]
fn step_of_a_number() {
    for (input, expected) in [
        ("step(2)", "1"),
        ("step(1/3)", "1"),
        ("step(-2)", "0"),
        ("step(-1/2)", "0"),
        ("step(0)", "1/2"),
        ("step(pi)", "1"),
        ("step(-pi)", "0"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
    }
}

#[test]
fn step_of_a_symbol_is_half_the_sign_plus_a_half() {
    assert_eq!(simplify("step(x)"), simplify("sign(x)/2 + 1/2"));
    assert_eq!(simplify("step(x - 3)"), simplify("sign(x - 3)/2 + 1/2"));
}

#[test]
fn step_of_a_symbol_with_a_declared_sign_is_a_number() {
    for (assumption, expected) in [("x > 0", "1"), ("x < 0", "0")] {
        let settings = EvalSettings {
            assumptions: vec![Assumption::parse(assumption).expect("assumption")],
            ..EvalSettings::default()
        };
        let expr = parse_canonical("step(x)").expect("parse");
        let response = run(
            EngineOp::Simplify {
                expr,
                options: SimplifyOptions::default(),
            },
            settings,
        );
        assert_eq!(canonical_one(response), expected, "{assumption}");
    }
}

#[test]
fn chi_of_numbers() {
    for (input, expected) in [
        ("chi(1, 2, 3)", "1"),
        ("chi(1, 5, 3)", "0"),
        ("chi(1, 0, 3)", "0"),
        ("chi(1, 1, 3)", "1/2"),
        ("chi(-1, 0, 1)", "1"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
    }
}

#[test]
fn chi_of_a_symbol_is_a_difference_of_signs() {
    assert_eq!(
        simplify("chi(1, x, 3)"),
        simplify("sign(x - 1)/2 - sign(x - 3)/2")
    );
}

#[test]
fn the_result_has_no_call_of_the_names() {
    for input in ["step(x)", "chi(1, x, 3)", "step(x)*step(1-x)"] {
        let result = simplify(input);
        assert!(
            !result.contains("step(") && !result.contains("chi("),
            "{input} gave {result}"
        );
    }
}

#[test]
fn a_sum_of_steps_is_a_piecewise_constant() {
    assert_eq!(simplify("step(2) + step(-1) + step(0)"), "3/2");
}
