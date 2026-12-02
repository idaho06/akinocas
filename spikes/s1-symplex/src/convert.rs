//! Converter between our AST and symplex's public `ExprTree`.

use crate::ast::{Expr, Head};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed};
use symplex::tree::ExprTree as T;

/// What our AST becomes on the symplex side: matrices are a separate symplex type.
#[derive(Clone, Debug, PartialEq)]
pub enum Engine {
    Scalar(T),
    Matrix(Vec<Vec<T>>),
}

#[derive(Debug)]
pub struct Unsupported(pub String);

type R<X> = Result<X, Unsupported>;

fn b(t: T) -> Box<T> {
    Box::new(t)
}

fn num(q: &BigRational) -> T {
    T::Num {
        numer: q.numer().to_string(),
        denom: q.denom().to_string(),
    }
}

fn decimal_to_rational(s: &str) -> R<BigRational> {
    let (int_part, frac) = s.split_once('.').unwrap_or((s, ""));
    let digits: BigInt = format!("{int_part}{frac}")
        .parse()
        .map_err(|_| Unsupported(format!("bad decimal {s}")))?;
    let denom = num_traits::pow(BigInt::from(10), frac.len());
    Ok(BigRational::new(digits, denom))
}

/// AST → symplex. Matrices only at the top level.
pub fn to_engine(e: &Expr) -> R<Engine> {
    match e {
        Expr::Node(Head::Matrix, rows) => {
            let mut out = Vec::new();
            for row in rows {
                let Expr::Node(Head::Vector, cells) = row else {
                    return Err(Unsupported("matrix row is not a Vector".into()));
                };
                out.push(cells.iter().map(to_tree).collect::<R<Vec<_>>>()?);
            }
            Ok(Engine::Matrix(out))
        }
        Expr::Node(Head::Vector, cells) => Ok(Engine::Matrix(vec![
            cells.iter().map(to_tree).collect::<R<Vec<_>>>()?,
        ])),
        other => Ok(Engine::Scalar(to_tree(other)?)),
    }
}

fn args_n<const N: usize>(h: &Head, a: &[Expr]) -> R<[T; N]> {
    if a.len() != N {
        return Err(Unsupported(format!(
            "{h:?} expects {N} args, got {}",
            a.len()
        )));
    }
    let v = a.iter().map(to_tree).collect::<R<Vec<_>>>()?;
    v.try_into().map_err(|_| Unsupported("arity".into()))
}

pub fn to_tree(e: &Expr) -> R<T> {
    Ok(match e {
        Expr::Int(n) => T::Num {
            numer: n.to_string(),
            denom: "1".into(),
        },
        Expr::Rational(q) => num(q),
        Expr::Decimal(s) => num(&decimal_to_rational(s)?),
        Expr::Sym(s) => match s.as_str() {
            "pi" => T::Pi,
            "e" => T::E,
            "i" => T::ImaginaryUnit,
            "inf" => T::Infinity,
            _ => T::Symbol { name: s.clone() },
        },
        Expr::Node(h, a) => node_to_tree(h, a)?,
    })
}

