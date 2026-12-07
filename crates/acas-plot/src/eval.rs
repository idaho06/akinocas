//! The f64 evaluator (implementation-plan P7.3; plotting.md §3; ADR 0028 §6).

use std::collections::HashMap;
use std::f64::consts::{E, PI};

use acas_expr::{Decimal, Expr, Head, Name};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use crate::PlotError;

/// π/180, the factor a trigonometric argument is scaled by in [`Angle::Degree`].
const DEG_TO_RAD: f64 = PI / 180.0;

/// The angle unit of the trigonometric functions' arguments, as the session's setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Angle {
    /// Arguments in radians.
    #[default]
    Radian,
    /// Arguments in degrees: `sin(90) = 1`.
    Degree,
}

/// An expression compiled for fast evaluation at f64 points.
#[derive(Debug, Clone)]
pub struct Compiled {
    root: Op,
}

/// Compiles `expr` over the variables `vars` (in that order) for [`Compiled::eval`].
pub fn compile(expr: &Expr, vars: &[Name], angle: Angle) -> Result<Compiled, PlotError> {
    let mut index = HashMap::with_capacity(vars.len());
    for (i, name) in vars.iter().enumerate() {
        index.entry(name.as_str()).or_insert(i);
    }
    let compiler = Compiler {
        vars: &index,
        angle,
    };
    Ok(Compiled {
        root: compiler.expr(expr)?,
    })
}

impl Compiled {
    /// The value at `args` (one per variable, in the order given to [`compile`]). Domain errors
    /// give `NaN`.
    pub fn eval(&self, args: &[f64]) -> f64 {
        self.root.eval(args)
    }
}

/// `cannot plot {what}`.
fn unsupported(what: &str) -> PlotError {
    PlotError::Unsupported(what.to_string())
}

/// Lowers the AST to an [`Op`] tree: numbers become constants, names become argument indices,
/// and the first error of a left-to-right, depth-first walk is returned.
struct Compiler<'a> {
    vars: &'a HashMap<&'a str, usize>,
    angle: Angle,
}

impl Compiler<'_> {
    /// Compiles one expression.
    fn expr(&self, expr: &Expr) -> Result<Op, PlotError> {
        match expr {
            Expr::Int(n) => Ok(Op::Const(bigint_to_f64(n))),
            Expr::Rational(r) => Ok(Op::Const(rational_to_f64(r))),
            Expr::Decimal(d) => Ok(Op::Const(decimal_to_f64(d))),
            Expr::Sym(name) => self.sym(name),
            Expr::Node(head, children) => self.node(head, children),
        }
    }

    /// Compiles a name: `pi` and `e` are constants, a plot variable reads its argument, `i` and
    /// `inf` have no real f64 value, anything else is free.
    fn sym(&self, name: &Name) -> Result<Op, PlotError> {
        let text = name.as_str();
        match text {
            "pi" => Ok(Op::Const(PI)),
            "e" => Ok(Op::Const(E)),
            _ => match self.vars.get(text) {
                Some(&i) => Ok(Op::Var(i)),
                None if text == "i" || text == "inf" => Err(unsupported(text)),
                None => Err(PlotError::FreeVariable(text.to_string())),
            },
        }
    }

    /// Compiles a node: the head is refused before its children when it has no f64 value, and
    /// the children are compiled left to right.
    fn node(&self, head: &Head, children: &[Expr]) -> Result<Op, PlotError> {
        match head {
            Head::Add => Ok(Op::Add(self.all(children)?)),
            Head::Mul => Ok(Op::Mul(self.all(children)?)),
            Head::Neg => Ok(Op::Neg(Box::new(self.one(children)?))),
            Head::Div => {
                let (a, b) = self.two(children)?;
                Ok(Op::Div(Box::new(a), Box::new(b)))
            }
            Head::Pow => {
                let (base, exponent) = self.two(children)?;
                let root = odd_root(&children[1]);
                Ok(Op::Pow(Box::new(base), Box::new(exponent), root))
            }
            Head::Factorial => Ok(Op::Factorial(Box::new(self.one(children)?))),
            Head::Fn(name) => self.fn_call(name, children),
            Head::Call(name) => Err(unsupported(name.as_str())),
            Head::Vector => Err(unsupported("a vector")),
            Head::Matrix => Err(unsupported("a matrix")),
            Head::Opaque(text) => Err(unsupported(text)),
            Head::Diff => Err(unsupported("diff")),
            Head::Integral => Err(unsupported("int")),
            Head::Limit => Err(unsupported("lim")),
            Head::Sum => Err(unsupported("sum")),
            Head::Product => Err(unsupported("prod")),
            Head::Taylor => Err(unsupported("taylor")),
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Define => {
                Err(unsupported("a relation"))
            }
        }
    }

    /// Compiles `Fn(name)[children…]`: an evaluable built-in function, or `cannot plot {name}`.
    fn fn_call(&self, name: &Name, children: &[Expr]) -> Result<Op, PlotError> {
        let text = name.as_str();
        let kind = fn_kind(text, children.len()).ok_or_else(|| unsupported(text))?;
        let mut ops = self.all(children)?;
        if self.angle == Angle::Degree && is_angle_fn(text) && ops.len() == 1 {
            let arg = ops.remove(0);
            ops.push(Op::Mul(vec![arg, Op::Const(DEG_TO_RAD)]));
        }
        Ok(Op::Fn(kind, ops))
    }

    /// Compiles children left to right; the first error wins.
    fn all(&self, children: &[Expr]) -> Result<Vec<Op>, PlotError> {
        children.iter().map(|child| self.expr(child)).collect()
    }

    /// Compiles the single child of a unary head.
    fn one(&self, children: &[Expr]) -> Result<Op, PlotError> {
        match children {
            [child] => self.expr(child),
            _ => Err(unsupported("a malformed node")),
        }
    }

    /// Compiles the two children of a binary head, left to right.
    fn two(&self, children: &[Expr]) -> Result<(Op, Op), PlotError> {
        match children {
            [a, b] => Ok((self.expr(a)?, self.expr(b)?)),
            _ => Err(unsupported("a malformed node")),
        }
    }
}

