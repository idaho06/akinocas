//! Presentation MathML for the screen: laid out by formulary
//! in `acas-render`, with the selected subexpression highlighted by `mathbackground`.

use super::{
    IntervalPrint, Level, SumTerm, abs_literal, declaration_parts, domain_letter, factor_level,
    interval_print, is_frac, is_int_one, is_negative_literal, is_trailing_deg, leading_minus,
    level_of as base_level_of, piecewise_cases, product_needs_dot, sum_term, write_decimal_point,
};
use crate::ast::{Decimal, Expr, Head, Path};
use crate::names::{GREEK_LETTERS, constant_letter, is_piecewise_function, is_solve_function};
use crate::radix::{NumberStyle, RADIX_TEN, decimal_in_base, written_integer};

/// Colours of printed math. Kept free of any GUI type so this crate stays egui-free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MathTheme {
    /// Background of the selected subexpression, RGBA; printed as `#rrggbbaa`.
    pub highlight: [u8; 4],
}

impl Default for MathTheme {
    /// `#3a5f9f55`, the default highlight colour.
    fn default() -> Self {
        Self {
            highlight: [0x3a, 0x5f, 0x9f, 0x55],
        }
    }
}

/// Prints `expr` as a whole `<math display="block">` document in base 10. The node at
/// `selection`, if it is in the tree, gets ` mathbackground="#rrggbbaa"` on its element;
/// nothing else depends on the selection.
pub fn print_mathml(expr: &Expr, selection: Option<&Path>, theme: &MathTheme) -> String {
    print_mathml_in(expr, selection, theme, &NumberStyle::default())
}

/// Prints `expr` as a whole `<math display="block">` document, writing every number — integers,
/// the parts of a fraction, exponents, decimals — in the base of `style` (see
/// [`NumberStyle`]). The node at `selection`, if it is in the tree, gets
/// ` mathbackground="#rrggbbaa"` on its element; nothing else depends on the selection.
pub fn print_mathml_in(
    expr: &Expr,
    selection: Option<&Path>,
    theme: &MathTheme,
    style: &NumberStyle,
) -> String {
    let mut printer = Printer {
        out: String::from(r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block">"#),
        selection: selection.map(|path| path.0.as_slice()),
        attr: highlight_attr(theme),
        path: Vec::new(),
        force: false,
        style: *style,
    };
    printer.write_expr(expr, Level::LOOSEST, false);
    printer.out.push_str("</math>");
    printer.out
}

/// The ` mathbackground="#rrggbbaa"` attribute for the theme's highlight, lower case.
fn highlight_attr(theme: &MathTheme) -> String {
    let [r, g, b, a] = theme.highlight;
    format!(" mathbackground=\"#{r:02x}{g:02x}{b:02x}{a:02x}\"")
}

/// The level at which `expr` binds on its own in MathML, beyond the shared [`base_level_of`]:
/// `25 · 10²` is a product, and `a mod b` binds like a product factor. A decimal with a
/// negative mantissa keeps the `Neg` level the shared rule gives it.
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

/// Whether a power base or factorial operand prints without parentheses: a name, a
/// non-negative integer, a non-negative point decimal, or a call that is not `mod` — the
/// transpose included, like the one-argument functions.
fn base_is_bare(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(_) => true,
        // A negative number prints with a leading minus, so as a base it is parenthesised.
        Expr::Int(_) => !is_negative_literal(expr),
        Expr::Decimal(d) => d.exp10 < 0 && !is_negative_literal(expr),
        Expr::Node(Head::Fn(_) | Head::Call(_) | Head::Opaque(_) | Head::Transpose, _) => {
            !is_mod(expr)
        }
        Expr::Node(_, _) | Expr::Rational(_) => false,
    }
}

/// The MathML printer: output text, the selection path, the path being printed and the
/// highlight attribute.
struct Printer<'a> {
    /// The output text accumulated up to the current node.
    out: String,
    /// The selected path, if any.
    selection: Option<&'a [usize]>,
    /// The ` mathbackground="…"` attribute inserted on a selected element.
    attr: String,
    /// The path of the node being printed.
    path: Vec<usize>,
    /// Set while printing the cells of a selected matrix row: the next element gets the
    /// attribute even though its own path is not the selection.
    force: bool,
    /// The number style every number of the printed expression is written in.
    style: NumberStyle,
}

