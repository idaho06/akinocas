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
    /// The points where every condition holds, filled as a region of the plane.
    Region {
        /// The relations that must all hold: binary `<`, `<=`, `>` and `>=` over `x` and `y`.
        conds: Vec<Expr>,
        /// The horizontal variable.
        x: Name,
        /// The vertical variable.
        y: Name,
    },
    /// Constant pairs drawn as dots.
    Points {
        /// The `(x, y)` pairs, each with no free variables.
        pairs: Vec<[Expr; 2]>,
    },
}

/// `kind` restricted to `domain`: the curve is drawn only where every relation holds. The
/// functions of an explicit or parametric curve are undefined outside it (`wrap_domain`), and
/// the samplers find the edge by bisection. An implicit curve keeps `f` whole and is clipped
/// once traced: marching squares drops every cell with an undefined corner, which would cut a
/// hole where the curve only touches the edge. A relation of an explicit curve on another name
/// than its variable bounds its height (`y = x^3` with `y >= 0`), so it applies to `f`. A region
/// adds the relations to its conditions. An empty domain and a point set are returned unchanged.
pub fn restrict(kind: CurveKind, domain: &[Expr]) -> CurveKind {
    if domain.is_empty() {
        return kind;
    }
    match kind {
        CurveKind::Explicit { f, var } => {
            let relations: Vec<Expr> = domain
                .iter()
                .map(|relation| {
                    if let Expr::Node(head, sides) = relation
                        && let [Expr::Sym(name), bound] = sides.as_slice()
                        && *name != var
                    {
                        build::node(head.clone(), vec![f.clone(), bound.clone()])
                    } else {
                        relation.clone()
                    }
                })
                .collect();
            CurveKind::Explicit {
                f: wrap_domain(f, &relations),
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
        CurveKind::Region { conds, x, y } => CurveKind::Region {
            conds: conds.into_iter().chain(domain.iter().cloned()).collect(),
            x,
            y,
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
            Head::Ne => return Err(PlotError::unsupported("an inequality")),
            Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Chain(_) => {
                return classify_region(std::slice::from_ref(expr), &vars);
            }
            Head::Matrix => return classify_matrix(children),
            Head::Vector => return classify_vector(children, &vars),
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

/// Whether `expr` is an inequality (`<`, `<=`, `>` or `>=`) or a chain — the relations that make
/// a lone expression or a list a region. `/=` is not one: classify refuses it.
pub(crate) fn is_inequality_or_chain(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Node(
            Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Chain(_),
            _
        )
    )
}

/// The items of a region — a lone inequality or chain, or the elements of a list holding one —
/// as the curve they plot. With no equation among them the items are the conditions that must
/// all hold; with exactly one equation among inequalities the curve is the implicit curve of
/// that equation, restricted to the inequalities; more than one equation is refused. Three or
/// more variables are refused.
fn classify_region(items: &[Expr], vars: &BTreeSet<Name>) -> Result<CurveKind, PlotError> {
    if vars.len() > 2 {
        return Err(PlotError::unsupported("three or more variables"));
    }
    let mut conds = Vec::new();
    let mut equations = Vec::new();
    for item in items {
        expand_item(item, &mut conds, &mut equations)?;
    }
    match equations.as_slice() {
        [] => {
            let (x, y) = region_axes(vars);
            Ok(CurveKind::Region { conds, x, y })
        }
        [(u, v)] => Ok(implicit_curve(u, v, vars, conds)),
        _ => Err(PlotError::unsupported("a system of equations")),
    }
}

/// One item of a region, expanded into the scalar relations it stands for: a chain splits into
/// its two relations, a relation between two vectors holds element by element, and an equation
/// counts toward the system rather than the conditions. Anything else — `/=` among them — is
/// refused.
fn expand_item(
    item: &Expr,
    conds: &mut Vec<Expr>,
    equations: &mut Vec<(Expr, Expr)>,
) -> Result<(), PlotError> {
    let Expr::Node(head, children) = item else {
        return Err(PlotError::unsupported("a vector"));
    };
    match head {
        Head::Chain(kind) => {
            let [a, middle, b] = children.as_slice() else {
                return Err(PlotError::unsupported("an inequality"));
            };
            // The chain `a ? middle ? b` is the two relations `a ? middle` and `middle ? b`.
            let lower = if kind.lower_closed() {
                Head::Le
            } else {
                Head::Lt
            };
            let upper = if kind.upper_closed() {
                Head::Le
            } else {
                Head::Lt
            };
            expand_item(
                &build::node(lower, vec![a.clone(), middle.clone()]),
                conds,
                equations,
            )?;
            expand_item(
                &build::node(upper, vec![middle.clone(), b.clone()]),
                conds,
                equations,
            )
        }
        Head::Ne => Err(PlotError::unsupported("an inequality")),
        Head::Eq | Head::Lt | Head::Le | Head::Gt | Head::Ge => {
            let [u, v] = children.as_slice() else {
                return Err(PlotError::unsupported("a relation"));
            };
            match (eval_product(u), eval_product(v)) {
                (Expr::Node(Head::Vector, us), Expr::Node(Head::Vector, vs)) => {
                    if us.len() != vs.len() {
                        return Err(PlotError::unsupported("a vector"));
                    }
                    for (u, v) in us.into_iter().zip(vs) {
                        push_relation(head, u, v, conds, equations);
                    }
                    Ok(())
                }
                (Expr::Node(Head::Vector, _), _) | (_, Expr::Node(Head::Vector, _)) => {
                    Err(PlotError::unsupported("a vector"))
                }
                (u, v) => {
                    push_relation(head, u, v, conds, equations);
                    Ok(())
                }
            }
        }
        _ => Err(PlotError::unsupported("a vector")),
    }
}

/// The scalar relation `head[u, v]` where it belongs: an equation toward the system, any other
/// relation toward the conditions.
fn push_relation(
    head: &Head,
    u: Expr,
    v: Expr,
    conds: &mut Vec<Expr>,
    equations: &mut Vec<(Expr, Expr)>,
) {
    if *head == Head::Eq {
        equations.push((u, v));
    } else {
        conds.push(build::node(head.clone(), vec![u, v]));
    }
}

/// A relation side with any matrix-times-vector product evaluated structurally. Plot targets
/// reach [`classify`] as expressions as typed, so `A . v` — which parses as a `Mul` of the
/// matrix and the vector — arrives unevaluated; it becomes the vector of each row times `v`.
/// A vector side is mapped over; anything else is returned unchanged.
fn eval_product(side: &Expr) -> Expr {
    match side {
        Expr::Node(Head::Vector, items) => {
            Expr::Node(Head::Vector, items.iter().map(eval_product).collect())
        }
        Expr::Node(Head::Mul, factors) => match factors.as_slice() {
            [
                Expr::Node(Head::Matrix, rows),
                Expr::Node(Head::Vector, items),
            ] => {
                let products: Option<Vec<Expr>> = rows
                    .iter()
                    .map(|row| row_times_vector(row, items))
                    .collect();
                match products {
                    Some(products) => Expr::Node(Head::Vector, products),
                    None => side.clone(),
                }
            }
            _ => side.clone(),
        },
        _ => side.clone(),
    }
}

/// The row `row` times the vector `items`: the sum of each cell times the item at its position,
/// or `None` when the lengths differ.
fn row_times_vector(row: &Expr, items: &[Expr]) -> Option<Expr> {
    let Expr::Node(Head::Vector, cells) = row else {
        return None;
    };
    if cells.len() != items.len() {
        return None;
    }
    let mut terms: Vec<Expr> = cells
        .iter()
        .zip(items)
        .map(|(cell, item)| build::mul(vec![cell.clone(), item.clone()]))
        .collect();
    match terms.len() {
        0 => None,
        1 => terms.pop(),
        _ => Some(build::add(terms)),
    }
}

/// A vector: a list holding an inequality or a chain is a region (see [`classify_region`]); a
/// list of constant pairs is a point set, a 2-vector in one variable is parametric, a constant
/// 2-vector a single point, anything else a vector.
fn classify_vector(children: &[Expr], vars: &BTreeSet<Name>) -> Result<CurveKind, PlotError> {
    if children.iter().any(is_inequality_or_chain) {
        return classify_region(children, vars);
    }
    if let Some(points) = point_set(children) {
        return Ok(points);
    }
    if children.len() != 2 || !children.iter().all(is_coordinate) {
        return Err(PlotError::unsupported("a vector"));
    }
    match vars.len() {
        0 => Ok(CurveKind::Points {
            pairs: vec![[children[0].clone(), children[1].clone()]],
        }),
        1 => Ok(CurveKind::Parametric {
            x: children[0].clone(),
            y: children[1].clone(),
            param: first_variable(vars),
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
    Ok(implicit_curve(u, v, vars, Vec::new()))
}

/// The implicit curve of an equation `u = v`: `u - v = 0` over the implicit axes (see
/// [`implicit_axes`]), restricted to `domain`.
fn implicit_curve(u: &Expr, v: &Expr, vars: &BTreeSet<Name>, domain: Vec<Expr>) -> CurveKind {
    let (x, y) = implicit_axes(vars);
    CurveKind::Implicit {
        f: add(vec![u.clone(), neg(v.clone())]),
        x,
        y,
        domain,
    }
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

/// The horizontal and vertical variables of a region: `x` across when it is one of the
/// variables, else the first variable in name order, and the other variable up (see
/// [`other_axis`]). A lone `y` keeps `y` up — the horizontal axis is `x`, which the relation
/// does not mention — and a lone `x`, like any other lone variable, gives `y` up.
fn region_axes(vars: &BTreeSet<Name>) -> (Name, Name) {
    let lone_y = vars.len() == 1 && vars.iter().next().is_some_and(|name| name.as_str() == "y");
    let x = if lone_y || vars.iter().any(|name| name.as_str() == "x") {
        Name::new("x")
    } else {
        first_variable(vars)
    };
    let y = other_axis(vars, &x);
    (x, y)
}

/// The horizontal and vertical variables of an implicit curve: `x` when present, else the first
/// variable in name order; the other variable when there are two (see [`other_axis`]).
fn implicit_axes(vars: &BTreeSet<Name>) -> (Name, Name) {
    let x = vars
        .iter()
        .find(|name| name.as_str() == "x")
        .cloned()
        .unwrap_or_else(|| first_variable(vars));
    let y = other_axis(vars, &x);
    (x, y)
}

/// The vertical axis of a curve whose horizontal axis is `x`: the other variable when there is
/// one, `x` when the horizontal axis is `y` itself — a lone `y` keeps `y` up — and `y` when no
/// second variable is named.
fn other_axis(vars: &BTreeSet<Name>, x: &Name) -> Name {
    match vars.iter().find(|name| **name != *x) {
        Some(name) => name.clone(),
        None if x.as_str() == "y" => Name::new("x"),
        None => Name::new("y"),
    }
}
