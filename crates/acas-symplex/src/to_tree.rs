//! Our AST → `symplex::tree::ExprTree`.

use acas_expr::names::{
    ATAN2, CATALAN_CONSTANT, EULER_GAMMA, ROOT_OF, TRANSPOSE_FUNCTION, is_piecewise_function,
};
use acas_expr::{Decimal, Expr, Head, Name, free_variable_names};
use acas_i18n::Text;
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::tree::ExprTree;

use crate::ops::simplify::numeric_value;

/// Why an expression could not be converted.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    /// The expression is valid but symplex's tree cannot hold it (definitions, vectors and
    /// matrices, opaque nodes, symbolic derivative orders).
    #[error("unsupported by the engine: {0}")]
    Unsupported(Text),
    /// The tree breaks the AST's normal form (for example a wrong number of children).
    #[error("malformed expression: {0}")]
    Malformed(String),
}

/// The highest derivative order the engine accepts:
/// one cap, not `u32::MAX` nested `Derivative` nodes.
pub(crate) const MAX_DIFF_ORDER: u32 = 1000;

/// The refusal message for a derivative order above [`MAX_DIFF_ORDER`]: the same
/// whether the order just misses the cap or does not fit a `u32` at all.
pub(crate) fn order_above_cap_message() -> Text {
    let max = MAX_DIFF_ORDER;
    text!("msg-engine-diff-cap", "derivative order above {max}", max)
}

/// The call name a held `Sum` node becomes when its index is not a symbol (see
/// [`sum_or_product`]); [`crate::from_tree`] reads the name back.
pub(crate) const SUM_HELD: &str = "sum_held";

/// The call name a held `Product` node becomes; see [`SUM_HELD`].
pub(crate) const PRODUCT_HELD: &str = "product_held";

/// The application name symplex rebuilds as its binomial node. An application of this name
/// that is not a built-in call is the user's own, and carries [`BINOMIAL_HELD`] instead.
pub(crate) const BINOMIAL: &str = "binomial";

/// The name a user's call named [`BINOMIAL`] carries, one no input spells; see [`SUM_HELD`].
pub(crate) const BINOMIAL_HELD: &str = "@binomial";

/// The application name symplex gives the engine's `BesselJ` of two arguments;
/// [`crate::from_tree`] reads an application of it back as `BesselJ`.
pub(crate) const BESSELJ: &str = "besselj";

/// The application name symplex gives a branch of the engine's `LambertW`;
/// [`crate::from_tree`] reads an application of it back as `LambertW`, like the principal
/// branch's own node.
pub(crate) const LAMBERTW: &str = "lambertw";

/// Converts an expression to a symplex tree.
pub fn to_tree(expr: &Expr) -> Result<ExprTree, ConvertError> {
    to_tree_in(expr, &[])
}

/// Converts an expression to a symplex tree, with `indices` the names of the enclosing
/// sum/product indices whose binders have numeric limits (see [`sum_or_product`]): a `comb`
/// call whose only free variables are these stays unknown to symplex, which computes its
/// binomial without a size limit.
pub(crate) fn to_tree_in(expr: &Expr, indices: &[&str]) -> Result<ExprTree, ConvertError> {
    match expr {
        Expr::Int(n) => Ok(num(n, 1)),
        Expr::Rational(q) => Ok(rational_tree(q)),
        Expr::Decimal(d) => {
            let value = d.value().ok_or_else(|| {
                let max = Decimal::MAX_EXP10;
                ConvertError::Unsupported(text!(
                    "msg-engine-number-too-large",
                    "number too large: the power of ten is limited to ±{max}",
                    max
                ))
            })?;
            Ok(rational_tree(&value))
        }
        Expr::Sym(name) => Ok(symbol(name.as_str())),
        Expr::Node(head, children) => node(head, children, indices),
    }
}

/// A `Num` node from a numerator and a denominator.
fn num(numer: impl ToString, denom: impl ToString) -> ExprTree {
    ExprTree::Num {
        numer: numer.to_string(),
        denom: denom.to_string(),
    }
}

/// A `Num` node from an exact rational (already in lowest terms, denominator > 0).
fn rational_tree(q: &BigRational) -> ExprTree {
    num(q.numer(), q.denom())
}

