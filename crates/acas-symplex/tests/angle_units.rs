//! The angle-unit constants `deg` and `rad` through the engine: in radian mode `deg` is π/180 and
//! `rad` is 1, in degree mode `deg` is 1 and `rad` is 180/π, so an angle in either unit gives
//! the same result in both modes. Inputs are canonical text (`30*deg`), which holds the constants
//! as plain names. Degree-mode expectations are exact numbers: a symbolic trigonometric argument
//! keeps its π/180 factor in the result there.

mod common;
use common::canonical_one;

use acas_engine::{
    AngleUnit, CancelToken, Engine, EngineOp, EngineResponse, Env, EnvDef, EvalSettings,
    SimplifyOptions,
};
use acas_expr::{Expr, parse_canonical, print_canonical};
use acas_symplex::SymplexEngine;

fn canon(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn radian() -> EvalSettings {
    EvalSettings::default()
}

fn degree() -> EvalSettings {
    EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    }
}

fn run_op(op: EngineOp, settings: EvalSettings, env: Env) -> EngineResponse {
    let mut req = common::request(op, settings);
    req.env = env;
    SymplexEngine::new().run(&req, &CancelToken::new())
}

fn simplify_in(text: &str, settings: EvalSettings) -> String {
    canonical_one(run_op(
        EngineOp::Simplify {
            expr: canon(text),
            options: SimplifyOptions::default(),
        },
        settings,
        Env::default(),
    ))
}

fn approximate_in(text: &str, digits: u32, settings: EvalSettings) -> String {
    canonical_one(run_op(
        EngineOp::Approximate {
            expr: canon(text),
            digits,
        },
        settings,
        Env::default(),
    ))
}

fn check_in(text: &str, settings: EvalSettings) -> String {
    canonical_one(run_op(
        EngineOp::Check(canon(text)),
        settings,
        Env::default(),
    ))
}

#[test]
fn radian_mode_converts_degrees_and_keeps_radians() {
    for (input, expected) in [
        ("deg", "pi/180"),
        ("30*deg", "pi/6"),
        ("sin(30*deg)", "1/2"),
        ("cos(180*deg)", "-1"),
        ("sin(x*deg)", "sin(pi*x/180)"),
        ("rad", "1"),
        ("3*rad", "3"),
    ] {
        assert_eq!(simplify_in(input, radian()), expected, "{input}");
    }
}

#[test]
fn degree_mode_keeps_degrees_and_converts_radians() {
    for (input, expected) in [
        ("deg", "1"),
        ("30*deg", "30"),
        ("sin(30*deg)", "1/2"),
        ("sin(30)", "1/2"),
        ("cos(180*deg)", "-1"),
        ("rad", "180/pi"),
        ("sin(pi/6*rad)", "1/2"),
        ("cos(pi*rad)", "-1"),
    ] {
        assert_eq!(simplify_in(input, degree()), expected, "{input}");
    }
}

#[test]
fn approximate_gives_the_value_in_the_session_unit() {
    assert_eq!(approximate_in("30*deg", 10, radian()), "0.5235987756");
    assert_eq!(approximate_in("30*deg", 10, degree()), "30");
    assert_eq!(approximate_in("rad", 10, degree()), "57.29577951");
    assert_eq!(approximate_in("rad", 10, radian()), "1");
}

#[test]
fn check_compares_angles_across_units() {
    assert_eq!(check_in("30*deg = pi/6", radian()), "true");
    assert_eq!(check_in("pi/6*rad = 30*deg", degree()), "true");
    assert_eq!(check_in("30*deg = pi/5", radian()), "false");
}

#[test]
fn solve_expand_factor_and_a_derivative_resolve_the_units() {
    let solved = canonical_one(run_op(
        EngineOp::Solve {
            expr: canon("x = 30*deg"),
            vars: vec![],
        },
        radian(),
        Env::default(),
    ));
    assert_eq!(solved, "x = pi/6");
    let solved = canonical_one(run_op(
        EngineOp::Solve {
            expr: canon("x = 30*deg"),
            vars: vec![],
        },
        degree(),
        Env::default(),
    ));
    assert_eq!(solved, "x = 30");

    let expanded = canonical_one(run_op(
        EngineOp::Expand {
            expr: canon("(x + 30*deg)^2"),
            vars: vec![],
        },
        radian(),
        Env::default(),
    ));
    assert!(
        expanded.contains("pi") && !expanded.contains("deg"),
        "{expanded}"
    );

    let factored = canonical_one(run_op(
        EngineOp::Factor {
            expr: canon("x^2*deg + 2*x*deg + deg"),
            amount: Default::default(),
            vars: vec![],
        },
        radian(),
        Env::default(),
    ));
    assert!(!factored.contains("deg"), "{factored}");

    assert_eq!(simplify_in("diff(x*deg, x)", radian()), "pi/180");
    assert_eq!(simplify_in("diff(x*deg, x)", degree()), "1");
}

#[test]
fn a_defined_angle_keeps_its_meaning_in_both_modes() {
    let env = Env {
        defs: vec![EnvDef {
            target: canon("a"),
            value: canon("30*deg"),
        }],
    };
    for (settings, expected) in [(radian(), "pi/6"), (degree(), "30")] {
        let got = canonical_one(run_op(
            EngineOp::Simplify {
                expr: canon("a"),
                options: SimplifyOptions::default(),
            },
            settings,
            env.clone(),
        ));
        assert_eq!(got, expected);
    }
}

#[test]
fn a_generator_resolves_units_in_its_body_and_its_bounds() {
    let table = simplify_in("vector(sin(n*30*deg), n, 0, 6)", radian());
    assert!(!table.contains("deg"), "{table}");
    assert!(table.starts_with("[0, 1/2, sqrt(3)/2, 1,"), "{table}");
    // In degree mode `deg` is 1, so the bound `3*deg` is the exact number 3.
    assert_eq!(
        simplify_in("vector(n, n, 0, 3*deg)", degree()),
        "[0, 1, 2, 3]"
    );
}

#[test]
fn results_never_contain_the_units() {
    for text in ["30*deg + 2*rad", "x*deg + y*rad", "(x + 1)*deg"] {
        for settings in [radian(), degree()] {
            let got = simplify_in(text, settings);
            assert!(
                !got.contains("deg") && !got.contains("rad"),
                "{text}: {got}"
            );
        }
    }
}

#[test]
fn the_unit_free_cases_are_unchanged() {
    assert_eq!(simplify_in("sin(pi/6)", radian()), "1/2");
    assert_eq!(simplify_in("sin(30)", degree()), "1/2");
    assert_eq!(print_canonical(&canon("30*deg")), "30*deg");
}

#[test]
fn a_half_turn_shift_reduces_in_degree_mode_too() {
    let reduced = simplify_in("sin(x+180)", degree());
    assert!(reduced.starts_with("-sin("), "{reduced}");
    assert!(!reduced.contains("+ pi"), "{reduced}");
}
