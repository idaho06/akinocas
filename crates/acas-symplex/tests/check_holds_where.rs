//! Check of a relation that holds wherever its sides are defined: true, with a note naming the
//! values that must not vanish.

mod common;
use common::*;

use acas_engine::{AngleUnit, Assumption, EngineOp, EvalSettings};
use acas_expr::print_canonical;

fn settings(assumptions: &[&str]) -> EvalSettings {
    EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    }
}

/// `result | note`, with `-` for no note.
fn check_with(settings: EvalSettings, text: &str) -> String {
    let out = run(EngineOp::Check(typed(text)), settings).unwrap_or_else(|e| panic!("{text}: {e}"));
    format!(
        "{} | {}",
        print_canonical(&out.results[0]),
        out.note.as_deref().unwrap_or("-")
    )
}

#[track_caller]
fn assert_cases(cases: &[(&[&str], &str, &str)]) {
    let mut failures = Vec::new();
    for (assumptions, input, expected) in cases {
        let got = check_with(settings(assumptions), input);
        if got != *expected {
            failures.push(format!("{assumptions:?} | {input}: {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_identity_names_where_it_holds() {
    assert_cases(&[
        (&[], "x/x = 1", "true | holds only where x /= 0"),
        (
            &[],
            "(x^2 - y^2)/(x - y) = x + y",
            "true | holds only where x - y /= 0",
        ),
        (
            &[],
            "(x^2 - y^2)/(x - y) >= x + y",
            "true | holds only where x - y /= 0",
        ),
        (
            &[],
            "(x^2 - 1)/(x - 1) <= x + 1",
            "true | holds only where x - 1 /= 0",
        ),
        (
            &[],
            "tan(x) = sin(x)/cos(x)",
            "true | holds only where cos(x) /= 0",
        ),
    ]);
}

#[test]
fn a_strict_order_names_where_it_holds() {
    assert_cases(&[
        (&[], "1/x + 1 > 1/x", "true | holds only where x /= 0"),
        (&[], "1/x < 1/x + 1", "true | holds only where x /= 0"),
        (
            &[],
            "tan(x) + 1 > tan(x)",
            "true | holds only where cos(x) /= 0",
        ),
    ]);
}

#[test]
fn a_product_is_named_by_its_factors() {
    assert_cases(&[
        (
            &[],
            "1/x + 1/y = (x + y)/(x*y)",
            "true | holds only where x /= 0, y /= 0",
        ),
        (
            &[],
            "1/(x - y) - 1/(x + y) = 2*y/(x^2 - y^2)",
            "true | holds only where x - y /= 0, x + y /= 0",
        ),
    ]);
}

#[test]
fn a_power_is_named_by_its_base() {
    assert_cases(&[
        (
            &[],
            "1 + (sin(a)^4 + sin(a)^2*cos(a)^2)/cos(a)^2 = 1/cos(a)^2",
            "true | holds only where cos(a) /= 0",
        ),
        (
            &[],
            "1/(4*cos(a)^4) = 1/(4*cos(a)^2)/cos(a)^2",
            "true | holds only where cos(a) /= 0",
        ),
        (
            &[],
            "1/sqrt(x) = sqrt(x)/x",
            "true | holds only where x /= 0",
        ),
        (
            &[],
            "(sin(2*a)^2 - 4*sin(a)^2)/(sin(2*a)^2 + 4*sin(a)^2 - 4) = tan(a)^4",
            "true | holds only where cos(a) /= 0",
        ),
    ]);
}

/// A root in a denominator needs its radicand nonzero as well as real.
#[test]
fn a_negative_root_needs_a_nonzero_radicand() {
    assert_cases(&[
        (
            &[],
            "x^(-1/2) = 1/sqrt(x)",
            "true | holds only where x /= 0",
        ),
        (
            &["x >= 0"],
            "x^(-1/2) + 1 > x^(-1/2)",
            "true | holds only where x /= 0",
        ),
        (
            &[],
            "x^(-1/2) + 1 > x^(-1/2)",
            "x^(-1/2) + 1 > x^(-1/2) | depends on x: true where x > 0",
        ),
    ]);
}

#[test]
fn what_the_declarations_rule_out_is_not_named() {
    assert_cases(&[
        (&["x > 0"], "x/x = 1", "true | -"),
        (&["x < 0"], "1/x + 1 > 1/x", "true | -"),
        (&["n integer"], "1/(2n + 1) + 1 > 1/(2n + 1)", "true | -"),
        (&[], "(x^2 + 1)/(x^2 + 1) = 1", "true | -"),
        (&[], "x + x = 2x", "true | -"),
        (&[], "1/2 + 1/2 = 1", "true | -"),
    ]);
}

#[test]
fn a_false_relation_and_an_inequation_have_no_condition() {
    assert_cases(&[
        (&[], "1/x + 1 < 1/x", "false | -"),
        (&[], "1/x + 1 /= 1/x", "true | -"),
    ]);
}

#[test]
fn many_conditions_are_not_listed() {
    assert_cases(&[(
        &[],
        "1/(x + y + z) + 1/(x - y + 2z) + 1/(x + 3y - z) + 1/(2x - y) = 1/(2x - y) + 1/(x + 3y - z) + 1/(x - y + 2z) + 1/(x + y + z)",
        "true | holds only where both sides are defined",
    )]);
}

#[test]
fn a_joined_condition_carries_the_conditions_of_its_parts() {
    assert_cases(&[
        (
            &[],
            "x/x = 1 and y/y = 1",
            "true | holds only where x /= 0, y /= 0",
        ),
        (&[], "x/x = 1 or x > 3", "true | holds only where x /= 0"),
        // One part holds everywhere.
        (&[], "x/x = 1 or x^2 >= 0", "true | -"),
        // The parts hold everywhere together.
        (&[], "1/x + 1 > 1/x or x = 0", "true | -"),
    ]);
}

#[test]
fn a_list_carries_the_conditions_of_its_entries() {
    assert_cases(&[(
        &[],
        "[x/x, y/y] = [1, 1]",
        "true | holds only where x /= 0, y /= 0",
    )]);
}

#[test]
fn the_conditions_are_in_the_angle_unit_of_the_session() {
    let degrees = || EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    assert_eq!(
        check_with(degrees(), "tan(x) + 1 > tan(x)"),
        "true | holds only where cos(x) /= 0"
    );
    assert_eq!(
        check_with(degrees(), "sqrt(x - 90) + 1 > sqrt(x - 90)"),
        "sqrt(x - 90) + 1 > sqrt(x - 90) | depends on x: true where x >= 90"
    );
}