fn node_to_tree(h: &Head, a: &[Expr]) -> R<T> {
    let all = || a.iter().map(to_tree).collect::<R<Vec<_>>>();
    Ok(match h {
        Head::Add => T::Add { terms: all()? },
        Head::Mul => T::Mul { factors: all()? },
        Head::Sub => {
            let [x, y] = args_n::<2>(h, a)?;
            T::Add {
                terms: vec![x, T::Neg { inner: b(y) }],
            }
        }
        Head::Div => {
            let [x, y] = args_n::<2>(h, a)?;
            let minus_one = T::Num {
                numer: "-1".into(),
                denom: "1".into(),
            };
            T::Mul {
                factors: vec![
                    x,
                    T::Pow {
                        base: b(y),
                        exp: b(minus_one),
                    },
                ],
            }
        }
        Head::Neg => {
            let [x] = args_n::<1>(h, a)?;
            T::Neg { inner: b(x) }
        }
        Head::Pow => {
            let [x, y] = args_n::<2>(h, a)?;
            T::Pow {
                base: b(x),
                exp: b(y),
            }
        }
        Head::Factorial => T::Apply {
            name: "factorial".into(),
            args: all()?,
        },
        Head::Eq | Head::Ne | Head::Gt | Head::Ge | Head::Lt | Head::Le => {
            let [x, y] = args_n::<2>(h, a)?;
            match h {
                Head::Eq => T::Eq_ {
                    lhs: b(x),
                    rhs: b(y),
                },
                Head::Ne => T::Ne {
                    lhs: b(x),
                    rhs: b(y),
                },
                Head::Gt => T::Gt {
                    lhs: b(x),
                    rhs: b(y),
                },
                Head::Ge => T::Ge {
                    lhs: b(x),
                    rhs: b(y),
                },
                // symplex has no Lt/Le: swap sides
                Head::Lt => T::Gt {
                    lhs: b(y),
                    rhs: b(x),
                },
                _ => T::Ge {
                    lhs: b(y),
                    rhs: b(x),
                },
            }
        }
        Head::Builtin(name) => builtin_to_tree(name, all()?)?,
        Head::Call(name) => T::Apply {
            name: name.clone(),
            args: all()?,
        },
        Head::Diff => {
            let [f, x, n] = args_n::<3>(h, a)?;
            let order = match &a[2] {
                Expr::Int(k) => k
                    .to_string()
                    .parse::<usize>()
                    .map_err(|_| Unsupported("diff order".into()))?,
                _ => return Err(Unsupported(format!("symbolic diff order {n:?}"))),
            };
            let mut t = f;
            for _ in 0..order {
                t = T::Derivative {
                    body: b(t),
                    var: b(x.clone()),
                };
            }
            t
        }
        Head::Integral => match a.len() {
            2 => {
                let [f, x] = args_n::<2>(h, a)?;
                T::Integral {
                    body: b(f),
                    var: b(x),
                }
            }
            _ => {
                let [f, x, lo, hi] = args_n::<4>(h, a)?;
                T::DefiniteIntegral {
                    body: b(f),
                    var: b(x),
                    lower: b(lo),
                    upper: b(hi),
                }
            }
        },
        Head::Limit => {
            if a.len() == 4 {
                return Err(Unsupported(
                    "one-sided Limit node (no direction in ExprTree)".into(),
                ));
            }
            let [f, x, p] = args_n::<3>(h, a)?;
            T::Limit {
                body: b(f),
                var: b(x),
                point: b(p),
            }
        }
        Head::Sum | Head::Product => {
            let [f, k, lo, hi] = args_n::<4>(h, a)?;
            if *h == Head::Sum {
                T::Sum {
                    body: b(f),
                    var: b(k),
                    lower: b(lo),
                    upper: b(hi),
                }
            } else {
                T::Product_ {
                    body: b(f),
                    var: b(k),
                    lower: b(lo),
                    upper: b(hi),
                }
            }
        }
        Head::Taylor => {
            let [f, x, p, n] = args_n::<4>(h, a)?;
            T::Series {
                body: b(f),
                var: b(x),
                point: b(p),
                order: b(n),
            }
        }
        Head::Define => return Err(Unsupported("Define is handled by the adapter".into())),
        Head::Vector | Head::Matrix => {
            return Err(Unsupported("matrix/vector inside an expression".into()));
        }
        Head::Opaque(s) => return Err(Unsupported(format!("opaque {s}"))),
    })
}

fn builtin_to_tree(name: &str, mut a: Vec<T>) -> R<T> {
    if a.len() != 1 {
        return Ok(T::Apply {
            name: name.into(),
            args: a,
        });
    }
    let x = b(a.remove(0));
    Ok(match name {
        "sin" => T::Sin { arg: x },
        "cos" => T::Cos { arg: x },
        "tan" => T::Tan { arg: x },
        "asin" => T::Asin { arg: x },
        "acos" => T::Acos { arg: x },
        "atan" => T::Atan { arg: x },
        "sinh" => T::Sinh { arg: x },
        "cosh" => T::Cosh { arg: x },
        "tanh" => T::Tanh { arg: x },
        "exp" => T::Exp { arg: x },
        "ln" => T::Ln { arg: x },
        "sqrt" => T::Sqrt { arg: x },
        "abs" => T::Abs { arg: x },
        "floor" => T::Floor { arg: x },
        "ceiling" => T::Ceiling { arg: x },
        "sign" => T::Sign { arg: x },
        "gamma" => T::Gamma { arg: x },
        "erf" => T::Erf { arg: x },
        other => T::Apply {
            name: other.into(),
            args: vec![*x],
        },
    })
}

// ------------------------------------------------------------------ back

fn n(h: Head, a: Vec<Expr>) -> Expr {
    Expr::Node(h, a)
}

fn bi(name: &str, a: &T) -> Expr {
    n(Head::Builtin(name.into()), vec![from_tree(a)])
}

fn number(numer: &str, denom: &str) -> Expr {
    let (p, q): (BigInt, BigInt) = match (numer.parse(), denom.parse()) {
        (Ok(p), Ok(q)) => (p, q),
        _ => return n(Head::Opaque(format!("num {numer}/{denom}")), vec![]),
    };
    let negative = p.is_negative();
    let mag = if q.is_one() {
        Expr::Int(p.abs())
    } else {
        Expr::Rational(BigRational::new(p.abs(), q))
    };
    // normal form: negative literals are Neg(positive)
    if negative {
        n(Head::Neg, vec![mag])
    } else {
        mag
    }
}

