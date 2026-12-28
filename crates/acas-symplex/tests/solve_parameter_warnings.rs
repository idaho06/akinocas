//! Warnings for linear systems with a parameter. With no solution in general, the reply names
//! the parameter values where the system is solvable, or the condition it can be solvable
//! under. With a solution in general, it names the values where the coefficient matrix loses
//! rank while the printed answer stays defined. It says nothing where no value changes the
//! answer, or where the answer's denominators already show it.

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
    let positive = assuming(&["a > 0"]);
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
}

/// The warning, if any, of a system with no general solution.
fn warning_of_or_none(text: &str, vars: &[&str]) -> Option<String> {
    let (results, warning) = solve(text, vars);
    assert!(results.is_empty(), "{text}: {results:?}");
    warning
}

/// The warning, if any, of a system with a solution in general.
fn solved_warning(text: &str, vars: &[&str], settings: EvalSettings) -> Option<String> {
    let (results, warning) = solve_with(text, vars, settings);
    assert!(!results.is_empty(), "{text}: no solution");
    warning
}

fn assuming(conditions: &[&str]) -> EvalSettings {
    EvalSettings {
        assumptions: conditions
            .iter()
            .map(|condition| Assumption::parse(condition).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    }
}

#[test]
fn a_value_the_answer_hides_is_named() {
    for (text, vars, value) in [
        // At `a = -1` the denominator of the answer vanishes; at `a = 1` nothing shows.
        ("[a x+y=1, x+a y=1]", &["x", "y"][..], "1"),
        ("[a x=0, y=1]", &["x", "y"], "0"),
        ("[a x+a y=a]", &["x", "y"], "0"),
        ("(a-1) x = a^2-1", &["x"], "1"),
        ("a x = a", &["x"], "0"),
        ("[a x+y+z=1, x+a y+z=1, x+y+a z=1]", &["x", "y", "z"], "1"),
    ] {
        let warning = solved_warning(text, vars, EvalSettings::default())
            .unwrap_or_else(|| panic!("{text}: no warning"));
        assert_eq!(named_values(&warning), [value], "{text}");
    }
}

#[test]
fn an_answer_that_shows_its_special_values_does_not_warn() {
    for (text, vars) in [
        ("a x = 1", &["x"][..]),
        ("a x + b = c", &["x"]),
        ("v = u + a t", &["t"]),
        ("x/a = 1", &["x"]),
        ("[a x+y=1, x+a y=b]", &["x", "y"]),
        // No parameter in the coefficient matrix.
        ("[x+y=a, x-y=b]", &["x", "y"]),
        ("x + a = 1", &["x"]),
        // Not linear in the unknown.
        ("x^2 = a", &["x"]),
        // More unknowns than the rank: the minor is taken in the columns the answer solves for.
        ("[y = m x + b]", &["x", "y"]),
        ("[a x + b y = c]", &["x", "y"]),
        ("[x + a y + z = b, y + z = c]", &["x", "y", "z"]),
        // A row without parameters keeps the rank up for every value.
        ("[a x = a b, x = b]", &["x"]),
        // Above the size caps.
        (
            "[a p=0, q=0, r=0, s=0, t=0, u=0, w=0]",
            &["p", "q", "r", "s", "t", "u", "w"],
        ),
    ] {
        assert_eq!(
            solved_warning(text, vars, EvalSettings::default()),
            None,
            "{text}"
        );
    }
}

#[test]
fn several_parameters_name_the_hidden_part_of_the_condition() {
    for (text, expected) in [
        (
            "[a x=0, b y=0]",
            "solve holds for general a, b; it can differ only where a*b = 0",
        ),
        // A constant factor of the minor says nothing about where it vanishes.
        (
            "[a x=0, 3 b y=0]",
            "solve holds for general a, b; it can differ only where a*b = 0",
        ),
        // `a = 0` shows in `x = b/a`, `b = 0` does not.
        (
            "[a x=b, b y=0]",
            "solve holds for general a, b; it can differ only where b = 0",
        ),
    ] {
        assert_eq!(
            solved_warning(text, &["x", "y"], EvalSettings::default()).as_deref(),
            Some(expected),
            "{text}"
        );
    }
}

#[test]
fn a_declaration_silences_a_value_it_excludes() {
    assert_eq!(
        solved_warning("[a x=0, y=1]", &["x", "y"], assuming(&["a > 0"])),
        None
    );
    assert_eq!(
        solved_warning("[m x=0, n y=0]", &["x", "y"], assuming(&["m > 0"])).as_deref(),
        Some("solve holds for general m, n; it can differ only where n = 0")
    );
}

#[test]
fn a_hidden_condition_in_degrees_speaks_of_the_typed_angle() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    let warning = solved_warning("sin(a) x = sin(a)", &["x"], degrees).expect("a warning");
    assert!(warning.contains("sin(a) = 0"), "{warning}");
    assert!(!warning.contains("pi"), "{warning}");
}

/// Every expression of `results` with `a` put in, simplified; `None` where one is undefined.
fn at(results: &[String], value: &str) -> Option<Vec<String>> {
    results
        .iter()
        .map(|result| {
            let text = result.replace('a', &format!("({value})"));
            let op = EngineOp::Simplify {
                expr: typed(&text),
                options: Default::default(),
            };
            let output = run(op, EvalSettings::default()).ok()?;
            let printed = print_canonical(output.results.first()?);
            (!printed.contains("zoo") && !printed.contains("nan")).then_some(printed)
        })
        .collect()
}

