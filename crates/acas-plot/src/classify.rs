//! What can be plotted, and how.

use std::collections::BTreeSet;

use acas_expr::build::{add, neg};
use acas_expr::names::is_integer_parameter;
use acas_expr::relation::is_relation_or_chain;
use acas_expr::{Expr, Head, Name, build, free_variables, names};

use crate::PlotError;

/// The kind of curve an expression plots as, with the expressions to evaluate and their
/// variables.
#[derive(Debug, Clone, PartialEq)]
pub enum CurveKind {
    /// `y = f(var)`, with `var` on the horizontal axis.
    Explicit {
        /// The function of `var`.
        f: Expr,
        /// The horizontal variable.
        var: Name,
    },
    /// `(x(param), y(param))`.
    Parametric {
        /// The horizontal coordinate.
        x: Expr,
        /// The vertical coordinate.
        y: Expr,
        /// The parameter.
        param: Name,
    },
    /// `f(x, y) = 0`.
    Implicit {
        /// The function whose zero set is the curve.
        f: Expr,
        /// The horizontal variable.
        x: Name,
        /// The vertical variable.
        y: Name,
        /// The relations on `x` and `y` that all hold where the curve is drawn; empty when the
        /// curve is unrestricted.
        domain: Vec<Expr>,
    },
    /// Constant pairs drawn as dots.
    Points {
        /// The `(x, y)` pairs, each with no free variables.
        pairs: Vec<[Expr; 2]>,
    },
}

/// `kind` restricted to `domain`: the curve is drawn only where every relation holds. An
/// explicit or parametric curve has each of its functions wrapped in nested
/// `piecewise(f, relation)` calls, one per relation, without an else — the evaluator gives NaN,
/// a gap, where no case holds, and the samplers find a gap's edge by bisection. An implicit
/// curve keeps `f` whole and stores the relations in its `domain` field, its traced polylines
/// clipped at the domain's edge: marching squares drops every cell with a NaN corner, so a
/// wrapped `f` would cut a hole around a curve that only touches the edge. A relation of an
/// explicit curve on another name than its variable bounds its height (`y = x^3` with `y >= 0`),
/// so it applies to `f`. An empty domain and a point set are returned unchanged.
pub fn restrict(kind: CurveKind, domain: &[Expr]) -> CurveKind {
    if domain.is_empty() {
        return kind;
    }
    match kind {
        CurveKind::Explicit { f, var } => {
            let on_var = domain
                .iter()
                .map(|relation| match relation {
                    Expr::Node(head, sides) => match sides.as_slice() {
                        [Expr::Sym(name), bound] if *name != var => {
                            build::node(head.clone(), vec![f.clone(), bound.clone()])
                        }
                        _ => relation.clone(),
                    },
                    _ => relation.clone(),
                })
                .collect::<Vec<_>>();
            CurveKind::Explicit {
                f: wrap_domain(f, &on_var),
                var,
            }
        }
        CurveKind::Parametric { x, y, param } => CurveKind::Parametric {
            x: wrap_domain(x, domain),
            y: wrap_domain(y, domain),
            param,
        },
        CurveKind::Implicit { f, x, y, .. } => CurveKind::Implicit {
            f,
            x,
            y,
            domain: domain.to_vec(),
        },
        points @ CurveKind::Points { .. } => points,
    }
}

/// `f` wrapped in nested `piecewise(f, relation)` calls, one per relation of `domain`, without
/// an else: the evaluator gives NaN, a gap, where no case holds.
pub(crate) fn wrap_domain(f: Expr, domain: &[Expr]) -> Expr {
    domain.iter().fold(f, |f, relation| {
        build::func(names::PIECEWISE_FUNCTION, vec![f, relation.clone()])
    })
}

/// How `expr` plots, or why it cannot be plotted.
pub fn classify(expr: &Expr) -> Result<CurveKind, PlotError> {
    // A curve would draw an integer parameter as a continuous variable.
    let vars = free_variables(expr);
    if vars.iter().any(|name| is_integer_parameter(name.as_str())) {
        return Err(PlotError::unsupported("an integer parameter"));
    }
    if let Expr::Node(head, children) = expr {
        match head {
            Head::Define => return Err(PlotError::unsupported("a definition")),
            Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Chain(_) => {
                return Err(PlotError::unsupported("an inequality"));
            }
            Head::Matrix => return classify_matrix(children),
            Head::Vector => return classify_vector(children),
            _ => {}
        }
    }
    if vars.len() > 2 {
        return Err(PlotError::unsupported("three or more variables"));
    }
    if let Expr::Node(Head::Eq, sides) = expr
        && let [u, v] = sides.as_slice()
    {
        return classify_equation(u, v, &vars);
    }
    match vars.len() {
        0 | 1 => Ok(CurveKind::Explicit {
            f: expr.clone(),
            var: first_variable(&vars),
        }),
        _ => Err(PlotError::unsupported("a surface")),
    }
}

