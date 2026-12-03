//! `symplex::tree::ExprTree` → our AST (implementation-plan P2.4; S1 §2, L111).
//!
//! The conversion is structural: it never simplifies or rewrites for presentation (that is the
//! presentation pass, P2.5). Engine functions we have no head for keep every argument; variants we
//! cannot classify become `Opaque` nodes.

use acas_expr::names::BUILTIN_FUNCTIONS;
use acas_expr::{Expr, Head, Name};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::tree::ExprTree;

use crate::ConvertError;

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
        ExprTree::ImaginaryUnit => Ok(sym("i")),
        ExprTree::Infinity => Ok(sym("inf")),
        ExprTree::NegInfinity => Ok(node(Head::Neg, vec![sym("inf")])),
        // Arithmetic and relations, exactly as they are.
        ExprTree::Add { terms } => Ok(node(Head::Add, kids(terms)?)),
        ExprTree::Mul { factors } => Ok(node(Head::Mul, kids(factors)?)),
        ExprTree::Neg { inner } => Ok(node(Head::Neg, vec![from_tree(inner)?])),
        ExprTree::Pow { base, exp } => Ok(node(Head::Pow, vec![from_tree(base)?, from_tree(exp)?])),
        ExprTree::Eq_ { lhs, rhs } => relation(Head::Eq, lhs, rhs),
        ExprTree::Ne { lhs, rhs } => relation(Head::Ne, lhs, rhs),
        ExprTree::Gt { lhs, rhs } => relation(Head::Gt, lhs, rhs),
        ExprTree::Ge { lhs, rhs } => relation(Head::Ge, lhs, rhs),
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
        ExprTree::Re { arg } => func1("Re", arg),
        ExprTree::Im { arg } => func1("Im", arg),
        ExprTree::Conjugate { arg } => func1("Conjugate", arg),
        ExprTree::Arg { arg } => func1("Arg", arg),
        ExprTree::Heaviside { arg } => func1("Heaviside", arg),
        ExprTree::DiracDelta { arg } => func1("DiracDelta", arg),
        ExprTree::Beta { a, b } => Ok(func("Beta", vec![from_tree(a)?, from_tree(b)?])),
        ExprTree::Polygamma { n, arg } => {
            Ok(func("Polygamma", vec![from_tree(n)?, from_tree(arg)?]))
        }
        ExprTree::Atan2 { y, x } => Ok(func("Atan2", vec![from_tree(y)?, from_tree(x)?])),
        ExprTree::KroneckerDelta { i, j } => {
            Ok(func("KroneckerDelta", vec![from_tree(i)?, from_tree(j)?]))
        }
        ExprTree::RootOf { poly, var, index } => root_of(poly, var.as_deref(), index),
        ExprTree::Apply { name, args } => apply(name, args),
        // Calculus.
        ExprTree::Derivative { body, var } => derivative(body, var),
        ExprTree::Integral { body, var } => Ok(node(
            Head::Integral,
            vec![from_tree(body)?, from_tree(var)?],
        )),
        ExprTree::DefiniteIntegral {
            body,
            var,
            lower,
            upper,
        } => Ok(node(
            Head::Integral,
            vec![
                from_tree(body)?,
                from_tree(var)?,
                from_tree(lower)?,
                from_tree(upper)?,
            ],
        )),
        ExprTree::Limit { body, var, point } => Ok(node(
            Head::Limit,
            vec![from_tree(body)?, from_tree(var)?, from_tree(point)?],
        )),
        ExprTree::Sum {
            body,
            var,
            lower,
            upper,
        } => Ok(node(
            Head::Sum,
            vec![
                from_tree(body)?,
                from_tree(var)?,
                from_tree(lower)?,
                from_tree(upper)?,
            ],
        )),
        ExprTree::Product_ {
            body,
            var,
            lower,
            upper,
        } => Ok(node(
            Head::Product,
            vec![
                from_tree(body)?,
                from_tree(var)?,
                from_tree(lower)?,
                from_tree(upper)?,
            ],
        )),
        ExprTree::Series {
            body,
            var,
            point,
            order,
        } => series(body, var, point, order),
        // Everything else keeps its variant name as an opaque node with its children.
        ExprTree::EulerGamma => Ok(opaque("EulerGamma", Vec::new())),
        ExprTree::Catalan => Ok(opaque("Catalan", Vec::new())),
        ExprTree::GoldenRatio => Ok(opaque("GoldenRatio", Vec::new())),
        ExprTree::PhysicalConstant { value, .. } => {
            Ok(opaque("PhysicalConstant", vec![from_tree(value)?]))
        }
        ExprTree::ComplexInfinity => Ok(opaque("ComplexInfinity", Vec::new())),
        ExprTree::NaN => Ok(opaque("NaN", Vec::new())),
        ExprTree::BoolTrue => Ok(opaque("BoolTrue", Vec::new())),
        ExprTree::BoolFalse => Ok(opaque("BoolFalse", Vec::new())),
        ExprTree::And { args } => Ok(opaque("And", kids(args)?)),
        ExprTree::Or { args } => Ok(opaque("Or", kids(args)?)),
        ExprTree::Not { arg } => Ok(opaque("Not", vec![from_tree(arg)?])),
        ExprTree::Piecewise { pieces } => piecewise(pieces),
        ExprTree::EmptySet => Ok(opaque("EmptySet", Vec::new())),
        ExprTree::UniversalSet => Ok(opaque("UniversalSet", Vec::new())),
        ExprTree::Interval { start, end, .. } => {
            Ok(opaque("Interval", vec![from_tree(start)?, from_tree(end)?]))
        }
        ExprTree::FiniteSet { elements } => Ok(opaque("FiniteSet", kids(elements)?)),
        ExprTree::SetUnion { sets } => Ok(opaque("SetUnion", kids(sets)?)),
        ExprTree::SetIntersection { sets } => Ok(opaque("SetIntersection", kids(sets)?)),
        ExprTree::SetComplement { set, universe } => Ok(opaque(
            "SetComplement",
            vec![from_tree(set)?, from_tree(universe)?],
        )),
        ExprTree::LaplaceTransform { body, t, s } => Ok(opaque(
            "LaplaceTransform",
            vec![from_tree(body)?, from_tree(t)?, from_tree(s)?],
        )),
        ExprTree::InverseLaplaceTransform { body, s, t } => Ok(opaque(
            "InverseLaplaceTransform",
            vec![from_tree(body)?, from_tree(s)?, from_tree(t)?],
        )),
        ExprTree::Residue { body, var, point } => Ok(opaque(
            "Residue",
            vec![from_tree(body)?, from_tree(var)?, from_tree(point)?],
        )),
        ExprTree::DSolve { expr, func, var } => Ok(opaque(
            "DSolve",
            vec![from_tree(expr)?, from_tree(func)?, from_tree(var)?],
        )),
        ExprTree::RootSum { poly, body, sumvar } => Ok(opaque(
            "RootSum",
            vec![from_tree(poly)?, from_tree(body)?, from_tree(sumvar)?],
        )),
        ExprTree::ConditionSet { var, condition } => Ok(opaque(
            "ConditionSet",
            vec![from_tree(var)?, from_tree(condition)?],
        )),
        ExprTree::Subs { body, var, point } => Ok(opaque(
            "Subs",
            vec![from_tree(body)?, from_tree(var)?, from_tree(point)?],
        )),
        ExprTree::ImageSet { var, body } => {
            Ok(opaque("ImageSet", vec![from_tree(var)?, from_tree(body)?]))
        }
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

