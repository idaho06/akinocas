//! Scaling of the unknown by the constant its angles share. Symplex solves `sin(t) = cos(t)` but
//! not `sin(pi x) = cos(pi x)`, so an equation in which the unknown `x` occurs only as `c x`
//! times rational numbers inside angle functions is solvable as an equation in `t = c x`. The
//! scaled equation keeps the unknown's name, so no name can clash, and `c` is positive, so the
//! order of interval limits stands.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{div, int, sym};
use acas_expr::{Expr, substitute};
use num_bigint::BigInt;
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::num_integer::Integer;

use crate::context::{from_ex, linear_angle_terms, new_context, to_ex};

use super::simplify::numeric_value;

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
        let one = [(sym(unknown), int(1))];
        let ctx = new_context();
        let terms = linear_angle_terms(equation, unknown)?
            .into_iter()
            .map(|term| {
                Some(
                    to_ex(&ctx, &substitute(term, &one), settings)
                        .ok()?
                        .simplify(),
                )
            })
            .collect::<Option<Vec<Ex>>>()?;
        let first = terms.first()?;
        let sign = first.eval_f64().ok().filter(|value| *value != 0.0)?;
        // The greatest common divisor of the ratios to the first coefficient: the gcd of
        // their numerators over the lcm of their denominators.
        let (mut numerator, mut denominator) = (BigInt::ZERO, BigInt::from(1));
        for term in &terms {
            if !term.is_constant() {
                return None;
            }
            let ratio = from_ex(&(term.clone() / first.clone()).simplify()).ok()?;
            let ratio = numeric_value(&ratio)?;
            numerator = Integer::gcd(&numerator, ratio.numer());
            denominator = Integer::lcm(&denominator, ratio.denom());
        }
        let numerator = if sign < 0.0 { -numerator } else { numerator };
        let ratio = div(Expr::Int(numerator), Expr::Int(denominator));
        let factor = (first.clone() * to_ex(&ctx, &ratio, settings).ok()?).simplify();
        if factor.is_rational() == Some(true) {
            return None;
        }
        let factor = from_ex(&factor).ok()?;
        let name = sym(unknown);
        let scaled = div(name.clone(), factor.clone());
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
