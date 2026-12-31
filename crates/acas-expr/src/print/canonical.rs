//! Canonical text, the storage format.
//!
//! [`print_canonical`] writes a tree in word mode with explicit `*`, the  layout and only the
//! parentheses the tree needs; [`parse_canonical`] reads it back in the fixed canonical context
//!: word mode, no implicit multiplication, every `name(` a function application. For every
//! tree the parser produces, and for normal-form trees with same-head groups,
//! `parse_canonical(&print_canonical(e)) == Ok(e)`. [`print_canonical_in`] writes the same
//! syntax with every number in the base of the [`NumberStyle`] it is given; base 10 prints
//! exactly as [`print_canonical`], so canonical text itself never changes.

use super::{
    IntervalPrint, Level, SumTerm, declaration_parts, factor_level, interval_print, is_int_one,
    leading_minus, level_of, mark_op, piecewise_cases, sum_term,
};
use crate::ast::{Decimal, Expr, Head};
use crate::error::ParseError;
use crate::names::{
    PIECEWISE_FUNCTION, SOLVE_FUNCTION, capitalize_first, is_piecewise_function, is_solve_function,
};
use crate::radix::{NumberStyle, RADIX_TEN, base_ten_text, decimal_in_base, written_integer};

/// Prints `expr` as canonical text.
pub fn print_canonical(expr: &Expr) -> String {
    print_canonical_in(expr, &NumberStyle::default())
}

/// Prints `expr` as canonical text, writing every number — integers, the parts of a fraction,
/// exponents, decimals — in the base of `style` (see [`NumberStyle`]). Base 10 prints exactly
/// as [`print_canonical`].
pub fn print_canonical_in(expr: &Expr, style: &NumberStyle) -> String {
    let mut out = String::new();
    write_expr(style, expr, Level::LOOSEST, &mut out);
    out
}

/// Parses canonical text in the fixed canonical context: word mode, no implicit
/// multiplication (juxtaposition is `UnexpectedToken`), and every `name(` is an application —
/// a built-in function, a calculus function, or else a user function call of any arity. No
/// user names or entries are known.
pub fn parse_canonical(text: &str) -> Result<Expr, ParseError> {
    crate::parser::parse_canonical_text(text)
}

/// Appends `expr` to `out`, parenthesised when its level is below `min`, the level the
/// surrounding position requires.
fn write_expr(style: &NumberStyle, expr: &Expr, min: Level, out: &mut String) {
    if level_of(expr) < min {
        out.push('(');
        write_bare(style, expr, out);
        out.push(')');
    } else {
        write_bare(style, expr, out);
    }
}

