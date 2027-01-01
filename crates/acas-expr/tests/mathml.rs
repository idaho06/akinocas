//! Presentation MathML with selection highlight. Each table is an inline snapshot: canonical
//! input on the left, the
//! MathML body (inside `<math xmlns="http://www.w3.org/1998/Math/MathML" display="block">`) on the right. Trees the canonical form cannot
//! write directly are built by hand. The property test at the end checks that a selection only
//! ever adds the `mathbackground` attribute.

use acas_expr::build::*;
use acas_expr::{Decimal, Expr, Head, MathTheme, Path, parse_canonical, print_mathml};
use insta::assert_snapshot;
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;

mod common;
use common::generate::top;

const OPEN: &str = r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block">"#;
const CLOSE: &str = "</math>";
/// The attribute the default theme adds to the selected node's element.
const ATTR: &str = r##" mathbackground="#3a5f9f55""##;

/// The MathML body of `expr` with nothing selected.
fn body(expr: &Expr) -> String {
    body_sel(expr, None)
}

/// The MathML body of `expr` with the node at `path` selected.
fn body_sel(expr: &Expr, path: Option<&[usize]>) -> String {
    let path = path.map(|p| Path(p.to_vec()));
    let doc = print_mathml(expr, path.as_ref(), &MathTheme::default());
    doc.strip_prefix(OPEN)
        .and_then(|d| d.strip_suffix(CLOSE))
        .unwrap_or_else(|| panic!("not a block <math> document: {doc}"))
        .to_string()
}

fn parse(input: &str) -> Expr {
    parse_canonical(input).unwrap_or_else(|e| panic!("parse_canonical({input:?}): {e}"))
}

