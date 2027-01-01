//! Printers: expression tree → text, plus the small helpers the printers share.

use std::borrow::Cow;

use crate::ast::{Decimal, Expr, Head};
use crate::names::{CONSTANTS, DECLARATION_RANGE, GREEK_LETTERS, constant_letter, is_angle_unit};
use crate::radix::MAX_POSITIONAL_EXP10;
use num_bigint::{BigInt, Sign};

pub mod canonical;
pub mod latex;
pub mod mathml;
pub mod starmath;

/// A precedence level of printed output, loosest to tightest — the parser's grammar order:
/// `or`, `and`, relation/define, sum, product, unary sign, power, postfix `!`/`` ` ``, atom.
/// A printer parenthesises an expression whose level is below the level its position requires.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Or,
    And,
    Relation,
    Sum,
    Product,
    Neg,
    Power,
    Postfix,
    Atom,
}

impl Level {
    /// The level of a position that never needs parentheses: `Or`, the loosest
    /// level — nothing binds below it, so a printer never parenthesises an expression
    /// written in such a position.
    pub(crate) const LOOSEST: Level = Level::Or;
}

/// The level at which `expr` binds on its own. The canonical printer uses it directly; the
/// LaTeX, MathML and StarMath printers print extra forms at a tighter level — scientific
/// decimals and the `mod` quotient — and use [`typeset_level_of`] instead.
pub(crate) fn level_of(expr: &Expr) -> Level {
    match expr {
        // A negative literal prints with a leading minus, so it binds like a `Neg`.
        Expr::Int(_) | Expr::Decimal(_) if is_negative_literal(expr) => Level::Neg,
        Expr::Int(_) | Expr::Decimal(_) | Expr::Sym(_) => Level::Atom,
        // A rational prints as a quotient, so it binds like a `Div`.
        Expr::Rational(_) => Level::Product,
        Expr::Node(head, _) => match head {
            Head::Add => Level::Sum,
            Head::Mul | Head::Div => Level::Product,
            Head::Neg => Level::Neg,
            Head::Pow => Level::Power,
            // `!`, `!!` and the transpose print postfix (``A` ``), so they bind at postfix level.
            Head::Factorial | Head::DoubleFactorial | Head::Transpose => Level::Postfix,
            // A declaration binds like a relation: `x :∈ Real (0, inf)`.
            Head::Declare | Head::Chain(_) => Level::Relation,
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Define => {
                Level::Relation
            }
            Head::And => Level::And,
            Head::Or => Level::Or,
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

/// Whether `expr` is the built-in `mod(a, b)`.
pub(crate) fn is_mod(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Fn(name), children) if name.as_str() == "mod" && children.len() == 2)
}

/// The level at which `expr` binds on its own in the LaTeX, MathML and StarMath printers:
/// [`level_of`], except that a scientific decimal (`25 · 10²`) and the `mod` quotient bind
/// like a product. A decimal with a negative mantissa keeps the `Neg` level [`level_of`]
/// gives it.
pub(crate) fn typeset_level_of(expr: &Expr) -> Level {
    match expr {
        Expr::Decimal(d) if d.exp10 >= 0 && !is_negative_literal(expr) => Level::Product,
        _ if is_mod(expr) => Level::Product,
        _ => level_of(expr),
    }
}

/// The postfix mark a mark operator prints — `!` for the factorial, `!!` for the double
/// factorial — the same text in the canonical and LaTeX printers, so one shared mapping.
pub(crate) fn mark_op(head: &Head) -> &'static str {
    match head {
        Head::Factorial => "!",
        Head::DoubleFactorial => "!!",
        _ => unreachable!("`mark_op` is called only for the mark heads"),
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

/// Whether `expr` is a negative numeric literal — an `Int < 0`, a `Rational` with a negative
/// numerator, a `Decimal` with a negative mantissa. Such a literal prints with a leading
/// minus.
pub(crate) fn is_negative_literal(expr: &Expr) -> bool {
    match expr {
        Expr::Int(n) => n.sign() == Sign::Minus,
        Expr::Rational(r) => r.numer().sign() == Sign::Minus,
        Expr::Decimal(d) => d.mantissa.sign() == Sign::Minus,
        _ => false,
    }
}

/// The absolute value of a negative numeric literal (see [`is_negative_literal`]) as the
/// literal that prints without the sign; `None` for anything else.
pub(crate) fn abs_literal(expr: &Expr) -> Option<Expr> {
    if !is_negative_literal(expr) {
        return None;
    }
    Some(match expr {
        Expr::Int(n) => Expr::Int(-n.clone()),
        Expr::Rational(r) => Expr::Rational(-r.clone()),
        Expr::Decimal(d) => Expr::Decimal(Decimal {
            mantissa: -d.mantissa.clone(),
            exp10: d.exp10,
        }),
        // `is_negative_literal` holds only for the three literal shapes above.
        _ => return None,
    })
}

/// Whether a power base or factorial operand prints without parentheses: a name, a
/// non-negative integer, a non-negative point decimal, or a call that is not `mod` — the
/// transpose included, like the one-argument functions.
pub(crate) fn base_is_bare(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(_) => true,
        // A negative number prints with a leading minus, so as a base it is parenthesised.
        Expr::Int(_) => !is_negative_literal(expr),
        Expr::Decimal(d) => d.exp10 < 0 && !is_negative_literal(expr),
        // `mod(a, b)` prints as an infix quotient, not call-shaped, so as a base it is
        // parenthesised; a transpose is call-shaped enough to stay bare.
        Expr::Node(Head::Fn(_) | Head::Call(_) | Head::Opaque(_) | Head::Transpose, _) => {
            !is_mod(expr)
        }
        Expr::Node(_, _) | Expr::Rational(_) => false,
    }
}

/// Whether the printed text of `expr` starts with a minus sign: a `Neg` node, a negative
/// numeric literal, a `Mul` or `Add` whose first child does, or a `Div` whose numerator
/// does — unless `fractions_delimit`, for the printers whose fractions delimit themselves
/// (LaTeX `\frac{…}{…}`, MathML `<mfrac>`, StarMath `{a} over {b}`), where a quotient never
/// starts with a sign.
pub(crate) fn leading_minus(expr: &Expr, fractions_delimit: bool) -> bool {
    match expr {
        Expr::Node(Head::Neg, _) => true,
        Expr::Node(Head::Mul | Head::Add, children) => children
            .first()
            .is_some_and(|first| leading_minus(first, fractions_delimit)),
        Expr::Node(Head::Div, children) => {
            !fractions_delimit
                && children
                    .first()
                    .is_some_and(|num| leading_minus(num, fractions_delimit))
        }
        _ => is_negative_literal(expr),
    }
}

/// How a term after the first of an `Add` is written.
pub(crate) enum SumTerm<'a> {
    /// As a subtraction ` - u`: the term is a `Neg` and `u` its operand, or the term is a
    /// negative literal and `u` its absolute value.
    Sub(Cow<'a, Expr>),
    /// Wrapped in parentheses after ` + `, because its printed text starts with a minus.
    Wrapped(&'a Expr),
    /// As a plain ` + ` term.
    Plain,
}

/// How the term `term` is written when it follows the first term of an `Add`;
/// `fractions_delimit` is as in [`leading_minus`].
pub(crate) fn sum_term<'a>(term: &'a Expr, fractions_delimit: bool) -> SumTerm<'a> {
    if let Some(u) = neg_operand(term) {
        return SumTerm::Sub(Cow::Borrowed(u));
    }
    if let Some(abs) = abs_literal(term) {
        return SumTerm::Sub(Cow::Owned(abs));
    }
    if leading_minus(term, fractions_delimit) {
        SumTerm::Wrapped(term)
    } else {
        SumTerm::Plain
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
    matches!(
        NamePart::of(base),
        NamePart::Word(_) | NamePart::Infinity | NamePart::ComplexInfinity | NamePart::Undefined
    )
}

/// Whether the separator between two adjacent factors of a `Mul` is a visible multiplication
/// sign — `<mo>·</mo>` in MathML, ` \cdot ` in LaTeX, ` cdot ` in StarMath, so two word names do
/// not read as one name — when both factors are name factors (see [`name_factor_name`]) and at
/// least one of the two names shows as more than one letter (see [`shows_as_word`]). Single
/// letters keep the invisible times (`x y`), a Greek name shows as one letter (`α x`), and a
/// number before a name keeps no sign (`2 mass`).
pub(crate) fn word_product_dot(prev: &Expr, next: &Expr) -> bool {
    match (name_factor_name(prev), name_factor_name(next)) {
        (Some(a), Some(b)) => shows_as_word(a) || shows_as_word(b),
        _ => false,
    }
}

/// What one `_`-free part of a name is to the typeset printers, which differ only in how they
/// write each kind.
pub(crate) enum NamePart<'a> {
    /// A run of digits, as in the subscript of `x_12`.
    Digits(&'a str),
    /// A single character.
    Letter(&'a str),
    /// `inf`.
    Infinity,
    /// `zoo`, the undirected infinity.
    ComplexInfinity,
    /// `nan`.
    Undefined,
    /// A constant of a longer name that shows as one letter ([`constant_letter`]).
    Constant(char),
    /// A lowercase Greek name, such as `alpha`.
    Greek {
        /// The spelled-out name.
        name: &'a str,
        /// Its Unicode letter.
        letter: char,
    },
    /// Any other name, shown as a word.
    Word(&'a str),
}

impl<'a> NamePart<'a> {
    /// The kind of `part`.
    pub(crate) fn of(part: &'a str) -> Self {
        if !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()) {
            return Self::Digits(part);
        }
        if part.chars().count() == 1 {
            return Self::Letter(part);
        }
        match part {
            "inf" => return Self::Infinity,
            "zoo" => return Self::ComplexInfinity,
            "nan" => return Self::Undefined,
            _ => {}
        }
        if let Some(letter) = constant_letter(part) {
            return Self::Constant(letter);
        }
        match GREEK_LETTERS.iter().find(|(_, name)| *name == part) {
            Some(&(letter, _)) => Self::Greek { name: part, letter },
            None => Self::Word(part),
        }
    }
}

/// The parts of a name that the typeset printers write: the base and its subscripts. A `_`
/// with nothing after it, as in the index `k_`, gives no part, since an empty subscript is
/// broken markup to the programs that read it.
pub(crate) fn name_parts(name: &str) -> impl Iterator<Item = &str> {
    name.split('_').filter(|part| !part.is_empty())
}

/// Appends a name's [`name_parts`] to `out`, each through `write_part`: every subscript opens
/// a `_{` that the next part prints into, and the braces close after the last part — in a loop,
/// so a name with very many subscripts does not recurse once per `_`.
pub(crate) fn write_subscripted(
    name: &str,
    out: &mut String,
    mut write_part: impl FnMut(&str, &mut String),
) {
    let mut parts = name_parts(name).peekable();
    let mut opened = 0;
    while let Some(part) = parts.next() {
        write_part(part, out);
        if parts.peek().is_some() {
            out.push_str("_{");
            opened += 1;
        }
    }
    for _ in 0..opened {
        out.push('}');
    }
}

/// One of the four declaration intervals as printed: the left and right delimiters, and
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

/// How the interval of a `Declare` node whose child 2 stores `interval` prints:
/// one of the four stored words as its fixed shape, nothing (`all`), or the two ends of a
/// range. `None` when the children have the range shape but its ends are not well formed,
/// which the printers fall back to writing as a list.
pub(crate) fn interval_print<'a>(
    children: &'a [Expr],
    interval: &str,
) -> Option<IntervalPrint<'a>> {
    if interval == DECLARATION_RANGE {
        let (lower, upper) = crate::ast::declare_range_ends(children)?;
        Some(IntervalPrint::Range(
            range_end_delimiter(lower, true)?,
            range_end_delimiter(upper, false)?,
        ))
    } else if let Some(shape) = interval_shape(interval) {
        Some(IntervalPrint::Shape(shape))
    } else {
        // `all` — and an unknown word — print no interval.
        Some(IntervalPrint::All)
    }
}

