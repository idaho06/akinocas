//! Solve of an inequality whose unknown has a declared range: the pieces are the part of the
//! solution set inside the range, with both ends of the range counting.

mod common;
use common::*;

use acas_engine::{Assumption, EngineOp, EngineOutput, EvalSettings};
use acas_expr::{Name, print_canonical};

fn output(text: &str, assumptions: &[&str]) -> EngineOutput {
    let settings = EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    };
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vec![Name::new("x")],
    };
    run(op, settings).unwrap_or_else(|error| panic!("{text}: {error:?}"))
}

fn pieces(text: &str, assumptions: &[&str]) -> String {
    let output = output(text, assumptions);
    assert_eq!(output.warning, None, "{text}");
    let pieces: Vec<String> = output.results.iter().map(print_canonical).collect();
    pieces.join(" ; ")
}

#[test]
fn both_ends_of_a_range_cut_the_solution_set() {
    let range = &["x > 0", "x < 3"];
    assert_eq!(pieces("x^2 > 1", range), "1 < x < 3");
    assert_eq!(pieces("x^2 < 4", range), "0 < x < 2");
    assert_eq!(
        pieces("(x - 1)*(x - 2) > 0", range),
        "0 < x < 1 ; 2 < x < 3"
    );
}

#[test]
fn a_closed_end_belongs_to_the_answer() {
    assert_eq!(
        pieces("x^2 > 1", &["x >= -2", "x <= 5/2"]),
        "-2 <= x < -1 ; 1 < x <= 5/2"
    );
    assert_eq!(pieces("x >= 3", &["x > 0", "x <= 3"]), "x = 3");
}

#[test]
fn one_end_away_from_zero() {
    assert_eq!(pieces("x^2 > 1", &["x > 2"]), "x > 2");
    assert_eq!(pieces("x^2 < 16", &["x >= 2"]), "2 <= x < 4");
    assert_eq!(pieces("x^2 > 1", &["x < -3"]), "x < -3");
}

#[test]
fn a_solution_set_outside_the_range_is_no_solution() {
    for (text, assumptions) in [
        ("x^2 > 16", &["x > 0", "x < 3"][..]),
        ("x < 1", &["x > 2"]),
        ("x >= 3", &["x > 0", "x < 3"]),
    ] {
        let output = output(text, assumptions);
        assert!(output.results.is_empty(), "{text}: {:?}", output.results);
        assert_eq!(output.note.as_deref(), Some("No solutions found"), "{text}");
    }
}

#[test]
fn an_inequality_that_holds_in_the_whole_range_is_the_range() {
    assert_eq!(pieces("x^2 >= 0", &["x > 0", "x < 3"]), "0 < x < 3");
    assert_eq!(pieces("x + 5 > 0", &["x > 1"]), "x > 1");
}

#[test]
fn a_sign_or_no_declaration_is_unchanged() {
    assert_eq!(pieces("x^2 < 4", &["x > 0"]), "0 < x < 2");
    assert_eq!(pieces("x^2 > 4", &["x real"]), "x < -2 ; x > 2");
    assert_eq!(pieces("x^2 > 4", &[]), "x < -2 ; x > 2");
    assert_eq!(pieces("x^2 > 4", &["y > 1"]), "x < -2 ; x > 2");
}

#[test]
fn an_integer_in_a_range_lists_its_values() {
    let range = &["x integer", "x > 0", "x < 5"];
    assert_eq!(pieces("x^2 <= 4", range), "x = 1 ; x = 2");
}

#[test]
fn an_end_that_is_not_rational_stays_exact() {
    let range = &["x > 0", "x < 3"];
    assert_eq!(pieces("x^2 > 2", range), "sqrt(2) < x < 3");
    assert_eq!(pieces("exp(x) > 2", range), "ln(2) < x < 3");
    assert_eq!(pieces("abs(x - 2) < 1/2", range), "3/2 < x < 5/2");
    assert_eq!(pieces("1/x > 1", range), "0 < x < 1");
}

#[test]
fn an_answer_with_a_parameter_says_that_the_range_is_not_checked() {
    let answer = output("k*x < 12", &["k > 0", "x > 0", "x < 5"]);
    let texts: Vec<String> = answer.results.iter().map(print_canonical).collect();
    assert_eq!(texts, ["x < 12/k"]);
    assert_eq!(answer.note, None);
    assert_eq!(
        answer.warning.as_deref(),
        Some("could not check every solution against 0 < x < 5")
    );
    assert_eq!(pieces("k*x < 12", &["k > 0"]), "x < 12/k");
    assert_eq!(pieces("k*x < 12", &["k > 0", "x real"]), "x < 12/k");
}