/// One line per input: `input  =>  body`. All inputs are parsed first, so a typo in an input
/// fails before any printing.
fn table(inputs: &[&str]) -> String {
    let exprs: Vec<Expr> = inputs.iter().map(|i| parse(i)).collect();
    inputs
        .iter()
        .zip(&exprs)
        .map(|(i, e)| format!("{i}  =>  {}", body(e)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Like [`table`], for hand-built trees with a label.
fn built(cases: Vec<(&str, Expr)>) -> String {
    cases
        .into_iter()
        .map(|(label, e)| format!("{label}  =>  {}", body(&e)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The body of `input` with the node at `path` selected.
fn selected(input: &str, path: &[usize]) -> String {
    body_sel(&parse(input), Some(path))
}

fn x() -> Expr {
    sym("x")
}

fn rational(p: i64, q: i64) -> Expr {
    Expr::Rational(BigRational::new(BigInt::from(p), BigInt::from(q)))
}

fn dec(mantissa: i64, exp10: i32) -> Expr {
    Expr::Decimal(Decimal {
        mantissa: BigInt::from(mantissa),
        exp10,
    })
}

// ---- The document, entities and escaping ----

#[test]
fn ml1_whole_document() {
    let doc = print_mathml(&parse("x + 1"), None, &MathTheme::default());
    assert_eq!(
        doc,
        r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow></math>"#
    );
}

#[test]
fn ml1_escaping() {
    assert_snapshot!(built(vec![
        ("x < 1", node(Head::Lt, vec![x(), int(1)])),
        ("x > 1", node(Head::Gt, vec![x(), int(1)])),
        ("opaque a<b&c", node(Head::Opaque("a<b&c".into()), vec![x()])),
    ]), @r"
    x < 1  =>  <mrow><mi>x</mi><mo>&lt;</mo><mn>1</mn></mrow>
    x > 1  =>  <mrow><mi>x</mi><mo>&gt;</mo><mn>1</mn></mrow>
    opaque a<b&c  =>  <mrow><mi>a&lt;b&amp;c</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    ");
}

// ---- One element per node; the highlight is one attribute ----

#[test]
fn ml2_select_root_and_leaf() {
    assert_eq!(
        selected("x + 1", &[]),
        r##"<mrow mathbackground="#3a5f9f55"><mi>x</mi><mo>+</mo><mn>1</mn></mrow>"##
    );
    assert_eq!(
        selected("x + 1", &[0]),
        r##"<mrow><mi mathbackground="#3a5f9f55">x</mi><mo>+</mo><mn>1</mn></mrow>"##
    );
    assert_eq!(
        selected("x_1 + 1", &[0]),
        r##"<mrow><msub mathbackground="#3a5f9f55"><mi>x</mi><mn>1</mn></msub><mo>+</mo><mn>1</mn></mrow>"##
    );
}

#[test]
fn ml2_select_negative_term_covers_the_sign() {
    assert_eq!(
        selected("a - b + c", &[1]),
        r##"<mrow><mi>a</mi><mrow mathbackground="#3a5f9f55"><mo form="infix">−</mo><mi>b</mi></mrow><mo>+</mo><mi>c</mi></mrow>"##
    );
    // its operand alone
    assert_eq!(
        selected("a - b + c", &[1, 0]),
        r##"<mrow><mi>a</mi><mrow><mo form="infix">−</mo><mi mathbackground="#3a5f9f55">b</mi></mrow><mo>+</mo><mi>c</mi></mrow>"##
    );
}

#[test]
fn ml2_parentheses_stay_outside_the_selection() {
    // Selecting the base of (x - 4)^3 highlights x - 4 only
    assert_eq!(
        selected("(x - 4)^3", &[0]),
        r##"<mrow><msup><mrow><mo>(</mo><mrow mathbackground="#3a5f9f55"><mi>x</mi><mrow><mo form="infix">−</mo><mn>4</mn></mrow></mrow><mo>)</mo></mrow><mn>3</mn></msup></mrow>"##
    );
    assert_eq!(
        selected("a*(b + c)", &[1]),
        r##"<mrow><mi>a</mi><mo>&#x2062;</mo><mrow><mo>(</mo><mrow mathbackground="#3a5f9f55"><mi>b</mi><mo>+</mo><mi>c</mi></mrow><mo>)</mo></mrow></mrow>"##
    );
}

#[test]
fn ml2_split_diff_order_is_highlighted_twice() {
    assert_eq!(
        selected("diff(f(x), x, 2)", &[2]),
        r##"<mrow><mfrac><msup><mi>d</mi><mn mathbackground="#3a5f9f55">2</mn></msup><mrow><mi>d</mi><msup><mi>x</mi><mn mathbackground="#3a5f9f55">2</mn></msup></mrow></mfrac><mrow><mi>f</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow></mrow>"##
    );
}

#[test]
fn ml2_first_order_is_not_drawn_so_nothing_is_highlighted() {
    let e = parse("diff(x^2, x)");
    assert_eq!(body_sel(&e, Some(&[2])), body(&e));
}

#[test]
fn ml2_split_matrix_row_highlights_each_cell() {
    assert_eq!(
        selected("[[1, 2], [3, 4]]", &[1]),
        r##"<mrow><mo>(</mo><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn mathbackground="#3a5f9f55">3</mn></mtd><mtd><mn mathbackground="#3a5f9f55">4</mn></mtd></mtr></mtable><mo>)</mo></mrow>"##
    );
}

#[test]
fn ml2_limit_direction_has_its_own_element() {
    assert_eq!(
        selected("lim(1/x, x, 0, left)", &[3]),
        r##"<mrow><munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><msup><mn>0</mn><mrow mathbackground="#3a5f9f55"><mo>−</mo></mrow></msup></mrow></munder><mrow><mfrac><mn>1</mn><mi>x</mi></mfrac></mrow></mrow>"##
    );
}

/// Checks, for each `(path, token)`, that selecting `path` in `input` puts the attribute on
/// `token` — which occurs exactly once in the unselected body — and changes nothing else.
fn assert_marks(input: &str, cases: &[(&[usize], &str)]) {
    let plain = body(&parse(input));
    for (path, token) in cases {
        assert_eq!(plain.matches(token).count(), 1, "{token} in {plain}");
        let name_end = token.find(['>', ' ']).expect("a start tag");
        let marked = format!("{}{ATTR}{}", &token[..name_end], &token[name_end..]);
        assert_eq!(
            selected(input, path),
            plain.replacen(token, &marked, 1),
            "{input} at {path:?}"
        );
    }
}

#[test]
fn ml2_highlight_lands_on_the_right_child() {
    // print order differs from child order in most of these
    assert_marks(
        "int(u, x, p, q)",
        &[
            (&[0], "<mi>u</mi>"),
            (&[1], "<mi>x</mi>"),
            (&[2], "<mi>p</mi>"),
            (&[3], "<mi>q</mi>"),
        ],
    );
    assert_marks(
        "sum(u, k, p, q)",
        &[
            (&[0], "<mi>u</mi>"),
            (&[1], "<mi>k</mi>"),
            (&[2], "<mi>p</mi>"),
            (&[3], "<mi>q</mi>"),
        ],
    );
    assert_marks(
        "lim(u, x, p)",
        &[
            (&[0], "<mi>u</mi>"),
            (&[1], "<mi>x</mi>"),
            (&[2], "<mi>p</mi>"),
        ],
    );
    assert_marks(
        "diff(u, x, n)",
        &[(&[0], "<mi>u</mi>"), (&[1], "<mi>x</mi>")],
    );
    assert_marks(
        "taylor(u, x, p, n)",
        &[
            (&[0], "<mi>u</mi>"),
            (&[1], "<mi>x</mi>"),
            (&[2], "<mi>p</mi>"),
            (&[3], "<mi>n</mi>"),
        ],
    );
    assert_marks("log(u, v)", &[(&[0], "<mi>u</mi>"), (&[1], "<mi>v</mi>")]);
    assert_marks("comb(u, v)", &[(&[0], "<mi>u</mi>"), (&[1], "<mi>v</mi>")]);
    assert_marks("mod(u, v)", &[(&[0], "<mi>u</mi>"), (&[1], "<mi>v</mi>")]);
    assert_marks("u/v", &[(&[0], "<mi>u</mi>"), (&[1], "<mi>v</mi>")]);
    assert_marks("u^v", &[(&[0], "<mi>u</mi>"), (&[1], "<mi>v</mi>")]);
    assert_marks(
        "u^(v/w)",
        &[(&[1], "<mrow><mi>v</mi><mo>/</mo><mi>w</mi></mrow>")],
    );
    assert_marks("u = v", &[(&[0], "<mi>u</mi>"), (&[1], "<mi>v</mi>")]);
    assert_marks("sqrt(u)", &[(&[0], "<mi>u</mi>")]);
    assert_marks(
        "[[u, v], [w, z]]",
        &[(&[0, 1], "<mi>v</mi>"), (&[1, 0], "<mi>w</mi>")],
    );
}

#[test]
fn ml2_path_not_in_the_tree_highlights_nothing() {
    let e = parse("x + 1");
    assert_eq!(body_sel(&e, Some(&[5])), body(&e));
    assert_eq!(body_sel(&e, Some(&[0, 0])), body(&e));
}

// ---- Names ----

#[test]
fn ml3_names() {
    assert_snapshot!(table(&[
        "x",
        "alpha",
        "omicron",
        "pi",
        "inf",
        "e",
        "i",
        "rate",
        "x2",
        "x_2",
        "v_max",
        "a_b_c",
        "x_alpha",
        "f(x)",
        "f(x, y)",
        "area(r)",
        "h_2(x)",
    ]), @r"
    x  =>  <mi>x</mi>
    alpha  =>  <mi>α</mi>
    omicron  =>  <mi>ο</mi>
    pi  =>  <mi>π</mi>
    inf  =>  <mi>∞</mi>
    e  =>  <mi>e</mi>
    i  =>  <mi>i</mi>
    rate  =>  <mi>rate</mi>
    x2  =>  <mi>x2</mi>
    x_2  =>  <msub><mi>x</mi><mn>2</mn></msub>
    v_max  =>  <msub><mi>v</mi><mi>max</mi></msub>
    a_b_c  =>  <msub><mi>a</mi><msub><mi>b</mi><mi>c</mi></msub></msub>
    x_alpha  =>  <msub><mi>x</mi><mi>α</mi></msub>
    f(x)  =>  <mrow><mi>f</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    f(x, y)  =>  <mrow><mi>f</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>,</mo><mi>y</mi><mo>)</mo></mrow></mrow>
    area(r)  =>  <mrow><mi>area</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>r</mi><mo>)</mo></mrow></mrow>
    h_2(x)  =>  <mrow><msub><mi>h</mi><mn>2</mn></msub><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    ");
}

// ---- Numbers ----

#[test]
fn ml4_numbers() {
    assert_snapshot!(built(vec![
        ("42", int(42)),
        ("1.50", dec(150, -2)),
        ("0.05", dec(5, -2)),
        ("25e2", dec(25, 2)),
        ("7e0", dec(7, 0)),
        ("1/3", rational(1, 3)),
        ("x^(1/3)", pow(x(), rational(1, 3))),
        ("25e2^2", pow(dec(25, 2), int(2))),
        ("x*25e2", mul(vec![x(), dec(25, 2)])),
    ]), @r"
    42  =>  <mn>42</mn>
    1.50  =>  <mn>1.50</mn>
    0.05  =>  <mn>0.05</mn>
    25e2  =>  <mrow><mn>25</mn><mo>·</mo><msup><mn>10</mn><mn>2</mn></msup></mrow>
    7e0  =>  <mrow><mn>7</mn><mo>·</mo><msup><mn>10</mn><mn>0</mn></msup></mrow>
    1/3  =>  <mrow><mfrac><mn>1</mn><mn>3</mn></mfrac></mrow>
    x^(1/3)  =>  <mrow><msup><mi>x</mi><mrow><mn>1</mn><mo>/</mo><mn>3</mn></mrow></msup></mrow>
    25e2^2  =>  <mrow><msup><mrow><mo>(</mo><mrow><mn>25</mn><mo>·</mo><msup><mn>10</mn><mn>2</mn></msup></mrow><mo>)</mo></mrow><mn>2</mn></msup></mrow>
    x*25e2  =>  <mrow><mi>x</mi><mo>&#x2062;</mo><mrow><mo>(</mo><mrow><mn>25</mn><mo>·</mo><msup><mn>10</mn><mn>2</mn></msup></mrow><mo>)</mo></mrow></mrow>
    ");
}

// ---- Sums and signs ----

#[test]
fn ml5_sums_and_signs() {
    assert_snapshot!(table(&[
        "x + 1",
        "a - b + c",
        "a - 2*x",
        "-x",
        "-x^2",
        "-(x + 1)",
        "a - (b + c)",
        "-a + b",
    ]), @r#"
    x + 1  =>  <mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow>
    a - b + c  =>  <mrow><mi>a</mi><mrow><mo form="infix">−</mo><mi>b</mi></mrow><mo>+</mo><mi>c</mi></mrow>
    a - 2*x  =>  <mrow><mi>a</mi><mrow><mo form="infix">−</mo><mrow><mn>2</mn><mo>&#x2062;</mo><mi>x</mi></mrow></mrow></mrow>
    -x  =>  <mrow><mo>−</mo><mi>x</mi></mrow>
    -x^2  =>  <mrow><mo>−</mo><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow></mrow>
    -(x + 1)  =>  <mrow><mo>−</mo><mrow><mo>(</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow></mrow>
    a - (b + c)  =>  <mrow><mi>a</mi><mrow><mo form="infix">−</mo><mrow><mo>(</mo><mrow><mi>b</mi><mo>+</mo><mi>c</mi></mrow><mo>)</mo></mrow></mrow></mrow>
    -a + b  =>  <mrow><mrow><mo>−</mo><mi>a</mi></mrow><mo>+</mo><mi>b</mi></mrow>
    "#);
}

#[test]
fn ml5_negative_term_of_a_negation() {
    // `a - (-b)`: a sign never follows a sign, so the inner negation is parenthesised
    assert_snapshot!(built(vec![(
        "a - (-b)",
        add(vec![sym("a"), neg(neg(sym("b")))]),
    )]), @r#"a - (-b)  =>  <mrow><mi>a</mi><mrow><mo form="infix">−</mo><mrow><mo>(</mo><mrow><mo>−</mo><mi>b</mi></mrow><mo>)</mo></mrow></mrow></mrow>"#);
}

// ---- Products ----

#[test]
fn ml6_products() {
    assert_snapshot!(table(&[
        "2*x*y",
        "2*3",
        "x*2",
        "x*2^x",
        "-2*x",
        "(a + b)*(c + d)",
        "sin(x)*cos(x)",
        "n!*k",
        "x*1.5",
        "x*(1/3)",
        "2*(1/3)",
        "a*(-b)",
    ]), @r"
    2*x*y  =>  <mrow><mn>2</mn><mo>&#x2062;</mo><mi>x</mi><mo>&#x2062;</mo><mi>y</mi></mrow>
    2*3  =>  <mrow><mn>2</mn><mo>·</mo><mn>3</mn></mrow>
    x*2  =>  <mrow><mi>x</mi><mo>·</mo><mn>2</mn></mrow>
    x*2^x  =>  <mrow><mi>x</mi><mo>·</mo><mrow><msup><mn>2</mn><mi>x</mi></msup></mrow></mrow>
    -2*x  =>  <mrow><mrow><mo>−</mo><mn>2</mn></mrow><mo>&#x2062;</mo><mi>x</mi></mrow>
    (a + b)*(c + d)  =>  <mrow><mrow><mo>(</mo><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mo>)</mo></mrow><mo>&#x2062;</mo><mrow><mo>(</mo><mrow><mi>c</mi><mo>+</mo><mi>d</mi></mrow><mo>)</mo></mrow></mrow>
    sin(x)*cos(x)  =>  <mrow><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mo>&#x2062;</mo><mrow><mi>cos</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow></mrow>
    n!*k  =>  <mrow><mrow><mi>n</mi><mo>!</mo></mrow><mo>&#x2062;</mo><mi>k</mi></mrow>
    x*1.5  =>  <mrow><mi>x</mi><mo>·</mo><mn>1.5</mn></mrow>
    x*(1/3)  =>  <mrow><mi>x</mi><mo>&#x2062;</mo><mrow><mfrac><mn>1</mn><mn>3</mn></mfrac></mrow></mrow>
    2*(1/3)  =>  <mrow><mn>2</mn><mo>·</mo><mrow><mfrac><mn>1</mn><mn>3</mn></mfrac></mrow></mrow>
    a*(-b)  =>  <mrow><mi>a</mi><mo>·</mo><mrow><mo>(</mo><mrow><mo>−</mo><mi>b</mi></mrow><mo>)</mo></mrow></mrow>
    ");
}

// ---- Fractions, inline inside exponents ----

#[test]
fn ml7_fractions() {
    assert_snapshot!(table(&[
        "1/2",
        "(x + 1)/(x - 1)",
        "a/b/c",
        "x^(1/2)",
        "e^(-x^2/2)",
        "x^((a + 1)/2)",
        "x^(1/(2*n))",
        "x^(a/b*c)",
        "x^(y^(1/2))",
    ]), @r#"
    1/2  =>  <mrow><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow>
    (x + 1)/(x - 1)  =>  <mrow><mfrac><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mrow><mi>x</mi><mrow><mo form="infix">−</mo><mn>1</mn></mrow></mrow></mfrac></mrow>
    a/b/c  =>  <mrow><mfrac><mrow><mfrac><mi>a</mi><mi>b</mi></mfrac></mrow><mi>c</mi></mfrac></mrow>
    x^(1/2)  =>  <mrow><msup><mi>x</mi><mrow><mn>1</mn><mo>/</mo><mn>2</mn></mrow></msup></mrow>
    e^(-x^2/2)  =>  <mrow><msup><mi>e</mi><mrow><mrow><mo>−</mo><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow></mrow><mo>/</mo><mn>2</mn></mrow></msup></mrow>
    x^((a + 1)/2)  =>  <mrow><msup><mi>x</mi><mrow><mrow><mo>(</mo><mrow><mi>a</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow><mo>/</mo><mn>2</mn></mrow></msup></mrow>
    x^(1/(2*n))  =>  <mrow><msup><mi>x</mi><mrow><mn>1</mn><mo>/</mo><mrow><mo>(</mo><mrow><mn>2</mn><mo>&#x2062;</mo><mi>n</mi></mrow><mo>)</mo></mrow></mrow></msup></mrow>
    x^(a/b*c)  =>  <mrow><msup><mi>x</mi><mrow><mrow><mo>(</mo><mrow><mi>a</mi><mo>/</mo><mi>b</mi></mrow><mo>)</mo></mrow><mo>&#x2062;</mo><mi>c</mi></mrow></msup></mrow>
    x^(y^(1/2))  =>  <mrow><msup><mi>x</mi><mrow><msup><mi>y</mi><mrow><mn>1</mn><mo>/</mo><mn>2</mn></mrow></msup></mrow></msup></mrow>
    "#);
}

// ---- Powers and factorials ----

#[test]
fn ml8_powers() {
    assert_snapshot!(table(&[
        "x^2",
        "x^(a + 1)",
        "(x + 1)^2",
        "(-x)^2",
        "(x^2)^3",
        "sin(x)^2",
        "1.5^2",
        "x^-1",
        "x_1^2",
    ]), @r"
    x^2  =>  <mrow><msup><mi>x</mi><mn>2</mn></msup></mrow>
    x^(a + 1)  =>  <mrow><msup><mi>x</mi><mrow><mi>a</mi><mo>+</mo><mn>1</mn></mrow></msup></mrow>
    (x + 1)^2  =>  <mrow><msup><mrow><mo>(</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow><mn>2</mn></msup></mrow>
    (-x)^2  =>  <mrow><msup><mrow><mo>(</mo><mrow><mo>−</mo><mi>x</mi></mrow><mo>)</mo></mrow><mn>2</mn></msup></mrow>
    (x^2)^3  =>  <mrow><msup><mrow><mo>(</mo><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mo>)</mo></mrow><mn>3</mn></msup></mrow>
    sin(x)^2  =>  <mrow><msup><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mn>2</mn></msup></mrow>
    1.5^2  =>  <mrow><msup><mn>1.5</mn><mn>2</mn></msup></mrow>
    x^-1  =>  <mrow><msup><mi>x</mi><mrow><mo>−</mo><mn>1</mn></mrow></msup></mrow>
    x_1^2  =>  <mrow><msup><msub><mi>x</mi><mn>1</mn></msub><mn>2</mn></msup></mrow>
    ");
}

#[test]
fn ml8_factorials() {
    assert_snapshot!(table(&["n!", "(n + 1)!", "x_1!"]), @r"
    n!  =>  <mrow><mi>n</mi><mo>!</mo></mrow>
    (n + 1)!  =>  <mrow><mrow><mo>(</mo><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow><mo>!</mo></mrow>
    x_1!  =>  <mrow><msub><mi>x</mi><mn>1</mn></msub><mo>!</mo></mrow>
    ");
}

// ---- Relations and definitions ----

#[test]
fn ml9_relations() {
    let rel = |head: Head| node(head, vec![x(), int(1)]);
    assert_snapshot!(built(vec![
        ("=", rel(Head::Eq)),
        ("/=", rel(Head::Ne)),
        ("<", rel(Head::Lt)),
        ("<=", rel(Head::Le)),
        (">", rel(Head::Gt)),
        (">=", rel(Head::Ge)),
    ]), @r"
    =  =>  <mrow><mi>x</mi><mo>=</mo><mn>1</mn></mrow>
    /=  =>  <mrow><mi>x</mi><mo>≠</mo><mn>1</mn></mrow>
    <  =>  <mrow><mi>x</mi><mo>&lt;</mo><mn>1</mn></mrow>
    <=  =>  <mrow><mi>x</mi><mo>≤</mo><mn>1</mn></mrow>
    >  =>  <mrow><mi>x</mi><mo>&gt;</mo><mn>1</mn></mrow>
    >=  =>  <mrow><mi>x</mi><mo>≥</mo><mn>1</mn></mrow>
    ");
}

#[test]
fn ml9_definitions() {
    assert_snapshot!(table(&["a := 3", "f(x) := x^2", "x + 1 = 2"]), @r"
    a := 3  =>  <mrow><mi>a</mi><mo>≔</mo><mn>3</mn></mrow>
    f(x) := x^2  =>  <mrow><mrow><mi>f</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mo>≔</mo><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow></mrow>
    x + 1 = 2  =>  <mrow><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>=</mo><mn>2</mn></mrow>
    ");
}

// ---- Built-in and engine functions ----

#[test]
fn ml10_function_names() {
    assert_snapshot!(table(&[
        "sin(x)",
        "sin(x + 1)",
        "max(a, b, c)",
        "asin(x)",
        "acos(x)",
        "atan(x)",
        "erf(x)",
    ]), @r"
    sin(x)  =>  <mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    sin(x + 1)  =>  <mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow></mrow>
    max(a, b, c)  =>  <mrow><mi>max</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>a</mi><mo>,</mo><mi>b</mi><mo>,</mo><mi>c</mi><mo>)</mo></mrow></mrow>
    asin(x)  =>  <mrow><mi>arcsin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    acos(x)  =>  <mrow><mi>arccos</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    atan(x)  =>  <mrow><mi>arctan</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    erf(x)  =>  <mrow><mi>erf</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    ");
}

#[test]
fn ml10_special_forms() {
    assert_snapshot!(table(&[
        "sqrt(x + 1)",
        "abs(x)",
        "abs(x)^2",
        "floor(x)",
        "ceil(x/2)",
        "log(x, 2)",
        "comb(n, k)",
        "gamma(x)",
        "mod(a, b)",
        "2*mod(a, b)",
        "mod(a, b)^2",
    ]), @r#"
    sqrt(x + 1)  =>  <mrow><msqrt><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow></msqrt></mrow>
    abs(x)  =>  <mrow><mo>|</mo><mi>x</mi><mo>|</mo></mrow>
    abs(x)^2  =>  <mrow><msup><mrow><mo>|</mo><mi>x</mi><mo>|</mo></mrow><mn>2</mn></msup></mrow>
    floor(x)  =>  <mrow><mo>⌊</mo><mi>x</mi><mo>⌋</mo></mrow>
    ceil(x/2)  =>  <mrow><mo>⌈</mo><mrow><mfrac><mi>x</mi><mn>2</mn></mfrac></mrow><mo>⌉</mo></mrow>
    log(x, 2)  =>  <mrow><msub><mi>log</mi><mn>2</mn></msub><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    comb(n, k)  =>  <mrow><mo>(</mo><mfrac linethickness="0"><mi>n</mi><mi>k</mi></mfrac><mo>)</mo></mrow>
    gamma(x)  =>  <mrow><mi>Γ</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    mod(a, b)  =>  <mrow><mi>a</mi><mo>mod</mo><mi>b</mi></mrow>
    2*mod(a, b)  =>  <mrow><mn>2</mn><mo>&#x2062;</mo><mrow><mo>(</mo><mrow><mi>a</mi><mo>mod</mo><mi>b</mi></mrow><mo>)</mo></mrow></mrow>
    mod(a, b)^2  =>  <mrow><msup><mrow><mo>(</mo><mrow><mi>a</mi><mo>mod</mo><mi>b</mi></mrow><mo>)</mo></mrow><mn>2</mn></msup></mrow>
    "#);
}

#[test]
fn ml10_engine_functions_and_opaque_nodes() {
    assert_snapshot!(built(vec![
        ("RootOf", func("RootOf", vec![x(), int(1)])),
        ("Opaque", node(Head::Opaque("Unknown".into()), vec![x()])),
    ]), @r"
    RootOf  =>  <mrow><mi>RootOf</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>,</mo><mn>1</mn><mo>)</mo></mrow></mrow>
    Opaque  =>  <mrow><mi>Unknown</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow>
    ");
}

// ---- Calculus ----

#[test]
fn ml11_calculus() {
    assert_snapshot!(table(&[
        "diff(x^2, x)",
        "diff(f(x), x, 2)",
        "diff(x + 1, x)",
        "int(x^2, x)",
        "int(x^2, x, 0, 1)",
        "int(x + 1, x)",
        "2*int(x, x)",
        "sum(k^2, k, 1, n)",
        "prod(k, k, 1, n)",
        "lim(sin(x)/x, x, 0)",
        "lim(1/x, x, 0, left)",
        "lim(1/x, x, 0, right)",
        "lim(f(x), x, inf)",
        "taylor(sin(x), x, 0, 5)",
    ]), @r#"
    diff(x^2, x)  =>  <mrow><mfrac><mi>d</mi><mrow><mi>d</mi><mi>x</mi></mrow></mfrac><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow></mrow>
    diff(f(x), x, 2)  =>  <mrow><mfrac><msup><mi>d</mi><mn>2</mn></msup><mrow><mi>d</mi><msup><mi>x</mi><mn>2</mn></msup></mrow></mfrac><mrow><mi>f</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow></mrow>
    diff(x + 1, x)  =>  <mrow><mfrac><mi>d</mi><mrow><mi>d</mi><mi>x</mi></mrow></mfrac><mrow><mo>(</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow></mrow>
    int(x^2, x)  =>  <mrow><mo>∫</mo><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mspace width="0.1667em"/><mi>d</mi><mi>x</mi></mrow>
    int(x^2, x, 0, 1)  =>  <mrow><msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><mspace width="0.1667em"/><mi>d</mi><mi>x</mi></mrow>
    int(x + 1, x)  =>  <mrow><mo>∫</mo><mrow><mo>(</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow><mspace width="0.1667em"/><mi>d</mi><mi>x</mi></mrow>
    2*int(x, x)  =>  <mrow><mn>2</mn><mo>&#x2062;</mo><mrow><mo>∫</mo><mi>x</mi><mspace width="0.1667em"/><mi>d</mi><mi>x</mi></mrow></mrow>
    sum(k^2, k, 1, n)  =>  <mrow><munderover><mo>∑</mo><mrow><mi>k</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><mrow><msup><mi>k</mi><mn>2</mn></msup></mrow></mrow>
    prod(k, k, 1, n)  =>  <mrow><munderover><mo>∏</mo><mrow><mi>k</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><mi>k</mi></mrow>
    lim(sin(x)/x, x, 0)  =>  <mrow><munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><mn>0</mn></mrow></munder><mrow><mfrac><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mi>x</mi></mfrac></mrow></mrow>
    lim(1/x, x, 0, left)  =>  <mrow><munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><msup><mn>0</mn><mrow><mo>−</mo></mrow></msup></mrow></munder><mrow><mfrac><mn>1</mn><mi>x</mi></mfrac></mrow></mrow>
    lim(1/x, x, 0, right)  =>  <mrow><munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><msup><mn>0</mn><mrow><mo>+</mo></mrow></msup></mrow></munder><mrow><mfrac><mn>1</mn><mi>x</mi></mfrac></mrow></mrow>
    lim(f(x), x, inf)  =>  <mrow><munder><mo>lim</mo><mrow><mi>x</mi><mo>→</mo><mi>∞</mi></mrow></munder><mrow><mi>f</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow></mrow>
    taylor(sin(x), x, 0, 5)  =>  <mrow><mi>taylor</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mrow><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow><mo>,</mo><mi>x</mi><mo>,</mo><mn>0</mn><mo>,</mo><mn>5</mn><mo>)</mo></mrow></mrow>
    "#);
}

// ---- Vectors and matrices ----

#[test]
fn ml12_vectors_and_matrices() {
    assert_snapshot!(table(&["[1, 2, 3]", "[x + 1, y]", "[[1, 2], [3, 4]]", "[[x]]"]), @r"
    [1, 2, 3]  =>  <mrow><mo>[</mo><mn>1</mn><mo>,</mo><mn>2</mn><mo>,</mo><mn>3</mn><mo>]</mo></mrow>
    [x + 1, y]  =>  <mrow><mo>[</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>,</mo><mi>y</mi><mo>]</mo></mrow>
    [[1, 2], [3, 4]]  =>  <mrow><mo>(</mo><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd><mtd><mn>4</mn></mtd></mtr></mtable><mo>)</mo></mrow>
    [[x]]  =>  <mrow><mo>(</mo><mtable><mtr><mtd><mi>x</mi></mtd></mtr></mtable><mo>)</mo></mrow>
    ");
}

// ---- Theme ----

#[test]
fn ml13_default_and_custom_highlight() {
    assert_eq!(MathTheme::default().highlight, [0x3a, 0x5f, 0x9f, 0x55]);
    let theme = MathTheme {
        highlight: [0xff, 0x00, 0x10, 0x80],
    };
    assert_eq!(
        print_mathml(&x(), Some(&Path(vec![])), &theme),
        r##"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mi mathbackground="#ff001080">x</mi></math>"##
    );
}

// ---- Property: a selection only adds the attribute ----

/// Every path of `expr`, the root first.
fn all_paths(expr: &Expr) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new()];
    if let Expr::Node(_, children) = expr {
        for (i, child) in children.iter().enumerate() {
            for mut rest in all_paths(child) {
                rest.insert(0, i);
                out.push(rest);
            }
        }
    }
    out
}

/// How many elements carry the attribute when `path` is selected: one, except that the
/// order of a `Diff` is drawn twice (and not at all when it is 1), and a matrix row puts it on
/// each of its cells.
fn expected_count(root: &Expr, path: &[usize]) -> usize {
    let mut count = 1;
    let mut current = root;
    for (depth, &i) in path.iter().enumerate() {
        let Expr::Node(head, children) = current else {
            unreachable!("path from all_paths")
        };
        let child = &children[i];
        if *head == Head::Diff && i == 2 {
            if *child == int(1) {
                return 0;
            }
            count *= 2;
        }
        if *head == Head::Matrix
            && depth + 1 == path.len()
            && let Expr::Node(Head::Vector, cells) = child
        {
            count *= cells.len();
        }
        current = child;
    }
    count
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_000))]

    #[test]
    fn ml2_selection_only_adds_the_attribute(e in top()) {
        let theme = MathTheme::default();
        let plain = print_mathml(&e, None, &theme);
        prop_assert!(roxmltree::Document::parse(&plain).is_ok(), "not XML: {}", plain);
        prop_assert!(!plain.contains("mathbackground"), "{}", plain);
        for path in all_paths(&e) {
            let lit = print_mathml(&e, Some(&Path(path.clone())), &theme);
            prop_assert!(roxmltree::Document::parse(&lit).is_ok(), "not XML at {:?}: {}", path, lit);
            prop_assert_eq!(lit.replace(ATTR, ""), plain.clone(), "path {:?}", path);
            prop_assert_eq!(lit.matches(ATTR).count(), expected_count(&e, &path), "path {:?}: {}", path, lit);
        }
    }
}

// ---- Nested groups show their parentheses ----

#[test]
fn c7_nested_groups() {
    let (a, b, c) = (sym("a"), sym("b"), sym("c"));
    assert_snapshot!(built(vec![
        ("2 + 3 + (x + 1)", add(vec![int(2), int(3), add(vec![x(), int(1)])])),
        ("a*(b*c)", mul(vec![a.clone(), mul(vec![b.clone(), c.clone()])])),
        ("(a*b)*c", mul(vec![mul(vec![a, b]), c])),
    ]), @r"
    2 + 3 + (x + 1)  =>  <mrow><mn>2</mn><mo>+</mo><mn>3</mn><mo>+</mo><mrow><mo>(</mo><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mo>)</mo></mrow></mrow>
    a*(b*c)  =>  <mrow><mi>a</mi><mo>&#x2062;</mo><mrow><mo>(</mo><mrow><mi>b</mi><mo>&#x2062;</mo><mi>c</mi></mrow><mo>)</mo></mrow></mrow>
    (a*b)*c  =>  <mrow><mrow><mo>(</mo><mrow><mi>a</mi><mo>&#x2062;</mo><mi>b</mi></mrow><mo>)</mo></mrow><mo>&#x2062;</mo><mi>c</mi></mrow>
    ");
}

#[test]
fn an_equation_in_a_list_or_as_the_equation_of_solve_is_not_parenthesized() {
    let parens = |expr: &Expr| body(expr).matches("<mo>(</mo>").count();
    assert_eq!(parens(&parse("[x = 1, y = 2]")), 0);
    // The one pair of parentheses is the call's own.
    assert_eq!(parens(&parse("solve(x = 1, x)")), 1);
    assert_eq!(parens(&parse("solve([x + y = 3, x - y = 1], [x, y])")), 1);
    // Any other call keeps the parentheses around an equation argument.
    assert_eq!(parens(&call("f", vec![eq(sym("x"), int(1))])), 2);
}
