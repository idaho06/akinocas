//! `iterate`, `iterates` without a count, `solve`, `factor` and `expand` inside an expression:
//! every operation that works on an expression evaluates them first, the empty list is a value,
//! and a call that cannot be evaluated stays as it is.

mod common;
use common::*;

use acas_engine::{
    AngleUnit, EngineError, EngineOp, EngineResponse, EvalSettings, FactorAmount, SimplifyOptions,
};
use acas_expr::Name;

fn run_simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

fn simplify(text: &str) -> String {
    canonical_one(run_simplify(text))
}

fn approximate(text: &str, digits: u32) -> String {
    canonical_one(run_default(EngineOp::Approximate {
        expr: typed(text),
        digits,
    }))
}

fn expand(text: &str) -> String {
    canonical_one(run_default(EngineOp::Expand {
        expr: typed(text),
        vars: vec![],
    }))
}

fn factor(text: &str) -> String {
    canonical_one(run_default(EngineOp::Factor {
        expr: typed(text),
        amount: FactorAmount::Rational,
        vars: vec![],
    }))
}

// ---- iterate ----

#[test]
fn iterate_is_the_nth_term() {
    assert_eq!(simplify("iterate(5-6/x, x, 11, 3)"), "601/179");
    assert_eq!(simplify("iterate(2x, x, 1, 10)"), "1024");
}

#[test]
fn iterate_with_no_steps_is_the_start_value() {
    assert_eq!(simplify("iterate(1+1/x, x, 1, 0)"), "1");
    assert_eq!(simplify("iterate(1+1/x, x, a, 0)"), "a");
}

#[test]
fn iterate_approximated_is_the_decimal_of_the_term() {
    assert_eq!(approximate("iterate(5-6/x, x, 1.8, 6)", 10), "4.113043478");
}

#[test]
fn iterate_evaluates_an_inner_diff_at_each_term() {
    assert_eq!(simplify("iterate(x + diff(x^2, x), x, 3, 2)"), "27");
}

#[test]
fn iterate_with_a_symbolic_count_stays() {
    assert_eq!(simplify("iterate(2x, x, 1, n)"), "iterate(2*x, x, 1, n)");
}

#[test]
fn iterate_has_the_step_cap_of_iterates() {
    let Err(error) = run_simplify("iterate(2x, x, 1, 1001)") else {
        panic!("more than a thousand steps are refused");
    };
    let EngineError::Unsupported(message) = error else {
        panic!("{error:?}");
    };
    assert!(message.contains("1000"), "{message}");
}

// ---- iterates without a count ----

#[test]
fn iterates_stops_at_a_repeated_value_and_includes_it() {
    assert_eq!(simplify("iterates(5-6/x, x, 2)"), "[2, 2]");
    assert_eq!(simplify("iterates(x^2, x, 0)"), "[0, 0]");
    assert_eq!(simplify("iterates(x^2, x, 1)"), "[1, 1]");
}

#[test]
fn iterates_stops_at_a_cycle() {
    assert_eq!(simplify("iterates(-x, x, 1)"), "[1, -1, 1]");
}

#[test]
fn iterates_with_a_count_is_unchanged() {
    assert_eq!(
        simplify("iterates(1+1/x, x, 1, 4)"),
        "[1, 2, 3/2, 5/3, 8/5]"
    );
}

#[test]
fn approximate_iterates_compare_the_terms_at_the_precision() {
    let got = approximate("iterates(5-6/x, x, 1.8)", 10);
    assert!(
        got.starts_with("[1.8, 1.666666667, 1.4, 0.7142857143, -3.4, 6.764705882"),
        "{got}"
    );
    assert!(got.ends_with(", 3, 3]"), "{got}");
}

#[test]
fn iterates_with_no_repeat_is_an_error_that_asks_for_a_count() {
    for text in ["iterates(x/2, x, 1)", "iterates(x+1, x, 1)"] {
        let Err(error) = run_simplify(text) else {
            panic!("{text}: no repeated value in a thousand terms is an error");
        };
        let EngineError::Unsupported(message) = error else {
            panic!("{text}: {error:?}");
        };
        assert!(
            message.contains("1000") && message.contains("iterates"),
            "{text}: {message}"
        );
    }
}

