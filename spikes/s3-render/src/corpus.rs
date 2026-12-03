//! The S3 formula corpus (rendering.md §7).
//!
//! Each formula has the input in our syntax (word mode, explicit `*`), from which its LaTeX comes
//! through `acas_expr::print_latex`, and hand-written Presentation MathML in the shape the planned
//! P1.11 printer would produce (rendering.md §3): every compound AST node in its own `<mrow>`,
//! leaves as single token elements. Some formulas also have "minimal" MathML (no extra `<mrow>`s)
//! for the spacing check.
//!
//! Choices made here that rendering.md §3 does not fix (findings for the report):
//! - a negative term of a sum prints as `<mo>−</mo>` plus the operand, without its own `<mrow>`
//!   (wrapping it would make the `−` a prefix operator with prefix spacing);
//! - integrals use `<msubsup>` (limits beside the sign, as LaTeX's `\int_a^b`), not `<munderover>`;
//! - exponents print a quotient inline with `/` (rendering.md §3, T3).

use acas_expr::parser::{InputMode, ParseContext, parse};

/// One corpus formula.
#[derive(Clone, Copy, Debug)]
pub struct Formula {
    pub name: &'static str,
    /// Our input syntax, parsed in word mode.
    pub input: &'static str,
    /// MathML body (inside `<math>`), every node wrapped.
    pub mathml: &'static str,
    /// The same formula with no extra `<mrow>`s, where present.
    pub minimal: Option<&'static str>,
}

impl Formula {
    /// Full MathML document of the wrapped form.
    pub fn mathml_doc(&self) -> String {
        doc(self.mathml)
    }

    /// LaTeX from our parser and LaTeX printer.
    pub fn latex(&self) -> Result<String, String> {
        let ctx = ParseContext {
            input_mode: InputMode::Word,
            ..ParseContext::default()
        };
        parse(self.input, &ctx)
            .map(|expr| acas_expr::print_latex(&expr))
            .map_err(|e| format!("{}: {e:?}", self.name))
    }
}

/// Wraps a MathML body in a display-mode `<math>` root.
pub fn doc(body: &str) -> String {
    format!(r#"<math display="block">{body}</math>"#)
}

/// The highlight color of rendering.md §3.
pub const HIGHLIGHT: &str = "#3a5f9f55";

/// Elements that can carry the selection: every element except operators, table rows and cells,
/// and spaces (they never stand for an AST node of their own).
fn is_selectable(tag: &str) -> bool {
    !matches!(tag, "mo" | "mtr" | "mtd" | "mspace")
}

/// Byte offsets just after the tag name of each selectable start tag in `body`.
fn selectable_offsets(body: &str) -> Vec<usize> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    for (i, _) in body.match_indices('<') {
        let start = i + 1;
        if !bytes.get(start).is_some_and(u8::is_ascii_alphabetic) {
            continue;
        }
        let end = body[start..]
            .find(|c: char| !c.is_ascii_alphanumeric())
            .map_or(body.len(), |n| start + n);
        if is_selectable(&body[start..end]) {
            out.push(end);
        }
    }
    out
}

/// How many elements of `body` can be selected.
pub fn selectable_count(body: &str) -> usize {
    selectable_offsets(body).len()
}

/// `body` with the `k`-th selectable element highlighted by `mathbackground` (rendering.md §3).
pub fn with_highlight(body: &str, k: usize) -> Option<String> {
    let at = *selectable_offsets(body).get(k)?;
    Some(format!(
        r#"{} mathbackground="{HIGHLIGHT}"{}"#,
        &body[..at],
        &body[at..]
    ))
}

const fn f(name: &'static str, input: &'static str, mathml: &'static str) -> Formula {
    Formula {
        name,
        input,
        mathml,
        minimal: None,
    }
}

const fn fm(
    name: &'static str,
    input: &'static str,
    mathml: &'static str,
    minimal: &'static str,
) -> Formula {
    Formula {
        name,
        input,
        mathml,
        minimal: Some(minimal),
    }
}

