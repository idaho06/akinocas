//! Solve where the typed equation is undefined — a vanishing denominator, logarithm argument
//! or pole of a trigonometric or hyperbolic function, in terms that cancel: such a solution is
//! left out and counted in the message, for every unknown, declared or not. Inequalities are
//! cut by the same domain, and an identity answers the values where it holds.

mod common;
use common::*;

use acas_engine::{AngleUnit, EngineOp, EvalSettings, SimplifyOptions};
use acas_expr::Name;

const UNDEFINED: &str = "1 solution left out where the equation is undefined";
const NONE_UNDEFINED: &str = "No solutions found (1 left out where the equation is undefined)";
const UNCHECKED: &str = "could not check every solution against the domain of the equation";

fn solve(text: &str, vars: &[&str], assumptions: &[&str]) -> Answer {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vars.iter().map(|var| Name::new(*var)).collect(),
    };
    answer(op, declared(EvalSettings::default(), assumptions))
}

fn general(text: &str, limits: Option<(&str, &str)>) -> Answer {
    let op = EngineOp::SolveGeneral {
        expr: typed(text),
        var: Some(Name::new("x")),
        interval: limits.map(|(lower, upper)| (typed(lower), typed(upper))),
    };
    answer(op, EvalSettings::default())
}

fn assert_none(text: &str) {
    let (results, note, warning) = solve(text, &[], &[]);
    assert!(results.is_empty(), "{text}: {results:?}");
    assert_eq!(note.as_deref(), Some(NONE_UNDEFINED), "{text}");
    assert_eq!(warning, None, "{text}");
}

#[test]
fn a_pole_cancelled_between_the_sides_is_no_solution() {
    assert_none("x + 1/(x-1) = 1 + 1/(x-1)");
    assert_none("5 - 3x - 1/(x-1) = 2x - 1/(x-1)");
    assert_none("x^2/x = 0");
}

#[test]
fn the_other_solutions_stay() {
    let (results, note, warning) = solve("x^2 + 1/(x-2) = 4 + 1/(x-2)", &[], &[]);
    assert_eq!(results, ["x = -2"]);
    assert_eq!(note, None);
    assert_eq!(warning.as_deref(), Some(UNDEFINED));
}

#[test]
fn a_logarithm_of_zero_and_a_trigonometric_pole_are_undefined() {
    assert_none("(x-1)*(ln(x-1) - ln(x-1) + 1) = 0");
    assert_none("(x - pi/2)*(tan(x) - tan(x) + 1) = 0");
    assert_none("x*tan(x)/tan(x) = 0");
}

#[test]
fn an_equation_that_keeps_its_denominator_answers_as_usual() {
    for text in [
        "(x^2-1)/(x-1) = 2",
        "(x^2-4)/(x-2) = 4",
        "x + 1/(x-1) = 1 + 2/(2x-2)",
        "x/x = 0",
    ] {
        let (results, _, warning) = solve(text, &[], &[]);
        assert!(results.is_empty(), "{text}: {results:?}");
        assert_eq!(warning, None, "{text}");
    }
    let (results, _, warning) = solve("log(x, 2) = log(2x+1, 2)", &[], &[]);
    assert_eq!((results, warning), (vec!["x = -1".to_owned()], None));
}

#[test]
fn a_value_near_a_pole_stays() {
    let (results, _, warning) = solve("(x - 1 - 10^(-20))/(x-1) = 0", &[], &[]);
    assert_eq!(results.len(), 1, "{results:?}");
    assert_eq!(warning, None);
}

#[test]
fn a_parameter_is_dropped_only_when_the_pole_is_certain() {
    let (results, note, _) = solve("(x-a)*(1/(x-a) - 1/(x-a) + 1) = 0", &["x"], &[]);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(note.as_deref(), Some(NONE_UNDEFINED));
    let (results, _, warning) = solve("a/(x-1) = 2", &["x"], &[]);
    assert_eq!(results.len(), 1, "{results:?}");
    let warning = warning.unwrap_or_default();
    assert!(!warning.contains("domain"), "{warning}");
    assert!(!warning.contains("left out"), "{warning}");
}

#[test]
fn a_system_is_checked_in_every_equation() {
    let (results, note, _) = solve("[y = x + 1/x - 1/x, y = 0]", &["x", "y"], &[]);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(note.as_deref(), Some(NONE_UNDEFINED));
}

#[test]
fn a_declaration_and_the_domain_are_counted_apart() {
    let (results, note, _) = solve("x^2 + 1/(x-2) = 4 + 1/(x-2)", &[], &["x > 0"]);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(
        note.as_deref(),
        Some(
            "No solutions with x > 0 (1 left out); \
             1 solution left out where the equation is undefined"
        )
    );
}

