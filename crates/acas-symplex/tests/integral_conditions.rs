//! Definite integrals whose value holds under a condition on a parameter: `piecewise`, with the
//! integral itself for the other case, where the engine gives a condition, and a plain value with
//! a warning where it does not.

mod common;
use common::*;

use acas_engine::{CancelToken, EngineOp, EvalOrder, EvalSettings, SimplifyOptions, run_ordered};
use acas_expr::{Name, print_canonical};
use acas_symplex::SymplexEngine;

fn simplify_in(settings: EvalSettings, text: &str) -> (String, Option<String>) {
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    let (results, _, warning) = answer(op, settings);
    assert_eq!(results.len(), 1, "{text}: {results:?}");
    (results[0].clone(), warning)
}

fn simplify(assumptions: &[&str], text: &str) -> (String, Option<String>) {
    simplify_in(declared(EvalSettings::default(), assumptions), text)
}

const CONDITIONAL: [(&str, &str); 3] = [
    (
        "int(1/(x^2+a^2), x, 0, 1)",
        "piecewise(atan(1/a)/a, a /= 0, int(1/(a^2 + x^2), x, 0, 1))",
    ),
    (
        "int(1/(x^2+a^2), x, 0, inf)",
        "piecewise(pi/(2*abs(a)), a /= 0, int(1/(a^2 + x^2), x, 0, inf))",
    ),
    (
        "int(1/(x^2+a^2)^(3/2), x, 0, 1)",
        "piecewise(1/(a^2*sqrt(a^2 + 1)), a /= 0, int(1/(a^2 + x^2)^(3/2), x, 0, 1))",
    ),
];

#[test]
fn a_value_that_needs_a_nonzero_parameter_carries_that_condition() {
    for (text, expected) in CONDITIONAL {
        assert_eq!(simplify(&[], text), (expected.to_owned(), None), "{text}");
    }
}

#[test]
fn a_conditional_integral_simplifies_to_itself() {
    for (_, text) in CONDITIONAL {
        assert_eq!(simplify(&[], text), (text.to_owned(), None), "{text}");
    }
}

#[test]
fn a_declaration_that_settles_the_condition_gives_the_plain_value() {
    let text = "int(1/(x^2+a^2), x, 0, 1)";
    assert_eq!(simplify(&["a > 0"], text), ("atan(1/a)/a".to_owned(), None));
}

#[test]
fn an_integral_without_a_conditional_value_stays() {
    let text = "int(1/(x + a), x, 0, 1)";
    let (answer, _) = simplify(&[], text);
    assert!(!answer.contains("piecewise"), "{answer}");
}

/// Integrals whose value the engine gives without a condition, although it is undefined at
/// zero: the value stays plain, and a warning says where it holds.
const UNDEFINED_AT_ZERO: [(&str, &str, &str); 3] = [
    (
        "int(sqrt(x^2+a^2), x, 0, 1)",
        "-(a^2*ln(2*abs(a)))/2 + a^2*ln(2*sqrt(a^2 + 1) + 2)/2 + sqrt(a^2 + 1)/2",
        "holds only where a /= 0",
    ),
    (
        "int(1/sqrt(x^2+a^2), x, 0, 1)",
        "ln(2*sqrt(a^2 + 1) + 2) - ln(2*abs(a))",
        "holds only where a /= 0",
    ),
    (
        "int(1/sqrt(c*x), x, 1, 4)",
        "2/sqrt(c)",
        "holds only where c /= 0",
    ),
];

/// The answer and warning of a Simplify request sent as the app sends one: each inner node first,
/// as a request of its own.
fn simplify_in_steps(text: &str) -> (String, Option<String>) {
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    let mut req = request(op, EvalSettings::default());
    req.order = EvalOrder::InnermostFirst;
    let out = run_ordered(&mut SymplexEngine::new(), &req, &CancelToken::new())
        .unwrap_or_else(|e| panic!("{text}: {e:?}"));
    (
        print_canonical(&out.results[0]),
        out.warning.map(String::from),
    )
}

#[test]
fn a_value_that_is_undefined_at_zero_warns_where_it_holds() {
    for (text, value, warning) in UNDEFINED_AT_ZERO {
        let expected = (value.to_owned(), Some(warning.to_owned()));
        assert_eq!(simplify(&[], text), expected, "{text}");
        assert_eq!(simplify_in_steps(text), expected, "{text}");
    }
}

#[test]
fn a_value_defined_for_every_declared_parameter_has_no_warning() {
    for (assumptions, text) in [
        (&["a > 0"][..], "int(sqrt(x^2+a^2), x, 0, 1)"),
        (&["a > 0"], "int(1/sqrt(x^2+a^2), x, 0, 1)"),
        (&["a > 0"], "int(1/sqrt(a^2-x^2), x, -a/2, a/2)"),
        (&["a > 0"], "int(sqrt(a^2-x^2), x, 0, a)"),
        (&["n > 0"], "int(x^n*(1-x), x, 0, 1)"),
        (&[], "int(a*x, x, 0, 1)"),
        (&[], "int(x/sqrt(x^2+1), x, 0, 1)"),
        // The integrand shows the condition by itself.
        (&[], "int(1/a, x, 0, 1)"),
    ] {
        let (answer, warning) = simplify(assumptions, text);
        assert_eq!(warning, None, "{text}: {answer}");
        assert!(!answer.contains("piecewise"), "{text}: {answer}");
        assert!(!answer.starts_with("int("), "{text}: {answer}");
    }
}

