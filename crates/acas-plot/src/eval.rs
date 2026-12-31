//! The f64 evaluator. A curve is real-valued: an expression with a complex node anywhere — the
//! symbol `i`, or a call of `re`/`im`/`conj`/`phase` — is compiled as one complex tree (see
//! [`crate::complex`]), whose parts `re`/`im`/`phase`/`abs` read as f64; a value that is not
//! real is `NaN`, a gap in the curve.

use std::collections::HashMap;
use std::f64::consts::{E, PI};

use acas_expr::{ChainKind, Expr, Head, Name, names};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use num_traits::ToPrimitive;

use crate::PlotError;
use crate::complex::{COp, ComplexCompiler};

/// π/180, the factor a trigonometric argument is scaled by in [`Angle::Degree`].
pub(crate) const DEG_TO_RAD: f64 = PI / 180.0;

/// 180/π, the factor an inverse trigonometric function's value is scaled by in
/// [`Angle::Degree`].
pub(crate) const RAD_TO_DEG: f64 = 1.0 / DEG_TO_RAD;

// Euler's constant: the one in `std` is private.
#[allow(clippy::approx_constant)]
pub(crate) const EULER_GAMMA_VALUE: f64 = 0.577_215_664_901_532_9;

// Catalan's constant, which `std` does not have.
pub(crate) const CATALAN_VALUE: f64 = 0.915_965_594_177_219;

/// The f64 value of the angle unit constant `deg` or `rad` in `angle`: the mode's own unit is
/// 1, the other converts.
pub(crate) fn angle_unit_value(text: &str, angle: Angle) -> f64 {
    match (text, angle) {
        ("deg", Angle::Radian) => DEG_TO_RAD,
        ("rad", Angle::Degree) => 1.0 / DEG_TO_RAD,
        _ => 1.0,
    }
}

/// The angle unit of the trigonometric functions: the unit their arguments are read in and
/// the inverse functions answer in, as the session's setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Angle {
    /// Arguments and inverse values in radians.
    #[default]
    Radian,
    /// Arguments and inverse values in degrees: `sin(90) = 1`, `asin(1) = 90`.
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

/// The value of `expr` as a constant, compiled with no variables and evaluated in `angle`;
/// [`PlotError::NotFinite`] when the value is not finite.
pub fn eval_const(expr: &Expr, angle: Angle) -> Result<f64, PlotError> {
    let value = compile(expr, &[], angle)?.eval(&[]);
    if value.is_finite() {
        Ok(value)
    } else {
        Err(PlotError::NotFinite)
    }
}

/// A parametric curve's parameter range `(min, max)`: each side of `range` evaluated as a
/// constant in `angle`, falling back to −π (the minimum) or π (the maximum) on any error;
/// `(−π, π)` when `range` is absent.
pub fn param_range(range: Option<&(Expr, Expr)>, angle: Angle) -> (f64, f64) {
    match range {
        None => (-PI, PI),
        Some((lo, hi)) => (
            eval_const(lo, angle).unwrap_or(-PI),
            eval_const(hi, angle).unwrap_or(PI),
        ),
    }
}

/// Lowers the AST to an [`Op`] tree: numbers become constants, names become argument indices,
/// and the first error of a left-to-right, depth-first walk is returned.
pub(crate) struct Compiler<'a> {
    /// The plot variable name → argument index map.
    pub(crate) vars: &'a HashMap<&'a str, usize>,
    /// The angle unit of the trigonometric functions' arguments and inverse values.
    pub(crate) angle: Angle,
}

