//! The complex f64 evaluator: a [`COp`] tree compiled from an `Expr` by [`ComplexCompiler`]
//! where an expression needs complex values — the argument of `re`/`im`/`phase`/`conj`, `abs` of
//! an expression with a complex node, or a whole curve expression that mentions `i`.
//!
//! Invariants: plot variables are real arguments (imaginary part `+0.0`), every function takes
//! its principal branch, and a function with no complex meaning (`floor`, `sign`, `max`, …) is
//! compiled by the real compiler and embedded as [`COp::FromReal`], the real-valued view of the
//! complex tree. A curve itself stays real; reading a value that is not real is the caller's job
//! (see [`Op::Real`](crate::eval::Op)).

use std::collections::HashMap;
use std::f64::consts::{E, FRAC_PI_2, PI};

use acas_expr::{Expr, Head, Name, names};
use num_complex::Complex;

use crate::PlotError;
use crate::eval::{
    Angle, CATALAN_VALUE, Compiler, DEG_TO_RAD, EULER_GAMMA_VALUE, RAD_TO_DEG, bigint_to_f64,
    integer_exponent, is_angle_fn, is_inverse_angle_fn, op_has_vars, rational_to_f64,
};

/// The imaginary unit `i`.
const I: Complex<f64> = Complex::new(0.0, 1.0);

/// The real number 1, for the reciprocal-based functions.
const ONE: Complex<f64> = Complex::new(1.0, 0.0);

/// Lowers the AST to a [`COp`] tree, sharing the variable index map and the [`Angle`] with the
/// real compiler; the first error of a left-to-right, depth-first walk is returned.
pub(crate) struct ComplexCompiler<'a> {
    /// The plot variable name → argument index map, as in the real compiler.
    pub(crate) vars: &'a HashMap<&'a str, usize>,
    /// The angle unit of the trigonometric functions' arguments and inverse values.
    pub(crate) angle: Angle,
}

