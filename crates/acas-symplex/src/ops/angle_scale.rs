//! Scaling of the unknown by the constant its angles share. Symplex solves `sin(t) = cos(t)` but
//! not `sin(pi x) = cos(pi x)`, so an equation in which the unknown `x` occurs only as `c x`
//! times rational numbers inside angle functions is solvable as an equation in `t = c x`. The
//! scaled equation keeps the unknown's name, so no name can clash, and `c` is positive, so the
//! order of interval limits stands.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head, Name, substitute};
use symplex::context::Context;
use symplex::expr::Ex;

use crate::context::{from_ex, linear_only_in_angles, new_context, to_ex};
use crate::present::contains_sym;

/// An equation rewritten in the scaled unknown `c x`.
pub(crate) struct AngleScale {
    /// The equation with `x / c` for the unknown `x`.
    pub(crate) equation: Expr,
    /// The constant `c`.
    factor: Expr,
}

impl AngleScale {
    /// The scaling of `equation` in `unknown`, when the unknown occurs only linearly inside
    /// angle functions and its coefficients are rational multiples of one constant that is not
    /// rational. `c` makes the new coefficients coprime integers.
    pub(crate) fn of(equation: &Expr, unknown: &str, settings: &EvalSettings) -> Option<Self> {
        if !linear_only_in_angles(equation, unknown) {
            return None;
        }
        let mut terms = Vec::new();
        coefficients(equation, unknown, &mut terms);
        let ctx = new_context();
        let terms = terms
            .iter()
            .map(|term| Some(to_ex(&ctx, term, settings).ok()?.simplify()))
            .collect::<Option<Vec<Ex>>>()?;
        let first = terms.first()?;
        let sign = first.eval_f64().ok().filter(|value| *value != 0.0)?;
        // The greatest common divisor of the ratios to the first coefficient: the gcd of
        // their numerators over the lcm of their denominators.
        let (mut numerator, mut denominator) = (0_i64, 1_i64);
        for term in &terms {
            if !term.is_constant() {
                return None;
            }
            let (n, d) = (term.clone() / first.clone()).simplify().as_numer_denom();
            let (n, d) = (n.as_i64()?, d.as_i64()?);
            numerator = gcd(numerator, n)?;
            denominator = (denominator / gcd(denominator, d)?).checked_mul(d.checked_abs()?)?;
        }
        let numerator = if sign < 0.0 { -numerator } else { numerator };
        let factor = (first.clone() * ctx.rational(numerator, denominator)).simplify();
        if factor.is_rational() == Some(true) {
            return None;
        }
        let factor = from_ex(&factor).ok()?;
        let name = Expr::Sym(Name::new(unknown));
        let scaled = Expr::Node(Head::Div, vec![name.clone(), factor.clone()]);
        Some(AngleScale {
            equation: substitute(equation, &[(name, scaled)]),
            factor,
        })
    }

    /// The limit `x` as a limit of the scaled unknown.
    pub(crate) fn scale(
        &self,
        ctx: &Context,
        limit: &Ex,
        settings: &EvalSettings,
    ) -> Result<Ex, EngineError> {
        Ok((limit.clone() * to_ex(ctx, &self.factor, settings)?).simplify())
    }

    /// The solutions of the scaled equation as values of the unknown itself.
    pub(crate) fn unscale(
        &self,
        ctx: &Context,
        values: &[Ex],
        settings: &EvalSettings,
    ) -> Result<Vec<Ex>, EngineError> {
        let factor = to_ex(ctx, &self.factor, settings)?;
        Ok(values
            .iter()
            .map(|value| (value.clone() / factor.clone()).expand().simplify())
            .collect())
    }
}

/// The coefficient of `unknown` in every angle argument term of `expr` that holds it.
fn coefficients(expr: &Expr, unknown: &str, found: &mut Vec<Expr>) {
    let Expr::Node(head, children) = expr else {
        return;
    };
    if let Head::Fn(name) = head
        && ANGLE_FUNCTIONS.contains(&name.as_str())
    {
        let one = [(Expr::Sym(Name::new(unknown)), Expr::Int(1.into()))];
        for child in children {
            let terms = match child {
                Expr::Node(Head::Add, terms) => terms.as_slice(),
                other => std::slice::from_ref(other),
            };
            found.extend(
                terms
                    .iter()
                    .filter(|term| contains_sym(term, unknown))
                    .map(|term| substitute(term, &one)),
            );
        }
    }
    for child in children {
        coefficients(child, unknown, found);
    }
}

/// The greatest common divisor, non-negative; `None` when it does not fit.
fn gcd(a: i64, b: i64) -> Option<i64> {
    let (mut a, mut b) = (a.checked_abs()?, b.checked_abs()?);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    Some(a)
}
