//! StarMath export: the formula language of LibreOffice Math, for "Copy as
//! LibreOffice formula" — the text goes to the command box of LibreOffice Math.
//! [`print_starmath_in`] writes numbers in the base of the [`NumberStyle`] it is given;
//! [`print_starmath`] is the same in base 10.

use super::{
    IntervalPrint, Level, SumTerm, declaration_parts, factor_level, interval_print, is_frac,
    is_int_one, is_negative_literal, is_trailing_deg, leading_minus, level_of as base_level_of,
    piecewise_cases, product_needs_dot, sum_term, write_decimal_point,
};
use crate::ast::{Decimal, Expr, Head};
use crate::names::{GREEK_LETTERS, constant_letter, is_piecewise_function, is_solve_function};
use crate::radix::{NumberStyle, RADIX_TEN, decimal_in_base, written_integer};
use num_bigint::BigInt;

/// Prints `expr` as StarMath in base 10.
pub fn print_starmath(expr: &Expr) -> String {
    print_starmath_in(expr, &NumberStyle::default())
}

/// Prints `expr` as StarMath, writing every number — integers, the parts of a fraction,
/// exponents, decimals — in the base of `style` (see [`NumberStyle`]).
pub fn print_starmath_in(expr: &Expr, style: &NumberStyle) -> String {
    let mut out = String::new();
    write_expr(style, expr, Level::LOOSEST, false, &mut out);
    out
}

/// The level at which `expr` binds on its own in StarMath, beyond the shared
/// [`base_level_of`]: `25 cdot 10^{2}` is a product, and `a "mod" b` binds like a product
/// factor. A decimal with a negative mantissa keeps the `Neg` level the shared rule gives it.
fn level_of(expr: &Expr) -> Level {
    match expr {
        Expr::Decimal(d) if d.exp10 >= 0 && !is_negative_literal(expr) => Level::Product,
        _ if is_mod(expr) => Level::Product,
        _ => base_level_of(expr),
    }
}

/// Whether `expr` is the built-in `mod(a, b)`.
fn is_mod(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Fn(name), children) if name.as_str() == "mod" && children.len() == 2)
}

/// Appends `expr` to `out`, parenthesised when its level is below `min`, the level the
/// surrounding position requires. `in_exp` is set for the whole subtree under a `^{…}`.
fn write_expr(style: &NumberStyle, expr: &Expr, min: Level, in_exp: bool, out: &mut String) {
    if level_of(expr) < min {
        write_wrapped(style, expr, in_exp, out);
    } else {
        write_bare(style, expr, in_exp, out);
    }
}

/// Like [`write_expr`], but outside exponents a fraction is never parenthesised: `{a} over {b}`
/// delimits itself (`x {1} over {3}`). An inline `a / b` in an exponent does not.
fn write_loose(style: &NumberStyle, expr: &Expr, min: Level, in_exp: bool, out: &mut String) {
    if level_of(expr) < min && !(is_frac(expr) && !in_exp) {
        write_wrapped(style, expr, in_exp, out);
    } else {
        write_bare(style, expr, in_exp, out);
    }
}

/// Appends `expr` to `out` inside visible parentheses, always `left ( … right )`.
fn write_wrapped(style: &NumberStyle, expr: &Expr, in_exp: bool, out: &mut String) {
    let mut inner = String::new();
    write_bare(style, expr, in_exp, &mut inner);
    out.push_str("left ( ");
    out.push_str(&inner);
    out.push_str(" right )");
}

