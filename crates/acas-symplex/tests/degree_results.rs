//! Degree mode: every result is written in degrees, so it can be used again as input. Covers
//! the arguments of the trigonometric functions, the values of the inverse functions, the
//! operations that call the engine more than once, and numeric checks of the values against
//! the plot evaluator in degrees. Inputs are canonical text.

mod common;
use common::canonical_one;

use acas_engine::{
    AngleUnit, Assumption, CancelToken, Engine, EngineOp, EngineResponse, Env, EnvDef,
    EvalSettings, Precision, SimplifyOptions, TrigMode, VarDomain,
};
use acas_expr::{Expr, Name, parse_canonical, print_canonical};
use acas_plot::{Angle, compile};
use acas_symplex::SymplexEngine;

const X: f64 = 17.3;
const Y: f64 = 8.1;

fn canon(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn degree() -> EvalSettings {
    EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    }
}

fn run_in(op: EngineOp, settings: EvalSettings, env: Env) -> EngineResponse {
    let mut req = common::request(op, settings);
    req.env = env;
    SymplexEngine::new().run(&req, &CancelToken::new())
}

fn run(op: EngineOp) -> EngineResponse {
    run_in(op, degree(), Env::default())
}

fn simplify_op(text: &str, trig: TrigMode) -> EngineOp {
    EngineOp::Simplify {
        expr: canon(text),
        options: SimplifyOptions {
            trig,
            ..SimplifyOptions::default()
        },
    }
}

fn simplify(text: &str) -> String {
    canonical_one(run(simplify_op(text, TrigMode::Auto)))
}

fn approximate(text: &str) -> String {
    canonical_one(run(EngineOp::Approximate {
        expr: canon(text),
        digits: 10,
    }))
}

fn check(text: &str) -> String {
    canonical_one(run(EngineOp::Check(canon(text))))
}

/// The texts of every result, whatever the note or warning.
fn texts(response: EngineResponse) -> Vec<String> {
    let output = response.unwrap_or_else(|e| panic!("{e:?}"));
    output.results.iter().map(print_canonical).collect()
}

fn solve(text: &str) -> Vec<String> {
    texts(run(EngineOp::Solve {
        expr: canon(text),
        vars: vec![Name::new("x")],
    }))
}

fn general(text: &str, interval: Option<(&str, &str)>) -> Vec<String> {
    texts(run(EngineOp::SolveGeneral {
        expr: canon(text),
        var: Some(Name::new("x")),
        interval: interval.map(|(lower, upper)| (canon(lower), canon(upper))),
    }))
}

/// The value of `text` at `x`, with angles in degrees.
fn value_at(text: &str, x: f64) -> f64 {
    let vars = [Name::new("x"), Name::new("y")];
    compile(&canon(text), &vars, Angle::Degree)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .eval(&[x, Y])
}

#[track_caller]
fn assert_close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs().max(1.0),
        "{what}: {actual} ≠ {expected}"
    );
}

