//! Solve of a linear system of inequalities in several unknowns: one `[x = a, y = b]` entry per
//! corner point of the region, in ascending order, with a note that says what the region is.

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

/// The entries joined by ` ; ` and the note.
fn solve_in(assumptions: &[&str], text: &str, vars: &[&str]) -> (String, String) {
    let EngineOutput {
        results,
        note,
        warning,
    } = run_in(assumptions, text, vars).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    assert_eq!(warning, None, "{text}");
    let results: Vec<String> = results.iter().map(print_canonical).collect();
    (results.join(" ; "), String::from(note.unwrap_or_default()))
}

fn solve(text: &str) -> (String, String) {
    solve_in(&[], text, &[])
}

fn refusal(assumptions: &[&str], text: &str, vars: &[&str]) -> String {
    match run_in(assumptions, text, vars) {
        Err(EngineError::Unsupported(message)) => message.into(),
        other => panic!("{text}: {other:?}"),
    }
}

const BOUNDED: &str = "corner points of the region, bounded";
const UNBOUNDED: &str = "corner points of the region, unbounded";

#[test]
fn a_triangle_has_its_three_corners() {
    assert_eq!(
        solve("[x + y <= 4, x >= 0, y >= 0]"),
        (
            "[x = 0, y = 0] ; [x = 0, y = 4] ; [x = 4, y = 0]".into(),
            BOUNDED.into()
        )
    );
}

#[test]
fn the_named_unknowns_give_the_order() {
    assert_eq!(
        solve_in(&[], "[x + y <= 4, x >= 1, y >= 0]", &["y", "x"]).0,
        "[y = 0, x = 1] ; [y = 0, x = 4] ; [y = 3, x = 1]"
    );
}

#[test]
fn chains_are_two_constraints_each() {
    assert_eq!(
        solve("[0 <= x <= 2, 0 <= y <= 1]").0,
        "[x = 0, y = 0] ; [x = 0, y = 1] ; [x = 2, y = 0] ; [x = 2, y = 1]"
    );
}

#[test]
fn an_unbounded_region_says_so() {
    assert_eq!(
        solve("[x + y >= 8, x - y <= 2, x >= 0]"),
        ("[x = 0, y = 8] ; [x = 5, y = 3]".into(), UNBOUNDED.into())
    );
}

#[test]
fn an_equation_restricts_the_region_to_a_segment() {
    assert_eq!(
        solve("[x + y = 4, x >= 0, y >= 0]"),
        ("[x = 0, y = 4] ; [x = 4, y = 0]".into(), BOUNDED.into())
    );
}

#[test]
fn three_unknowns_have_corners_too() {
    assert_eq!(
        solve("[x + y + z <= 1, x >= 0, y >= 0, z >= 0]").0,
        "[x = 0, y = 0, z = 0] ; [x = 0, y = 0, z = 1] ; [x = 0, y = 1, z = 0] ; \
         [x = 1, y = 0, z = 0]"
    );
}

#[test]
fn a_vector_relation_holds_element_by_element() {
    assert_eq!(
        solve("[[[1, 1], [1, 0]] . [x, y] <= [4, 2], [x, y] >= [0, 0]]").0,
        "[x = 0, y = 0] ; [x = 0, y = 4] ; [x = 2, y = 0] ; [x = 2, y = 2]"
    );
    assert_eq!(solve("[x, x] >= [1, 2]").0, "x >= 2");
}

#[test]
fn corners_on_a_strict_boundary_are_named() {
    assert_eq!(
        solve("[x + y <= 4, x > 0, y >= 0]"),
        (
            "[x = 0, y = 0] ; [x = 0, y = 4] ; [x = 4, y = 0]".into(),
            format!("{BOUNDED}; not in the region: [x = 0, y = 0], [x = 0, y = 4]")
        )
    );
}

#[test]
fn superfluous_inequalities_are_named() {
    assert_eq!(
        solve("[x >= 0, y >= 0, x + y <= 4, 2x + y <= 6, x + 2y <= 10]"),
        (
            "[x = 0, y = 0] ; [x = 0, y = 4] ; [x = 2, y = 2] ; [x = 3, y = 0]".into(),
            format!("{BOUNDED}; superfluous: x + 2*y <= 10")
        )
    );
}

