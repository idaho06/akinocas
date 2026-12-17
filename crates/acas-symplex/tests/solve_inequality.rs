//! Solve of an inequality in one unknown: one entry per piece of the solution set, ascending —
//! a chained relation for a bounded piece, a half line as a relation, a point as an equation —
//! `x = @1` for every value, no entry for none, and the inequality echoed when the engine cannot
//! solve it. Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{
    Assumption, Domain, EngineError, EngineOp, EngineOutput, EngineResponse, EvalSettings,
    SimplifyOptions,
};
use acas_expr::build::*;
use acas_expr::{ChainKind, Head, Name, print_canonical};

fn settings(assumptions: &[&str]) -> EvalSettings {
    EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    }
}

fn run_in(settings: EvalSettings, text: &str, vars: &[&str]) -> EngineResponse {
    run(
        EngineOp::Solve {
            expr: typed(text),
            vars: vars.iter().map(|v| Name::new(*v)).collect(),
        },
        settings,
    )
}

/// The pieces joined by ` ; `, or `(none)` with the note "No solutions found".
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

fn solve(text: &str) -> String {
    solve_in(EvalSettings::default(), text, &[])
}

/// The canonical text of the one result of Simplify on `text`.
fn simplified(text: &str) -> String {
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    match run_default(op) {
        Ok(output) => {
            assert_eq!(output.results.len(), 1, "{text}");
            print_canonical(&output.results[0])
        }
        other => panic!("{text}: {other:?}"),
    }
}

// ---- The book's inequalities and the half-line forms ----

#[test]
fn a_linear_inequality_is_a_half_line() {
    assert_eq!(solve("2*x < 12"), "x < 6");
    assert_eq!(solve("-2*x < 12"), "x > -6");
    assert_eq!(solve("2*x + 3 <= 11"), "x <= 4");
    assert_eq!(solve("x >= 1"), "x >= 1");
}

#[test]
fn a_bounded_piece_is_one_chained_entry() {
    assert_eq!(solve("abs(x) < 3"), "-3 < x < 3");
    assert_eq!(solve("x^2 <= 4"), "-2 <= x <= 2");
    assert_eq!(solve("1/x > 1"), "0 < x < 1");
    assert_eq!(solve("sqrt(x) < 2"), "0 <= x < 4");
    assert_eq!(solve("ln(x) < 1"), "0 < x < e");
}

#[test]
fn several_pieces_are_several_entries_ascending() {
    assert_eq!(solve("x^2 > 4"), "x < -2 ; x > 2");
    assert_eq!(solve("x^3 - x < 0"), "x < -1 ; 0 < x < 1");
    assert_eq!(solve("abs(x - 1) > 2"), "x < -1 ; x > 3");
    assert_eq!(solve("x^2 - 2 > 0"), "x < -sqrt(2) ; x > sqrt(2)");
    assert_eq!(solve("(x - 1)*(x + 2) >= 0"), "x <= -2 ; x >= 1");
    assert_eq!(solve("(x - 1)^2 > 0"), "x < 1 ; x > 1");
}

#[test]
fn a_transcendental_end_is_an_exact_expression() {
    assert_eq!(solve("exp(x) > 2"), "x > ln(2)");
}

#[test]
fn the_boundary_at_a_pole_is_open_where_derive_closes_it() {
    assert_eq!(solve("(x - 1)/(x + 1) <= 0"), "-1 < x <= 1");
}

#[test]
fn the_right_side_moves_to_the_left() {
    assert_eq!(solve("x + 1 < 2*x - 5"), "x > 6");
    assert_eq!(solve("5 > x^2"), "-sqrt(5) < x < sqrt(5)");
}

// ---- No solution, one point, every value ----

#[test]
fn no_solution_is_no_entry_with_the_note() {
    assert_eq!(solve("x^2 < 0"), "(none)");
}

#[test]
fn a_single_point_is_an_equation() {
    assert_eq!(solve("x^2 <= 0"), "x = 0");
    assert_eq!(solve("(x - 1)^2 <= 0"), "x = 1");
}

#[test]
fn every_value_is_the_arbitrary_constant() {
    assert_eq!(solve("x^2 + 1 > 0"), "x = @1");
    assert_eq!(solve("x^2 >= 0"), "x = @1");
}

// ---- Declarations and the domain setting ----