/// A constant or a plain symbol.
fn symbol(name: &str) -> ExprTree {
    match name {
        "pi" => ExprTree::Pi,
        "e" => ExprTree::E,
        EULER_GAMMA => ExprTree::EulerGamma,
        CATALAN_CONSTANT => ExprTree::Catalan,
        "i" => ExprTree::ImaginaryUnit,
        "inf" => ExprTree::Infinity,
        "zoo" => ExprTree::ComplexInfinity,
        "nan" => ExprTree::NaN,
        _ => ExprTree::Symbol {
            name: name.to_owned(),
        },
    }
}

/// Boxes a tree.
fn bx(t: ExprTree) -> Box<ExprTree> {
    Box::new(t)
}

/// Converts every child; errors propagate.
fn children_trees(children: &[Expr], indices: &[&str]) -> Result<Vec<ExprTree>, ConvertError> {
    children
        .iter()
        .map(|child| to_tree_in(child, indices))
        .collect()
}

/// A malformed-arity error naming the head and the count found.
fn malformed(head: &Head, found: usize, expected: &str) -> ConvertError {
    ConvertError::Malformed(format!("{head:?} expects {expected} children, got {found}"))
}

/// Converts exactly `N` children into an array, or reports a malformed arity.
fn args<const N: usize>(
    head: &Head,
    children: &[Expr],
    indices: &[&str],
) -> Result<[ExprTree; N], ConvertError> {
    if children.len() != N {
        return Err(malformed(head, children.len(), &N.to_string()));
    }
    let converted: Vec<ExprTree> = children_trees(children, indices)?;
    converted
        .try_into()
        .map_err(|_| malformed(head, children.len(), &N.to_string()))
}

/// Converts the first `N` of exactly `N + 1` children; the last child is returned unconverted
/// so the caller can inspect it (for example a literal integer order) before converting.
fn args_with_last<'a, const N: usize>(
    head: &Head,
    children: &'a [Expr],
    indices: &[&str],
) -> Result<([ExprTree; N], &'a Expr), ConvertError> {
    let [prefix @ .., last] = children else {
        return Err(malformed(head, children.len(), &(N + 1).to_string()));
    };
    if prefix.len() != N {
        return Err(malformed(head, children.len(), &(N + 1).to_string()));
    }
    Ok((args::<N>(head, prefix, indices)?, last))
}

/// Converts a `Node` by its head.
fn node(head: &Head, children: &[Expr], indices: &[&str]) -> Result<ExprTree, ConvertError> {
    match head {
        Head::Add => Ok(ExprTree::Add {
            terms: children_trees(children, indices)?,
        }),
        Head::Mul => Ok(ExprTree::Mul {
            factors: children_trees(children, indices)?,
        }),
        Head::Neg => {
            let [a] = args::<1>(head, children, indices)?;
            Ok(ExprTree::Neg { inner: bx(a) })
        }
        Head::Pow => {
            let [base, exp] = args::<2>(head, children, indices)?;
            Ok(ExprTree::Pow {
                base: bx(base),
                exp: bx(exp),
            })
        }
        Head::Div => {
            let [a, b] = args::<2>(head, children, indices)?;
            Ok(ExprTree::Mul {
                factors: vec![
                    a,
                    ExprTree::Pow {
                        base: bx(b),
                        exp: bx(num(-1, 1)),
                    },
                ],
            })
        }
        // The engine has no node for a postfix mark, only its library functions.
        Head::Factorial => unary_call("factorial", head, children, indices),
        Head::DoubleFactorial => unary_call("factorial2", head, children, indices),
        Head::Eq | Head::Ne | Head::Gt | Head::Ge | Head::Lt | Head::Le => {
            relation(head, children, indices)
        }
        Head::And => Ok(ExprTree::And {
            args: children_trees(children, indices)?,
        }),
        Head::Or => Ok(ExprTree::Or {
            args: children_trees(children, indices)?,
        }),
        // A chain is mapped over its parts by the operations, so it never reaches the engine.
        Head::Chain(_) => Err(ConvertError::Unsupported(text!(
            "msg-engine-tree-chain",
            "chained relations have no symplex tree"
        ))),
        Head::Define => Err(ConvertError::Unsupported(text!(
            "msg-engine-tree-definition",
            "definitions have no symplex tree"
        ))),
        // A declaration feeds the assumptions; it has
        // no value to compute, so it has no symplex tree.
        Head::Declare => Err(ConvertError::Unsupported(text!(
            "msg-engine-tree-declaration",
            "declarations have no symplex tree"
        ))),
        Head::Fn(name) => fn_node(name, children, indices),
        // The transpose has its own head; the engine carries it as an application of
        // [`TRANSPOSE_FUNCTION`], exactly as an `Fn` of that name was carried before.
        Head::Transpose => fn_node(&Name::new(TRANSPOSE_FUNCTION), children, indices),
        Head::Call(name) => {
            if let Some(tree) = engine_node(name.as_str(), children, indices)? {
                return Ok(tree);
            }
            Ok(ExprTree::Apply {
                name: match name.as_str() {
                    BINOMIAL => BINOMIAL_HELD,
                    other => other,
                }
                .to_owned(),
                args: children_trees(children, indices)?,
            })
        }
        Head::Vector => Err(ConvertError::Unsupported(text!(
            "msg-engine-vector-here",
            "a vector cannot be used here"
        ))),
        Head::Matrix => Err(ConvertError::Unsupported(text!(
            "msg-engine-matrix-here",
            "a matrix cannot be used here"
        ))),
        Head::Diff => derivative(children, indices),
        Head::Integral => integral(children, indices),
        Head::Limit => limit(children, indices),
        Head::Sum | Head::Product => sum_or_product(head, children, indices),
        Head::Taylor => taylor(children, indices),
        Head::Opaque(name) => {
            let name = format!("{name:?}");
            Err(ConvertError::Unsupported(text!(
                "msg-engine-tree-opaque",
                "opaque node {name} has no symplex tree",
                name
            )))
        }
    }
}

