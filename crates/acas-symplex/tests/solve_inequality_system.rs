//! Solve of a system of relations in one unknown, a list or a chain: the values where every
//! relation holds, as one entry per piece, printed as for a lone inequality.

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

fn solve(text: &str) -> String {
    solve_in(&[], text)
}

fn simplified(text: &str) -> String {
    canonical_one(run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }))
}

#[test]
fn two_bounds_are_one_bounded_piece() {
    assert_eq!(solve("[x > 1, x < 3]"), "1 < x < 3");
    assert_eq!(solve("[x >= 1, x < 3]"), "1 <= x < 3");
    assert_eq!(solve("[2*x + 3 <= 11, x > 0, x > -5]"), "0 < x <= 4");
}

#[test]
fn a_chain_is_both_of_its_relations() {
    assert_eq!(solve("1 < x^2 < 4"), "-2 < x < -1 ; 1 < x < 2");
    assert_eq!(solve("-1 <= 2*x + 1 < 5"), "-1 <= x < 2");
}

#[test]
fn a_chain_may_be_an_item_of_a_list() {
    assert_eq!(solve("[1 < x^2 < 4, x > 0]"), "1 < x < 2");
}

#[test]
fn several_pieces_are_intersected_piece_by_piece() {
    assert_eq!(solve("[x^2 > 1, x < 5]"), "x < -1 ; 1 < x < 5");
    assert_eq!(solve("[x^2 > 4, x^2 < 9]"), "-3 < x < -2 ; 2 < x < 3");
}

#[test]
fn closed_ends_can_meet_in_a_point() {
    assert_eq!(solve("[x >= 1, x <= 1]"), "x = 1");
}

#[test]
fn contradicting_relations_have_no_solution() {
    assert_eq!(solve("[x > 3, x < 1]"), "(none)");
    assert_eq!(solve("[x > 1, x <= 1]"), "(none)");
}

#[test]
fn relations_that_always_hold_leave_every_value() {
    assert_eq!(solve("[x^2 >= 0, x^2 + 1 > 0]"), "x = @1");
}

#[test]
fn an_equation_in_the_list_keeps_the_roots_the_inequalities_allow() {
    assert_eq!(solve("[x^2 = 4, x > 0]"), "x = 2");
    assert_eq!(solve("[x^2 = 4, x > 5]"), "(none)");
}

#[test]
fn the_declared_range_of_the_unknown_applies() {
    assert_eq!(solve_in(&["x > 0"], "1 < x^2 < 4"), "1 < x < 2");
    assert_eq!(
        solve_in(&["x integer"], "[x > 0, x < 4]"),
        "x = 1 ; x = 2 ; x = 3"
    );
}

#[test]
fn a_relation_that_cannot_be_solved_echoes_the_system() {
    let system = "[sin(x) > 1/2, x < 3]";
    assert_eq!(echoed(run_in(&[], system, &[])), system);
}

#[test]
fn not_equal_cuts_a_system_in_one_unknown() {
    assert_eq!(solve("[x > 0, x /= 3]"), "0 < x < 3 ; x > 3");
}

#[test]
fn a_lone_not_equal_and_one_in_several_unknowns_stay_refused() {
    for (text, vars) in [("x /= 3", &[][..]), ("[x > 0, y /= 3]", &["x", "y"])] {
        match run_in(&[], text, vars) {
            Err(EngineError::Unsupported(message)) => {
                assert_eq!(message, "solving ≠ is not available yet", "{text}")
            }
            other => panic!("{text}: {other:?}"),
        }
    }
}

#[test]
fn the_expression_form_lists_the_pieces() {
    assert_eq!(simplified("solve([x > 1, x < 3], x)"), "[1 < x < 3]");
    assert_eq!(
        simplified("solve(1 < x^2 < 4, x)"),
        "[-2 < x < -1, 1 < x < 2]"
    );
}
