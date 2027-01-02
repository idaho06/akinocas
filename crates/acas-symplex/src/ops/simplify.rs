//! Simplify.

use acas_i18n::Text;
use std::collections::BTreeSet;

use acas_engine::{
    Branch, Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, LogMode, OpKind,
    SimplifyOptions, TrigMode,
};
use acas_expr::build::{add, fact, int, neg};
use acas_expr::{Expr, Head, Name};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::context::Context;
use symplex::prelude::Ex;
use symplex::tree::ExprTree;

use super::calculus::IndexCall;
use super::matrix::TooLong;
use crate::context::{
    all_names, declare, declared_context, declared_in_request, free_names, from_ex, math,
    new_context, proved_not_real, single_var, to_ex,
};
use crate::{present, to_tree};

/// What Simplify can do: the operation itself, with every Trigonometry and Logarithm mode and
/// all three Branch choices.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![
        Capability::Op(OpKind::Simplify),
        Capability::Trig(TrigMode::Auto),
        Capability::Trig(TrigMode::Expand),
        Capability::Trig(TrigMode::Collect),
        Capability::Log(LogMode::Auto),
        Capability::Log(LogMode::Expand),
        Capability::Log(LogMode::Collect),
        Capability::Branch(Branch::Principal),
        Capability::Branch(Branch::Real),
        Capability::Branch(Branch::Any),
    ]
}