#[test]
fn general_solve_leaves_the_pole_out() {
    let (results, note, _) = general("x + 1/(x-1) = 1 + 1/(x-1)", None);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(note.as_deref(), Some(NONE_UNDEFINED));
    let (results, _, warning) = general("x*sin(x)/x = 0", Some(("-4", "4")));
    assert_eq!(results, ["x = -pi", "x = pi"]);
    assert_eq!(warning.as_deref(), Some(UNDEFINED));
}

#[test]
fn a_family_that_may_meet_a_pole_stays_with_a_warning() {
    let (results, _, warning) = general("x*sin(x)/x = 0", None);
    assert_eq!(results, ["x = pi*@n1"]);
    let warning = warning.expect("a warning");
    assert!(warning.contains(UNCHECKED), "{warning}");
}

#[test]
fn a_solve_inside_an_expression_leaves_the_pole_out() {
    let op = EngineOp::Simplify {
        expr: typed("solve(x + 1/(x-1) = 1 + 1/(x-1), x)"),
        options: SimplifyOptions::default(),
    };
    let (results, note, _) = answer(op, EvalSettings::default());
    assert_eq!(results, ["[]"]);
    assert_eq!(note.as_deref(), Some(NONE_UNDEFINED));
}

fn assert_pieces(text: &str, assumptions: &[&str], pieces: &[&str]) {
    let (results, _, warning) = solve(text, &[], assumptions);
    assert_eq!(results, pieces, "{text} {assumptions:?}");
    assert_eq!(warning, None, "{text} {assumptions:?}");
}

#[test]
fn an_inequality_leaves_out_the_points_where_it_is_undefined() {
    for (text, pieces) in [
        ("x/x > 0", &["x < 0", "x > 0"][..]),
        ("(x-3)/(x-3) >= 1", &["x < 3", "x > 3"]),
        ("x^2/x < 1", &["x < 0", "0 < x < 1"]),
        ("x^2/x <= 0", &["x < 0"]),
        ("(2-x)x/x > x + (1-3x)/4", &["x < 0", "0 < x < 7/5"]),
        ("x + 1/(x-1) > 1/(x-1)", &["0 < x < 1", "x > 1"]),
        ("[x/x > 0, x < 5]", &["x < 0", "0 < x < 5"]),
        ("0 <= x/x < 2", &["x < 0", "x > 0"]),
        ("x/x < 0", &[]),
    ] {
        assert_pieces(text, &[], pieces);
    }
}

#[test]
fn an_inequality_is_read_over_the_reals() {
    assert_pieces("sqrt(x) - sqrt(x) >= 0", &[], &["x >= 0"]);
    assert_pieces("ln(x-1) - ln(x-1) > -1", &[], &["x > 1"]);
    assert_pieces("[sqrt(x) - sqrt(x) >= 0, x < 2]", &[], &["0 <= x < 2"]);
}

#[test]
fn an_inequality_cuts_the_declared_range_too() {
    assert_pieces("x/x > 0", &["x > -1"], &["-1 < x < 0", "x > 0"]);
}

#[test]
fn an_inequality_that_keeps_its_denominator_answers_as_usual() {
    assert_pieces("(x^2-1)/(x-1) > 0", &[], &["-1 < x < 1", "x > 1"]);
    assert_pieces("(x^2-1)/(x-1) <= 2", &[], &["x < 1"]);
}

#[test]
fn a_domain_that_cannot_be_listed_is_warned_about() {
    let (_, _, warning) = solve("tan(x) - tan(x) >= 0", &[], &[]);
    let warning = warning.expect("a warning");
    assert!(warning.contains(UNCHECKED), "{warning}");
}

fn assert_answer(text: &str, assumptions: &[&str], expected: &[&str]) {
    let (results, _, _) = solve(text, &["x"], assumptions);
    assert_eq!(results, expected, "{text} {assumptions:?}");
}

#[test]
fn an_identity_names_the_excluded_values() {
    for (text, answer) in [
        ("x/x = 1", "x = piecewise(@1, @1 /= 0)"),
        ("(x-1)/(x-1) = 1", "x = piecewise(@1, @1 - 1 /= 0)"),
        ("1/(x-1) = 1/(x-1)", "x = piecewise(@1, @1 - 1 /= 0)"),
        ("x/x = (x-1)/(x-1)", "x = piecewise(@1, @1*(@1 - 1) /= 0)"),
        ("ln(x) - ln(x) = 0", "x = piecewise(@1, @1 /= 0)"),
        ("a/(x-a) - a/(x-a) = 0", "x = piecewise(@1, @1 - a /= 0)"),
    ] {
        assert_answer(text, &[], &[answer]);
    }
    assert_answer("x/x = 1", &["x real"], &["x = piecewise(@1, @1 /= 0)"]);
}