impl<'a> Compiler<'a> {
    /// The complex compiler sharing this one's variable map and angle unit.
    fn complex(&self) -> ComplexCompiler<'a> {
        ComplexCompiler {
            vars: self.vars,
            angle: self.angle,
        }
    }

    /// Compiles one expression, folding a node whose children all compiled to constants into a
    /// single constant. A complex-part function reads its argument through the complex
    /// compiler, and an expression with a complex node anywhere compiles as one complex tree;
    /// an expression without one takes the real path below, unchanged.
    fn expr(&self, expr: &Expr) -> Result<Op, PlotError> {
        let op = match expr {
            Expr::Node(Head::Fn(name), children)
                if children.len() == 1 && matches!(name.as_str(), "re" | "im" | "phase") =>
            {
                let part = match name.as_str() {
                    "re" => Part::Re,
                    "im" => Part::Im,
                    _ => Part::Arg,
                };
                Op::Part(part, Box::new(self.complex().expr(&children[0])?))
            }
            // `abs` of an expression with a complex node is the complex modulus.
            Expr::Node(Head::Fn(name), children)
                if children.len() == 1
                    && name.as_str() == "abs"
                    && contains_complex(&children[0]) =>
            {
                Op::Part(Part::Abs, Box::new(self.complex().expr(&children[0])?))
            }
            // Any other expression with a complex node anywhere — `conj(z)` included, as a
            // complex-part function — is one complex tree whose value reads as real.
            _ if contains_complex(expr) => Op::Real(Box::new(self.complex().expr(expr)?)),
            Expr::Int(n) => Op::Const(bigint_to_f64(n)),
            Expr::Rational(r) => Op::Const(rational_to_f64(r)),
            Expr::Decimal(d) => Op::Const(d.to_f64()),
            Expr::Sym(name) => self.sym(name)?,
            Expr::Node(head, children) => self.node(head, children)?,
        };
        Ok(fold(op))
    }

    /// Compiles a name: `pi` and `e` are constants, `deg` and `rad` are the angle unit for the
    /// compiler's [`Angle`] — the mode's own unit is 1, the other converts — a plot variable
    /// reads its argument, the reserved constants `inf`, `zoo` and `nan` have no f64 value
    /// (`i` never reaches here: the complex hook of [`Compiler::expr`] compiles it), anything else
    /// is free.
    fn sym(&self, name: &Name) -> Result<Op, PlotError> {
        let text = name.as_str();
        match text {
            "pi" => Ok(Op::Const(PI)),
            names::EULER_GAMMA => Ok(Op::Const(EULER_GAMMA_VALUE)),
            names::CATALAN_CONSTANT => Ok(Op::Const(CATALAN_VALUE)),
            "e" => Ok(Op::Const(E)),
            "deg" | "rad" => Ok(Op::Const(angle_unit_value(text, self.angle))),
            _ => match self.vars.get(text) {
                Some(&i) => Ok(Op::Var(i)),
                None if names::CONSTANTS.contains(&text) => Err(PlotError::unsupported(text)),
                None => Err(PlotError::FreeVariable(text.to_string())),
            },
        }
    }

    /// Compiles a node: the head is refused before its children when it has no f64 value, and
    /// the children are compiled left to right.
    pub(crate) fn node(&self, head: &Head, children: &[Expr]) -> Result<Op, PlotError> {
        match head {
            Head::Add => Ok(Op::Add(self.all(children)?)),
            Head::Mul => Ok(Op::Mul(self.all(children)?)),
            Head::Neg => Ok(Op::Neg(Box::new(self.one(children)?))),
            Head::Div => {
                let (a, b) = self.two(children)?;
                Ok(Op::Div(Box::new(self.expr(a)?), Box::new(self.expr(b)?)))
            }
            Head::Pow => {
                let (base, exponent) = self.two(children)?;
                let base = self.expr(base)?;
                // A constant integer exponent that fits an i32 becomes an integer power, which
                // takes precedence over the odd root of an integer exponent (q = 1).
                if let Some(n) = integer_exponent(exponent) {
                    return Ok(Op::PowI(Box::new(base), n));
                }
                // A constant rational exponent with an odd denominator becomes the real odd
                // root and is never compiled as an exponent.
                let exp = match odd_root(exponent) {
                    Some(root) => PowExp::Root(root),
                    None => PowExp::Exp(Box::new(self.expr(exponent)?)),
                };
                Ok(Op::Pow(Box::new(base), exp))
            }
            Head::Factorial => Ok(Op::Factorial(Box::new(self.one(children)?))),
            Head::DoubleFactorial => Ok(Op::DoubleFactorial(Box::new(self.one(children)?))),
            // A transpose has no f64 value: refused under its function name.
            Head::Transpose => Err(PlotError::unsupported(names::TRANSPOSE_FUNCTION)),
            // A declaration states an assumption; it
            // has no f64 value to plot.
            Head::Declare => Err(PlotError::unsupported("a declaration")),
            Head::Chain(_) => Err(PlotError::unsupported("an inequality")),
            Head::Fn(name) => self.fn_call(name, children),
            Head::Call(name) => Err(PlotError::unsupported(name.as_str())),
            Head::Vector => Err(PlotError::unsupported("a vector")),
            Head::Matrix => Err(PlotError::unsupported("a matrix")),
            Head::Opaque(text) => Err(PlotError::unsupported(text)),
            Head::Diff => Err(PlotError::unsupported("diff")),
            Head::Integral => Err(PlotError::unsupported("int")),
            Head::Limit => Err(PlotError::unsupported("lim")),
            Head::Sum => Err(PlotError::unsupported("sum")),
            Head::Product => Err(PlotError::unsupported("prod")),
            Head::Taylor => Err(PlotError::unsupported("taylor")),
            Head::Eq
            | Head::Ne
            | Head::Lt
            | Head::Le
            | Head::Gt
            | Head::Ge
            | Head::Define
            | Head::And
            | Head::Or => Err(PlotError::unsupported("a relation")),
        }
    }

    /// Compiles `Fn(name)[children…]`: a `piecewise(…)` call, an evaluable built-in function,
    /// or `cannot plot {name}`.
    pub(crate) fn fn_call(&self, name: &Name, children: &[Expr]) -> Result<Op, PlotError> {
        let text = name.as_str();
        if names::is_piecewise_function(text) {
            return self.piecewise(children);
        }
        let kind = fn_kind(text, children.len()).ok_or_else(|| PlotError::unsupported(text))?;
        let mut ops = self.all(children)?;
        if self.angle == Angle::Degree && is_angle_fn(text) && ops.len() == 1 {
            let arg = ops.remove(0);
            ops.push(fold(Op::Mul(vec![arg, Op::Const(DEG_TO_RAD)])));
        }
        let op = Op::Fn(kind, ops);
        // An inverse trigonometric function answers an angle, so the degree mode scales its
        // value by 180/π rather than its argument.
        if self.angle == Angle::Degree && is_inverse_angle_fn(text) {
            return Ok(fold(Op::Mul(vec![fold(op), Op::Const(RAD_TO_DEG)])));
        }
        Ok(op)
    }

    /// Compiles `piecewise(v1, c1, v2, c2, …[else])` left to right, so the first error wins: the
    /// value/condition pairs become the cases, an odd final child the else value.
    fn piecewise(&self, children: &[Expr]) -> Result<Op, PlotError> {
        let (pairs, rest) = children.as_chunks::<2>();
        let mut cases = Vec::new();
        for [value_expr, cond_expr] in pairs {
            let value = self.expr(value_expr)?;
            let cond = self.condition(cond_expr)?;
            cases.push((cond, value));
        }
        let otherwise = match rest {
            [else_value] => Some(Box::new(self.expr(else_value)?)),
            _ => None,
        };
        Ok(Op::Piecewise { cases, otherwise })
    }

    /// Compiles a piecewise condition: a relation node with exactly two sides, an `and`/`or`
    /// of conditions, or a chain (the conjunction of its two relations); anything else is
    /// `cannot plot a condition`.
    fn condition(&self, expr: &Expr) -> Result<Cond, PlotError> {
        let Expr::Node(head, children) = expr else {
            return Err(PlotError::unsupported("a condition"));
        };
        match head {
            Head::And => Ok(Cond::All(self.conditions(children)?)),
            Head::Or => Ok(Cond::Any(self.conditions(children)?)),
            Head::Chain(kind) => self.chain(kind, children),
            _ => self.relation(head, children),
        }
    }

    /// Compiles a relation node `lhs rel rhs` as a condition, its sides as ordinary
    /// expressions.
    fn relation(&self, head: &Head, children: &[Expr]) -> Result<Cond, PlotError> {
        let rel = match head {
            Head::Eq => Rel::Eq,
            Head::Ne => Rel::Ne,
            Head::Lt => Rel::Lt,
            Head::Le => Rel::Le,
            Head::Gt => Rel::Gt,
            Head::Ge => Rel::Ge,
            _ => return Err(PlotError::unsupported("a condition")),
        };
        let [lhs, rhs] = children else {
            return Err(PlotError::unsupported("a condition"));
        };
        Ok(Cond::Rel {
            rel,
            lhs: Box::new(self.expr(lhs)?),
            rhs: Box::new(self.expr(rhs)?),
        })
    }

    /// Compiles a chain `a ? middle ? b` as the conjunction of its two relations `a ? middle`
    /// and `middle ? b`.
    fn chain(&self, kind: &ChainKind, children: &[Expr]) -> Result<Cond, PlotError> {
        let [a, middle, b] = children else {
            return Err(PlotError::unsupported("a condition"));
        };
        let lower = if kind.lower_closed() {
            Rel::Le
        } else {
            Rel::Lt
        };
        let upper = if kind.upper_closed() {
            Rel::Le
        } else {
            Rel::Lt
        };
        let middle = self.expr(middle)?;
        Ok(Cond::All(vec![
            Cond::Rel {
                rel: lower,
                lhs: Box::new(self.expr(a)?),
                rhs: Box::new(middle.clone()),
            },
            Cond::Rel {
                rel: upper,
                lhs: Box::new(middle),
                rhs: Box::new(self.expr(b)?),
            },
        ]))
    }

    /// Compiles children as conditions left to right; the first error wins.
    fn conditions(&self, children: &[Expr]) -> Result<Vec<Cond>, PlotError> {
        children.iter().map(|child| self.condition(child)).collect()
    }

    /// Compiles children left to right; the first error wins.
    fn all(&self, children: &[Expr]) -> Result<Vec<Op>, PlotError> {
        children.iter().map(|child| self.expr(child)).collect()
    }

    /// Compiles the single child of a unary head.
    fn one(&self, children: &[Expr]) -> Result<Op, PlotError> {
        match children {
            [child] => self.expr(child),
            _ => Err(PlotError::unsupported("a malformed node")),
        }
    }

    /// The two children of a binary head, left to right.
    fn two<'e>(&self, children: &'e [Expr]) -> Result<(&'e Expr, &'e Expr), PlotError> {
        match children {
            [a, b] => Ok((a, b)),
            _ => Err(PlotError::unsupported("a malformed node")),
        }
    }
}

