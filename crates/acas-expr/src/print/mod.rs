//! Printers: expression tree → text, plus the small helpers both printers share.

use crate::ast::{Expr, Head};
use crate::names::{CONSTANTS, GREEK_NAMES, is_angle_unit};
use num_bigint::BigInt;

pub mod canonical;
pub mod latex;
pub mod mathml;

/// A precedence level of printed output, loosest to tightest — the parser's grammar order:
/// relation/define, sum, product, unary sign, power, postfix `!`/`` ` ``, atom. A printer
/// parenthesises an expression whose level is below the level its position requires.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Relation,
    Sum,
    Product,
    Neg,
    Power,
    Postfix,
    Atom,
}

/// The level at which `expr` binds on its own in both printers. A printer with extra forms at
/// a tighter level than here — the LaTeX printer's scientific decimals and `a \bmod b` —
/// overrides this.
pub(crate) fn level_of(expr: &Expr) -> Level {
    match expr {
        Expr::Int(_) | Expr::Decimal(_) | Expr::Sym(_) => Level::Atom,
        // A rational prints as a quotient, so it binds like a `Div`.
        Expr::Rational(_) => Level::Product,
        Expr::Node(head, _) => match head {
            Head::Add => Level::Sum,
            Head::Mul | Head::Div => Level::Product,
            Head::Neg => Level::Neg,
            Head::Pow => Level::Power,
            // `!` and the transpose print postfix (``A` ``), so they bind at postfix level.
            Head::Factorial | Head::Transpose => Level::Postfix,
            // A declaration binds like a relation: `x :∈ Real (0, inf)`.
            Head::Declare => Level::Relation,
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Define => {
                Level::Relation
            }
            Head::Fn(_)
            | Head::Call(_)
            | Head::Opaque(_)
            | Head::Vector
            | Head::Matrix
            | Head::Diff
            | Head::Integral
            | Head::Limit
            | Head::Sum
            | Head::Product
            | Head::Taylor => Level::Atom,
        },
    }
}

/// The level a factor of a `Mul` is written at: the first factor at product
/// level — unless it is itself a `Mul`, a nested group, which stays parenthesised at power
/// level — and every later factor at power level.
pub(crate) fn factor_level(i: usize, factor: &Expr) -> Level {
    if i == 0 && !matches!(factor, Expr::Node(Head::Mul, _)) {
        Level::Product
    } else {
        Level::Power
    }
}

/// The operand `u` when `term` is a `Neg` of one child — a subtraction term in a sum.
pub(crate) fn neg_operand(term: &Expr) -> Option<&Expr> {
    if let Expr::Node(Head::Neg, children) = term
        && let [u] = children.as_slice()
    {
        Some(u)
    } else {
        None
    }
}

/// Whether `e` is the integer 1 (the default order of `diff`).
pub(crate) fn is_int_one(e: &Expr) -> bool {
    matches!(e, Expr::Int(n) if *n == BigInt::from(1))
}

/// The name of a `Mul` factor that is a name factor: an `Expr::Sym` that is not a constant,
/// or a `Pow` whose base is such a `Sym`
/// (`t^2`). `None` for numbers, calls, sums and everything else. The angle units count too:
/// unlike the other constants, which print as glyphs (`π`, `∞`, `?`), they print as words,
/// so a neighbouring name factor still needs the visible sign between them.
fn name_factor_name(expr: &Expr) -> Option<&str> {
    let base = match expr {
        Expr::Sym(name) => name,
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [Expr::Sym(name), _] => name,
            _ => return None,
        },
        _ => return None,
    };
    let name = base.as_str();
    (!CONSTANTS.contains(&name) || is_angle_unit(name)).then_some(name)
}

/// Whether `expr` is the `Sym` named `name`.
pub(crate) fn is_sym(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Sym(n) if n.as_str() == name)
}

/// Whether `factors[i]` is `deg` as the last factor of a product with at least one other
/// factor — the only position where `deg` prints as the degree sign rather than the word
/// `deg`.
pub(crate) fn is_trailing_deg(factors: &[Expr], i: usize) -> bool {
    i > 0 && i == factors.len() - 1 && is_sym(&factors[i], "deg")
}

/// Whether a name shows as more than one letter: its base — the part
/// before the first `_` — is longer than one character and is not a Greek letter name, so `alpha`
/// shows as the one letter `α`.
fn shows_as_word(name: &str) -> bool {
    let base = name.split('_').next().unwrap_or(name);
    base.chars().count() > 1 && !GREEK_NAMES.contains(&base)
}