/// Appends `expr` to `out` without the parentheses [`write_expr`] would add.
fn write_bare(style: &NumberStyle, expr: &Expr, out: &mut String) {
    match expr {
        Expr::Int(n) => out.push_str(&written_integer(n, style.radix)),
        Expr::Decimal(d) => write_decimal(style, d, out),
        Expr::Sym(name) => out.push_str(name.as_str()),
        // An exact fraction prints as a quotient.
        Expr::Rational(r) => {
            let num = Expr::Int(r.numer().clone());
            let den = Expr::Int(r.denom().clone());
            write_expr(style, &num, Level::Product, out);
            out.push('/');
            write_expr(style, &den, Level::Power, out);
        }
        Expr::Node(head, children) => match head {
            Head::Add => write_sum(style, children, out),
            Head::Mul => write_product(style, children, out),
            Head::Div => write_binary(style, children, out, |style, a, b, out| {
                write_expr(style, a, Level::Product, out);
                out.push('/');
                write_expr(style, b, Level::Power, out);
            }),
            Head::Neg => write_unary(style, children, out, |style, u, out| {
                out.push('-');
                write_after_minus(style, u, Level::Neg, out);
            }),
            Head::Pow => write_binary(style, children, out, |style, a, b, out| {
                write_expr(style, a, Level::Postfix, out);
                out.push('^');
                write_expr(style, b, Level::Neg, out);
            }),
            // The postfix transpose: the operand at postfix level followed by a backquote. A
            // mark operator under it stays bare — the backquote itself keeps the marks apart.
            Head::Transpose => write_unary(style, children, out, |style, a, out| {
                write_expr(style, a, Level::Postfix, out);
                out.push('`');
            }),
            Head::Factorial | Head::DoubleFactorial => {
                write_unary(style, children, out, |style, a, out| {
                    write_mark_operand(style, a, out);
                    out.push_str(mark_op(head));
                })
            }
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge => {
                match relation_op(head) {
                    Some(op) => write_binary(style, children, out, |style, l, r, out| {
                        write_expr(style, l, Level::Sum, out);
                        out.push_str(op);
                        write_expr(style, r, Level::Sum, out);
                    }),
                    None => write_list(style, children, out),
                }
            }
            Head::Chain(kind) => match children.as_slice() {
                [lo, mid, hi] => {
                    write_expr(style, lo, Level::Sum, out);
                    out.push_str(lt_op(kind.lower_closed()));
                    write_expr(style, mid, Level::Sum, out);
                    out.push_str(lt_op(kind.upper_closed()));
                    write_expr(style, hi, Level::Sum, out);
                }
                _ => write_list(style, children, out),
            },
            // `and` joins its children at relation level, `or` at `and` level, so an `or`
            // inside an `and` gets parentheses.
            Head::And => write_condition(style, children, " and ", Level::Relation, out),
            Head::Or => write_condition(style, children, " or ", Level::And, out),
            Head::Declare => write_declare(style, children, out),
            Head::Define => write_binary(style, children, out, |style, target, rhs, out| {
                write_expr(style, target, Level::Sum, out);
                out.push_str(" := ");
                write_expr(style, rhs, Level::LOOSEST, out);
            }),
            Head::Fn(name) if is_solve_function(name.as_str()) => write_solve(style, children, out),
            Head::Fn(name) if is_piecewise_function(name.as_str()) => {
                write_piecewise(style, children, out)
            }
            Head::Fn(name) | Head::Call(name) => write_call(style, name.as_str(), children, out),
            Head::Opaque(name) => write_call(style, name, children, out),
            Head::Vector => {
                // A vector may hold relations, so its items print at relation level.
                out.push('[');
                write_items(style, children, Level::LOOSEST, out);
                out.push(']');
            }
            Head::Matrix => {
                out.push('[');
                for (i, row) in children.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    // A row is a vector, so it prints with its own brackets.
                    write_bare(style, row, out);
                }
                out.push(']');
            }
            Head::Diff => write_calculus(style, "diff", children, out),
            Head::Integral => write_calculus(style, "int", children, out),
            Head::Limit => write_calculus(style, "lim", children, out),
            Head::Sum => write_calculus(style, "sum", children, out),
            Head::Product => write_calculus(style, "prod", children, out),
            Head::Taylor => write_calculus(style, "taylor", children, out),
        },
    }
}

/// Appends a declaration: `name :∈ Domain` with the domain capitalised, then the interval —
/// ` (0, inf)`, ` [0, inf)`, ` (-inf, 0)` or ` (-inf, 0]` for the four stored words, or
/// ` (lower, upper)` with each end's own brackets for a range of exact bounds — and nothing
/// for `all`.
fn write_declare(style: &NumberStyle, children: &[Expr], out: &mut String) {
    match declaration_parts(children) {
        Some((name, domain, interval)) => {
            let Some(printed) = interval_print(children, interval) else {
                write_list(style, children, out);
                return;
            };
            write_expr(style, name, Level::Sum, out);
            out.push_str(" :∈ ");
            out.push_str(&capitalize_first(domain));
            match printed {
                IntervalPrint::Shape(shape) => {
                    out.push(' ');
                    out.push(shape.open);
                    if shape.negative {
                        out.push_str("-inf, 0");
                    } else {
                        out.push_str("0, inf");
                    }
                    out.push(shape.close);
                }
                IntervalPrint::Range((open, lower), (close, upper)) => {
                    out.push(' ');
                    out.push(open);
                    write_expr(style, lower, Level::LOOSEST, out);
                    out.push_str(", ");
                    write_expr(style, upper, Level::LOOSEST, out);
                    out.push(close);
                }
                IntervalPrint::All => {}
            }
        }
        None => write_list(style, children, out),
    }
}