/// How a declaration's interval prints.
pub(crate) enum IntervalPrint<'a> {
    /// One of the four stored words, as its fixed shape.
    Shape(IntervalShape),
    /// No interval (`all`).
    All,
    /// A range of exact bounds: each end's delimiter — `(`/`[` on the left, `)`/`]` on the
    /// right — and its bound expression.
    Range((char, &'a Expr), (char, &'a Expr)),
}

/// One end of a range declaration as printed: its delimiter — `(` or `[` on the left, `)` or
/// `]` on the right — and its bound expression; `None` when `end` is not `open(v)` /
/// `closed(v)`.
pub(crate) fn range_end_delimiter(end: &Expr, left: bool) -> Option<(char, &Expr)> {
    let (closed, bound) = crate::ast::range_end_parts(end)?;
    let delimiter = match (closed, left) {
        (false, true) => '(',
        (true, true) => '[',
        (false, false) => ')',
        (true, false) => ']',
    };
    Some((delimiter, bound))
}

/// Whether `expr` prints as a fraction — a rational or a `Div` — self-delimiting, so it never
/// needs parentheses around it.
pub(crate) fn is_frac(expr: &Expr) -> bool {
    matches!(expr, Expr::Rational(_) | Expr::Node(Head::Div, _))
}

/// Whether the separator before `factor` in a `Mul` is a visible multiplication sign —
/// `<mo>·</mo>` in MathML, ` \cdot ` in LaTeX, ` cdot ` in StarMath — rather than an invisible
/// one: before a `Neg`, before a factor that prints starting with a digit (`numeric`), before a
/// fraction that directly follows a numeric factor, and between two word names (see
/// [`word_product_dot`]).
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