/// A binary relation; symplex has no Lt/Le, so those swap sides (a < b is b > a, a ≤ b is b ≥ a).
fn relation(head: &Head, children: &[Expr], indices: &[&str]) -> Result<ExprTree, ConvertError> {
    let [a, b] = args::<2>(head, children, indices)?;
    let (a, b) = (bx(a), bx(b));
    Ok(match head {
        Head::Eq => ExprTree::Eq_ { lhs: a, rhs: b },
        Head::Ne => ExprTree::Ne { lhs: a, rhs: b },
        Head::Gt => ExprTree::Gt { lhs: a, rhs: b },
        Head::Lt => ExprTree::Gt { lhs: b, rhs: a },
        Head::Ge => ExprTree::Ge { lhs: a, rhs: b },
        Head::Le => ExprTree::Ge { lhs: b, rhs: a },
        _ => unreachable!("`relation` is called only for relation heads"),
    })
}

/// A unary node as an application of the engine's library function `name`.
fn unary_call(
    name: &str,
    head: &Head,
    children: &[Expr],
    indices: &[&str],
) -> Result<ExprTree, ConvertError> {
    let [a] = args::<1>(head, children, indices)?;
    Ok(ExprTree::Apply {
        name: name.to_owned(),
        args: vec![a],
    })
}

/// The engine nodes `RootOf(poly, index)`, `RootOf(poly, var, index)` and `Atan2(y, x)`,
/// which have no built-in name, so they arrive as a function or, read from canonical text, as a
/// call. `Ok(None)` for any other name or argument count.
fn engine_node(
    name: &str,
    children: &[Expr],
    indices: &[&str],
) -> Result<Option<ExprTree>, ConvertError> {
    let tree = |child| to_tree_in(child, indices).map(bx);
    Ok(Some(match (name, children) {
        (ROOT_OF, [poly, index]) => ExprTree::RootOf {
            poly: tree(poly)?,
            var: None,
            index: tree(index)?,
        },
        (ROOT_OF, [poly, var, index]) => ExprTree::RootOf {
            poly: tree(poly)?,
            var: Some(tree(var)?),
            index: tree(index)?,
        },
        (ATAN2, [y, x]) => ExprTree::Atan2 {
            y: tree(y)?,
            x: tree(x)?,
        },
        _ => return Ok(None),
    }))
}

