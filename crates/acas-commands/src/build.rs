//! The building commands (the Calculus and Matrix menus; ADR 0026 §8): they build the
//! unevaluated node from the highlighted expression and append it at once — no engine job,
//! the engine evaluates it later when a Simplify runs on it (D20).

use std::collections::BTreeMap;

use acas_expr::build::{func, int, neg, node, pow, sym};
use acas_expr::{Expr, Head, Name};
use acas_session::{ArgValue, Provenance};

use crate::defaults::preferred_variable;
use crate::effect::Effect;
use crate::state::AppState;

/// Whether `id` is one of the building commands (the Calculus and Matrix menus).
pub(crate) fn is_building_command(id: &str) -> bool {
    matches!(
        id,
        "calculus.diff"
            | "calculus.integrate"
            | "calculus.limit"
            | "calculus.taylor"
            | "calculus.sum"
            | "calculus.product"
            | "matrix.det"
            | "matrix.inverse"
            | "matrix.transpose"
            | "matrix.eigen"
            | "matrix.rref"
    )
}

/// Runs the building command `id` on the highlighted expression `expr`: appends the built node
/// at once as a new entry — no input, provenance `Command { command: id, inputs: [the
/// highlighted entry], selection: None, args, settings }` — highlights it and returns no
/// effects. `None` from [`build_expr`] (a non-building `id`) changes nothing.
pub(crate) fn run_building(state: &mut AppState, id: &str, expr: &Expr) -> Vec<Effect> {
    let Some(source) = state.highlight else {
        return Vec::new();
    };
    let Some((built, args)) = build_expr(id, expr) else {
        return Vec::new();
    };
    let new = state.session.append(
        built,
        None,
        Provenance::Command {
            command: id.to_string(),
            inputs: vec![source],
            selection: None,
            args,
            settings: state.session.settings().clone(),
        },
    );
    state.highlight = Some(new);
    Vec::new()
}

/// The expression the building command `id` builds from `f`, with the arguments it records
/// (ADR 0026 §9); `None` when `id` is not a building command.
fn build_expr(id: &str, f: &Expr) -> Option<(Expr, BTreeMap<String, ArgValue>)> {
    let built = match id {
        "calculus.diff" => diff(f),
        "calculus.integrate" => integrate(f),
        "calculus.limit" => limit(f),
        "calculus.taylor" => taylor(f),
        "calculus.sum" => bounds(Head::Sum, f),
        "calculus.product" => bounds(Head::Product, f),
        "matrix.det" => (func("det", vec![f.clone()]), BTreeMap::new()),
        "matrix.inverse" => (pow(f.clone(), neg(int(1))), BTreeMap::new()),
        "matrix.transpose" => (func("transpose", vec![f.clone()]), BTreeMap::new()),
        "matrix.eigen" => (func("eigenvalues", vec![f.clone()]), BTreeMap::new()),
        "matrix.rref" => (func("row_reduce", vec![f.clone()]), BTreeMap::new()),
        _ => return None,
    };
    Some(built)
}

/// `diff(f, v, 1)`: the derivative of `f` in its preferred variable, of order 1.
fn diff(f: &Expr) -> (Expr, BTreeMap<String, ArgValue>) {
    let v = variable(f);
    let built = node(Head::Diff, vec![f.clone(), sym(v.as_str()), int(1)]);
    let args = args_map(&[("var", var_arg(&v)), ("order", ArgValue::Int(1))]);
    (built, args)
}

/// `int(f, v)`: the indefinite integral of `f` in its preferred variable; the blank bounds are
/// not recorded.
fn integrate(f: &Expr) -> (Expr, BTreeMap<String, ArgValue>) {
    let v = variable(f);
    let built = node(Head::Integral, vec![f.clone(), sym(v.as_str())]);
    let args = args_map(&[("var", var_arg(&v))]);
    (built, args)
}

/// `lim(f, v, 0)`: the two-sided limit of `f` in its preferred variable at 0.
fn limit(f: &Expr) -> (Expr, BTreeMap<String, ArgValue>) {
    let v = variable(f);
    let built = node(Head::Limit, vec![f.clone(), sym(v.as_str()), int(0)]);
    let args = args_map(&[
        ("var", var_arg(&v)),
        ("point", ArgValue::Expr(int(0))),
        ("direction", ArgValue::Text("Both".to_string())),
    ]);
    (built, args)
}

/// `taylor(f, v, 0, 5)`: the Taylor polynomial of `f` in its preferred variable at 0, degree 5.
fn taylor(f: &Expr) -> (Expr, BTreeMap<String, ArgValue>) {
    let v = variable(f);
    let built = node(
        Head::Taylor,
        vec![f.clone(), sym(v.as_str()), int(0), int(5)],
    );
    let args = args_map(&[
        ("var", var_arg(&v)),
        ("point", ArgValue::Expr(int(0))),
        ("degree", ArgValue::Int(5)),
    ]);
    (built, args)
}

/// `head(f, v, 1, n)`: the sum or product of `f` in its preferred variable from 1 to `n`.
fn bounds(head: Head, f: &Expr) -> (Expr, BTreeMap<String, ArgValue>) {
    let v = variable(f);
    let built = node(head, vec![f.clone(), sym(v.as_str()), int(1), sym("n")]);
    let args = args_map(&[
        ("var", var_arg(&v)),
        ("lower", ArgValue::Expr(int(1))),
        ("upper", ArgValue::Expr(sym("n"))),
    ]);
    (built, args)
}

/// The variable a calculus command works in: the preferred variable of `f` (derive-reference
/// §2c check 14), or `x` when `f` has none.
fn variable(f: &Expr) -> Name {
    preferred_variable(f).unwrap_or_else(|| Name::new("x"))
}

/// The `var` argument: the variable's name as text (ADR 0026 §9).
fn var_arg(v: &Name) -> ArgValue {
    ArgValue::Text(v.as_str().to_string())
}

/// A recorded-arguments map from `pairs`.
fn args_map(pairs: &[(&str, ArgValue)]) -> BTreeMap<String, ArgValue> {
    pairs
        .iter()
        .cloned()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}
