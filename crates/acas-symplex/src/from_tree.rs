//! `symplex::tree::ExprTree` → our AST.
//!
//! The conversion is structural: it never simplifies or rewrites for presentation (that is the
//! presentation pass). Engine functions we have no head for keep every argument; variants we
//! cannot classify become `Opaque` nodes.

use acas_expr::build::{func, node, sym};
use acas_expr::names::{
    ATAN2, CATALAN_CONSTANT, EULER_GAMMA, PIECEWISE_FUNCTION, ROOT_OF, TRANSPOSE_FUNCTION,
    is_builtin_function,
};
use acas_expr::relation::is_condition;
use acas_expr::{Expr, Head, Name, has_free_variable};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::tree::ExprTree;

use crate::ConvertError;
use crate::present::flatten;
use crate::to_tree::{BESSELJ, BINOMIAL, BINOMIAL_HELD, LAMBERTW, PRODUCT_HELD, SUM_HELD};

/// Converts a symplex tree to an expression.
///
/// Fails only on malformed numbers (a numerator or denominator that is not an integer, or a zero
/// denominator).
pub fn from_tree(tree: &ExprTree) -> Result<Expr, ConvertError> {
    match tree {
        // Numbers, constants and symbols.
        ExprTree::Num { numer, denom } => number(numer, denom),
        ExprTree::Symbol { name } => Ok(sym(name)),
        ExprTree::Pi => Ok(sym("pi")),
        ExprTree::E => Ok(sym("e")),
        ExprTree::EulerGamma => Ok(sym(EULER_GAMMA)),
        ExprTree::Catalan => Ok(sym(CATALAN_CONSTANT)),
        ExprTree::GoldenRatio => Ok(golden_ratio()),
        ExprTree::ImaginaryUnit => Ok(sym("i")),
        ExprTree::Infinity => Ok(sym("inf")),
        ExprTree::NegInfinity => Ok(node(Head::Neg, vec![sym("inf")])),
        ExprTree::ComplexInfinity => Ok(sym("zoo")),
        ExprTree::NaN => Ok(sym("nan")),
        // Arithmetic and relations.
        ExprTree::Add { terms } => Ok(node(Head::Add, kids(terms)?)),
        ExprTree::Mul { factors } => Ok(node(Head::Mul, kids(factors)?)),
        ExprTree::Neg { inner } => Ok(node(Head::Neg, all(&[inner])?)),
        ExprTree::Pow { base, exp } => Ok(node(Head::Pow, all(&[base, exp])?)),
        ExprTree::Eq_ { lhs, rhs } => Ok(node(Head::Eq, all(&[lhs, rhs])?)),
        ExprTree::Ne { lhs, rhs } => Ok(node(Head::Ne, all(&[lhs, rhs])?)),
        ExprTree::Gt { lhs, rhs } => relation(Head::Gt, Head::Lt, lhs, rhs),
        ExprTree::Ge { lhs, rhs } => relation(Head::Ge, Head::Le, lhs, rhs),
        // Our named one-argument functions.
        ExprTree::Sqrt { arg } => func1("sqrt", arg),
        ExprTree::Exp { arg } => func1("exp", arg),
        ExprTree::Ln { arg } => func1("ln", arg),
        ExprTree::Abs { arg } => func1("abs", arg),
        ExprTree::Sign { arg } => func1("sign", arg),
        ExprTree::Floor { arg } => func1("floor", arg),
        ExprTree::Ceiling { arg } => func1("ceil", arg),
        ExprTree::Sin { arg } => func1("sin", arg),
        ExprTree::Cos { arg } => func1("cos", arg),
        ExprTree::Tan { arg } => func1("tan", arg),
        ExprTree::Asin { arg } => func1("asin", arg),
        ExprTree::Acos { arg } => func1("acos", arg),
        ExprTree::Atan { arg } => func1("atan", arg),
        ExprTree::Sinh { arg } => func1("sinh", arg),
        ExprTree::Cosh { arg } => func1("cosh", arg),
        ExprTree::Tanh { arg } => func1("tanh", arg),
        ExprTree::Asinh { arg } => func1("asinh", arg),
        ExprTree::Acosh { arg } => func1("acosh", arg),
        ExprTree::Atanh { arg } => func1("atanh", arg),
        ExprTree::Erf { arg } => func1("erf", arg),
        ExprTree::Gamma { arg } => func1("gamma", arg),
        ExprTree::Re { arg } => func1("re", arg),
        ExprTree::Im { arg } => func1("im", arg),
        ExprTree::Conjugate { arg } => func1("conj", arg),
        ExprTree::Arg { arg } => func1("phase", arg),
        ExprTree::Max { args } => Ok(func("max", kids(args)?)),
        ExprTree::Min { args } => Ok(func("min", kids(args)?)),
        // Engine functions keep the symplex variant name and every argument.
        ExprTree::Erfc { arg } => func1("Erfc", arg),
        ExprTree::LogGamma { arg } => func1("LogGamma", arg),
        ExprTree::Digamma { arg } => func1("Digamma", arg),
        ExprTree::LambertW { arg } => func1("LambertW", arg),
        ExprTree::Si { arg } => func1("Si", arg),
        ExprTree::Ci { arg } => func1("Ci", arg),
        ExprTree::Ei { arg } => func1("Ei", arg),
        ExprTree::Li { arg } => func1("Li", arg),
        ExprTree::Zeta { arg } => func1("Zeta", arg),
        ExprTree::Heaviside { arg } => func1("Heaviside", arg),
        ExprTree::DiracDelta { arg } => func1("DiracDelta", arg),
        ExprTree::Beta { a, b } => Ok(func("Beta", all(&[a, b])?)),
        ExprTree::Polygamma { n, arg } => Ok(func("Polygamma", all(&[n, arg])?)),
        ExprTree::Atan2 { y, x } => Ok(func(ATAN2, all(&[y, x])?)),
        ExprTree::KroneckerDelta { i, j } => Ok(func("KroneckerDelta", all(&[i, j])?)),
        ExprTree::RootOf { poly, var, index } => root_of(poly, var.as_deref(), index),
        ExprTree::Apply { name, args } => apply(name, args),
        // Calculus.
        ExprTree::Derivative { body, var } => {
            // A derivative of order one: `Diff [body, var, 1]` (nesting stays nested).
            let mut children = all(&[body, var])?;
            children.push(Expr::Int(BigInt::from(1)));
            Ok(node(Head::Diff, children))
        }
        ExprTree::Integral { body, var } => Ok(node(Head::Integral, all(&[body, var])?)),
        ExprTree::DefiniteIntegral {
            body,
            var,
            lower,
            upper,
        } => Ok(node(Head::Integral, all(&[body, var, lower, upper])?)),
        ExprTree::Limit { body, var, point } => Ok(node(Head::Limit, all(&[body, var, point])?)),
        ExprTree::Sum {
            body,
            var,
            lower,
            upper,
        } => Ok(node(Head::Sum, all(&[body, var, lower, upper])?)),
        ExprTree::Product_ {
            body,
            var,
            lower,
            upper,
        } => Ok(node(Head::Product, all(&[body, var, lower, upper])?)),
        ExprTree::Series {
            body,
            var,
            point,
            order,
        } => series(body, var, point, order),
        // Everything else keeps its variant name as an opaque node with its children.
        ExprTree::PhysicalConstant { value, .. } => Ok(opaque("PhysicalConstant", all(&[value])?)),
        ExprTree::BoolTrue => Ok(opaque("BoolTrue", Vec::new())),
        ExprTree::BoolFalse => Ok(opaque("BoolFalse", Vec::new())),
        ExprTree::And { args } => and_or(Head::And, "And", args),
        ExprTree::Or { args } => and_or(Head::Or, "Or", args),
        ExprTree::Not { arg } => Ok(opaque("Not", all(&[arg])?)),
        ExprTree::Piecewise { pieces } => piecewise(pieces),
        ExprTree::EmptySet => Ok(opaque("EmptySet", Vec::new())),
        ExprTree::UniversalSet => Ok(opaque("UniversalSet", Vec::new())),
        ExprTree::Interval { start, end, .. } => Ok(opaque("Interval", all(&[start, end])?)),
        ExprTree::FiniteSet { elements } => Ok(opaque("FiniteSet", kids(elements)?)),
        ExprTree::SetUnion { sets } => Ok(opaque("SetUnion", kids(sets)?)),
        ExprTree::SetIntersection { sets } => Ok(opaque("SetIntersection", kids(sets)?)),
        ExprTree::SetComplement { set, universe } => {
            Ok(opaque("SetComplement", all(&[set, universe])?))
        }
        ExprTree::LaplaceTransform { body, t, s } => {
            Ok(opaque("LaplaceTransform", all(&[body, t, s])?))
        }
        ExprTree::InverseLaplaceTransform { body, s, t } => {
            Ok(opaque("InverseLaplaceTransform", all(&[body, s, t])?))
        }
        ExprTree::Residue { body, var, point } => Ok(opaque("Residue", all(&[body, var, point])?)),
        ExprTree::DSolve { expr, func, var } => Ok(opaque("DSolve", all(&[expr, func, var])?)),
        ExprTree::RootSum { poly, body, sumvar } => {
            Ok(opaque("RootSum", all(&[poly, body, sumvar])?))
        }
        ExprTree::ConditionSet { var, condition } => {
            Ok(opaque("ConditionSet", all(&[var, condition])?))
        }
        ExprTree::Subs { body, var, point } => Ok(opaque("Subs", all(&[body, var, point])?)),
        ExprTree::ImageSet { var, body } => Ok(opaque("ImageSet", all(&[var, body])?)),
    }
}

