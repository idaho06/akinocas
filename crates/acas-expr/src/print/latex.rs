//! LaTeX export (rendering.md §3a, rules T1–T11): math-mode LaTeX for "copy as LaTeX" and `.tex`
//! export.

use crate::ast::{Decimal, Expr, Head};
use crate::names::GREEK_NAMES;
use num_bigint::BigInt;

/// Prints `expr` as math-mode LaTeX (rendering.md §3a). Needs no package beyond `amsmath`.
pub fn print_latex(expr: &Expr) -> String {
    let mut out = String::new();
    write_expr(expr, Level::Relation, false, &mut out);
    out
}

/// A precedence level of LaTeX output, loosest to tightest — the same order as the canonical
/// printer: relation/define, sum, product, unary sign, power, postfix `!`, atom.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    /// Relations and definitions.
    Relation,
    /// Sums.
    Sum,
    /// Products and `a \bmod b`.
    Product,
    /// Unary minus.
    Neg,
    /// Powers.
    Power,
    /// Postfix `!`.
    Postfix,
    /// Names, numbers, calls, vectors, matrices, calculus nodes.
    Atom,
}

/// The level at which `expr` binds on its own; [`write_expr`] parenthesises an expression whose
/// level is below the level its position requires.
fn level_of(expr: &Expr) -> Level {
    match expr {
        // `25 \cdot 10^{2}` is a product (T5).
        Expr::Decimal(d) if d.exp10 >= 0 => Level::Product,
        Expr::Int(_) | Expr::Decimal(_) | Expr::Sym(_) => Level::Atom,
        // A rational prints as a quotient, so it binds like a `Div`.
        Expr::Rational(_) => Level::Product,
        Expr::Node(head, children) => match head {
            Head::Add => Level::Sum,
            Head::Mul | Head::Div => Level::Product,
            Head::Neg => Level::Neg,
            Head::Pow => Level::Power,
            Head::Factorial => Level::Postfix,
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Define => {
                Level::Relation
            }
            // `a \bmod b` binds like a product factor (T9).
            Head::Fn(name) if name.as_str() == "mod" && children.len() == 2 => Level::Product,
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

/// Whether `expr` prints as a fraction (`\frac{a}{b}` outside exponents, inline `a/b` inside
/// them) — self-delimiting, so it never needs parentheses around it (T3, T6).
fn is_frac(expr: &Expr) -> bool {
    matches!(expr, Expr::Rational(_) | Expr::Node(Head::Div, _))
}

/// Appends `expr` to `out`, parenthesised (T1) when its level is below `min`, the level the
/// surrounding position requires. `in_exp` is set for the whole subtree under a `^{…}`.
fn write_expr(expr: &Expr, min: Level, in_exp: bool, out: &mut String) {
    if level_of(expr) < min {
        write_wrapped(expr, in_exp, out);
    } else {
        write_bare(expr, in_exp, out);
    }
}

/// Like [`write_expr`], but outside exponents a fraction is never parenthesised: `\frac{a}{b}`
/// delimits itself (T6: `x \frac{1}{3}`). An inline `a/b` in an exponent does not.
fn write_loose(expr: &Expr, min: Level, in_exp: bool, out: &mut String) {
    if level_of(expr) < min && !(is_frac(expr) && !in_exp) {
        write_wrapped(expr, in_exp, out);
    } else {
        write_bare(expr, in_exp, out);
    }
}

/// Appends `expr` to `out` inside T1 parentheses: `(`…`)` normally, `\left(`…`\right)` when the
/// printed content is tall.
fn write_wrapped(expr: &Expr, in_exp: bool, out: &mut String) {
    let mut inner = String::new();
    write_bare(expr, in_exp, &mut inner);
    emit_delimited("(", ")", &inner, out);
}

/// Appends `inner` between `open` and `close`, growing to `\left`…`\right` when `inner` is tall
/// (T1): it contains a `\frac` (not an inline `a/b` in an exponent), a `\sum`, `\prod`, `\int`
/// or a matrix.
fn emit_delimited(open: &str, close: &str, inner: &str, out: &mut String) {
    if is_tall(inner) {
        out.push_str("\\left");
        out.push_str(open);
        out.push_str(inner);
        out.push_str("\\right");
        out.push_str(close);
    } else {
        out.push_str(open);
        out.push_str(inner);
        out.push_str(close);
    }
}

/// Whether the printed text `s` is tall (T1).
fn is_tall(s: &str) -> bool {
    s.contains("\\frac")
        || s.contains("\\sum")
        || s.contains("\\prod")
        || s.contains("\\int")
        || s.contains("\\begin{pmatrix}")
}

/// Appends `expr` to `out` without the parentheses [`write_expr`] would add.
fn write_bare(expr: &Expr, in_exp: bool, out: &mut String) {
    match expr {
        Expr::Int(n) => out.push_str(&n.to_string()),
        Expr::Decimal(d) => write_decimal(d, out),
        Expr::Sym(name) => write_name(name.as_str(), out),
        Expr::Rational(r) => {
            let num = r.numer().to_string();
            let den = r.denom().to_string();
            if in_exp {
                // T3: inline inside an exponent.
                out.push_str(&num);
                out.push('/');
                out.push_str(&den);
            } else {
                out.push_str("\\frac{");
                out.push_str(&num);
                out.push_str("}{");
                out.push_str(&den);
                out.push('}');
            }
        }
        Expr::Node(head, children) => match head {
            Head::Add => write_sum(children, in_exp, out),
            Head::Mul => write_product(children, in_exp, out),
            Head::Div => match children.as_slice() {
                [a, b] => {
                    if in_exp {
                        // T3: inline `a/b` with the canonical quotient rules — left operand at
                        // product level, right operand tighter than product.
                        write_expr(a, Level::Product, true, out);
                        out.push('/');
                        write_expr(b, Level::Power, true, out);
                    } else {
                        out.push_str("\\frac{");
                        write_loose(a, Level::Relation, in_exp, out);
                        out.push_str("}{");
                        write_loose(b, Level::Relation, in_exp, out);
                        out.push('}');
                    }
                }
                _ => write_list(children, in_exp, out),
            },
            Head::Neg => match children.as_slice() {
                [u] => {
                    out.push('-');
                    write_loose(u, Level::Product, in_exp, out);
                }
                _ => write_list(children, in_exp, out),
            },
            Head::Pow => match children.as_slice() {
                [a, b] => {
                    write_base(a, in_exp, out);
                    out.push_str("^{");
                    write_loose(b, Level::Product, true, out);
                    out.push('}');
                }
                _ => write_list(children, in_exp, out),
            },
            Head::Factorial => match children.as_slice() {
                [a] => {
                    write_base(a, in_exp, out);
                    out.push('!');
                }
                _ => write_list(children, in_exp, out),
            },
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge => {
                match (relation_op(head), children.as_slice()) {
                    (Some(op), [l, r]) => {
                        write_loose(l, Level::Sum, in_exp, out);
                        out.push_str(op);
                        write_loose(r, Level::Sum, in_exp, out);
                    }
                    _ => write_list(children, in_exp, out),
                }
            }
            Head::Define => match children.as_slice() {
                [lhs, rhs] => {
                    write_loose(lhs, Level::Sum, in_exp, out);
                    out.push_str(" := ");
                    write_loose(rhs, Level::Relation, in_exp, out);
                }
                _ => write_list(children, in_exp, out),
            },
            Head::Fn(name) => write_fn(name.as_str(), children, in_exp, out),
            Head::Call(name) => write_call(name.as_str(), children, in_exp, out),
            Head::Opaque(name) => write_call(name, children, in_exp, out),
            Head::Vector => {
                let mut inner = String::new();
                write_items(children, in_exp, &mut inner);
                emit_delimited("[", "]", &inner, out);
            }
            Head::Matrix => write_matrix(children, in_exp, out),
            Head::Diff => write_diff(children, in_exp, out),
            Head::Integral => write_integral(children, in_exp, out),
            Head::Limit => write_limit(children, in_exp, out),
            Head::Sum => write_big_op("\\sum", children, in_exp, out),
            Head::Product => write_big_op("\\prod", children, in_exp, out),
            Head::Taylor => {
                out.push_str("\\operatorname{taylor}");
                write_paren_args(children, in_exp, out);
            }
        },
    }
}

/// Appends an `Add` (T5): terms at product level joined with ` + `; a `Neg` term after the first
/// becomes ` - u`.
fn write_sum(terms: &[Expr], in_exp: bool, out: &mut String) {
    for (i, term) in terms.iter().enumerate() {
        if i > 0 {
            if let Expr::Node(Head::Neg, children) = term
                && let [u] = children.as_slice()
            {
                out.push_str(" - ");
                write_loose(u, Level::Product, in_exp, out);
                continue;
            }
            out.push_str(" + ");
        }
        write_loose(term, Level::Product, in_exp, out);
    }
}

/// Appends a `Mul` (T6): the first factor at product level (a leading `Neg` stays bare), the
/// rest at power level, separated by one space — or ` \cdot ` before a factor that starts with a
/// digit or is a `Neg`, and before a `\frac` that directly follows a numeric factor.
fn write_product(factors: &[Expr], in_exp: bool, out: &mut String) {
    let mut prev_numeric = false;
    for (i, factor) in factors.iter().enumerate() {
        let mut text = String::new();
        if in_exp && is_frac(factor) {
            // T3: an inline `a/b` factor is bracketed, so `(a/b) c` cannot read as a/(b c).
            write_wrapped(factor, in_exp, &mut text);
        } else {
            let min = if i == 0 { Level::Product } else { Level::Power };
            write_loose(factor, min, in_exp, &mut text);
        }
        let numeric = text.starts_with(|c: char| c.is_ascii_digit());
        if i > 0 {
            let neg = matches!(factor, Expr::Node(Head::Neg, _));
            let cdot = neg || numeric || (is_frac(factor) && !in_exp && prev_numeric);
            out.push_str(if cdot { " \\cdot " } else { " " });
        }
        prev_numeric = numeric;
        out.push_str(&text);
    }
}

/// Appends a power base or factorial operand (T7): parenthesised (T1) unless it is a name, a
/// number or a function call.
fn write_base(expr: &Expr, in_exp: bool, out: &mut String) {
    let bare = match expr {
        Expr::Sym(_) | Expr::Int(_) => true,
        Expr::Decimal(d) => d.exp10 < 0,
        Expr::Node(head, children) => match head {
            // T9: `a \bmod b` is not call-shaped, so it is parenthesised as a base.
            Head::Fn(name) if !(name.as_str() == "mod" && children.len() == 2) => true,
            Head::Call(_) | Head::Opaque(_) => true,
            _ => false,
        },
        Expr::Rational(_) => false,
    };
    if bare {
        write_bare(expr, in_exp, out);
    } else {
        write_wrapped(expr, in_exp, out);
    }
}

/// Appends a name (T2, T4): one letter as is, a Greek name as `\alpha` (`omicron` as `o`), `inf`
/// as `\infty`, other multi-letter names as `\mathrm{…}`; after the first `_` the rest is
/// printed by the same rule inside `_{…}`.
fn write_name(name: &str, out: &mut String) {
    if let Some((base, rest)) = name.split_once('_') {
        write_name_part(base, out);
        out.push_str("_{");
        write_name(rest, out);
        out.push('}');
    } else {
        write_name_part(name, out);
    }
}

/// Appends one `_`-free part of a name (T2).
fn write_name_part(part: &str, out: &mut String) {
    let mut chars = part.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        out.push(c);
    } else if !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()) {
        out.push_str(part);
    } else if part == "omicron" {
        out.push('o');
    } else if part == "inf" {
        out.push_str("\\infty");
    } else if GREEK_NAMES.contains(&part) {
        out.push('\\');
        out.push_str(part);
    } else {
        out.push_str("\\mathrm{");
        out.push_str(part);
        out.push('}');
    }
}

/// Appends a built-in function application (T9): a special form, a LaTeX operator, or
/// `\operatorname{name}(args)`.
fn write_fn(name: &str, args: &[Expr], in_exp: bool, out: &mut String) {
    match (name, args) {
        ("sqrt", [a]) => {
            out.push_str("\\sqrt{");
            write_loose(a, Level::Relation, in_exp, out);
            out.push('}');
        }
        ("abs", [a]) => {
            out.push_str("\\left|");
            write_loose(a, Level::Relation, in_exp, out);
            out.push_str("\\right|");
        }
        ("floor", [a]) => {
            out.push_str("\\lfloor ");
            write_loose(a, Level::Relation, in_exp, out);
            out.push_str(" \\rfloor");
        }
        ("ceil", [a]) => {
            out.push_str("\\lceil ");
            write_loose(a, Level::Relation, in_exp, out);
            out.push_str(" \\rceil");
        }
        ("log", [x, b]) => {
            out.push_str("\\log_{");
            write_loose(b, Level::Relation, in_exp, out);
            out.push('}');
            write_paren_args(std::slice::from_ref(x), in_exp, out);
        }
        ("comb", [n, k]) => {
            out.push_str("\\binom{");
            write_loose(n, Level::Relation, in_exp, out);
            out.push_str("}{");
            write_loose(k, Level::Relation, in_exp, out);
            out.push('}');
        }
        ("gamma", [a]) => {
            out.push_str("\\Gamma");
            write_paren_args(std::slice::from_ref(a), in_exp, out);
        }
        ("mod", [a, b]) => {
            write_loose(a, Level::Power, in_exp, out);
            out.push_str(" \\bmod ");
            write_loose(b, Level::Power, in_exp, out);
        }
        _ => {
            if let Some(op) = latex_operator(name) {
                out.push_str(op);
            } else {
                out.push_str("\\operatorname{");
                out.push_str(name);
                out.push('}');
            }
            write_paren_args(args, in_exp, out);
        }
    }
}

/// Appends a user call or an opaque node (T2, T9): one letter as is, otherwise
/// `\operatorname{name}`, then the parenthesised arguments.
fn write_call(name: &str, args: &[Expr], in_exp: bool, out: &mut String) {
    if name.chars().count() == 1 {
        out.push_str(name);
    } else {
        out.push_str("\\operatorname{");
        out.push_str(name);
        out.push('}');
    }
    write_paren_args(args, in_exp, out);
}

/// Appends `args` at sum level, separated by `, `, inside T1 parentheses (the call's own
/// brackets grow when an argument is tall).
fn write_paren_args(args: &[Expr], in_exp: bool, out: &mut String) {
    let mut inner = String::new();
    write_items(args, in_exp, &mut inner);
    emit_delimited("(", ")", &inner, out);
}

/// Appends `items` at sum level, separated by `, `.
fn write_items(items: &[Expr], in_exp: bool, out: &mut String) {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_loose(item, Level::Sum, in_exp, out);
    }
}

