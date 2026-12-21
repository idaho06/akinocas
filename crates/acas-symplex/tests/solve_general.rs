//! General solve: every solution of a periodic equation as families in the integer parameter
//! `@n1`, checked as canonical text and, for a list of equations, numerically.

mod common;
use common::*;

use acas_engine::{
    AngleUnit, Domain, EngineError, EngineOp, EngineOutput, EngineResponse, EvalSettings,
};
use acas_expr::{Expr, Head, Name, print_canonical};

/// The warning of an answer that lists only principal solutions.
const PARTIAL: &str = "periodic equation: only its principal solutions are listed; give an \
                       interval to list the others";

fn general_in(settings: EvalSettings, text: &str, var: &str) -> EngineResponse {
    run(
        EngineOp::SolveGeneral {
            expr: typed(text),
            var: Some(Name::new(var)),
            interval: None,
        },
        settings,
    )
}

fn general(text: &str) -> EngineResponse {
    general_in(EvalSettings::default(), text, "x")
}

fn plain_solve(settings: EvalSettings, text: &str) -> EngineOutput {
    run(
        EngineOp::Solve {
            expr: typed(text),
            vars: vec![Name::new("x")],
        },
        settings,
    )
    .unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn output(response: EngineResponse) -> EngineOutput {
    response.unwrap_or_else(|e| panic!("{e:?}"))
}

/// The results of an answer with no note and no warning, as canonical text.
fn families_of(response: EngineResponse) -> Vec<String> {
    let out = output(response);
    assert_eq!(out.note, None, "{out:?}");
    assert_eq!(out.warning, None, "{out:?}");
    out.results.iter().map(print_canonical).collect()
}

fn families(text: &str) -> Vec<String> {
    families_of(general(text))
}

/// The results in text order, for answers whose order carries no meaning.
fn sorted(mut results: Vec<String>) -> Vec<String> {
    results.sort();
    results
}

fn complex() -> EvalSettings {
    EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    }
}

// ---- Families ----

#[test]
fn a_periodic_equation_gives_its_families() {
    let both = ["x = 2*pi*@n1 + pi/6", "x = 2*pi*@n1 + 5*pi/6"];
    assert_eq!(families("sin(x) = 1/2"), both);
    assert_eq!(families("sin(x)^3 = 1/8"), both);
    assert_eq!(families("tan(x) = 1"), ["x = pi*@n1 + pi/4"]);
    assert_eq!(families("cos(x) = 1"), ["x = 2*pi*@n1"]);
    assert_eq!(families("cos(x) = -1"), ["x = 2*pi*@n1 + pi"]);
    assert_eq!(
        families("sin(2*x) = 1/2"),
        ["x = pi*@n1 + pi/12", "x = pi*@n1 + 5*pi/12"]
    );
}

#[test]
fn families_half_a_period_apart_are_merged() {
    assert_eq!(families("sin(x) = 0"), ["x = pi*@n1"]);
    assert_eq!(families("cos(x) = 0"), ["x = pi*@n1 + pi/2"]);
    assert_eq!(families("sin(x) = cos(x)"), ["x = pi*@n1 + pi/4"]);
    // The constant solution 0 is a member of the family.
    assert_eq!(families("x*sin(x) = 0"), ["x = pi*@n1"]);
    let plus_minus = ["x = pi*@n1 + pi/6", "x = pi*@n1 - pi/6"];
    assert_eq!(sorted(families("sin(x)^2 = 1/4")), plus_minus);
    assert_eq!(sorted(families("abs(sin(x)) = 1/2")), plus_minus);
}

#[test]
fn merging_repeats_until_nothing_changes() {
    assert_eq!(families("sin(x) + sin(3*x) = 0"), ["x = pi*@n1/2"]);
    assert_eq!(
        families("sin(x)^4 + cos(x)^4 = 1/2"),
        ["x = pi*@n1/2 + pi/4"]
    );
    assert_eq!(
        sorted(families("sin(5*x) = sin(x)")),
        ["x = pi*@n1 + pi/6", "x = pi*@n1 - pi/6", "x = pi*@n1/2"]
    );
}

#[test]
fn families_a_third_of_a_period_apart_stay_separate() {
    assert_eq!(
        sorted(families("2*sin(x)^2 - sin(x) - 1 = 0")),
        [
            "x = 2*pi*@n1 + 7*pi/6",
            "x = 2*pi*@n1 + pi/2",
            "x = 2*pi*@n1 - pi/6",
        ]
    );
}

#[test]
fn a_family_that_is_not_linear_stays_as_it_is() {
    assert_eq!(
        families("sin(1/x) = 0"),
        ["x = 1/(2*pi*@n1)", "x = 1/(2*pi*@n1 + pi)"]
    );
}

#[test]
fn no_value_of_a_real_sine_is_no_solution() {
    let out = output(general("sin(x) = 2"));
    assert!(out.results.is_empty(), "{out:?}");
    assert_eq!(out.note.as_deref(), Some("No solutions found"));
    assert_eq!(out.warning, None);
}

#[test]
fn a_symbolic_value_gives_the_families() {
    assert_eq!(
        families("sin(x) = a"),
        ["x = asin(a) + 2*pi*@n1", "x = -asin(a) + 2*pi*@n1 + pi"]
    );
    assert_eq!(
        families("sin(x) = n"),
        ["x = asin(n) + 2*pi*@n1", "x = -asin(n) + 2*pi*@n1 + pi"]
    );
}

