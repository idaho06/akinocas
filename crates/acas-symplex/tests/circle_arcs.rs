//! Definite integrals of circle arcs with a symbolic radius: a declared radius gives a checked
//! value with `pi` or an inverse sine, and an undeclared one the `F(b) - F(a)` answer with its
//! warning.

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

#[test]
fn an_arc_with_a_declared_radius_has_a_checked_value() {
    let assumptions = ["a > 0", "b > 0"];
    let mut failures = Vec::new();
    for (text, expected) in [
        ("int(sqrt(a^2-x^2), x, 0, a)", "pi*a^2/4"),
        ("int(sqrt(a^2-x^2), x, -a, a)", "pi*a^2/2"),
        ("int(1/sqrt(a^2-x^2), x, 0, a)", "pi/2"),
        ("int(a/sqrt(a^2-x^2), x, -a, a)", "pi*a"),
        ("int(b*sqrt(1-x^2/a^2), x, -a, a)", "pi*a*b/2"),
        ("int(x^2*sqrt(a^2-x^2), x, 0, a)", "pi*a^4/16"),
        ("int(1/sqrt(a*x-x^2), x, 0, a)", "pi"),
        ("int((a^2-x^2)^(3/2), x, 0, a)", "3*pi*a^4/16"),
        ("int(1/sqrt(a^2-x^2), x, -a/2, a/2)", "pi/3"),
        ("int(sqrt(a^2-x^2), x, 0, a/2)", "pi*a^2/12 + sqrt(3)*a^2/8"),
        (
            "int(sqrt(a^2-x^2), x, 0, a/3)",
            "asin(1/3)*a^2/2 + sqrt(2)*a^2/9",
        ),
    ] {
        let out = run_in(&assumptions, typed(text));
        let got = out.results[0].clone();
        let printed = print_canonical(&got);
        let difference = build::add(vec![got, build::neg(typed(expected))]);
        let zero = print_canonical(&run_in(&assumptions, difference).results[0]);
        if out.warning.is_some() || printed.contains("ln(") || zero != "0" {
            failures.push(format!(
                "{text}: expected {expected}, got {printed}, warning {:?}",
                out.warning
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_arc_with_an_undeclared_radius_is_not_checked() {
    let text = "int(sqrt(a^2-x^2), x, 0, a)";
    let out = run_in(&[], typed(text));
    let warning = out.warning.as_deref().unwrap_or_default();
    assert!(
        warning.starts_with("Integral taken as F(b) - F(a)"),
        "{out:?}"
    );
    assert!(print_canonical(&out.results[0]).contains("ln("), "{out:?}");
}
