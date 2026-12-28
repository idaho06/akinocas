//! General solve of a periodic equation whose unknown is declared: a range with two finite ends
//! is the interval to list the solutions in, the solutions between given limits are cut by the
//! declaration, and families that the declaration cannot decide stay with a warning.

mod common;
use common::*;

use acas_engine::{AngleUnit, Assumption, EngineOp, EngineOutput, EvalSettings};
use acas_expr::{Name, print_canonical};

/// The solutions as canonical texts, then the note, then the warning.
type Answer = (Vec<String>, Option<String>, Option<String>);

fn solve_in(
    base: EvalSettings,
    text: &str,
    limits: Option<(&str, &str)>,
    assumptions: &[&str],
) -> Answer {
    let settings = EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..base
    };
    let op = EngineOp::SolveGeneral {
        expr: typed(text),
        var: Some(Name::new("x")),
        interval: limits.map(|(lower, upper)| (typed(lower), typed(upper))),
    };
    let EngineOutput {
        results,
        note,
        warning,
    } = run(op, settings).unwrap_or_else(|error| panic!("{text}: {error:?}"));
    (results.iter().map(print_canonical).collect(), note, warning)
}

fn solve(text: &str, limits: Option<(&str, &str)>, assumptions: &[&str]) -> Answer {
    solve_in(EvalSettings::default(), text, limits, assumptions)
}

/// An answer with these solutions and no message.
fn plain(solutions: &[&str]) -> Answer {
    let solutions = solutions.iter().map(|text| (*text).to_owned()).collect();
    (solutions, None, None)
}

#[test]
fn a_finite_range_is_the_interval() {
    assert_eq!(
        solve("sin(x) = 0", None, &["x > 0", "x < 10"]),
        plain(&["x = pi", "x = 2*pi", "x = 3*pi"])
    );
    assert_eq!(
        solve("sin(x) = 0", None, &["x >= 0", "x <= 4"]),
        plain(&["x = 0", "x = pi"])
    );
    assert_eq!(
        solve("sin(x) = 0", None, &["x > 1", "x < 2"]),
        (Vec::new(), Some("No solutions found".to_owned()), None)
    );
}

#[test]
fn a_finite_range_in_degrees() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    assert_eq!(
        solve_in(degrees, "sin(x) = 1/2", None, &["x > 0", "x < 360"]),
        plain(&["x = 30", "x = 150"])
    );
}

#[test]
fn given_limits_are_cut_by_the_declaration() {
    let limits = Some(("-4", "4"));
    let all = plain(&["x = -pi", "x = 0", "x = pi"]);
    assert_eq!(solve("sin(x) = 0", limits, &[]), all);
    assert_eq!(solve("sin(x) = 0", limits, &["x real"]), all);
    let (solutions, note, warning) = solve("sin(x) = 0", limits, &["x > 0"]);
    assert_eq!(solutions, ["x = pi"]);
    assert_eq!(note, None);
    assert_eq!(
        warning.as_deref(),
        Some("2 solutions outside x > 0 left out")
    );
    let (solutions, note, warning) = solve("sin(x) = 0", limits, &["x > 5"]);
    assert!(solutions.is_empty(), "{solutions:?}");
    assert_eq!(
        note.as_deref(),
        Some("No solutions with x > 5 (3 left out)")
    );
    assert_eq!(warning, None);
}

#[test]
fn given_limits_win_over_a_finite_range() {
    let (solutions, _, warning) = solve("sin(x) = 0", Some(("-4", "4")), &["x > -1", "x < 10"]);
    assert_eq!(solutions, ["x = 0", "x = pi"]);
    assert_eq!(
        warning.as_deref(),
        Some("1 solution outside -1 < x < 10 left out")
    );
}

#[test]
fn a_family_with_one_end_declared_stays_with_a_warning() {
    let (families, _, _) = solve("sin(x) = 0", None, &[]);
    let (solutions, note, warning) = solve("sin(x) = 0", None, &["x > 0"]);
    assert_eq!(solutions, families);
    assert_eq!(note, None);
    assert_eq!(
        warning.as_deref(),
        Some("could not check every solution against x > 0")
    );
}

