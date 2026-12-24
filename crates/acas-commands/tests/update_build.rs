//! `update()` for the building commands and re-evaluate.
//!
//! Rules:
//! - a **calculus** command builds the unevaluated node from the highlighted expression `f`,
//!   with the variable `v` = [`acas_commands::preferred_variable`] of `f` (`x` when `f` has
//!   none) and the form defaults: `diff(f, v, 1)`, `int(f, v)`, `lim(f, v, 0)` (both sides),
//!   `taylor(f, v, 0, 5)`, `sum(f, v, 1, n)`, `prod(f, v, 1, n)`. No engine job: Simplify
//!   evaluates it later (D20);
//! - a **matrix** command builds `det(f)`, `f^(-1)`, `transpose(f)`, `eigenvalues(f)`,
//!   `row_reduce(f)`, also without an engine job;
//! - the new entry has no input, provenance `Command { command, inputs: [source], selection:
//!   None, args, settings }` and is highlighted. Args: `var` as `Text`, `order`
//!   and `degree` as `Int`, `point`, `lower` and `upper` as `Expr`, `direction` as
//!   `Text("Both")`; blank bounds are not recorded; matrix commands record none;
//! - `entry.reevaluate` appends a new entry and never changes one:
//!   - a typed entry is parsed again from its input with the session's current parse context
//!     (new definitions apply) and appended as typed with the same input;
//!   - a command's entry runs the same command again on its source entry's current
//!     expression: an engine command starts a job, a building command appends at once;
//!   - if the source entry is gone, the message is `Reevaluate: the input entry is gone`.

use std::collections::BTreeMap;

use acas_commands::{Action, AppState, CommandId, Effect, JobId, Mode, Registry, update};
use acas_engine::{EngineOp, EngineOutput, EngineResponse};
use acas_expr::build::*;
use acas_expr::parser::parse;
use acas_expr::{Expr, Head, parse_canonical};
use acas_session::{ArgValue, Provenance, SessionSettings};