/// A function: the piecewise pairs, the nodes of [`engine_node`], `step`/`chi` as their sign
/// expressions (see [`step_or_chi`]), the named one- and two-argument variants, n-ary min/max, a `comb`
/// call with a variable as symplex's binomial, else `Apply`.
fn fn_node(name: &Name, children: &[Expr], indices: &[&str]) -> Result<ExprTree, ConvertError> {
    if let Some(tree) = step_or_chi(name.as_str(), children, indices)? {
        return Ok(tree);
    }
    if is_piecewise_function(name.as_str()) {
        return piecewise(name, children, indices);
    }
    if let Some(tree) = engine_node(name.as_str(), children, indices)? {
        return Ok(tree);
    }
    if let Some(mk) = one_arg_builtin(name.as_str())
        && let [child] = children
    {
        return Ok(mk(bx(to_tree_in(child, indices)?)));
    }
    if let [first, second] = children
        && let Some(mk) = two_arg_builtin(name.as_str())
    {
        return Ok(mk(
            bx(to_tree_in(first, indices)?),
            bx(to_tree_in(second, indices)?),
        ));
    }
    let args = children_trees(children, indices)?;
    match name.as_str() {
        "max" if !args.is_empty() => Ok(ExprTree::Max { args }),
        "min" if !args.is_empty() => Ok(ExprTree::Min { args }),
        // The engine's Bessel function of the first kind is an application of `besselj`,
        // spelled `BesselJ` here.
        "BesselJ" if args.len() == 2 => Ok(ExprTree::Apply {
            name: BESSELJ.to_owned(),
            args,
        }),
        // A branch of the Lambert W function is an application of `lambertw`, the principal one
        // a node of its own.
        "LambertW" if args.len() == 2 => Ok(ExprTree::Apply {
            name: LAMBERTW.to_owned(),
            args,
        }),
        // symplex rebuilds an application of this name as its binomial node, whose sums it
        // closes. A call of numbers alone stays unknown to it: the integer pass values the
        // ones of a bounded size, and symplex computes any other without a bound. So does a
        // call whose only variables are indices of sum/product binders with numeric limits
        // (see [`maps_to_binomial`]): symplex enumerates a short numeric range term by term,
        // and the integer pass values the small calls once the index is substituted.
        "comb" if args.len() == 2 && maps_to_binomial(children, indices) => Ok(ExprTree::Apply {
            name: BINOMIAL.to_owned(),
            args,
        }),
        _ => Ok(ExprTree::Apply {
            name: name.as_str().to_owned(),
            args,
        }),
    }
}

/// Whether a `comb` call maps to symplex's binomial: some argument holds a free variable that
/// is not one of `indices`. A call whose only free variables are indices of enclosing
/// sum/product binders with numeric limits stays unknown to symplex — symplex computes the
/// binomial without a size limit, while the integer pass values the small calls once a short
/// numeric range has substituted the index (see [`sum_or_product`]).
fn maps_to_binomial(children: &[Expr], indices: &[&str]) -> bool {
    children.iter().any(|child| {
        free_variable_names(child)
            .iter()
            .any(|name| !indices.contains(&name.as_str()))
    })
}

/// Whether the two limits of a sum/product binder are numeric literals — the case where a
/// `comb` call over the index stays unknown to symplex (see [`sum_or_product`]).
pub(crate) fn numeric_limits(lower: &Expr, upper: &Expr) -> bool {
    numeric_value(lower).is_some() && numeric_value(upper).is_some()
}

/// `piecewise(v1, c1, v2, c2, …)`: each value with the condition that follows it as a
/// (value, condition) piece; a final unpaired value (odd argument count) is the `else` value
/// with the condition `true`.
fn piecewise(name: &Name, children: &[Expr], indices: &[&str]) -> Result<ExprTree, ConvertError> {
    if children.len() < 2 {
        return Err(malformed(
            &Head::Fn(name.clone()),
            children.len(),
            "at least 2",
        ));
    }
    let (pairs, remainder) = children.as_chunks::<2>();
    let mut pieces = Vec::with_capacity(pairs.len() + remainder.len());
    for pair in pairs {
        let value = to_tree_in(&pair[0], indices)?;
        let condition = piecewise_condition(&pair[1], indices)?;
        pieces.push((value, condition));
    }
    // An odd argument count leaves one final unpaired value: the `else` value, condition `true`.
    if let [else_value] = remainder {
        pieces.push((to_tree_in(else_value, indices)?, ExprTree::BoolTrue));
    }
    Ok(ExprTree::Piecewise { pieces })
}