/// Appends `expr` to `out` without the parentheses [`write_expr`] would add.
fn write_bare(style: &NumberStyle, expr: &Expr, in_exp: bool, out: &mut String) {
    match expr {
        Expr::Int(n) => write_integer(style, n, out),
        Expr::Decimal(d) => write_decimal(style, d, out),
        Expr::Sym(name) => write_name(name.as_str(), out),
        Expr::Rational(r) => {
            let mut num = String::new();
            write_integer(style, r.numer(), &mut num);
            let mut den = String::new();
            write_integer(style, r.denom(), &mut den);
            if in_exp {
                // Inline inside an exponent.
                out.push_str(&num);
                out.push_str(" / ");
                out.push_str(&den);
            } else {
                write_frac(out, &num, &den);
            }
        }
        Expr::Node(head, children) => match head {
            Head::Add => write_sum(style, children, in_exp, out),
            Head::Mul => write_product(style, children, in_exp, out),
            Head::Div => write_binary(style, children, in_exp, out, |style, a, b, out| {
                if in_exp {
                    // Inline `a / b` with the canonical quotient rules — left operand at
                    // product level, right operand tighter than product.
                    write_expr(style, a, Level::Product, true, out);
                    out.push_str(" / ");
                    write_expr(style, b, Level::Power, true, out);
                } else {
                    let mut num = String::new();
                    write_loose(style, a, Level::LOOSEST, in_exp, &mut num);
                    let mut den = String::new();
                    write_loose(style, b, Level::LOOSEST, in_exp, &mut den);
                    write_frac(out, &num, &den);
                }
            }),
            Head::Neg => write_unary(style, children, in_exp, out, |style, u, out| {
                out.push_str("- ");
                write_after_minus(style, u, in_exp, out);
            }),
            Head::Pow => write_binary(style, children, in_exp, out, |style, a, b, out| {
                write_power_base(style, a, in_exp, out);
                out.push_str("^{");
                // The braces group the exponent, so it is never parenthesised.
                write_loose(style, b, Level::LOOSEST, true, out);
                out.push('}');
            }),
            // The postfix transpose: a superscript quoted T, the operand parenthesised
            // like a power's base.
            Head::Transpose => write_unary(style, children, in_exp, out, |style, a, out| {
                write_power_base(style, a, in_exp, out);
                out.push_str("^{\"T\"}");
            }),
            // `fact{…}` is StarMath's factorial operator; the double factorial is the
            // quoted postfix `"!!"` after a braced operand.
            Head::Factorial => write_unary(style, children, in_exp, out, |style, a, out| {
                out.push_str("fact{");
                write_base(style, a, in_exp, out);
                out.push('}');
            }),
            Head::DoubleFactorial => write_unary(style, children, in_exp, out, |style, a, out| {
                out.push('{');
                write_base(style, a, in_exp, out);
                out.push_str("} \"!!\"");
            }),
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge => {
                match relation_op(head) {
                    Some(op) => write_binary(style, children, in_exp, out, |style, l, r, out| {
                        write_loose(style, l, Level::Sum, in_exp, out);
                        out.push_str(op);
                        write_loose(style, r, Level::Sum, in_exp, out);
                    }),
                    None => write_list(style, children, in_exp, out),
                }
            }
            Head::Chain(kind) => match children.as_slice() {
                [lo, mid, hi] => {
                    write_loose(style, lo, Level::Sum, in_exp, out);
                    out.push_str(lt_op(kind.lower_closed()));
                    write_loose(style, mid, Level::Sum, in_exp, out);
                    out.push_str(lt_op(kind.upper_closed()));
                    write_loose(style, hi, Level::Sum, in_exp, out);
                }
                _ => write_list(style, children, in_exp, out),
            },
            // `and` joins its children at relation level, `or` at `and` level, so an `or`
            // inside an `and` gets parentheses.
            Head::And => write_items(style, children, " and ", Level::Relation, in_exp, out),
            Head::Or => write_items(style, children, " or ", Level::And, in_exp, out),
            Head::Declare => write_declare(style, children, in_exp, out),
            Head::Define => write_binary(style, children, in_exp, out, |style, lhs, rhs, out| {
                write_loose(style, lhs, Level::Sum, in_exp, out);
                out.push_str(" ≔ ");
                write_loose(style, rhs, Level::LOOSEST, in_exp, out);
            }),
            Head::Fn(name) if is_solve_function(name.as_str()) => {
                write_solve(style, children, in_exp, out)
            }
            Head::Fn(name) if is_piecewise_function(name.as_str()) => {
                write_piecewise(style, children, in_exp, out)
            }
            Head::Fn(name) => write_fn(style, name.as_str(), children, in_exp, out),
            Head::Call(name) => write_call(style, name.as_str(), children, in_exp, out),
            Head::Opaque(name) => write_call(style, name, children, in_exp, out),
            Head::Vector => {
                let mut inner = String::new();
                // A list may hold conditions, so its items print at the loosest level, without
                // parentheses.
                write_items(style, children, " , ", Level::LOOSEST, in_exp, &mut inner);
                out.push_str("left [ ");
                out.push_str(&inner);
                out.push_str(" right ]");
            }
            Head::Matrix => write_matrix(style, children, in_exp, out),
            Head::Diff => write_diff(style, children, in_exp, out),
            Head::Integral => write_integral(style, children, in_exp, out),
            Head::Limit => write_limit(style, children, in_exp, out),
            Head::Sum => write_big_op(style, "sum", children, in_exp, out),
            Head::Product => write_big_op(style, "prod", children, in_exp, out),
            Head::Taylor => {
                out.push_str("\"taylor\"");
                write_paren_args(style, children, in_exp, out);
            }
        },
    }
}