/// The compiled tree: numbers are already f64, names are already argument indices, so `eval`
/// neither walks the AST nor allocates.
#[derive(Debug, Clone)]
enum Op {
    /// A constant.
    Const(f64),
    /// The argument of the plot variable with this index.
    Var(usize),
    /// Sum of the children.
    Add(Vec<Op>),
    /// Negation.
    Neg(Box<Op>),
    /// Product of the children.
    Mul(Vec<Op>),
    /// Quotient.
    Div(Box<Op>, Box<Op>),
    /// Power; the optional root is the real odd root of a constant rational exponent.
    Pow(Box<Op>, Box<Op>, Option<OddRoot>),
    /// Factorial.
    Factorial(Box<Op>),
    /// A built-in function over its arguments.
    Fn(FnKind, Vec<Op>),
}

impl Op {
    /// The value at `args`; domain errors give `NaN`.
    fn eval(&self, args: &[f64]) -> f64 {
        match self {
            Op::Const(v) => *v,
            Op::Var(i) => args.get(*i).copied().unwrap_or(f64::NAN),
            Op::Add(ops) => ops.iter().map(|op| op.eval(args)).fold(0.0, |a, b| a + b),
            Op::Neg(op) => -op.eval(args),
            Op::Mul(ops) => ops.iter().map(|op| op.eval(args)).fold(1.0, |a, b| a * b),
            Op::Div(a, b) => a.eval(args) / b.eval(args),
            Op::Pow(base, exp, root) => {
                let x = base.eval(args);
                match root {
                    Some(root) => root.pow(x),
                    None => x.powf(exp.eval(args)),
                }
            }
            Op::Factorial(op) => factorial(op.eval(args)),
            Op::Fn(kind, ops) => kind.eval(ops, args),
        }
    }
}

/// The real odd root `x^(p/q)` of a constant rational exponent with an odd denominator q.
#[derive(Debug, Clone, Copy)]
struct OddRoot {
    /// `p/q` as f64.
    exp: f64,
    /// Whether p is odd, the sign a negative base takes.
    neg: bool,
}

impl OddRoot {
    /// `sign(x)^p · |x|^(p/q)`, so `(-8)^(1/3) = -2` and `(-8)^(2/3) = 4`.
    fn pow(&self, x: f64) -> f64 {
        if x >= 0.0 {
            x.powf(self.exp)
        } else {
            let m = x.abs().powf(self.exp);
            if self.neg { -m } else { m }
        }
    }
}