/// Whether `expr` has a complex node anywhere in its subtree: the symbol `i`, or a call of
/// `re`/`im`/`conj`/`phase`.
fn contains_complex(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(name) => name.as_str() == "i",
        Expr::Node(Head::Fn(name), _) => names::COMPLEX_PART_FUNCTIONS.contains(&name.as_str()),
        Expr::Node(_, children) => children.iter().any(contains_complex),
        _ => false,
    }
}

/// The compiled tree: numbers are already f64, names are already argument indices, so `eval`
/// neither walks the AST nor allocates.
#[derive(Debug, Clone)]
pub(crate) enum Op {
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
    /// Quotient; a zero divisor is `NaN`, a pole is a gap in the curve.
    Div(Box<Op>, Box<Op>),
    /// Power with its exponent.
    Pow(Box<Op>, PowExp),
    /// Power with a constant integer exponent.
    PowI(Box<Op>, i32),
    /// Factorial.
    Factorial(Box<Op>),
    /// Double factorial.
    DoubleFactorial(Box<Op>),
    /// A built-in function over its arguments.
    Fn(FnKind, Vec<Op>),
    /// A real-valued part of a complex tree: `re`/`im`/`phase` of its argument, or `abs` of an
    /// argument with a complex node.
    Part(Part, Box<COp>),
    /// A complex tree whose value the curve reads as real: the real part when the imaginary
    /// part is negligible, `NaN` (a gap) when it is not.
    Real(Box<COp>),
    /// `piecewise(v1, c1, …[else])`: the value of the first case whose condition holds, the else
    /// value when none does, `NaN` (a gap in the curve) when there is no else. Only the chosen
    /// value is evaluated, so an unchosen case's `NaN` never leaks.
    Piecewise {
        /// The `(condition, value)` cases, in order.
        cases: Vec<(Cond, Op)>,
        /// The final `else` value, when the argument count is odd.
        otherwise: Option<Box<Op>>,
    },
}