/// Appends a declaration: the name written like any other symbol (Greek and subscripts
/// included), ` : in `, `setR`, `setZ` or `setC` for the domain, then the interval after
/// ` ~ ` — `left ( 0 , infinity right )`, `left [ 0 , infinity right )`,
/// `left ( - infinity , 0 right )` or `left ( - infinity , 0 right ]` for the four stored
/// words, or `left <open> lower , upper right <close>` with each end's own bracket and the
/// bounds printed as ordinary expressions for a range — and nothing for `all`.
fn write_declare(style: &NumberStyle, children: &[Expr], in_exp: bool, out: &mut String) {
    match declaration_parts(children) {
        Some((name, domain, interval)) => {
            let Some(printed) = interval_print(children, interval) else {
                write_list(style, children, in_exp, out);
                return;
            };
            write_loose(style, name, Level::Sum, in_exp, out);
            out.push_str(" : in ");
            out.push_str(match domain {
                "real" => "setR",
                "integer" => "setZ",
                "complex" => "setC",
                other => other,
            });
            match printed {
                IntervalPrint::Shape(shape) => {
                    out.push_str(" ~ left ");
                    out.push(shape.open);
                    out.push(' ');
                    if shape.negative {
                        out.push_str("- infinity , 0");
                    } else {
                        out.push_str("0 , infinity");
                    }
                    out.push_str(" right ");
                    out.push(shape.close);
                }
                IntervalPrint::Range((open, lower), (close, upper)) => {
                    out.push_str(" ~ left ");
                    out.push(open);
                    out.push(' ');
                    write_loose(style, lower, Level::LOOSEST, in_exp, out);
                    out.push_str(" , ");
                    write_loose(style, upper, Level::LOOSEST, in_exp, out);
                    out.push_str(" right ");
                    out.push(close);
                }
                IntervalPrint::All => {}
            }
        }
        None => write_list(style, children, in_exp, out),
    }
}

/// Appends an `Add`: terms at product level joined with ` + `, each later term as
/// [`sum_term`] decides — so no sign ever follows a sign.
fn write_sum(style: &NumberStyle, terms: &[Expr], in_exp: bool, out: &mut String) {
    for (i, term) in terms.iter().enumerate() {
        if i > 0 {
            match sum_term(term, true) {
                SumTerm::Sub(u) => {
                    out.push_str(" - ");
                    write_after_minus(style, &u, in_exp, out);
                    continue;
                }
                SumTerm::Wrapped(wrapped) => {
                    out.push_str(" + ");
                    write_wrapped(style, wrapped, in_exp, out);
                    continue;
                }
                SumTerm::Plain => out.push_str(" + "),
            }
        }
        write_loose(style, term, Level::Product, in_exp, out);
    }
}

/// Appends `u` where a minus sign has just been printed, at product level: parenthesised
/// when its printed text starts with a minus, so the two signs never end up in a row.
/// StarMath fractions delimit themselves, so a quotient never counts as leading with a
/// minus.
fn write_after_minus(style: &NumberStyle, u: &Expr, in_exp: bool, out: &mut String) {
    if leading_minus(u, true) {
        write_wrapped(style, u, in_exp, out);
    } else {
        write_loose(style, u, Level::Product, in_exp, out);
    }
}

