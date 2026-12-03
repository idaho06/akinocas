//! Canonical text, the storage format (input-syntax.md C1–C6).
//!
//! [`print_canonical`] writes a tree in word mode with explicit `*`, the C5 layout and only the
//! parentheses the tree needs; [`parse_canonical`] reads it back in the fixed canonical context
//! (C2): word mode, no implicit multiplication, every `name(` a function application. For every
//! tree the parser produces, `parse_canonical(&print_canonical(e)) == Ok(e)` (C3).

use crate::ast::{Decimal, Expr, Head};
use crate::error::ParseError;
use num_bigint::BigInt;

/// Prints `expr` as canonical text (C1, C5, C6).
pub fn print_canonical(expr: &Expr) -> String {
    let mut out = String::new();
    write_expr(expr, Level::Relation, &mut out);
    out
}

/// Parses canonical text in the fixed canonical context (C2): word mode, no implicit
/// multiplication (juxtaposition is `UnexpectedToken`), and every `name(` is an application —
/// a built-in function, a calculus function, or else a user function call of any arity. No
/// user names or entries are known.
pub fn parse_canonical(text: &str) -> Result<Expr, ParseError> {
    crate::parser::parse_canonical_text(text)
}

/// A precedence level of canonical text, loosest to tightest — the parser's grammar order:
/// relation/define, sum, product, unary sign, power, postfix `!`, atom.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Relation,
    Sum,
    Product,
    Neg,
    Power,
    Postfix,
    Atom,
}

