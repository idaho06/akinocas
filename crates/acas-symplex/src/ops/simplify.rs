//! Simplify (implementation-plan P2.5, P4.1b, P4.10; S1 §3, S6 §1, S6 §4; ADR 0019, 0024).

use acas_engine::{
    Branch, Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, LogMode, OpKind,
    SimplifyOptions, TrigMode,
};
use acas_expr::build::{div, neg};
use acas_expr::{Decimal, Expr, Head, Name};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::tree::ExprTree;

use crate::context::{declare, free_names, new_context, to_ex};
use crate::{from_tree, present, to_tree};

/// What Simplify can do: the operation itself, with every Trigonometry and Logarithm mode and
/// all three Branch choices (Any is P4.19).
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
/// A relation is simplified side by side and keeps the head the user typed (S6 §1).
///
/// A vector or matrix is simplified entry by entry, keeping its shape (P4.18a), and a node
/// with a vector or matrix below it keeps its head with simplified children; everything else
/// runs the pipeline below in a fresh symplex context (see [`new_context`]):
pub(crate) fn run(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> EngineResponse {
    let walked = walk(expr, settings)?;
    let result = super::per_side(&walked, |e| simplify_one(e, options, settings))?;
    Ok(EngineOutput {
        results: vec![result],
        note: None,
    })
}

/// Walks `expr` bottom-up (children first), running the calculus and then the matrix pass on
/// every node.
fn walk(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let expr = match expr {
        Expr::Node(head, children) => Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| walk(child, settings))
                .collect::<Result<Vec<_>, EngineError>>()?,
        ),
        leaf => leaf.clone(),
    };
    let expr = super::calculus::eval(expr, settings)?;
    super::matrix::eval(expr, settings)
}

/// Simplifies one non-relation expression in a fresh symplex context (see [`new_context`]):
/// the Branch rewrite of numeric roots, then for `Branch::Any` the force-denesting of powers
/// (see [`force_denest`]), then — in the main context, where all free variables are declared —
/// the conversion with trig arguments in radians (P4.8, see [`to_ex`]), `simplify()`, the
/// Trigonometry step, the Logarithm step, convert back, present. The roots are rewritten first so
/// that their values are simplified with the rest (`2*(-8)^(1/3)` → `2 + 2*sqrt(3)*i`). The time
/// limit is enforced by the worker process.
///
/// Trigonometry: Auto adds nothing; Expand is `expand_trig()` with no `simplify()` after it (a
/// simplify would collect `2*sin(x)*cos(x)` back into `sin(2*x)`); Collect is
/// `trig_combine().simplify()`. Logarithm: Auto adds nothing; Expand is `expand_log()`, valid
/// only for the declared domains (`ln(a*b)` splits when `a, b > 0` are declared, else it
/// stays); Collect is `log_combine().simplify()`.
fn simplify_one(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    // A vector or matrix is simplified entry by entry, keeping its shape (P4.18a): every
    // entry goes through this same one-expression pipeline below.
    match expr {
        Expr::Node(Head::Vector, items) => {
            let items = items
                .iter()
                .map(|entry| simplify_one(entry, options, settings).map(present_entry))
                .collect::<Result<Vec<_>, EngineError>>()?;
            return Ok(Expr::Node(Head::Vector, items));
        }
        Expr::Node(Head::Matrix, rows) => {
            let rows = rows
                .iter()
                .map(|row| simplify_one(row, options, settings))
                .collect::<Result<Vec<_>, EngineError>>()?;
            return Ok(Expr::Node(Head::Matrix, rows));
        }
        _ => {}
    }
    // A node that still has a vector or matrix below it (an echoed singular matrix power, a
    // sum of a matrix and a scalar) has no symplex tree: its children are simplified and the
    // node itself is kept.
    if let Expr::Node(head, children) = expr
        && children.iter().any(contains_matrix)
    {
        let children = children
            .iter()
            .map(|child| simplify_one(child, options, settings))
            .collect::<Result<Vec<_>, EngineError>>()?;
        return Ok(Expr::Node(head.clone(), children));
    }
    let rewritten = branch_rewrite(expr, options.branch, settings)?;
    let rewritten = match options.branch {
        Branch::Any => force_denest(&rewritten, settings)?,
        _ => rewritten,
    };
    let ctx = new_context(settings);
    declare(&ctx, &rewritten, settings)?;
    let mut ex = to_ex(&ctx, &rewritten, settings)?.simplify();
    ex = match options.trig {
        TrigMode::Auto => ex,
        TrigMode::Expand => ex.expand_trig(),
        TrigMode::Collect => ex.trig_combine().simplify(),
    };
    ex = match options.log {
        LogMode::Auto => ex,
        LogMode::Expand => ex.expand_log(),
        LogMode::Collect => ex.log_combine().simplify(),
    };
    let expr = from_tree(&ex.to_tree())?;
    Ok(present(expr))
}