/// Appends a `Mul`: the first factor at product level (a leading `Neg` stays bare), the
/// rest at power level, separated by one space — or ` cdot ` when [`product_needs_dot`]
/// says the separator is a visible one. A trailing `deg` is the degree sign, with no separator.
/// Levels as in [`factor_level`].
fn write_product(style: &NumberStyle, factors: &[Expr], in_exp: bool, out: &mut String) {
    let mut prev_numeric = false;
    for (i, factor) in factors.iter().enumerate() {
        let mut text = String::new();
        let degree_sign = is_trailing_deg(factors, i);
        if degree_sign {
            text.push('°');
        } else if in_exp && is_frac(factor) {
            // An inline `a / b` factor is bracketed, so `(a / b) c` cannot read as
            // `a / (b c)`.
            write_wrapped(style, factor, in_exp, &mut text);
        } else {
            write_loose(style, factor, factor_level(i, factor), in_exp, &mut text);
        }
        // A number in a base above ten may be quoted.
        let numeric = text
            .trim_start_matches('"')
            .starts_with(|c: char| c.is_ascii_digit());
        if i > 0 && !degree_sign {
            let sep = if product_needs_dot(&factors[i - 1], factor, numeric, prev_numeric, in_exp) {
                " cdot "
            } else {
                " "
            };
            out.push_str(sep);
        }
        prev_numeric = numeric;
        out.push_str(&text);
    }
}

/// Appends a power base or factorial operand: parenthesised unless it is a name, a
/// non-negative number or a function call.
fn write_base(style: &NumberStyle, expr: &Expr, in_exp: bool, out: &mut String) {
    let bare = match expr {
        Expr::Sym(_) => true,
        // A negative number prints with a leading minus, so as a base it is parenthesised.
        Expr::Int(_) => !is_negative_literal(expr),
        Expr::Decimal(d) => d.exp10 < 0 && !is_negative_literal(expr),
        // `a "mod" b` is not call-shaped, so it is parenthesised as a base; a transpose is
        // call-shaped enough to stay bare as a factorial operand.
        Expr::Node(Head::Fn(_) | Head::Call(_) | Head::Opaque(_) | Head::Transpose, _)
            if !is_mod(expr) =>
        {
            true
        }
        Expr::Node(_, _) | Expr::Rational(_) => false,
    };
    if bare {
        write_bare(style, expr, in_exp, out);
    } else {
        write_wrapped(style, expr, in_exp, out);
    }
}

/// Appends the base of a power: as [`write_base`], but a name with a subscript and a
/// function or user call are braced — `{x_{1}}^{2}`, `{sin left ( x right )}^{2}` — so the
/// power follows the whole base instead of stacking above its last token. A transpose
/// prints as a superscript itself, so as a power's base it is parenthesised too.
fn write_power_base(style: &NumberStyle, expr: &Expr, in_exp: bool, out: &mut String) {
    let braced = match expr {
        Expr::Sym(name) => name.as_str().contains('_'),
        Expr::Node(Head::Fn(_) | Head::Call(_) | Head::Opaque(_), _) => !is_mod(expr),
        _ => false,
    };
    if braced {
        out.push('{');
        write_bare(style, expr, in_exp, out);
        out.push('}');
    } else if matches!(expr, Expr::Node(Head::Transpose, _)) {
        write_wrapped(style, expr, in_exp, out);
    } else {
        write_base(style, expr, in_exp, out);
    }
}

/// Appends a name: one letter as is, an all-digit part as is, a Greek name as its Unicode
/// letter (`omicron` as `ο`), `inf` as `infinity`, `zoo` as `+- infinity`, `nan` as `"?"`,
/// a constant with a letter ([`constant_letter`]) as that letter, any other multi-character
/// part quoted (`"mass"`); each `_` opens a `_{…}` that the next part is printed into,
/// closed after the last part — in a loop, so a name with very many subscripts does not
/// recurse once per `_`.
fn write_name(name: &str, out: &mut String) {
    let mut parts = name.split('_').peekable();
    while let Some(part) = parts.next() {
        write_name_part(part, out);
        if parts.peek().is_some() {
            out.push_str("_{");
        }
    }
    for _ in 0..name.matches('_').count() {
        out.push('}');
    }
}