/// A piecewise condition: a relation `lhs rel rhs`, a conjunction `All` of conditions or a
/// disjunction `Any` of them. A `NaN` on either side of a relation makes it false, `/=`
/// included, so an undefined side never selects its case.
#[derive(Debug, Clone)]
pub(crate) enum Cond {
    /// A relation `lhs rel rhs`: it holds at a point when the relation does.
    Rel {
        /// The relation.
        rel: Rel,
        /// The left side.
        lhs: Box<Op>,
        /// The right side.
        rhs: Box<Op>,
    },
    /// A conjunction: it holds where every child holds.
    All(Vec<Cond>),
    /// A disjunction: it holds where any child holds.
    Any(Vec<Cond>),
}

/// The six relations a piecewise condition compares with, matching the relation heads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rel {
    /// `=`.
    Eq,
    /// `≠` (`/=`).
    Ne,
    /// `<`.
    Lt,
    /// `≤`.
    Le,
    /// `>`.
    Gt,
    /// `≥`.
    Ge,
}

impl Cond {
    /// Whether the condition holds at `args`.
    fn holds(&self, args: &[f64]) -> bool {
        match self {
            Cond::Rel { rel, lhs, rhs } => {
                let (a, b) = (lhs.eval(args), rhs.eval(args));
                !a.is_nan() && !b.is_nan() && rel.holds(a, b)
            }
            Cond::All(conds) => conds.iter().all(|cond| cond.holds(args)),
            Cond::Any(conds) => conds.iter().any(|cond| cond.holds(args)),
        }
    }
}