/// The exponent of a `Pow` as an exact rational, when it is constant: an `Int`, a `Rational`,
/// a quotient of those, or the negation of one.
fn rational_value(expr: &Expr) -> Option<BigRational> {
    match expr {
        Expr::Int(n) => Some(BigRational::from_integer(n.clone())),
        Expr::Rational(r) => Some(r.clone()),
        Expr::Node(Head::Div, cs) if cs.len() == 2 => {
            let num = rational_value(&cs[0])?;
            let den = rational_value(&cs[1])?;
            (den.numer().sign() != Sign::NoSign).then_some(num / den)
        }
        Expr::Node(Head::Neg, cs) if cs.len() == 1 => rational_value(&cs[0]).map(|r| -r),
        _ => None,
    }
}

/// The odd root of a `Pow` whose exponent is the constant rational p/q in lowest terms with q
/// odd, if any.
fn odd_root(exponent: &Expr) -> Option<OddRoot> {
    let r = rational_value(exponent)?;
    let p = r.numer();
    let q = r.denom();
    if !is_odd(q) {
        return None;
    }
    Some(OddRoot {
        exp: bigint_to_f64(p) / bigint_to_f64(q),
        neg: is_odd(p),
    })
}

/// Whether the integer is odd.
fn is_odd(n: &BigInt) -> bool {
    n.iter_u64_digits().next().is_some_and(|d| d % 2 == 1)
}

/// A `BigInt` as f64: the decimal string parses with correct rounding and saturates to ±inf,
/// so 10^400 is `inf`, not an error.
fn bigint_to_f64(n: &BigInt) -> f64 {
    n.to_string().parse::<f64>().unwrap_or(f64::NAN)
}

/// A rational as f64.
fn rational_to_f64(r: &BigRational) -> f64 {
    bigint_to_f64(r.numer()) / bigint_to_f64(r.denom())
}

/// The exact decimal `mantissa · 10^exp10` as f64.
fn decimal_to_f64(d: &Decimal) -> f64 {
    format!("{}e{}", d.mantissa, d.exp10)
        .parse::<f64>()
        .unwrap_or(f64::NAN)
}

/// `n!` for a non-negative integer `n` (exact to f64, `inf` from 171! on); `NaN` otherwise.
fn factorial(n: f64) -> f64 {
    if n.is_nan() || n < 0.0 || n.fract() != 0.0 {
        return f64::NAN;
    }
    if n >= 171.0 {
        return f64::INFINITY;
    }
    let mut r = 1.0;
    for i in 2..=(n as u64) {
        r *= i as f64;
    }
    r
}

/// `sign(x)`: −1, 0 or 1, with `sign(0) = 0` (`f64::signum` gives 1 at zero).
fn sign(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x.signum() }
}

/// The six trigonometric functions whose argument the angle unit scales.
fn is_angle_fn(name: &str) -> bool {
    matches!(name, "sin" | "cos" | "tan" | "cot" | "sec" | "csc")
}

/// The evaluable built-in function `name` called with `arity` arguments, if any.
fn fn_kind(name: &str, arity: usize) -> Option<FnKind> {
    let unary = |kind: FnKind| (arity == 1).then_some(kind);
    match name {
        "sqrt" => unary(FnKind::Sqrt),
        "exp" => unary(FnKind::Exp),
        "ln" => unary(FnKind::Ln),
        "log" if (1..=2).contains(&arity) => Some(FnKind::Log),
        "abs" => unary(FnKind::Abs),
        "sign" => unary(FnKind::Sign),
        "floor" => unary(FnKind::Floor),
        "ceil" => unary(FnKind::Ceil),
        "sin" => unary(FnKind::Sin),
        "cos" => unary(FnKind::Cos),
        "tan" => unary(FnKind::Tan),
        "cot" => unary(FnKind::Cot),
        "sec" => unary(FnKind::Sec),
        "csc" => unary(FnKind::Csc),
        "asin" => unary(FnKind::Asin),
        "acos" => unary(FnKind::Acos),
        "atan" => unary(FnKind::Atan),
        "acot" => unary(FnKind::Acot),
        "sinh" => unary(FnKind::Sinh),
        "cosh" => unary(FnKind::Cosh),
        "tanh" => unary(FnKind::Tanh),
        "coth" => unary(FnKind::Coth),
        "asinh" => unary(FnKind::Asinh),
        "acosh" => unary(FnKind::Acosh),
        "atanh" => unary(FnKind::Atanh),
        "max" if arity >= 2 => Some(FnKind::Max),
        "min" if arity >= 2 => Some(FnKind::Min),
        "mod" if arity == 2 => Some(FnKind::Mod),
        _ => None,
    }
}