/// Appends one `_`-free part of a name.
fn write_name_part(part: &str, out: &mut String) {
    let mut chars = part.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        out.push(c);
    } else if !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()) {
        out.push_str(part);
    } else if part == "inf" {
        out.push_str("infinity");
    } else if part == "zoo" {
        out.push_str("+- infinity");
    } else if part == "nan" {
        out.push_str("\"?\"");
    } else if let Some(letter) = constant_letter(part) {
        out.push(letter);
    } else if let Some(letter) = greek_letter(part) {
        out.push(letter);
    } else {
        out.push('"');
        out.push_str(part);
        out.push('"');
    }
}

/// The Unicode letter of a lowercase Greek name: `alpha` → `α`, `omicron` → `ο`, `pi` → `π`.
fn greek_letter(part: &str) -> Option<char> {
    GREEK_LETTERS
        .iter()
        .find(|(_, name)| *name == part)
        .map(|(letter, _)| *letter)
}

/// Appends a built-in function application: a special form, a StarMath operator, or the
/// quoted name with parenthesised arguments.
fn write_fn(style: &NumberStyle, name: &str, args: &[Expr], in_exp: bool, out: &mut String) {
    match (name, args) {
        ("sqrt", [a]) => {
            out.push_str("sqrt{");
            write_loose(style, a, Level::LOOSEST, in_exp, out);
            out.push('}');
        }
        ("abs", [a]) => {
            out.push_str("abs{");
            write_loose(style, a, Level::LOOSEST, in_exp, out);
            out.push('}');
        }
        ("floor", [a]) => {
            out.push_str("left lfloor ");
            write_loose(style, a, Level::LOOSEST, in_exp, out);
            out.push_str(" right rfloor");
        }
        ("ceil", [a]) => {
            out.push_str("left lceil ");
            write_loose(style, a, Level::LOOSEST, in_exp, out);
            out.push_str(" right rceil");
        }
        ("log", [x, b]) => {
            out.push_str("log_{");
            write_loose(style, b, Level::LOOSEST, in_exp, out);
            out.push('}');
            write_paren_args(style, std::slice::from_ref(x), in_exp, out);
        }
        ("comb", [n, k]) => {
            out.push_str("left ( binom{");
            write_loose(style, n, Level::LOOSEST, in_exp, out);
            out.push_str("}{");
            write_loose(style, k, Level::LOOSEST, in_exp, out);
            out.push_str("} right )");
        }
        ("BesselJ", [n, z]) => write_indexed(style, "J", n, z, in_exp, out),
        ("LambertW", [z, k]) => write_indexed(style, "W", k, z, in_exp, out),
        ("gamma", [a]) => {
            out.push('Γ');
            write_paren_args(style, std::slice::from_ref(a), in_exp, out);
        }
        ("mod", [a, b]) => {
            write_loose(style, a, Level::Power, in_exp, out);
            out.push_str(" \"mod\" ");
            write_loose(style, b, Level::Power, in_exp, out);
        }
        // The real and imaginary parts print as the quoted operators "Re" and "Im".
        ("re" | "im", args) => {
            out.push_str(if name == "re" { "\"Re\"" } else { "\"Im\"" });
            write_paren_args(style, args, in_exp, out);
        }
        ("conj", [a]) => {
            out.push_str("overline{");
            write_loose(style, a, Level::LOOSEST, in_exp, out);
            out.push('}');
        }
        _ => {
            match starmath_operator(name) {
                Some(op) => out.push_str(op),
                None => write_call_name(name, out),
            }
            write_paren_args(style, args, in_exp, out);
        }
    }
}

/// Appends a letter with an index below it and one parenthesised argument — the shape the
/// two-argument `BesselJ` and a `LambertW` branch print as (`J_{n} left ( z right )`,
/// `W_{k} left ( z right )`), kept in one place so the two arms cannot drift apart.
fn write_indexed(
    style: &NumberStyle,
    letter: &str,
    index: &Expr,
    arg: &Expr,
    in_exp: bool,
    out: &mut String,
) {
    out.push_str(letter);
    out.push_str("_{");
    write_loose(style, index, Level::LOOSEST, in_exp, out);
    out.push('}');
    write_paren_args(style, std::slice::from_ref(arg), in_exp, out);
}

/// Appends a user call or an opaque node: the name ([`write_call_name`]), then the
/// parenthesised arguments.
fn write_call(style: &NumberStyle, name: &str, args: &[Expr], in_exp: bool, out: &mut String) {
    write_call_name(name, out);
    write_paren_args(style, args, in_exp, out);
}