impl Rel {
    /// Whether `a rel b` holds, for non-`NaN` `a` and `b`.
    fn holds(self, a: f64, b: f64) -> bool {
        match self {
            Rel::Eq => a == b,
            Rel::Ne => a != b,
            Rel::Lt => a < b,
            Rel::Le => a <= b,
            Rel::Gt => a > b,
            Rel::Ge => a >= b,
        }
    }
}

/// The real-valued part of a complex value a [`Op::Part`] node reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// The real part.
    Re,
    /// The imaginary part.
    Im,
    /// The argument.
    Arg,
    /// The modulus.
    Abs,
}

impl Op {
    /// The value at `args`; domain errors give `NaN`.
    pub(crate) fn eval(&self, args: &[f64]) -> f64 {
        match self {
            Op::Const(v) => *v,
            Op::Var(i) => args.get(*i).copied().unwrap_or(f64::NAN),
            Op::Add(ops) => ops.iter().map(|op| op.eval(args)).fold(0.0, |a, b| a + b),
            Op::Neg(op) => -op.eval(args),
            Op::Mul(ops) => ops.iter().map(|op| op.eval(args)).fold(1.0, |a, b| a * b),
            Op::Div(a, b) => a.eval(args) / b.eval(args),
            Op::Pow(base, exp) => match exp {
                PowExp::Exp(exp) => base.eval(args).powf(exp.eval(args)),
                PowExp::Root(root) => root.pow(base.eval(args)),
            },
            Op::PowI(base, n) => base.eval(args).powi(*n),
            Op::Factorial(op) => factorial(op.eval(args)),
            Op::DoubleFactorial(op) => double_factorial(op.eval(args)),
            Op::Fn(kind, ops) => kind.eval(ops, args),
            Op::Part(part, cop) => {
                let z = cop.eval(args);
                match part {
                    Part::Re => z.re,
                    Part::Im => z.im,
                    Part::Arg => crate::complex::upper(z).arg(),
                    Part::Abs => z.norm(),
                }
            }
            Op::Real(cop) => {
                let z = cop.eval(args);
                if z.im.abs() <= 1e-12 * z.re.abs().max(1.0) {
                    z.re
                } else {
                    f64::NAN
                }
            }
            Op::Piecewise { cases, otherwise } => {
                for (cond, value) in cases {
                    if cond.holds(args) {
                        return value.eval(args);
                    }
                }
                match otherwise {
                    Some(op) => op.eval(args),
                    None => f64::NAN,
                }
            }
        }
    }
}

