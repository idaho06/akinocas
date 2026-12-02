//! Minimal mirror of the planned `acas-expr` AST (architecture.md §4.1).

use num_bigint::BigInt;
use num_rational::BigRational;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Int(BigInt),
    Rational(BigRational),
    /// Decimal literal as typed, e.g. "1.5".
    Decimal(String),
    /// Variable or constant name (`pi`, `e`, `i`, `inf` are constants).
    Sym(String),
    Node(Head, Vec<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Head {
    Add,
    Sub,
    Neg,
    Mul,
    Div,
    Pow,
    Factorial,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Define,
    Builtin(String),
    Call(String),
    Vector,
    Matrix,
    /// [f, x, n]
    Diff,
    /// [f, x] or [f, x, a, b]
    Integral,
    /// [f, x, p] or [f, x, p, dir] with dir = Sym("left"|"right")
    Limit,
    /// [f, k, a, b]
    Sum,
    /// [f, k, a, b]
    Product,
    /// [f, x, p, n]
    Taylor,
    Opaque(String),
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Int(n) => write!(f, "{n}"),
            Expr::Rational(q) => write!(f, "{q}"),
            Expr::Decimal(d) => write!(f, "{d}"),
            Expr::Sym(s) => write!(f, "{s}"),
            Expr::Node(h, args) => {
                let name = match h {
                    Head::Builtin(n) => n.clone(),
                    Head::Call(n) => format!("call:{n}"),
                    Head::Opaque(n) => format!("opaque:{n}"),
                    other => format!("{other:?}"),
                };
                write!(f, "{name}(")?;
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{a}")?;
                }
                write!(f, ")")
            }
        }
    }
}

// ---- small builders for the corpus ----

pub fn int(n: i64) -> Expr {
    Expr::Int(BigInt::from(n))
}
pub fn big(s: &str) -> Expr {
    Expr::Int(s.parse().expect("corpus integer"))
}
pub fn rat(p: i64, q: i64) -> Expr {
    Expr::Rational(BigRational::new(p.into(), q.into()))
}
pub fn dec(s: &str) -> Expr {
    Expr::Decimal(s.to_string())
}
pub fn sym(s: &str) -> Expr {
    Expr::Sym(s.to_string())
}
pub fn node(h: Head, args: Vec<Expr>) -> Expr {
    Expr::Node(h, args)
}
pub fn add(a: Vec<Expr>) -> Expr {
    node(Head::Add, a)
}
pub fn mul(a: Vec<Expr>) -> Expr {
    node(Head::Mul, a)
}
pub fn sub(a: Expr, b: Expr) -> Expr {
    node(Head::Sub, vec![a, b])
}
pub fn div(a: Expr, b: Expr) -> Expr {
    node(Head::Div, vec![a, b])
}
pub fn pow(a: Expr, b: Expr) -> Expr {
    node(Head::Pow, vec![a, b])
}
pub fn neg(a: Expr) -> Expr {
    node(Head::Neg, vec![a])
}
pub fn f1(name: &str, a: Expr) -> Expr {
    node(Head::Builtin(name.to_string()), vec![a])
}
pub fn call(name: &str, a: Vec<Expr>) -> Expr {
    node(Head::Call(name.to_string()), a)
}