/// A state with `texts` authored as #1, #2, …, the last one highlighted.
fn with_entries(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr = parse(text, &state.session.parse_context()).expect("parses");
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

fn typed(state: &AppState, text: &str) -> Expr {
    parse(text, &state.session.parse_context()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// Runs the command `id`. A math command opens its form, which is submitted at
/// once with its defaults, as `X Enter` would: the effects are the submit's.
fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    let effects = update(state, &Registry::builtin(), Action::Run(CommandId::new(id)));
    if state.mode == Mode::Form && !id.starts_with("form.") {
        return update(
            state,
            &Registry::builtin(),
            Action::Run(CommandId::new("form.submit")),
        );
    }
    effects
}

fn done(state: &mut AppState, job: JobId, response: EngineResponse) -> Vec<Effect> {
    update(
        state,
        &Registry::builtin(),
        Action::EngineDone(job, response),
    )
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

fn text(s: &str) -> ArgValue {
    ArgValue::Text(s.to_string())
}

fn args(pairs: &[(&str, ArgValue)]) -> BTreeMap<String, ArgValue> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

/// Runs the building `command` on the one entry `entry`: no effects, one new highlighted
/// entry; returns that entry's expression and recorded args.
fn build(entry: &str, command: &str) -> (Expr, BTreeMap<String, ArgValue>) {
    let mut state = with_entries(&[entry]);
    let source = state.session.entries()[0].id;
    assert!(
        run(&mut state, command).is_empty(),
        "{command}: no engine job"
    );
    assert_eq!(state.session.entries().len(), 2, "{command}");
    let new = state.session.entries()[1].clone();
    assert_eq!(state.highlight, Some(new.id));
    assert_eq!(new.input, None);
    match &new.provenance {
        Provenance::Command {
            command: c,
            inputs,
            selection,
            args,
            settings,
        } => {
            assert_eq!(c, command);
            assert_eq!(inputs, &[source]);
            assert_eq!(selection, &None);
            assert_eq!(settings, &SessionSettings::default());
            (new.expr().expect("an expression").clone(), args.clone())
        }
        other => panic!("{other:?}"),
    }
}

// ---------------------------------------------------------------- calculus

#[test]
fn differentiate_builds_the_derivative_in_the_preferred_variable() {
    let (expr, recorded) = build("y^2*x^3", "calculus.diff");
    let f = typed(&AppState::new(), "y^2*x^3");
    assert_eq!(expr, node(Head::Diff, vec![f, sym("x"), int(1)]));
    assert_eq!(
        recorded,
        args(&[("order", ArgValue::Int(1)), ("var", text("x"))])
    );
}

#[test]
fn integrate_builds_an_indefinite_integral() {
    let (expr, recorded) = build("z*b^2", "calculus.integrate");
    let f = typed(&AppState::new(), "z*b^2");
    assert_eq!(expr, node(Head::Integral, vec![f, sym("z")]));
    assert_eq!(recorded, args(&[("var", text("z"))]));
}

#[test]
fn limit_builds_a_two_sided_limit_at_0() {
    let (expr, recorded) = build("sin(t)/t", "calculus.limit");
    let f = typed(&AppState::new(), "sin(t)/t");
    assert_eq!(expr, node(Head::Limit, vec![f, sym("t"), int(0)]));
    assert_eq!(
        recorded,
        args(&[
            ("direction", text("Both")),
            ("point", ArgValue::Expr(int(0))),
            ("var", text("t")),
        ])
    );
}

#[test]
fn taylor_builds_degree_5_at_0() {
    let (expr, recorded) = build("exp(q*w)", "calculus.taylor");
    let f = typed(&AppState::new(), "exp(q*w)");
    assert_eq!(expr, node(Head::Taylor, vec![f, sym("q"), int(0), int(5)]));
    assert_eq!(
        recorded,
        args(&[
            ("degree", ArgValue::Int(5)),
            ("point", ArgValue::Expr(int(0))),
            ("var", text("q")),
        ])
    );
}

#[test]
fn sum_and_product_run_from_1_to_n() {
    for (command, head) in [
        ("calculus.sum", Head::Sum),
        ("calculus.product", Head::Product),
    ] {
        let (expr, recorded) = build("z*k^2", command);
        let f = typed(&AppState::new(), "z*k^2");
        assert_eq!(
            expr,
            node(head, vec![f, sym("z"), int(1), sym("n")]),
            "{command}"
        );
        assert_eq!(
            recorded,
            args(&[
                ("lower", ArgValue::Expr(int(1))),
                ("upper", ArgValue::Expr(sym("n"))),
                ("var", text("z")),
            ]),
            "{command}"
        );
    }
}

#[test]
fn without_a_variable_calculus_uses_x() {
    let (expr, _) = build("2", "calculus.diff");
    assert_eq!(expr, node(Head::Diff, vec![int(2), sym("x"), int(1)]));
}

#[test]
fn a_built_entry_shows_its_command_and_source() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "calculus.diff");
    assert_eq!(status(&state), "Differentiate(#1)");
}

// ---------------------------------------------------------------- matrices

#[test]
fn matrix_commands_build_the_function_of_the_entry() {
    let m = "[[1, 2], [3, 4]]";
    for (command, built) in [
        ("matrix.det", format!("det({m})")),
        ("matrix.inverse", format!("{m}^(-1)")),
        ("matrix.transpose", format!("transpose({m})")),
        ("matrix.eigen", format!("eigenvalues({m})")),
        ("matrix.rref", format!("row_reduce({m})")),
        ("matrix.eigenvectors", format!("eigenvectors({m})")),
        ("matrix.rank", format!("rank({m})")),
        ("matrix.nullspace", format!("nullspace({m})")),
        ("matrix.adjugate", format!("adjugate({m})")),
    ] {
        let (expr, recorded) = build(m, command);
        assert_eq!(expr, typed(&AppState::new(), &built), "{command}");
        assert!(recorded.is_empty(), "{command}");
    }
}

// ---------------------------------------------------------------- re-evaluate

#[test]
fn reevaluate_parses_a_typed_entry_again_with_the_current_definitions() {
    // In character mode `f(x)` is `f*x` until `f` is defined.
    let mut state = with_entries(&["f(x)", "f(x) := x^2"]);
    run(&mut state, "nav.first");
    assert!(run(&mut state, "entry.reevaluate").is_empty());
    assert_eq!(state.session.entries().len(), 3);
    let new = &state.session.entries()[2];
    assert_eq!(new.expr(), Some(&typed(&state, "f(x)")));
    assert_ne!(new.expr(), state.session.entries()[0].expr());
    assert_eq!(new.input.as_deref(), Some("f(x)"));
    assert_eq!(new.provenance, Provenance::Authored);
    assert_eq!(state.highlight, Some(new.id));
}

#[test]
fn reevaluate_runs_an_engine_command_again_on_its_source() {
    let mut state = with_entries(&["x + x"]);
    let source = state.session.entries()[0].id;
    let first = match run(&mut state, "algebra.simplify").as_slice() {
        [Effect::RunEngine(job, _)] => *job,
        other => panic!("{other:?}"),
    };
    let two_x = parse_canonical("2*x").expect("parses");
    done(
        &mut state,
        first,
        Ok(EngineOutput {
            results: vec![two_x.clone()],
            note: None,
            warning: None,
        }),
    );
    let effects = run(&mut state, "entry.reevaluate");
    let (job, op) = match effects.as_slice() {
        [Effect::RunEngine(job, request)] => (*job, request.op.clone()),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        op.expr(),
        state
            .session
            .get(source)
            .and_then(|e| e.expr())
            .expect("source")
    );
    assert!(matches!(op, EngineOp::Simplify { .. }));
    done(
        &mut state,
        job,
        Ok(EngineOutput {
            results: vec![two_x],
            note: None,
            warning: None,
        }),
    );
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(status(&state), "Simplify(#1)");
}

#[test]
fn reevaluate_builds_a_building_command_again() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "calculus.diff");
    assert!(run(&mut state, "entry.reevaluate").is_empty());
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(
        state.session.entries()[2].expr(),
        state.session.entries()[1].expr()
    );
    assert_eq!(status(&state), "Differentiate(#1)");
}

#[test]
fn reevaluate_without_its_source_says_so() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "calculus.diff");
    run(&mut state, "nav.first");
    run(&mut state, "entry.delete");
    assert!(run(&mut state, "entry.reevaluate").is_empty());
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(status(&state), "Reevaluate: the input entry is gone");
}