#[test]
fn an_integral_inside_an_expression_is_its_value() {
    let text = "int(1/sqrt(c*x), x, 1, 4) - 2/sqrt(c)";
    for (answer, _) in [simplify(&[], text), simplify_in_steps(text)] {
        assert_eq!(answer, "0", "{text}");
    }
    let text = "2*int(sqrt(x^2+a^2), x, 0, 1)";
    for (answer, warning) in [simplify(&[], text), simplify_in_steps(text)] {
        assert!(!answer.contains("piecewise"), "{answer}");
        assert_eq!(warning.as_deref(), Some("holds only where a /= 0"));
    }
}

#[test]
fn a_letter_bound_outside_the_integral_is_not_warned_about() {
    let text = "int(int(sqrt(x^2+y^2), x, 0, 1), y, 0, 1)";
    for (answer, warning) in [simplify(&[], text), simplify_in_steps(text)] {
        assert!(!answer.contains("piecewise"), "{answer}");
        assert!(!warning.unwrap_or_default().contains("holds only where"));
    }
    let text = "iterate(int(1/sqrt(u*x), x, 1, 4), u, 2, 1)";
    assert_eq!(simplify(&[], text).1, None, "{text}");
}

#[test]
fn a_derivative_of_an_integral_still_depends_on_its_letter() {
    let text = "diff(int(sqrt(x^2+a^2), x, 0, 1), a)";
    for (_, warning) in [simplify(&[], text), simplify_in_steps(text)] {
        assert_eq!(
            warning.as_deref(),
            Some("holds only where a /= 0"),
            "{text}"
        );
    }
}

#[test]
fn an_equation_with_an_integral_is_solved() {
    for text in [
        "int(1/sqrt(c*x), x, 1, 4) = 1",
        "iterate(u, u, int(1/sqrt(c*x), x, 1, 4), 1) = 1",
    ] {
        let op = EngineOp::Solve {
            expr: typed(text),
            vars: vec![Name::new("c")],
        };
        let (results, _, warning) = answer(op, EvalSettings::default());
        assert_eq!(results, ["c = 4"], "{text}");
        // The unknown is what is asked for, so nothing is said of its values.
        assert_eq!(warning, None, "{text}");
    }
}

#[test]
fn an_equation_with_an_integral_warns_about_its_parameters_alone() {
    let solve = |text: &str, vars: &[&str]| {
        let op = EngineOp::Solve {
            expr: typed(text),
            vars: vars.iter().map(|name| Name::new(*name)).collect(),
        };
        answer(op, EvalSettings::default()).2
    };
    let text = "int(1/sqrt(c*x), x, 1, 4) = 1";
    assert_eq!(solve(text, &[]), None, "{text}");
    let text = "int(1/sqrt(c*x), x, 1, 4) < 1";
    assert_eq!(solve(text, &["c"]), None, "{text}");
    let text = "int(1/sqrt(b*x), x, 1, 4) = c";
    assert_eq!(
        solve(text, &["c"]).as_deref(),
        Some("holds only where b /= 0"),
        "{text}"
    );
    let text = "solve(int(1/sqrt(c*x), x, 1, 4) = 1, c)";
    assert_eq!(simplify(&[], text), ("[c = 4]".to_owned(), None), "{text}");
    let op = EngineOp::SolveGeneral {
        expr: typed("int(1/sqrt(c*x), x, 1, 4) = 1"),
        var: Some(Name::new("c")),
        interval: None,
    };
    assert_eq!(answer(op, EvalSettings::default()).2, None);
}

#[test]
fn a_check_of_an_integral_against_its_value_is_decided() {
    let text = "int(1/sqrt(c*x), x, 1, 4) = 2/sqrt(c)";
    let (results, note, warning) = answer(EngineOp::Check(typed(text)), EvalSettings::default());
    assert_eq!(results, ["true"], "{text}");
    assert_eq!(note.as_deref(), Some("holds only where c /= 0"), "{text}");
    // The note says it once.
    assert_eq!(warning, None, "{text}");
}

#[test]
fn a_possible_pole_inside_the_interval_is_not_hidden_by_a_condition() {
    // With `a` between 0 and 1 the integrand has a pole in the interval.
    for text in [
        "int(1/(x^2 - a^2), x, 0, 1)",
        "int(1/(x^2 - a^2)^2, x, 0, 1)",
        "int(1/(a*x - 1)^2, x, 0, 1)",
        "int(1/(x - a)^2, x, 0, 1)",
    ] {
        let (answer, warning) = simplify(&[], text);
        assert!(
            answer.starts_with("int(") || warning.is_some(),
            "{text}: {answer}"
        );
    }
}
