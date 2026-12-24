//! A bound variable and a declaration of the same name: the variable of a definite integral, a
//! sum, a product, a limit or a list generator runs over the limits the node gives it, so a
//! declared range of the name says nothing about it.

mod common;
use common::*;

use acas_engine::{AngleUnit, Assumption, Domain, EngineOp, EvalSettings, SimplifyOptions};

fn declared(base: EvalSettings, assumptions: &[&str]) -> EvalSettings {
    EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..base
    }
}

fn simplified(text: &str, settings: EvalSettings) -> String {
    canonical_one(run(
        EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        settings,
    ))
}

/// The canonical answer of Simplify on `text` with `assumptions` declared.
fn answer(text: &str, assumptions: &[&str]) -> String {
    simplified(text, declared(EvalSettings::default(), assumptions))
}

/// Asserts that `text`, whose bound variable is `x`, gives `expected` whatever range `x` is
/// declared with.
fn assert_ignores_the_range(text: &str, expected: &str) {
    for assumptions in [
        &[][..],
        &["x real"],
        &["x > 0"],
        &["x < 0"],
        &["x >= 0"],
        &["x > 5", "x < 7"],
    ] {
        assert_eq!(
            answer(text, assumptions),
            expected,
            "{text} {assumptions:?}"
        );
    }
}

#[test]
fn a_definite_integral_runs_over_its_own_limits() {
    assert_ignores_the_range("int(abs(x), x, -1, 1)", "1");
    assert_ignores_the_range("int(abs(x), x, -2, 1)", "5/2");
    assert_ignores_the_range("int(sqrt(x^2), x, -1, 1)", "1");
    assert_ignores_the_range("int(sign(x), x, -1, 1)", "0");
}

#[test]
fn a_sum_and_a_product_run_over_their_own_limits() {
    assert_ignores_the_range("sum(abs(x), x, -2, 2)", "6");
    assert_ignores_the_range("prod(abs(x), x, -3, -1)", "6");
}

#[test]
fn a_limit_approaches_from_its_own_side() {
    assert_ignores_the_range("lim(abs(x)/x, x, 0, left)", "-1");
    assert_ignores_the_range("lim(abs(x)/x, x, 0, right)", "1");
}

#[test]
fn a_list_generator_runs_over_its_own_limits() {
    assert_ignores_the_range("vector(abs(x), x, -2, 1)", "[2, 1, 0, 1]");
    assert_ignores_the_range("iterates(abs(x) - 3, x, 1, 2)", "[1, -2, -1]");
}

#[test]
fn nested_binders_of_one_name_and_of_two() {
    assert_ignores_the_range("int(int(abs(x), x, -1, 1)*abs(x), x, -1, 1)", "1");
    assert_ignores_the_range("int(int(y^2, y, -1, 1)*abs(x), x, -1, 1)", "2/3");
}

#[test]
fn a_list_of_integrals_and_an_integral_in_a_sum() {
    assert_ignores_the_range("[int(abs(x), x, -1, 1), sum(abs(x), x, -1, 1)]", "[1, 2]");
    assert_ignores_the_range("2*int(abs(x), x, -1, 1) + 1", "3");
}

#[test]
fn the_other_operations_ignore_the_range_too() {
    let settings = || declared(EvalSettings::default(), &["x > 0"]);
    let approximate = EngineOp::Approximate {
        expr: typed("int(abs(x), x, -1, 1)"),
        digits: 6,
    };
    assert_eq!(canonical_one(run(approximate, settings())), "1");
    let check = EngineOp::Check(typed("int(abs(x), x, -1, 1) = 1"));
    assert_eq!(canonical_one(run(check, settings())), "true");
    let solve = EngineOp::Solve {
        expr: typed("k = int(abs(x), x, -1, 1)"),
        vars: Vec::new(),
    };
    assert_eq!(canonical_one(run(solve, settings())), "k = 1");
}

#[test]
fn an_integer_is_continuous_in_an_integral_only() {
    assert_eq!(
        answer("int(sin(n*pi), n, 0, 1)", &["n integer"]),
        answer("int(sin(n*pi), n, 0, 1)", &[])
    );
    assert_eq!(answer("sum(sin(n*pi), n, 1, m)", &["n integer"]), "0");
    assert_eq!(
        answer("sum(abs(n), n, -2, 2)", &["n integer", "n > 0"]),
        "6"
    );
}

#[test]
fn a_limit_of_integration_keeps_the_declaration() {
    assert_eq!(answer("int(x, x, 0, abs(x))", &["x > 0"]), "x^2/2");
    assert_eq!(
        answer("int(abs(x), x, 0, 1) + abs(x)", &["x > 0"]),
        "x + 1/2"
    );
}

#[test]
fn a_variable_free_in_the_answer_keeps_the_declaration() {
    assert_eq!(answer("diff(abs(x), x)", &["x > 0"]), "1");
    assert_eq!(answer("diff(abs(x), x)", &["x < 0"]), "-1");
    assert_eq!(answer("int(abs(x), x)", &["x > 0"]), "x^2/2");
}

#[test]
fn a_parameter_keeps_the_declaration() {
    assert_eq!(answer("int(1/x^b, x, 1, inf)", &["b > 1"]), "1/(b - 1)");
    assert_eq!(
        answer("int(1/x^b, x, 1, inf)", &["b > 1", "x > 0"]),
        "1/(b - 1)"
    );
    assert_eq!(answer("int(abs(a), x, 0, 1)", &["a > 0", "x < 0"]), "a");
}

#[test]
fn an_integral_left_unevaluated_keeps_its_variable() {
    for text in ["int(x^x, x, 0, 1)", "sum(1/(x^x + 1), x, 1, inf)"] {
        let undeclared = answer(text, &[]);
        assert!(undeclared.contains(", x,"), "{undeclared}");
        assert_eq!(answer(text, &["x > 0"]), undeclared);
    }
}

#[test]
fn degrees_and_the_complex_domain() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    assert_eq!(
        simplified(
            "sum(abs(sin(90*x)), x, -2, 2)",
            declared(degrees.clone(), &["x > 0"])
        ),
        simplified("sum(abs(sin(90*x)), x, -2, 2)", degrees)
    );
    let complex = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    assert_eq!(
        simplified("int(abs(x), x, -1, 1)", declared(complex, &["x > 0"])),
        "1"
    );
}

#[test]
fn a_derivative_inside_the_body_is_in_the_bound_variable() {
    assert_ignores_the_range("int(diff(abs(x)*x, x), x, -1, 1)", "2");
    assert_ignores_the_range("int(int(abs(x), x), x, -1, 1)", "0");
    assert_ignores_the_range("sum(diff(abs(x)*x, x), x, -2, 1)", "8");
    assert_ignores_the_range("sum(taylor(x^2, x, 2, 1) + abs(x), x, -2, 1)", "-20");
}
