//! Solve of an equation or a system whose unknown is declared: a solution outside the
//! declaration is left out and counted in the message, one that cannot be decided stays with a
//! warning, and an unknown with no declaration keeps every solution, complex ones included.

mod common;
use common::*;

use acas_engine::{AngleUnit, EngineOp, EngineOutput, EvalSettings, SimplifyOptions};
use acas_expr::{Name, print_canonical};

/// The solutions as canonical texts, then the note, then the warning.
type Answer = (Vec<String>, Option<String>, Option<String>);

fn solve_in(settings: EvalSettings, text: &str, vars: &[&str]) -> Answer {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vars.iter().map(|var| Name::new(*var)).collect(),
    };
    let EngineOutput {
        results,
        note,
        warning,
    } = run(op, settings).unwrap_or_else(|error| panic!("{text}: {error:?}"));
    (results.iter().map(print_canonical).collect(), note, warning)
}

fn solve(text: &str, vars: &[&str], assumptions: &[&str]) -> Answer {
    solve_in(declared(EvalSettings::default(), assumptions), text, vars)
}

/// Asserts the solutions kept and the message about the ones left out: a warning when some
/// solution stays, else the note.
fn assert_kept(text: &str, assumptions: &[&str], kept: &[&str], message: &str) {
    let (results, note, warning) = solve(text, &[], assumptions);
    assert_eq!(results, kept, "{text} {assumptions:?}");
    let (shown, silent) = if kept.is_empty() {
        (note, warning)
    } else {
        (warning, note)
    };
    let expected = (!message.is_empty()).then(|| message.to_owned());
    assert_eq!(shown, expected, "{text} {assumptions:?}");
    assert_eq!(silent, None, "{text} {assumptions:?}");
}

#[test]
fn a_sign_keeps_its_side() {
    let one = "1 solution outside x > 0 left out";
    assert_kept("x^2 = 4", &["x > 0"], &["x = 2"], one);
    assert_kept("x^2 = 2", &["x > 0"], &["x = sqrt(2)"], one);
    assert_kept("x^2 = pi", &["x > 0"], &["x = sqrt(pi)"], one);
    assert_kept("x^2 + x - 6 = 0", &["x > 0"], &["x = 2"], one);
    assert_kept(
        "x^2 = 4",
        &["x < 0"],
        &["x = -2"],
        "1 solution outside x < 0 left out",
    );
    assert_kept("ln(x) = 1", &["x > 0"], &["x = e"], "");
}

#[test]
fn zero_belongs_to_a_closed_end_only() {
    assert_kept("x^2 = 0", &["x >= 0"], &["x = 0"], "");
    assert_kept(
        "x^2 = 0",
        &["x > 0"],
        &[],
        "No solutions with x > 0 (1 left out)",
    );
    assert_kept(
        "x^2 - x = 0",
        &["x <= 0"],
        &["x = 0"],
        "1 solution outside x <= 0 left out",
    );
}

#[test]
fn every_solution_outside_is_no_solution() {
    assert_kept(
        "x^3 = -8",
        &["x > 0"],
        &[],
        "No solutions with x > 0 (3 left out)",
    );
    assert_kept(
        "x + 3 = 0",
        &["x > 0"],
        &[],
        "No solutions with x > 0 (1 left out)",
    );
    // Nothing is left out where nothing was found.
    assert_kept("sqrt(x) = -2", &["x > 0"], &[], "No solutions found");
}

#[test]
fn a_range_uses_both_ends() {
    let range = &["x > 0", "x < 3"];
    assert_kept(
        "x^2 = 4",
        range,
        &["x = 2"],
        "1 solution outside 0 < x < 3 left out",
    );
    assert_kept(
        "x^2 = 16",
        range,
        &[],
        "No solutions with 0 < x < 3 (2 left out)",
    );
    let closed = &["x >= -2", "x <= 1/2"];
    assert_kept(
        "x^2 = 4",
        closed,
        &["x = -2"],
        "1 solution outside -2 <= x <= 1/2 left out",
    );
    assert_kept(
        "x^2 - x = 0",
        &["x > 1"],
        &[],
        "No solutions with x > 1 (2 left out)",
    );
    assert_kept(
        "x^2 - x = 0",
        &["x >= 1"],
        &["x = 1"],
        "1 solution outside x >= 1 left out",
    );
}

#[test]
fn a_declared_real_leaves_complex_solutions_out() {
    assert_kept(
        "x^3 = 8",
        &["x real"],
        &["x = 2"],
        "2 solutions outside the real numbers left out",
    );
    assert_kept(
        "x^2 = -4",
        &["x real"],
        &[],
        "No solutions in the real numbers (2 left out)",
    );
    assert_kept("x^2 = 4", &["x real"], &["x = 2", "x = -2"], "");
}