/// The level at which `expr` binds on its own; [`write_expr`] parenthesises an expression whose
/// level is below the level its position requires.
fn level_of(expr: &Expr) -> Level {
    match expr {
        Expr::Int(_) | Expr::Decimal(_) | Expr::Sym(_) => Level::Atom,
        // C6: a rational prints as a quotient, so it binds like a `Div`.
        Expr::Rational(_) => Level::Product,
        Expr::Node(head, _) => match head {
            Head::Add => Level::Sum,
            Head::Mul | Head::Div => Level::Product,
            Head::Neg => Level::Neg,
            Head::Pow => Level::Power,
            Head::Factorial => Level::Postfix,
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

/// Appends `expr` to `out`, parenthesised when its level is below `min`, the level the
/// surrounding position requires.
fn write_expr(expr: &Expr, min: Level, out: &mut String) {
    if level_of(expr) < min {
        out.push('(');
        write_bare(expr, out);
        out.push(')');
    } else {
        write_bare(expr, out);
    }
}

/// Appends `expr` to `out` without the parentheses [`write_expr`] would add.
fn write_bare(expr: &Expr, out: &mut String) {
    match expr {
        Expr::Int(n) => out.push_str(&n.to_string()),
        Expr::Decimal(d) => write_decimal(d, out),
        Expr::Sym(name) => out.push_str(name.as_str()),
        // C6: an exact fraction prints as a quotient.
        Expr::Rational(r) => {
            let num = Expr::Int(r.numer().clone());
            let den = Expr::Int(r.denom().clone());
            write_expr(&num, Level::Product, out);
            out.push('/');
            write_expr(&den, Level::Power, out);
        }
        Expr::Node(head, children) => match head {
            Head::Add => write_sum(children, out),
            Head::Mul => write_product(children, out),
            Head::Div => match children.as_slice() {
                [a, b] => {
                    write_expr(a, Level::Product, out);
                    out.push('/');
                    write_expr(b, Level::Power, out);
                }
                _ => write_list(children, out),
            },
            Head::Neg => match children.as_slice() {
                [u] => {
                    out.push('-');
                    write_expr(u, Level::Neg, out);
                }
                _ => write_list(children, out),
            },
            Head::Pow => match children.as_slice() {
                [a, b] => {
                    write_expr(a, Level::Postfix, out);
                    out.push('^');
                    write_expr(b, Level::Neg, out);
                }
                _ => write_list(children, out),
            },
            Head::Factorial => match children.as_slice() {
                [a] => {
                    write_expr(a, Level::Postfix, out);
                    out.push('!');
                }
                _ => write_list(children, out),
            },
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge => {
                match (relation_op(head), children.as_slice()) {
                    (Some(op), [l, r]) => {
                        write_expr(l, Level::Sum, out);
                        out.push_str(op);
                        write_expr(r, Level::Sum, out);
                    }
                    _ => write_list(children, out),
                }
            }
            Head::Define => match children.as_slice() {
                [target, rhs] => {
                    write_expr(target, Level::Sum, out);
                    out.push_str(" := ");
                    write_expr(rhs, Level::Relation, out);
                }
                _ => write_list(children, out),
            },
            Head::Fn(name) | Head::Call(name) => write_call(name.as_str(), children, out),
            Head::Opaque(name) => write_call(name, children, out),
            Head::Vector => {
                out.push('[');
                write_items(children, out);
                out.push(']');
            }
            Head::Matrix => {
                out.push('[');
                for (i, row) in children.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    // A row is a vector, so it prints with its own brackets.
                    write_bare(row, out);
                }
                out.push(']');
            }
            Head::Diff => write_calculus("diff", children, out),
            Head::Integral => write_calculus("int", children, out),
            Head::Limit => write_calculus("lim", children, out),
            Head::Sum => write_calculus("sum", children, out),
            Head::Product => write_calculus("prod", children, out),
            Head::Taylor => write_calculus("taylor", children, out),
        },
    }
}

/// Appends the canonical text of `d` (C5): `{mantissa}e{exp10}` for a non-negative exponent, a
/// decimal point inserted `|exp10|` digits from the right — zero-padded so at least one digit
/// stays before the point — for a negative one (`1.50`, `0.0015`, `0.0`).
fn write_decimal(d: &Decimal, out: &mut String) {
    let digits = d.mantissa.to_string();
    if d.exp10 >= 0 {
        out.push_str(&digits);
        out.push('e');
        out.push_str(&d.exp10.to_string());
        return;
    }
    let frac = d.exp10.unsigned_abs() as usize;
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

/// Appends an `Add`: terms at product level; a `Neg` term after the first becomes ` - u`, where
/// the parser reads a full product after the `-` (so `a - 2*x`, `a - -b`, `a - (b + c)`).
fn write_sum(terms: &[Expr], out: &mut String) {
    for (i, term) in terms.iter().enumerate() {
        if i > 0 {
            if let Expr::Node(Head::Neg, children) = term
                && let [u] = children.as_slice()
            {
                out.push_str(" - ");
                write_expr(u, Level::Product, out);
                continue;
            }
            out.push_str(" + ");
        }
        write_expr(term, Level::Product, out);
    }
}

/// Appends a `Mul`: factors joined by `*`, the first at product level (a leading `-` or `/`
/// stays bare: `-2*x^2`, `a/b*c`), the rest at power level (parenthesised there: `a*(b/c)`,
/// `a*(-b)`).
fn write_product(factors: &[Expr], out: &mut String) {
    for (i, factor) in factors.iter().enumerate() {
        if i > 0 {
            out.push('*');
            write_expr(factor, Level::Power, out);
        } else {
            write_expr(factor, Level::Product, out);
        }
    }
}

/// Appends `name(args)` with the arguments at sum level (C5: no space before the `(`, `, `
/// between the arguments).
fn write_call(name: &str, args: &[Expr], out: &mut String) {
    out.push_str(name);
    out.push('(');
    write_items(args, out);
    out.push(')');
}

/// Appends a calculus node as `keyword(args)`; `diff` drops a trailing order of 1.
fn write_calculus(keyword: &str, children: &[Expr], out: &mut String) {
    let mut args = children;
    if keyword == "diff"
        && let [rest @ .., last] = children
        && is_int_one(last)
    {
        args = rest;
    }
    out.push_str(keyword);
    out.push('(');
    write_items(args, out);
    out.push(')');
}

/// Appends `items` at sum level, separated by `, ` (C5).
fn write_items(items: &[Expr], out: &mut String) {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_expr(item, Level::Sum, out);
    }
}

/// The canonical text of the relation operator `head`, with one space on each side (C5).
fn relation_op(head: &Head) -> Option<&'static str> {
    match head {
        Head::Eq => Some(" = "),
        Head::Ne => Some(" /= "),
        Head::Lt => Some(" < "),
        Head::Le => Some(" <= "),
        Head::Gt => Some(" > "),
        Head::Ge => Some(" >= "),
        _ => None,
    }
}

/// Whether `e` is the integer 1 (the default order of `diff`).
fn is_int_one(e: &Expr) -> bool {
    matches!(e, Expr::Int(n) if *n == BigInt::from(1))
}

/// Fallback for a node whose arity is not the normal one (never reached for normal-form trees):
/// the children at atom level in parentheses.
fn write_list(children: &[Expr], out: &mut String) {
    out.push('(');
    for (i, child) in children.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_expr(child, Level::Atom, out);
    }
    out.push(')');
}