/// Whether `expr` is or contains a `Vector` or `Matrix` node (such a subtree has no symplex
/// tree, so it is simplified structurally, entry by entry).
fn contains_matrix(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Vector | Head::Matrix, _) => true,
        Expr::Node(_, children) => children.iter().any(contains_matrix),
        _ => false,
    }
}

/// Presents one entry of a vector or matrix after its pipeline run: a negative rational
/// literal is a quotient with a negated numerator (`-1/2`), as Derive shows a matrix entry
/// and the golden rows write it, not the `-(1/2)` a `Neg` of a rational prints as.
fn present_entry(entry: Expr) -> Expr {
    if let Expr::Node(Head::Neg, children) = &entry
        && let [Expr::Rational(q)] = children.as_slice()
    {
        return div(
            neg(Expr::Int(q.numer().clone())),
            Expr::Int(q.denom().clone()),
        );
    }
    entry
}

// ---------------------------------------------------------------- Branch::Any denesting (P4.19)

/// Branch::Any's force-denesting of powers: the branch-rewritten `expr` converted in a separate
/// fresh context where only the free variables with an assumption in `settings` are declared
/// (exactly as [`declare`] declares them); every other variable stays undeclared, that is
/// complex, and `powdenest(true)` treats such a symbol as positive, so `sqrt(x^2)` → `x`,
/// `(x^3)^(1/3)` → `x`, `sqrt(x^2*y^2)` → `x*y`, `sqrt(4*x^2)` → `2*x`. A variable that keeps its
/// assumption is not forced: with `x < 0` declared, `sqrt(x^2)` is already `abs(x)` at the
/// conversion, and the normal simplify in the main context gives `-x`. The trig arguments are
/// not put in radians here — the main pass below does that once. Returns the denested
/// expression.
fn force_denest(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = new_context(settings);
    for name in free_names(expr) {
        if settings.assumptions.iter().any(|a| a.var.as_str() == name) {
            declare(&ctx, &Expr::Sym(Name::new(name)), settings)?;
        }
    }
    let ex = ctx.from_tree(&to_tree(expr)?).powdenest(true);
    Ok(from_tree(&ex.to_tree())?)
}

// ---------------------------------------------------------------- Branch rewrite (check 4)

/// Rewrites every numeric root of a negative number in `expr` to its value under `branch`
/// (derive-reference §2b check 4, §5): Principal's explicit principal value, Real's real value
/// where one exists. Bottom-up, so a root inside a root's base is rewritten first.
fn branch_rewrite(
    expr: &Expr,
    branch: Branch,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    match expr {
        Expr::Node(head, children) => {
            let children = children
                .iter()
                .map(|child| branch_rewrite(child, branch, settings))
                .collect::<Result<Vec<_>, EngineError>>()?;
            let node = Expr::Node(head.clone(), children);
            match numeric_root(&node) {
                Some((_, exp)) => root_value(&node, &exp, branch, settings),
                None => Ok(node),
            }
        }
        leaf => Ok(leaf.clone()),
    }
}

