//! Related exponentials as powers of one unknown. Powers of one base, `e` or a positive integer
//! (read as a power of its smallest root, `4^x` as `2^(2x)`), whose exponents are rational
//! multiples of each other are integer powers of one exponential `t`, so a quotient of them
//! cancels as a quotient of polynomials in `t`.

use acas_expr::build::{mul, neg, pow, sym};
use acas_expr::{Expr, Head, Name};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::simplify::{numeric_value, rational_literal};

/// The largest power of `t` a member of a family is written as: it bounds the degree of the
/// polynomials the cancellation works on.
const MAX_POWER: i64 = 100;

/// The largest integer base whose smallest root is looked for.
const MAX_BASE: u32 = 1 << 20;

/// An exponential `base^(coefficient * argument)`.
struct Exponential {
    base: Expr,
    coefficient: BigRational,
    argument: Expr,
}

/// The exponentials of one base and argument with at least two different coefficients, written
/// as powers of the unknown `name`, which stands for `base^(unit * argument)`.
struct Family {
    base: Expr,
    argument: Expr,
    unit: BigRational,
    name: Name,
}

/// The unknowns that stand for the related exponentials of an expression.
pub(crate) struct Kernel {
    families: Vec<Family>,
}

impl Kernel {
    /// The related exponentials of `expr` and `expr` with each written as a power of its
    /// family's unknown; `None` when no two are related.
    pub(crate) fn substitute(expr: &Expr) -> Option<(Kernel, Expr)> {
        let mut found: Vec<(Expr, Expr, Vec<BigRational>)> = Vec::new();
        collect(expr, &mut found);
        let families: Vec<Family> = found
            .into_iter()
            .filter(|(_, _, coefficients)| coefficients.len() > 1)
            .filter_map(|(base, argument, coefficients)| {
                let unit = common_unit(&coefficients)?;
                Some((base, argument, unit))
            })
            .enumerate()
            .map(|(index, (base, argument, unit))| Family {
                base,
                argument,
                unit,
                name: Name::new(format!("expk{index}_")),
            })
            .collect();
        if families.is_empty() {
            return None;
        }
        let kernel = Kernel { families };
        let rewritten = kernel.replace(expr);
        Some((kernel, rewritten))
    }

    /// `expr` with every family's unknown written as its exponential again.
    pub(crate) fn restore(&self, expr: &Expr) -> Expr {
        expr.map_bottom_up(|node| {
            let family = match &node {
                Expr::Sym(name) => self.families.iter().find(|family| family.name == *name),
                _ => None,
            };
            let Some(family) = family else {
                return node;
            };
            let exponent = if family.unit == BigRational::from_integer(BigInt::from(1)) {
                family.argument.clone()
            } else {
                mul(vec![
                    rational_literal(&family.unit),
                    family.argument.clone(),
                ])
            };
            pow(family.base.clone(), exponent)
        })
    }

    fn replace(&self, expr: &Expr) -> Expr {
        if let Some(found) = exponential(expr)
            && let Some(family) = self
                .families
                .iter()
                .find(|family| family.base == found.base && family.argument == found.argument)
        {
            let power = (&found.coefficient / &family.unit).to_integer();
            let unknown = sym(family.name.as_str());
            return if power == BigInt::from(1) {
                unknown
            } else if power.sign() == Sign::Minus {
                pow(unknown, neg(Expr::Int(-power)))
            } else {
                pow(unknown, Expr::Int(power))
            };
        }
        match expr {
            Expr::Node(head, children) => Expr::Node(
                head.clone(),
                children.iter().map(|child| self.replace(child)).collect(),
            ),
            leaf => leaf.clone(),
        }
    }
}

/// Puts the exponentials of `expr` in `found`, grouped by base and argument, each with its
/// distinct coefficients. The exponent of an exponential is not searched.
fn collect(expr: &Expr, found: &mut Vec<(Expr, Expr, Vec<BigRational>)>) {
    if let Some(exponential) = exponential(expr) {
        let Exponential {
            base,
            coefficient,
            argument,
        } = exponential;
        match found
            .iter_mut()
            .find(|(b, a, _)| *b == base && *a == argument)
        {
            Some((_, _, coefficients)) => {
                if !coefficients.contains(&coefficient) {
                    coefficients.push(coefficient);
                }
            }
            None => found.push((base, argument, vec![coefficient])),
        }
    } else if let Expr::Node(_, children) = expr {
        for child in children {
            collect(child, found);
        }
    }
}

