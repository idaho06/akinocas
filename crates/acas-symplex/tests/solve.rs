//! Solve: one entry per solution. Results are compared as canonical text.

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
        Ok(EngineOutput {
            results,
            note,
            warning: None,
        }) if results.is_empty() => {
            assert_eq!(note.as_deref(), Some("No solutions found"), "{text}");
            "(none)".to_string()
        }
        Ok(EngineOutput {
            results,
            note: None,
            warning: None,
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

/// `(vars, input, expected)`.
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
    // Branch does not apply to Solve, and the domain does not hide complex roots.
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
    // Like a lone inequality; a system of equations is solved for all its variables.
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
    // The index `k` of the sum is bound, so `x` is the only variable and needs no choice.
    assert_eq!(solve("x = sum(k, k, 1, 3)", &[]), "x = 6");
}

// ---- Linear systems with symbolic coefficients ----

/// The `value` of `name = value` in a one-vector solution, in the order of the vector.
fn entries(text: &str, vars: &[&str]) -> Vec<String> {
    let Ok(EngineOutput {
        results,
        note: None,
        warning: None,
    }) = run_in(EvalSettings::default(), text, vars)
    else {
        panic!("{text}: no solution vector");
    };
    assert_eq!(results.len(), 1, "{text}: one solution vector");
    let acas_expr::Expr::Node(acas_expr::Head::Vector, items) = &results[0] else {
        panic!("{text}: {:?}", results[0]);
    };
    items.iter().map(print_canonical).collect()
}

#[test]
fn two_free_unknowns_are_numbered_in_the_order_of_the_unknowns() {
    let items = entries("[x + y + z = 1, 2*x + 2*y + 2*z = 2]", &["x", "y", "z"]);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0], "x = @1");
    assert_eq!(items[1], "y = @2");
    // The dependent unknown is `1 - @1 - @2` in whatever term order the printer gives it.
    assert!(items[2].starts_with("z = "), "{items:?}");
    for part in ["1", "@1", "@2"] {
        assert!(items[2].contains(part), "{items:?}");
    }
}

#[test]
fn unknowns_are_given_in_any_order_and_answered_in_that_order() {
    assert_eq!(
        entries("[x + y = 27, 2*x + 2*y = 54]", &["y", "x"]),
        ["y = @1", "x = 27 - @1"]
    );
}

#[test]
fn a_system_with_more_names_than_equations_needs_the_unknowns() {
    match run_in(
        EvalSettings::default(),
        "[a*x + b*y = c, d*x + h*y = f]",
        &[],
    ) {
        Err(EngineError::Unsupported(message)) => assert_eq!(
            message,
            "name the unknowns: the system has more variables than equations (use vars)"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_nonlinear_system_is_still_solved() {
    assert_eq!(
        solve("[x^2 + y^2 = 1, y = x]", &["x", "y"]),
        "[x = sqrt(2)/2, y = sqrt(2)/2] ; [x = -(sqrt(2)/2), y = -(sqrt(2)/2)]"
    );
}

#[test]
fn a_numeric_system_keeps_its_answer_with_or_without_the_unknowns() {
    assert_eq!(solve("[x + y = 27, x - y = 5]", &[]), "[x = 16, y = 11]");
    assert_eq!(
        solve("[x + y = 27, x - y = 5]", &["x", "y"]),
        "[x = 16, y = 11]"
    );
}