impl<'a> ComplexCompiler<'a> {
    /// The real compiler sharing this one's variable map and angle unit, which compiles the
    /// nodes with no complex meaning.
    fn real(&self) -> Compiler<'a> {
        Compiler {
            vars: self.vars,
            angle: self.angle,
        }
    }

    /// Compiles one expression, folding a node whose children all compiled to constants into a
    /// single constant.
    pub(crate) fn expr(&self, expr: &Expr) -> Result<COp, PlotError> {
        let op = match expr {
            Expr::Int(n) => COp::Const(Complex::new(bigint_to_f64(n), 0.0)),
            Expr::Rational(r) => COp::Const(Complex::new(rational_to_f64(r), 0.0)),
            Expr::Decimal(d) => COp::Const(Complex::new(d.to_f64(), 0.0)),
            Expr::Sym(name) => self.sym(name)?,
            Expr::Node(head, children) => self.node(head, children)?,
        };
        Ok(cfold(op))
    }

    /// Compiles a name: `pi`, `e`, `deg`/`rad` and `i` are constants, a plot variable reads its
    /// argument as a real number, the other reserved constants (`inf`, `zoo`, `nan`) have no
    /// complex f64 value, anything else is free.
    fn sym(&self, name: &Name) -> Result<COp, PlotError> {
        let text = name.as_str();
        match text {
            "pi" => Ok(COp::Const(Complex::new(PI, 0.0))),
            names::EULER_GAMMA => Ok(COp::Const(Complex::new(EULER_GAMMA_VALUE, 0.0))),
            names::CATALAN_CONSTANT => Ok(COp::Const(Complex::new(CATALAN_VALUE, 0.0))),
            "e" => Ok(COp::Const(Complex::new(E, 0.0))),
            "i" => Ok(COp::Const(I)),
            "deg" | "rad" => Ok(COp::Const(Complex::new(
                crate::eval::angle_unit_value(text, self.angle),
                0.0,
            ))),
            _ => match self.vars.get(text) {
                Some(&i) => Ok(COp::Var(i)),
                None if names::CONSTANTS.contains(&text) => Err(PlotError::unsupported(text)),
                None => Err(PlotError::FreeVariable(text.to_string())),
            },
        }
    }

    /// Compiles a node: arithmetic heads become complex ops, a function call goes to
    /// [`ComplexCompiler::fn_call`], and every other head (the factorial included) is compiled
    /// by the real compiler, which also refuses the heads with no f64 value under their name.
    fn node(&self, head: &Head, children: &[Expr]) -> Result<COp, PlotError> {
        match head {
            Head::Add => Ok(COp::Add(self.all(children)?)),
            Head::Mul => Ok(COp::Mul(self.all(children)?)),
            Head::Neg => Ok(COp::Neg(Box::new(self.one(children)?))),
            Head::Div => {
                let (a, b) = self.two(children)?;
                Ok(COp::Div(Box::new(self.expr(a)?), Box::new(self.expr(b)?)))
            }
            Head::Pow => {
                let (base, exponent) = self.two(children)?;
                let base = self.expr(base)?;
                // A constant integer exponent that fits an i32 becomes an integer power;
                // any other exponent is a complex power on the principal branch.
                if let Some(n) = integer_exponent(exponent) {
                    return Ok(COp::PowI(Box::new(base), n));
                }
                Ok(COp::Pow(Box::new(base), Box::new(self.expr(exponent)?)))
            }
            Head::Fn(name) => self.fn_call(name, children),
            _ => Ok(COp::FromReal(Box::new(self.real().node(head, children)?))),
        }
    }

    /// Compiles `Fn(name)[children…]`: a complex-valued built-in function, a real-only one
    /// embedded from the real compiler, or `cannot plot {name}`.
    fn fn_call(&self, name: &Name, children: &[Expr]) -> Result<COp, PlotError> {
        let text = name.as_str();
        if !names::builtin_accepts(text, children.len()) {
            return Err(PlotError::unsupported(text));
        }
        let kind = match text {
            "sqrt" => Some(CFnKind::Unary(|z| upper(z).sqrt())),
            "exp" => Some(CFnKind::Unary(|z| z.exp())),
            "ln" => Some(CFnKind::Unary(|z| upper(z).ln())),
            "log" => Some(CFnKind::Log),
            "abs" => Some(CFnKind::Unary(|z| Complex::new(z.norm(), 0.0))),
            "re" => Some(CFnKind::Unary(|z| Complex::new(z.re, 0.0))),
            "im" => Some(CFnKind::Unary(|z| Complex::new(z.im, 0.0))),
            "phase" => Some(CFnKind::Unary(|z| Complex::new(upper(z).arg(), 0.0))),
            "conj" => Some(CFnKind::Unary(|z| z.conj())),
            "sin" => Some(CFnKind::Unary(|z| z.sin())),
            "cos" => Some(CFnKind::Unary(|z| z.cos())),
            "tan" => Some(CFnKind::Unary(|z| z.tan())),
            "cot" => Some(CFnKind::Unary(|z| ONE / z.tan())),
            "sec" => Some(CFnKind::Unary(|z| ONE / z.cos())),
            "csc" => Some(CFnKind::Unary(|z| ONE / z.sin())),
            "sech" => Some(CFnKind::Unary(|z| ONE / z.cosh())),
            "csch" => Some(CFnKind::Unary(|z| ONE / z.sinh())),
            "asin" => Some(CFnKind::Unary(casin)),
            "acos" => Some(CFnKind::Unary(cacos)),
            "atan" => Some(CFnKind::Unary(|z| z.atan())),
            "acot" => Some(CFnKind::Unary(|z| (ONE / z).atan())),
            "asec" => Some(CFnKind::Unary(|z| cacos(ONE / z))),
            "acsc" => Some(CFnKind::Unary(|z| casin(ONE / z))),
            "sinh" => Some(CFnKind::Unary(|z| z.sinh())),
            "cosh" => Some(CFnKind::Unary(|z| z.cosh())),
            "tanh" => Some(CFnKind::Unary(|z| z.tanh())),
            "coth" => Some(CFnKind::Unary(|z| ONE / z.tanh())),
            "asinh" => Some(CFnKind::Unary(|z| z.asinh())),
            "acosh" => Some(CFnKind::Unary(|z| z.acosh())),
            "atanh" => Some(CFnKind::Unary(|z| z.atanh())),
            "acoth" => Some(CFnKind::Unary(|z| (ONE / z).atanh())),
            "asech" => Some(CFnKind::Unary(|z| (ONE / z).acosh())),
            "acsch" => Some(CFnKind::Unary(|z| (ONE / z).asinh())),
            _ => None,
        };
        let Some(kind) = kind else {
            // A function with no complex meaning (`sign`, `floor`, `ceil`, `max`, `min`,
            // `mod`, `step`, `chi`): the real compiler's tree, which also refuses an
            // unsupported name as it does.
            return Ok(COp::FromReal(Box::new(
                self.real().fn_call(name, children)?,
            )));
        };
        let mut ops = self.all(children)?;
        if self.angle == Angle::Degree && is_angle_fn(text) && ops.len() == 1 {
            let arg = ops.remove(0);
            ops.push(cfold(COp::Mul(vec![
                arg,
                COp::Const(Complex::new(DEG_TO_RAD, 0.0)),
            ])));
        }
        let op = COp::Fn(kind, ops);
        // An inverse trigonometric function answers an angle, so the degree mode scales its
        // value by 180/π rather than its argument; the real factor scales both parts.
        if self.angle == Angle::Degree && is_inverse_angle_fn(text) {
            return Ok(cfold(COp::Mul(vec![
                cfold(op),
                COp::Const(Complex::new(RAD_TO_DEG, 0.0)),
            ])));
        }
        Ok(op)
    }

    /// Compiles children left to right; the first error wins.
    fn all(&self, children: &[Expr]) -> Result<Vec<COp>, PlotError> {
        children.iter().map(|child| self.expr(child)).collect()
    }

    /// Compiles the single child of a unary head.
    fn one(&self, children: &[Expr]) -> Result<COp, PlotError> {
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

/// The compiled complex tree: numbers are already complex, names are already argument indices,
/// so `eval` neither walks the AST nor allocates.
#[derive(Debug, Clone)]
pub(crate) enum COp {
    /// A constant.
    Const(Complex<f64>),
    /// The argument of the plot variable with this index, as a real number.
    Var(usize),
    /// Sum of the children.
    Add(Vec<COp>),
    /// Negation.
    Neg(Box<COp>),
    /// Product of the children.
    Mul(Vec<COp>),
    /// Quotient.
    Div(Box<COp>, Box<COp>),
    /// Power with a complex exponent, principal branch.
    Pow(Box<COp>, Box<COp>),
    /// Power with a constant integer exponent.
    PowI(Box<COp>, i32),
    /// A built-in function over its arguments.
    Fn(CFnKind, Vec<COp>),
    /// A real-only node compiled by the real compiler: the real-valued view of this tree.
    FromReal(Box<crate::eval::Op>),
}

impl COp {
    /// The value at `args` (one per variable, in the order given to [`compile`]); domain
    /// errors give complex `NaN` components.
    ///
    /// [`compile`]: crate::compile
    pub(crate) fn eval(&self, args: &[f64]) -> Complex<f64> {
        match self {
            COp::Const(c) => *c,
            COp::Var(i) => Complex::new(args.get(*i).copied().unwrap_or(f64::NAN), 0.0),
            COp::Add(ops) => ops
                .iter()
                .map(|op| op.eval(args))
                .fold(Complex::new(0.0, 0.0), |a, b| a + b),
            COp::Neg(op) => -op.eval(args),
            COp::Mul(ops) => ops
                .iter()
                .map(|op| op.eval(args))
                .fold(Complex::new(1.0, 0.0), |a, b| a * b),
            COp::Div(a, b) => a.eval(args) / b.eval(args),
            COp::Pow(base, exp) => base.eval(args).powc(exp.eval(args)),
            COp::PowI(base, n) => base.eval(args).powi(*n),
            COp::Fn(kind, ops) => kind.eval(ops, args),
            COp::FromReal(op) => Complex::new(op.eval(args), 0.0),
        }
    }

    /// Whether the tree reads a plot variable.
    pub(crate) fn has_vars(&self) -> bool {
        match self {
            COp::Const(_) => false,
            COp::Var(_) => true,
            COp::Add(ops) | COp::Mul(ops) | COp::Fn(_, ops) => ops.iter().any(COp::has_vars),
            COp::Neg(a) => a.has_vars(),
            COp::Div(a, b) => a.has_vars() || b.has_vars(),
            COp::Pow(a, b) => a.has_vars() || b.has_vars(),
            COp::PowI(a, _) => a.has_vars(),
            COp::FromReal(op) => op_has_vars(op),
        }
    }
}

/// An evaluable complex built-in function.
#[derive(Debug, Clone, Copy)]
pub(crate) enum CFnKind {
    /// A unary function applied to its single argument.
    Unary(fn(Complex<f64>) -> Complex<f64>),
    /// `log(x)` or `log(x, b)`, with the complex natural logarithm.
    Log,
}

impl CFnKind {
    /// The value of the function over its compiled arguments; domain errors give `NaN`
    /// components.
    fn eval(&self, ops: &[COp], args: &[f64]) -> Complex<f64> {
        match self {
            CFnKind::Unary(f) => match ops {
                [op] => f(op.eval(args)),
                _ => Complex::new(f64::NAN, f64::NAN),
            },
            CFnKind::Log => match ops {
                [x] => upper(x.eval(args)).ln(),
                [x, base] => upper(x.eval(args)).ln() / upper(base.eval(args)).ln(),
                _ => Complex::new(f64::NAN, f64::NAN),
            },
        }
    }
}

/// Whether `op` is a constant.
fn is_cconst(op: &COp) -> bool {
    matches!(op, COp::Const(_))
}

/// Folds `op` to a constant when all its children are constants: the node is evaluated once,
/// here at compile time, with the same [`COp::eval`] the runtime uses. A leaf is returned as it
/// is — a variable has no value without its arguments.
fn cfold(op: COp) -> COp {
    let children_const = match &op {
        COp::Const(_) | COp::Var(_) => return op,
        COp::Add(ops) | COp::Mul(ops) | COp::Fn(_, ops) => ops.iter().all(is_cconst),
        COp::Neg(a) => is_cconst(a),
        COp::Div(a, b) => is_cconst(a) && is_cconst(b),
        COp::Pow(a, b) => is_cconst(a) && is_cconst(b),
        COp::PowI(a, _) => is_cconst(a),
        COp::FromReal(op) => !op_has_vars(op),
    };
    if children_const {
        COp::Const(op.eval(&[]))
    } else {
        op
    }
}

/// `z` with a zero imaginary part normalized to `+0.0`, so the principal branch of `ln`,
/// `sqrt` and the argument is taken from above the negative real axis: `ln(-1) = πi`,
/// `sqrt(-4) = 2i`, `phase(-1) = π`.
pub(crate) fn upper(z: Complex<f64>) -> Complex<f64> {
    if z.im == 0.0 {
        Complex::new(z.re, 0.0)
    } else {
        z
    }
}

/// The principal arccosine: `acos(z) = π/2 − asin(z)` (see [`casin`]).
fn cacos(z: Complex<f64>) -> Complex<f64> {
    Complex::new(FRAC_PI_2, 0.0) - casin(z)
}

/// The principal arcsine: a real argument x with |x| > 1 gives
/// `sign(x)·π/2 − i·sign(x)·ln(|x| + √(x²−1))`, so `asin(2) = π/2 − 1.3169578969i` and
/// `asin(-2) = −π/2 + 1.3169578969i`; |x| ≤ 1 gives the real arcsine; a non-real argument uses
/// num-complex's `asin`.
fn casin(z: Complex<f64>) -> Complex<f64> {
    if z.im == 0.0 {
        let x = z.re;
        if x.abs() <= 1.0 {
            Complex::new(x.asin(), 0.0)
        } else {
            let s = x.signum();
            Complex::new(s * FRAC_PI_2, -s * (x.abs() + (x * x - 1.0).sqrt()).ln())
        }
    } else {
        z.asin()
    }
}