/// Appends a matrix (T11) as a `pmatrix` environment: rows separated by ` \\ `, cells by ` & `.
fn write_matrix(rows: &[Expr], in_exp: bool, out: &mut String) {
    out.push_str("\\begin{pmatrix} ");
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            out.push_str(" \\\\ ");
        }
        match row {
            Expr::Node(Head::Vector, cells) => {
                for (j, cell) in cells.iter().enumerate() {
                    if j > 0 {
                        out.push_str(" & ");
                    }
                    write_loose(cell, Level::Sum, in_exp, out);
                }
            }
            _ => write_loose(row, Level::Sum, in_exp, out),
        }
    }
    out.push_str(" \\end{pmatrix}");
}

/// Appends `diff(f, x, n)` (T10): `\frac{d}{dx} f`, or `\frac{d^{n}}{dx^{n}} f` for order n ≠ 1.
fn write_diff(children: &[Expr], in_exp: bool, out: &mut String) {
    match children {
        [f, x, n] => {
            let first_order = matches!(n, Expr::Int(v) if *v == BigInt::from(1));
            out.push_str("\\frac{d");
            if !first_order {
                out.push_str("^{");
                write_bare(n, in_exp, out);
                out.push('}');
            }
            out.push_str("}{d");
            write_variable(x, in_exp, out);
            if !first_order {
                out.push_str("^{");
                write_bare(n, in_exp, out);
                out.push('}');
            }
            out.push_str("} ");
            write_loose(f, Level::Product, in_exp, out);
        }
        _ => write_list(children, in_exp, out),
    }
}