/// A `Gt`/`Ge` relation (`gt` the greater head, `lt` the less one). The engine has no less-than
/// node, so a constant left side with a free variable on the right swaps the sides under `lt`:
/// the symbol-first reading restores the form a constant bound is typed in. Every other pair of
/// sides keeps `gt` as the engine has it.
fn relation(gt: Head, lt: Head, lhs: &ExprTree, rhs: &ExprTree) -> Result<Expr, ConvertError> {
    let lhs = from_tree(lhs)?;
    let rhs = from_tree(rhs)?;
    if !has_free_variable(&lhs) && has_free_variable(&rhs) {
        Ok(node(lt, vec![rhs, lhs]))
    } else {
        Ok(node(gt, vec![lhs, rhs]))
    }
}

/// A `Num` as a literal: an integer or a rational in lowest terms, negated when the value is
/// negative (literals are ≥ 0 in normal form).
fn number(numer: &str, denom: &str) -> Result<Expr, ConvertError> {
    let numer = numer.parse::<BigInt>().map_err(|_| {
        ConvertError::Malformed(format!("number numerator {numer:?} is not an integer"))
    })?;
    let denom = denom.parse::<BigInt>().map_err(|_| {
        ConvertError::Malformed(format!("number denominator {denom:?} is not an integer"))
    })?;
    if denom.sign() == Sign::NoSign {
        return Err(ConvertError::Malformed(
            "number denominator is zero".to_owned(),
        ));
    }
    // `new` reduces to lowest terms and makes the denominator positive.
    let value = BigRational::new(numer, denom);
    let negative = value.numer().sign() == Sign::Minus;
    let magnitude = if negative { -value } else { value };
    let literal = if magnitude.is_integer() {
        Expr::Int(magnitude.numer().clone())
    } else {
        Expr::Rational(magnitude)
    };
    Ok(if negative {
        node(Head::Neg, vec![literal])
    } else {
        literal
    })
}

