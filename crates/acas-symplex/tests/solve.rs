//! Solve (implementation-plan P4.15; ADR 0024: one entry per solution; derive-reference §2a,
//! §2b check 4, §7). Results are compared as canonical text.

use acas_engine::{
    CancelToken, Capability, Domain, Engine, EngineError, EngineOp, EngineOutput, EngineRequest,
    EngineResponse, EvalSettings, OpKind,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name, print_canonical};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn run_in(settings: EvalSettings, text: &str, vars: &[&str]) -> EngineResponse {
    let request = EngineRequest {
        op: EngineOp::Solve {
            expr: typed(text),
            vars: vars.iter().map(|v| Name::new(*v)).collect(),
        },
        env: Default::default(),
        settings,
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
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
    include_str!("fixtures/solve.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (left, expected) = l.split_once("==>").expect("`… ==> expected`");
            let (vars, input) = left.split_once('|').expect("`vars | input`");
            let vars = vars
                .split(',')
                .map(str::trim)
                .filter(|v| *v != "-")
                .map(String::from)
                .collect();
            (vars, input.trim().to_string(), expected.trim().to_string())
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