/// Whether the tree reads a plot variable.
pub(crate) fn op_has_vars(op: &Op) -> bool {
    match op {
        Op::Const(_) => false,
        Op::Var(_) => true,
        Op::Add(ops) | Op::Mul(ops) | Op::Fn(_, ops) => ops.iter().any(op_has_vars),
        Op::Neg(a) | Op::Factorial(a) | Op::DoubleFactorial(a) => op_has_vars(a),
        Op::Div(a, b) => op_has_vars(a) || op_has_vars(b),
        Op::Pow(a, PowExp::Exp(b)) => op_has_vars(a) || op_has_vars(b),
        Op::Pow(a, PowExp::Root(_)) | Op::PowI(a, _) => op_has_vars(a),
        Op::Part(_, cop) | Op::Real(cop) => cop.has_vars(),
        Op::Piecewise { cases, otherwise } => {
            cases
                .iter()
                .any(|(cond, value)| cond_has_vars(cond) || op_has_vars(value))
                || otherwise.as_ref().is_some_and(|op| op_has_vars(op))
        }
    }
}

/// Whether the condition reads a plot variable.
fn cond_has_vars(cond: &Cond) -> bool {
    match cond {
        Cond::Rel { lhs, rhs, .. } => op_has_vars(lhs) || op_has_vars(rhs),
        Cond::All(conds) | Cond::Any(conds) => conds.iter().any(cond_has_vars),
    }
}

/// The exponent of a [`Op::Pow`].
#[derive(Debug, Clone)]
pub(crate) enum PowExp {
    /// A general exponent.
    Exp(Box<Op>),
    /// The real odd root of a constant rational exponent, replacing the exponent.
    Root(OddRoot),
}

/// The real odd root `x^(p/q)` of a constant rational exponent with an odd denominator q.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OddRoot {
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

/// Whether `op` is a constant.
fn is_const(op: &Op) -> bool {
    matches!(op, Op::Const(_))
}

/// Whether the condition is a constant.
fn cond_is_const(cond: &Cond) -> bool {
    match cond {
        Cond::Rel { lhs, rhs, .. } => is_const(lhs) && is_const(rhs),
        Cond::All(conds) | Cond::Any(conds) => conds.iter().all(cond_is_const),
    }
}

/// Folds `op` to a constant when all its children are constants: the node is evaluated once,
/// here at compile time, with the same [`Op::eval`] the runtime uses. A leaf is returned as it
/// is — a variable has no value without its arguments.
fn fold(op: Op) -> Op {
    let children_const = match &op {
        Op::Const(_) | Op::Var(_) => return op,
        Op::Add(ops) | Op::Mul(ops) | Op::Fn(_, ops) => ops.iter().all(is_const),
        Op::Neg(a) | Op::Factorial(a) | Op::DoubleFactorial(a) => is_const(a),
        Op::Div(a, b) => is_const(a) && is_const(b),
        Op::Pow(a, PowExp::Exp(b)) => is_const(a) && is_const(b),
        Op::Pow(a, PowExp::Root(_)) | Op::PowI(a, _) => is_const(a),
        Op::Part(_, cop) | Op::Real(cop) => !cop.has_vars(),
        Op::Piecewise { cases, otherwise } => {
            cases
                .iter()
                .all(|(cond, value)| cond_is_const(cond) && is_const(value))
                && otherwise.as_ref().is_none_or(|op| is_const(op))
        }
    };
    if children_const {
        Op::Const(op.eval(&[]))
    } else {
        op
    }
}