#[test]
fn a_declared_integer_keeps_whole_numbers() {
    let left_out = "No solutions in the integers (1 left out)";
    assert_kept("2*n = 3", &["n integer"], &[], left_out);
    assert_kept("n^2 = 4", &["n integer"], &["n = 2", "n = -2"], "");
    assert_kept(
        "n^2 = 2",
        &["n integer"],
        &[],
        "No solutions in the integers (2 left out)",
    );
    assert_kept(
        "n^2 = 4",
        &["n integer", "n > 0"],
        &["n = 2"],
        "1 solution outside the integers with n > 0 left out",
    );
}

#[test]
fn real_roots_written_with_radicals_of_complex_numbers() {
    let (results, _, warning) = solve("x^3 - 3*x + 1 = 0", &[], &["x > 0"]);
    assert_eq!(results.len(), 2, "{results:?}");
    assert_eq!(
        warning.as_deref(),
        Some("1 solution outside x > 0 left out")
    );
    let (results, _, warning) = solve("x^3 - 3*x + 1 = 0", &[], &["x real"]);
    assert_eq!(results.len(), 3, "{results:?}");
    assert_eq!(warning, None);
}

#[test]
fn roots_with_no_formula() {
    assert_kept(
        "x^5 - x - 1 = 0",
        &["x > 0"],
        &["x = RootOf(x^5 - x - 1, 4)"],
        "4 solutions outside x > 0 left out",
    );
}

#[test]
fn an_absolute_value_counts_what_it_leaves_out() {
    assert_kept(
        "abs(x) = 2",
        &["x > 0"],
        &["x = 2"],
        "1 solution outside x > 0 left out",
    );
    assert_kept(
        "abs(x - 5) = 1",
        &["x > 0", "x < 5"],
        &["x = 4"],
        "1 solution outside 0 < x < 5 left out",
    );
}

#[test]
fn a_declared_parameter_decides_a_symbolic_solution() {
    let (results, note, warning) = solve("x^2 = a", &["x"], &["x > 0", "a > 0"]);
    assert_eq!(results, ["x = sqrt(a)"]);
    assert_eq!(note, None);
    assert_eq!(
        warning.as_deref(),
        Some("1 solution outside x > 0 left out")
    );
}

#[test]
fn an_undecided_solution_stays_with_a_warning() {
    for (text, assumptions, solutions) in [
        (
            "x^2 = a",
            &["x > 0"][..],
            &["x = sqrt(a)", "x = -sqrt(a)"][..],
        ),
        ("x^2 = a", &["x > 1", "a > 0"], &["x = sqrt(a)"]),
        ("a*x = b", &["x > 0"], &["x = b/a"]),
    ] {
        let (results, note, warning) = solve(text, &["x"], assumptions);
        assert_eq!(results, solutions, "{text}");
        assert_eq!(note, None, "{text}");
        let warning = warning.expect("a warning");
        assert!(
            warning.contains("could not check every solution against x > "),
            "{text}: {warning}"
        );
    }
}

#[test]
fn an_undeclared_or_complex_unknown_keeps_every_solution() {
    for assumptions in [&[][..], &["x complex"], &["y > 0"]] {
        assert_kept("x^2 = 4", assumptions, &["x = 2", "x = -2"], "");
        assert_kept("x^2 = -4", assumptions, &["x = 2*i", "x = -(2*i)"], "");
    }
}

#[test]
fn an_identity_and_an_equation_with_no_formula_stay() {
    assert_kept("x = x", &["x > 0"], &["x = @1"], "");
    let echoed = solve("x^x + sin(x) = 5", &[], &[]);
    assert_eq!(solve("x^x + sin(x) = 5", &[], &["x > 0"]), echoed);
}

#[test]
fn a_periodic_equation_joins_its_warnings() {
    let (results, _, warning) = solve("sin(x) = -1/2", &[], &["x > 0"]);
    assert_eq!(results, ["x = 7*pi/6"]);
    let warning = warning.expect("a warning");
    assert!(
        warning.contains("1 solution outside x > 0 left out"),
        "{warning}"
    );
    assert!(warning.contains("periodic equation"), "{warning}");
}

#[test]
fn a_range_in_degree_mode_is_in_degrees() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    for (text, assumptions, kept) in [
        ("sin(x) = 1/2", &["x > 0", "x < 90"][..], "x = 30"),
        ("sin(x) = 1/2", &["x > 100", "x < 200"], "x = 150"),
        ("sin(x) = -1/2", &["x > 0"], "x = 210"),
    ] {
        let settings = declared(degrees.clone(), assumptions);
        let (results, _, _) = solve_in(settings, text, &[]);
        assert_eq!(results, [kept], "{text} {assumptions:?}");
    }
}