const BUILTIN_APPLY: &[&str] = &["factorial"];

/// symplex → AST. Variants we have no head for become `Opaque(variant)` with converted children
/// where they are obvious.
pub fn from_tree(t: &T) -> Expr {
    let all = |v: &[T]| v.iter().map(from_tree).collect::<Vec<_>>();
    match t {
        T::Num { numer, denom } => number(numer, denom),
        T::Symbol { name } => Expr::Sym(name.clone()),
        T::Pi => Expr::Sym("pi".into()),
        T::E => Expr::Sym("e".into()),
        T::ImaginaryUnit => Expr::Sym("i".into()),
        T::Infinity => Expr::Sym("inf".into()),
        T::NegInfinity => n(Head::Neg, vec![Expr::Sym("inf".into())]),
        T::Add { terms } => n(Head::Add, all(terms)),
        T::Mul { factors } => n(Head::Mul, all(factors)),
        T::Neg { inner } => n(Head::Neg, vec![from_tree(inner)]),
        T::Pow { base, exp } => n(Head::Pow, vec![from_tree(base), from_tree(exp)]),
        T::Eq_ { lhs, rhs } => n(Head::Eq, vec![from_tree(lhs), from_tree(rhs)]),
        T::Ne { lhs, rhs } => n(Head::Ne, vec![from_tree(lhs), from_tree(rhs)]),
        T::Gt { lhs, rhs } => n(Head::Gt, vec![from_tree(lhs), from_tree(rhs)]),
        T::Ge { lhs, rhs } => n(Head::Ge, vec![from_tree(lhs), from_tree(rhs)]),
        T::Sin { arg } => bi("sin", arg),
        T::Cos { arg } => bi("cos", arg),
        T::Tan { arg } => bi("tan", arg),
        T::Asin { arg } => bi("asin", arg),
        T::Acos { arg } => bi("acos", arg),
        T::Atan { arg } => bi("atan", arg),
        T::Sinh { arg } => bi("sinh", arg),
        T::Cosh { arg } => bi("cosh", arg),
        T::Tanh { arg } => bi("tanh", arg),
        T::Exp { arg } => bi("exp", arg),
        T::Ln { arg } => bi("ln", arg),
        T::Sqrt { arg } => bi("sqrt", arg),
        T::Abs { arg } => bi("abs", arg),
        T::Floor { arg } => bi("floor", arg),
        T::Ceiling { arg } => bi("ceiling", arg),
        T::Sign { arg } => bi("sign", arg),
        T::Gamma { arg } => bi("gamma", arg),
        T::Erf { arg } => bi("erf", arg),
        T::Apply { name, args } if name == "factorial" => n(Head::Factorial, all(args)),
        T::Apply { name, args } if BUILTIN_APPLY.contains(&name.as_str()) => {
            n(Head::Builtin(name.clone()), all(args))
        }
        T::Apply { name, args } => n(Head::Call(name.clone()), all(args)),
        T::Derivative { body, var } => n(
            Head::Diff,
            vec![from_tree(body), from_tree(var), Expr::Int(BigInt::one())],
        ),
        T::Integral { body, var } => n(Head::Integral, vec![from_tree(body), from_tree(var)]),
        T::DefiniteIntegral {
            body,
            var,
            lower,
            upper,
        } => n(
            Head::Integral,
            vec![
                from_tree(body),
                from_tree(var),
                from_tree(lower),
                from_tree(upper),
            ],
        ),
        T::Limit { body, var, point } => n(
            Head::Limit,
            vec![from_tree(body), from_tree(var), from_tree(point)],
        ),
        T::Sum {
            body,
            var,
            lower,
            upper,
        } => n(
            Head::Sum,
            vec![
                from_tree(body),
                from_tree(var),
                from_tree(lower),
                from_tree(upper),
            ],
        ),
        T::Product_ {
            body,
            var,
            lower,
            upper,
        } => n(
            Head::Product,
            vec![
                from_tree(body),
                from_tree(var),
                from_tree(lower),
                from_tree(upper),
            ],
        ),
        T::Series {
            body,
            var,
            point,
            order,
        } => n(
            Head::Taylor,
            vec![
                from_tree(body),
                from_tree(var),
                from_tree(point),
                from_tree(order),
            ],
        ),
        other => {
            let dbg = format!("{other:?}");
            let variant = dbg.split([' ', '{', '(']).next().unwrap_or("?").to_string();
            n(Head::Opaque(variant), vec![])
        }
    }
}

/// True if the AST contains an `Opaque` head anywhere.
pub fn has_opaque(e: &Expr) -> bool {
    match e {
        Expr::Node(Head::Opaque(_), _) => true,
        Expr::Node(_, a) => a.iter().any(has_opaque),
        _ => false,
    }
}
