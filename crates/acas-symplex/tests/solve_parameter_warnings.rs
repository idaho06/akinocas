//! Warnings for linear systems with a parameter that have no solution in general: the reply
//! names the parameter values where the system is solvable, or the condition it can be solvable
//! under, and says nothing where no value changes the answer.

mod common;
use common::*;

use acas_engine::{AngleUnit, Assumption, EngineOp, EngineOutput, EvalSettings};
use acas_expr::{Name, print_canonical};

/// The results in canonical text and the warning of a successful `solve`.
fn solve_with(text: &str, vars: &[&str], settings: EvalSettings) -> (Vec<String>, Option<String>) {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vars.iter().map(|var| Name::new(*var)).collect(),
    };
    match run(op, settings) {
        Ok(EngineOutput {
            results, warning, ..
        }) => (results.iter().map(print_canonical).collect(), warning),
        other => panic!("{text}: {other:?}"),
    }
}

fn solve(text: &str, vars: &[&str]) -> (Vec<String>, Option<String>) {
    solve_with(text, vars, EvalSettings::default())
}

/// The warning of a system with no general solution.
fn warning_of(text: &str, vars: &[&str]) -> String {
    let (results, warning) = solve(text, vars);
    assert!(results.is_empty(), "{text}: {results:?}");
    warning.unwrap_or_else(|| panic!("{text}: no warning"))
}

/// The values of `a` named by a `check a = 1, a = 2 separately` warning.
fn named_values(warning: &str) -> Vec<String> {
    let list = warning
        .strip_prefix("solve holds for general a; check ")
        .and_then(|rest| rest.strip_suffix(" separately"))
        .unwrap_or_else(|| panic!("not a list of values: {warning:?}"));
    let mut values: Vec<String> = list
        .split(", ")
        .map(|item| item.strip_prefix("a = ").expect("a = value").to_owned())
        .collect();
    values.sort();
    values
}

#[test]
fn a_solvable_value_is_named() {
    for (text, vars, values) in [
        ("[x+y=1, x-y=1, 2x+y=a]", &["x", "y"][..], &["2"][..]),
        ("[x+y=2, 2x+2y=a]", &["x", "y"], &["4"]),
        ("[x+y=1, x+y=a]", &["x", "y"], &["1"]),
        ("[a x+y=1, x+a y=1, x+y=1]", &["x", "y"], &["1"]),
        ("[x+y=1, x-y=1, a^2 x+y=4]", &["x", "y"], &["-2", "2"]),
        ("[x=1, a x=3]", &["x"], &["3"]),
        ("[x=a, x=1/a]", &["x"], &["-1", "1"]),
        ("[x/a=1, x=2]", &["x"], &["2"]),
        ("[x+y+z=1, x+y+z=a]", &["x", "y", "z"], &["1"]),
        ("[x+a y=1, 2x+2a y=a]", &["x", "y"], &["2"]),
        ("[x+y=a, 2x+2y=2, 3x+3y=3]", &["x", "y"], &["1"]),
        ("[(a-1) x=0, x=1]", &["x"], &["1"]),
    ] {
        assert_eq!(named_values(&warning_of(text, vars)), values, "{text}");
    }
}

#[test]
fn the_vector_matrix_and_single_equation_forms_warn() {
    for (text, vars) in [
        ("[x, x] = [1, a]", &["x"][..]),
        ("[[1,1],[1,1]] . [x,y] = [1,a]", &["x", "y"]),
        ("x + a = x + 1", &["x"]),
        ("0 x = a - 1", &["x"]),
    ] {
        assert_eq!(named_values(&warning_of(text, vars)), ["1"], "{text}");
    }
}