#[test]
fn results_are_written_in_degrees() {
    for (input, expected) in [
        ("sin(20)", "sin(20)"),
        ("sin(x)", "sin(x)"),
        ("diff(sin(x), x)", "pi*cos(x)/180"),
        ("int(cos(x), x)", "180*sin(x)/pi"),
        ("asin(1/2)", "30"),
        ("sin(asin(x))", "x"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
    }
    assert_eq!(approximate(&simplify("sin(20)")), "0.3420201433");
}

#[test]
fn trigonometry_expand_works_on_a_sum_of_angles() {
    let expanded = canonical_one(run(simplify_op("sin(x + y)", TrigMode::Expand)));
    assert_eq!(expanded, "sin(x)*cos(y) + sin(y)*cos(x)");
}

#[test]
fn inverse_functions_answer_in_degrees() {
    for (input, expected) in [
        ("atan(1)/45", "1"),
        ("3*asin(x) + 1", "3*asin(x) + 1"),
        ("x*asin(y)/2", "x*asin(y)/2"),
        ("diff(atan(x), x)", "180/(pi*(x^2 + 1))"),
        ("asin(x)^2", "asin(x)^2"),
        ("sqrt(asin(x))", "sqrt(asin(x))"),
        ("ln(asin(x))", "ln(asin(x))"),
        ("asin(x) = y", "asin(x) = y"),
        ("[asin(1/2), acos(x)]", "[30, acos(x)]"),
        // The argument of a complex number is in radians in both modes.
        ("phase(1 + i)", "pi/4"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
    }
    assert_eq!(check("asin(1/2) = 30"), "true");
}

#[test]
fn lists_and_matrices_convert_once() {
    // The sine of 20 degrees is positive, so the `abs` of the root resolves.
    assert_eq!(simplify("sqrt([sin(20), 0]*[sin(20), 0])"), "sin(20)");
    // The sign is read in degrees: in radians `cos(2) - sin(2)` is negative.
    assert_eq!(simplify("abs(cos(2) - sin(2))"), "cos(2) - sin(2)");
    // Approximate reaches this through a simplification, which keeps the angle in degrees,
    // so its value converts once. `sin(30)` would simplify to `1/2` and hide a second
    // conversion.
    assert_eq!(
        approximate("sqrt([sin(20), 0]*[sin(20), 0])"),
        "0.3420201433"
    );
    assert_eq!(approximate("sin(20)"), "0.3420201433");
    assert_eq!(
        approximate("vector(sin(20*k), k, 1, 3)"),
        "[0.3420201433, 0.6427876097, 0.8660254038]"
    );
}

#[test]
fn definitions_convert_once() {
    let env = |target: &str, value: &str| Env {
        defs: vec![EnvDef {
            target: canon(target),
            value: canon(value),
        }],
    };
    for (env, input, expected) in [
        (env("f(t)", "sin(t)"), "diff(f(x), x)", "pi*cos(x)/180"),
        (env("x", "20"), "int(sin(x), x)", "-(180*cos(20)/pi)"),
    ] {
        let response = run_in(simplify_op(input, TrigMode::Auto), degree(), env);
        assert_eq!(canonical_one(response), expected, "{input}");
    }
}

#[test]
fn solutions_are_in_degrees() {
    assert_eq!(solve("sin(x) = a"), ["x = asin(a)", "x = 180 - asin(a)"]);
    assert_eq!(solve("asin(x) = 30"), ["x = 1/2"]);
    assert_eq!(
        general("sin(x) = 1/2", None),
        ["x = 360*@n1 + 30", "x = 360*@n1 + 150"]
    );
    assert_eq!(
        general("sin(x) = 1/2", Some(("0", "360"))),
        ["x = 30", "x = 150"]
    );
}

#[test]
fn precision_modes_keep_the_angles() {
    for precision in [Precision::Mixed, Precision::Approximate] {
        let settings = EvalSettings {
            precision,
            precision_digits: 10,
            ..degree()
        };
        for (input, expected) in [
            ("sin(x) + sin(20)", "sin(x) + 0.3420201433"),
            ("asin(x) + asin(1/3)", "asin(x) + 19.47122063"),
        ] {
            let response = run_in(
                simplify_op(input, TrigMode::Auto),
                settings.clone(),
                Env::default(),
            );
            assert_eq!(canonical_one(response), expected, "{input} {precision:?}");
        }
    }
}

#[test]
fn a_result_keeps_its_value_when_it_is_used_again() {
    for input in [
        "sin(20)",
        "cos(41/2*x)",
        "tan(x/2)",
        "sin(2*x + 30)",
        "sin(x + 90)",
        "cos(180 - x)",
        "sin(x)*cos(y) + cos(x)*sin(y)",
        "sin(x)^2 - cos(x)^2",
        "sin(x)/cos(x)",
        "sin(3*x)/sin(x)",
        "sin(x + y)*sin(x - y)",
        "sqrt(1 - sin(x)^2)",
        "abs(sin(x - 90))",
        "x*sin(x)",
        "sec(x) + csc(x)",
        "cot(x + 20)",
        "sin(sin(x))",
        "atan(x/20)",
        "asin(x/20)*2",
        "acos(x/20) + asin(x/20)",
        "sin(asin(x/20)/2)",
        "cos(atan(x))",
        "asin(sin(x))",
        "atan(x)^2 + 1",
        "x*acos(x/20)",
        "asin(x/20)/asin(y/20)",
        "sin(x)*atan(x)",
        "exp(atan(x)/90)",
        "sin(20)*sin(x) + asin(1/3)",
        "cos(x*pi)",
    ] {
        let value = value_at(input, X);
        for trig in [TrigMode::Auto, TrigMode::Expand, TrigMode::Collect] {
            let result = canonical_one(run(simplify_op(input, trig)));
            let what = format!("{input} {trig:?} → {result}");
            assert_close(value_at(&result, X), value, 1e-9, &what);
            assert_close(value_at(&simplify(&result), X), value, 1e-9, &what);
            assert_close(value_at(&approximate(&result), X), value, 1e-8, &what);
        }
    }
}

#[test]
fn derivatives_and_integrals_agree_with_difference_quotients() {
    let step = 1e-3;
    let quotient =
        |text: &str| (value_at(text, X + step) - value_at(text, X - step)) / (2.0 * step);
    for input in [
        "sin(x)",
        "cos(2*x)",
        "x*sin(x)",
        "atan(x/20)",
        "asin(x/20)",
        "sin(x)^2",
        "tan(x)",
        "sin(x + 30)*x^2",
    ] {
        let derivative = simplify(&format!("diff({input}, x)"));
        let what = format!("diff({input}) → {derivative}");
        assert_close(value_at(&derivative, X), quotient(input), 1e-5, &what);
        let integral = simplify(&format!("int({input}, x)"));
        let what = format!("int({input}) → {integral}");
        assert_close(quotient(&integral), value_at(input, X), 1e-5, &what);
    }
}

#[test]
fn a_long_list_of_angles_is_answered() {
    let list = simplify("vector(sin(7*k + x), k, 1, 200)");
    assert!(list.starts_with("[sin(x + 7), sin(x + 14),"), "{list}");
}

// ---- multiples of an angle ----

fn radian_text(op: EngineOp) -> String {
    canonical_one(run_in(op, EvalSettings::default(), Env::default()))
}

#[test]
fn an_equation_with_a_multiple_of_an_angle_is_solved() {
    assert_eq!(
        solve("sin(2*x) = cos(x)"),
        ["x = 90", "x = -90", "x = 150", "x = 30"]
    );
    assert_eq!(solve("tan(3*x) = 1"), ["x = 15"]);
    assert_eq!(general("tan(3*x) = 1", None), ["x = 60*@n1 + 15"]);
    assert_eq!(
        general("sin(2*x) = cos(x)", Some(("0", "360"))),
        ["x = 30", "x = 90", "x = 150", "x = 270"]
    );
}

#[test]
fn expand_and_collect_give_the_same_text_in_both_units() {
    for input in [
        "sin(2*x)",
        "sin(x)^2",
        "cos(3*x + y)*y",
        "sin(x)*cos(x)",
        "sum(sin(k*x), k, 1, 3)",
    ] {
        for trig in [TrigMode::Expand, TrigMode::Collect] {
            let degrees = canonical_one(run(simplify_op(input, trig)));
            assert_eq!(
                degrees,
                radian_text(simplify_op(input, trig)),
                "{input} {trig:?}"
            );
        }
    }
}

#[test]
fn a_variable_outside_an_angle_keeps_its_value() {
    assert_eq!(simplify("x*sin(2*x)"), "x*sin(2*x)");
    assert_eq!(simplify("diff(sin(2*x), x)"), "pi*cos(2*x)/90");
    for input in [
        "x*sin(2*x) + sin(2*y)",
        "asin(sin(2*x))",
        "sin(2*sin(x))",
        "sin(x^2)",
        "sin(x*y + 30)",
    ] {
        let result = simplify(input);
        assert_close(value_at(&result, X), value_at(input, X), 1e-9, &result);
    }
}

#[test]
fn an_integer_variable_stays_an_integer() {
    let settings = EvalSettings {
        assumptions: vec![Assumption {
            var: Name::new("n"),
            domain: VarDomain::Integer,
        }],
        ..degree()
    };
    let response = run_in(
        simplify_op("sin(180*n)", TrigMode::Auto),
        settings,
        Env::default(),
    );
    assert_eq!(canonical_one(response), "0");
}

#[test]
fn an_identity_names_its_unknown_with_a_plain_constant() {
    assert_eq!(solve("sin(x)^2 + cos(x)^2 = 1"), ["x = @1"]);
}

#[test]
fn a_family_that_is_a_bare_integer_parameter_is_converted() {
    assert_eq!(general("sin(pi*x) = 0", None), ["x = 180*@n1/pi"]);
    assert_eq!(general("sin(180*x) = 0", None), ["x = @n1"]);
}

#[test]
fn a_parameter_of_an_angle_keeps_its_meaning_in_calculus() {
    assert_eq!(simplify("lim(sin(y*x)/x, x, 0)"), "pi*y/180");
    let derivative = simplify("diff(sin(y*x), x)");
    let step = 1e-3;
    let quotient =
        |text: &str| (value_at(text, X + step) - value_at(text, X - step)) / (2.0 * step);
    assert_close(
        value_at(&derivative, X),
        quotient("sin(y*x)"),
        1e-5,
        &derivative,
    );
    let integral = simplify("int(cos(y*x), x)");
    assert_close(
        quotient(&integral),
        value_at("cos(y*x)", X),
        1e-5,
        &integral,
    );
    let series = simplify("taylor(sin(y*x), x, 0, 3)");
    assert_close(
        value_at(&series, 0.1),
        value_at("sin(y*x)", 0.1),
        1e-5,
        &series,
    );
}

#[test]
fn a_solution_holds_the_other_angle() {
    assert_eq!(solve("sin(x + y) = 1/2"), ["x = 30 - y", "x = 150 - y"]);
}

#[test]
fn a_variable_with_a_declared_bound_keeps_its_degrees() {
    let settings = EvalSettings {
        assumptions: vec![Assumption::parse("a > 30").expect("a bound")],
        ..degree()
    };
    let response = run_in(
        simplify_op("sin(2*a)", TrigMode::Expand),
        settings,
        Env::default(),
    );
    assert_eq!(canonical_one(response), "sin(2*a)");
}

#[test]
fn signs_of_constants_are_read_in_degrees() {
    // Positive in degrees, negative in radians and after converting twice.
    assert_eq!(simplify("abs(sin(50) - cos(50))"), "sin(50) - cos(50)");
    assert_eq!(
        solve("e^x = abs(sin(50) - cos(50))"),
        ["x = ln(sin(50) - cos(50))"]
    );
}