/// A piecewise condition: a relation node, converted by the relation conversion (which swaps the
/// `<`/`≤` sides, since symplex has no Lt/Le); a chain, the `And` of its two relations; an
/// `And`/`Or`, its children converted by this same conversion.
fn piecewise_condition(condition: &Expr, indices: &[&str]) -> Result<ExprTree, ConvertError> {
    match condition {
        Expr::Node(head, _) if head.is_relation() => to_tree_in(condition, indices),
        Expr::Node(Head::Chain(_), _) => {
            let relations = crate::ops::piecewise::relations_of(condition);
            Ok(ExprTree::And {
                args: children_trees(&relations, indices)?,
            })
        }
        Expr::Node(head @ (Head::And | Head::Or), children) => {
            let args = children
                .iter()
                .map(|child| piecewise_condition(child, indices))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(match head {
                Head::And => ExprTree::And { args },
                _ => ExprTree::Or { args },
            })
        }
        _ => Err(ConvertError::Malformed(format!(
            "piecewise condition must be a relation, got {condition:?}"
        ))),
    }
}

/// A constructor of a two-argument `ExprTree` variant.
type TwoArgVariant = fn(Box<ExprTree>, Box<ExprTree>) -> ExprTree;

/// The named two-argument variant constructor for `name`, if there is one.
fn two_arg_builtin(name: &str) -> Option<TwoArgVariant> {
    Some(match name {
        "Beta" => |a, b| ExprTree::Beta { a, b },
        "Polygamma" => |n, arg| ExprTree::Polygamma { n, arg },
        "KroneckerDelta" => |i, j| ExprTree::KroneckerDelta { i, j },
        _ => return None,
    })
}

/// `step(u)` as `sign(u)/2 + 1/2` and `chi(a, x, b)` as `sign(x - a)/2 - sign(x - b)/2`, so the
/// engine evaluates the call as that expression — a numeric argument folds to its value, a
/// symbol keeps the sign expression, and a symbol with a declared sign folds to a number — and
/// no `step`/`chi` call reaches symplex. `Ok(None)` for any other name or argument count, which
/// keeps the generic conversion of [`fn_node`] below.
fn step_or_chi(
    name: &str,
    children: &[Expr],
    indices: &[&str],
) -> Result<Option<ExprTree>, ConvertError> {
    let terms = match (name, children) {
        ("step", [u]) => vec![sign_half(to_tree_in(u, indices)?), num(1, 2)],
        ("chi", [a, x, b]) => {
            let a = to_tree_in(a, indices)?;
            let x = to_tree_in(x, indices)?;
            let b = to_tree_in(b, indices)?;
            vec![
                sign_half(sub(&x, &a)),
                ExprTree::Neg {
                    inner: bx(sign_half(sub(&x, &b))),
                },
            ]
        }
        _ => return Ok(None),
    };
    Ok(Some(ExprTree::Add { terms }))
}

/// `sign(arg)/2` as a tree.
fn sign_half(arg: ExprTree) -> ExprTree {
    ExprTree::Mul {
        factors: vec![ExprTree::Sign { arg: bx(arg) }, num(1, 2)],
    }
}

/// `x - a` as a tree: a sum with a negated second term.
fn sub(x: &ExprTree, a: &ExprTree) -> ExprTree {
    ExprTree::Add {
        terms: vec![
            x.clone(),
            ExprTree::Neg {
                inner: bx(a.clone()),
            },
        ],
    }
}