/// Simplifies one expression with the given options; every combination of the listed modes runs.
/// A relation is simplified side by side, keeping the head the user typed. The joined warning of
/// the walk (see [`joined_warnings`]) comes back with the one result.
///
/// A vector or matrix is simplified entry by entry, keeping its shape, and a node
/// with a vector or matrix below it keeps its head with simplified children; everything else
/// runs the pipeline below in a fresh symplex context with its free variables declared (see
/// [`declared_context`]):
pub(crate) fn simplify(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<(Expr, Option<Text>), EngineError> {
    let (result, warnings) = simplify_collect(expr, options, settings)?;
    Ok((result, joined_warnings(&warnings)))
}

/// [`simplify`], but the matrix pass stands an exact result too long to read (see
/// [`TooLong`]): Approximate values the exact matrix element by element, so the readability
/// limit does not apply to the pass that runs for it.
pub(crate) fn simplify_exact_matrices(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<(Expr, Option<Text>), EngineError> {
    let (result, warnings) = simplify_collect_with(expr, options, settings, TooLong::Exact)?;
    Ok((result, joined_warnings(&warnings)))
}

/// [`simplify`], with the walk's warnings unjoined: each text the walk collected, in the order
/// it arose, duplicates included — the callers merge them (see [`joined_warnings`]). An integral
/// warns that it leaves the reals from its principal value; when the finished result is not
/// complex, as with real roots for the branch, that warning would contradict the answer and is
/// dropped (see [`is_complex`]).
pub(crate) fn simplify_collect(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<(Expr, Vec<Text>), EngineError> {
    simplify_collect_with(expr, options, settings, TooLong::KeepCall)
}

/// [`simplify_collect`], with what the matrix pass does with an exact result too long to read
/// (see [`TooLong`]): the operations that show their results keep the call as typed, while the
/// pass that runs for Approximate stands the exact result.
fn simplify_collect_with(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
    too_long: TooLong,
) -> Result<(Expr, Vec<Text>), EngineError> {
    let mut warnings = Vec::new();
    let walked = walk(expr, &[], settings, &mut warnings, too_long)?;
    let result = super::per_side(&walked, |e| simplify_one(e, options, settings))?;
    let not_real = super::calculus::integrand_not_real_warning();
    if warnings.iter().any(|w| w.as_str() == not_real.as_str()) && !is_complex(&result, settings) {
        warnings.retain(|warning| warning.as_str() != not_real.as_str());
    }
    Ok((result, warnings))
}

/// Whether `result` is written with `i` or proved not real: `(1 - a)^(3/2)` with `a > 1`
/// declared is complex with no `i` in it.
fn is_complex(result: &Expr, settings: &EvalSettings) -> bool {
    present::contains_sym(result, "i")
        || declared_context(result, settings)
            .and_then(|ctx| to_ex(&ctx, result))
            .is_ok_and(|value| proved_not_real(&value))
}

/// A Simplify request's output: [`simplify`]'s one result and its warning, no note. A request
/// that holds a factorial and no `gamma` call gets every `gamma(u)` in the result as the
/// factorial of `u - 1` (see [`gamma_as_factorial`]).
pub(crate) fn run(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> EngineResponse {
    let (result, warning) = simplify(expr, options, settings)?;
    let result = if holds_factorial_without_gamma(expr) {
        gamma_as_factorial(result, settings)?
    } else {
        result
    };
    Ok(EngineOutput {
        results: vec![result],
        note: None,
        warning,
    })
}

/// Whether `expr` holds a factorial node and no `gamma` call — the condition under which
/// [`gamma_as_factorial`] rewrites the answer's `gamma` calls into factorials.
fn holds_factorial_without_gamma(expr: &Expr) -> bool {
    let factorial = expr.any(|node| matches!(node, Expr::Node(Head::Factorial, _)));
    let gamma =
        expr.any(|node| matches!(node, Expr::Node(Head::Fn(name), _) if name.as_str() == "gamma"));
    factorial && !gamma
}

/// The answer with every `gamma(u)` written as the factorial of `u - 1`, simplified (see
/// [`minus_one_simplified`]): the request holds a factorial and no `gamma` call, so the answer
/// reads in factorials too.
fn gamma_as_factorial(expr: Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    expr.try_map_bottom_up(|node| match node {
        Expr::Node(Head::Fn(name), children) if name.as_str() == "gamma" => {
            match <[Expr; 1]>::try_from(children) {
                Ok([u]) => Ok(fact(minus_one_simplified(&u, settings)?)),
                Err(children) => Ok(Expr::Node(Head::Fn(name), children)),
            }
        }
        other => Ok(other),
    })
}

/// `u - 1` simplified and presented, the factorial argument [`gamma_as_factorial`] writes for
/// `gamma(u)`: `gamma(n + 1)` reads `n!`, `gamma(n)` reads `(n - 1)!`.
fn minus_one_simplified(u: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = declared_context(u, settings)?;
    let diff = add(vec![u.clone(), neg(int(1))]);
    Ok(present(from_ex(&to_ex(&ctx, &diff)?.simplify())?))
}

/// The distinct warning texts collected during the walk, joined by `"; "`; `None` when the
/// walk collected none, so two fallbacks in one expression warn once.
pub(crate) fn joined_warnings(warnings: &[Text]) -> Option<Text> {
    let mut seen = BTreeSet::new();
    let distinct = warnings
        .iter()
        .filter(|warning| seen.insert(warning.as_str()))
        .cloned();
    Text::join(distinct, "; ")
}

/// The given optional warnings joined into one (see [`joined_warnings`]): an answer that
/// carries a warning from each of several checks; `None` when all are `None`.
pub(crate) fn joined_options(warnings: impl IntoIterator<Item = Option<Text>>) -> Option<Text> {
    joined_warnings(&warnings.into_iter().flatten().collect::<Vec<_>>())
}

/// Walks `expr` bottom-up (children first; `bound` names the variables of the binders around it),
/// running on every node the calculus pass, then — for a binder node — the integer evaluation of
/// its value, then the matrix pass, then the integer pass. The calculus pass collects its
/// warnings in `warnings`. A sum/product whose body holds a generic matrix call over the index is
/// decided before the walk descends into the body, which would evaluate the call once for general
/// index values (see [`super::calculus::index_call`]). The matrix pass keeps the call as typed
/// for a result too long to read unless `too_long` stands it (see [`TooLong`]).
fn walk(
    expr: &Expr,
    bound: &[Name],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
    too_long: TooLong,
) -> Result<Expr, EngineError> {
    if let Some(decided) = super::calculus::index_call(expr, settings) {
        return decide(expr, decided, bound, settings, warnings, too_long);
    }
    let Expr::Node(head, children) = expr else {
        return Ok(expr.clone());
    };
    let inside = super::calculus::bound_inside(expr, bound);
    let children = children
        .iter()
        .map(|child| walk(child, &inside, settings, warnings, too_long))
        .collect::<Result<Vec<_>, _>>()?;
    let walked = Expr::Node(head.clone(), children);
    if let Some(decided) = super::calculus::waiting_binder(expr, &walked, settings, warnings)? {
        return decide(expr, decided, bound, settings, warnings, too_long);
    }
    passes(
        walked,
        head.is_binder(),
        bound,
        settings,
        warnings,
        too_long,
    )
}

/// The value of a binder node `expr` that [`walk`] does not evaluate as a whole: the node as
/// typed, or the sum or product of its walked terms.
fn decide(
    expr: &Expr,
    decided: IndexCall,
    bound: &[Name],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
    too_long: TooLong,
) -> Result<Expr, EngineError> {
    match decided.combine(|term| walk(term, bound, settings, warnings, too_long))? {
        Some(combined) => passes(combined, true, bound, settings, warnings, too_long),
        None => Ok(expr.clone()),
    }
}

/// The per-node passes of [`walk`] on a node whose children are already walked: the calculus
/// pass, then — for a binder node — the integer evaluation of its value (a binder's value can
/// hold integer calls anywhere below its top node, such as the terms of a sum), then the
/// matrix pass, then the integer pass.
fn passes(
    node: Expr,
    binder: bool,
    bound: &[Name],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
    too_long: TooLong,
) -> Result<Expr, EngineError> {
    let node = super::calculus::eval(node, bound, settings, warnings)?;
    let node = if binder {
        super::integers::evaluate(&node, settings).unwrap_or(node)
    } else {
        node
    };
    let node = super::matrix::eval(node, settings, warnings, too_long)?;
    Ok(super::integers::eval(&node, settings).unwrap_or(node))
}

/// Simplifies one non-relation expression: a node with a vector or matrix below it is simplified
/// structurally, keeping its head and shape; any other node goes through the shared guard (see
/// [`super::piecewise::map_held`]) and then the symplex pipeline (see [`simplify_pipeline`]).
fn simplify_one(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    // A vector or matrix — or any node with one below it (an echoed singular matrix power, a
    // sum of a matrix and a scalar) — has no symplex tree: it is simplified structurally, entry
    // by entry, keeping its head and shape.
    if let Expr::Node(head, children) = expr
        && super::matrix::holds_list(expr)
    {
        if super::piecewise::is_piecewise_head(head) {
            return super::piecewise::resolve_piecewise(expr, settings, &|value| {
                simplify_one(value, options, settings)
            });
        }
        let children = children
            .iter()
            .map(|child| simplify_one(child, options, settings))
            .collect::<Result<Vec<_>, EngineError>>()?;
        return Ok(Expr::Node(head.clone(), children));
    }
    super::piecewise::map_held(expr, settings, &|e| simplify_rounds(e, options, settings))
}

/// The most rounds [`simplify_rounds`] adds to the first.
const MAX_ROUNDS: usize = 2;

/// [`simplify_pipeline`] followed by the constant `abs` values and the normal form of
/// logarithms of constants (see [`super::log_constants`]). When those change the result, it
/// goes through the pipeline again until it stays, at most [`MAX_ROUNDS`] times: what they leave can fold further, as the
/// cosine of logarithms that cancel does.
fn simplify_rounds(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let finish = |result: Expr| {
        let resolved = super::log_constants::resolve_absolutes(&result, settings);
        let split = options.log == LogMode::Expand;
        present(super::log_constants::pass(
            resolved.unwrap_or(result),
            split,
            settings,
        ))
    };
    let first = simplify_pipeline(expr, options, settings)?;
    let applies = first.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _) if matches!(name.as_str(), "ln" | "abs"))
    });
    if !applies {
        return Ok(first);
    }
    let mut result = finish(first.clone());
    if result == first {
        return Ok(result);
    }
    for _ in 0..MAX_ROUNDS {
        let next = finish(simplify_pipeline(&result, options, settings)?);
        if next == result {
            break;
        }
        result = next;
    }
    Ok(result)
}