/// An evaluable built-in function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FnKind {
    /// `sqrt(x)`.
    Sqrt,
    /// `exp(x)`.
    Exp,
    /// `ln(x)`.
    Ln,
    /// `log(x)` or `log(x, b)`.
    Log,
    /// `abs(x)`.
    Abs,
    /// `sign(x)`.
    Sign,
    /// `floor(x)`.
    Floor,
    /// `ceil(x)`.
    Ceil,
    /// `sin(x)`.
    Sin,
    /// `cos(x)`.
    Cos,
    /// `tan(x)`.
    Tan,
    /// `cot(x) = 1/tan(x)`.
    Cot,
    /// `sec(x) = 1/cos(x)`.
    Sec,
    /// `csc(x) = 1/sin(x)`.
    Csc,
    /// `asin(x)`.
    Asin,
    /// `acos(x)`.
    Acos,
    /// `atan(x)`.
    Atan,
    /// `acot(x) = atan(1/x)`.
    Acot,
    /// `sinh(x)`.
    Sinh,
    /// `cosh(x)`.
    Cosh,
    /// `tanh(x)`.
    Tanh,
    /// `coth(x) = 1/tanh(x)`.
    Coth,
    /// `asinh(x)`.
    Asinh,
    /// `acosh(x)`.
    Acosh,
    /// `atanh(x)`.
    Atanh,
    /// `max(x, …)`.
    Max,
    /// `min(x, …)`.
    Min,
    /// `mod(a, b) = a − b·floor(a/b)`.
    Mod,
}

impl FnKind {
    /// The value of the function over its compiled arguments; domain errors give `NaN`.
    fn eval(&self, ops: &[Op], args: &[f64]) -> f64 {
        fn one(ops: &[Op], args: &[f64], f: fn(f64) -> f64) -> f64 {
            match ops {
                [op] => f(op.eval(args)),
                _ => f64::NAN,
            }
        }
        match self {
            FnKind::Sqrt => one(ops, args, f64::sqrt),
            FnKind::Exp => one(ops, args, f64::exp),
            FnKind::Ln => one(ops, args, f64::ln),
            FnKind::Log => match ops {
                [x] => x.eval(args).ln(),
                [x, base] => x.eval(args).ln() / base.eval(args).ln(),
                _ => f64::NAN,
            },
            FnKind::Abs => one(ops, args, f64::abs),
            FnKind::Sign => one(ops, args, sign),
            FnKind::Floor => one(ops, args, f64::floor),
            FnKind::Ceil => one(ops, args, f64::ceil),
            FnKind::Sin => one(ops, args, f64::sin),
            FnKind::Cos => one(ops, args, f64::cos),
            FnKind::Tan => one(ops, args, f64::tan),
            FnKind::Cot => one(ops, args, |x| 1.0 / x.tan()),
            FnKind::Sec => one(ops, args, |x| 1.0 / x.cos()),
            FnKind::Csc => one(ops, args, |x| 1.0 / x.sin()),
            FnKind::Asin => one(ops, args, f64::asin),
            FnKind::Acos => one(ops, args, f64::acos),
            FnKind::Atan => one(ops, args, f64::atan),
            FnKind::Acot => one(ops, args, |x| (1.0 / x).atan()),
            FnKind::Sinh => one(ops, args, f64::sinh),
            FnKind::Cosh => one(ops, args, f64::cosh),
            FnKind::Tanh => one(ops, args, f64::tanh),
            FnKind::Coth => one(ops, args, |x| 1.0 / x.tanh()),
            FnKind::Asinh => one(ops, args, f64::asinh),
            FnKind::Acosh => one(ops, args, f64::acosh),
            FnKind::Atanh => one(ops, args, f64::atanh),
            FnKind::Max => ops
                .iter()
                .map(|op| op.eval(args))
                .fold(f64::NEG_INFINITY, f64::max),
            FnKind::Min => ops
                .iter()
                .map(|op| op.eval(args))
                .fold(f64::INFINITY, f64::min),
            FnKind::Mod => match ops {
                [a, b] => {
                    let (a, b) = (a.eval(args), b.eval(args));
                    a - b * (a / b).floor()
                }
                _ => f64::NAN,
            },
        }
    }
}