// ---- solve ----

#[test]
fn solve_of_one_equation_is_the_list_of_its_solutions() {
    let periodic = canonical_warned(
        run_default(EngineOp::Simplify {
            expr: typed("solve(sin(x) = 1/2, x)"),
            options: SimplifyOptions::default(),
        }),
        &["periodic equation", "try General solve"],
    );
    assert_eq!(periodic, "[x = pi/6, x = 5*pi/6]");
    assert_eq!(simplify("solve(x^2 = 4, x)"), "[x = 2, x = -2]");
}

#[test]
fn a_single_root_is_still_a_list() {
    assert_eq!(simplify("solve(x - 3 = 0, x)"), "[x = 3]");
}

#[test]
fn no_solution_is_the_empty_list() {
    assert_eq!(simplify("solve(x = x + 1, x)"), "[]");
    assert_eq!(simplify("solve([x + y = 27, x + y = 28], [x, y])"), "[]");
}

#[test]
fn solve_of_a_system_is_its_solution_vector() {
    assert_eq!(
        simplify("solve([x + y = 27, x - y = 5], [x, y])"),
        "[x = 16, y = 11]"
    );
    assert_eq!(
        simplify("solve([x + y = 27, 2x + 2y = 54], [x, y])"),
        "[x = @1, y = 27 - @1]"
    );
}

#[test]
fn several_solutions_of_a_system_are_a_list_of_vectors() {
    assert_eq!(
        simplify("solve([x + y = 10, x y = 21], [x, y])"),
        "[[x = 3, y = 7], [x = 7, y = 3]]"
    );
}

#[test]
fn approximate_evaluates_solve_then_approximates_each_equation() {
    let periodic = canonical_warned(
        run_default(EngineOp::Approximate {
            expr: typed("solve(sin(x) = 1/2, x)"),
            digits: 10,
        }),
        &["periodic equation", "try General solve"],
    );
    assert_eq!(periodic, "[x = 0.5235987756, x = 2.617993878]");
    assert_eq!(approximate("solve(x = x + 1, x)", 10), "[]");
}

#[test]
fn expand_evaluates_solve_too() {
    assert_eq!(simplify("solve(x^2 = 4, x)"), "[x = 2, x = -2]");
    assert_eq!(expand("solve(x^2 = 4, x)"), "[x = 2, x = -2]");
}

// ---- factor and expand ----

#[test]
fn factor_and_expand_evaluate_inside_an_expression() {
    assert_eq!(simplify("factor(x^2 - 1)"), "(x + 1)*(x - 1)");
    assert_eq!(simplify("expand((x+1)^3)"), "x^3 + 3*x^2 + 3*x + 1");
    assert_eq!(simplify("expand((x+1)^2) - x^2"), "2*x + 1");
    // The factored value is the result: Simplify does not multiply it out again.
    assert_eq!(simplify("factor(x^2 - 1) + 1"), "(x + 1)*(x - 1) + 1");
}

#[test]
fn the_forms_nest() {
    assert_eq!(simplify("expand(factor(x^2 - 1))"), "x^2 - 1");
    let got = simplify("solve(factor(x^2 - 1) = 0, x)");
    assert!(
        got.starts_with('[') && got.contains("x = 1") && got.contains("x = -1"),
        "{got}"
    );
}

#[test]
fn every_operation_evaluates_the_forms_first() {
    assert_eq!(expand("factor(x^2 - 1)"), "x^2 - 1");
    assert_eq!(factor("expand((x+1)^3)"), "(x + 1)^3");
    assert_eq!(approximate("expand((x+1/2)^2)", 4), "x^2 + x + 0.25");
}

// ---- the empty list ----

#[test]
fn an_empty_list_maps_to_itself_in_every_operation() {
    assert_eq!(simplify("[]"), "[]");
    assert_eq!(expand("[]"), "[]");
    assert_eq!(factor("[]"), "[]");
    assert_eq!(approximate("[]", 10), "[]");
}