/// Appends the text of `d` in the base of `style`: the canonical base-10 digits —
/// `{mantissa}e{exp10}` for a non-negative exponent, decimal-point form for a negative one
/// (`1.50`, `0.0015`, `0.0`) — in base 10, and the value written positionally in the other
/// base (see [`decimal_in_base`]).
fn write_decimal(style: &NumberStyle, d: &Decimal, out: &mut String) {
    if style.radix == RADIX_TEN {
        out.push_str(&base_ten_text(d));
    } else {
        out.push_str(&decimal_in_base(d, style.radix, style.digits));
    }
}

/// Appends an `Add`: terms at product level, each later term as [`sum_term`] decides — so no
/// sign ever follows a sign. The parser reads a full product after the `-` (so `a - 2*x`,
/// `a - (b + c)`).
fn write_sum(style: &NumberStyle, terms: &[Expr], out: &mut String) {
    for (i, term) in terms.iter().enumerate() {
        if i > 0 {
            match sum_term(term, false) {
                SumTerm::Sub(u) => {
                    out.push_str(" - ");
                    write_after_minus(style, &u, Level::Product, out);
                    continue;
                }
                SumTerm::Wrapped(wrapped) => {
                    out.push_str(" + ");
                    out.push('(');
                    write_bare(style, wrapped, out);
                    out.push(')');
                    continue;
                }
                SumTerm::Plain => out.push_str(" + "),
            }
        }
        write_expr(style, term, Level::Product, out);
    }
}

/// Appends `u` where a minus sign has just been printed, at level `min`: parenthesised when
/// its printed text starts with a minus, so the two signs never end up in a row.
fn write_after_minus(style: &NumberStyle, u: &Expr, min: Level, out: &mut String) {
    if leading_minus(u, false) {
        out.push('(');
        write_bare(style, u, out);
        out.push(')');
    } else {
        write_expr(style, u, min, out);
    }
}

/// Appends a `Mul`: factors joined by `*`, the first at product level (a leading `-` or `/`
/// stays bare: `-2*x^2`, `a/b*c`), the rest at power level (parenthesised there: `a*(b/c)`,
/// `a*(-b)`); see [`factor_level`] for a nested group: `(a*b)*c`.
fn write_product(style: &NumberStyle, factors: &[Expr], out: &mut String) {
    for (i, factor) in factors.iter().enumerate() {
        if i > 0 {
            out.push('*');
        }
        write_expr(style, factor, factor_level(i, factor), out);
    }
}

/// Appends `name(args)` with the arguments at sum level: no space before the `(`, `, `\n/// between the arguments.
fn write_call(style: &NumberStyle, name: &str, args: &[Expr], out: &mut String) {
    out.push_str(name);
    out.push('(');
    write_items(style, args, Level::Sum, out);
    out.push(')');
}

/// Appends `solve(eq, unknowns)`: the equation (child 0) at relation level, so it needs no
/// parentheses, the unknowns at sum level like any other arguments.
fn write_solve(style: &NumberStyle, children: &[Expr], out: &mut String) {
    out.push_str(SOLVE_FUNCTION);
    out.push('(');
    for (i, arg) in children.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let min = if i == 0 { Level::LOOSEST } else { Level::Sum };
        write_expr(style, arg, min, out);
    }
    out.push(')');
}