#[test]
fn a_system_drops_the_solutions_with_a_value_outside() {
    let system = "[x^2 = 4, y = x + 1]";
    let vars = &["x", "y"];
    let (results, note, warning) = solve(system, vars, &["x > 0"]);
    assert_eq!(results, ["[x = 2, y = 3]"]);
    assert_eq!(note, None);
    assert_eq!(
        warning.as_deref(),
        Some("1 solution outside x > 0 left out")
    );
    let (results, _, warning) = solve(system, vars, &["x < 0", "y < 0"]);
    assert_eq!(results, ["[x = -2, y = -1]"]);
    assert_eq!(
        warning.as_deref(),
        Some("1 solution outside the declared domains left out")
    );
    let (results, note, _) = solve(system, vars, &["x < 0", "y > 0"]);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(
        note.as_deref(),
        Some("No solutions in the declared domains (2 left out)")
    );
    assert_eq!(solve(system, vars, &[]).0.len(), 2);
}

#[test]
fn a_linear_system_is_checked_too() {
    let (results, note, _) = solve("[x + y = 1, x - y = -5]", &["x", "y"], &["x > 0"]);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(
        note.as_deref(),
        Some("No solutions with x > 0 (1 left out)")
    );
    let (results, _, warning) = solve("[x + y = 1, x - y = -5]", &["x", "y"], &["y > 0"]);
    assert_eq!(results, ["[x = -2, y = 3]"]);
    assert_eq!(warning, None);
    // A free unknown is any value: the family stays.
    let (results, _, _) = solve("[x + y = 1]", &["x", "y"], &["x > 0"]);
    assert_eq!(results, ["[x = @1, y = 1 - @1]"]);
}

#[test]
fn the_solve_function_reports_what_it_filters() {
    let simplify = |text: &str| {
        let out = run(
            EngineOp::Simplify {
                expr: typed(text),
                options: SimplifyOptions::default(),
            },
            declared(EvalSettings::default(), &["x > 0"]),
        )
        .unwrap_or_else(|error| panic!("{text}: {error:?}"));
        (print_canonical(&out.results[0]), out.warning, out.note)
    };
    let (result, warning, _) = simplify("solve(x^2 = 4, x)");
    assert_eq!(result, "[x = 2]");
    assert_eq!(
        warning.as_deref(),
        Some("1 solution outside x > 0 left out")
    );
    let (result, _, note) = simplify("solve(x^2 = -4, x)");
    assert_eq!(result, "[]");
    assert_eq!(
        note.as_deref(),
        Some("No solutions with x > 0 (2 left out)")
    );
    let (result, _, _) = simplify("solve([x^2 = 4, y = x + 1], [x, y])");
    assert_eq!(result, "[x = 2, y = 3]");
}

#[test]
fn principal_solutions_outside_are_not_the_only_solutions() {
    let (results, note, warning) = solve("sin(x) = 1/2", &[], &["x > 10"]);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(
        note.as_deref(),
        Some(
            "No principal solutions with x > 10 (2 left out); periodic equation: only its \
             principal solutions are listed; try General solve"
        )
    );
    assert_eq!(warning, None);
}

#[test]
fn a_declared_real_leaves_out_a_negative_radicand() {
    let real = &["x real"];
    assert_kept(
        "sqrt(3x+4) + sqrt(x-4) = 2sqrt(x)",
        real,
        &["x = 4"],
        "1 solution left out where the equation is not real",
    );
    for text in [
        "sqrt(x-4) = sqrt(2x-3)",
        "sqrt(x-5) = sqrt(2x-3)",
        "sqrt(x) = sqrt(2x+1)",
    ] {
        assert_kept(
            text,
            real,
            &[],
            "No solutions found (1 left out where the equation is not real)",
        );
    }
}

#[test]
fn a_declared_real_leaves_out_a_logarithm_of_a_negative_number() {
    let none = "No solutions found (1 left out where the equation is not real)";
    assert_kept("ln(x) = ln(2x+1)", &["x real"], &[], none);
    assert_kept("log(x, 2) = log(2x+1, 2)", &["x real"], &[], none);
}

#[test]
fn a_declared_real_keeps_roots_inside_the_domain() {
    assert_kept("sqrt(x-4) = 1", &["x real"], &["x = 5"], "");
    assert_kept("sqrt(x) = sqrt(2-x)", &["x real"], &["x = 1"], "");
    assert_kept("ln(x) = 1", &["x real"], &["x = e"], "");
    // A zero radicand is inside.
    assert_kept("sqrt(x-2) = 0", &["x real"], &["x = 2"], "");
}

#[test]
fn an_undeclared_unknown_is_not_read_over_the_reals() {
    assert_kept("ln(x) = ln(2x+1)", &[], &["x = -1"], "");
    assert_kept("sqrt(x) = sqrt(2x+1)", &["x complex"], &["x = -1"], "");
}

#[test]
fn a_declared_real_keeps_inverse_functions_inside_their_domain() {
    let one = "1 solution left out where the equation is not real";
    for (text, kept) in [
        ("(x-2)*asin(x) = 0", "x = 0"),
        ("(x-2)*acos(x) = 0", "x = 1"),
        ("(x-2)*atanh(x) = 0", "x = 0"),
        ("(x+1)*acosh(x) = 0", "x = 1"),
    ] {
        assert_kept(text, &["x real"], &[kept], one);
    }
}