/// `Series` with an exclusive integer order `n ≥ 1` is a Taylor polynomial of degree `n − 1`;
/// any other order stays opaque.
fn series(
    body: &ExprTree,
    var: &ExprTree,
    point: &ExprTree,
    order: &ExprTree,
) -> Result<Expr, ConvertError> {
    if let ExprTree::Num { numer, denom } = order
        && denom == "1"
        && let Ok(n) = numer.parse::<BigInt>()
        && n >= BigInt::from(1)
    {
        let mut children = all(&[body, var, point])?;
        children.push(Expr::Int(n - BigInt::from(1)));
        Ok(node(Head::Taylor, children))
    } else {
        Ok(opaque("Series", all(&[body, var, point, order])?))
    }
}

/// `RootOf(poly, index)`, or `RootOf(poly, var, index)` when the variable is present.
fn root_of(
    poly: &ExprTree,
    var: Option<&ExprTree>,
    index: &ExprTree,
) -> Result<Expr, ConvertError> {
    let mut trees = vec![poly];
    trees.extend(var);
    trees.push(index);
    Ok(func(ROOT_OF, all(&trees)?))
}

/// `Apply`: [`BINOMIAL`] is a `comb` call, `factorial` is a factorial node, `factorial2` the
/// double factorial node, a one-sided limit call (`limit_left` / `limit_right` with three
/// arguments, see [`crate::to_tree`]) a `Limit` node with its direction, a held sum or product
/// call ([`SUM_HELD`] / [`PRODUCT_HELD`] with four arguments, see [`crate::to_tree`]) a `Sum` /
/// `Product` node, a one-argument `transpose` application the transpose's own head, a built-in
/// name a function, anything else a call.
fn apply(name: &str, args: &[ExprTree]) -> Result<Expr, ConvertError> {
    if name == BINOMIAL_HELD {
        return Ok(node(Head::Call(Name::new(BINOMIAL)), kids(args)?));
    }
    // symplex's binomial node reads as an application of this name.
    if name == BINOMIAL && args.len() == 2 {
        return Ok(func("comb", all(&[&args[0], &args[1]])?));
    }
    if let Some(head) = factorial_head(name) {
        Ok(node(head, kids(args)?))
    } else if name == BESSELJ && args.len() == 2 {
        // The engine's Bessel function of the first kind reads back as `BesselJ`.
        Ok(func("BesselJ", kids(args)?))
    } else if name == LAMBERTW && args.len() == 2 {
        // A branch of the Lambert W function reads back as `LambertW`, like the principal one.
        Ok(func("LambertW", kids(args)?))
    } else if let Some(dir) = one_sided_limit(name)
        && args.len() == 3
    {
        let mut children = kids(args)?;
        children.push(sym(dir));
        Ok(node(Head::Limit, children))
    } else if let Some(head) = held_sum_or_product(name)
        && args.len() == 4
    {
        Ok(node(head, kids(args)?))
    } else if name == TRANSPOSE_FUNCTION && args.len() == 1 {
        Ok(node(Head::Transpose, kids(args)?))
    } else if is_builtin_function(name) {
        Ok(func(name, kids(args)?))
    } else {
        Ok(node(Head::Call(Name::new(name)), kids(args)?))
    }
}