/// Appends `int(f, x)` or `int(f, x, a, b)` (T10): `\int f \, dx` / `\int_{a}^{b} f \, dx`.
fn write_integral(children: &[Expr], in_exp: bool, out: &mut String) {
    match children {
        [f, x] => {
            out.push_str("\\int ");
            write_loose(f, Level::Product, in_exp, out);
            out.push_str(" \\, d");
            write_variable(x, in_exp, out);
        }
        [f, x, a, b] => {
            out.push_str("\\int_{");
            write_loose(a, Level::Relation, in_exp, out);
            out.push_str("}^{");
            write_loose(b, Level::Relation, in_exp, out);
            out.push_str("} ");
            write_loose(f, Level::Product, in_exp, out);
            out.push_str(" \\, d");
            write_variable(x, in_exp, out);
        }
        _ => write_list(children, in_exp, out),
    }
}

/// Appends `lim(f, x, p)` or `lim(f, x, p, dir)` (T10): `\lim_{x \to p} f`, with `p^{-}` / `p^{+}`
/// for a one-sided limit.
fn write_limit(children: &[Expr], in_exp: bool, out: &mut String) {
    match children {
        [f, x, p] | [f, x, p, _] => {
            let mut point = String::new();
            write_loose(p, Level::Relation, in_exp, &mut point);
            if let Some(dir) = children.get(3)
                && let Expr::Sym(name) = dir
            {
                match name.as_str() {
                    "left" => point.push_str("^{-}"),
                    "right" => point.push_str("^{+}"),
                    _ => {}
                }
            }
            out.push_str("\\lim_{");
            write_variable(x, in_exp, out);
            out.push_str(" \\to ");
            out.push_str(&point);
            out.push_str("} ");
            write_loose(f, Level::Product, in_exp, out);
        }
        _ => write_list(children, in_exp, out),
    }
}

