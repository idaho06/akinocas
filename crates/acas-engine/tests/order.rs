//! `run_ordered`: the innermost-first walk sends one request per node that is not a leaf, in
//! post-order, and keeps the last good tree when a node fails.

mod common;

use acas_engine::{
    AngleUnit, CancelToken, EngineError, EngineOp, EngineOutput, EngineRequest, Env, EnvDef,
    EvalOrder, FactorAmount, FakeEngine, SimplifyOptions, run_ordered,
};
use acas_expr::build::*;
use acas_expr::{Expr, Head, Name};
use common::out;

fn request(op: EngineOp, order: EvalOrder) -> EngineRequest {
    EngineRequest {
        op,
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 10_000,
        order,
    }
}

fn simplify(expr: Expr) -> EngineOp {
    EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    }
}

fn expand(expr: Expr, vars: &[&str]) -> EngineOp {
    EngineOp::Expand {
        expr,
        vars: vars.iter().map(|v| Name::new(*v)).collect(),
    }
}

fn run(engine: &mut FakeEngine, req: &EngineRequest) -> Result<EngineOutput, EngineError> {
    run_ordered(engine, req, &CancelToken::new())
}

/// `(1 + 1) * (2 + 3)`.
fn product_of_sums() -> Expr {
    mul(vec![add(vec![int(1), int(1)]), add(vec![int(2), int(3)])])
}

fn sent(engine: &FakeEngine) -> Vec<Expr> {
    engine
        .requests()
        .iter()
        .map(|req| req.op.expr().clone())
        .collect()
}

#[test]
fn whole_sends_the_request_once_and_unchanged() {
    let req = request(simplify(product_of_sums()), EvalOrder::Whole);
    let mut engine = FakeEngine::with_responses([Ok(out(vec![int(10)]))]);
    let result = run(&mut engine, &req).expect("runs");
    assert_eq!(result.results, vec![int(10)]);
    assert_eq!(engine.requests(), [req]);
}

#[test]
fn operations_that_do_not_compose_are_sent_once_in_either_order() {
    let e = product_of_sums();
    let ops = [
        EngineOp::Factor {
            expr: e.clone(),
            amount: FactorAmount::Rational,
            vars: vec![],
        },
        EngineOp::Approximate {
            expr: e.clone(),
            digits: 6,
        },
        EngineOp::Solve {
            expr: e.clone(),
            vars: vec![],
        },
        EngineOp::Check(e.clone()),
    ];
    for op in ops {
        let req = request(op, EvalOrder::InnermostFirst);
        let mut engine = FakeEngine::with_responses([Ok(out(vec![int(10)]))]);
        run(&mut engine, &req).expect("runs");
        assert_eq!(engine.requests(), [req]);
    }
}

#[test]
fn innermost_first_sends_the_nodes_in_post_order_and_returns_the_roots_answer() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([
        Ok(out(vec![int(2)])),
        Ok(out(vec![int(5)])),
        Ok(EngineOutput {
            results: vec![int(10)],
            note: Some("root note".into()),
            warning: None,
        }),
    ]);
    let result = run(&mut engine, &req).expect("runs");
    assert_eq!(
        sent(&engine),
        vec![
            add(vec![int(1), int(1)]),
            add(vec![int(2), int(3)]),
            mul(vec![int(2), int(5)]),
        ]
    );
    assert_eq!(result.results, vec![int(10)]);
    assert_eq!(result.note.as_deref(), Some("root note"));
}

#[test]
fn degree_mode_sends_the_request_once_because_every_request_converts_angles() {
    // Each request turns a trig argument `a` into `a*pi/180`, so a parent that received a child's
    // converted result would convert it again.
    let mut req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    req.settings.angle_unit = AngleUnit::Degree;
    let mut engine = FakeEngine::with_responses([Ok(out(vec![int(10)]))]);
    let result = run(&mut engine, &req).expect("runs");
    assert_eq!(result.results, vec![int(10)]);
    assert_eq!(sent(&engine), vec![product_of_sums()]);
}

