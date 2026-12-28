//! Solve when it cannot solve: the equation or inequality shown back carries a warning, so it is
//! not read as an answer.

mod common;
use common::*;

use acas_engine::{EngineOp, EvalSettings, SimplifyOptions};
use acas_expr::Name;

const UNSOLVED: &str =
    "could not solve this; it is shown unsolved, which does not mean there are no solutions";

fn solve(text: &str, assumptions: &[&str]) -> Answer {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vec![Name::new("x")],
    };
    answer(op, declared(EvalSettings::default(), assumptions))
}

#[test]
fn an_equation_shown_back_is_warned_about() {
    for text in [
        "abs(x-2) = abs(x+1)",
        "abs(x) = -x",
        "2^x*3^x = 216",
        "cos(x) = x",
        "x^5 + a x + 1 = 0",
    ] {
        for assumptions in [&[][..], &["x real"]] {
            let (results, _, warning) = solve(text, assumptions);
            assert_eq!(results.len(), 1, "{text}: {results:?}");
            assert_eq!(warning.as_deref(), Some(UNSOLVED), "{text} {assumptions:?}");
        }
    }
}

#[test]
fn an_inequality_and_a_system_shown_back_are_warned_about() {
    for text in ["sin(x) > 0", "[sin(x) > 0, x < 5]"] {
        let (results, _, warning) = solve(text, &[]);
        assert_eq!(results.len(), 1, "{text}: {results:?}");
        assert_eq!(warning.as_deref(), Some(UNSOLVED), "{text}");
    }
}

#[test]
fn a_solve_inside_an_expression_keeps_the_warning() {
    let op = EngineOp::Simplify {
        expr: typed("solve(abs(x) = -x, x)"),
        options: SimplifyOptions::default(),
    };
    let (_, _, warning) = answer(op, EvalSettings::default());
    assert_eq!(warning.as_deref(), Some(UNSOLVED));
}

#[test]
fn an_undefined_condition_is_shown_back_for_its_own_reason() {
    let (_, _, warning) = solve("piecewise(x, 0/0 > 0, 1) = 0", &[]);
    assert_ne!(warning.as_deref(), Some(UNSOLVED));
}