/// Appends `sum(f, k, a, b)` / `prod(f, k, a, b)` (T10) with the operator `op`:
/// `\sum_{k=a}^{b} f`.
fn write_big_op(op: &str, children: &[Expr], in_exp: bool, out: &mut String) {
    match children {
        [f, k, a, b] => {
            out.push_str(op);
            out.push_str("_{");
            write_variable(k, in_exp, out);
            out.push('=');
            write_loose(a, Level::Relation, in_exp, out);
            out.push_str("}^{");
            write_loose(b, Level::Relation, in_exp, out);
            out.push_str("} ");
            write_loose(f, Level::Product, in_exp, out);
        }
        _ => write_list(children, in_exp, out),
    }
}

/// Appends a differentiation/integration variable or a sum index: a name by T2, anything else
/// at relation level.
fn write_variable(expr: &Expr, in_exp: bool, out: &mut String) {
    match expr {
        Expr::Sym(name) => write_name(name.as_str(), out),
        _ => write_loose(expr, Level::Relation, in_exp, out),
    }
}

/// Appends a decimal (T5): the canonical digits for a negative `exp10` (`1.50`, `0.05`), and
/// `{mantissa} \cdot 10^{exp10}` for a non-negative one (`25 \cdot 10^{2}`).
fn write_decimal(d: &Decimal, out: &mut String) {
    if d.exp10 >= 0 {
        out.push_str(&d.mantissa.to_string());
        out.push_str(" \\cdot 10^{");
        out.push_str(&d.exp10.to_string());
        out.push('}');
        return;
    }
    let digits = d.mantissa.to_string();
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

/// The LaTeX text of the relation operator `head`, with one space on each side (T8).
fn relation_op(head: &Head) -> Option<&'static str> {
    match head {
        Head::Eq => Some(" = "),
        Head::Ne => Some(" \\neq "),
        Head::Lt => Some(" < "),
        Head::Le => Some(" \\le "),
        Head::Gt => Some(" > "),
        Head::Ge => Some(" \\ge "),
        _ => None,
    }
}