/// `diff(x^2, x)`.
fn diff_of_square() -> Expr {
    node(Head::Diff, vec![pow(sym("x"), int(2)), sym("x")])
}

#[test]
fn a_binder_is_sent_whole_and_its_body_is_never_sent_alone() {
    // A binder body sent as a standalone request carries the env but no enclosing binder, so a
    // definition of the bound variable would expand inside what should be the binder's body.
    let req = request(
        simplify(mul(vec![int(2), diff_of_square()])),
        EvalOrder::InnermostFirst,
    );
    let mut engine = FakeEngine::with_responses([Ok(out(vec![int(7)])), Ok(out(vec![int(14)]))]);
    let result = run(&mut engine, &req).expect("runs");
    assert_eq!(result.results, vec![int(14)]);
    assert_eq!(
        sent(&engine),
        vec![diff_of_square(), mul(vec![int(2), int(7)])]
    );
}

#[test]
fn the_parts_around_a_binder_still_reduce_first() {
    let req = request(
        simplify(mul(vec![add(vec![int(1), int(1)]), diff_of_square()])),
        EvalOrder::InnermostFirst,
    );
    let mut engine = FakeEngine::with_responses([
        Ok(out(vec![int(2)])),
        Ok(out(vec![int(7)])),
        Ok(out(vec![int(14)])),
    ]);
    run(&mut engine, &req).expect("runs");
    assert_eq!(
        sent(&engine),
        vec![
            add(vec![int(1), int(1)]),
            diff_of_square(),
            mul(vec![int(2), int(7)]),
        ]
    );
}

#[test]
fn a_binders_outside_children_reduce_and_its_body_does_not() {
    // `integral(x, x, 1 + 1, 2 + 3)`: the bounds are outside the binding, the body is not.
    let integral =
        |lower: Expr, upper: Expr| node(Head::Integral, vec![sym("x"), sym("x"), lower, upper]);
    let req = request(
        simplify(integral(
            add(vec![int(1), int(1)]),
            add(vec![int(2), int(3)]),
        )),
        EvalOrder::InnermostFirst,
    );
    let mut engine = FakeEngine::with_responses([
        Ok(out(vec![int(2)])),
        Ok(out(vec![int(5)])),
        Ok(out(vec![int(9)])),
    ]);
    let result = run(&mut engine, &req).expect("runs");
    assert_eq!(result.results, vec![int(9)]);
    assert_eq!(
        sent(&engine),
        vec![
            add(vec![int(1), int(1)]),
            add(vec![int(2), int(3)]),
            integral(int(2), int(5)),
        ]
    );
}