/// The named one-argument variant constructor for `name`, if there is one.
fn one_arg_builtin(name: &str) -> Option<fn(Box<ExprTree>) -> ExprTree> {
    Some(match name {
        "sqrt" => |arg| ExprTree::Sqrt { arg },
        "exp" => |arg| ExprTree::Exp { arg },
        "ln" => |arg| ExprTree::Ln { arg },
        "abs" => |arg| ExprTree::Abs { arg },
        "sign" => |arg| ExprTree::Sign { arg },
        "floor" => |arg| ExprTree::Floor { arg },
        "ceil" => |arg| ExprTree::Ceiling { arg },
        "sin" => |arg| ExprTree::Sin { arg },
        "cos" => |arg| ExprTree::Cos { arg },
        "tan" => |arg| ExprTree::Tan { arg },
        "asin" => |arg| ExprTree::Asin { arg },
        "acos" => |arg| ExprTree::Acos { arg },
        "atan" => |arg| ExprTree::Atan { arg },
        "sinh" => |arg| ExprTree::Sinh { arg },
        "cosh" => |arg| ExprTree::Cosh { arg },
        "tanh" => |arg| ExprTree::Tanh { arg },
        "asinh" => |arg| ExprTree::Asinh { arg },
        "acosh" => |arg| ExprTree::Acosh { arg },
        "atanh" => |arg| ExprTree::Atanh { arg },
        "erf" => |arg| ExprTree::Erf { arg },
        "gamma" => |arg| ExprTree::Gamma { arg },
        "re" => |arg| ExprTree::Re { arg },
        "im" => |arg| ExprTree::Im { arg },
        "conj" => |arg| ExprTree::Conjugate { arg },
        "phase" => |arg| ExprTree::Arg { arg },
        "Erfc" => |arg| ExprTree::Erfc { arg },
        "LogGamma" => |arg| ExprTree::LogGamma { arg },
        "Digamma" => |arg| ExprTree::Digamma { arg },
        "LambertW" => |arg| ExprTree::LambertW { arg },
        "Si" => |arg| ExprTree::Si { arg },
        "Ci" => |arg| ExprTree::Ci { arg },
        "Ei" => |arg| ExprTree::Ei { arg },
        "Li" => |arg| ExprTree::Li { arg },
        "Zeta" => |arg| ExprTree::Zeta { arg },
        "Heaviside" => |arg| ExprTree::Heaviside { arg },
        "DiracDelta" => |arg| ExprTree::DiracDelta { arg },
        _ => return None,
    })
}

/// `Diff [f, x, n]`: `n` nested derivatives (order 0 is `f` itself).
fn derivative(children: &[Expr], indices: &[&str]) -> Result<ExprTree, ConvertError> {
    let ([mut body, var], order) = args_with_last::<2>(&Head::Diff, children, indices)?;
    let var = bx(var);
    // A non-negative order that fits in u32; anything else (symbolic, negative, huge) is refused
    // instead of nesting without bound.
    let order = match order {
        Expr::Int(n) => {
            if n.sign() == Sign::Minus {
                return Err(ConvertError::Unsupported(text!(
                    "msg-engine-diff-negative",
                    "Diff: derivative order {n} is negative",
                    n
                )));
            }
            u32::try_from(n).map_err(|_| order_above_cap())?
        }
        other => {
            let got = format!("{other:?}");
            return Err(ConvertError::Unsupported(text!(
                "msg-engine-diff-integer",
                "Diff: derivative order must be an integer, got {got}",
                got
            )));
        }
    };
    if order > MAX_DIFF_ORDER {
        return Err(order_above_cap());
    }
    for _ in 0..order {
        body = ExprTree::Derivative {
            body: bx(body),
            var: var.clone(),
        };
    }
    Ok(body)
}

/// The refusal of a derivative order above [`MAX_DIFF_ORDER`], named with the head.
fn order_above_cap() -> ConvertError {
    let detail = order_above_cap_message();
    let english = format!("Diff: {detail}");
    ConvertError::Unsupported(Text::new("msg-engine-diff", english).arg("detail", detail))
}

/// `Integral [f, x]` or `[f, x, a, b]`.
fn integral(children: &[Expr], indices: &[&str]) -> Result<ExprTree, ConvertError> {
    match children.len() {
        2 => {
            let [body, var] = args::<2>(&Head::Integral, children, indices)?;
            Ok(ExprTree::Integral {
                body: bx(body),
                var: bx(var),
            })
        }
        4 => {
            let [body, var, lower, upper] = args::<4>(&Head::Integral, children, indices)?;
            Ok(ExprTree::DefiniteIntegral {
                body: bx(body),
                var: bx(var),
                lower: bx(lower),
                upper: bx(upper),
            })
        }
        n => Err(malformed(&Head::Integral, n, "2 or 4")),
    }
}

