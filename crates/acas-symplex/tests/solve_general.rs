//! General solve: every solution of a periodic equation as families in the integer parameter
//! `@n1`, checked as canonical text and, for a list of equations, numerically; and the
//! solutions between two limits.

mod common;
use common::*;

use acas_engine::{
    AngleUnit, CancelToken, Domain, Engine, EngineError, EngineOp, EngineOutput, EngineResponse,
    Env, EnvDef, EvalSettings,
};
use acas_expr::build::{int, sym};
use acas_expr::{Expr, Head, Name, print_canonical};
use acas_symplex::SymplexEngine;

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

// ---- Complex periods of exponentials and hyperbolics ----

/// The families of `text` in the complex domain: `count` of them, each in the parameter and `i`.
fn assert_complex_families(settings: EvalSettings, text: &str, count: usize) {
    let results = families_of(general_in(settings, text, "x"));
    assert_eq!(results.len(), count, "{text}: {results:?}");
    for family in &results {
        assert!(family.contains("@n1"), "{text}: {results:?}");
        assert!(family.contains('i'), "{text}: {results:?}");
    }
}

#[test]
fn the_complex_domain_gives_the_families_of_exponentials() {
    for text in ["e^x = 1", "exp(x) = 2", "2^x = 8"] {
        assert_complex_families(complex(), text, 1);
    }
    assert_complex_families(complex(), "exp(2 - x^2) = exp(-x)", 2);
    assert_complex_families(complex(), "exp(2x) + 2exp(x) + 1 = z", 2);
}

#[test]
fn the_complex_domain_gives_the_families_of_hyperbolics() {
    assert_complex_families(complex(), "cosh(x) = 1", 1);
    let tanh = families_of(general_in(complex(), "tanh(x) = 2", "x"));
    assert!(tanh.iter().all(|f| f.contains("@n1")), "{tanh:?}");
    let sinh = families_of(general_in(complex(), "sinh(x) = 0", "x"));
    assert!(sinh.iter().all(|f| f.contains("@n1")), "{sinh:?}");
}

#[test]
fn an_unknown_declared_complex_gives_the_families_too() {
    let settings = declared(EvalSettings::default(), &["x complex"]);
    assert_complex_families(settings, "e^x = 1", 1);
}

#[test]
fn an_exponential_that_takes_no_value_is_no_solution() {
    let out = output(general_in(complex(), "e^x = 0", "x"));
    assert!(out.results.is_empty(), "{out:?}");
    assert_eq!(out.note.as_deref(), Some("No solutions found"));
    assert_eq!(out.warning, None);
}

#[test]
fn plain_solve_of_a_complex_exponential_warns() {
    for text in ["e^x = 1", "cosh(x) = 1", "2^x = 8"] {
        let out = plain_solve(complex(), text);
        assert_eq!(
            out.warning.as_deref(),
            Some("periodic equation: only its principal solutions are listed; try General solve"),
            "{text}"
        );
    }
}

#[test]
fn plain_solve_of_a_real_exponential_does_not_warn() {
    for text in ["e^x = 2", "cosh(x) = 2", "2^x = 8"] {
        let out = plain_solve(EvalSettings::default(), text);
        assert_eq!(out.warning, None, "{text}: {out:?}");
    }
}

#[test]
fn a_power_with_the_unknown_in_its_base_is_not_periodic() {
    assert_eq!(plain_solve(complex(), "x^2 = e").warning, None);
}

#[test]
fn an_exponential_without_a_family_does_not_ask_for_an_interval() {
    let out = output(general_in(complex(), "x*e^x = 1", "x"));
    assert!(!out.results.is_empty(), "{out:?}");
    // An interval lists real solutions only, so it does not list the other complex ones.
    assert_eq!(
        out.warning.as_deref(),
        Some("only the principal solutions are listed")
    );
}

// ---- An imaginary coefficient of the unknown ----

#[test]
fn an_exponential_of_an_imaginary_multiple_is_periodic_for_a_real_unknown() {
    for text in ["exp(i*x) = 1", "e^(i*x) = 1"] {
        assert_eq!(families(text), ["x = 2*pi*@n1"], "{text}");
    }
    let base_two = families("2^(i*x) = 1");
    assert_eq!(base_two.len(), 1, "{base_two:?}");
    assert!(base_two[0].contains("@n1"), "{base_two:?}");
    assert_eq!(
        plain_solve(EvalSettings::default(), "e^(i*x) = 1")
            .warning
            .as_deref(),
        Some("periodic equation: only its principal solutions are listed; try General solve")
    );
}