/// Appends a function or call name: one letter as is, otherwise quoted (`"erf"`), so the
/// name reads as one token and not as a product of letters.
fn write_call_name(name: &str, out: &mut String) {
    if name.chars().count() == 1 {
        out.push_str(name);
    } else {
        out.push('"');
        out.push_str(name);
        out.push('"');
    }
}

/// Appends `{num} over {den}` from two printed parts.
fn write_frac(out: &mut String, num: &str, den: &str) {
    out.push('{');
    out.push_str(num);
    out.push_str("} over {");
    out.push_str(den);
    out.push('}');
}

/// Appends `args` at sum level, separated by ` , `, inside the call's own parentheses
/// ` left ( … right )`.
fn write_paren_args(style: &NumberStyle, args: &[Expr], in_exp: bool, out: &mut String) {
    let mut inner = String::new();
    write_items(style, args, " , ", Level::Sum, in_exp, &mut inner);
    out.push_str(" left ( ");
    out.push_str(&inner);
    out.push_str(" right )");
}

/// Appends `items` at level `min`, separated by `sep`.
fn write_items(
    style: &NumberStyle,
    items: &[Expr],
    sep: &str,
    min: Level,
    in_exp: bool,
    out: &mut String,
) {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        write_loose(style, item, min, in_exp, out);
    }
}

/// Appends `solve(eq, unknowns)`: the quoted `"solve"` then the arguments inside the call's
/// parentheses — the equation (child 0) at the loosest level, so it prints without
/// parentheses, the unknowns at sum level like any other arguments.
fn write_solve(style: &NumberStyle, args: &[Expr], in_exp: bool, out: &mut String) {
    out.push_str("\"solve\"");
    let mut inner = String::new();
    if let Some((eq, rest)) = args.split_first() {
        write_loose(style, eq, Level::LOOSEST, in_exp, &mut inner);
        if !rest.is_empty() {
            inner.push_str(" , ");
        }
        write_items(style, rest, " , ", Level::Sum, in_exp, &mut inner);
    }
    out.push_str(" left ( ");
    out.push_str(&inner);
    out.push_str(" right )");
}

/// Appends `piecewise(v1, c1, …)` as a braced left-aligned matrix: `left lbrace matrix{…}
/// right none`, one row per case (see [`piecewise_cases`]) — `alignl {` the value at sum
/// level `} # alignl {` then `"if " ` and the condition at the loosest level (no
/// parentheses), or `"otherwise"` after a final `else` value — rows separated by ` ## `.
fn write_piecewise(style: &NumberStyle, children: &[Expr], in_exp: bool, out: &mut String) {
    out.push_str("left lbrace matrix{");
    for (i, value, condition) in piecewise_cases(children) {
        if i > 0 {
            out.push_str(" ## ");
        }
        out.push_str("alignl {");
        write_loose(style, value, Level::Sum, in_exp, out);
        out.push_str("} # alignl {");
        match condition {
            Some(condition) => {
                out.push_str("\"if \" ");
                write_loose(style, condition, Level::LOOSEST, in_exp, out);
            }
            None => out.push_str("\"otherwise\""),
        }
        out.push('}');
    }
    out.push_str("} right none");
}

/// Appends a matrix as `left ( matrix{…} right )`: rows separated by ` ## `, cells by
/// ` # `.
fn write_matrix(style: &NumberStyle, rows: &[Expr], in_exp: bool, out: &mut String) {
    out.push_str("left ( matrix{");
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            out.push_str(" ## ");
        }
        match row {
            Expr::Node(Head::Vector, cells) => {
                for (j, cell) in cells.iter().enumerate() {
                    if j > 0 {
                        out.push_str(" # ");
                    }
                    write_loose(style, cell, Level::Sum, in_exp, out);
                }
            }
            _ => write_loose(style, row, Level::Sum, in_exp, out),
        }
    }
    out.push_str("} right )");
}