#[test]
fn degree_mode_gives_families_in_degrees() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    assert_eq!(
        families_of(general_in(degrees, "sin(x) = 1/2", "x")),
        ["x = 360*@n1 + 30", "x = 360*@n1 + 150"]
    );
}

#[test]
fn the_complex_domain_keeps_the_complex_families() {
    let beyond = families_of(general_in(complex(), "sin(x) = 2", "x"));
    assert_eq!(beyond.len(), 2, "{beyond:?}");
    assert!(beyond.iter().all(|f| f.contains("asin(2)")), "{beyond:?}");
    let cubed = families_of(general_in(complex(), "sin(x)^3 = 1/8", "x"));
    assert_eq!(cubed.len(), 6, "{cubed:?}");
}

#[test]
fn the_parameter_avoids_the_names_of_the_equation() {
    assert_eq!(
        families_of(general_in(EvalSettings::default(), "sin(n) = 1/2", "n")),
        ["n = 2*pi*@n1 + pi/6", "n = 2*pi*@n1 + 5*pi/6"]
    );
    assert_eq!(
        families("sin(x) = sin(pi/6 + 2*pi*@n1)"),
        ["x = 2*pi*@n2 + pi/6", "x = 2*pi*@n2 + 5*pi/6"]
    );
}

// ---- Answers that are Solve's own ----

#[test]
fn an_equation_that_is_not_periodic_gives_what_solve_gives() {
    for text in [
        "x^2 = 4",
        "x^3 = -8",
        "e^x = 1",
        "x - x = 0",
        "x + sin(x)^2 + cos(x)^2 = 2",
    ] {
        let settings = EvalSettings::default();
        assert_eq!(output(general(text)), plain_solve(settings, text), "{text}");
    }
    assert_eq!(
        output(general_in(complex(), "x^3 = 1", "x")),
        plain_solve(complex(), "x^3 = 1")
    );
}

#[test]
fn without_a_family_the_principal_solutions_carry_a_warning() {
    for text in ["sin(x^2) = 1/2", "sin(x)/x = 0"] {
        let out = output(general(text));
        let solve = plain_solve(EvalSettings::default(), text);
        assert!(!out.results.is_empty(), "{text}");
        assert_eq!(out.results, solve.results, "{text}");
        assert_eq!(out.warning.as_deref(), Some(PARTIAL), "{text}");
    }
}

#[test]
fn an_echoed_equation_has_no_warning() {
    for text in ["cos(x) = x", "sin(x - pi/3) = cos(x)"] {
        let out = output(general(text));
        assert_eq!(
            out.results,
            plain_solve(EvalSettings::default(), text).results,
            "{text}"
        );
        assert_eq!(out.warning, None, "{text}");
    }
}

#[test]
fn anything_but_one_equation_is_refused() {
    for text in ["[sin(x) = 0, x = 1]", "sin(x) > 1/2", "sin(x) != 0"] {
        assert_eq!(
            general(text),
            Err(EngineError::Unsupported(
                "general solve takes one equation; use solve".into()
            )),
            "{text}"
        );
    }
}

// ---- Numeric check ----

/// The value of `expr` with the names of `bound`.
fn value(expr: &Expr, bound: &[(&str, f64)]) -> f64 {
    match expr {
        Expr::Int(n) => n.to_string().parse().expect("an integer"),
        Expr::Sym(name) if name.as_str() == "pi" => std::f64::consts::PI,
        Expr::Sym(name) => {
            bound
                .iter()
                .find(|(n, _)| *n == name.as_str())
                .unwrap_or_else(|| panic!("unbound {}", name.as_str()))
                .1
        }
        Expr::Node(head, children) => {
            let c: Vec<f64> = children.iter().map(|c| value(c, bound)).collect();
            match head {
                Head::Add => c.iter().sum(),
                Head::Mul => c.iter().product(),
                Head::Neg => -c[0],
                Head::Div => c[0] / c[1],
                Head::Pow => c[0].powf(c[1]),
                Head::Eq => c[0] - c[1],
                Head::Fn(name) => match name.as_str() {
                    "sin" => c[0].sin(),
                    "cos" => c[0].cos(),
                    "tan" => c[0].tan(),
                    "abs" => c[0].abs(),
                    "sqrt" => c[0].sqrt(),
                    other => panic!("unknown function {other}"),
                },
                other => panic!("unknown head {other:?}"),
            }
        }
        other => panic!("unknown leaf {other:?}"),
    }
}

#[test]
fn every_member_of_a_family_solves_its_equation() {
    for text in [
        "sin(x) = 1/2",
        "sin(x) = 0",
        "cos(x) = 0",
        "sin(x) = cos(x)",
        "x*sin(x) = 0",
        "sin(x)^2 = 1/4",
        "abs(sin(x)) = 1/2",
        "sin(x) + sin(3*x) = 0",
        "sin(x)^4 + cos(x)^4 = 1/2",
        "sin(5*x) = sin(x)",
        "2*sin(x)^2 - sin(x) - 1 = 0",
        "tan(x) = 1",
        "sin(2*x) = 1/2",
    ] {
        let equation = typed(text);
        let out = output(general(text));
        assert!(!out.results.is_empty(), "{text}");
        for result in &out.results {
            let Expr::Node(Head::Eq, sides) = result else {
                panic!("{text}: {result:?}");
            };
            for n in -3..=3 {
                let x = value(&sides[1], &[("@n1", f64::from(n))]);
                let residual = value(&equation, &[("x", x)]);
                assert!(
                    residual.abs() < 1e-9,
                    "{text}: {} at n = {n} leaves {residual}",
                    print_canonical(result)
                );
            }
        }
    }
}
