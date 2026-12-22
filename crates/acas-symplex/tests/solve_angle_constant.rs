//! Solve and general solve of equations whose unknown is multiplied by a common constant inside
//! the angle functions, such as `pi` or `pi/180`: families, interval solutions and plain
//! solve, checked as canonical text and numerically.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineOutput, EngineResponse, EvalSettings};
use acas_expr::{Expr, Head, Name, print_canonical, substitute};

fn general(text: &str, var: &str, interval: Option<(&str, &str)>) -> EngineResponse {
    run(
        EngineOp::SolveGeneral {
            expr: typed(text),
            var: Some(Name::new(var)),
            interval: interval.map(|(lower, upper)| (typed(lower), typed(upper))),
        },
        EvalSettings::default(),
    )
}

fn solve(text: &str) -> EngineOutput {
    run_default(EngineOp::Solve {
        expr: typed(text),
        vars: vec![Name::new("x")],
    })
    .unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn output(response: EngineResponse) -> EngineOutput {
    response.unwrap_or_else(|e| panic!("{e:?}"))
}

fn texts(out: &EngineOutput) -> Vec<String> {
    out.results.iter().map(print_canonical).collect()
}

fn between(text: &str, lower: &str, upper: &str) -> Vec<String> {
    texts(&output(general(text, "x", Some((lower, upper)))))
}

fn sides(expr: &Expr) -> (&Expr, &Expr) {
    match expr {
        Expr::Node(Head::Eq, children) => (&children[0], &children[1]),
        other => panic!("not an equation: {}", print_canonical(other)),
    }
}

fn numeric(expr: Expr) -> f64 {
    let text = print_canonical(&expr);
    let out = output(run_default(EngineOp::Approximate { expr, digits: 15 }));
    let value = print_canonical(&out.results[0]);
    value.parse().unwrap_or_else(|_| panic!("{text}: {value}"))
}

/// The values of the solutions `x = …`, each family at `@n1` from -2 to 2, after checking that
/// every one satisfies `equation`.
fn satisfying(equation: &str, out: &EngineOutput) -> Vec<f64> {
    let equation_ast = typed(equation);
    let (lhs, rhs) = sides(&equation_ast);
    let mut values = Vec::new();
    for result in &out.results {
        let (_, family) = sides(result);
        for n in ["-2", "-1", "0", "1", "2"] {
            let value = substitute(family, &[(Expr::Sym(Name::new("@n1")), typed(n))]);
            let pair = [(Expr::Sym(Name::new("x")), value.clone())];
            let residual = numeric(substitute(lhs, &pair)) - numeric(substitute(rhs, &pair));
            assert!(
                residual.abs() < 1e-8,
                "{equation}: {} leaves {residual}",
                print_canonical(&value)
            );
            values.push(numeric(value));
        }
    }
    values
}

#[test]
fn angles_in_degrees_are_solved_between_limits() {
    assert_eq!(
        between("sin(x*deg) = cos(x*deg)", "0", "360"),
        ["x = 45", "x = 225"]
    );
}

#[test]
fn a_solution_on_the_upper_limit_is_listed() {
    let equation = "sin(4*x*deg) = cos(x*deg)";
    let out = output(general(equation, "x", Some(("0", "90"))));
    let values = satisfying(equation, &out);
    // Five copies of each solution, one for every `@n1` the helper tries.
    let distinct: Vec<f64> = values.iter().step_by(5).copied().collect();
    assert_eq!(distinct.len(), 3, "{:?}", texts(&out));
    for (got, expected) in distinct.iter().zip([18.0, 30.0, 90.0]) {
        assert!((got - expected).abs() < 1e-8, "{distinct:?}");
    }
}

#[test]
fn pi_in_the_angles_gives_families() {
    let equation = "sin(2*pi*x) = cos(pi*x)";
    let out = output(general(equation, "x", None));
    assert_eq!(out.results.len(), 3, "{:?}", texts(&out));
    assert!(
        texts(&out).iter().all(|t| t.contains("@n1")),
        "{:?}",
        texts(&out)
    );
    satisfying(equation, &out);
}

#[test]
fn pi_in_the_angles_is_solved_between_limits() {
    assert_eq!(
        between("sin(2*pi*x) = cos(pi*x)", "0", "1"),
        ["x = 1/6", "x = 1/2", "x = 5/6"]
    );
}

#[test]
fn plain_solve_lists_principal_solutions_and_warns() {
    let equation = "sin(2*pi*x) = cos(pi*x)";
    let out = solve(equation);
    satisfying(equation, &out);
    assert_eq!(
        out.warning.as_deref(),
        Some("periodic equation: only its principal solutions are listed; try General solve")
    );
}

#[test]
fn a_negative_coefficient_is_solved() {
    assert_eq!(
        between("sin(-pi*x) = cos(pi*x)", "0", "2"),
        ["x = 3/4", "x = 7/4"]
    );
}

#[test]
fn the_unknown_may_have_any_name() {
    let out = output(general("sin(pi*t) = cos(pi*t)", "t", Some(("0", "1"))));
    assert_eq!(texts(&out), ["t = 1/4"]);
}

#[test]
fn too_many_solutions_are_refused_by_name() {
    let refusal = general("sin(pi*x) = cos(pi*x)", "x", Some(("0", "10^4")));
    assert!(
        format!("{refusal:?}").contains("more than 1000 solutions"),
        "{refusal:?}"
    );
}

#[test]
fn other_coefficients_stay_unsolved() {
    for text in [
        "sin(a*x) = cos(a*x)",
        "sin(pi*x) = cos(x)",
        "x + sin(pi*x) = 2",
    ] {
        let results = texts(&solve(text));
        assert!(
            results.len() == 1 && !results[0].starts_with("x = "),
            "{text}: {results:?}"
        );
    }
}

#[test]
fn a_scaled_equation_without_solutions_answers_as_an_unscaled_one() {
    let (scaled, plain) = ("sin(pi*x) = cos(pi*x) + 5", "sin(x) = cos(x) + 5");
    let shape = |out: EngineOutput| {
        let values: Vec<bool> = texts(&out).iter().map(|t| t.starts_with("x = ")).collect();
        (values, out.note)
    };
    assert_eq!(shape(solve(scaled)), shape(solve(plain)));
    for interval in [None, Some(("0", "2"))] {
        assert_eq!(
            shape(output(general(scaled, "x", interval))),
            shape(output(general(plain, "x", interval))),
            "{interval:?}"
        );
    }
}

#[test]
fn a_phase_shift_or_another_constant_gives_only_true_solutions() {
    for equation in [
        "sin(pi*x + pi/4) = cos(pi*x)",
        "sin(sqrt(2)*x) = cos(sqrt(2)*x)",
    ] {
        let out = output(general(equation, "x", None));
        eprintln!("{equation}: {:?}", texts(&out));
        if texts(&out).iter().all(|t| t.starts_with("x = ")) {
            satisfying(equation, &out);
        }
    }
}