#[test]
fn a_binder_inside_a_binder_body_is_not_sent_on_its_own() {
    // `sum(diff(x^2, x), k, 1, 3)`: only the outer binder is sent.
    let sum = node(Head::Sum, vec![diff_of_square(), sym("k"), int(1), int(3)]);
    let req = request(simplify(sum.clone()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([Ok(out(vec![int(6)]))]);
    run(&mut engine, &req).expect("runs");
    assert_eq!(sent(&engine), vec![sum]);
}

#[test]
fn a_solve_with_a_vector_of_unknowns_is_sent_whole() {
    // The equation is the body and the vector holds the bound unknowns: neither goes alone.
    let solve = func(
        "solve",
        vec![
            eq(add(vec![sym("x"), sym("y")]), int(5)),
            vector(vec![sym("x"), sym("y")]),
        ],
    );
    let req = request(simplify(solve.clone()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([Ok(out(vec![int(6)]))]);
    run(&mut engine, &req).expect("runs");
    assert_eq!(sent(&engine), vec![solve]);
}

#[test]
fn innermost_first_keeps_sub_response_warnings_in_the_final_output() {
    // A sub-request that answers with a warning (for example a definite integral taken as
    // F(b) - F(a) with no singularity check) must not lose that warning when its result is
    // substituted into the tree.
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([
        Ok(EngineOutput {
            results: vec![int(2)],
            note: None,
            warning: Some("singularity not checked".into()),
        }),
        Ok(out(vec![int(5)])),
        Ok(out(vec![int(10)])),
    ]);
    let result = run(&mut engine, &req).expect("runs");
    assert_eq!(result.results, vec![int(10)]);
    assert_eq!(result.warning.as_deref(), Some("singularity not checked"));
}

#[test]
fn innermost_first_combines_the_roots_warning_with_sub_response_warnings() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([
        Ok(EngineOutput {
            results: vec![int(2)],
            note: None,
            warning: Some("sub warning".into()),
        }),
        Ok(out(vec![int(5)])),
        Ok(EngineOutput {
            results: vec![int(10)],
            note: None,
            warning: Some("root warning".into()),
        }),
    ]);
    let result = run(&mut engine, &req).expect("runs");
    assert_eq!(result.warning.as_deref(), Some("sub warning; root warning"));
}

#[test]
fn a_leaf_root_is_sent_once() {
    let req = request(simplify(sym("x")), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([Ok(out(vec![sym("x")]))]);
    run(&mut engine, &req).expect("runs");
    assert_eq!(engine.requests(), [req]);
}

#[test]
fn a_definition_at_the_root_is_sent_whole() {
    let definition = define(sym("x"), add(vec![int(1), int(1)]));
    let req = request(simplify(definition), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([Err(EngineError::Unsupported("define".into()))]);
    let result = run(&mut engine, &req);
    assert_eq!(result, Err(EngineError::Unsupported("define".into())));
    assert_eq!(engine.requests(), [req]);
}

#[test]
fn a_timeout_at_the_root_keeps_the_children_results_with_a_note() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([
        Ok(out(vec![int(2)])),
        Ok(out(vec![int(5)])),
        Err(EngineError::Timeout),
    ]);
    let result = run(&mut engine, &req).expect("a partial result");
    assert_eq!(result.results, vec![mul(vec![int(2), int(5)])]);
    assert_eq!(
        result.note.as_deref(),
        Some("time limit reached; partial result")
    );
}

#[test]
fn a_timeout_before_any_progress_is_the_error() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([Err(EngineError::Timeout)]);
    assert_eq!(run(&mut engine, &req), Err(EngineError::Timeout));
}

#[test]
fn a_node_that_changes_nothing_is_no_progress() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([
        Ok(out(vec![add(vec![int(1), int(1)])])),
        Err(EngineError::Timeout),
    ]);
    assert_eq!(run(&mut engine, &req), Err(EngineError::Timeout));
}

#[test]
fn another_error_after_progress_names_itself_in_the_note() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine =
        FakeEngine::with_responses([Ok(out(vec![int(2)])), Err(EngineError::Math("boom".into()))]);
    let result = run(&mut engine, &req).expect("a partial result");
    assert_eq!(
        result.results,
        vec![mul(vec![int(2), add(vec![int(2), int(3)])])]
    );
    assert_eq!(
        result.note.as_deref(),
        Some("math error: boom; partial result")
    );
}

#[test]
fn cancelled_is_an_error_even_after_progress() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine =
        FakeEngine::with_responses([Ok(out(vec![int(2)])), Err(EngineError::Cancelled)]);
    assert_eq!(run(&mut engine, &req), Err(EngineError::Cancelled));
}

#[test]
fn a_node_that_gives_no_single_result_stops_the_walk() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([Ok(out(vec![int(2), int(3)]))]);
    assert!(matches!(
        run(&mut engine, &req),
        Err(EngineError::Internal(_))
    ));
}