/// The corpus.
pub const CORPUS: &[Formula] = &[
    fm(
        "fraction",
        "1/2",
        r#"<mrow><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow>"#,
        r#"<mfrac><mn>1</mn><mn>2</mn></mfrac>"#,
    ),
    f(
        "rational function",
        "(x + 1)/(x - 1)",
        r#"<mrow><mfrac><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mrow><mi>x</mi><mo>−</mo><mn>1</mn></mrow></mfrac></mrow>"#,
    ),
    fm(
        "nested fraction",
        "1/(1 + 1/x)",
        r#"<mrow><mfrac><mn>1</mn><mrow><mn>1</mn><mo>+</mo><mrow><mfrac><mn>1</mn><mi>x</mi></mfrac></mrow></mrow></mfrac></mrow>"#,
        r#"<mfrac><mn>1</mn><mrow><mn>1</mn><mo>+</mo><mfrac><mn>1</mn><mi>x</mi></mfrac></mrow></mfrac>"#,
    ),
    f(
        "square root",
        "sqrt(x^2 + 1)",
        r#"<mrow><msqrt><mrow><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mo>+</mo><mn>1</mn></mrow></msqrt></mrow>"#,
    ),
    fm(
        "nested radicals",
        "sqrt(2 + sqrt(2 + sqrt(2)))",
        r#"<mrow><msqrt><mrow><mn>2</mn><mo>+</mo><mrow><msqrt><mrow><mn>2</mn><mo>+</mo><mrow><msqrt><mn>2</mn></msqrt></mrow></mrow></msqrt></mrow></mrow></msqrt></mrow>"#,
        r#"<msqrt><mn>2</mn><mo>+</mo><msqrt><mn>2</mn><mo>+</mo><msqrt><mn>2</mn></msqrt></msqrt></msqrt>"#,
    ),
    f(
        "fractional power",
        "x^(1/3)",
        r#"<mrow><msup><mi>x</mi><mrow><mn>1</mn><mo>/</mo><mn>3</mn></mrow></msup></mrow>"#,
    ),
    fm(
        "quadratic formula",
        "x = (-b + sqrt(b^2 - 4*a*c))/(2*a)",
        r#"<mrow><mi>x</mi><mo>=</mo><mrow><mfrac><mrow><mrow><mo>−</mo><mi>b</mi></mrow><mo>+</mo><mrow><msqrt><mrow><mrow><msup><mi>b</mi><mn>2</mn></msup></mrow><mo>−</mo><mrow><mn>4</mn><mo>&#x2062;</mo><mi>a</mi><mo>&#x2062;</mo><mi>c</mi></mrow></mrow></msqrt></mrow></mrow><mrow><mn>2</mn><mo>&#x2062;</mo><mi>a</mi></mrow></mfrac></mrow></mrow>"#,
        r#"<mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>+</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mo>&#x2062;</mo><mi>a</mi><mo>&#x2062;</mo><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mo>&#x2062;</mo><mi>a</mi></mrow></mfrac>"#,
    ),
    f(
        "subscripts and powers",
        "x_1^2 + x_2^2",
        r#"<mrow><mrow><msup><msub><mi>x</mi><mn>1</mn></msub><mn>2</mn></msup></mrow><mo>+</mo><mrow><msup><msub><mi>x</mi><mn>2</mn></msub><mn>2</mn></msup></mrow></mrow>"#,
    ),
    f(
        "gaussian",
        "e^(-x^2/2)",
        r#"<mrow><msup><mi>e</mi><mrow><mo>−</mo><mrow><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mo>/</mo><mn>2</mn></mrow></mrow></msup></mrow>"#,
    ),
    f(
        "power tower",
        "x^(x^(x^2))",
        r#"<mrow><msup><mi>x</mi><mrow><msup><mi>x</mi><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow></msup></mrow></msup></mrow>"#,
    ),
    fm(
        "basel sum",
        "sum(1/k^2, k, 1, inf) = pi^2/6",
        r#"<mrow><mrow><munderover><mo>∑</mo><mrow><mi>k</mi><mo>=</mo><mn>1</mn></mrow><mi>∞</mi></munderover><mrow><mfrac><mn>1</mn><mrow><msup><mi>k</mi><mn>2</mn></msup></mrow></mfrac></mrow></mrow><mo>=</mo><mrow><mfrac><mrow><msup><mi>π</mi><mn>2</mn></msup></mrow><mn>6</mn></mfrac></mrow></mrow>"#,
        r#"<munderover><mo>∑</mo><mrow><mi>k</mi><mo>=</mo><mn>1</mn></mrow><mi>∞</mi></munderover><mfrac><mn>1</mn><msup><mi>k</mi><mn>2</mn></msup></mfrac><mo>=</mo><mfrac><msup><mi>π</mi><mn>2</mn></msup><mn>6</mn></mfrac>"#,
    ),
    f(
        "product",
        "prod(1 - 1/p^2, p, 2, n)",
        r#"<mrow><munderover><mo>∏</mo><mrow><mi>p</mi><mo>=</mo><mn>2</mn></mrow><mi>n</mi></munderover><mrow><mo>(</mo><mrow><mn>1</mn><mo>−</mo><mrow><mfrac><mn>1</mn><mrow><msup><mi>p</mi><mn>2</mn></msup></mrow></mfrac></mrow></mrow><mo>)</mo></mrow></mrow>"#,
    ),
    f(
        "definite integral",
        "int(x^2, x, 0, 1)",
        r#"<mrow><msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mspace width="0.1667em"/><mi>d</mi><mi>x</mi></mrow>"#,
    ),
    f(
        "indefinite integral",
        "int(sin(x)^2, x)",
        r#"<mrow><mo>∫</mo><mrow><msup><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mn>2</mn></msup></mrow><mspace width="0.1667em"/><mi>d</mi><mi>x</mi></mrow>"#,
    ),
    f(
        "improper integral",
        "int(1/(1 + x^2), x, -inf, inf) = pi",
        r#"<mrow><mrow><msubsup><mo>∫</mo><mrow><mo>−</mo><mi>∞</mi></mrow><mi>∞</mi></msubsup><mrow><mfrac><mn>1</mn><mrow><mn>1</mn><mo>+</mo><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow></mrow></mfrac></mrow><mspace width="0.1667em"/><mi>d</mi><mi>x</mi></mrow><mo>=</mo><mi>π</mi></mrow>"#,
    ),
    f(
        "limit",
        "lim(sin(x)/x, x, 0) = 1",
        r#"<mrow><mrow><munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><mn>0</mn></mrow></munder><mrow><mfrac><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mi>x</mi></mfrac></mrow></mrow><mo>=</mo><mn>1</mn></mrow>"#,
    ),
    f(
        "one-sided limit",
        "lim(1/x, x, 0, right)",
        r#"<mrow><munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><msup><mn>0</mn><mo>+</mo></msup></mrow></munder><mrow><mfrac><mn>1</mn><mi>x</mi></mfrac></mrow></mrow>"#,
    ),
    f(
        "derivative",
        "diff(x^3, x)",
        r#"<mrow><mfrac><mi>d</mi><mrow><mi>d</mi><mi>x</mi></mrow></mfrac><mrow><msup><mi>x</mi><mn>3</mn></msup></mrow></mrow>"#,
    ),
    f(
        "second derivative",
        "diff(sin(x)*cos(x), x, 2)",
        r#"<mrow><mfrac><msup><mi>d</mi><mn>2</mn></msup><mrow><mi>d</mi><msup><mi>x</mi><mn>2</mn></msup></mrow></mfrac><mrow><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mo>&#x2062;</mo><mrow><mi>cos</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow></mrow></mrow>"#,
    ),
    f(
        "matrix 2x2",
        "[[1, 2], [3, 4]]",
        r#"<mrow><mo>(</mo><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd><mtd><mn>4</mn></mtd></mtr></mtable><mo>)</mo></mrow>"#,
    ),
    f(
        "rotation matrix",
        "[[cos(t), -sin(t), 0], [sin(t), cos(t), 0], [0, 0, 1]]",
        r#"<mrow><mo>(</mo><mtable><mtr><mtd><mrow><mi>cos</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>t</mi><mo>)</mo></mrow></mrow></mtd><mtd><mrow><mo>−</mo><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>t</mi><mo>)</mo></mrow></mrow></mrow></mtd><mtd><mn>0</mn></mtd></mtr><mtr><mtd><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>t</mi><mo>)</mo></mrow></mrow></mtd><mtd><mrow><mi>cos</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>t</mi><mo>)</mo></mrow></mrow></mtd><mtd><mn>0</mn></mtd></mtr><mtr><mtd><mn>0</mn></mtd><mtd><mn>0</mn></mtd><mtd><mn>1</mn></mtd></mtr></mtable><mo>)</mo></mrow>"#,
    ),
    f(
        "vector of fractions",
        "[1/2, x^2/3, sqrt(5)]",
        r#"<mrow><mo>[</mo><mrow><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow><mo>,</mo><mrow><mfrac><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mn>3</mn></mfrac></mrow><mo>,</mo><mrow><msqrt><mn>5</mn></msqrt></mrow><mo>]</mo></mrow>"#,
    ),
    fm(
        "stretchy parentheses",
        "(1 + 1/n)^n",
        r#"<mrow><msup><mrow><mo>(</mo><mrow><mn>1</mn><mo>+</mo><mrow><mfrac><mn>1</mn><mi>n</mi></mfrac></mrow></mrow><mo>)</mo></mrow><mi>n</mi></msup></mrow>"#,
        r#"<msup><mrow><mo>(</mo><mn>1</mn><mo>+</mo><mfrac><mn>1</mn><mi>n</mi></mfrac><mo>)</mo></mrow><mi>n</mi></msup>"#,
    ),
    f(
        "absolute value and floor",
        "abs(x - 1/2) + floor(x/2)",
        r#"<mrow><mrow><mo>|</mo><mrow><mi>x</mi><mo>−</mo><mrow><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow></mrow><mo>|</mo></mrow><mo>+</mo><mrow><mo>⌊</mo><mrow><mfrac><mi>x</mi><mn>2</mn></mfrac></mrow><mo>⌋</mo></mrow></mrow>"#,
    ),
    f(
        "binomial",
        "comb(n, k) = n!/(k!*(n - k)!)",
        r#"<mrow><mrow><mo>(</mo><mfrac linethickness="0"><mi>n</mi><mi>k</mi></mfrac><mo>)</mo></mrow><mo>=</mo><mrow><mfrac><mrow><mi>n</mi><mo>!</mo></mrow><mrow><mrow><mi>k</mi><mo>!</mo></mrow><mo>&#x2062;</mo><mrow><mrow><mo>(</mo><mrow><mi>n</mi><mo>−</mo><mi>k</mi></mrow><mo>)</mo></mrow><mo>!</mo></mrow></mrow></mfrac></mrow></mrow>"#,
    ),
    fm(
        "long polynomial",
        "x^5 - 5*x^4 + 10*x^3 - 10*x^2 + 5*x - 1",
        r#"<mrow><mrow><msup><mi>x</mi><mn>5</mn></msup></mrow><mo>−</mo><mrow><mn>5</mn><mo>&#x2062;</mo><mrow><msup><mi>x</mi><mn>4</mn></msup></mrow></mrow><mo>+</mo><mrow><mn>10</mn><mo>&#x2062;</mo><mrow><msup><mi>x</mi><mn>3</mn></msup></mrow></mrow><mo>−</mo><mrow><mn>10</mn><mo>&#x2062;</mo><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow></mrow><mo>+</mo><mrow><mn>5</mn><mo>&#x2062;</mo><mi>x</mi></mrow><mo>−</mo><mn>1</mn></mrow>"#,
        r#"<msup><mi>x</mi><mn>5</mn></msup><mo>−</mo><mn>5</mn><mo>&#x2062;</mo><msup><mi>x</mi><mn>4</mn></msup><mo>+</mo><mn>10</mn><mo>&#x2062;</mo><msup><mi>x</mi><mn>3</mn></msup><mo>−</mo><mn>10</mn><mo>&#x2062;</mo><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>5</mn><mo>&#x2062;</mo><mi>x</mi><mo>−</mo><mn>1</mn>"#,
    ),
    f(
        "partial fractions",
        "1/(x - 1) - 1/(x + 1) + 2/(x^2 + 1)",
        r#"<mrow><mrow><mfrac><mn>1</mn><mrow><mi>x</mi><mo>−</mo><mn>1</mn></mrow></mfrac></mrow><mo>−</mo><mrow><mfrac><mn>1</mn><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow></mfrac></mrow><mo>+</mo><mrow><mfrac><mn>2</mn><mrow><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mo>+</mo><mn>1</mn></mrow></mfrac></mrow></mrow>"#,
    ),
    f(
        "greek trig identity",
        "sin(alpha + beta) = sin(alpha)*cos(beta) + cos(alpha)*sin(beta)",
        r#"<mrow><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mrow><mi>α</mi><mo>+</mo><mi>β</mi></mrow><mo>)</mo></mrow></mrow><mo>=</mo><mrow><mrow><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>α</mi><mo>)</mo></mrow></mrow><mo>&#x2062;</mo><mrow><mi>cos</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>β</mi><mo>)</mo></mrow></mrow></mrow><mo>+</mo><mrow><mrow><mi>cos</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>α</mi><mo>)</mo></mrow></mrow><mo>&#x2062;</mo><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>β</mi><mo>)</mo></mrow></mrow></mrow></mrow></mrow>"#,
    ),
    f(
        "greek letters",
        "omega = 2*pi*nu",
        r#"<mrow><mi>ω</mi><mo>=</mo><mrow><mn>2</mn><mo>&#x2062;</mo><mi>π</mi><mo>&#x2062;</mo><mi>ν</mi></mrow></mrow>"#,
    ),
    f(
        "variable definition",
        "a := 3",
        r#"<mrow><mi>a</mi><mo>≔</mo><mn>3</mn></mrow>"#,
    ),
    f(
        "function definition",
        "f(x) := x^2 - 3*x + 2",
        r#"<mrow><mrow><mi>f</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mo>≔</mo><mrow><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mo>−</mo><mrow><mn>3</mn><mo>&#x2062;</mo><mi>x</mi></mrow><mo>+</mo><mn>2</mn></mrow></mrow>"#,
    ),
    f(
        "multi-letter subscript",
        "v_max*t",
        r#"<mrow><msub><mi>v</mi><mi>max</mi></msub><mo>&#x2062;</mo><mi>t</mi></mrow>"#,
    ),
    // P1.11 (ML5): a negative term wrapped in its own `<mrow>` with an explicit infix `−`, so
    // the highlight covers the sign; must lay out exactly like the flat form.
    fm(
        "wrapped negative term",
        "a - b + c",
        r#"<mrow><mi>a</mi><mrow><mo form="infix">−</mo><mi>b</mi></mrow><mo>+</mo><mi>c</mi></mrow>"#,
        r#"<mi>a</mi><mo>−</mo><mi>b</mi><mo>+</mo><mi>c</mi>"#,
    ),
    // P1.11 (ML2): the direction of a one-sided limit in its own `<mrow>`, so it can carry the
    // highlight.
    fm(
        "wrapped limit direction",
        "lim(1/x, x, 0, left)",
        r#"<mrow><munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><msup><mn>0</mn><mrow><mo>−</mo></mrow></msup></mrow></munder><mrow><mfrac><mn>1</mn><mi>x</mi></mfrac></mrow></mrow>"#,
        r#"<munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><msup><mn>0</mn><mo>−</mo></msup></mrow></munder><mfrac><mn>1</mn><mi>x</mi></mfrac>"#,
    ),
    f(
        "relation and decimals",
        "2*3 + 1.50 <= x^2",
        r#"<mrow><mrow><mrow><mn>2</mn><mo>·</mo><mn>3</mn></mrow><mo>+</mo><mn>1.50</mn></mrow><mo>≤</mo><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow></mrow>"#,
    ),
];
