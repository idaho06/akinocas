//! The exact linear constraints of a relation system in several unknowns: every item — an
//! inequality, a chain, an equation, a relation between vectors of equal length, a bare
//! expression read as `e = 0`, an `and` read as its items — turned into rational half-spaces
//! `coeffs·x + constant >= 0`, each with a strict flag (the region wants `> 0`) and the source
//! it comes from, plus the declared ranges of the unknowns as extra constraints. An `or` among
//! the items is refused with the caller's own text. The region answer (see [`super::region`])
//! and the optimiser (see [`super::optimize`]) read them over the same half-spaces.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::vector;
use acas_expr::{Expr, Head};
use acas_i18n::Text;
use symplex::context::Context;
use symplex::errors::ErrorKind;
use symplex::expr::Ex;
use symplex::polytope::{HalfSpace, Polytope};

use super::inequality::order_difference;
use crate::context::{declare, math, new_context, to_ex};

use super::declared::Declared;
use super::solve::{Shape, ne_refusal, vector_pairs};

/// The refusal of a system that is not linear with rational coefficients in the unknowns.
pub(crate) const LINEAR_REFUSAL: &str = "only linear inequalities with rational coefficients \
     can be solved in several unknowns; plot draws the region";

/// Where one constraint comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The item of the system at this index.
    Item(usize),
    /// A declared range of an unknown, never reported as superfluous.
    Declared,
}

/// One exact linear constraint of the system: `halfspace` reads `coeffs·x + constant >= 0`,
/// and the region wants it strict (`> 0`) when `strict` is set.
#[derive(Clone)]
pub(crate) struct Constraint {
    /// The closed half-space.
    pub(crate) halfspace: HalfSpace,
    /// Whether the region wants the half-space strict.
    pub(crate) strict: bool,
    /// The item or declaration the constraint comes from.
    pub(crate) source: Source,
}

/// A constraint on the way: an expression meaning `>= 0` (`> 0` when strict), with its source.
struct Pending {
    /// The expression, affine in the unknowns.
    expr: Ex,
    /// Whether the region wants the expression strictly positive.
    strict: bool,
    /// The item or declaration the constraint comes from.
    source: Source,
}

/// The constraints of the system's `items` in the `unknowns`, in order: each item's
/// half-spaces, then the declared ranges of the unknowns. A relation between vectors of equal
/// length holds element by element (see [`vector_pairs`]); an `and` reads as its items and an
/// `or` is refused with `or_refusal`, the caller's own text (see [`item_constraints`]). An
/// unknown declared integer is refused; a coefficient that is not a rational number, or an
/// expression not affine in the unknowns, is refused with [`LINEAR_REFUSAL`].
pub(crate) fn constraints_of(
    items: &[Expr],
    unknowns: &[&str],
    settings: &EvalSettings,
    or_refusal: fn() -> EngineError,
) -> Result<Vec<Constraint>, EngineError> {
    if unknowns.is_empty() {
        return Err(EngineError::Internal(
            "solve: a region needs at least one unknown".into(),
        ));
    }
    let ctx = new_context();
    declare(&ctx, &vector(items.to_vec()), settings)?;
    let vars: Vec<Ex> = unknowns.iter().map(|name| ctx.symbol(name)).collect();
    let mut pending: Vec<Pending> = Vec::new();
    // The declared ranges of the unknowns are extra constraints; an integer unknown is refused.
    for (name, var) in unknowns.iter().zip(&vars) {
        let Some(declaration) = Declared::of(settings, name) else {
            continue;
        };
        if declaration.integer() {
            return Err(EngineError::Unsupported(text!(
                "msg-engine-several-integer",
                "cannot solve in several unknowns with {name} declared integer",
                name
            )));
        }
        if let Some((value, closed)) = declaration.lower() {
            pending.push(Pending {
                expr: var.clone() - to_ex(&ctx, value)?,
                strict: !closed,
                source: Source::Declared,
            });
        }
        if let Some((value, closed)) = declaration.upper() {
            pending.push(Pending {
                expr: to_ex(&ctx, value)? - var.clone(),
                strict: !closed,
                source: Source::Declared,
            });
        }
    }
    for (index, item) in items.iter().enumerate() {
        item_constraints(&ctx, item, Source::Item(index), &mut pending, or_refusal)?;
    }
    if pending.is_empty() {
        return Ok(Vec::new());
    }
    // One exact read of every expression: affine in the unknowns, rational coefficients. The
    // expressions move into the read; their strict flags and sources stay alongside.
    let (exprs, meta): (Vec<Ex>, Vec<(bool, Source)>) = pending
        .into_iter()
        .map(|pending| (pending.expr, (pending.strict, pending.source)))
        .unzip();
    let polytope = Polytope::from_exprs(&exprs, &vars).map_err(|error| match error.kind() {
        ErrorKind::InvalidArgument => {
            EngineError::Unsupported(Text::new("msg-engine-linear", LINEAR_REFUSAL))
        }
        _ => math(error),
    })?;
    Ok(meta
        .into_iter()
        .zip(polytope.halfspaces())
        .map(|((strict, source), halfspace)| Constraint {
            halfspace: halfspace.clone(),
            strict,
            source,
        })
        .collect())
}