#[test]
fn a_positive_unknown_keeps_the_positive_part() {
    assert_eq!(solve_in(settings(&["x > 0"]), "x^2 < 4", &[]), "0 < x < 2");
}

#[test]
fn an_integer_unknown_lists_its_values() {
    assert_eq!(
        solve_in(settings(&["x integer"]), "x^2 < 4", &[]),
        "x = -1 ; x = 0 ; x = 1"
    );
}

#[test]
fn the_unknown_is_real_in_the_complex_domain_too() {
    let complex = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    assert_eq!(solve_in(complex, "x^2 > 4", &[]), "x < -2 ; x > 2");
}

// ---- Echo and refusals ----

#[test]
fn an_inequality_symplex_cannot_solve_is_echoed_as_typed() {
    assert_eq!(solve("sin(x) > 1/2"), "sin(x) > 1/2");
    assert_eq!(
        solve_in(EvalSettings::default(), "x^2 < a", &["x"]),
        "x^2 < a"
    );
}

#[test]
fn several_unknowns_need_a_choice() {
    assert!(matches!(
        run_in(EvalSettings::default(), "x + y < 3", &[]),
        Err(EngineError::Unsupported(message)) if message == "choose a variable"
    ));
}

#[test]
fn not_equal_is_refused() {
    match run_in(EvalSettings::default(), "x /= 3", &[]) {
        Err(EngineError::Unsupported(message)) => {
            assert_eq!(message, "solving ≠ is not available yet")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_inequality_in_a_system_is_refused() {
    match run_in(EvalSettings::default(), "[x + y < 3, x - y = 1]", &[]) {
        Err(EngineError::Unsupported(message)) => {
            assert_eq!(
                message,
                "solving a system with an inequality is not available yet"
            )
        }
        other => panic!("{other:?}"),
    }
}

// ---- The `solve(…)` expression form ----

#[test]
fn the_expression_form_lists_the_pieces() {
    assert_eq!(simplified("solve(x^2 > 4, x)"), "[x < -2, x > 2]");
    assert_eq!(simplified("solve(abs(x) < 3, x)"), "[-3 < x < 3]");
    assert_eq!(simplified("solve(x^2 < 0, x)"), "[]");
}

// ---- A chain is simplified, expanded and approximated part by part ----

fn chain(
    kind: ChainKind,
    lo: acas_expr::Expr,
    mid: acas_expr::Expr,
    hi: acas_expr::Expr,
) -> acas_expr::Expr {
    node(Head::Chain(kind), vec![lo, mid, hi])
}

fn only_result(response: EngineResponse) -> acas_expr::Expr {
    let output = response.expect("a result");
    assert_eq!(output.results.len(), 1, "{output:?}");
    output.results.into_iter().next().expect("one result")
}

#[test]
fn simplify_maps_over_the_three_parts_of_a_chain() {
    let input = chain(
        ChainKind::LeLt,
        add(vec![int(1), int(1)]),
        sym("x"),
        mul(vec![int(2), int(3)]),
    );
    let result = only_result(run_default(EngineOp::Simplify {
        expr: input,
        options: SimplifyOptions::default(),
    }));
    assert_eq!(print_canonical(&result), "2 <= x < 6");
}

#[test]
fn expand_maps_over_the_three_parts_of_a_chain() {
    let input = chain(
        ChainKind::LtLt,
        pow(add(vec![sym("x"), int(1)]), int(2)),
        sym("y"),
        int(3),
    );
    let result = only_result(run_default(EngineOp::Expand {
        expr: input,
        vars: Vec::new(),
    }));
    assert_eq!(print_canonical(&result), "x^2 + 2*x + 1 < y < 3");
}

#[test]
fn approximate_keeps_the_kind_of_a_chain() {
    let input = chain(
        ChainKind::LtLe,
        div(int(1), int(2)),
        sym("x"),
        div(int(3), int(4)),
    );
    let result = only_result(run_default(EngineOp::Approximate {
        expr: input,
        digits: 10,
    }));
    match result {
        acas_expr::Expr::Node(Head::Chain(kind), parts) => {
            assert_eq!(kind, ChainKind::LtLe);
            assert_eq!(parts.len(), 3);
            assert_eq!(parts[1], sym("x"));
        }
        other => panic!("{other:?}"),
    }
}
