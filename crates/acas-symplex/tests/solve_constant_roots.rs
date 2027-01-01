//! Roots and interval ends that are constants written with logarithms: one that simplifies to a
//! shorter value is shown as that value, and one that does not stays.

mod common;
use common::*;

use acas_engine::{EngineOp, EvalSettings};
use acas_expr::{Name, print_canonical};

fn solve(text: &str) -> Vec<String> {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vec![Name::new("x")],
    };
    let results = run(op, EvalSettings::default()).expect("solve").results;
    results.iter().map(print_canonical).collect()
}

#[test]
fn logarithms_that_cancel_leave_the_number() {
    for (text, expected) in [
        ("2^(x^2 - 6*x - 5/2) = 16*sqrt(2)", &["x = 7", "x = -1"][..]),
        ("2^(x^2 - 6*x - 5/2) < 16*sqrt(2)", &["-1 < x < 7"]),
        ("2^(x^2 - 6*x - 5/2) <= 16*sqrt(2)", &["-1 <= x <= 7"]),
        ("2^(x^2 - 6*x - 5/2) > 16*sqrt(2)", &["x < -1", "x > 7"]),
    ] {
        assert_eq!(solve(text), expected, "{text}");
    }
}

#[test]
fn logarithms_that_do_not_cancel_stay() {
    for (text, expected) in [
        ("2^x = 3", &["x = ln(3)/ln(2)"][..]),
        ("2^x < 3", &["x < ln(3)/ln(2)"]),
        ("exp(x) = 5", &["x = ln(5)"]),
    ] {
        assert_eq!(solve(text), expected, "{text}");
    }
}