// ---- Nested exponentials ----

#[test]
fn a_nested_exponential_without_a_principal_root_is_not_without_solutions() {
    // `e^x = 2*pi*n*i` has solutions for every `n` but 0, the principal one.
    let general = output(general_in(complex(), "exp(exp(x)) = 1", "x"));
    assert_eq!(general.note, None, "{general:?}");
    echoed(Ok(general));
    let plain = plain_solve(complex(), "exp(exp(x)) = 1");
    assert_eq!(plain.note, None, "{plain:?}");
    echoed(Ok(plain));
}

#[test]
fn an_equation_without_a_value_still_has_no_solution() {
    let none = Some("No solutions found");
    assert_eq!(plain_solve(complex(), "e^x = 0").note.as_deref(), none);
    let real = plain_solve(EvalSettings::default(), "exp(exp(x)) = 1");
    assert_eq!(real.note.as_deref(), none);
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
fn an_echoed_equation_keeps_the_warning_of_solve() {
    for text in ["cos(x) = x", "sin(x - pi/3) = cos(x)"] {
        let out = output(general(text));
        let plain = plain_solve(EvalSettings::default(), text);
        assert_eq!(out.results, plain.results, "{text}");
        assert_eq!(out.warning, plain.warning, "{text}");
        echoed(Ok(out));
    }
}

#[test]
fn anything_but_one_equation_is_refused() {
    for text in ["[sin(x) = 0, x = 1]", "sin(x) > 1/2", "sin(x) /= 0"] {
        assert_eq!(
            general(text),
            Err(EngineError::Unsupported(
                "general solve takes one equation; use solve".into()
            )),
            "{text}"
        );
    }
}

// ---- Solutions between two limits ----

fn between_op(text: &str, lower: Expr, upper: Expr) -> EngineOp {
    EngineOp::SolveGeneral {
        expr: typed(text),
        var: Some(Name::new("x")),
        interval: Some((lower, upper)),
    }
}

fn between_in(settings: EvalSettings, text: &str, lower: &str, upper: &str) -> EngineResponse {
    run(between_op(text, typed(lower), typed(upper)), settings)
}

fn between(text: &str, lower: &str, upper: &str) -> EngineResponse {
    between_in(EvalSettings::default(), text, lower, upper)
}

fn solutions(text: &str, lower: &str, upper: &str) -> Vec<String> {
    families_of(between(text, lower, upper))
}

fn assert_none(response: EngineResponse) {
    let out = output(response);
    assert!(out.results.is_empty(), "{out:?}");
    assert_eq!(out.note.as_deref(), Some("No solutions found"));
    assert_eq!(out.warning, None);
}

#[test]
fn the_solutions_of_an_interval_are_listed_ascending() {
    // Both ends are included.
    assert_eq!(
        solutions("sin(x) = 0", "0", "2*pi"),
        ["x = 0", "x = pi", "x = 2*pi"]
    );
    assert_eq!(
        solutions("sin(x) = 1/2", "0", "2*pi"),
        ["x = pi/6", "x = 5*pi/6"]
    );
    // The pole 0 is left out.
    assert_eq!(
        solutions("sin(x)/x = 0", "-10", "10"),
        [
            "x = -(3*pi)",
            "x = -(2*pi)",
            "x = -pi",
            "x = pi",
            "x = 2*pi",
            "x = 3*pi",
        ]
    );
    assert_eq!(
        solutions("sin(x^2) = 1/2", "0", "3"),
        [
            "x = sqrt(pi/6)",
            "x = sqrt(5*pi/6)",
            "x = sqrt(13*pi/6)",
            "x = sqrt(17*pi/6)",
        ]
    );
}

#[test]
fn an_interval_also_filters_an_equation_that_is_not_periodic() {
    assert_eq!(solutions("x^2 = 4", "0", "5"), ["x = 2"]);
    assert_eq!(solutions("x^2 = 4", "2", "2"), ["x = 2"]);
}

#[test]
fn an_interval_without_a_solution_says_so() {
    assert_none(between("sin(x) = 2", "0", "5"));
    assert_none(between("x^2 = 4", "3", "5"));
}

#[test]
fn degree_mode_takes_the_limits_in_degrees() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    assert_eq!(
        families_of(between_in(degrees, "sin(x) = 1/2", "0", "360")),
        ["x = 30", "x = 150"]
    );
}