/// Appends `piecewise(v1, c1, …)`: each case's value (see [`piecewise_cases`]) at sum level
/// like any other argument, its condition at relation level, so a relation needs no
/// parentheses.
fn write_piecewise(style: &NumberStyle, children: &[Expr], out: &mut String) {
    out.push_str(PIECEWISE_FUNCTION);
    out.push('(');
    let mut first = true;
    for (_, value, condition) in piecewise_cases(children) {
        if !first {
            out.push_str(", ");
        }
        first = false;
        write_expr(style, value, Level::Sum, out);
        if let Some(condition) = condition {
            out.push_str(", ");
            write_expr(style, condition, Level::LOOSEST, out);
        }
    }
    out.push(')');
}

/// Appends a calculus node as `keyword(args)`; `diff` drops a trailing order of 1.
fn write_calculus(style: &NumberStyle, keyword: &str, children: &[Expr], out: &mut String) {
    let mut args = children;
    if keyword == "diff"
        && let [rest @ .., last] = children
        && is_int_one(last)
    {
        args = rest;
    }
    write_call(style, keyword, args, out);
}

/// Appends an `And`/`Or` node: the children joined by `op`, each written at level `min`.
fn write_condition(style: &NumberStyle, children: &[Expr], op: &str, min: Level, out: &mut String) {
    for (i, child) in children.iter().enumerate() {
        if i > 0 {
            out.push_str(op);
        }
        write_expr(style, child, min, out);
    }
}

/// Appends `items` at level `min`, separated by `, `.
fn write_items(style: &NumberStyle, items: &[Expr], min: Level, out: &mut String) {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_expr(style, item, min, out);
    }
}

/// The canonical text of the relation operator `head`, with one space on each side.
fn relation_op(head: &Head) -> Option<&'static str> {
    match head {
        Head::Eq => Some(" = "),
        Head::Ne => Some(" /= "),
        Head::Lt => Some(lt_op(false)),
        Head::Le => Some(lt_op(true)),
        Head::Gt => Some(" > "),
        Head::Ge => Some(" >= "),
        _ => None,
    }
}

/// The canonical text of `<` or `≤`, with one space on each side: ` <= ` when closed, ` < `
/// otherwise.
fn lt_op(closed: bool) -> &'static str {
    if closed { " <= " } else { " < " }
}

/// Fallback for a node whose arity is not the normal one (never reached for normal-form trees):
/// the children at atom level in parentheses.
fn write_list(style: &NumberStyle, children: &[Expr], out: &mut String) {
    out.push('(');
    for (i, child) in children.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_expr(style, child, Level::Atom, out);
    }
    out.push(')');
}

/// Appends the operand of a postfix `!` or `!!`: at postfix level, but parenthesised when it
/// is itself a mark node — the marks of two nested mark operators must never touch, since
/// `n!!` reads as one operator. A transpose between them keeps the marks apart by itself.
fn write_mark_operand(style: &NumberStyle, a: &Expr, out: &mut String) {
    if matches!(a, Expr::Node(Head::Factorial | Head::DoubleFactorial, _)) {
        out.push('(');
        write_bare(style, a, out);
        out.push(')');
    } else {
        write_expr(style, a, Level::Postfix, out);
    }
}

/// Appends a unary node via `f(u)`, falling back to [`write_list`] when the arity is not 1.
fn write_unary(
    style: &NumberStyle,
    children: &[Expr],
    out: &mut String,
    f: impl FnOnce(&NumberStyle, &Expr, &mut String),
) {
    match children {
        [u] => f(style, u, out),
        _ => write_list(style, children, out),
    }
}

/// Appends a binary node via `f(a, b)`, falling back to [`write_list`] when the arity is not 2.
fn write_binary(
    style: &NumberStyle,
    children: &[Expr],
    out: &mut String,
    f: impl FnOnce(&NumberStyle, &Expr, &Expr, &mut String),
) {
    match children {
        [a, b] => f(style, a, b, out),
        _ => write_list(style, children, out),
    }
}