// ---- a generator over a body that stays unevaluated ----

#[test]
fn a_generator_keeps_its_values_when_an_open_binder_on_its_variable_stays() {
    // Substituting a value cannot reach inside the binder, so the call is left as typed.
    for text in [
        "iterate(int(x^x, x), x, 3, 1)",
        "iterate(int(x^x, x) + 1, x, 3, 2)",
        "iterate(int(x^x, x), x, t, 1)",
        "iterate(taylor(floor(x), x, 0, 2), x, 3, 1)",
        "iterates(int(x^x, x), x, 3, 2)",
        "iterates(int(x^x, x), x, 3)",
        "vector(int(x^x, x), x, 3)",
        "vector(taylor(floor(x), x, 0, 2), x, 1, 3)",
        "vector(k + int(k^k, k), k, [1, 2])",
    ] {
        let expected = acas_expr::print_canonical(&typed(text));
        assert_eq!(simplify(text), expected, "{text}");
    }
}

#[test]
fn a_generator_evaluates_over_a_binder_that_resolves_or_ignores_its_variable() {
    assert_eq!(simplify("iterate(diff(x^2, x), x, 3, 1)"), "6");
    assert_eq!(simplify("vector(diff(x^2, x), x, 3)"), "[2, 4, 6]");
    assert_eq!(simplify("vector(int(x, x), x, 2)"), "[1/2, 2]");
    // A definite integral binds its own variable: the value has nothing to reach inside it.
    let text = simplify("iterate(x + int(x^x, x, 0, 1), x, 3, 1)");
    assert!(text.contains('3') && !text.starts_with("iterate"), "{text}");
    // An open binder on another variable takes no value.
    let text = simplify("iterate(x + int(t^t, t), x, 3, 1)");
    assert!(text.contains('3') && !text.starts_with("iterate"), "{text}");
}

// ---- iterate under solve and check ----

fn solve(text: &str, var: &str) -> String {
    let response = run_default(EngineOp::Solve {
        expr: typed(text),
        vars: vec![acas_expr::Name::new(var)],
    });
    match response {
        Ok(output) => output
            .results
            .iter()
            .map(acas_expr::print_canonical)
            .collect::<Vec<_>>()
            .join(" ; "),
        other => format!("{other:?}"),
    }
}

#[test]
fn solve_evaluates_iterate() {
    assert_eq!(solve("y = iterate(diff(x^2, x), x, 3, 1)", "y"), "y = 6");
    assert_eq!(solve("iterate(diff(x^2, x), x, 2t, 1) = 8", "t"), "t = 2");
    assert_eq!(solve("iterate(2x, x, t, 3) = 8", "t"), "t = 1");
    assert_eq!(solve("iterate(diff(x^2 y, x), x, 3, 1) = 12", "y"), "y = 2");
    assert_eq!(solve("iterate(diff(x^2, x), x, t, 1) > 4", "t"), "t > 2");
    assert_eq!(
        solve("[iterate(diff(x^2, x), x, 3, 1) = t, t + z = 7]", "t"),
        solve("[6 = t, t + z = 7]", "t")
    );
}

#[test]
fn check_evaluates_iterate() {
    let check = |text: &str| canonical_one(run_default(EngineOp::Check(typed(text))));
    assert_eq!(check("iterate(diff(x^2, x), x, 3, 1) = 6"), "true");
    assert_eq!(check("iterate(diff(x^2, x), x, 3, 1) = 7"), "false");
    assert_eq!(check("iterate(5-6/x, x, 11, 3) = 601/179"), "true");
}

#[test]
fn solve_leaves_an_iterate_it_cannot_evaluate() {
    let text = solve("iterate(int(x^x, x), x, t, 1) = 8", "t");
    assert!(text.contains("iterate"), "{text}");
}

// ---- warnings from inside a command ----

/// The warning of an integral whose constant factor hides a divergence.
const DIVERGES: &str = "the integral diverges at t = 0 for a nonzero constant factor";