#[test]
fn a_periodic_exclusion_is_written_as_its_condition() {
    let (results, _, _) = solve("tan(x)/tan(x) = 1", &[], &[]);
    let [answer] = results.as_slice() else {
        panic!("{results:?}");
    };
    assert!(answer.starts_with("x = piecewise(@1, "), "{answer}");
    assert!(
        answer.contains("tan(@1)") && answer.ends_with("/= 0)"),
        "{answer}"
    );
}

#[test]
fn an_identity_read_over_the_reals_answers_its_range() {
    assert_answer("ln(x) - ln(x) = 0", &["x real"], &["x > 0"]);
    assert_answer("sqrt(x) - sqrt(x) = 0", &["x real"], &["x >= 0"]);
    assert_answer("sqrt(x) - sqrt(x) = 0", &[], &["x = @1"]);
    assert_answer(
        "ln(x) - ln(x) + (x-1)/(x-1) = 1",
        &["x real"],
        &["0 < x < 1", "x > 1"],
    );
}

#[test]
fn an_identity_with_nothing_to_exclude_is_every_value() {
    assert_answer("x = x", &[], &["x = @1"]);
    assert_answer("1/(x^2+1) = 1/(x^2+1)", &[], &["x = @1"]);
}

#[test]
fn general_solve_and_a_nested_solve_answer_the_same() {
    let (results, _, _) = general("x/x = 1", None);
    assert_eq!(results, ["x = piecewise(@1, @1 /= 0)"]);
    let op = EngineOp::Simplify {
        expr: typed("solve(x/x = 1, x)"),
        options: SimplifyOptions::default(),
    };
    assert_eq!(
        answer(op, EvalSettings::default()).0,
        ["[x = piecewise(@1, @1 /= 0)]"]
    );
}

#[test]
fn degree_mode_leaves_the_arbitrary_constant_alone() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    let solved = |text: &str| -> Vec<String> {
        let op = EngineOp::Solve {
            expr: typed(text),
            vars: vec![Name::new("x")],
        };
        answer(op, degrees.clone()).0
    };
    assert_eq!(solved("x/x = 1"), ["x = piecewise(@1, @1 /= 0)"]);
    // The angle stays as typed: no factor of pi enters the condition.
    let results = solved("(sin(x)+1/2)/(sin(x)+1/2) = 1");
    assert_eq!(results, ["x = piecewise(@1, sin(@1) + 1/2 /= 0)"]);
}

#[test]
fn a_parametric_system_names_its_condition() {
    let (results, _, warning) = solve("[x/x = y, y = 1]", &["x", "y"], &[]);
    assert_eq!(results, ["[x = @1, y = 1]"]);
    assert_eq!(warning.as_deref(), Some("holds only where @1 /= 0"));
}

#[test]
fn an_identity_read_over_the_reals_keeps_the_declared_range() {
    assert_answer("ln(x) - ln(x) = 0", &["x > 2"], &["x > 2"]);
    assert_answer("sqrt(x) - sqrt(x) = 0", &["x < 3"], &["0 <= x < 3"]);
    assert_answer("ln(x) - ln(x) = 0", &["x < -1"], &[]);
}

#[test]
fn hyperbolic_poles_and_a_logarithm_base_of_one_are_undefined() {
    assert_none("x*coth(x)/coth(x) = 0");
    assert_none("x*csch(x)/csch(x) = 0");
    assert_none("(x-1)*(log(5,x) - log(5,x) + 1) = 0");
}

#[test]
fn a_symbolic_linear_answer_says_its_domain_was_not_checked() {
    let (results, _, warning) = solve("x + a + 1/(x-1) > 1/(x-1)", &["x"], &[]);
    assert_eq!(results, ["x > -a"]);
    let warning = warning.expect("a warning");
    assert!(warning.contains(UNCHECKED), "{warning}");
}

// --- Conditions on parameters ---

fn assert_holds_only_where(text: &str, vars: &[&str], results: &[&str], conditions: &str) {
    let (got, _, warning) = solve(text, vars, &[]);
    assert_eq!(got, results, "{text}");
    assert_eq!(
        warning.as_deref(),
        Some(format!("holds only where {conditions}").as_str()),
        "{text}"
    );
}