/// The LaTeX operator for a built-in function that has one (T9); `None` for the rest, which
/// print as `\operatorname{name}`.
fn latex_operator(name: &str) -> Option<&'static str> {
    match name {
        "sin" => Some("\\sin"),
        "cos" => Some("\\cos"),
        "tan" => Some("\\tan"),
        "cot" => Some("\\cot"),
        "sec" => Some("\\sec"),
        "csc" => Some("\\csc"),
        "sinh" => Some("\\sinh"),
        "cosh" => Some("\\cosh"),
        "tanh" => Some("\\tanh"),
        "coth" => Some("\\coth"),
        "exp" => Some("\\exp"),
        "ln" => Some("\\ln"),
        "log" => Some("\\log"),
        "max" => Some("\\max"),
        "min" => Some("\\min"),
        "gcd" => Some("\\gcd"),
        "asin" => Some("\\arcsin"),
        "acos" => Some("\\arccos"),
        "atan" => Some("\\arctan"),
        _ => None,
    }
}

/// Fallback for a node whose arity is not the normal one (never reached for normal-form trees):
/// the children at atom level in parentheses.
fn write_list(children: &[Expr], in_exp: bool, out: &mut String) {
    out.push('(');
    for (i, child) in children.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_loose(child, Level::Atom, in_exp, out);
    }
    out.push(')');
}