/// Appends `diff(f, x, n)`: `{d} over {d x} f`, or `{d^{n}} over {d x^{n}} f` for order
/// n ≠ 1.
fn write_diff(style: &NumberStyle, children: &[Expr], in_exp: bool, out: &mut String) {
    match children {
        [f, x, n] => {
            let first_order = is_int_one(n);
            out.push_str("{d");
            if !first_order {
                out.push_str("^{");
                write_bare(style, n, in_exp, out);
                out.push('}');
            }
            out.push_str("} over {d ");
            write_variable(style, x, in_exp, out);
            if !first_order {
                out.push_str("^{");
                write_bare(style, n, in_exp, out);
                out.push('}');
            }
            out.push_str("} ");
            write_loose(style, f, Level::Product, in_exp, out);
        }
        _ => write_list(style, children, in_exp, out),
    }
}

/// Appends `int(f, x)` or `int(f, x, a, b)`: `int {f ` d x}` /
/// `int from{a} to{b} {f ` d x}` — the backtick is StarMath's small space before the
/// differential.
fn write_integral(style: &NumberStyle, children: &[Expr], in_exp: bool, out: &mut String) {
    match children {
        [f, x] => {
            out.push_str("int {");
            write_loose(style, f, Level::Product, in_exp, out);
            out.push_str(" ` d ");
            write_variable(style, x, in_exp, out);
            out.push('}');
        }
        [f, x, a, b] => {
            out.push_str("int from{");
            write_loose(style, a, Level::LOOSEST, in_exp, out);
            out.push_str("} to{");
            write_loose(style, b, Level::LOOSEST, in_exp, out);
            out.push_str("} {");
            write_loose(style, f, Level::Product, in_exp, out);
            out.push_str(" ` d ");
            write_variable(style, x, in_exp, out);
            out.push('}');
        }
        _ => write_list(style, children, in_exp, out),
    }
}

/// Appends `lim(f, x, p)` or `lim(f, x, p, dir)`: `lim from{x toward p} {f}`, with the
/// point braced and superscripted `"-"` / `"+"` for a one-sided limit.
fn write_limit(style: &NumberStyle, children: &[Expr], in_exp: bool, out: &mut String) {
    match children {
        [f, x, p] | [f, x, p, _] => {
            let mut point = String::new();
            write_loose(style, p, Level::LOOSEST, in_exp, &mut point);
            if let Some(dir) = children.get(3)
                && let Expr::Sym(name) = dir
            {
                let superscript = match name.as_str() {
                    "left" => Some("\"-\""),
                    "right" => Some("\"+\""),
                    _ => None,
                };
                if let Some(superscript) = superscript {
                    let mut sided = String::from("{");
                    sided.push_str(&point);
                    sided.push_str("}^{");
                    sided.push_str(superscript);
                    sided.push('}');
                    point = sided;
                }
            }
            out.push_str("lim from{");
            write_variable(style, x, in_exp, out);
            out.push_str(" toward ");
            out.push_str(&point);
            out.push_str("} {");
            write_loose(style, f, Level::Product, in_exp, out);
            out.push('}');
        }
        _ => write_list(style, children, in_exp, out),
    }
}

/// Appends `sum(f, k, a, b)` / `prod(f, k, a, b)` with the operator `op`:
/// `sum from{k = a} to{b} {f}`.
fn write_big_op(style: &NumberStyle, op: &str, children: &[Expr], in_exp: bool, out: &mut String) {
    match children {
        [f, k, a, b] => {
            out.push_str(op);
            out.push_str(" from{");
            write_variable(style, k, in_exp, out);
            out.push_str(" = ");
            write_loose(style, a, Level::LOOSEST, in_exp, out);
            out.push_str("} to{");
            write_loose(style, b, Level::LOOSEST, in_exp, out);
            out.push_str("} {");
            write_loose(style, f, Level::Product, in_exp, out);
            out.push('}');
        }
        _ => write_list(style, children, in_exp, out),
    }
}

/// Appends a differentiation/integration variable or a sum index: a name printed like any
/// other symbol, anything else at the loosest level.
fn write_variable(style: &NumberStyle, expr: &Expr, in_exp: bool, out: &mut String) {
    match expr {
        Expr::Sym(name) => write_name(name.as_str(), out),
        _ => write_loose(style, expr, Level::LOOSEST, in_exp, out),
    }
}

/// Appends the integer `n` in the base of `style`.
fn write_integer(style: &NumberStyle, n: &BigInt, out: &mut String) {
    write_number_text(style, &written_integer(n, style.radix), out);
}