impl Printer<'_> {
    /// Whether the node at the current path is the selected one.
    fn selected(&self) -> bool {
        self.selection == Some(self.path.as_slice())
    }

    /// Inserts the highlight attribute into the start tag that begins at `start`, right after
    /// the tag name.
    fn insert_attr(&mut self, start: usize) {
        let end = tag_name_end(&self.out, start);
        self.out.insert_str(end, &self.attr);
    }

    /// Appends `expr`, parenthesised when its level is below `min`.
    fn write_expr(&mut self, expr: &Expr, min: Level, in_exp: bool) {
        if level_of(expr) < min {
            self.write_wrapped(expr, in_exp);
        } else {
            self.write_node(expr, in_exp);
        }
    }

    /// Like [`Printer::write_expr`], but outside exponents a fraction is never parenthesised:
    /// `<mfrac>` delimits itself.
    fn write_loose(&mut self, expr: &Expr, min: Level, in_exp: bool) {
        if level_of(expr) < min && !(is_frac(expr) && !in_exp) {
            self.write_wrapped(expr, in_exp);
        } else {
            self.write_node(expr, in_exp);
        }
    }

    /// Appends `expr` inside the parentheses a parent adds: the `<mrow>` with the
    /// parentheses goes outside the child's own element.
    fn write_wrapped(&mut self, expr: &Expr, in_exp: bool) {
        self.out.push_str("<mrow><mo>(</mo>");
        self.write_node(expr, in_exp);
        self.out.push_str("<mo>)</mo></mrow>");
    }

    /// Appends the element of the node at the current path, carrying the highlight attribute
    /// when that path is selected.
    fn write_node(&mut self, expr: &Expr, in_exp: bool) {
        self.element(|p| p.write_bare(expr, in_exp));
    }

    /// Appends one element, whatever `write` appends: the highlight attribute goes on its
    /// start tag when the node at the current path is selected.
    fn element(&mut self, write: impl FnOnce(&mut Self)) {
        let force = std::mem::take(&mut self.force);
        let start = self.out.len();
        write(self);
        if force || self.selected() {
            self.insert_attr(start);
        }
    }

    /// Appends the child `child` at path `index`; outside exponents a fraction is never
    /// parenthesised (see [`Printer::write_loose`]).
    fn write_child(&mut self, index: usize, child: &Expr, min: Level, in_exp: bool) {
        self.path.push(index);
        self.write_loose(child, min, in_exp);
        self.path.pop();
    }

    /// Like [`Printer::write_child`], but a fraction keeps its parentheses inside exponents
    /// too.
    fn write_strict_child(&mut self, index: usize, child: &Expr, min: Level, in_exp: bool) {
        self.path.push(index);
        self.write_expr(child, min, in_exp);
        self.path.pop();
    }

    /// Appends a power base or factorial operand at path `index`.
    fn write_base(&mut self, index: usize, expr: &Expr, in_exp: bool) {
        self.path.push(index);
        if base_is_bare(expr) {
            self.write_node(expr, in_exp);
        } else {
            self.write_wrapped(expr, in_exp);
        }
        self.path.pop();
    }

    /// Appends a differentiation/integration variable or a sum index at path `index`: a name
    /// printed as a name, anything else at the loosest level.
    fn write_variable(&mut self, index: usize, expr: &Expr, in_exp: bool) {
        self.path.push(index);
        match expr {
            Expr::Sym(_) => self.write_node(expr, in_exp),
            _ => self.write_loose(expr, Level::LOOSEST, in_exp),
        }
        self.path.pop();
    }

    /// Appends the order `n` of a `Diff` at path `index`: printed twice for n ≠ 1,
    /// so a selection marks both copies.
    fn write_split(&mut self, index: usize, n: &Expr, in_exp: bool) {
        self.path.push(index);
        self.write_node(n, in_exp);
        self.path.pop();
    }

    /// Appends `expr` without the parentheses [`Printer::write_expr`] would add: the node's
    /// own element, nothing else. A negative numeric literal prints like the negation it
    /// stands for: the minus as a sign of its own, never inside a number token.
    fn write_bare(&mut self, expr: &Expr, in_exp: bool) {
        if let Some(abs) = abs_literal(expr) {
            self.out.push_str("<mrow><mo>−</mo>");
            self.write_bare(&abs, in_exp);
            self.out.push_str("</mrow>");
            return;
        }
        match expr {
            Expr::Int(n) => self.write_number(&written_integer(n, self.style.radix)),
            Expr::Decimal(d) => self.write_decimal(d),
            Expr::Sym(name) => self.write_name(name.as_str()),
            Expr::Rational(r) => {
                if in_exp {
                    // Inline inside an exponent.
                    self.out.push_str("<mrow>");
                    self.token("mn", &written_integer(r.numer(), self.style.radix));
                    self.out.push_str("<mo>/</mo>");
                    self.token("mn", &written_integer(r.denom(), self.style.radix));
                    self.out.push_str("</mrow>");
                } else {
                    self.out.push_str("<mrow><mfrac>");
                    self.token("mn", &written_integer(r.numer(), self.style.radix));
                    self.token("mn", &written_integer(r.denom(), self.style.radix));
                    self.out.push_str("</mfrac></mrow>");
                }
            }
            Expr::Node(head, children) => {
                let children: &[Expr] = children;
                match head {
                    Head::Add => self.write_sum(children, in_exp),
                    Head::Mul => self.write_product(children, in_exp),
                    Head::Div => match children {
                        [a, b] => {
                            self.out.push_str("<mrow>");
                            if in_exp {
                                // Inline `a/b`, left operand at product level, right tighter.
                                self.write_strict_child(0, a, Level::Product, in_exp);
                                self.out.push_str("<mo>/</mo>");
                                self.write_strict_child(1, b, Level::Power, in_exp);
                            } else {
                                self.out.push_str("<mfrac>");
                                self.write_child(0, a, Level::LOOSEST, in_exp);
                                self.write_child(1, b, Level::LOOSEST, in_exp);
                                self.out.push_str("</mfrac>");
                            }
                            self.out.push_str("</mrow>");
                        }
                        _ => self.write_list(children, in_exp),
                    },
                    Head::Neg => match children {
                        [u] => {
                            self.out.push_str("<mrow><mo>−</mo>");
                            self.write_after_minus(0, u, in_exp);
                            self.out.push_str("</mrow>");
                        }
                        _ => self.write_list(children, in_exp),
                    },
                    Head::Pow => match children {
                        [a, b] => {
                            self.out.push_str("<mrow><msup>");
                            self.write_base(0, a, in_exp);
                            // The exponent is never parenthesised.
                            self.write_strict_child(1, b, Level::LOOSEST, true);
                            self.out.push_str("</msup></mrow>");
                        }
                        _ => self.write_list(children, in_exp),
                    },
                    // The postfix transpose: the operand with a superscript sans-serif T.
                    Head::Transpose => match children {
                        [a] => {
                            self.out.push_str("<mrow><msup>");
                            self.write_base(0, a, in_exp);
                            self.out.push_str("<mi mathvariant=\"sans-serif\">T</mi>");
                            self.out.push_str("</msup></mrow>");
                        }
                        _ => self.write_list(children, in_exp),
                    },
                    Head::Factorial | Head::DoubleFactorial => match children {
                        [a] => {
                            self.out.push_str("<mrow>");
                            self.write_base(0, a, in_exp);
                            // `!!` is no dictionary operator, so its spacing is stated.
                            if *head == Head::DoubleFactorial {
                                self.out.push_str(r#"<mo lspace="0" rspace="0">!!</mo>"#);
                            } else {
                                self.token("mo", "!");
                            }
                            self.out.push_str("</mrow>");
                        }
                        _ => self.write_list(children, in_exp),
                    },
                    Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge => {
                        match relation_op(head) {
                            Some(op) => match children {
                                [l, r] => {
                                    self.out.push_str("<mrow>");
                                    self.write_child(0, l, Level::Sum, in_exp);
                                    self.token("mo", op);
                                    self.write_child(1, r, Level::Sum, in_exp);
                                    self.out.push_str("</mrow>");
                                }
                                _ => self.write_list(children, in_exp),
                            },
                            None => self.write_list(children, in_exp),
                        }
                    }
                    Head::Chain(kind) => match children {
                        [lo, mid, hi] => {
                            self.out.push_str("<mrow>");
                            self.write_child(0, lo, Level::Sum, in_exp);
                            self.token("mo", lt_op(kind.lower_closed()));
                            self.write_child(1, mid, Level::Sum, in_exp);
                            self.token("mo", lt_op(kind.upper_closed()));
                            self.write_child(2, hi, Level::Sum, in_exp);
                            self.out.push_str("</mrow>");
                        }
                        _ => self.write_list(children, in_exp),
                    },
                    // `∧` joins its children at relation level, `∨` at `and` level, so an `or`
                    // inside an `and` gets parentheses. The words never appear in MathML.
                    Head::And => self.write_condition(children, "∧", Level::Relation, in_exp),
                    Head::Or => self.write_condition(children, "∨", Level::And, in_exp),
                    Head::Declare => self.write_declare(children, in_exp),
                    Head::Define => match children {
                        [lhs, rhs] => {
                            self.out.push_str("<mrow>");
                            self.write_child(0, lhs, Level::Sum, in_exp);
                            self.out.push_str("<mo>≔</mo>");
                            self.write_child(1, rhs, Level::LOOSEST, in_exp);
                            self.out.push_str("</mrow>");
                        }
                        _ => self.write_list(children, in_exp),
                    },
                    Head::Fn(name) if is_piecewise_function(name.as_str()) => {
                        self.write_piecewise(children, in_exp)
                    }
                    Head::Fn(name) => self.write_fn(name.as_str(), children, in_exp),
                    Head::Call(name) => {
                        self.out.push_str("<mrow>");
                        self.write_name(name.as_str());
                        self.write_apply(children, Level::Sum, in_exp);
                        self.out.push_str("</mrow>");
                    }
                    Head::Opaque(name) => {
                        self.out.push_str("<mrow>");
                        self.token("mi", name);
                        self.write_apply(children, Level::Sum, in_exp);
                        self.out.push_str("</mrow>");
                    }
                    Head::Vector => {
                        self.out.push_str("<mrow><mo>[</mo>");
                        // A list may hold conditions, so its items print at the loosest level,
                        // without parentheses.
                        self.write_items(children, ",", Level::LOOSEST, in_exp);
                        self.out.push_str("<mo>]</mo></mrow>");
                    }
                    Head::Matrix => self.write_matrix(children, in_exp),
                    Head::Diff => self.write_diff(children, in_exp),
                    Head::Integral => self.write_integral(children, in_exp),
                    Head::Limit => self.write_limit(children, in_exp),
                    Head::Sum => self.write_big_op("∑", children, in_exp),
                    Head::Product => self.write_big_op("∏", children, in_exp),
                    Head::Taylor => {
                        self.out.push_str("<mrow><mi>taylor</mi>");
                        self.write_apply(children, Level::Sum, in_exp);
                        self.out.push_str("</mrow>");
                    }
                }
            }
        }
    }

    /// Appends a declaration: the
    /// name through the child-0 path, so a selection on it still works, then
    /// `<mo>:∈</mo>`, `<mi mathvariant="normal">ℝ</mi>` (`ℤ`, `ℂ`) for the domain,
    /// and for one of the four intervals a space (`<mspace width="0.333em"/>`), the brackets as `<mo>`, `<mn>0</mn>`, `<mo>,</mo>`
    /// and `<mi>∞</mi>` — with a prefix `<mo>−</mo>` before the `∞` when the interval is negative —
    /// or, for a range, the space, each end's bracket as `<mo>`, its bound printed as an
    /// ordinary expression and `<mo>,</mo>` between the two ends.
    /// `all` shows no interval.
    fn write_declare(&mut self, children: &[Expr], in_exp: bool) {
        match declaration_parts(children) {
            Some((name, domain, interval)) => {
                let Some(printed) = interval_print(children, interval) else {
                    self.write_list(children, in_exp);
                    return;
                };
                self.out.push_str("<mrow>");
                self.write_child(0, name, Level::Sum, in_exp);
                self.token("mo", ":∈");
                self.out.push_str("<mi mathvariant=\"normal\">");
                self.escape(domain_letter(domain));
                self.out.push_str("</mi>");
                match printed {
                    IntervalPrint::Shape(shape) => {
                        // A space before the interval, as the canonical text shows it (`Real (0, ∞)`) and as
                        // LaTeX (`\ `).
                        self.out.push_str("<mspace width=\"0.333em\"/>");
                        self.out.push_str("<mo>");
                        self.out.push(shape.open);
                        self.out.push_str("</mo>");
                        if shape.negative {
                            self.out.push_str(
                                "<mo form=\"prefix\">−</mo><mi>∞</mi><mo>,</mo><mn>0</mn>",
                            );
                        } else {
                            self.out.push_str("<mn>0</mn><mo>,</mo><mi>∞</mi>");
                        }
                        self.out.push_str("<mo>");
                        self.out.push(shape.close);
                        self.out.push_str("</mo>");
                    }
                    IntervalPrint::Range((open, lower), (close, upper)) => {
                        // The same space before the interval as the four words get.
                        self.out.push_str("<mspace width=\"0.333em\"/>");
                        self.out.push_str("<mo>");
                        self.out.push(open);
                        self.out.push_str("</mo>");
                        self.write_range_bound(3, lower, in_exp);
                        self.out.push_str("<mo>,</mo>");
                        self.write_range_bound(4, upper, in_exp);
                        self.out.push_str("<mo>");
                        self.out.push(close);
                        self.out.push_str("</mo>");
                    }
                    IntervalPrint::All => {}
                }
                self.out.push_str("</mrow>");
            }
            None => self.write_list(children, in_exp),
        }
    }

    /// Appends one bound of a range declaration at path `index` (the end node's child 0):
    /// a negation prints its minus without the wrapping `<mrow>` a standalone negation
    /// gets, so the two ends read as one row (`-∞, 5]`), and states the prefix form, which
    /// its place in that row does not imply.
    fn write_range_bound(&mut self, index: usize, bound: &Expr, in_exp: bool) {
        self.path.push(index);
        self.path.push(0);
        if let Expr::Node(Head::Neg, children) = bound
            && let [u] = children.as_slice()
        {
            self.out.push_str("<mo form=\"prefix\">−</mo>");
            self.path.push(0);
            self.write_loose(u, Level::Product, in_exp);
            self.path.pop();
        } else {
            self.write_loose(bound, Level::LOOSEST, in_exp);
        }
        self.path.pop();
        self.path.pop();
    }

    /// Appends the operand `u` of a `Neg` at path `index`, where the minus sign has just been
    /// printed: parenthesised when its printed text starts with a minus, so the two signs
    /// never end up in a row. MathML fractions delimit themselves, so a quotient never
    /// counts as leading with a minus.
    fn write_after_minus(&mut self, index: usize, u: &Expr, in_exp: bool) {
        self.path.push(index);
        if leading_minus(u, true) {
            self.write_wrapped(u, in_exp);
        } else {
            self.write_loose(u, Level::Product, in_exp);
        }
        self.path.pop();
    }

    /// Appends an `Add`: terms at product level joined by `<mo>+</mo>`, each later term as
    /// [`sum_term`] decides — a subtraction term is its own element,
    /// `<mrow><mo form="infix">−</mo>u</mrow>`, and a term that prints with a leading
    /// minus is wrapped whole after `<mo>+</mo>` — so no sign ever follows a sign.
    fn write_sum(&mut self, terms: &[Expr], in_exp: bool) {
        self.out.push_str("<mrow>");
        for (i, term) in terms.iter().enumerate() {
            if i > 0 {
                match sum_term(term, true) {
                    SumTerm::Sub(u) => {
                        self.path.push(i);
                        self.element(|p| {
                            p.out.push_str("<mrow><mo form=\"infix\">−</mo>");
                            p.write_after_minus(0, &u, in_exp);
                            p.out.push_str("</mrow>");
                        });
                        self.path.pop();
                        continue;
                    }
                    SumTerm::Wrapped(wrapped) => {
                        self.out.push_str("<mo>+</mo>");
                        self.path.push(i);
                        self.write_wrapped(wrapped, in_exp);
                        self.path.pop();
                        continue;
                    }
                    SumTerm::Plain => self.out.push_str("<mo>+</mo>"),
                }
            }
            self.write_child(i, term, Level::Product, in_exp);
        }
        self.out.push_str("</mrow>");
    }

    /// Appends a `Mul`: the first factor at product level, the rest at power level,
    /// separated by invisible times — or by `<mo>·</mo>` when [`product_needs_dot`] says the
    /// separator is a visible one. A trailing `deg` (with at least one other factor) prints
    /// as `<mo>°</mo>` directly after the other factors, with no separator.
    /// Levels as in [`factor_level`].
    fn write_product(&mut self, factors: &[Expr], in_exp: bool) {
        self.out.push_str("<mrow>");
        let mut prev_numeric = false;
        for (i, factor) in factors.iter().enumerate() {
            let degree_sign = is_trailing_deg(factors, i);
            let min = factor_level(i, factor);
            let start = self.out.len();
            if degree_sign {
                self.path.push(i);
                self.element(|p| p.token("mo", "°"));
                self.path.pop();
            } else if in_exp && is_frac(factor) {
                // An inline `a/b` factor is bracketed, so `(a/b) c` cannot read as a/(b c).
                self.path.push(i);
                self.write_wrapped(factor, in_exp);
                self.path.pop();
            } else {
                self.write_child(i, factor, min, in_exp);
            }
            let numeric = self.starts_with_number_at(start);
            if i > 0 && !degree_sign {
                let cdot =
                    product_needs_dot(&factors[i - 1], factor, numeric, prev_numeric, in_exp);
                self.out.insert_str(
                    start,
                    if cdot {
                        "<mo>·</mo>"
                    } else {
                        "<mo>&#x2062;</mo>"
                    },
                );
            }
            prev_numeric = numeric;
        }
        self.out.push_str("</mrow>");
    }

    /// Whether the element printed at `start` begins with a number token `<mn>`, looking
    /// through the wrapping `<mrow>`/`<msup>` of a bare scientific decimal or power.
    fn starts_with_number_at(&self, start: usize) -> bool {
        let bytes = self.out.as_bytes();
        let mut pos = start;
        loop {
            if bytes.get(pos) != Some(&b'<') {
                return false;
            }
            let end = tag_name_end(&self.out, pos);
            match &self.out[pos + 1..end] {
                "mrow" | "msup" => {
                    pos = end;
                    while pos < bytes.len() && bytes[pos] != b'>' {
                        pos += 1;
                    }
                    pos += 1;
                }
                "mn" => return true,
                _ => return false,
            }
        }
    }

    /// Appends a decimal in the base of the style: in base 10 `<mn>1.50</mn>` for a negative
    /// `exp10`, otherwise
    /// `<mrow><mn>25</mn><mo>·</mo><msup><mn>10</mn><mn>2</mn></msup></mrow>`; in another base
    /// the value written positionally as one number token (see [`decimal_in_base`]).
    fn write_decimal(&mut self, d: &Decimal) {
        if self.style.radix == RADIX_TEN {
            if d.exp10 >= 0 {
                self.out.push_str("<mrow>");
                self.token("mn", &d.mantissa.to_string());
                self.out.push_str("<mo>·</mo><msup>");
                self.token("mn", "10");
                self.token("mn", &d.exp10.to_string());
                self.out.push_str("</msup></mrow>");
            } else {
                let mut text = String::new();
                write_decimal_point(&mut text, &d.mantissa, d.exp10);
                self.token("mn", &text);
            }
        } else {
            self.write_number(&decimal_in_base(d, self.style.radix, self.style.digits));
        }
    }

    /// Appends a number written in another base as `<mrow><mn>text</mn></mrow>`: the row keeps
    /// the selection highlight on the number as a whole, outside its token. In base 10 the
    /// number is the bare `<mn>` token (see [`Printer::write_decimal`]).
    fn write_number(&mut self, text: &str) {
        if self.style.radix == RADIX_TEN {
            self.token("mn", text);
        } else {
            self.out.push_str("<mrow>");
            self.token("mn", text);
            self.out.push_str("</mrow>");
        }
    }

    /// Appends a name: each `_` opens an `<msub>` whose script is the next part printed by
    /// the same rule, digits as `<mn>`, closed after the last part — in a loop, so a name with
    /// very many subscripts does not recurse once per `_`.
    fn write_name(&mut self, name: &str) {
        let mut parts = name.split('_').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_some() {
                self.out.push_str("<msub>");
            }
            self.write_name_part(part);
        }
        for _ in 0..name.matches('_').count() {
            self.out.push_str("</msub>");
        }
    }

    /// Appends one `_`-free part of a name: digits as `<mn>`, one letter or a Greek name
    /// as `<mi>`, `inf` as ∞, `zoo` as ±∞ in a row, `nan` as `?`, anything else escaped
    /// in `<mi>`.
    fn write_name_part(&mut self, part: &str) {
        if !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()) {
            self.token("mn", part);
        } else if part.chars().count() == 1 {
            self.token("mi", part);
        } else if part == "inf" {
            self.out.push_str("<mi>∞</mi>");
        } else if part == "zoo" {
            self.out.push_str("<mrow><mo>±</mo><mi>∞</mi></mrow>");
        } else if part == "nan" {
            self.out.push_str("<mi>?</mi>");
        } else if let Some(letter) = constant_letter(part) {
            self.token("mi", letter.encode_utf8(&mut [0; 4]));
        } else if let Some(letter) = greek_letter(part) {
            self.out.push_str("<mi>");
            self.out.push(letter);
            self.out.push_str("</mi>");
        } else {
            self.token("mi", part);
        }
    }

    /// Appends `<tag>text</tag>` with `text` XML-escaped.
    fn token(&mut self, tag: &str, text: &str) {
        self.out.push('<');
        self.out.push_str(tag);
        self.out.push('>');
        self.escape(text);
        self.out.push_str("</");
        self.out.push_str(tag);
        self.out.push('>');
    }

    /// Appends `text` XML-escaped: `&`, `<` and `>`.
    fn escape(&mut self, text: &str) {
        for c in text.chars() {
            match c {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                _ => self.out.push(c),
            }
        }
    }

    /// Appends a letter with a subscript and one parenthesised argument — the shape the
    /// two-argument `BesselJ` and a `LambertW` branch print as, kept in one place so the two
    /// arms cannot drift apart. `sub` and `arg` carry their positions in the call's arguments,
    /// which [`Printer::write_child`] pushes onto the path.
    fn write_indexed(
        &mut self,
        letter: &str,
        sub: (usize, &Expr),
        arg: (usize, &Expr),
        in_exp: bool,
    ) {
        self.out.push_str("<mrow><msub>");
        self.token("mi", letter);
        self.write_child(sub.0, sub.1, Level::LOOSEST, in_exp);
        self.out
            .push_str("</msub><mo>&#x2061;</mo><mrow><mo>(</mo>");
        self.write_child(arg.0, arg.1, Level::Sum, in_exp);
        self.out.push_str("<mo>)</mo></mrow></mrow>");
    }

    /// Appends a built-in function application: a special form, or
    /// `<mi>name</mi><mo>&#x2061;</mo><mrow><mo>(</mo>args<mo>)</mo></mrow>`.
    fn write_fn(&mut self, name: &str, args: &[Expr], in_exp: bool) {
        match (name, args) {
            ("sqrt", [a]) => {
                self.out.push_str("<mrow><msqrt>");
                self.write_child(0, a, Level::LOOSEST, in_exp);
                self.out.push_str("</msqrt></mrow>");
            }
            ("abs", [a]) => {
                self.out.push_str("<mrow><mo>|</mo>");
                self.write_child(0, a, Level::LOOSEST, in_exp);
                self.out.push_str("<mo>|</mo></mrow>");
            }
            ("floor", [a]) => {
                self.out.push_str("<mrow><mo>⌊</mo>");
                self.write_child(0, a, Level::LOOSEST, in_exp);
                self.out.push_str("<mo>⌋</mo></mrow>");
            }
            ("ceil", [a]) => {
                self.out.push_str("<mrow><mo>⌈</mo>");
                self.write_child(0, a, Level::LOOSEST, in_exp);
                self.out.push_str("<mo>⌉</mo></mrow>");
            }
            ("log", [x, b]) => {
                self.out.push_str("<mrow><msub><mi>log</mi>");
                self.write_child(1, b, Level::LOOSEST, in_exp);
                self.out
                    .push_str("</msub><mo>&#x2061;</mo><mrow><mo>(</mo>");
                self.write_child(0, x, Level::Sum, in_exp);
                self.out.push_str("<mo>)</mo></mrow></mrow>");
            }
            ("comb", [n, k]) => {
                self.out
                    .push_str("<mrow><mo>(</mo><mfrac linethickness=\"0\">");
                self.write_child(0, n, Level::LOOSEST, in_exp);
                self.write_child(1, k, Level::LOOSEST, in_exp);
                self.out.push_str("</mfrac><mo>)</mo></mrow>");
            }
            ("BesselJ", [n, z]) => self.write_indexed("J", (0, n), (1, z), in_exp),
            ("LambertW", [z, k]) => self.write_indexed("W", (1, k), (0, z), in_exp),
            ("gamma", [a]) => {
                self.out
                    .push_str("<mrow><mi>Γ</mi><mo>&#x2061;</mo><mrow><mo>(</mo>");
                self.write_child(0, a, Level::Sum, in_exp);
                self.out.push_str("<mo>)</mo></mrow></mrow>");
            }
            ("mod", [a, b]) => {
                self.out.push_str("<mrow>");
                self.write_child(0, a, Level::Power, in_exp);
                self.out.push_str("<mo>mod</mo>");
                self.write_child(1, b, Level::Power, in_exp);
                self.out.push_str("</mrow>");
            }
            ("conj", [a]) => {
                self.out.push_str("<mrow><mover>");
                self.write_child(0, a, Level::LOOSEST, in_exp);
                self.out.push_str("<mo>‾</mo></mover></mrow>");
            }
            _ => {
                let display = match name {
                    "asin" => "arcsin",
                    "acos" => "arccos",
                    "atan" => "arctan",
                    "re" => "Re",
                    "im" => "Im",
                    "phase" => "arg",
                    other => other,
                };
                self.out.push_str("<mrow>");
                self.token("mi", display);
                // The equation of `solve` (child 0) prints at the loosest level, so it is not
                // parenthesised; every other function's arguments print at sum level.
                let first = if is_solve_function(name) {
                    Level::LOOSEST
                } else {
                    Level::Sum
                };
                self.write_apply(args, first, in_exp);
                self.out.push_str("</mrow>");
            }
        }
    }

    /// Appends `<mo>&#x2061;</mo><mrow><mo>(</mo>args<mo>)</mo></mrow>`: function
    /// application. The first argument prints at level `first` — the loosest level for
    /// `solve`, whose equation is not parenthesised — the rest at sum level.
    fn write_apply(&mut self, args: &[Expr], first: Level, in_exp: bool) {
        self.out.push_str("<mo>&#x2061;</mo><mrow><mo>(</mo>");
        for (i, arg) in args.iter().enumerate() {
            if i > 0 {
                self.out.push_str("<mo>,</mo>");
            }
            let min = if i == 0 { first } else { Level::Sum };
            self.write_child(i, arg, min, in_exp);
        }
        self.out.push_str("<mo>)</mo></mrow>");
    }

    /// Appends `items` at level `min`, separated by `<mo>sep</mo>`.
    fn write_items(&mut self, items: &[Expr], sep: &str, min: Level, in_exp: bool) {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.token("mo", sep);
            }
            self.write_child(i, item, min, in_exp);
        }
    }

    /// Appends an `And`/`Or` node in one `<mrow>`: the children joined by `<mo>op</mo>`,
    /// each written at level `min`.
    fn write_condition(&mut self, children: &[Expr], op: &str, min: Level, in_exp: bool) {
        self.out.push_str("<mrow>");
        self.write_items(children, op, min, in_exp);
        self.out.push_str("</mrow>");
    }

    /// Fallback for a node whose arity is not the normal one (never reached for normal-form
    /// trees): the children at atom level in parentheses.
    fn write_list(&mut self, children: &[Expr], in_exp: bool) {
        self.out.push_str("<mrow><mo>(</mo>");
        for (i, child) in children.iter().enumerate() {
            if i > 0 {
                self.out.push_str("<mo>,</mo>");
            }
            self.write_child(i, child, Level::Atom, in_exp);
        }
        self.out.push_str("<mo>)</mo></mrow>");
    }

    /// Appends `piecewise(v1, c1, …)` as a braced left-aligned table:
    /// `<mrow><mo>{</mo><mtable columnalign="left">` then one `<mtr>` per case (see
    /// [`piecewise_cases`]) — the value in the first `<mtd>`, the condition in the second after
    /// `<mrow><mtext>if</mtext><mspace/>` — the space is an element because renderers trim an
    /// `<mtext>`'s trailing space — and `<mtext>otherwise</mtext>` for a final `else` value,
    /// then `</mtable></mrow>`. The value and condition print at their child indices, so a
    /// selection still highlights; the condition prints at the loosest level, without parentheses.
    fn write_piecewise(&mut self, children: &[Expr], in_exp: bool) {
        self.out
            .push_str("<mrow><mo>{</mo><mtable columnalign=\"left\">");
        for (i, value, condition) in piecewise_cases(children) {
            self.out.push_str("<mtr><mtd>");
            self.write_child(i, value, Level::Sum, in_exp);
            self.out.push_str("</mtd><mtd>");
            match condition {
                Some(condition) => {
                    self.out
                        .push_str("<mrow><mtext>if</mtext><mspace width=\"0.333em\"/>");
                    self.write_child(i + 1, condition, Level::LOOSEST, in_exp);
                    self.out.push_str("</mrow>");
                }
                None => self.out.push_str("<mtext>otherwise</mtext>"),
            }
            self.out.push_str("</mtd></mtr>");
        }
        self.out.push_str("</mtable></mrow>");
    }

    /// Appends a matrix: `<mrow><mo>(</mo><mtable>…</mtable><mo>)</mo></mrow>`. A row has
    /// no element of its own, so selecting it marks each cell's element.
    fn write_matrix(&mut self, rows: &[Expr], in_exp: bool) {
        self.out.push_str("<mrow><mo>(</mo><mtable>");
        for (i, row) in rows.iter().enumerate() {
            self.path.push(i);
            let row_selected = self.selected();
            self.out.push_str("<mtr>");
            match row {
                Expr::Node(Head::Vector, cells) => {
                    for (j, cell) in cells.iter().enumerate() {
                        self.path.push(j);
                        self.out.push_str("<mtd>");
                        self.force = row_selected;
                        self.write_loose(cell, Level::Sum, in_exp);
                        self.force = false;
                        self.out.push_str("</mtd>");
                        self.path.pop();
                    }
                }
                _ => {
                    self.out.push_str("<mtd>");
                    self.write_loose(row, Level::Sum, in_exp);
                    self.out.push_str("</mtd>");
                }
            }
            self.out.push_str("</mtr>");
            self.path.pop();
        }
        self.out.push_str("</mtable><mo>)</mo></mrow>");
    }

    /// Appends `diff(f, x, n)`: `<mfrac><mi>d</mi><mrow><mi>d</mi>x</mrow></mfrac>f`, or
    /// `msup(d, n)` over `d msup(x, n)` for order n ≠ 1.
    fn write_diff(&mut self, children: &[Expr], in_exp: bool) {
        match children {
            [f, x, n] => {
                self.out.push_str("<mrow><mfrac>");
                if is_int_one(n) {
                    self.out.push_str("<mi>d</mi><mrow><mi>d</mi>");
                    self.write_variable(1, x, in_exp);
                    self.out.push_str("</mrow>");
                } else {
                    self.out.push_str("<msup><mi>d</mi>");
                    self.write_split(2, n, in_exp);
                    self.out.push_str("</msup><mrow><mi>d</mi><msup>");
                    self.write_variable(1, x, in_exp);
                    self.write_split(2, n, in_exp);
                    self.out.push_str("</msup></mrow>");
                }
                self.out.push_str("</mfrac>");
                self.write_child(0, f, Level::Product, in_exp);
                self.out.push_str("</mrow>");
            }
            _ => self.write_list(children, in_exp),
        }
    }

    /// Appends `int(f, x)` or `int(f, x, a, b)`.
    fn write_integral(&mut self, children: &[Expr], in_exp: bool) {
        match children {
            [f, x] => {
                self.out.push_str("<mrow><mo>∫</mo>");
                self.write_child(0, f, Level::Product, in_exp);
                self.out.push_str("<mspace width=\"0.1667em\"/><mi>d</mi>");
                self.write_variable(1, x, in_exp);
                self.out.push_str("</mrow>");
            }
            [f, x, a, b] => {
                self.out.push_str("<mrow><msubsup><mo>∫</mo>");
                self.write_child(2, a, Level::LOOSEST, in_exp);
                self.write_child(3, b, Level::LOOSEST, in_exp);
                self.out.push_str("</msubsup>");
                self.write_child(0, f, Level::Product, in_exp);
                self.out.push_str("<mspace width=\"0.1667em\"/><mi>d</mi>");
                self.write_variable(1, x, in_exp);
                self.out.push_str("</mrow>");
            }
            _ => self.write_list(children, in_exp),
        }
    }

    /// Appends `lim(f, x, p)` or `lim(f, x, p, dir)`; one-sided, `p` becomes
    /// `msup(p, <mrow><mo>−</mo></mrow>)` (left) or `+` (right).
    fn write_limit(&mut self, children: &[Expr], in_exp: bool) {
        match children {
            [f, x, p] | [f, x, p, _] => {
                self.out.push_str("<mrow><munder><mo>lim</mo><mrow>");
                self.write_variable(1, x, in_exp);
                self.out.push_str("<mo>→</mo>");
                match children.get(3) {
                    Some(dir @ Expr::Sym(name)) if matches!(name.as_str(), "left" | "right") => {
                        self.out.push_str("<msup>");
                        self.write_child(2, p, Level::LOOSEST, in_exp);
                        self.write_direction(3, dir);
                        self.out.push_str("</msup>");
                    }
                    _ => {
                        self.write_child(2, p, Level::LOOSEST, in_exp);
                    }
                }
                self.out.push_str("</mrow></munder>");
                self.write_child(0, f, Level::Product, in_exp);
                self.out.push_str("</mrow>");
            }
            _ => self.write_list(children, in_exp),
        }
    }

    /// Appends the direction child of a one-sided limit at path `index`: its element is
    /// `<mrow><mo>−</mo></mrow>` (left) or `<mrow><mo>+</mo></mrow>` (right).
    fn write_direction(&mut self, index: usize, dir: &Expr) {
        self.path.push(index);
        self.element(|p| match dir {
            Expr::Sym(name) if name.as_str() == "left" => {
                p.out.push_str("<mrow><mo>−</mo></mrow>");
            }
            _ => {
                p.out.push_str("<mrow><mo>+</mo></mrow>");
            }
        });
        self.path.pop();
    }

    /// Appends `sum(f, k, a, b)` / `prod(f, k, a, b)` with the operator `op`:
    /// `<munderover><mo>op</mo><mrow>k<mo>=</mo>a</mrow>b</munderover>f`.
    fn write_big_op(&mut self, op: &str, children: &[Expr], in_exp: bool) {
        match children {
            [f, k, a, b] => {
                self.out.push_str("<mrow><munderover><mo>");
                self.out.push_str(op);
                self.out.push_str("</mo><mrow>");
                self.write_variable(1, k, in_exp);
                self.out.push_str("<mo>=</mo>");
                self.write_child(2, a, Level::LOOSEST, in_exp);
                self.out.push_str("</mrow>");
                self.write_child(3, b, Level::LOOSEST, in_exp);
                self.out.push_str("</munderover>");
                self.write_child(0, f, Level::Product, in_exp);
                self.out.push_str("</mrow>");
            }
            _ => self.write_list(children, in_exp),
        }
    }
}