/// The first variable of `vars` in name order, or `x` when there is none.
fn first_variable(vars: &BTreeSet<Name>) -> Name {
    vars.iter()
        .next()
        .cloned()
        .unwrap_or_else(|| Name::new("x"))
}

/// A vector: a list of constant pairs is a point set, a 2-vector in one variable is parametric,
/// a constant 2-vector a single point, anything else a vector.
fn classify_vector(children: &[Expr]) -> Result<CurveKind, PlotError> {
    if let Some(points) = point_set(children) {
        return Ok(points);
    }
    if children.len() != 2 || !children.iter().all(is_coordinate) {
        return Err(PlotError::unsupported("a vector"));
    }
    let vars: BTreeSet<Name> = children.iter().flat_map(free_variables).collect();
    match vars.len() {
        0 => Ok(CurveKind::Points {
            pairs: vec![[children[0].clone(), children[1].clone()]],
        }),
        1 => Ok(CurveKind::Parametric {
            x: children[0].clone(),
            y: children[1].clone(),
            param: first_variable(&vars),
        }),
        _ => Err(PlotError::unsupported("a vector")),
    }
}

/// A matrix: a matrix of constant pairs is a point set, anything else a matrix.
fn classify_matrix(rows: &[Expr]) -> Result<CurveKind, PlotError> {
    point_set(rows).ok_or_else(|| PlotError::unsupported("a matrix"))
}

/// Whether `expr` can be one coordinate of a point: not a list and not a relation.
fn is_coordinate(expr: &Expr) -> bool {
    !matches!(expr, Expr::Node(Head::Vector | Head::Matrix, _)) && !is_relation_or_chain(expr)
}

/// Whether `expr` is a 2-element vector of constants: one point of a point set.
fn is_constant_pair(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Vector, children) => {
            children.len() == 2
                && children
                    .iter()
                    .all(|c| is_coordinate(c) && free_variables(c).is_empty())
        }
        _ => false,
    }
}

/// Whether `list` is non-empty and every element is a constant pair: one point set.
pub(crate) fn all_constant_pairs(list: &[Expr]) -> bool {
    !list.is_empty() && list.iter().all(is_constant_pair)
}

/// The point set of a list whose elements are all constant pairs, when there is one.
fn point_set(list: &[Expr]) -> Option<CurveKind> {
    all_constant_pairs(list).then(|| CurveKind::Points {
        pairs: constant_pairs(list),
    })
}

/// The pairs of a list whose elements are all constant pairs.
fn constant_pairs(list: &[Expr]) -> Vec<[Expr; 2]> {
    list.iter()
        .map(|expr| match expr {
            Expr::Node(Head::Vector, children) => [children[0].clone(), children[1].clone()],
            _ => unreachable!("checked by is_constant_pair"),
        })
        .collect()
}

/// An equation `u = v`: `y = f` on either side is explicit in the remaining variable, anything
/// else is implicit.
fn classify_equation(u: &Expr, v: &Expr, vars: &BTreeSet<Name>) -> Result<CurveKind, PlotError> {
    if let Some(kind) = explicit_for_y(u, v).or_else(|| explicit_for_y(v, u)) {
        return Ok(kind);
    }
    let (x, y) = implicit_axes(vars);
    Ok(CurveKind::Implicit {
        f: add(vec![u.clone(), neg(v.clone())]),
        x,
        y,
        domain: Vec::new(),
    })
}

/// `side` is the lone `y` and `other` does not mention `y`: an explicit curve in the variable
/// of `other` (`x` when `other` has none).
fn explicit_for_y(side: &Expr, other: &Expr) -> Option<CurveKind> {
    let y = Name::new("y");
    if *side != Expr::Sym(y.clone()) {
        return None;
    }
    let vars = free_variables(other);
    if vars.contains(&y) {
        return None;
    }
    Some(CurveKind::Explicit {
        f: other.clone(),
        var: first_variable(&vars),
    })
}

/// The horizontal and vertical variables of an implicit curve: `x` when present, else the first
/// variable in name order; the other variable when there are two.
fn implicit_axes(vars: &BTreeSet<Name>) -> (Name, Name) {
    let x = vars
        .iter()
        .find(|name| name.as_str() == "x")
        .cloned()
        .unwrap_or_else(|| first_variable(vars));
    let y = match vars.iter().find(|name| **name != x) {
        Some(name) => name.clone(),
        None if x.as_str() == "y" => Name::new("x"),
        None => Name::new("y"),
    };
    (x, y)
}
