//! The symplex engine expands the request's definitions before every operation. Calls are
//! built explicitly: in the app, only the session's parse context knows that `f` is a defined
//! function; the default context reads `f(3)` as `f·3`.

mod common;
use common::*;

use acas_engine::{
    CancelToken, Engine, EngineError, EngineOp, EngineOutput, EngineResponse, Env, EnvDef,
    EvalOrder, SimplifyOptions, run_ordered,
};
use acas_expr::build::*;
use acas_expr::{Expr, parse_canonical};
use acas_symplex::SymplexEngine;

fn env(defs: &[(Expr, Expr)]) -> Env {
    Env {
        defs: defs
            .iter()
            .map(|(target, value)| EnvDef {
                target: target.clone(),
                value: value.clone(),
            })
            .collect(),
    }
}

fn simplify(defs: &[(Expr, Expr)], expr: Expr) -> EngineResponse {
    let mut req = request(
        EngineOp::Simplify {
            expr,
            options: SimplifyOptions::default(),
        },
        Default::default(),
    );
    req.env = env(defs);
    SymplexEngine::new().run(&req, &CancelToken::new())
}

fn one(expr: Expr) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![expr],
        note: None,
        warning: None,
    })
}

#[test]
fn defined_variables_are_expanded_before_simplifying() {
    let defs = [(sym("a"), typed("b + 1")), (sym("b"), int(2))];
    assert_eq!(simplify(&defs, typed("a*b")), one(int(6)));
}

#[test]
fn defined_functions_are_expanded_before_simplifying() {
    let f_x = call("f", vec![sym("x")]);
    let f_def = (f_x.clone(), typed("x^2"));
    assert_eq!(
        simplify(std::slice::from_ref(&f_def), call("f", vec![int(3)])),
        one(int(9))
    );
    let g_def = (call("g", vec![sym("x")]), add(vec![f_x, int(1)]));
    assert_eq!(
        simplify(&[f_def, g_def], call("g", vec![int(2)])),
        one(int(5))
    );
}

#[test]
fn a_relation_is_expanded_on_both_sides() {
    assert_eq!(
        simplify(&[(sym("a"), int(3))], typed("a + 1 = 2*a")),
        one(eq(int(4), int(6)))
    );
}

#[test]
fn a_recursive_definition_is_a_math_error() {
    assert_eq!(
        simplify(&[(sym("a"), typed("a + 1"))], sym("a")),
        Err(EngineError::Math("recursive definition of a".into()))
    );
}