/// The constraints of one item, appended to `pending`: a relation its half-space (an equation
/// both directions), a chain both of its relations', an `and` its items' (an `and` reads as a
/// list, so a region stays one intersection), a bare expression the two of `e = 0`. An `or`
/// is refused with `or_refusal`: a union of conditions is not one intersection of half-spaces.
fn item_constraints(
    ctx: &Context,
    item: &Expr,
    source: Source,
    pending: &mut Vec<Pending>,
    or_refusal: fn() -> EngineError,
) -> Result<(), EngineError> {
    match item {
        Expr::Node(head, children)
            if matches!(
                head,
                Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Eq | Head::Ne
            ) =>
        {
            let [l, r] = children.as_slice() else {
                return Err(EngineError::Internal(
                    "solve: a relation has two sides".into(),
                ));
            };
            relation_constraints(ctx, l, r, head, source, pending)
        }
        Expr::Node(Head::Chain(kind), children) => {
            let [a, mid, b] = children.as_slice() else {
                return Err(EngineError::Internal(
                    "solve: a chain has three parts".into(),
                ));
            };
            // The chain `a ? mid ? b` holds as both of its relations: `a <= mid` (`<` when the
            // lower end is open) and `mid <= b` (`<` when the upper end is open).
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
            relation_constraints(ctx, a, mid, &lower, source, pending)?;
            relation_constraints(ctx, mid, b, &upper, source, pending)
        }
        Expr::Node(Head::And, children) => {
            for child in children {
                item_constraints(ctx, child, source, pending, or_refusal)?;
            }
            Ok(())
        }
        Expr::Node(Head::Or, _) => Err(or_refusal()),
        // A bare expression is an equation `e = 0`, as [`super::solve::equation`] reads it.
        other => {
            let f = to_ex(ctx, other)?;
            push_equation(pending, f, source);
            Ok(())
        }
    }
}

/// The constraints of one relation `l head r`, appended to `pending`: between vectors of equal
/// length, element by element; between scalars, the expression `r - l` for `<`/`<=` and `l - r`
/// for `>`/`>=`, strict for `<`/`>`, and an equation both directions.
fn relation_constraints(
    ctx: &Context,
    l: &Expr,
    r: &Expr,
    head: &Head,
    source: Source,
    pending: &mut Vec<Pending>,
) -> Result<(), EngineError> {
    if matches!(l, Expr::Node(Head::Vector, _)) || matches!(r, Expr::Node(Head::Vector, _)) {
        for (l, r) in vector_pairs(l, r, Shape::Relation)? {
            relation_constraints(ctx, l, r, head, source, pending)?;
        }
        return Ok(());
    }
    // An order with a side that is not real never holds: the constraint `-1 >= 0` empties the
    // region, which the difference of the sides would not.
    if !matches!(head, Head::Eq | Head::Ne) && order_difference(ctx, l, r)?.is_none() {
        pending.push(Pending {
            expr: ctx.int(-1),
            strict: false,
            source,
        });
        return Ok(());
    }
    let f = to_ex(ctx, l)? - to_ex(ctx, r)?;
    let (expr, strict) = match head {
        Head::Lt => (-f, true),
        Head::Le => (-f, false),
        Head::Gt => (f, true),
        Head::Ge => (f, false),
        Head::Eq => {
            push_equation(pending, f, source);
            return Ok(());
        }
        Head::Ne => return Err(ne_refusal()),
        _ => {
            return Err(EngineError::Internal("solve: not a relation head".into()));
        }
    };
    pending.push(Pending {
        expr,
        strict,
        source,
    });
    Ok(())
}

/// An equation `f = 0` constrains both directions, appended to `pending`: `f >= 0` and
/// `-f >= 0`, neither strict.
fn push_equation(pending: &mut Vec<Pending>, f: Ex, source: Source) {
    pending.push(Pending {
        expr: f.clone(),
        strict: false,
        source,
    });
    pending.push(Pending {
        expr: -f,
        strict: false,
        source,
    });
}