/// The value of a numeric root of a negative number under `branch`: Principal's explicit
/// principal value; Real's and Any's `(base.real_root(q))^p` when the root index `q` is odd (an
/// even `q` has no real root, so the principal value stays, `(-4)^(1/2)` → `2*i`).
fn root_value(
    node: &Expr,
    exp: &BigRational,
    branch: Branch,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    match branch {
        Branch::Principal => principal_value(node, settings),
        Branch::Real | Branch::Any if exp.denom().bit(0) => {
            let p = exp.numer().clone();
            let q = exp.denom().clone();
            real_value(node, &p, &q, settings)
        }
        Branch::Real | Branch::Any => principal_value(node, settings),
    }
}

/// Principal's value of a numeric root: the subtree alone in its own context, simplified and
/// expanded into explicit complex form (`(-8)^(1/3)` → `1 + sqrt(3)*i`). `expand_complex` is
/// never called on a whole expression — in the complex domain it would split a variable `x`
/// into `Re(x) + Im(x)*i`.
fn principal_value(node: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = new_context(settings);
    let tree = to_tree(node)?;
    let ex = ctx.from_tree(&tree).simplify().expand_complex();
    Ok(from_tree(&ex.to_tree())?)
}

/// Real's value of a numeric root with an odd root index `q`: `(base.real_root(q))^p`, which the
/// engine evaluates exactly on a numeric base (`(-8)^(1/3)` → `-2`, `(-8)^(2/3)` → `4`).
fn real_value(
    node: &Expr,
    p: &BigInt,
    q: &BigInt,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let (base, _) = pow_parts(node).ok_or_else(|| {
        EngineError::Internal("a numeric root of a negative number is a Pow node".to_owned())
    })?;
    let ctx = new_context(settings);
    let base_ex = ctx.from_tree(&to_tree(base)?);
    let index = u32::try_from(q)
        .map_err(|_| EngineError::Math(format!("root index {q} is out of range")))?;
    let root = base_ex
        .real_root(index)
        .map_err(|e| EngineError::Math(e.to_string()))?;
    // `(real_root)^p` as a tree, so a large numerator `p` needs no i64.
    let power = ExprTree::Pow {
        base: Box::new(root.to_tree()),
        exp: Box::new(ExprTree::Num {
            numer: p.to_string(),
            denom: "1".to_owned(),
        }),
    };
    let ex = ctx.from_tree(&power).simplify();
    Ok(from_tree(&ex.to_tree())?)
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
/// base and a non-integer rational exponent `p/q`. Returns the base and exponent values. The
/// exponent is `Div(p, q)` as typed, or `Rational(p/q)` after a conversion round trip.
fn numeric_root(expr: &Expr) -> Option<(BigRational, BigRational)> {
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
    Some((base, exp))
}

/// Whether `expr` has a `Sym` leaf (the constants `pi`, `e`, `i`, `inf` included).
fn has_symbol(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(_) => true,
        Expr::Node(_, children) => children.iter().any(has_symbol),
        _ => false,
    }
}

/// The exact value of a literal number: an `Int`, `Rational` or `Decimal`, or a `Neg`, `Mul` or
/// `Div` of those (`-8`, `-1/8`, `1/3` as typed).
fn numeric_value(expr: &Expr) -> Option<BigRational> {
    match expr {
        Expr::Int(n) => Some(BigRational::from_integer(n.clone())),
        Expr::Rational(q) => Some(q.clone()),
        Expr::Decimal(d) => Some(decimal_value(d)),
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

/// The exact value of a decimal `mantissa · 10^exp10` as a rational in lowest terms.
fn decimal_value(d: &Decimal) -> BigRational {
    let ten = BigInt::from(10);
    if d.exp10 >= 0 {
        BigRational::from_integer(d.mantissa.clone() * ten.pow(d.exp10.unsigned_abs()))
    } else {
        BigRational::new(d.mantissa.clone(), ten.pow(d.exp10.unsigned_abs()))
    }
}
