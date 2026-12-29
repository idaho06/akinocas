//! Simplify.

use std::collections::BTreeSet;

use acas_engine::{
    Branch, Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, LogMode, OpKind,
    SimplifyOptions, TrigMode,
};
use acas_expr::build::{add, int, mul, neg, sym};
use acas_expr::{Expr, Head, Name};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::context::Context;
use symplex::prelude::Ex;
use symplex::tree::ExprTree;

use crate::context::{
    all_names, declare, declared_context, declared_in_request, free_names, from_ex, math,
    new_context, single_var, to_ex,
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
) -> Result<(Expr, Option<String>), EngineError> {
    let (result, warnings) = simplify_collect(expr, options, settings)?;
    Ok((result, joined_warnings(&warnings)))
}

/// [`simplify`], with the walk's warnings unjoined: each text the walk collected, in the order
/// it arose, duplicates included — the callers merge them (see [`joined_warnings`]).
pub(crate) fn simplify_collect(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<(Expr, Vec<String>), EngineError> {
    let mut warnings = Vec::new();
    let walked = walk(expr, settings, &mut warnings)?;
    let result = super::per_side(&walked, |e| simplify_one(e, options, settings))?;
    Ok((result, warnings))
}

/// A Simplify request's output: [`simplify`]'s one result and its warning, no note.
pub(crate) fn run(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> EngineResponse {
    let (result, warning) = simplify(expr, options, settings)?;
    Ok(EngineOutput {
        results: vec![result],
        note: None,
        warning,
    })
}

/// The distinct warning texts collected during the walk, joined by `"; "`; `None` when the
/// walk collected none, so two fallbacks in one expression warn once.
pub(crate) fn joined_warnings(warnings: &[String]) -> Option<String> {
    let mut seen = BTreeSet::new();
    let distinct: Vec<&str> = warnings
        .iter()
        .map(String::as_str)
        .filter(|warning| seen.insert(*warning))
        .collect();
    (!distinct.is_empty()).then(|| distinct.join("; "))
}

/// The given optional warnings joined into one (see [`joined_warnings`]): an answer that
/// carries a warning from each of several checks; `None` when all are `None`.
pub(crate) fn joined_options(warnings: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    joined_warnings(&warnings.into_iter().flatten().collect::<Vec<_>>())
}

/// Walks `expr` bottom-up (children first), running on every node the calculus pass, then —
/// for a binder node — the integer evaluation of its value, then the matrix pass, then the
/// integer pass. The calculus pass collects its warnings in `warnings`. A sum/product whose
/// body holds a generic matrix call over the index is decided before the walk descends into
/// the body, which would evaluate the call once for general index values (see
/// [`super::calculus::index_call`]).
fn walk(
    expr: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<String>,
) -> Result<Expr, EngineError> {
    if let Some(decided) = super::calculus::index_call(expr, settings) {
        return match decided {
            super::calculus::IndexCall::Held => Ok(expr.clone()),
            super::calculus::IndexCall::Terms { terms, is_sum } => {
                let mut evaluated = Vec::with_capacity(terms.len());
                for term in &terms {
                    evaluated.push(walk(term, settings, warnings)?);
                }
                let combined = if is_sum {
                    add(evaluated)
                } else {
                    mul(evaluated)
                };
                passes(combined, true, settings, warnings)
            }
        };
    }
    let Expr::Node(head, children) = expr else {
        return Ok(expr.clone());
    };
    let children = children
        .iter()
        .map(|child| walk(child, settings, warnings))
        .collect::<Result<Vec<_>, _>>()?;
    passes(
        Expr::Node(head.clone(), children),
        head.is_binder(),
        settings,
        warnings,
    )
}

/// The per-node passes of [`walk`] on a node whose children are already walked: the calculus
/// pass, then — for a binder node — the integer evaluation of its value (a binder's value can
/// hold integer calls anywhere below its top node, such as the terms of a sum), then the
/// matrix pass, then the integer pass.
fn passes(
    node: Expr,
    binder: bool,
    settings: &EvalSettings,
    warnings: &mut Vec<String>,
) -> Result<Expr, EngineError> {
    let node = super::calculus::eval(node, settings, warnings)?;
    let node = if binder {
        super::integers::evaluate(&node, settings).unwrap_or(node)
    } else {
        node
    };
    let node = super::matrix::eval(node, settings)?;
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
    super::piecewise::map_held(expr, settings, &|e| simplify_pipeline(e, options, settings))
}

/// The symplex pipeline of [`simplify_one`], for a part with no vector or matrix below it and
/// no held `piecewise` (see [`super::piecewise::map_held`]): the Branch rewrite of numeric
/// roots, then for `Branch::Any` the force-denesting of powers (see [`force_denest`]), then
/// the evaluation of the positive integer powers of numeric complex bases (see
/// [`eval_complex_powers`]), the rectangular form of complex quotients and of `abs` (see
/// [`super::complex::rectangular`]), then — in the main context — the conversion (see
/// [`to_ex`]), `simplify()`, the half-turn reduction of an integer multiple of pi inside a trig
/// argument (see [`super::trig::reduce_half_turns`], simplified once more when it reduces
/// something), the radical evaluation of the angle functions at special denominators (see
/// [`super::trig::evaluate_special_angles`], simplified once more when it evaluates something),
/// the Trigonometry step, the Logarithm step, the rational pass (see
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
/// stays); Collect is `log_combine().simplify()`.
fn simplify_pipeline(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    // The BesselJ rewrites run first: a half-integer order becomes its elementary form and a
    // negative whole order reflects, so the engine simplifies the rewritten terms and like
    // terms combine (the derivative of `BesselJ(0, x)` arrives as `(J_{-1} - J_1)/2`).
    let positive = super::bessel::PositiveHalfOrders::Elementary;
    let expr = &*super::bessel::rewrite(expr, positive);
    let rewritten = branch_rewrite(expr, options.branch)?;
    let rewritten = match options.branch {
        Branch::Any => force_denest(&rewritten, settings)?,
        _ => rewritten,
    };
    // The complex-power rewrite is skipped when there is no `Pow` node, so the tree is not
    // rebuilt for nothing.
    let rewritten = if rewritten.any(|node| matches!(node, Expr::Node(Head::Pow, _))) {
        eval_complex_powers(&rewritten)
    } else {
        rewritten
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
    let index = u32::try_from(exp.denom())
        .map_err(|_| EngineError::Math(format!("root index {} is out of range", exp.denom())))?;
    let root = base_ex.real_root(index).map_err(math)?;
    // `(real_root)^p` as a tree, so a large numerator `p` needs no i64.
    let power = ExprTree::Pow {
        base: Box::new(root.to_tree()),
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

// ---------------------------------------------------------------- numeric complex powers

/// The largest exponent of a numeric complex power that is evaluated exactly: symplex's own
/// evaluation of `(1 + i)^n` stops where its size heuristic prefers the unexpanded power, so
/// the value is computed here instead.
const MAX_COMPLEX_POWER: u64 = 1000;

/// Evaluates every `Pow` node whose base is a numeric complex number and whose exponent is a
/// positive integer of at most [`MAX_COMPLEX_POWER`], bottom-up, with exact rational complex
/// arithmetic: `(1 + i)^5` → `-4 - 4*i`. Anything else keeps its node.
fn eval_complex_powers(expr: &Expr) -> Expr {
    expr.map_bottom_up(|node| {
        // Only a `Pow` node is evaluated — as the complex value `complex_value` computes
        // for it — any other node keeps its shape.
        if let Expr::Node(Head::Pow, _) = &node
            && let Some((re, im)) = complex_value(&node)
        {
            return complex_expr(re, im);
        }
        node
    })
}

/// The exponent of a numeric complex power as a `u64`: a positive integer of at most
/// [`MAX_COMPLEX_POWER`]; `None` for anything else.
fn complex_exponent(exp: &Expr) -> Option<u64> {
    let exp = numeric_value(exp)?;
    if !exp.is_integer() || exp.numer().sign() != Sign::Plus {
        return None;
    }
    let n = u64::try_from(exp.numer()).ok()?;
    (n <= MAX_COMPLEX_POWER).then_some(n)
}

/// The exact value of a numeric complex expression as `(re, im)`: a number literal (its real
/// value, see [`numeric_value`]), the imaginary unit `i`, and `Neg`, `Add`, `Mul`, `Div` and
/// positive integer powers of those. `None` for anything else — a free variable, `pi`, `e`,
/// `inf`, `zoo`, `nan`, a function call, a non-integer power — so those expressions keep their
/// nodes.
fn complex_value(expr: &Expr) -> Option<(BigRational, BigRational)> {
    let zero = || BigRational::from_integer(BigInt::from(0));
    let one = || BigRational::from_integer(BigInt::from(1));
    if let Some(re) = numeric_value(expr) {
        return Some((re, zero()));
    }
    match expr {
        Expr::Sym(name) if name.as_str() == "i" => Some((zero(), one())),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [inner] => complex_value(inner).map(|(re, im)| (-re, -im)),
            _ => None,
        },
        Expr::Node(Head::Add, terms) => {
            terms
                .iter()
                .map(complex_value)
                .try_fold((zero(), zero()), |(ar, ai), v| {
                    let (re, im) = v?;
                    Some((ar + re, ai + im))
                })
        }
        Expr::Node(Head::Mul, factors) => {
            factors
                .iter()
                .map(complex_value)
                .try_fold((one(), zero()), |(ar, ai), v| {
                    let (re, im) = v?;
                    Some(complex_mul(&ar, &ai, &re, &im))
                })
        }
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [a, b] => {
                let (ar, ai) = complex_value(a)?;
                let (br, bi) = complex_value(b)?;
                let denom = &br * &br + &bi * &bi;
                if denom.numer().sign() == Sign::NoSign {
                    None
                } else {
                    Some((
                        (&ar * &br + &ai * &bi) / &denom,
                        (&ai * &br - &ar * &bi) / &denom,
                    ))
                }
            }
            _ => None,
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] => {
                let n = complex_exponent(exp)?;
                let (re, im) = complex_value(base)?;
                Some(complex_pow(re, im, n))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The product `(ar + ai·i)·(br + bi·i)`.
fn complex_mul(
    ar: &BigRational,
    ai: &BigRational,
    br: &BigRational,
    bi: &BigRational,
) -> (BigRational, BigRational) {
    (ar * br - ai * bi, ar * bi + ai * br)
}

/// `(re + im·i)^n` for a positive `n` of at most [`MAX_COMPLEX_POWER`], by repeated squaring.
fn complex_pow(re: BigRational, im: BigRational, n: u64) -> (BigRational, BigRational) {
    let mut acc = (
        BigRational::from_integer(BigInt::from(1)),
        BigRational::from_integer(BigInt::from(0)),
    );
    let mut factor = (re, im);
    let mut n = n;
    while n > 0 {
        if n & 1 == 1 {
            acc = complex_mul(&acc.0, &acc.1, &factor.0, &factor.1);
        }
        n >>= 1;
        if n > 0 {
            factor = complex_mul(&factor.0, &factor.1, &factor.0, &factor.1);
        }
    }
    acc
}

/// The expression `re + im·i`, with a zero part dropped: a lone `Int 0` when both are zero.
fn complex_expr(re: BigRational, im: BigRational) -> Expr {
    let real = rational_expr(re);
    let imag = rational_expr(im).map(|coefficient| mul(vec![coefficient, sym("i")]));
    match (real, imag) {
        (Some(real), Some(imag)) => add(vec![real, imag]),
        (Some(real), None) => real,
        (None, Some(imag)) => imag,
        (None, None) => int(0),
    }
}

/// A non-zero rational as a literal expression (see [`rational_literal`]); `None` for zero.
fn rational_expr(q: BigRational) -> Option<Expr> {
    (q.numer().sign() != Sign::NoSign).then(|| rational_literal(&q))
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
