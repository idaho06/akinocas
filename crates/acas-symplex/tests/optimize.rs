//! `maximize(f, constraints)` and `minimize(f, constraints)`: a linear objective over linear
//! constraints, answered as the optimal corner points followed by the value, with a note where
//! the answer needs one.

mod common;
use common::*;

use acas_engine::{EngineError, EngineOp, EngineOutput, EngineResponse, SimplifyOptions};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::print_canonical;

fn simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

/// The canonical text of the one result and the note.
fn answer(text: &str) -> (String, String) {
    let EngineOutput { results, note, .. } =
        simplify(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    assert_eq!(results.len(), 1, "{text}: {results:?}");
    (
        print_canonical(&results[0]),
        note.unwrap_or_default().to_string(),
    )
}

fn plain(text: &str) -> String {
    let (result, note) = answer(text);
    assert_eq!(note, "", "{text}");
    result
}

#[test]
fn a_maximum_is_the_corner_and_the_value() {
    assert_eq!(
        plain("maximize(3x + 2y, [x + y <= 4, x >= 0, y >= 0])"),
        "[[x = 4, y = 0], 12]"
    );
}

#[test]
fn a_minimum_over_an_equation_and_inequalities_is_exact() {
    assert_eq!(
        plain(
            "minimize(0.4x + 0.5y, [0.5x + 0.5y = 6000, 0.6x + 0.4y >= 6000, \
             0.3x + 0.1y <= 2700])"
        ),
        "[[x = 7500, y = 4500], 5250]"
    );
}

#[test]
fn one_unknown_and_a_single_relation_work() {
    assert_eq!(plain("maximize(3x, x <= 2)"), "[[x = 2], 6]");
    assert_eq!(plain("minimize(x + 5, 1 <= x <= 2)"), "[[x = 1], 6]");
}

#[test]
fn no_variable_is_assumed_non_negative() {
    assert_eq!(plain("minimize(x, [x >= -7, x <= 1])"), "[[x = -7], -7]");
}

#[test]
fn a_vector_relation_is_a_constraint() {
    assert_eq!(
        plain("maximize(x + 2y, [[[1, 1], [1, 0]] . [x, y] <= [4, 2], [x, y] >= [0, 0]])"),
        "[[x = 0, y = 4], 8]"
    );
}

#[test]
fn an_edge_of_optima_lists_both_ends() {
    let (result, note) = answer("maximize(x + y, [x + y <= 4, x >= 0, y >= 0])");
    assert_eq!(result, "[[x = 0, y = 4], [x = 4, y = 0], 4]");
    assert!(
        note.contains("every point between them is optimal"),
        "{note}"
    );
}

#[test]
fn an_unbounded_region_can_have_a_finite_optimum() {
    assert_eq!(
        plain("maximize(-10x + 30y, [y <= 4000, x >= 0, y >= 0, x >= 2y])"),
        "[[x = 8000, y = 4000], 40000]"
    );
}

#[test]
fn an_unbounded_objective_is_infinite() {
    let (result, note) = answer("maximize(x, [x >= 0])");
    assert_eq!(result, "inf");
    assert!(note.contains("no maximum"), "{note}");
    let (result, note) = answer("minimize(x + y, [x <= 1])");
    assert_eq!(result, "-inf");
    assert!(note.contains("no minimum"), "{note}");
}

#[test]
fn an_unbounded_objective_names_the_unknowns() {
    let (_, note) = answer("maximize(x + y, [x + y <= k, x >= 0, y >= 0])");
    assert_eq!(
        note,
        "the objective has no maximum over the region; unknowns: k, x, y"
    );
    let (_, note) = answer("minimize(x, [x <= 1])");
    assert_eq!(
        note,
        "the objective has no minimum over the region; unknowns: x"
    );
}

#[test]
fn an_optimal_ray_is_noted() {
    let (result, note) = answer("minimize(y, [y >= 0, x >= 0])");
    assert_eq!(result, "[[x = 0, y = 0], 0]");
    assert!(note.contains("optimal"), "{note}");
}

#[test]
fn an_empty_region_has_no_solution() {
    for text in [
        "maximize(x, [x >= 1, x <= 0])",
        "maximize(x, [x < 1, x > 1])",
    ] {
        assert_eq!(answer(text), ("[]".into(), "No solutions found".into()));
    }
}

#[test]
fn a_strict_boundary_is_approached_and_not_attained() {
    let (result, note) = answer("maximize(x, [x + y < 4, x >= 0, y >= 0])");
    assert_eq!(result, "[[x = 4, y = 0], 4]");
    assert!(note.contains("not attained"), "{note}");
}

#[test]
fn only_linear_problems_are_solved() {
    for text in ["maximize(x*y, [x <= 1, y <= 1])", "maximize(x, [x^2 <= 1])"] {
        match simplify(text) {
            Err(EngineError::Unsupported(message)) => {
                assert!(message.contains("linear"), "{message}");
            }
            other => panic!("{text}: {other:?}"),
        }
    }
}

#[test]
fn the_names_are_reserved() {
    for text in ["maximize := 1", "minimize(x) := x"] {
        assert!(parse(text, &ParseContext::default()).is_err(), "{text}");
    }
}