/// The symplex pipeline of [`simplify_rounds`], for a part with no vector or matrix below it and
/// no held `piecewise` (see [`super::piecewise::map_held`]): the Branch rewrite of numeric
/// roots, then for `Branch::Any` the force-denesting of powers (see [`force_denest`]), then
/// the rectangular form of complex powers, quotients and `abs` (see
/// [`super::complex::rectangular`]), then — in the main context — the conversion (see
/// [`to_ex`]), `simplify()`, the half-turn reduction of an integer multiple of pi inside a trig
/// argument (see [`super::trig::reduce_half_turns`], simplified once more when it reduces
/// something), the radical evaluation of the angle functions at special denominators (see
/// [`super::trig::evaluate_special_angles`], simplified once more when it evaluates something),
/// the shorter-form rewrites of `asin`/`acos` against `atan` and of `sign` against `abs` (see
/// [`super::shorter_forms::shorter_forms`], kept only when they shorten the value), the
/// Trigonometry step, the Logarithm step, the rational pass (see
/// [`super::rational::pass`]), convert back, the split of every function of a complex constant
/// into `re + im*i` (see [`super::complex_args::pass`], which re-simplifies the result once
/// when it rewrote anything), the quotient-plus-remainder expansion of a sum with a quotient
/// term (see [`expand_quotient_sum`]), present. The roots are rewritten first so that their
/// values are simplified with the rest (`2*(-8)^(1/3)` → `2 + 2*sqrt(3)*i`). The time limit is
/// enforced by the worker process.
///
/// Trigonometry: Auto adds nothing; Expand is the fixed-point trig expander (see
/// [`super::trig::expand`]), which reaches sines and cosines of single symbols — `tan`/`cot` of
/// sums and integer multiples become quotients of `sin` and `cos`, parity and the trig functions
/// of numbers are folded — with no `simplify()` on the whole expansion (a simplify would collect
/// `2*sin(x)*cos(x)` back into `sin(2*x)`); Collect is `trig_combine().simplify()`. Logarithm:
/// Auto adds nothing; Expand is `expand_log()`, valid
/// only for the declared domains (`ln(a*b)` splits when `a, b > 0` are declared, else it
/// stays) and keeps one logarithm of a constant per base; Collect is `log_combine().simplify()`.
fn simplify_pipeline(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    // The BesselJ rewrites run first: a half-integer order becomes its elementary form and a
    // negative whole order reflects, so the engine simplifies the rewritten terms and like
    // terms combine (the derivative of `BesselJ(0, x)` arrives as `(J_{-1} - J_1)/2`).
    let expr = &*super::bessel::rewrite(expr, super::bessel::PositiveHalfOrders::Elementary);
    let rewritten = branch_rewrite(expr, options.branch)?;
    let rewritten = match options.branch {
        Branch::Any => force_denest(&rewritten, settings)?,
        _ => rewritten,
    };
    let rewritten = super::complex::rectangular(&rewritten, settings)?;
    let ctx = declared_context(&rewritten, settings)?;
    let mut ex = to_ex(&ctx, &rewritten)?.simplify();
    if let Some(reduced) = super::trig::reduce_half_turns(&ex, &ctx) {
        ex = reduced.simplify();
    }
    if let Some(evaluated) = super::trig::evaluate_special_angles(&ex, &ctx) {
        ex = evaluated.simplify();
    }
    // The input decides whether to look: converting the value back costs every other request.
    if super::shorter_forms::applies(&rewritten)
        && let Some(shorter) = super::shorter_forms::shorter_forms(&ex, &ctx)
    {
        ex = shorter;
    }
    ex = match options.trig {
        TrigMode::Auto => ex,
        TrigMode::Expand => super::trig::expand(&ctx, &ex),
        TrigMode::Collect => ex.trig_combine().simplify(),
    };
    ex = match options.log {
        LogMode::Auto => ex,
        LogMode::Expand => ex.expand_log(),
        LogMode::Collect => ex.log_combine().simplify(),
    };
    let ex = super::rational::pass(&ctx, &ex);
    let expr = from_ex(&ex)?;
    let (expr, ex) = super::complex_args::pass(&expr, &ctx, settings)?.unwrap_or((expr, ex));
    let expr = match expand_quotient_sum(&ctx, &ex, &expr) {
        Some(expanded) => from_ex(&expanded)?,
        None => expr,
    };
    Ok(present(expr))
}