#[test]
fn every_value_of_a_solved_sweep_agrees_with_the_warning() {
    // Each system has one parameter, written `{a}`, and rational special values.
    let systems: [(&str, &[&str]); 7] = [
        ("[{a} x+y=1, x+{a} y=1]", &["x", "y"]),
        ("[{a} x=0, y=1]", &["x", "y"]),
        ("({a}-1) x = {a}^2-1", &["x"]),
        ("{a} x = 1", &["x"]),
        ("[{a} x+y={a}, y=0]", &["x", "y"]),
        ("[x+{a} y=2, x+y=2]", &["x", "y"]),
        ("[{a} x+y+z=1, x+{a} y+z=1, x+y+{a} z=1]", &["x", "y", "z"]),
    ];
    let values = ["-2", "-1", "-1/2", "0", "1/2", "1", "2", "3"];
    for (system, vars) in systems {
        let text = system.replace("{a}", "a");
        let (results, warning) = solve(&text, vars);
        assert!(!results.is_empty(), "{text}: no solution");
        let named = warning.map(|w| named_values(&w)).unwrap_or_default();
        let hidden: Vec<&str> = values
            .iter()
            .copied()
            .filter(|value| {
                at(&results, value).is_some_and(|general| {
                    solve(&system.replace("{a}", &format!("({value})")), vars).0 != general
                })
            })
            .collect();
        assert_eq!(named, hidden, "{text}");
    }
}

#[test]
fn a_condition_is_printed_as_its_factors() {
    for (text, vars, condition) in [
        // One unknown of the square system: solvable where the product vanishes.
        (
            "[a x+y=1, x+a y=1]",
            &["y"][..],
            "(a - 1)*(a*x + x - 1) = 0",
        ),
        // A repeated factor vanishes where the factor does.
        ("[x = a, x = a + (b - 1)^2]", &["x"], "b - 1 = 0"),
    ] {
        let warning = warning_of(text, vars);
        let (_, printed) = warning
            .split_once("only where ")
            .unwrap_or_else(|| panic!("{text}: {warning}"));
        assert_eq!(printed, condition, "{text}");
    }
}

// ---- values at which every value of the unknown is a solution ----

/// The warning of a successful General solve.
fn general_warning(text: &str, var: &str) -> Option<String> {
    let op = EngineOp::SolveGeneral {
        expr: typed(text),
        var: Some(Name::new(var)),
        interval: None,
    };
    match run(op, EvalSettings::default()) {
        Ok(output) => output.warning,
        Err(error) => panic!("{text}: {error:?}"),
    }
}

const ZERO: &str = "solve holds for general a; check a = 0 separately";

#[test]
fn a_parameter_factor_of_a_nonlinear_equation_is_named() {
    for text in ["a x^2 = a", "a x^2 = a^2", "a x^3 + a x = 0", "a e^x = 2a"] {
        assert_eq!(
            solved_warning(text, &["x"], EvalSettings::default()).as_deref(),
            Some(ZERO),
            "{text}"
        );
    }
    for text in ["(a-1) x^2 = 0", "(a-1) x^2 = a^2 - 1"] {
        assert_eq!(
            solved_warning(text, &["x"], EvalSettings::default()).as_deref(),
            Some("solve holds for general a; check a = 1 separately"),
            "{text}"
        );
    }
}

#[test]
fn an_empty_answer_names_the_value_that_solves_the_equation() {
    assert_eq!(warning_of("a e^x = 0", &["x"]), ZERO);
}

#[test]
fn a_periodic_equation_keeps_both_warnings() {
    let warning = solved_warning("a sin(x) = a", &["x"], EvalSettings::default()).expect("warning");
    assert!(warning.contains("periodic equation"), "{warning}");
    assert!(warning.ends_with(ZERO), "{warning}");
}

#[test]
fn general_solve_names_the_parameter_factor() {
    for text in ["a x = a", "a x^2 = a", "a sin(x) = a"] {
        assert_eq!(general_warning(text, "x").as_deref(), Some(ZERO), "{text}");
    }
}

#[test]
fn several_parameters_name_each_common_factor() {
    assert_eq!(
        solved_warning("a b x^2 = a b", &["x"], EvalSettings::default()).as_deref(),
        Some("solve holds for general a, b; it can differ only where a = 0 or b = 0")
    );
}

#[test]
fn no_warning_without_a_common_parameter_factor() {
    for text in [
        "x^2 = a",
        "a x^2 = 1",
        "(a^2+1) x^2 = a^2+1",
        "2 x^2 = 2",
        "a x^2 > a",
    ] {
        assert_eq!(
            solved_warning(text, &["x"], EvalSettings::default()),
            None,
            "{text}"
        );
    }
}

#[test]
fn a_declaration_silences_a_common_factor_that_cannot_vanish() {
    assert_eq!(
        solved_warning("a x^2 = a", &["x"], assuming(&["a > 0"])),
        None
    );
}

#[test]
fn general_solve_in_an_interval_names_the_parameter_factor() {
    let interval = Some((typed("0"), typed("10")));
    for text in ["a sin(x) = a", "a x^2 = a", "a x = a"] {
        let op = EngineOp::SolveGeneral {
            expr: typed(text),
            var: Some(Name::new("x")),
            interval: interval.clone(),
        };
        let output = run(op, EvalSettings::default()).expect("an answer");
        assert_eq!(output.warning.as_deref(), Some(ZERO), "{text}");
    }
}

#[test]
fn general_solve_in_a_declared_range_names_the_parameter_factor() {
    let op = EngineOp::SolveGeneral {
        expr: typed("a sin(x) = a"),
        var: Some(Name::new("x")),
        interval: None,
    };
    let output = run(op, assuming(&["x > 0", "x < 10"])).expect("an answer");
    assert_eq!(output.warning.as_deref(), Some(ZERO));
}