/// The head of the factorial call `name` (`factorial` / `factorial2`), if it is one.
fn factorial_head(name: &str) -> Option<Head> {
    match name {
        "factorial" => Some(Head::Factorial),
        "factorial2" => Some(Head::DoubleFactorial),
        _ => None,
    }
}

/// The direction symbol of the one-sided limit call `name` (`limit_left` / `limit_right`), if it
/// is one.
fn one_sided_limit(name: &str) -> Option<&'static str> {
    match name {
        "limit_left" => Some("left"),
        "limit_right" => Some("right"),
        _ => None,
    }
}

/// The head of the held sum or product call `name` ([`SUM_HELD`] / [`PRODUCT_HELD`], see
/// [`crate::to_tree`]), if it is one.
fn held_sum_or_product(name: &str) -> Option<Head> {
    match name {
        SUM_HELD => Some(Head::Sum),
        PRODUCT_HELD => Some(Head::Product),
        _ => None,
    }
}

/// `Piecewise`: the `piecewise(v1, c1, …)` call when every condition converts to a condition
/// and a `true` condition belongs only to the last pair (it is the unpaired final `else`
/// value); otherwise the opaque node with every (value, condition) pair as a child, in order.
fn piecewise(pieces: &[(ExprTree, ExprTree)]) -> Result<Expr, ConvertError> {
    if let Some(call) = piecewise_call(pieces)? {
        return Ok(call);
    }
    let mut children = Vec::with_capacity(pieces.len() * 2);
    for (value, condition) in pieces {
        children.push(from_tree(value)?);
        children.push(from_tree(condition)?);
    }
    Ok(opaque("Piecewise", children))
}

