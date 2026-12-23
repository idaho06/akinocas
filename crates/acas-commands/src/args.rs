//! A command's arguments: their defaults come from the registry's
//! [`ArgSpec`]s — the single source of a command's form defaults — and the typed readers decode
//! those recorded values back into what the engine and building commands need.

use std::collections::BTreeMap;

use acas_expr::{Expr, Head, Name};
use acas_session::ArgValue;

use crate::defaults::preferred_variable;
use crate::spec::{ArgKind, CommandKind, CommandSpec};

/// The default value of every argument of `spec` on the target expression `expr`, keyed by the
/// argument's name: a choice as its default label, an `Int` as its default, a
/// `Var` as [`preferred_variable`] of `expr` (`x` when it has none), a `Vars` as the empty list
/// (all variables) — or, for a Build command (Solve), the preferred variable's name, or empty
/// when `expr` has none or is a system — and an `Expr` as its default,
/// left out when it is blank (an indefinite integral's bounds). A `Bindings` argument has no
/// default value: its fields are built when the form opens.
pub(crate) fn default_args(spec: &CommandSpec, expr: &Expr) -> BTreeMap<String, ArgValue> {
    let mut args = BTreeMap::new();
    for arg in &spec.args {
        let value = match &arg.kind {
            ArgKind::Choice { default, .. } => ArgValue::Text(default.clone()),
            ArgKind::Int { default, .. } => ArgValue::Int(*default),
            ArgKind::Var => ArgValue::Text(default_var(expr)),
            ArgKind::Vars => ArgValue::Text(default_vars(spec, expr)),
            ArgKind::Expr {
                default: Some(default),
            } => ArgValue::Expr(default.clone()),
            // Left out when blank: an `Expr` with no default (an indefinite integral's bounds),
            // and a `Bindings` argument — expanded by the form into one field per target
            // variable (or part), with no single default value.
            ArgKind::Expr { default: None } | ArgKind::Bindings => continue,
        };
        args.insert(arg.name.clone(), value);
    }
    args
}

/// The default of a `Var` field on `expr`: the preferred variable's name, or `x` when `expr`
/// has no free variable.
fn default_var(expr: &Expr) -> String {
    preferred_variable(expr)
        .unwrap_or_else(|| Name::new("x"))
        .as_str()
        .to_string()
}

/// The default of a `Vars` field on `expr`: empty (all variables) — except for a Build command
/// (Solve), where it is the preferred variable's name, or empty when `expr` has none or is a
/// system (see [`is_system`]).
fn default_vars(spec: &CommandSpec, expr: &Expr) -> String {
    if spec.kind == CommandKind::Build
        && !is_system(expr)
        && let Some(name) = preferred_variable(expr)
    {
        return name.as_str().to_string();
    }
    String::new()
}

/// Whether `expr` holds several equations: a vector of them, or an equation with a vector or
/// matrix side (see [`shape`]).
fn is_system(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Vector, _) => true,
        Expr::Node(Head::Eq, sides) => sides.iter().any(|side| shape(side) != Shape::Scalar),
        _ => false,
    }
}

/// What the arithmetic of an expression comes to, ordered so that a sum takes the largest of
/// its terms.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    Scalar,
    Vector,
    Matrix,
}

/// The [`Shape`] of `expr` as typed: a name or a function call counts as a scalar.
fn shape(expr: &Expr) -> Shape {
    let Expr::Node(head, children) = expr else {
        return Shape::Scalar;
    };
    match head {
        Head::Vector => Shape::Vector,
        Head::Matrix => Shape::Matrix,
        Head::Add => children.iter().map(shape).max().unwrap_or(Shape::Scalar),
        Head::Mul => children
            .iter()
            .map(shape)
            .fold(Shape::Scalar, product_shape),
        Head::Neg | Head::Div | Head::Pow | Head::Transpose => {
            children.first().map_or(Shape::Scalar, shape)
        }
        _ => Shape::Scalar,
    }
}

/// The [`Shape`] of a product: a vector against a vector is their dot product, and against a
/// matrix a vector.
fn product_shape(left: Shape, right: Shape) -> Shape {
    match (left, right) {
        (Shape::Scalar, other) | (other, Shape::Scalar) => other,
        (Shape::Vector, Shape::Vector) => Shape::Scalar,
        (Shape::Matrix, Shape::Matrix) => Shape::Matrix,
        _ => Shape::Vector,
    }
}

// ---------------------------------------------------------------- typed readers

/// The `Text` value of the argument `name`, if it has one.
pub(crate) fn text<'a>(args: &'a BTreeMap<String, ArgValue>, name: &str) -> Option<&'a str> {
    match args.get(name) {
        Some(ArgValue::Text(value)) => Some(value.as_str()),
        _ => None,
    }
}

/// The `Int` value of the argument `name`, if it has one.
pub(crate) fn int(args: &BTreeMap<String, ArgValue>, name: &str) -> Option<i64> {
    match args.get(name) {
        Some(ArgValue::Int(value)) => Some(*value),
        _ => None,
    }
}

/// The `Expr` value of the argument `name`, if it has one.
pub(crate) fn expr<'a>(args: &'a BTreeMap<String, ArgValue>, name: &str) -> Option<&'a Expr> {
    match args.get(name) {
        Some(ArgValue::Expr(value)) => Some(value),
        _ => None,
    }
}

/// The `Vars` argument `name` as a list of names: its `Text` value split on `,`, empty parts
/// skipped (an empty value means all variables).
pub(crate) fn vars(args: &BTreeMap<String, ArgValue>, name: &str) -> Vec<Name> {
    text(args, name).map_or_else(Vec::new, |value| {
        value
            .split(',')
            .filter(|part| !part.is_empty())
            .map(Name::new)
            .collect()
    })
}

/// The `Var` argument (named `var`): the variable's name, `x` when it is missing.
pub(crate) fn var(args: &BTreeMap<String, ArgValue>) -> Name {
    text(args, "var").map_or_else(|| Name::new("x"), Name::new)
}