#[test]
fn every_node_gets_at_most_the_time_that_is_left() {
    let req = request(simplify(product_of_sums()), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses([
        Ok(out(vec![int(2)])),
        Ok(out(vec![int(5)])),
        Ok(out(vec![int(10)])),
    ]);
    run(&mut engine, &req).expect("runs");
    let limits: Vec<u64> = engine.requests().iter().map(|r| r.time_limit_ms).collect();
    assert_eq!(limits.len(), 3);
    assert!(limits.iter().all(|&ms| ms <= 10_000), "{limits:?}");
    assert!(limits.windows(2).all(|w| w[0] >= w[1]), "{limits:?}");
}

/// `(x + 1)^2 / (x + 2)`: one free variable.
fn one_variable() -> Expr {
    div(
        pow(add(vec![sym("x"), int(1)]), int(2)),
        add(vec![sym("x"), int(2)]),
    )
}

fn echo(count: usize) -> Vec<Result<EngineOutput, EngineError>> {
    (0..count).map(|_| Ok(out(vec![sym("r")]))).collect()
}

#[test]
fn expand_names_the_roots_only_variable_in_every_node_request() {
    let req = request(expand(one_variable(), &[]), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses(echo(10));
    run(&mut engine, &req).expect("runs");
    assert_eq!(engine.requests().len(), 4);
    for sent in engine.requests() {
        assert_eq!(sent.op, expand(sent.op.expr().clone(), &["x"]));
    }
}

#[test]
fn expand_leaves_the_variables_alone_with_two_free_variables_or_a_given_list() {
    let two = add(vec![div(int(1), add(vec![sym("x"), int(1)])), sym("y")]);
    let req = request(expand(two, &[]), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses(echo(10));
    run(&mut engine, &req).expect("runs");
    for sent in engine.requests() {
        assert_eq!(sent.op, expand(sent.op.expr().clone(), &[]));
    }

    let req = request(expand(one_variable(), &["y"]), EvalOrder::InnermostFirst);
    let mut engine = FakeEngine::with_responses(echo(10));
    run(&mut engine, &req).expect("runs");
    for sent in engine.requests() {
        assert_eq!(sent.op, expand(sent.op.expr().clone(), &["y"]));
    }
}

// ---------------------------------------------------------------- variables that a helper binds

fn canon(text: &str) -> Expr {
    acas_expr::parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// The requests an innermost-first Simplify of `expr` sends under `x := 3`, `u := x^2` and the
/// helper `tangent`, every one answered with `0`.
fn sent_with_a_helper(expr: &str) -> Vec<Expr> {
    let mut req = request(simplify(canon(expr)), EvalOrder::InnermostFirst);
    req.env = Env {
        defs: [
            ("x", "3"),
            ("u", "x^2"),
            (
                "tangent(y, t, a)",
                "iterate(y, t, a, 1) + iterate(diff(y, t), t, a, 1)*(t - a)",
            ),
        ]
        .map(|(target, value)| EnvDef {
            target: canon(target),
            value: canon(value),
        })
        .into(),
    };
    let mut engine = FakeEngine::with_responses(vec![Ok(out(vec![int(0)])); 4]);
    run(&mut engine, &req).expect("runs");
    sent(&engine)
}

#[test]
fn an_argument_that_holds_a_bound_name_is_not_sent_alone() {
    // Sent alone, `x^2` would expand to `9` before the helper binds `x`.
    let whole = "tangent(x^2, x, 1)";
    assert_eq!(sent_with_a_helper(whole), [canon(whole)]);
    // The same through a value that holds the name.
    let through = "tangent(2*u, x, 1)";
    assert_eq!(sent_with_a_helper(through), [canon(through)]);
}

#[test]
fn the_other_arguments_still_reduce_first() {
    assert_eq!(
        sent_with_a_helper("tangent(x^2, x, 1 + 1)"),
        [canon("1 + 1"), canon("tangent(x^2, x, 0)")]
    );
}