/// `Limit [f, x, p]` is the two-sided limit. A one-sided limit `Limit [f, x, p, Sym(dir)]` with
/// `dir` the symbol `left` or `right` has no symplex tree variant, so it becomes a call of
/// `limit_left` / `limit_right` — names symplex accepts (they are neither built in nor reserved),
/// so an unevaluated one-sided limit survives the engine round trip and comes back unchanged.
/// Any other fourth child is malformed.
fn limit(children: &[Expr], indices: &[&str]) -> Result<ExprTree, ConvertError> {
    match children.len() {
        3 => {
            let [body, var, point] = args::<3>(&Head::Limit, children, indices)?;
            Ok(ExprTree::Limit {
                body: bx(body),
                var: bx(var),
                point: bx(point),
            })
        }
        4 => {
            let [body, var, point, dir] = args::<4>(&Head::Limit, children, indices)?;
            let name = match dir {
                ExprTree::Symbol { ref name } if name == "left" => "limit_left",
                ExprTree::Symbol { ref name } if name == "right" => "limit_right",
                _ => {
                    return Err(malformed(&Head::Limit, 4, "4 with a left|right direction"));
                }
            };
            Ok(ExprTree::Apply {
                name: name.to_owned(),
                args: vec![body, var, point],
            })
        }
        n => Err(malformed(&Head::Limit, n, "3 or 4")),
    }
}

/// `Sum [f, k, a, b]` or `Product [f, k, a, b]`: symplex's sum or product node when the index
/// `k` is a symbol. An index that is not a symbol leaves no variable to sum over — symplex would
/// otherwise sum the body over the number itself, so `sum(5^2, 5, 1, 3)` would evaluate to 75 —
/// and the node instead becomes a call of [`SUM_HELD`] / [`PRODUCT_HELD`], a name symplex reads
/// as an undefined function (neither built in nor reserved), which keeps the node unevaluated
/// through the engine round trip and lets it come back unchanged.
///
/// The body converts with the index among the `indices` when both limits are numeric literals
/// (see [`numeric_limits`]): a `comb` call whose only free variables are such indices stays
/// unknown to symplex (see [`maps_to_binomial`]), which enumerates a short numeric range term by
/// term, and the integer pass values the small calls once the index is substituted. An index
/// re-bound by a nested binder drops out of the set either way.
fn sum_or_product(
    head: &Head,
    children: &[Expr],
    indices: &[&str],
) -> Result<ExprTree, ConvertError> {
    if children.len() != 4 {
        return Err(malformed(head, children.len(), "4"));
    }
    let mut inner: Vec<&str> = match &children[1] {
        Expr::Sym(name) => indices
            .iter()
            .copied()
            .filter(|&index| index != name.as_str())
            .collect(),
        _ => indices.to_vec(),
    };
    if let Expr::Sym(name) = &children[1]
        && numeric_limits(&children[2], &children[3])
    {
        inner.push(name.as_str());
    }
    let body = bx(to_tree_in(&children[0], &inner)?);
    let var = bx(to_tree_in(&children[1], indices)?);
    let lower = bx(to_tree_in(&children[2], indices)?);
    let upper = bx(to_tree_in(&children[3], indices)?);
    if matches!(children[1], Expr::Sym(_)) {
        Ok(match head {
            Head::Sum => ExprTree::Sum {
                body,
                var,
                lower,
                upper,
            },
            _ => ExprTree::Product_ {
                body,
                var,
                lower,
                upper,
            },
        })
    } else {
        let name = match head {
            Head::Sum => SUM_HELD,
            _ => PRODUCT_HELD,
        };
        Ok(ExprTree::Apply {
            name: name.to_owned(),
            args: vec![*body, *var, *lower, *upper],
        })
    }
}

/// `Taylor [f, x, p, n]` becomes a series of exclusive order `n + 1`.
fn taylor(children: &[Expr], indices: &[&str]) -> Result<ExprTree, ConvertError> {
    let ([body, var, point], degree) = args_with_last::<3>(&Head::Taylor, children, indices)?;
    let degree = match degree {
        Expr::Int(n) => n.clone(),
        other => {
            let got = format!("{other:?}");
            return Err(ConvertError::Unsupported(text!(
                "msg-engine-taylor-integer",
                "Taylor: degree must be an integer, got {got}",
                got
            )));
        }
    };
    Ok(ExprTree::Series {
        body: bx(body),
        var: bx(var),
        point: bx(point),
        order: bx(num(degree + BigInt::from(1), 1)),
    })
}