#[test]
fn an_empty_region_has_no_solution() {
    let none = (String::new(), "No solutions found".to_string());
    assert_eq!(solve("[x + y <= 1, x >= 1, y >= 1]"), none);
    // The closure is the point (1, 1), which the strict inequality leaves out.
    assert_eq!(solve("[x + y < 2, x >= 1, y >= 1]"), none);
}

#[test]
fn a_region_without_corners_echoes_the_system() {
    let note = "the region has no corner point".to_string();
    assert_eq!(
        solve_in(&[], "[x + y <= 1, x + y >= 0]", &[]),
        ("[x + y <= 1, x + y >= 0]".into(), note.clone())
    );
    assert_eq!(
        solve_in(&[], "[x + y <= 1]", &["x", "y"]),
        ("[x + y <= 1]".into(), note)
    );
}

#[test]
fn the_declared_range_is_a_constraint() {
    assert_eq!(
        solve_in(&["x > 0"], "[x + y <= 4, y >= 0]", &[]),
        (
            "[x = 0, y = 0] ; [x = 0, y = 4] ; [x = 4, y = 0]".into(),
            format!("{BOUNDED}; not in the region: [x = 0, y = 0], [x = 0, y = 4]")
        )
    );
}

#[test]
fn only_linear_systems_with_rational_coefficients_are_solved() {
    for text in ["[x*y <= 1, x >= 0]", "[x^2 + y^2 <= 1, x >= 0]"] {
        let message = refusal(&[], text, &[]);
        assert!(message.contains("linear"), "{message}");
        assert!(message.contains("plot"), "{message}");
    }
    let message = refusal(&[], "[a*x + y <= 1, y >= 0]", &["x", "y"]);
    assert!(message.contains("linear"), "{message}");
}

#[test]
fn integer_unknowns_are_refused() {
    let message = refusal(&["x integer"], "[x + y <= 4, x >= 0, y >= 0]", &[]);
    assert!(message.contains("integer"), "{message}");
}

#[test]
fn not_equal_is_refused_in_several_unknowns_too() {
    assert_eq!(
        refusal(&[], "[x + y <= 4, x /= y]", &[]),
        "solving ≠ is not available yet"
    );
}

#[test]
fn too_many_candidate_corners_are_too_large() {
    let items: Vec<String> = (1..=60).map(|k| format!("x + {k}*y + z <= {k}")).collect();
    let text = format!("[{}]", items.join(", "));
    assert!(matches!(
        run_in(&[], &text, &[]),
        Err(EngineError::TooLarge(_))
    ));
}

#[test]
fn the_expression_form_lists_the_corners() {
    assert_eq!(
        canonical_one_noted(run_default(EngineOp::Simplify {
            expr: typed("solve([x + y <= 4, x >= 0, y >= 0], [x, y])"),
            options: SimplifyOptions::default(),
        })),
        "[[x = 0, y = 0], [x = 0, y = 4], [x = 4, y = 0]]"
    );
}

/// The one result, whatever note or warning comes with it.
fn canonical_one_noted(response: EngineResponse) -> String {
    match response {
        Ok(output) if output.results.len() == 1 => print_canonical(&output.results[0]),
        other => format!("{other:?}"),
    }
}

#[test]
fn an_implied_inequality_that_touches_a_corner_is_superfluous() {
    let note = |text: &str| solve(text).1;
    assert_eq!(
        note("[5x + 10y <= 200, 4x + 2y <= 80, x + y <= 80/3, x >= 0, y >= 0]"),
        format!("{BOUNDED}; superfluous: x + y <= 80/3")
    );
    assert_eq!(
        note("[x >= 0, y >= 0, x >= 2y, y <= 4000]"),
        format!("{UNBOUNDED}; superfluous: x >= 0")
    );
}

#[test]
fn only_one_of_two_equal_inequalities_is_superfluous() {
    assert_eq!(
        solve("[x >= 0, y >= 0, x + y <= 4, 2x + 2y <= 8]").1,
        format!("{BOUNDED}; superfluous: 2*x + 2*y <= 8")
    );
}

#[test]
fn a_strict_inequality_that_excludes_a_point_is_not_superfluous() {
    assert_eq!(
        solve("[x >= 0, y >= 0, x + y <= 4, x < 4]").1,
        format!("{BOUNDED}; not in the region: [x = 4, y = 0]")
    );
    // Here the others exclude every point with x = 4 already.
    assert!(
        solve("[x >= 0, y >= 0, x + y < 4, x < 4]")
            .1
            .ends_with("superfluous: x < 4")
    );
}
