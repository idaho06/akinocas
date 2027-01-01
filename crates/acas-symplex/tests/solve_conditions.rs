//! Solve of conditions joined by `and` and `or`: the pieces in one unknown, the region in several,
//! the constraints of `maximize`, and what stays refused.

mod common;
use common::*;

use acas_engine::{
    Assumption, EngineError, EngineOp, EngineOutput, EngineResponse, EvalSettings, SimplifyOptions,
};
use acas_expr::{Name, print_canonical};

fn run_in(assumptions: &[&str], text: &str, vars: &[&str]) -> EngineResponse {
    let settings = EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    };
    run(
        EngineOp::Solve {
            expr: typed(text),
            vars: vars.iter().map(|v| Name::new(*v)).collect(),
        },
        settings,
    )
}

/// The pieces joined by ` ; `, or `(none)` with the note "No solutions found".
fn solve_in(assumptions: &[&str], text: &str) -> String {
    match run_in(assumptions, text, &[]) {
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

fn simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

fn refusal(response: EngineResponse) -> String {
    match response {
        Err(EngineError::Unsupported(message)) => message.into(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn conditions_in_one_unknown_give_their_pieces() {
    let mut failures = Vec::new();
    for (input, expected) in [
        ("x > 1 and x < 3", "1 < x < 3"),
        ("x < 1 or x > 3", "x < 1 ; x > 3"),
        ("x < 1 or x >= 1", "x = @1"),
        ("x < 0 and x > 0", "(none)"),
        ("x^2 > 4 or x = 0", "x < -2 ; x = 0 ; x > 2"),
        ("x^2 = 1 or x > 1", "x = -1 ; x >= 1"),
        ("abs(x) <= 1 and x /= 1", "-1 <= x < 1"),
        ("(x < 0 or x > 2) and x < 5", "x < 0 ; 2 < x < 5"),
        ("0 < x < 3 or x = 7", "0 < x < 3 ; x = 7"),
        // The domain of the root belongs to its own relation only.
        ("sqrt(x) > 2 or x < -3", "x < -3 ; x > 4"),
        ("sqrt(x) < 2 and x < 100", "0 <= x < 4"),
        ("[x > 0 or x < -5, x < 3]", "x < -5 ; 0 < x < 3"),
        ("[abs(x) <= 1, x /= 1]", "-1 <= x < 1"),
    ] {
        let got = solve_in(&[], input);
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_declared_range_cuts_the_union() {
    assert_eq!(solve_in(&["x > 0"], "x > 1 or x < -1"), "x > 1");
}

#[test]
fn a_condition_with_a_part_that_cannot_be_solved_echoes_it() {
    let input = "sin(x) > 1/2 or x > 3";
    assert_eq!(echoed(run_in(&[], input, &[])), input);
}

#[test]
fn several_unknowns_read_and_as_a_list() {
    let answers = |text: &str| {
        let out = run_in(&[], text, &["x", "y"]).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        let results: Vec<String> = out.results.iter().map(print_canonical).collect();
        (results, out.note, out.warning)
    };
    assert_eq!(
        answers("x >= 0 and y >= 0 and x + y <= 4"),
        answers("[x >= 0, y >= 0, x + y <= 4]")
    );
}

#[test]
fn several_unknowns_refuse_or() {
    assert_eq!(
        refusal(run_in(&[], "x > 0 or y > 0", &["x", "y"])),
        "solve takes `or` with one unknown only"
    );
}

#[test]
fn the_constraints_of_maximize_read_and_as_a_list() {
    let answer = |text: &str| {
        let out = simplify(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        out.results.iter().map(print_canonical).collect::<Vec<_>>()
    };
    assert_eq!(
        answer("maximize(3x + 2y, x + y <= 4 and x <= 3 and x >= 0 and y >= 0)"),
        answer("maximize(3x + 2y, [x + y <= 4, x <= 3, x >= 0, y >= 0])")
    );
}

#[test]
fn the_constraints_of_maximize_refuse_or() {
    assert_eq!(
        refusal(simplify("maximize(x, x < 1 or x > 3)")),
        "`or` cannot be used in the constraints of maximize or minimize"
    );
}

#[test]
fn general_solve_takes_one_equation() {
    let general = |text: &str| {
        refusal(run_default(EngineOp::SolveGeneral {
            expr: typed(text),
            var: None,
            interval: None,
        }))
    };
    assert_eq!(general("x > 0 and x < 1"), general("0 < x < 1"));
}

#[test]
fn the_expression_form_lists_the_pieces_of_an_or() {
    assert_eq!(
        canonical_one(simplify("solve(x < 1 or x > 3, x)")),
        "[x < 1, x > 3]"
    );
}