#[test]
fn every_value_of_a_sweep_agrees_with_the_warning() {
    // Each system has one parameter, written `{a}`, and rational special values.
    let systems: [(&str, &[&str]); 9] = [
        ("[x+y=1, x-y=1, 2x+y={a}]", &["x", "y"]),
        ("[x+y=2, 2x+2y={a}]", &["x", "y"]),
        ("[{a} x+y=1, x+{a} y=1, x+y=1]", &["x", "y"]),
        ("[x+y=1, x-y=1, {a}^2 x+y=4]", &["x", "y"]),
        ("[x=1, {a} x=3]", &["x"]),
        ("[{a} x=1, {a} x=2]", &["x"]),
        ("[x+{a} y=1, 2x+2{a} y={a}]", &["x", "y"]),
        ("[x+y={a}, 2x+2y=2, 3x+3y=3]", &["x", "y"]),
        ("[({a}-1) x=0, x=1]", &["x"]),
    ];
    let values = ["-2", "-1", "-1/2", "0", "1/2", "1", "2", "3", "4"];
    for (system, vars) in systems {
        let text = system.replace("{a}", "a");
        let (results, warning) = solve(&text, vars);
        assert!(results.is_empty(), "{text}: {results:?}");
        let named = warning.map(|w| named_values(&w)).unwrap_or_default();
        let solvable: Vec<&str> = values
            .iter()
            .copied()
            .filter(|value| {
                !solve(&system.replace("{a}", &format!("({value})")), vars)
                    .0
                    .is_empty()
            })
            .collect();
        for value in &solvable {
            assert!(named.iter().any(|n| n == value), "{text}: {value} missing");
        }
        assert_eq!(
            named.len(),
            solvable.len(),
            "{text}: {named:?} {solvable:?}"
        );
    }
}

#[test]
fn several_parameters_or_unsolved_candidates_name_the_condition() {
    for (text, head, part) in [
        ("[x=a, x=b]", "solve holds for general a, b", "b"),
        ("[x=1, x=sin(a)]", "solve holds for general a", "sin(a)"),
    ] {
        let warning = warning_of(text, &["x"]);
        assert!(warning.starts_with(head), "{text}: {warning}");
        assert!(warning.contains("only where"), "{text}: {warning}");
        assert!(warning.contains(part), "{text}: {warning}");
    }
}

#[test]
fn a_system_above_the_size_caps_still_warns() {
    let warning = warning_of("[x=a, x=1, x=1, x=1, x=1, x=1, x=1]", &["x"]);
    assert_eq!(
        warning,
        "solve holds for general a; special values can differ"
    );
}

#[test]
fn a_declaration_drops_the_values_outside_it() {
    let positive = EvalSettings {
        assumptions: vec![Assumption::parse("a > 0").expect("assumption")],
        ..EvalSettings::default()
    };
    let (_, warning) = solve_with("[x+y=1, x-y=1, a^2 x+y=4]", &["x", "y"], positive);
    assert_eq!(named_values(&warning.expect("a warning")), ["2"]);
}

#[test]
fn degree_mode_speaks_of_the_typed_angle() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    let (_, warning) = solve_with("[x=1, x=sin(a)]", &["x"], degrees);
    let warning = warning.expect("a warning");
    assert!(warning.contains("sin(a)"), "{warning}");
    assert!(!warning.contains("pi"), "{warning}");
}

#[test]
fn no_warning_where_no_value_changes_the_answer() {
    for (text, vars) in [
        ("[x=1, x=2]", &["x"][..]),
        ("[a x=1, a x=2]", &["x"]),
        // At the only candidate, `a = 0`, a coefficient is undefined.
        ("[x/a=1, x=0]", &["x"]),
        ("x = x + 1", &["x"]),
    ] {
        assert_eq!(warning_of_or_none(text, vars), None, "{text}");
    }
    // A system with solutions in general is left alone.
    for (text, vars) in [("a x = 1", &["x"][..]), ("[a x+y=1, x+a y=1]", &["x", "y"])] {
        assert_eq!(solve(text, vars).1, None, "{text}");
    }
}

/// The warning, if any, of a system with no general solution.
fn warning_of_or_none(text: &str, vars: &[&str]) -> Option<String> {
    let (results, warning) = solve(text, vars);
    assert!(results.is_empty(), "{text}: {results:?}");
    warning
}