// ---------------------------------------------------------------- Branch::Any denesting

/// Branch::Any's force-denesting of powers: the branch-rewritten `expr` converted in a separate
/// fresh context where only the free variables with an assumption in `settings` are declared
/// (exactly as [`declare`] declares them); every other variable stays undeclared, that is
/// complex, and `powdenest(true)` treats such a symbol as positive, so `sqrt(x^2)` → `x`,
/// `(x^3)^(1/3)` → `x`, `sqrt(x^2*y^2)` → `x*y`, `sqrt(4*x^2)` → `2*x`. A variable that keeps its
/// assumption is not forced: with `x < 0` declared, `sqrt(x^2)` is already `abs(x)` at the
/// conversion, and the normal simplify in the main context gives `-x`. Returns the denested
/// expression.
fn force_denest(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = new_context();
    for name in all_names(expr) {
        if declared_in_request(name, settings) {
            declare(&ctx, &Expr::Sym(Name::new(name)), settings)?;
        }
    }
    let ex = to_ex(&ctx, expr)?.powdenest(true);
    from_ex(&ex)
}

// ---------------------------------------------------------------- Branch rewrite

/// Rewrites every numeric root of a negative number in `expr` to its value under `branch`:
/// Principal's explicit principal value, Real's real value where one exists. Bottom-up, so
/// a root inside a root's base is rewritten first.
fn branch_rewrite(expr: &Expr, branch: Branch) -> Result<Expr, EngineError> {
    expr.try_map_bottom_up(|node| {
        // A leaf is no numeric root: it keeps its form.
        let Expr::Node(..) = &node else {
            return Ok(node);
        };
        match numeric_root(&node) {
            Some(exp) => root_value(&node, &exp, branch),
            None => Ok(node),
        }
    })
}