/// The warning of a successful Simplify.
fn warning(text: &str, settings: EvalSettings) -> Option<String> {
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    match run(op, settings) {
        Ok(output) => output.warning.map(String::from),
        Err(error) => panic!("{text}: {error:?}"),
    }
}

/// The warning of a successful `solve` command.
fn solve_command_warning(text: &str, vars: &[&str], settings: EvalSettings) -> Option<String> {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vars.iter().map(|var| Name::new(*var)).collect(),
    };
    match run(op, settings) {
        Ok(output) => output.warning.map(String::from),
        Err(error) => panic!("{text}: {error:?}"),
    }
}

/// The Solve command's warning for an equation holding a divergent integral.
fn diverging_solve_warning() -> String {
    let equation = "x*int(a/t^2, t, -1, 1) = 0";
    let warning = solve_command_warning(equation, &["x"], Default::default()).expect("a warning");
    assert!(warning.starts_with(DIVERGES), "{warning}");
    warning
}

#[test]
fn a_solve_call_keeps_the_calculus_warnings_of_its_equation() {
    let text = "solve(x*int(a/t^2, t, -1, 1) = 0, x)";
    assert_eq!(
        warning(text, Default::default()),
        Some(diverging_solve_warning())
    );
}

#[test]
fn a_generator_keeps_the_warning_of_a_term_an_infinity_absorbs() {
    for text in [
        "vector(k*int(1/t^2, t, -1, 1) + int(a/t^2, t, -1, 1), k, 1, 2)",
        "iterate(int(1/t^2, t, -1, 1) + int(a/t^2, t, -1, 1), u, 0, 1)",
        "iterates(int(1/t^2, t, -1, 1) + int(a/t^2, t, -1, 1), u, 0, 1)",
    ] {
        assert_eq!(
            warning(text, Default::default()).as_deref(),
            Some(DIVERGES),
            "{text}"
        );
    }
}

#[test]
fn an_optimization_call_keeps_the_calculus_warnings_of_its_constraints() {
    let text = "maximize(u, [u <= 1 + 0 int(a/t^2, t, -1, 1)])";
    assert_eq!(warning(text, Default::default()).as_deref(), Some(DIVERGES));
}

#[test]
fn a_solve_call_keeps_the_parameter_warning_of_the_solve_command() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..Default::default()
    };
    for (equation, vars, settings) in [
        (
            "[a x + y = 1, x + a y = 1]",
            &["x", "y"][..],
            EvalSettings::default(),
        ),
        ("[x + y = 1, x + y = a]", &["x", "y"], Default::default()),
        ("a x = a", &["x"], Default::default()),
        ("sin(a) x = sin(a)", &["x"], degrees),
    ] {
        let expected = solve_command_warning(equation, vars, settings.clone());
        assert!(expected.is_some(), "{equation}");
        let nested = format!("solve({equation}, [{}])", vars.join(", "));
        assert_eq!(warning(&nested, settings), expected, "{nested}");
    }
}

#[test]
fn a_solve_call_says_nothing_about_an_index_bound_around_it() {
    assert_eq!(
        warning("vector(solve(k x = k, x), k, 1, 3)", Default::default()),
        None
    );
}

#[test]
fn a_repeated_warning_is_given_once() {
    let text = "vector(solve(x*int(a/t^2, t, -1, 1) = 0, x), k, 1, 3)";
    assert_eq!(
        warning(text, Default::default()),
        Some(diverging_solve_warning())
    );
}

#[test]
fn a_generator_names_at_most_three_distinct_warnings() {
    let text = "vector(int(1/t^2, t, -1, 1) + int(a/(t - k/10)^2, t, -1, 1), k, 1, 5)";
    let warning = warning(text, Default::default()).expect("a warning");
    assert_eq!(warning.split("; ").count(), 3, "{warning}");
}

#[test]
fn the_solve_command_keeps_the_warnings_of_a_generator_in_its_equation() {
    let equation = "x = iterate(int(1/t^2, t, -1, 1) + int(a/t^2, t, -1, 1), u, 0, 1)";
    assert_eq!(
        solve_command_warning(equation, &["x"], Default::default()).as_deref(),
        Some(DIVERGES)
    );
}