#[test]
fn a_definition_is_not_a_command_target() {
    assert!(matches!(
        simplify(&[(sym("a"), int(2))], define(sym("a"), int(1))),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn without_definitions_nothing_changes() {
    assert_eq!(
        simplify(&[], typed("x + x")),
        one(mul(vec![int(2), sym("x")]))
    );
}

// The bound variable stays symbolic through definitions, and after the operation the
// definitions are expanded in the result again and it is simplified.

/// The canonical text of the one result: an exact fraction comes back as the engine's
/// rational, which prints as typed.
fn text(response: EngineResponse) -> String {
    match response {
        Ok(EngineOutput {
            results,
            note: None,
            warning: None,
        }) if results.len() == 1 => acas_expr::print_canonical(&results[0]),
        other => panic!("{other:?}"),
    }
}

fn integral(children: Vec<Expr>) -> Expr {
    node(acas_expr::Head::Integral, children)
}

#[test]
fn a_defined_value_inside_an_integral() {
    let defs = [(sym("x"), int(3)), (sym("a"), sym("x"))];
    assert_eq!(
        text(simplify(&defs, integral(vec![sym("a"), sym("x")]))),
        "9/2"
    );
    let f_def = (call("f", vec![sym("t")]), typed("t^2"));
    assert_eq!(
        text(simplify(
            &[f_def, (sym("x"), int(3))],
            integral(vec![call("f", vec![sym("x")]), sym("x")])
        )),
        "9"
    );
}

#[test]
fn a_defined_value_inside_a_derivative() {
    let defs = [(sym("x"), int(3)), (sym("a"), sym("x"))];
    assert_eq!(
        text(simplify(
            &defs,
            node(
                acas_expr::Head::Diff,
                vec![pow(sym("a"), int(2)), sym("x"), int(1)]
            )
        )),
        "6"
    );
}

#[test]
fn the_result_is_expanded_again() {
    let defs = [(sym("x"), int(3))];
    assert_eq!(
        text(simplify(&defs, integral(vec![sym("x"), sym("x")]))),
        "9/2"
    );
    let defs = [(sym("x"), int(3)), (sym("a"), sym("x"))];
    assert_eq!(
        text(simplify(
            &defs,
            integral(vec![sym("a"), sym("x"), int(0), int(1)])
        )),
        "1/2"
    );
}

#[test]
fn a_free_name_in_a_body_is_captured() {
    let f_def = (call("f", vec![sym("t")]), typed("t^2 + x"));
    assert_eq!(
        text(simplify(
            &[f_def, (sym("x"), int(3))],
            integral(vec![call("f", vec![int(2)]), sym("x")])
        )),
        "33/2"
    );
}

// A helper's variable that the session also defines.

/// The canonical text of Simplify on `expr` in `order`, under `x := 3` and two helpers.
fn with_x_defined(expr: &str, order: EvalOrder) -> String {
    let canon = |text: &str| parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let defs = [
        ("x", "3"),
        (
            "tangent(u, t, a)",
            "iterate(u, t, a, 1) + iterate(diff(u, t), t, a, 1)*(t - a)",
        ),
        (
            "newton_iter(u, t, t0, n)",
            "iterates(t - u/diff(u, t), t, t0, n)",
        ),
    ]
    .map(|(target, value)| (canon(target), canon(value)));
    let mut req = request(
        EngineOp::Simplify {
            expr: canon(expr),
            options: SimplifyOptions::default(),
        },
        Default::default(),
    );
    req.env = env(&defs);
    req.order = order;
    canonical_one(run_ordered(
        &mut SymplexEngine::new(),
        &req,
        &CancelToken::new(),
    ))
}

#[test]
fn a_defined_variable_does_not_break_a_helper_that_binds_it() {
    for order in [EvalOrder::Whole, EvalOrder::InnermostFirst] {
        for (input, expected) in [
            ("diff(x^2, x)", "6"),
            ("tangent(x^2, x, 1)", "5"),
            ("newton_iter(x^2 - 2, x, 1, 2)", "[1, 3/2, 17/12]"),
        ] {
            assert_eq!(with_x_defined(input, order), expected, "{input} {order:?}");
        }
    }
}

// A generator index that an argument also names.

/// The canonical text of Simplify on `expr` in `order`, under `defs`.
fn in_order(defs: &[(&str, &str)], expr: &str, order: EvalOrder) -> String {
    let canon = |text: &str| parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let defs: Vec<(Expr, Expr)> = defs.iter().map(|(t, v)| (canon(t), canon(v))).collect();
    let mut req = request(
        EngineOp::Simplify {
            expr: canon(expr),
            options: SimplifyOptions::default(),
        },
        Default::default(),
    );
    req.env = env(&defs);
    req.order = order;
    canonical_one(run_ordered(
        &mut SymplexEngine::new(),
        &req,
        &CancelToken::new(),
    ))
}

#[test]
fn an_argument_is_not_captured_by_a_generator_index() {
    for order in [EvalOrder::Whole, EvalOrder::InnermostFirst] {
        assert_eq!(
            in_order(&[("h(p)", "vector(r + p, r, 3)")], "h(r)", order),
            in_order(&[], "[r + 1, r + 2, r + 3]", order),
            "{order:?}"
        );
        // An integral captures its argument.
        assert_eq!(
            in_order(&[("sp(u, v)", "int(u*v, x, 0, 1)")], "sp(x, x)", order),
            "1/3",
            "{order:?}"
        );
    }
}

// Matrices whose rows are computed, and determinants inside a list generator.

#[test]
fn a_named_matrix_of_computed_rows_has_a_determinant() {
    for order in [EvalOrder::Whole, EvalOrder::InnermostFirst] {
        assert_eq!(
            in_order(
                &[("C", "transpose([[1, 0]*(1/sqrt(2)), [0, 1]])")],
                "det(C)",
                order
            ),
            in_order(&[], "sqrt(2)/2", order),
            "{order:?}"
        );
        assert_eq!(
            in_order(&[("M", "[[1, 0]*2, [0, 1]]")], "det(transpose(M))", order),
            "2",
            "{order:?}"
        );
    }
}

#[test]
fn a_determinant_inside_nested_generators_is_evaluated() {
    let defs = [
        ("A", "[[1, 2, 0], [0, 1, 3], [4, 0, 1]]"),
        (
            "submat(m, p, q)",
            "vector(vector(element(m, j + piecewise(1, j >= p, 0), \
             k + piecewise(1, k >= q, 0)), k, dimension(m) - 1), j, dimension(m) - 1)",
        ),
        ("cofac(m, p, q)", "(-1)^(p + q)*det(submat(m, p, q))"),
    ];
    for order in [EvalOrder::Whole, EvalOrder::InnermostFirst] {
        assert_eq!(
            in_order(&defs, "vector(vector(cofac(A, r, c), c, 3), r, 3)", order),
            in_order(&defs, "det(A)*transpose(A^(-1))", order),
            "{order:?}"
        );
    }
}

// A piecewise with list values: its conditions are decided, never simplified as values.

#[test]
fn a_piecewise_with_list_values_takes_the_value_of_the_condition_that_holds() {
    for order in [EvalOrder::Whole, EvalOrder::InnermostFirst] {
        for (input, expected) in [
            ("piecewise([1, 2], 1 = 2, [3, 4])", "[3, 4]"),
            ("piecewise([1, 2], 1 = 1, [3, 4])", "[1, 2]"),
            ("piecewise([1, 2], 2 < 1, [3, 4], 1 < 2, [5, 6])", "[3, 4]"),
            (
                "vector(piecewise([1, 2], r = 2, [3, 4]), r, 3)",
                "[[3, 4], [1, 2], [3, 4]]",
            ),
            // Nothing to select, or a condition that cannot be decided: the call stays.
            ("piecewise([1, 2], 1 = 2)", "piecewise([1, 2], 1 = 2)"),
            (
                "piecewise([1, 2], r = 2, [3, 4])",
                "piecewise([1, 2], r = 2, [3, 4])",
            ),
        ] {
            assert_eq!(
                in_order(&[], input, order),
                acas_expr::print_canonical(&parse_canonical(expected).expect("canonical")),
                "{input} {order:?}"
            );
        }
    }
}