/// The exponent of a `Pow` as an `i32`, when it is a constant integer that fits in one.
pub(crate) fn integer_exponent(exponent: &Expr) -> Option<i32> {
    let r = rational_value(exponent)?;
    if !r.is_integer() {
        return None;
    }
    i32::try_from(r.numer()).ok()
}

/// The exponent of a `Pow` as an exact rational, when it is constant: an `Int`, a `Rational`,
/// a quotient of those, or the negation of one.
pub(crate) fn rational_value(expr: &Expr) -> Option<BigRational> {
    match expr {
        Expr::Int(n) => Some(BigRational::from_integer(n.clone())),
        Expr::Rational(r) => Some(r.clone()),
        Expr::Node(Head::Div, cs) if cs.len() == 2 => {
            let num = rational_value(&cs[0])?;
            let den = rational_value(&cs[1])?;
            (den.numer().sign() != Sign::NoSign).then(|| num / den)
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
    if !q.bit(0) {
        return None;
    }
    Some(OddRoot {
        exp: bigint_to_f64(p) / bigint_to_f64(q),
        neg: p.bit(0),
    })
}

/// A `BigInt` as f64: the decimal string parses with correct rounding and saturates to ±inf,
/// so 10^400 is `inf`, not an error.
pub(crate) fn bigint_to_f64(n: &BigInt) -> f64 {
    n.to_string().parse::<f64>().unwrap_or(f64::NAN)
}

/// A rational as f64, via [`ToPrimitive::to_f64`] on the `BigRational` itself: num-rational
/// scales numerator and denominator to a common magnitude before dividing, so a ratio whose
/// parts each overflow an f64 — `(10^400 + 1) / 10^399` — keeps its value instead of becoming
/// `inf / inf = NaN`. `NaN` only when the conversion truly fails.
pub(crate) fn rational_to_f64(r: &BigRational) -> f64 {
    r.to_f64().unwrap_or(f64::NAN)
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

/// `n!!` for a whole `n ≥ −1` (`(−1)!! = 0!! = 1`, `inf` from 301!! on); `NaN` otherwise.
fn double_factorial(n: f64) -> f64 {
    if n.is_nan() || n < -1.0 || n.fract() != 0.0 {
        return f64::NAN;
    }
    if n >= 301.0 {
        return f64::INFINITY;
    }
    (1..=n as i64).rev().step_by(2).map(|k| k as f64).product()
}

/// `sign(x)`: −1, 0 or 1, with `sign(0) = 0` (`f64::signum` gives 1 at zero).
fn sign(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x.signum() }
}

/// `step(x)`: 0 for x < 0, 1/2 at 0, 1 for x > 0; `NaN` stays `NaN`.
fn step(x: f64) -> f64 {
    sign(x) / 2.0 + 0.5
}

/// The larger of `a` and `b`, or `NaN` when either is `NaN` (`f64::max` skips NaN).
fn max_nan(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// The smaller of `a` and `b`, or `NaN` when either is `NaN` (`f64::min` skips NaN).
fn min_nan(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// The six trigonometric functions whose argument the angle unit scales.
pub(crate) fn is_angle_fn(name: &str) -> bool {
    names::ANGLE_FUNCTIONS.contains(&name)
}

/// The six inverse trigonometric functions whose value the angle unit scales.
pub(crate) fn is_inverse_angle_fn(name: &str) -> bool {
    names::INVERSE_ANGLE_FUNCTIONS.contains(&name)
}

/// The evaluable built-in function `name` called with `arity` arguments, if any. The arity is
/// the one [`names::builtin_accepts`] prescribes for the built-in function.
fn fn_kind(name: &str, arity: usize) -> Option<FnKind> {
    if !names::builtin_accepts(name, arity) {
        return None;
    }
    match name {
        "sqrt" => Some(FnKind::Unary(f64::sqrt)),
        "exp" => Some(FnKind::Unary(f64::exp)),
        "ln" => Some(FnKind::Unary(f64::ln)),
        "log" => Some(FnKind::Log),
        "abs" => Some(FnKind::Unary(f64::abs)),
        "sign" => Some(FnKind::Unary(sign)),
        "floor" => Some(FnKind::Unary(f64::floor)),
        "ceil" => Some(FnKind::Unary(f64::ceil)),
        "sin" => Some(FnKind::Unary(f64::sin)),
        "cos" => Some(FnKind::Unary(f64::cos)),
        "tan" => Some(FnKind::Unary(f64::tan)),
        "cot" => Some(FnKind::Unary(|x| 1.0 / x.tan())),
        "sec" => Some(FnKind::Unary(|x| 1.0 / x.cos())),
        "csc" => Some(FnKind::Unary(|x| 1.0 / x.sin())),
        "sech" => Some(FnKind::Unary(|x| 1.0 / x.cosh())),
        "csch" => Some(FnKind::Unary(|x| 1.0 / x.sinh())),
        "asin" => Some(FnKind::Unary(f64::asin)),
        "acos" => Some(FnKind::Unary(f64::acos)),
        "atan" => Some(FnKind::Unary(f64::atan)),
        "acot" => Some(FnKind::Unary(|x| (1.0 / x).atan())),
        "asec" => Some(FnKind::Unary(|x| (1.0 / x).acos())),
        "acsc" => Some(FnKind::Unary(|x| (1.0 / x).asin())),
        "sinh" => Some(FnKind::Unary(f64::sinh)),
        "cosh" => Some(FnKind::Unary(f64::cosh)),
        "tanh" => Some(FnKind::Unary(f64::tanh)),
        "coth" => Some(FnKind::Unary(|x| 1.0 / x.tanh())),
        "asinh" => Some(FnKind::Unary(f64::asinh)),
        "acosh" => Some(FnKind::Unary(f64::acosh)),
        "atanh" => Some(FnKind::Unary(f64::atanh)),
        "acoth" => Some(FnKind::Unary(|x| (1.0 / x).atanh())),
        "asech" => Some(FnKind::Unary(|x| (1.0 / x).acosh())),
        "acsch" => Some(FnKind::Unary(|x| (1.0 / x).asinh())),
        "step" => Some(FnKind::Unary(step)),
        "max" => Some(FnKind::Max),
        "min" => Some(FnKind::Min),
        "mod" => Some(FnKind::Mod),
        "chi" => Some(FnKind::Chi),
        _ => None,
    }
}

/// An evaluable built-in function.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FnKind {
    /// A unary function applied to its single argument.
    Unary(fn(f64) -> f64),
    /// `log(x)` or `log(x, b)`.
    Log,
    /// `max(x, …)`; `NaN` when any argument is `NaN`.
    Max,
    /// `min(x, …)`; `NaN` when any argument is `NaN`.
    Min,
    /// `mod(a, b) = a − b·floor(a/b)`.
    Mod,
    /// `chi(a, x, b) = step(x − a) − step(x − b)`; `NaN` when any argument is `NaN`.
    Chi,
}

impl FnKind {
    /// The value of the function over its compiled arguments; domain errors give `NaN`.
    fn eval(&self, ops: &[Op], args: &[f64]) -> f64 {
        match self {
            FnKind::Unary(f) => match ops {
                [op] => f(op.eval(args)),
                _ => f64::NAN,
            },
            FnKind::Log => match ops {
                [x] => x.eval(args).ln(),
                [x, base] => x.eval(args).ln() / base.eval(args).ln(),
                _ => f64::NAN,
            },
            FnKind::Max => ops
                .iter()
                .map(|op| op.eval(args))
                .fold(f64::NEG_INFINITY, max_nan),
            FnKind::Min => ops
                .iter()
                .map(|op| op.eval(args))
                .fold(f64::INFINITY, min_nan),
            FnKind::Mod => match ops {
                [a, b] => {
                    let (a, b) = (a.eval(args), b.eval(args));
                    a - b * (a / b).floor()
                }
                _ => f64::NAN,
            },
            FnKind::Chi => match ops {
                [a, x, b] => {
                    let (a, x, b) = (a.eval(args), x.eval(args), b.eval(args));
                    step(x - a) - step(x - b)
                }
                _ => f64::NAN,
            },
        }
    }
}