#[test]
fn an_interval_makes_the_unknown_real_in_the_complex_domain() {
    assert_eq!(
        families_of(between_in(complex(), "sin(x)^3 = 1/8", "0", "2*pi")),
        ["x = pi/6", "x = 5*pi/6"]
    );
}

#[test]
fn the_limits_are_evaluated_like_the_equation() {
    let both = ["x = 0", "x = pi", "x = 2*pi"];
    assert_eq!(solutions("sin(x) = 0", "0", "360deg"), both);
    assert_eq!(
        solutions("sin(x) = 0", "0", "gcd(8, 12)"),
        ["x = 0", "x = pi"]
    );

    let mut request = request(
        between_op("sin(x) = 0", int(0), sym("a")),
        EvalSettings::default(),
    );
    request.env = Env {
        defs: vec![EnvDef {
            target: sym("a"),
            value: typed("2*pi"),
        }],
    };
    let response = SymplexEngine::new().run(&request, &CancelToken::new());
    assert_eq!(families_of(response), both);
}

#[test]
fn a_reserved_bound_variable_in_a_limit_is_refused() {
    let sum = Expr::Node(Head::Sum, vec![sym("i"), sym("i"), int(1), int(3)]);
    let response = run_default(between_op("sin(x) = 0", int(0), sum));
    assert!(
        matches!(response, Err(EngineError::Unsupported(ref m)) if m.starts_with("`i`")),
        "{response:?}"
    );
}

fn refusal(response: EngineResponse) -> String {
    match response {
        Err(EngineError::Unsupported(message) | EngineError::Math(message)) => message.to_string(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn limits_that_make_no_interval_are_refused() {
    for (lower, upper, message) in [
        ("0", "a", "the limits must be real numbers"),
        ("i", "1", "the limits must be real numbers"),
        ("0", "inf", "the limits must be finite"),
        ("-inf", "0", "the limits must be finite"),
        ("1", "0", "the lower limit is above the upper limit"),
    ] {
        assert_eq!(
            refusal(between("sin(x) = 0", lower, upper)),
            message,
            "[{lower}, {upper}]"
        );
    }
}

#[test]
fn a_set_that_cannot_be_listed_is_refused() {
    for text in ["sin(x) = a", "cos(x) = x"] {
        assert_eq!(
            refusal(between(text, "0", "5")),
            "the solutions in this interval are not known",
            "{text}"
        );
    }
}

#[test]
fn more_than_a_thousand_solutions_are_refused() {
    for upper in ["10^4", "10^5"] {
        assert_eq!(
            refusal(between("tan(x) = 1", "0", upper)),
            "more than 1000 solutions in this interval; give a shorter one",
            "{upper}"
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

#[test]
fn a_real_equation_with_only_complex_roots_has_no_solution() {
    for text in [
        "cos(x)^2 + 1 = 0",
        "4*cos(x)^4 - 4*cos(x)^2 + 2*sin(x)^2 + 2*cos(x)^2 + 1 = 0",
    ] {
        let out = output(general(text));
        assert!(out.results.is_empty(), "{text}: {out:?}");
        assert_eq!(out.note.as_deref(), Some("No solutions found"), "{text}");
        assert_eq!(out.warning, None, "{text}");
    }
}

#[test]
fn an_equation_with_no_readable_families_is_echoed() {
    let out = output(general("sin(x)^3 + cos(x) = 1/3"));
    let results: Vec<String> = out.results.iter().map(print_canonical).collect();
    assert_eq!(results, ["sin(x)^3 + cos(x) - 1/3 = 0"]);
}

#[test]
fn an_interval_with_no_readable_solutions_is_refused() {
    let response = between("sin(x)^3 + cos(x) = 1/3", "0", "2*pi");
    assert_eq!(
        response,
        Err(EngineError::Unsupported(
            "the solutions in this interval are not known".into()
        ))
    );
}