/// The value of a numeric root of a negative number under `branch`: Principal's explicit
/// principal value; Real's and Any's `(base.real_root(q))^p` when the root index `q` of the
/// exponent `p/q` is odd (an even `q` has no real root, so the principal value stays,
/// `(-4)^(1/2)` → `2*i`).
fn root_value(node: &Expr, exp: &BigRational, branch: Branch) -> Result<Expr, EngineError> {
    match branch {
        Branch::Principal => principal_value(node),
        Branch::Real | Branch::Any if exp.denom().bit(0) => real_value(node, exp),
        Branch::Real | Branch::Any => principal_value(node),
    }
}

/// Principal's value of a numeric root: the subtree alone in its own context, simplified and
/// expanded into explicit complex form (`(-8)^(1/3)` → `1 + sqrt(3)*i`). `expand_complex` is
/// never called on a whole expression — in the complex domain it would split a variable `x`
/// into `Re(x) + Im(x)*i`.
fn principal_value(node: &Expr) -> Result<Expr, EngineError> {
    let ctx = new_context();
    let tree = to_tree(node)?;
    let ex = ctx.from_tree(&tree).simplify().expand_complex();
    from_ex(&ex)
}

/// Real's value of a numeric root with exponent `p/q` and an odd root index `q`:
/// `(base.real_root(q))^p`, which the engine evaluates exactly on a numeric base
/// (`(-8)^(1/3)` → `-2`, `(-8)^(2/3)` → `4`).
pub(crate) fn real_value(node: &Expr, exp: &BigRational) -> Result<Expr, EngineError> {
    let (base, _) = pow_parts(node).ok_or_else(|| {
        EngineError::Internal("a numeric root of a negative number is a Pow node".to_owned())
    })?;
    let ctx = new_context();
    let base_ex = ctx.from_tree(&to_tree(base)?);
    let index = u32::try_from(exp.denom()).map_err(|_| {
        let index = exp.denom();
        EngineError::Math(text!(
            "msg-engine-root-index",
            "root index {index} is out of range",
            index
        ))
    })?;
    let root = base_ex.real_root(index).map_err(math)?;
    // `(real_root)^p` as a tree, so a large numerator `p` needs no i64.
    let power = ExprTree::Pow {
        base: Box::new(root.to_tree().map_err(math)?),
        exp: Box::new(ExprTree::Num {
            numer: exp.numer().to_string(),
            denom: "1".to_owned(),
        }),
    };
    let ex = ctx.from_tree(&power).simplify();
    from_ex(&ex)
}

// ---------------------------------------------------------------- numeric predicates