/// Appends a number text, quoted when it contains a letter in a base above 10 (`"1F"`):
/// a bare letter digit would read as a name, not as part of the number.
fn write_number_text(style: &NumberStyle, text: &str, out: &mut String) {
    if style.radix != RADIX_TEN && text.chars().any(|c| c.is_ascii_alphabetic()) {
        out.push('"');
        out.push_str(text);
        out.push('"');
    } else {
        out.push_str(text);
    }
}

/// Appends a decimal in the base of `style`: in base 10 the canonical digits for a negative
/// `exp10` (`1.50`, `0.05`) and `{mantissa} cdot 10^{exp10}` for a non-negative one
/// (`25 cdot 10^{2}`); in another base the value written positionally (see
/// [`decimal_in_base`]), quoted when its text contains a letter.
fn write_decimal(style: &NumberStyle, d: &Decimal, out: &mut String) {
    if style.radix == RADIX_TEN {
        if d.exp10 >= 0 {
            out.push_str(&d.mantissa.to_string());
            out.push_str(" cdot 10^{");
            out.push_str(&d.exp10.to_string());
            out.push('}');
        } else {
            write_decimal_point(out, &d.mantissa, d.exp10);
        }
    } else {
        write_number_text(style, &decimal_in_base(d, style.radix, style.digits), out);
    }
}

/// The StarMath text of the relation operator `head`, with one space on each side.
fn relation_op(head: &Head) -> Option<&'static str> {
    match head {
        Head::Eq => Some(" = "),
        Head::Ne => Some(" <> "),
        Head::Lt => Some(lt_op(false)),
        Head::Le => Some(lt_op(true)),
        Head::Gt => Some(" > "),
        Head::Ge => Some(" >= "),
        _ => None,
    }
}

/// The StarMath text of `<` or `<=`, with one space on each side.
fn lt_op(closed: bool) -> &'static str {
    if closed { " <= " } else { " < " }
}

/// The StarMath operator for a built-in function that has one — the bare names, the
/// `arcsin`/`arccos`/`arctan` spellings and the `func ` forms —; `None` for the rest, which
/// print as a bare one-letter name or a quoted name (see [`write_call_name`]).
fn starmath_operator(name: &str) -> Option<&'static str> {
    match name {
        "sin" => Some("sin"),
        "cos" => Some("cos"),
        "tan" => Some("tan"),
        "cot" => Some("cot"),
        "sinh" => Some("sinh"),
        "cosh" => Some("cosh"),
        "tanh" => Some("tanh"),
        "coth" => Some("coth"),
        "ln" => Some("ln"),
        "log" => Some("log"),
        "exp" => Some("exp"),
        "asin" => Some("arcsin"),
        "acos" => Some("arccos"),
        "atan" => Some("arctan"),
        "max" => Some("func max"),
        "min" => Some("func min"),
        "gcd" => Some("func gcd"),
        "phase" => Some("func arg"),
        "sec" => Some("func sec"),
        "csc" => Some("func csc"),
        _ => None,
    }
}

/// Fallback for a node whose arity is not the normal one (never reached for normal-form
/// trees): the children at atom level in parentheses.
fn write_list(style: &NumberStyle, children: &[Expr], in_exp: bool, out: &mut String) {
    let mut inner = String::new();
    write_items(style, children, " , ", Level::Atom, in_exp, &mut inner);
    out.push_str("left ( ");
    out.push_str(&inner);
    out.push_str(" right )");
}

/// Appends a unary node via `f(u)`, falling back to [`write_list`] when the arity is not 1.
fn write_unary(
    style: &NumberStyle,
    children: &[Expr],
    in_exp: bool,
    out: &mut String,
    f: impl FnOnce(&NumberStyle, &Expr, &mut String),
) {
    match children {
        [u] => f(style, u, out),
        _ => write_list(style, children, in_exp, out),
    }
}

/// Appends a binary node via `f(a, b)`, falling back to [`write_list`] when the arity is not 2.
fn write_binary(
    style: &NumberStyle,
    children: &[Expr],
    in_exp: bool,
    out: &mut String,
    f: impl FnOnce(&NumberStyle, &Expr, &Expr, &mut String),
) {
    match children {
        [a, b] => f(style, a, b, out),
        _ => write_list(style, children, in_exp, out),
    }
}