/// A binary relation `lhs <head> rhs`.
fn relation(head: Head, lhs: &ExprTree, rhs: &ExprTree) -> Result<Expr, ConvertError> {
    Ok(node(head, vec![from_tree(lhs)?, from_tree(rhs)?]))
}

/// `Derivative` is a derivative of order one: `Diff [body, var, 1]` (nesting stays nested).
fn derivative(body: &ExprTree, var: &ExprTree) -> Result<Expr, ConvertError> {
    Ok(node(
        Head::Diff,
        vec![
            from_tree(body)?,
            from_tree(var)?,
            Expr::Int(BigInt::from(1)),
        ],
    ))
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
        let degree = Expr::Int(n - BigInt::from(1));
        Ok(node(
            Head::Taylor,
            vec![from_tree(body)?, from_tree(var)?, from_tree(point)?, degree],
        ))
    } else {
        Ok(opaque(
            "Series",
            vec![
                from_tree(body)?,
                from_tree(var)?,
                from_tree(point)?,
                from_tree(order)?,
            ],
        ))
    }
}

/// `RootOf(poly, index)`, or `RootOf(poly, var, index)` when the variable is present.
fn root_of(
    poly: &ExprTree,
    var: Option<&ExprTree>,
    index: &ExprTree,
) -> Result<Expr, ConvertError> {
    let mut children = vec![from_tree(poly)?];
    if let Some(var) = var {
        children.push(from_tree(var)?);
    }
    children.push(from_tree(index)?);
    Ok(func("RootOf", children))
}

/// `Apply`: `factorial` is a factorial node, a built-in name a function, anything else a call.
fn apply(name: &str, args: &[ExprTree]) -> Result<Expr, ConvertError> {
    if name == "factorial" {
        Ok(node(Head::Factorial, kids(args)?))
    } else if BUILTIN_FUNCTIONS.contains(&name) {
        Ok(func(name, kids(args)?))
    } else {
        Ok(node(Head::Call(Name::new(name)), kids(args)?))
    }
}

/// `Piecewise`: every (value, condition) pair as a child, in order.
fn piecewise(pieces: &[(ExprTree, ExprTree)]) -> Result<Expr, ConvertError> {
    let mut children = Vec::with_capacity(pieces.len() * 2);
    for (value, condition) in pieces {
        children.push(from_tree(value)?);
        children.push(from_tree(condition)?);
    }
    Ok(opaque("Piecewise", children))
}

/// Converts child trees in order; errors propagate.
fn kids(trees: &[ExprTree]) -> Result<Vec<Expr>, ConvertError> {
    trees.iter().map(from_tree).collect()
}

/// `Node(head, children)`.
fn node(head: Head, children: Vec<Expr>) -> Expr {
    Expr::Node(head, children)
}

/// `Fn(name)[children]`.
fn func(name: &str, children: Vec<Expr>) -> Expr {
    node(Head::Fn(Name::new(name)), children)
}

/// `Fn(name)[arg]`.
fn func1(name: &str, arg: &ExprTree) -> Result<Expr, ConvertError> {
    Ok(func(name, vec![from_tree(arg)?]))
}

/// `Opaque(name)[children]`.
fn opaque(name: &str, children: Vec<Expr>) -> Expr {
    node(Head::Opaque(name.to_owned()), children)
}

/// A plain symbol.
fn sym(name: &str) -> Expr {
    Expr::Sym(Name::new(name))
}
