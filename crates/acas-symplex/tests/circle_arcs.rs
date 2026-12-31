//! Definite integrals of circle arcs with symbolic radius: the `F(b) - F(a)` answer whose
//! logarithms of imaginary numbers cancel is written without them, and one where they do not
//! cancel stays. The warning of that answer stays in every case.

mod common;
use common::*;

use acas_engine::{Assumption, EngineOp, EngineOutput, EvalSettings, SimplifyOptions};
use acas_expr::{build, print_canonical};

fn run_in(assumptions: &[&str], expr: acas_expr::Expr) -> EngineOutput {
    let settings = EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    };
    let op = EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    };
    run(op, settings).unwrap_or_else(|e| panic!("{e:?}"))
}

fn integral(assumptions: &[&str], text: &str) -> EngineOutput {
    let out = run_in(assumptions, typed(text));
    let warning = out.warning.as_deref().unwrap_or_default();
    assert!(
        warning.starts_with("Integral taken as F(b) - F(a)"),
        "{text}: {out:?}"
    );
    out
}

#[test]
fn an_arc_area_is_written_with_pi() {
    let mut failures = Vec::new();
    for (text, expected) in [
        ("int(sqrt(a^2-x^2), x, 0, a)", "pi*a^2/4"),
        ("int(sqrt(a^2-x^2), x, -a, a)", "pi*a^2/2"),
        ("int(1/sqrt(a^2-x^2), x, 0, a)", "pi/2"),
        ("int(a/sqrt(a^2-x^2), x, -a, a)", "pi*a"),
        ("int(b*sqrt(1-x^2/a^2), x, -a, a)", "pi*a*b/2"),
        ("int(x^2*sqrt(a^2-x^2), x, 0, a)", "pi*a^4/16"),
        ("int(1/sqrt(a*x-x^2), x, 0, a)", "pi"),
    ] {
        let assumptions = ["a > 0", "b > 0"];
        let got = integral(&assumptions, text).results.remove(0);
        let printed = print_canonical(&got);
        let difference = build::add(vec![got, build::neg(typed(expected))]);
        let zero = print_canonical(&run_in(&assumptions, difference).results[0]);
        if printed.contains("ln(") || zero != "0" {
            failures.push(format!("{text}: expected {expected}, got {printed}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn logarithms_that_do_not_cancel_stay() {
    for (assumptions, text) in [
        (&["a > 0"][..], "int(sqrt(a^2-x^2), x, 0, a/2)"),
        (&[], "int(sqrt(r^2-x^2), x, 0, r)"),
    ] {
        let got = print_canonical(&integral(assumptions, text).results[0]);
        assert!(got.contains("ln("), "{text}: {got}");
    }
}