/// Whether the separator between two adjacent factors of a `Mul` is a visible multiplication
/// sign — `<mo>·</mo>` in MathML, ` \cdot ` in LaTeX, so two word names do not read
/// as one name — when both factors are name factors (see [`name_factor_name`]) and at least one of the
/// two names shows as more than one letter (see [`shows_as_word`]). Single letters keep the
/// invisible times (`x y`), a Greek name shows as one letter (`α x`), and a number before a name
/// keeps no sign (`2 mass`).
pub(crate) fn word_product_dot(prev: &Expr, next: &Expr) -> bool {
    match (name_factor_name(prev), name_factor_name(next)) {
        (Some(a), Some(b)) => shows_as_word(a) || shows_as_word(b),
        _ => false,
    }
}

/// One of Derive's four declaration intervals as printed: the left and right delimiters, and
/// whether the infinite bound is
/// the negative one (`(-inf, 0…)`) or the positive one (`(0…, inf)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IntervalShape {
    /// The left delimiter: `(` or `[`.
    pub open: char,
    /// The right delimiter: `)` or `]`.
    pub close: char,
    /// Whether the interval is negative (`(-inf, 0…)`), so `inf` comes first with a minus.
    pub negative: bool,
}

/// The printed shape of the declaration interval `interval`, or `None` for `all` (no
/// interval) and unknown words: `positive` → `(0, inf)`, `nonnegative` →
/// `[0, inf)`, `negative` → `(-inf, 0)`, `nonpositive` → `(-inf, 0]`.
pub(crate) fn interval_shape(interval: &str) -> Option<IntervalShape> {
    match interval {
        "positive" => Some(IntervalShape {
            open: '(',
            close: ')',
            negative: false,
        }),
        "nonnegative" => Some(IntervalShape {
            open: '[',
            close: ')',
            negative: false,
        }),
        "negative" => Some(IntervalShape {
            open: '(',
            close: ')',
            negative: true,
        }),
        "nonpositive" => Some(IntervalShape {
            open: '(',
            close: ']',
            negative: true,
        }),
        _ => None,
    }
}

/// Whether `expr` prints as a fraction — a rational or a `Div` — self-delimiting, so it never
/// needs parentheses around it.
pub(crate) fn is_frac(expr: &Expr) -> bool {
    matches!(expr, Expr::Rational(_) | Expr::Node(Head::Div, _))
}

/// Whether the separator before `factor` in a `Mul` is a visible multiplication sign —
/// `<mo>·</mo>` in MathML, ` \cdot ` in LaTeX — rather than an invisible one: before a `Neg`,
/// before a factor that prints starting with a digit (`numeric`), before a fraction that
/// directly follows a numeric factor, and between two word names (see [`word_product_dot`]).
pub(crate) fn product_needs_dot(
    prev: &Expr,
    factor: &Expr,
    numeric: bool,
    prev_numeric: bool,
    in_exp: bool,
) -> bool {
    matches!(factor, Expr::Node(Head::Neg, _))
        || numeric
        || (is_frac(factor) && !in_exp && prev_numeric)
        || word_product_dot(prev, factor)
}

/// A `Declare` node's children as `(name, domain, interval)` when they have the declared
/// shape (see [`crate::ast::declare_parts`]); `None` for any other shape, which the printers
/// fall back to writing as a list.
pub(crate) fn declaration_parts(children: &[Expr]) -> Option<(&Expr, &str, &str)> {
    crate::ast::declare_parts(children).map(|(name, _, domain, interval)| (name, domain, interval))
}

/// Appends `mantissa · 10^exp10` in decimal-point form for a negative `exp10`: a
/// decimal point inserted `|exp10|` digits from the right — zero-padded so at least one digit
/// stays before the point (`1.50`, `0.0015`, `0.0`).
pub(crate) fn write_decimal_point(out: &mut String, mantissa: &BigInt, exp10: i32) {
    let digits = mantissa.to_string();
    let frac = exp10.unsigned_abs() as usize;
    let (sign, digits) = match digits.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", digits.as_str()),
    };
    out.push_str(sign);
    if digits.len() <= frac {
        out.push_str("0.");
        for _ in digits.len()..frac {
            out.push('0');
        }
        out.push_str(digits);
    } else {
        let point = digits.len() - frac;
        out.push_str(&digits[..point]);
        out.push('.');
        out.push_str(&digits[point..]);
    }
}