/// The double-struck letter a declaration's domain word prints as: `real` → `ℝ`, `integer` →
/// `ℤ`, `complex` → `ℂ`; any other word is unchanged. The canonical text keeps the word, which
/// is also the input form.
pub(crate) fn domain_letter(domain: &str) -> &str {
    match domain {
        "real" => "ℝ",
        "integer" => "ℤ",
        "complex" => "ℂ",
        other => other,
    }
}

/// A `Declare` node's children as `(name, domain, interval)` when they have the declared
/// shape (see [`crate::ast::declare_parts`]); `None` for any other shape, which the printers
/// fall back to writing as a list.
pub(crate) fn declaration_parts(children: &[Expr]) -> Option<(&Expr, &str, &str)> {
    crate::ast::declare_parts(children).map(|(name, _, domain, interval)| (name, domain, interval))
}

/// The cases of a `piecewise(v1, c1, …)` call's `children`: each (value, condition) pair as
/// `(the value's child index, value, Some(condition))`, then a final unpaired `else` value as
/// `(its child index, value, None)`. A value sits at an even child index, its condition at the
/// odd index that follows it.
pub(crate) fn piecewise_cases(
    children: &[Expr],
) -> impl Iterator<Item = (usize, &Expr, Option<&Expr>)> + '_ {
    let (pairs, rest) = children.as_chunks::<2>();
    let else_index = 2 * pairs.len();
    pairs
        .iter()
        .enumerate()
        .map(|(i, [value, condition])| (2 * i, value, Some(condition)))
        .chain(rest.iter().map(move |value| (else_index, value, None)))
}

/// Appends the compact `{mantissa}e{exp10}` text of `mantissa · 10^exp10`, the form a
/// non-negative exponent always gets and a huge one gets instead of a positional string.
pub(crate) fn write_exp10_text(out: &mut String, mantissa: &BigInt, exp10: i32) {
    out.push_str(&mantissa.to_string());
    out.push('e');
    out.push_str(&exp10.to_string());
}

/// Appends `mantissa · 10^exp10` for a negative `exp10`: a decimal point inserted `|exp10|`
/// digits from the right — zero-padded so at least one digit stays before the point (`1.50`,
/// `0.0015`, `0.0`). Past [`MAX_POSITIONAL_EXP10`] the padding would build a huge string, so
/// the compact `{mantissa}e{exp10}` text is appended instead, the same form a non-negative
/// exponent gets.
pub(crate) fn write_decimal_point(out: &mut String, mantissa: &BigInt, exp10: i32) {
    if exp10.unsigned_abs() > MAX_POSITIONAL_EXP10 {
        write_exp10_text(out, mantissa, exp10);
        return;
    }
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
