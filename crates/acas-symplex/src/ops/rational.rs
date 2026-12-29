//! The rational pass: cancel a quotient's common factor over all variables, and sum the
//! fractions of a sum that share one denominator. Related exponentials are also read as powers
//! of one unknown (see [`super::exp_kernel`]), and that reading stands when it is shorter.
//!
//! symplex's `simplify()` cancels a univariate quotient but leaves a multivariate one, and it
//! splits a numerator over its denominator (`(a*c*g - b*c*d)/(a*g - b*d)` becomes two
//! fractions). This pass runs on the simplified symplex value, top level only — the caller
//! walks relation sides and vector/matrix entries entry by entry. Its invariants: it never
//! changes a value, never panics and never reports an error; a term it cannot improve keeps its
//! exact current form; and it is skipped entirely when no term has a non-numeric denominator.
//! It is idempotent: running it on its own result changes nothing.

use acas_expr::build::{div, mul};
use symplex::context::Context;
use symplex::prelude::Ex;

use super::exp_kernel::Kernel;
use crate::context::{from_ex, to_ex};

/// A cancelled fraction can come back larger than its input — `ratsimp` multiplies out a
/// common denominator before it can cancel — so a result more than this factor times the
/// input's size is treated as a blow-up and the original terms stand. 8 leaves room for the
/// legitimate regrouping of split fractions (several terms becoming one fraction) while
/// bounding pathological growth on adversarial inputs.
const MAX_GROWTH: usize = 8;

/// Runs the rational pass on the simplified symplex value `ex`: [`cancel`], and for related
/// exponentials [`cancel_exponentials`] when its result has fewer operations. Never fails.
pub(crate) fn pass(ctx: &Context, ex: &Ex) -> Ex {
    let plain = cancel(ctx, ex);
    match cancel_exponentials(ctx, ex) {
        Some(shorter) if shorter.count_ops() < plain.count_ops() => shorter,
        _ => plain,
    }
}

/// [`cancel`] on `ex` with its related exponentials as powers of one unknown each, every term
/// first reduced to a quotient of polynomials, so that `1/(1 + 1/t)` shares the denominator of
/// `1/(1 + t)`. `None` when no exponentials are related or the round trip fails.
fn cancel_exponentials(ctx: &Context, ex: &Ex) -> Option<Ex> {
    if !top_level_terms(ex).iter().any(has_denominator) {
        return None;
    }
    let (kernel, substituted) = Kernel::substitute(&from_ex(ex).ok()?)?;
    let substituted = to_ex(ctx, &substituted).ok()?;
    let reduced = top_level_terms(&substituted)
        .into_iter()
        .map(|term| {
            if has_denominator(&term) {
                term.ratsimp()
            } else {
                term
            }
        })
        .reduce(|sum, term| &sum + &term)?;
    let restored = kernel.restore(&from_ex(&cancel(ctx, &reduced)).ok()?);
    to_ex(ctx, &restored).ok()
}

/// Whether `term` has a non-numeric denominator.
fn has_denominator(term: &Ex) -> bool {
    !term.as_numer_denom().1.is_constant()
}

/// Cancels the quotients of `ex`, top level only. The terms of
/// a sum (a non-sum is one term) that share a structurally equal non-numeric denominator are
/// summed into one fraction and cancelled with `ratsimp`; a lone fraction is cancelled only
/// when it was not in lowest terms. Returns `ex` unchanged when no term has a non-numeric
/// denominator or nothing improves. Never fails.
fn cancel(ctx: &Context, ex: &Ex) -> Ex {
    let parts: Vec<Part> = top_level_terms(ex)
        .into_iter()
        .map(|term| {
            let (numer, denom) = term.as_numer_denom();
            Part { term, numer, denom }
        })
        .collect();
    if parts.iter().all(|part| part.denom.is_constant()) {
        // No non-numeric denominator anywhere: nothing for this pass to cancel.
        return ex.clone();
    }
    let (groups, group_of) = groups_by_denominator(&parts);
    let mut out: Vec<Ex> = Vec::with_capacity(parts.len());
    let mut changed = false;
    for (i, part) in parts.iter().enumerate() {
        let Some(gi) = group_of[i] else {
            // A numeric denominator: the term is left alone.
            out.push(part.term.clone());
            continue;
        };
        if groups[gi][0] != i {
            // Already emitted with the group's first term.
            continue;
        }
        let members: Vec<&Part> = groups[gi].iter().map(|&j| &parts[j]).collect();
        let replaced = if members.len() == 1 {
            cancel_lone(ctx, members[0])
        } else {
            cancel_group(ctx, &members)
        };
        match replaced {
            Some(new) => {
                out.push(new);
                changed = true;
            }
            None => out.extend(members.iter().map(|m| m.term.clone())),
        }
    }
    if !changed {
        return ex.clone();
    }
    // The arena's own addition combines like terms, so a cancelled quotient joins the rest
    // of the sum: `(x^2 - y^2)/(x - y) + 2*(x + y)` comes back as `3*x + 3*y`.
    out.into_iter()
        .reduce(|sum, term| &sum + &term)
        .unwrap_or_else(|| ex.clone())
}

/// One top-level term of the sum, split into its numerator and denominator.
struct Part {
    term: Ex,
    numer: Ex,
    denom: Ex,
}