/// The `piecewise(v1, c1, …)` call for `pieces`, or `None` when a pair has no call form: a
/// condition that is no condition, a `true` condition outside the last pair, or no pair
/// besides a lone `else`.
fn piecewise_call(pieces: &[(ExprTree, ExprTree)]) -> Result<Option<Expr>, ConvertError> {
    if pieces.is_empty() {
        return Ok(None);
    }
    let last = pieces.len() - 1;
    let mut children = Vec::with_capacity(pieces.len() * 2);
    for (i, (value, condition)) in pieces.iter().enumerate() {
        let value = from_tree(value)?;
        let is_else = i == last && matches!(condition, ExprTree::BoolTrue);
        let condition = from_tree(condition)?;
        if is_else {
            // The last pair's `true` condition is the unpaired final `else` value.
            children.push(value);
        } else if is_condition(&condition) {
            children.push(value);
            children.push(condition);
        } else {
            return Ok(None);
        }
    }
    // A lone `else` value is no piecewise.
    Ok((children.len() >= 2).then(|| func(PIECEWISE_FUNCTION, children)))
}

/// Converts child trees in order; errors propagate.
fn kids(trees: &[ExprTree]) -> Result<Vec<Expr>, ConvertError> {
    trees.iter().map(from_tree).collect()
}

/// Converts boxed child trees in order; errors propagate.
fn all(trees: &[&ExprTree]) -> Result<Vec<Expr>, ConvertError> {
    trees.iter().copied().map(from_tree).collect()
}

/// `Fn(name)[arg]`.
fn func1(name: &str, arg: &ExprTree) -> Result<Expr, ConvertError> {
    Ok(func(name, all(&[arg])?))
}

/// `Opaque(name)[children]`.
fn opaque(name: &str, children: Vec<Expr>) -> Expr {
    node(Head::Opaque(name.to_owned()), children)
}

/// An `And`/`Or` tree: the `Head::And`/`Head::Or` node with every argument converted and the
/// same-head children flattened in, when every argument converts to a condition; otherwise the
/// opaque node with the variant name.
fn and_or(head: Head, name: &str, args: &[ExprTree]) -> Result<Expr, ConvertError> {
    let converted = kids(args)?;
    if !converted.iter().all(is_condition) {
        return Ok(opaque(name, converted));
    }
    let flat = flatten(converted, &head);
    Ok(Expr::Node(head, flat))
}

/// The golden ratio, which has no name here, as `(1 + sqrt(5))/2`.
fn golden_ratio() -> Expr {
    let root = func("sqrt", vec![Expr::Int(BigInt::from(5))]);
    node(
        Head::Div,
        vec![
            node(Head::Add, vec![Expr::Int(BigInt::from(1)), root]),
            Expr::Int(BigInt::from(2)),
        ],
    )
}
