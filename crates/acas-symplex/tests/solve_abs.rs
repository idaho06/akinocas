//! Solve of an equation with one absolute value: the roots of both branches, the candidates
//! that fail the equation dropped, and an echo (never a wrong answer) where the roots cannot
//! be checked or the domain is complex.

mod common;
use common::*;

use acas_engine::{Domain, EngineOp, EngineOutput, EvalSettings};
use acas_expr::{Name, print_canonical};

/// The solutions as a sorted list of canonical texts: the order of the two branches is not
/// part of the result.
fn solve_in(settings: EvalSettings, text: &str, vars: &[&str]) -> Vec<String> {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vars.iter().map(|v| Name::new(*v)).collect(),
    };
    match common::run(op, settings) {
        Ok(EngineOutput {
            results,
            note,
            warning: None,
        }) if results.is_empty() => {
            assert_eq!(note.as_deref(), Some("No solutions found"), "{text}");
            vec!["(none)".to_string()]
        }
        Ok(EngineOutput {
            results,
            note: None,
            warning,
        }) => {
            let mut texts: Vec<String> = results.iter().map(print_canonical).collect();
            texts.sort();
            // An echo is told apart from roots by its warning.
            if let Some(warning) = warning {
                assert!(warning.starts_with("could not solve"), "{text}: {warning}");
                texts.insert(0, "(echo)".to_string());
            }
            texts
        }
        other => vec![format!("{other:?}")],
    }
}

fn solve(text: &str, vars: &[&str]) -> Vec<String> {
    solve_in(EvalSettings::default(), text, vars)
}

#[test]
fn one_absolute_value_gives_both_branches() {
    assert_eq!(solve("abs(x - 1) = 3", &[]), ["x = -2", "x = 4"]);
    assert_eq!(solve("abs(2*x + 1) = 5", &[]), ["x = -3", "x = 2"]);
    assert_eq!(solve("5 = abs(2*x + 1)", &[]), ["x = -3", "x = 2"]);
    assert_eq!(solve("abs(x^2 - 1) = 3", &[]), ["x = -2", "x = 2"]);
    assert_eq!(solve("abs(2*x - 1) = x", &[]), ["x = 1", "x = 1/3"]);
}

#[test]
fn a_candidate_that_fails_the_equation_is_dropped() {
    assert_eq!(solve("abs(x - 1) = 2*x - 5", &[]), ["x = 4"]);
    assert_eq!(solve("abs(x - 1) = 5 - 2*x", &[]), ["x = 2"]);
    assert_eq!(solve("x*abs(x) = 4", &[]), ["x = 2"]);
    assert_eq!(solve("abs(x) + x = 4", &[]), ["x = 2"]);
}

#[test]
fn a_symbolic_root_is_kept_when_the_equation_holds_for_it() {
    assert_eq!(solve("abs(x - a) = 3", &["x"]), ["x = a + 3", "x = a - 3"]);
}

#[test]
fn an_equation_without_a_solution_has_none() {
    assert_eq!(solve("abs(x) = -1", &[]), ["(none)"]);
    assert_eq!(solve("abs(x) = x - 2", &[]), ["(none)"]);
}

#[test]
fn a_root_that_cannot_be_checked_is_an_echo() {
    // `x = a + 1` fails for a < 0, so no root is claimed.
    assert_eq!(
        solve("abs(x - 1) = a", &["x"]),
        ["(echo)", "abs(x - 1) - a = 0"]
    );
}

#[test]
fn an_identity_branch_is_an_echo() {
    assert_eq!(solve("abs(x) = x", &[]), ["(echo)", "abs(x) - x = 0"]);
}

#[test]
fn two_absolute_values_are_an_echo() {
    assert_eq!(
        solve("abs(x) + abs(x - 1) = 3", &[]),
        ["(echo)", "abs(x) + abs(x - 1) - 3 = 0"]
    );
}

#[test]
fn over_the_complex_numbers_the_equation_is_a_circle_and_is_an_echo() {
    let settings = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    assert_eq!(
        solve_in(settings, "abs(x - 1) = 3", &[]),
        ["(echo)", "abs(x - 1) - 3 = 0"]
    );
}