/// The `(base, exp)` of a well-formed `Pow` node.
fn pow_parts(expr: &Expr) -> Option<(&Expr, &Expr)> {
    if let Expr::Node(Head::Pow, args) = expr
        && let [base, exp] = args.as_slice()
    {
        return Some((base, exp));
    }
    None
}

/// A "numeric root of a negative number": a `Pow` node with no symbol leaf, a negative numeric
/// base and a non-integer rational exponent `p/q`. Returns the exponent's value. The exponent
/// is `Div(p, q)` as typed, or `Rational(p/q)` after a conversion round trip.
pub(crate) fn numeric_root(expr: &Expr) -> Option<BigRational> {
    let (base, exp) = pow_parts(expr)?;
    if has_symbol(expr) {
        return None;
    }
    let base = numeric_value(base)?;
    if base.numer().sign() != Sign::Minus {
        return None;
    }
    let exp = numeric_value(exp)?;
    if exp.is_integer() {
        return None;
    }
    Some(exp)
}

/// Whether `expr` has a `Sym` leaf (the constants `pi`, `e`, `i`, `inf`, `zoo`, `nan` included).
fn has_symbol(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Sym(_)))
}

/// The exact value of a literal number: an `Int`, `Rational` or `Decimal`, or a `Neg`, `Mul` or
/// `Div` of those (`-8`, `-1/8`, `1/3` as typed). A decimal past the power-of-ten cap has no
/// exact value ([`acas_expr::Decimal::value`]), so it is not a number here. `None` for anything
/// else. Shared with the list generators, which read a bound the same way
/// ([`super::lists`]).
pub(crate) fn numeric_value(expr: &Expr) -> Option<BigRational> {
    match expr {
        Expr::Int(n) => Some(BigRational::from_integer(n.clone())),
        Expr::Rational(q) => Some(q.clone()),
        Expr::Decimal(d) => d.value(),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [inner] => numeric_value(inner).map(|v| -v),
            _ => None,
        },
        Expr::Node(Head::Mul, factors) => factors
            .iter()
            .map(numeric_value)
            .try_fold(BigRational::from_integer(BigInt::from(1)), |acc, v| {
                Some(acc * v?)
            }),
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [a, b] => {
                let (x, y) = (numeric_value(a)?, numeric_value(b)?);
                if y.numer().sign() == Sign::NoSign {
                    None
                } else {
                    Some(x / y)
                }
            }
            _ => None,
        },
        _ => None,
    }
}

/// The exact value `q` as a literal expression: an `Int` when integral, else a `Rational`,
/// wrapped in `Neg` when negative (literals are ≥ 0 in normal form).
pub(crate) fn rational_literal(q: &BigRational) -> Expr {
    let negative = q.numer().sign() == Sign::Minus;
    let magnitude = if negative { -q } else { q.clone() };
    let literal = if magnitude.is_integer() {
        Expr::Int(magnitude.to_integer())
    } else {
        Expr::Rational(magnitude)
    };
    if negative { neg(literal) } else { literal }
}

// ---------------------------------------------------------------- sum with a quotient term

/// A simplified sum in the one free variable is put in the quotient-plus-remainder form given
/// when the sum, read as one reduced fraction, has a numerator and a denominator of the
/// same degree — a quotient plus a number, as `x/(x + 1) + 1 = (2x + 1)/(x + 1)`: the partial
/// fractions of the reduced fraction (`2 - 1/(x + 1)`). A sum whose fraction is proper keeps
/// its form, so `1/x + 1 = (x + 1)/x` comes back as `1/x + 1` unchanged, as does the expansion's
/// own result. Returns `None` when the simplified result is no such sum, so it stands as it is.
fn expand_quotient_sum(ctx: &Context, ex: &Ex, expr: &Expr) -> Option<Ex> {
    if !matches!(expr, Expr::Node(Head::Add, _)) {
        return None;
    }
    let var = ctx.symbol(single_var(&free_names(expr))?);
    let rational = ex.ratsimp();
    let (numer, denom) = rational.as_numer_denom();
    match (numer.degree(&var), denom.degree(&var)) {
        (Some(n), Some(d)) if d >= 1 && n == d => Some(rational.partial_fractions(&var)),
        _ => None,
    }
}