/// `expr` read as an exponential: `e^w`, `exp(w)` or `n^w` with an integer `n` above 1, where
/// `w` is not a number.
fn exponential(expr: &Expr) -> Option<Exponential> {
    let Expr::Node(head, children) = expr else {
        return None;
    };
    let (base, times, exponent) = match (head, children.as_slice()) {
        (Head::Fn(name), [exponent]) if name.as_str() == "exp" => (sym("e"), 1, exponent),
        (Head::Pow, [base @ Expr::Sym(name), exponent]) if name.as_str() == "e" => {
            (base.clone(), 1, exponent)
        }
        (Head::Pow, [Expr::Int(n), exponent]) => {
            let (root, times) = smallest_root(n)?;
            (Expr::Int(root), times, exponent)
        }
        _ => return None,
    };
    if numeric_value(exponent).is_some() {
        return None;
    }
    let (coefficient, argument) = split(exponent);
    let coefficient = coefficient * BigRational::from_integer(BigInt::from(times));
    (coefficient.numer().sign() != Sign::NoSign).then_some(Exponential {
        base,
        coefficient,
        argument,
    })
}

/// `n` above 1 as `root^times` with the largest `times`; `n` itself past [`MAX_BASE`].
fn smallest_root(n: &BigInt) -> Option<(BigInt, u32)> {
    if *n < BigInt::from(2) {
        return None;
    }
    if *n > BigInt::from(MAX_BASE) {
        return Some((n.clone(), 1));
    }
    let root = (2..=MAX_BASE.ilog2()).rev().find_map(|times| {
        let root = n.nth_root(times);
        (root.pow(times) == *n).then_some((root, times))
    });
    Some(root.unwrap_or_else(|| (n.clone(), 1)))
}

/// An exponent as its rational factor and the rest.
fn split(exponent: &Expr) -> (BigRational, Expr) {
    let one = || BigRational::from_integer(BigInt::from(1));
    match exponent {
        Expr::Node(Head::Neg, children) if children.len() == 1 => {
            let (coefficient, rest) = split(&children[0]);
            (-coefficient, rest)
        }
        Expr::Node(Head::Mul, factors) => {
            let mut coefficient = one();
            let mut rest = Vec::with_capacity(factors.len());
            for factor in factors {
                if let Some(value) = numeric_value(factor) {
                    coefficient *= value;
                } else {
                    let (value, factor) = split(factor);
                    coefficient *= value;
                    rest.push(factor);
                }
            }
            let rest = if rest.len() == 1 {
                rest.remove(0)
            } else {
                mul(rest)
            };
            (coefficient, rest)
        }
        Expr::Node(Head::Div, children) if children.len() == 2 => {
            match numeric_value(&children[1]) {
                Some(value) if value.numer().sign() != Sign::NoSign => {
                    let (coefficient, rest) = split(&children[0]);
                    (coefficient / value, rest)
                }
                _ => (one(), exponent.clone()),
            }
        }
        _ => (one(), exponent.clone()),
    }
}

/// The largest positive rational that every coefficient is an integer multiple of; `None` when
/// a multiple passes [`MAX_POWER`].
fn common_unit(coefficients: &[BigRational]) -> Option<BigRational> {
    let denom = coefficients.iter().fold(BigInt::from(1), |denom, c| {
        &denom / gcd(&denom, c.denom()) * c.denom()
    });
    let numer = coefficients
        .iter()
        .fold(BigInt::from(0), |numer, c| gcd(&numer, c.numer()));
    let unit = BigRational::new(numer, denom);
    let limit = BigInt::from(MAX_POWER);
    coefficients
        .iter()
        .all(|c| {
            let multiple = (c / &unit).to_integer();
            multiple <= limit && multiple >= -&limit
        })
        .then_some(unit)
}

/// The greatest common divisor, not negative.
fn gcd(a: &BigInt, b: &BigInt) -> BigInt {
    let (mut a, mut b) = (a.clone(), b.clone());
    while b.sign() != Sign::NoSign {
        (a, b) = (b.clone(), a % b);
    }
    if a.sign() == Sign::Minus { -a } else { a }
}