#[test]
fn a_real_or_undeclared_unknown_gives_the_families() {
    let families = solve("sin(x) = 0", None, &[]);
    assert_eq!(families, plain(&["x = pi*@n1"]));
    assert_eq!(solve("sin(x) = 0", None, &["x real"]), families);
    assert_eq!(solve("sin(x) = 0", None, &["y > 0"]), families);
}

#[test]
fn a_range_with_too_many_solutions_gives_the_families() {
    let (solutions, note, warning) = solve("sin(x) = 0", None, &["x > 0", "x < 100000"]);
    assert_eq!(solutions, ["x = pi*@n1"]);
    assert_eq!(note, None);
    assert_eq!(
        warning.as_deref(),
        Some("could not check every solution against 0 < x < 100000")
    );
}

#[test]
fn an_equation_that_is_not_periodic_answers_as_solve_does() {
    let (solutions, _, warning) = solve("x^2 = 4", None, &["x > 0", "x < 3"]);
    assert_eq!(solutions, ["x = 2"]);
    assert_eq!(
        warning.as_deref(),
        Some("1 solution outside 0 < x < 3 left out")
    );
}

#[test]
fn a_fallback_to_the_principal_solutions_keeps_both_messages() {
    let (all, _, principal) = solve("sin(x^2) = 1/2", None, &[]);
    let principal = principal.expect("a warning");
    let (solutions, note, warning) = solve("sin(x^2) = 1/2", None, &["x > 0"]);
    assert_eq!(2 * solutions.len(), all.len(), "{solutions:?} of {all:?}");
    assert_eq!(note, None);
    assert_eq!(
        warning,
        Some(format!("2 solutions outside x > 0 left out; {principal}"))
    );
}

#[test]
fn an_integer_in_a_finite_range_leaves_out_the_other_values() {
    let range = &["x integer", "x > 0", "x < 3"];
    let (solutions, note, _) = solve("cos(pi*x) = 0", None, range);
    assert!(solutions.is_empty(), "{solutions:?}");
    assert_eq!(
        note.as_deref(),
        Some("No solutions in the integers with 0 < x < 3 (3 left out)")
    );
    assert_eq!(
        solve("sin(pi*x) = 0", None, range),
        plain(&["x = 1", "x = 2"])
    );
}

#[test]
fn a_fallback_with_no_principal_solution_left_asks_for_an_interval() {
    let (solutions, note, warning) = solve("sin(x^2) = 1/2", None, &["x > 10"]);
    assert!(solutions.is_empty(), "{solutions:?}");
    assert_eq!(
        note.as_deref(),
        Some(
            "No principal solutions with x > 10 (4 left out); periodic equation: only its \
             principal solutions are listed; give an interval to list the others"
        )
    );
    assert_eq!(warning, None);
}

#[test]
fn a_declared_real_reads_the_equation_over_the_reals() {
    let real = &["x real"];
    let not_real = "No solutions found (1 left out where the equation is not real)";
    let (results, note, _) = solve("sqrt(x) = sqrt(2x+1)", None, real);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(note.as_deref(), Some(not_real));

    let (results, _, warning) = solve("sqrt(x+1)*sin(x) = 0", Some(("-4", "4")), real);
    assert_eq!(results, ["x = -1", "x = 0", "x = pi"]);
    assert_eq!(
        warning.as_deref(),
        Some("1 solution left out where the equation is not real")
    );
}

#[test]
fn a_family_partly_outside_the_domain_stays_with_a_warning() {
    let (results, _, warning) = solve("sqrt(x+1)*sin(x) = 0", None, &["x real"]);
    assert_eq!(results, ["x = -1", "x = pi*@n1"]);
    let warning = warning.expect("a warning");
    assert!(
        warning.contains("could not check every solution against the domain of the equation"),
        "{warning}"
    );
}

#[test]
fn an_undeclared_unknown_keeps_the_solutions_in_an_interval() {
    let (results, _, warning) = solve("sqrt(x+1)*sin(x) = 0", Some(("-4", "4")), &[]);
    assert_eq!(results, ["x = -pi", "x = -1", "x = 0", "x = pi"]);
    assert_eq!(warning, None);
}