/// The end of the tag name of the start tag whose `<` is at `lt`: the index of the first
/// `>`, space or `/` after it, or the end of `text`.
fn tag_name_end(text: &str, lt: usize) -> usize {
    let bytes = text.as_bytes();
    let mut i = lt + 1;
    while i < bytes.len() && !matches!(bytes[i], b'>' | b' ' | b'/') {
        i += 1;
    }
    i
}

/// The operator text of a relation head; escaped when written, so `<` becomes `&lt;`.
fn relation_op(head: &Head) -> Option<&'static str> {
    match head {
        Head::Eq => Some("="),
        Head::Ne => Some("≠"),
        Head::Lt => Some(lt_op(false)),
        Head::Le => Some(lt_op(true)),
        Head::Gt => Some(">"),
        Head::Ge => Some("≥"),
        _ => None,
    }
}

/// The operator text of `<` or `≤`; escaped when written, so `<` becomes `&lt;`.
fn lt_op(closed: bool) -> &'static str {
    if closed { "≤" } else { "<" }
}

/// The Unicode letter of a lowercase Greek name: `alpha` → α, `omicron` → ο, `pi` → π.
fn greek_letter(part: &str) -> Option<char> {
    GREEK_LETTERS
        .iter()
        .find(|(_, name)| *name == part)
        .map(|(letter, _)| *letter)
}