#[test]
fn a_condition_the_answer_does_not_show_is_warned_about() {
    assert_holds_only_where("x + 1/a = 1/a + 2", &["x"], &["x = 2"], "a /= 0");
    assert_holds_only_where("x/a = 1", &["x"], &["x = a"], "a /= 0");
    assert_holds_only_where("x*sec(a) = 1", &["x"], &["x = cos(a)"], "cos(a) /= 0");
    assert_holds_only_where("x = 1 + a/a", &["x"], &["x = 2"], "a /= 0");
    // A power is nonzero exactly where its base is.
    assert_holds_only_where("(a x - a)/a^2 = 0", &["x"], &["x = 1"], "a /= 0");
    // Nor does a constant factor move where a value vanishes.
    assert_holds_only_where("x/(2a) = 1", &["x"], &["x = 2*a"], "a /= 0");
    // Nothing is left to check at a value where the equation is undefined.
    assert_holds_only_where("a x + 1/a = 1/a", &["x"], &["x = 0"], "a /= 0");
}

#[test]
fn a_system_an_identity_and_inequalities_warn_too() {
    let system = "[x + 1/a = 1/a + 1, y = 2]";
    assert_holds_only_where(system, &["x", "y"], &["[x = 1, y = 2]"], "a /= 0");
    assert_holds_only_where("x + 1/a - 1/a = x", &["x"], &["x = @1"], "a /= 0");
    assert_holds_only_where("x + 1/a - 1/a > 0", &["x"], &["x > 0"], "a /= 0");
    let chain = "[x + 1/a - 1/a > 0, x < 5]";
    assert_holds_only_where(chain, &["x"], &["0 < x < 5"], "a /= 0");
    let region = "[x + y <= 1 + 1/a - 1/a, x >= 0, y >= 0]";
    let corners = ["[x = 0, y = 0]", "[x = 0, y = 1]", "[x = 1, y = 0]"];
    assert_holds_only_where(region, &["x", "y"], &corners, "a /= 0");
}

#[test]
fn general_solve_keeps_the_condition_on_the_other_unknown() {
    let op = EngineOp::SolveGeneral {
        expr: typed("sec(x) = csc(y)"),
        var: Some(Name::new("y")),
        interval: None,
    };
    let (results, _, warning) = answer(op, EvalSettings::default());
    assert_eq!(results.len(), 2, "{results:?}");
    assert_eq!(warning.as_deref(), Some("holds only where cos(x) /= 0"));
}

#[test]
fn a_solve_inside_an_expression_keeps_the_condition() {
    let op = EngineOp::Simplify {
        expr: typed("solve(x/a = 1, x)"),
        options: SimplifyOptions::default(),
    };
    let (_, _, warning) = answer(op, EvalSettings::default());
    assert_eq!(warning.as_deref(), Some("holds only where a /= 0"));
}

#[test]
fn a_condition_the_answer_shows_or_the_declarations_prove_is_not_repeated() {
    for (text, assumptions) in [
        ("x = a/(a-1)", &[][..]),
        ("x = ln(a)", &[]),
        ("x = 1/a", &[]),
        ("x/a = 1", &["a > 0"]),
        ("x + 1/(a^2+1) - 1/(a^2+1) = 1", &[]),
        ("x + 1/2 = 1", &[]),
    ] {
        let (results, _, warning) = solve(text, &["x"], assumptions);
        assert_eq!(results.len(), 1, "{text}: {results:?}");
        assert_eq!(warning, None, "{text}");
    }
}

#[test]
fn a_parameter_condition_is_named_in_the_session_angle_unit() {
    let degrees = || EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    for (text, expected) in [
        ("x/asin(a) = 1", "holds only where asin(a) /= 0"),
        ("x*csc(2a + 30) = 1", "holds only where sin(2*a + 30) /= 0"),
        ("x*sec(a) = 1", "holds only where cos(a) /= 0"),
        // The same for a system, a pair of inequalities and a solve inside an expression.
        ("[x/asin(a) = 1, y = 2]", "holds only where asin(a) /= 0"),
        (
            "[x + 1/asin(a) - 1/asin(a) > 0, x < 5]",
            "holds only where asin(a) /= 0",
        ),
    ] {
        let vars = if text.starts_with("[x/") {
            vec![Name::new("x"), Name::new("y")]
        } else {
            vec![Name::new("x")]
        };
        let op = EngineOp::Solve {
            expr: typed(text),
            vars,
        };
        let (_, _, warning) = answer(op, degrees());
        assert_eq!(warning.as_deref(), Some(expected), "{text}");
    }
    let op = EngineOp::Simplify {
        expr: typed("solve(x/asin(a) = 1, x)"),
        options: SimplifyOptions::default(),
    };
    let (_, _, warning) = answer(op, degrees());
    assert_eq!(warning.as_deref(), Some("holds only where asin(a) /= 0"));
}
