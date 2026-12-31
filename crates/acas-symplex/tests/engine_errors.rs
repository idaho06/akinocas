//! Errors the engine reports for a failure of the maths library: they say what happened in the
//! words of AkinoCAS, without the names of internal routines.

mod common;
use common::*;

use acas_engine::{
    Assumption, EngineError, EngineOp, EngineResponse, EvalSettings, SimplifyOptions,
};

fn approximate(text: &str) -> EngineResponse {
    run_default(EngineOp::Approximate {
        expr: typed(text),
        digits: 10,
    })
}

#[track_caller]
fn math_message(response: EngineResponse) -> String {
    match response {
        Err(EngineError::Math(message)) => message.to_string(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn contradicting_declarations_name_the_variable() {
    let settings = EvalSettings {
        assumptions: ["x > 0", "x < 0"]
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    };
    let op = EngineOp::Simplify {
        expr: typed("x"),
        options: SimplifyOptions::default(),
    };
    assert_eq!(
        math_message(run(op, settings)),
        "the declarations of x contradict each other"
    );
}

#[test]
fn a_divergent_sum_says_that_it_diverges() {
    assert_eq!(
        math_message(approximate("sum((-1)^k, k, 1, inf)")),
        "this diverges"
    );
}

#[test]
fn a_value_with_a_free_variable_has_no_number() {
    assert_eq!(
        math_message(approximate(
            "int((2 + 3*x^(2/3) + 5*sqrt(x^3))/sqrt(x^3), x)"
        )),
        "there is no numeric value while x is free"
    );
}

#[test]
fn eigenvalues_that_cannot_all_be_found_say_so() {
    // The companion matrix of a general quintic.
    let matrix = "[[-a_4, -a_3, -a_2, -a_1, -a_0], [1, 0, 0, 0, 0], [0, 1, 0, 0, 0], \
                  [0, 0, 1, 0, 0], [0, 0, 0, 1, 0]]";
    for name in ["eigenvalues", "eigenvectors"] {
        let op = EngineOp::Simplify {
            expr: typed(&format!("{name}({matrix})")),
            options: SimplifyOptions::default(),
        };
        assert_eq!(
            math_message(run_default(op)),
            "not all of the eigenvalues can be found",
            "{name}"
        );
    }
}