/// The top-level terms of `ex`: the summands of a sum, else `ex` itself as the one term.
pub(crate) fn top_level_terms(ex: &Ex) -> Vec<Ex> {
    if ex.term_count() > 1 {
        ex.args()
    } else {
        vec![ex.clone()]
    }
}

/// The parts with a non-numeric denominator, grouped by their denominator: each group's
/// member indices into `parts`, and the group index of each part (`None` when its
/// denominator is numeric). The arena interns equal structures, so equal ids mean
/// structurally equal denominators.
fn groups_by_denominator(parts: &[Part]) -> (Vec<Vec<usize>>, Vec<Option<usize>>) {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of: Vec<Option<usize>> = vec![None; parts.len()];
    for (i, part) in parts.iter().enumerate() {
        if part.denom.is_constant() {
            continue;
        }
        let id = part.denom.id();
        match groups.iter().position(|g| parts[g[0]].denom.id() == id) {
            Some(gi) => {
                groups[gi].push(i);
                group_of[i] = Some(gi);
            }
            None => {
                groups.push(vec![i]);
                group_of[i] = Some(groups.len() - 1);
            }
        }
    }
    (groups, group_of)
}

/// Sums a group of terms that share one non-numeric denominator into the single fraction
/// `(n1 + n2 + ...)/d` — undoing symplex's habit of splitting a numerator over its denominator —
/// and cancels it with `ratsimp`. The group is always replaced by the cancelled fraction,
/// unless that would be a blow-up (see [`MAX_GROWTH`]); `None` then keeps the original terms.
fn cancel_group(ctx: &Context, members: &[&Part]) -> Option<Ex> {
    let mut numer = members[0].numer.clone();
    for member in &members[1..] {
        numer = &numer + &member.numer;
    }
    let cancelled = (&numer / &members[0].denom).ratsimp();
    let input_ops: usize = members.iter().map(|m| m.term.count_ops()).sum();
    replace_if(ctx, cancelled, input_ops)
}

/// Cancels a lone term — one whose non-numeric denominator no other term shares — but only
/// when it was not in lowest terms (see [`not_lowest_terms`]); an already-reduced fraction
/// keeps its exact current form. `None` also when the cancellation would be a blow-up.
fn cancel_lone(ctx: &Context, part: &Part) -> Option<Ex> {
    let cancelled = part.term.ratsimp();
    if !not_lowest_terms(part, &cancelled) {
        return None;
    }
    replace_if(ctx, cancelled, part.term.count_ops())
}

/// The cancelled `form` as the replacement for the original terms when it stays within
/// [`MAX_GROWTH`] of their `input_ops` size, pulled out in our AST when it has a common
/// non-numeric factor (see [`pull_out`]); `None` when the cancellation would be a blow-up
/// and the original terms stand.
fn replace_if(ctx: &Context, form: Ex, input_ops: usize) -> Option<Ex> {
    if form.count_ops() > MAX_GROWTH * input_ops.max(1) {
        return None;
    }
    Some(pull_out(ctx, &form).unwrap_or(form))
}

/// Whether the lone fraction `part` was not in lowest terms, so its `ratsimp` form replaces it:
/// `gcd_all` over all variables found a non-constant common factor of numerator and
/// denominator, or the integer contents of the two parts share a factor greater than one
/// (`(12*x + 8)/(8*x + 4)` → `(3*x + 2)/(2*x + 1)`). A numerator or denominator that is not a
/// polynomial (a function call, a radical) has no `gcd_all`; there the cancellation counts
/// only when `ratsimp` — which reads such a part as an indeterminate — returned a strictly
/// smaller form, so `sin(x)^2/sin(x)` becomes `sin(x)` while a normal form stands.
fn not_lowest_terms(part: &Part, cancelled: &Ex) -> bool {
    if cancelled.id() == part.term.id() {
        return false;
    }
    match part.numer.gcd_all(&part.denom) {
        Some(g) if !g.is_constant() => true,
        Some(g) => constant_factor_gt_one(&g),
        None => cancelled.count_ops() < part.term.count_ops(),
    }
}

/// Whether the constant `g` is a rational number of absolute value greater than one — a
/// common integer factor of the numerator's and denominator's contents.
fn constant_factor_gt_one(g: &Ex) -> bool {
    let Some(q) = g.as_rational() else {
        return false;
    };
    // |numerator| > denominator, without pulling in a trait: `magnitude` is the BigUint.
    q.numer().magnitude() > q.denom().magnitude()
}

/// Pulls the common non-numeric factor of a cancelled fraction's numerator out in our AST —
/// symplex would distribute the product over the sum again — so
/// `(a*c*g - b*c*d)/(a*g - b*h)` reads `c*(a*g - b*d)/(a*g - b*h)`. Returns `None` when the
/// numerator is no sum with such a factor or the AST round trip fails; the fraction then
/// stands as `ratsimp` gave it.
fn pull_out(ctx: &Context, frac: &Ex) -> Option<Ex> {
    let (numer, denom) = frac.as_numer_denom();
    if denom.is_constant() || numer.term_count() < 2 {
        return None;
    }
    let (factor, inner) = numer.factor_terms();
    if factor.is_constant() {
        // A numeric common factor is not pulled out: symplex distributes a number over a sum
        // at once, and the presentation pass owns the numeric coefficient.
        return None;
    }
    let factored = div(
        mul(vec![from_ex(&factor).ok()?, from_ex(&inner).ok()?]),
        from_ex(&denom).ok()?,
    );
    to_ex(ctx, &factored).ok()
}
