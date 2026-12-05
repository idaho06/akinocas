//! Solve (implementation-plan P4.15; ADR 0024: one entry per solution; derive-reference §2a,
//! §2b check 4, §7). Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{
    Capability, Domain, Engine, EngineError, EngineOp, EngineOutput, EngineResponse, EvalSettings,
    OpKind,
};
use acas_expr::{Name, print_canonical};
use acas_symplex::SymplexEngine;

fn run_in(settings: EvalSettings, text: &str, vars: &[&str]) -> EngineResponse {
    common::run(
        EngineOp::Solve {
            expr: typed(text),
            vars: vars.iter().map(|v| Name::new(*v)).collect(),
        },
        settings,
    )
}

/// The solutions joined by ` ; `, or `(none)` with the note "No solutions found".
fn solve_in(settings: EvalSettings, text: &str, vars: &[&str]) -> String {
    match run_in(settings, text, vars) {
        Ok(EngineOutput { results, note }) if results.is_empty() => {
            assert_eq!(note.as_deref(), Some("No solutions found"), "{text}");
            "(none)".to_string()
        }
        Ok(EngineOutput {
            results,
            note: None,
        }) => results
            .iter()
            .map(print_canonical)
            .collect::<Vec<_>>()
            .join(" ; "),
        other => format!("{other:?}"),
    }
}

fn solve(text: &str, vars: &[&str]) -> String {
    solve_in(EvalSettings::default(), text, vars)
}

/// `(vars, input, expected)` from tests/fixtures/solve.txt.
fn golden() -> Vec<(Vec<String>, String, String)> {
    golden_lines(include_str!("fixtures/solve.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let (vars, input) = left.split_once('|').expect("`vars | input`");
            let vars = vars
                .split(',')
                .map(str::trim)
                .filter(|v| *v != "-")
                .map(String::from)
                .collect();
            (vars, input.trim().to_string(), expected)
        })
        .collect()
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (vars, input, expected) in golden() {
        let vars: Vec<&str> = vars.iter().map(String::as_str).collect();
        let got = solve(&input, &vars);
        if got != expected {
            failures.push(format!(
                "{vars:?} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 12);
}

#[test]
fn complex_roots_are_found_in_the_real_domain_too() {
    // Check 4: Branch does not apply to Solve, and the domain does not hide complex roots.
    let complex = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    let expected = "x = -2 ; x = 1 + sqrt(3)*i ; x = 1 - sqrt(3)*i";
    assert_eq!(solve("x^3 = -8", &[]), expected);
    assert_eq!(solve_in(complex, "x^3 = -8", &[]), expected);
}

#[test]
fn the_chosen_variable_is_solved_for() {
    assert_eq!(solve("a*x + b = 0", &["a"]), "a = -(b/x)");
}

#[test]
fn an_inequality_inside_a_system_is_refused() {
    // Like a lone inequality (P4.15); a system of equations is solved for all its variables.
    assert!(matches!(
        run_in(EvalSettings::default(), "[x + y < 3, x - y = 1]", &[]),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn several_variables_need_a_choice() {
    assert!(matches!(
        run_in(EvalSettings::default(), "a*x + b = 0", &[]),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn inequalities_are_not_solved_yet() {
    match run_in(EvalSettings::default(), "2*x + 3 < 11", &[]) {
        Err(EngineError::Unsupported(message)) => {
            assert_eq!(message, "solving inequalities is not available yet")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_capabilities_list_solve() {
    assert!(
        SymplexEngine::new()
            .capabilities()
            .supports(&Capability::Op(OpKind::Solve))
    );
}

#[test]
fn a_bound_variable_is_no_candidate_for_the_unknown() {
    // P5.0a (Phase 4 follow-up 2): the index `k` of the sum is bound, so `x` is the only
    // variable and needs no choice.
    assert_eq!(solve("x = sum(k, k, 1, 3)", &[]), "x = 6");
}
