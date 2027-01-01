//! Check of an inequality with variables: what the declarations prove is `true`, what they
//! rule out is `false`, and anything that depends on the value stays undecided.

mod common;
use common::*;

use acas_engine::{Assumption, EngineOp, EvalSettings};
use acas_expr::print_canonical;

/// `true`, `false`, or `undecided` when the relation comes back with a note.
fn check(text: &str, assumptions: &[&str]) -> String {
    let settings = EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    };
    let expr = typed(text);
    let output = run(EngineOp::Check(expr.clone()), settings)
        .unwrap_or_else(|error| panic!("{text}: {error:?}"));
    let [result] = output.results.as_slice() else {
        panic!("{text}: {:?}", output.results)
    };
    match print_canonical(result).as_str() {
        verdict @ ("true" | "false") => verdict.to_owned(),
        _ => {
            assert_eq!(result, &expr, "{text}");
            let note = output.note.expect("a note");
            assert!(
                note == "could not decide" || note.starts_with("depends on "),
                "{text}: {note}"
            );
            "undecided".to_owned()
        }
    }
}

#[test]
fn a_declared_sign_decides() {
    assert_eq!(check("x > 0", &["x > 0"]), "true");
    assert_eq!(check("x >= 0", &["x > 0"]), "true");
    assert_eq!(check("x < 0", &["x > 0"]), "false");
    assert_eq!(check("x <= 0", &["x > 0"]), "false");
    assert_eq!(check("0 < x", &["x > 0"]), "true");
    assert_eq!(check("x + 1 > 0", &["x > 0"]), "true");
    assert_eq!(check("a*b > 0", &["a > 0", "b > 0"]), "true");
    assert_eq!(check("a*b > 0", &["a > 0", "b < 0"]), "false");
}

#[test]
fn a_closed_end_decides_only_the_relation_that_includes_it() {
    assert_eq!(check("x >= 0", &["x >= 0"]), "true");
    assert_eq!(check("x < 0", &["x >= 0"]), "false");
    assert_eq!(check("x > 0", &["x >= 0"]), "undecided");
    assert_eq!(check("x <= 0", &["x >= 0"]), "undecided");
}

#[test]
fn a_range_decides_what_holds_or_fails_in_all_of_it() {
    assert_eq!(check("x > 0", &["x > 1"]), "true");
    assert_eq!(check("x > 1", &["x > 1"]), "true");
    assert_eq!(check("x < 1", &["x > 1"]), "false");
    assert_eq!(check("x > 2", &["x > 1"]), "undecided");
    let range = &["x > 1", "x < 3"];
    assert_eq!(check("x^2 < 9", range), "true");
    assert_eq!(check("x^2 > 9", range), "false");
    assert_eq!(check("x^2 > 4", range), "undecided");
    assert_eq!(check("x < 3", &["x > 1", "x <= 3"]), "undecided");
    assert_eq!(check("x <= 3", &["x > 1", "x <= 3"]), "true");
}

#[test]
fn not_equal_uses_the_declaration() {
    assert_eq!(check("x /= 0", &["x > 0"]), "true");
    assert_eq!(check("x /= 0", &["x > 1"]), "true");
    assert_eq!(check("x /= 5", &["x > 1", "x < 3"]), "true");
    assert_eq!(check("x /= 2", &["x > 1", "x < 3"]), "undecided");
    assert_eq!(check("x /= x", &["x > 0"]), "false");
}

#[test]
fn a_real_variable_is_enough_for_a_square() {
    assert_eq!(check("x^2 >= 0", &[]), "true");
    assert_eq!(check("x^2 + 1 > 0", &[]), "true");
    assert_eq!(check("x^2 < 0", &[]), "false");
    assert_eq!(check("x^2 >= 0", &["x complex"]), "undecided");
}

#[test]
fn what_depends_on_the_value_stays_undecided() {
    for text in ["x > 0", "x^2 > 0", "x /= 0", "x > y", "1/x > 0"] {
        assert_eq!(check(text, &[]), "undecided", "{text}");
    }
    assert_eq!(check("x > y", &["x > 0", "y > 0"]), "undecided");
    assert_eq!(check("x > y", &["x > 0", "y < 0"]), "true");
}

#[test]
fn an_order_with_a_side_that_is_not_real_in_the_range_is_false() {
    let range = &["x > -3", "x < -1"];
    for text in ["sqrt(x) > -1", "sqrt(x) < -1", "ln(x) < 5"] {
        assert_eq!(check(text, range), "false", "{text}");
    }
    assert_eq!(check("ln(x) > 0", &["x > 1"]), "true");
}

#[test]
fn an_equation_with_no_solution_in_the_range_is_false() {
    let range = &["x > 1", "x < 3"];
    assert_eq!(check("x = 5", range), "false");
    assert_eq!(check("x = 3", range), "false");
    assert_eq!(check("[x, 1] = [5, 1]", range), "false");
    assert_eq!(check("[x, 1] /= [5, 1]", range), "true");
    assert_eq!(check("x^2 + 1 = 0", &[]), "false");
    assert_eq!(check("x = 2", range), "undecided");
    assert_eq!(check("x = 5", &[]), "undecided");
    assert_eq!(check("x^2 + 1 = 0", &["x complex"]), "undecided");
}

#[test]
fn a_declared_range_decides_a_condition() {
    assert_eq!(check("x > 0 and x < 5", &["x > 1", "x < 2"]), "true");
}
