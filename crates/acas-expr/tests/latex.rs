//! LaTeX export. Each test is an
//! inline snapshot of a table: canonical input on the left, LaTeX on the right. Trees the
//! canonical form cannot write directly are built by hand.

use acas_expr::build::*;
use acas_expr::{Decimal, Expr, Head, parse_canonical, print_latex};
use insta::assert_snapshot;
use num_bigint::BigInt;
use num_rational::BigRational;

/// One line per input: `input  =>  latex`. All inputs are parsed first, so a typo in an input
/// fails before any printing.
fn table(inputs: &[&str]) -> String {
    let exprs: Vec<Expr> = inputs
        .iter()
        .map(|i| parse_canonical(i).unwrap_or_else(|e| panic!("parse_canonical({i:?}): {e}")))
        .collect();
    inputs
        .iter()
        .zip(&exprs)
        .map(|(i, e)| format!("{i}  =>  {}", print_latex(e)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Like [`table`], for hand-built trees with a label.
fn built(cases: Vec<(&str, Expr)>) -> String {
    cases
        .into_iter()
        .map(|(label, e)| format!("{label}  =>  {}", print_latex(&e)))
        .collect::<Vec<_>>()
        .join("\n")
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

// ---- Parentheses grow only around tall content ----

#[test]
fn t1_parentheses() {
    assert_snapshot!(table(&[
        "a*(1/x + 1)",
        "(x + 1/2)^2",
        "(1/2)^2",
        "sin(x + 1/2)",
        "sin(x/2)",
        "a*(b + c)",
        "int(x, x)^2",
        "[1/2, 1]",
    ]), @r"
    a*(1/x + 1)  =>  a \left(\frac{1}{x} + 1\right)
    (x + 1/2)^2  =>  \left(x + \frac{1}{2}\right)^{2}
    (1/2)^2  =>  \left(\frac{1}{2}\right)^{2}
    sin(x + 1/2)  =>  \sin\left(x + \frac{1}{2}\right)
    sin(x/2)  =>  \sin\left(\frac{x}{2}\right)
    a*(b + c)  =>  a (b + c)
    int(x, x)^2  =>  \left(\int x \, dx\right)^{2}
    [1/2, 1]  =>  \left[\frac{1}{2}, 1\right]
    ");
}

// ---- Names ----

#[test]
fn t2_names() {
    assert_snapshot!(table(&[
        "x",
        "alpha",
        "gamma",
        "omicron",
        "rate",
        "x2",
        "x_2",
        "v_max",
        "a_b_c",
        "x_alpha",
        "f(x)",
        "f(x, y)",
        "area(r)",
    ]), @r"
    x  =>  x
    alpha  =>  \alpha
    gamma  =>  \gamma
    omicron  =>  o
    rate  =>  \mathrm{rate}
    x2  =>  \mathrm{x2}
    x_2  =>  x_{2}
    v_max  =>  v_{\mathrm{max}}
    a_b_c  =>  a_{b_{c}}
    x_alpha  =>  x_{\alpha}
    f(x)  =>  f(x)
    f(x, y)  =>  f(x, y)
    area(r)  =>  \operatorname{area}(r)
    ");
}

// ---- Fractions, inline inside exponents ----

#[test]
fn t3_fractions() {
    assert_snapshot!(table(&[
        "1/2",
        "(x + 1)/(x - 1)",
        "a/b/c",
        "x^(1/2)",
        "e^(-x^2/2)",
        "x^((a + 1)/2)",
        "x^(1/(2*n))",
        "x^(a/b/c)",
        "x^(a/(b/c))",
        "x^(y^(1/2))",
        "x^(a/b*c)",
        "x^(c*(a/b))",
        "e^sin(x/2)",
    ]), @r"
    1/2  =>  \frac{1}{2}
    (x + 1)/(x - 1)  =>  \frac{x + 1}{x - 1}
    a/b/c  =>  \frac{\frac{a}{b}}{c}
    x^(1/2)  =>  x^{1/2}
    e^(-x^2/2)  =>  e^{-x^{2}/2}
    x^((a + 1)/2)  =>  x^{(a + 1)/2}
    x^(1/(2*n))  =>  x^{1/(2 n)}
    x^(a/b/c)  =>  x^{a/b/c}
    x^(a/(b/c))  =>  x^{a/(b/c)}
    x^(y^(1/2))  =>  x^{y^{1/2}}
    x^(a/b*c)  =>  x^{(a/b) c}
    x^(c*(a/b))  =>  x^{c (a/b)}
    e^sin(x/2)  =>  e^{\sin(x/2)}
    ");
}

#[test]
fn t3_rationals() {
    assert_snapshot!(built(vec![
        ("1/3", rational(1, 3)),
        ("x^(1/3)", pow(x(), rational(1, 3))),
    ]), @r"
    1/3  =>  \frac{1}{3}
    x^(1/3)  =>  x^{1/3}
    ");
}

// ---- Constants and definitions ----

#[test]
fn t4_constants_and_definitions() {
    assert_snapshot!(table(&[
        "pi",
        "inf",
        "e^(i*pi)",
        "a := 3",
        "f(x) := x^2",
        "area(r) := pi*r^2",
    ]), @r"
    pi  =>  \pi
    inf  =>  \infty
    e^(i*pi)  =>  e^{i \pi}
    a := 3  =>  a := 3
    f(x) := x^2  =>  f(x) := x^{2}
    area(r) := pi*r^2  =>  \operatorname{area}(r) := \pi r^{2}
    ");
}

// ---- Sums, signs and decimals ----

#[test]
fn t5_sums_and_signs() {
    assert_snapshot!(table(&[
        "x + 1",
        "a - b + c",
        "a - 2*x",
        "-x",
        "-2*x",
        "-(x + 1)",
        "a - (b + c)",
        "1.50",
    ]), @r"
    x + 1  =>  x + 1
    a - b + c  =>  a - b + c
    a - 2*x  =>  a - 2 x
    -x  =>  -x
    -2*x  =>  -2 x
    -(x + 1)  =>  -(x + 1)
    a - (b + c)  =>  a - (b + c)
    1.50  =>  1.50
    ");
}

#[test]
fn t5_decimals() {
    assert_snapshot!(built(vec![
        ("1.5", dec(15, -1)),
        ("0.05", dec(5, -2)),
        ("25e2", dec(25, 2)),
        ("7e0", dec(7, 0)),
    ]), @r"
    1.5  =>  1.5
    0.05  =>  0.05
    25e2  =>  25 \cdot 10^{2}
    7e0  =>  7 \cdot 10^{0}
    ");
}

#[test]
fn t5_scientific_decimal_as_base_or_factor() {
    // `25 \cdot 10^{2}` is a product: parenthesised as a power base, `!` operand or later factor
    assert_snapshot!(built(vec![
        ("25e2^2", pow(dec(25, 2), int(2))),
        ("25e2!", fact(dec(25, 2))),
        ("x*25e2", mul(vec![x(), dec(25, 2)])),
    ]), @r"
    25e2^2  =>  (25 \cdot 10^{2})^{2}
    25e2!  =>  (25 \cdot 10^{2})!
    x*25e2  =>  x (25 \cdot 10^{2})
    ");
}

// ---- Products ----

#[test]
fn t6_products() {
    assert_snapshot!(table(&[
        "2*x*y",
        "2*3",
        "x*2",
        "x*2^x",
        "-2*x^2",
        "(a + b)*(c + d)",
        "pi*r^2",
        "sin(x)*cos(x)",
        "n!*k",
        "1.5*x",
        "x*1.5",
        "x*(1/3)",
        "2*(1/3)",
    ]), @r"
    2*x*y  =>  2 x y
    2*3  =>  2 \cdot 3
    x*2  =>  x \cdot 2
    x*2^x  =>  x \cdot 2^{x}
    -2*x^2  =>  -2 x^{2}
    (a + b)*(c + d)  =>  (a + b) (c + d)
    pi*r^2  =>  \pi r^{2}
    sin(x)*cos(x)  =>  \sin(x) \cos(x)
    n!*k  =>  n! k
    1.5*x  =>  1.5 x
    x*1.5  =>  x \cdot 1.5
    x*(1/3)  =>  x \frac{1}{3}
    2*(1/3)  =>  2 \cdot \frac{1}{3}
    ");
}

#[test]
fn t6_negative_factor_after_the_first() {
    assert_snapshot!(built(vec![
        ("x*(-2)", mul(vec![x(), neg(int(2))])),
        ("x*(-y)", mul(vec![x(), neg(sym("y"))])),
    ]), @r"
    x*(-2)  =>  x \cdot (-2)
    x*(-y)  =>  x \cdot (-y)
    ");
}

// ---- Powers and factorials ----

#[test]
fn t7_powers() {
    assert_snapshot!(table(&[
        "x^2",
        "(x + 1)^2",
        "(-x)^2",
        "(-2)^x",
        "(2*x)^2",
        "(x^2)^3",
        "sin(x)^2",
        "f(x)^2",
        "1.5^2",
        "x^-1",
        "x^(a + 1)",
        "x^(a - b)",
        "x_1^2",
        "v_max^2",
        "(x_1 + 1)^2",
    ]), @r"
    x^2  =>  x^{2}
    (x + 1)^2  =>  (x + 1)^{2}
    (-x)^2  =>  (-x)^{2}
    (-2)^x  =>  (-2)^{x}
    (2*x)^2  =>  (2 x)^{2}
    (x^2)^3  =>  (x^{2})^{3}
    sin(x)^2  =>  \sin(x)^{2}
    f(x)^2  =>  f(x)^{2}
    1.5^2  =>  1.5^{2}
    x^-1  =>  x^{-1}
    x^(a + 1)  =>  x^{a + 1}
    x^(a - b)  =>  x^{a - b}
    x_1^2  =>  {x_{1}}^{2}
    v_max^2  =>  {v_{\mathrm{max}}}^{2}
    (x_1 + 1)^2  =>  (x_{1} + 1)^{2}
    ");
}

#[test]
fn t7_factorials() {
    assert_snapshot!(table(&["n!", "(n + 1)!", "(2*n)!", "(x^2)!", "f(x)!", "x_1!"]), @r"
    n!  =>  n!
    (n + 1)!  =>  (n + 1)!
    (2*n)!  =>  (2 n)!
    (x^2)!  =>  (x^{2})!
    f(x)!  =>  f(x)!
    x_1!  =>  x_{1}!
    ");
}

// ---- Relations ----

#[test]
fn t8_relations() {
    let rel = |head: Head| node(head, vec![x(), int(1)]);
    assert_snapshot!(built(vec![
        ("=", rel(Head::Eq)),
        ("/=", rel(Head::Ne)),
        ("<", rel(Head::Lt)),
        ("<=", rel(Head::Le)),
        (">", rel(Head::Gt)),
        (">=", rel(Head::Ge)),
    ]), @r"
    =  =>  x = 1
    /=  =>  x \neq 1
    <  =>  x < 1
    <=  =>  x \le 1
    >  =>  x > 1
    >=  =>  x \ge 1
    ");
}

// ---- Built-in and engine functions ----

#[test]
fn t9_operator_names() {
    assert_snapshot!(table(&[
        "sin(x)",
        "sin(x + 1)",
        "cos(x)",
        "tanh(x)",
        "exp(x)",
        "ln(x)",
        "log(x)",
        "max(a, b, c)",
        "gcd(a, b)",
        "asin(x)",
        "acos(x)",
        "atan(x)",
        "acot(x)",
        "asinh(x)",
        "erf(x)",
        "sign(x)",
        "lcm(a, b)",
    ]), @r"
    sin(x)  =>  \sin(x)
    sin(x + 1)  =>  \sin(x + 1)
    cos(x)  =>  \cos(x)
    tanh(x)  =>  \tanh(x)
    exp(x)  =>  \exp(x)
    ln(x)  =>  \ln(x)
    log(x)  =>  \log(x)
    max(a, b, c)  =>  \max(a, b, c)
    gcd(a, b)  =>  \gcd(a, b)
    asin(x)  =>  \arcsin(x)
    acos(x)  =>  \arccos(x)
    atan(x)  =>  \arctan(x)
    acot(x)  =>  \operatorname{acot}(x)
    asinh(x)  =>  \operatorname{asinh}(x)
    erf(x)  =>  \operatorname{erf}(x)
    sign(x)  =>  \operatorname{sign}(x)
    lcm(a, b)  =>  \operatorname{lcm}(a, b)
    ");
}

#[test]
fn t9_special_forms() {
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
        "mod(a, b) + 1",
        "2*mod(a, b)",
        "mod(a, b)^2",
    ]), @r"
    sqrt(x + 1)  =>  \sqrt{x + 1}
    abs(x)  =>  \left|x\right|
    abs(x)^2  =>  \left|x\right|^{2}
    floor(x)  =>  \lfloor x \rfloor
    ceil(x/2)  =>  \lceil \frac{x}{2} \rceil
    log(x, 2)  =>  \log_{2}(x)
    comb(n, k)  =>  \binom{n}{k}
    gamma(x)  =>  \Gamma(x)
    mod(a, b)  =>  a \bmod b
    mod(a, b) + 1  =>  a \bmod b + 1
    2*mod(a, b)  =>  2 (a \bmod b)
    mod(a, b)^2  =>  (a \bmod b)^{2}
    ");
}

#[test]
fn t9_engine_functions_and_opaque_nodes() {
    assert_snapshot!(built(vec![
        ("RootOf", func("RootOf", vec![x(), int(1)])),
        ("Opaque", node(Head::Opaque("Unknown".into()), vec![x()])),
    ]), @r"
    RootOf  =>  \operatorname{RootOf}(x, 1)
    Opaque  =>  \operatorname{Unknown}(x)
    ");
}

// ---- Calculus ----

#[test]
fn t10_calculus() {
    assert_snapshot!(table(&[
        "diff(x^2, x)",
        "diff(f(x), x, 2)",
        "diff(x + 1, x)",
        "diff(rate^2, rate)",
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
    ]), @r"
    diff(x^2, x)  =>  \frac{d}{dx} x^{2}
    diff(f(x), x, 2)  =>  \frac{d^{2}}{dx^{2}} f(x)
    diff(x + 1, x)  =>  \frac{d}{dx} (x + 1)
    diff(rate^2, rate)  =>  \frac{d}{d\mathrm{rate}} \mathrm{rate}^{2}
    int(x^2, x)  =>  \int x^{2} \, dx
    int(x^2, x, 0, 1)  =>  \int_{0}^{1} x^{2} \, dx
    int(x + 1, x)  =>  \int (x + 1) \, dx
    2*int(x, x)  =>  2 \int x \, dx
    sum(k^2, k, 1, n)  =>  \sum_{k=1}^{n} k^{2}
    prod(k, k, 1, n)  =>  \prod_{k=1}^{n} k
    lim(sin(x)/x, x, 0)  =>  \lim_{x \to 0} \frac{\sin(x)}{x}
    lim(1/x, x, 0, left)  =>  \lim_{x \to 0^{-}} \frac{1}{x}
    lim(1/x, x, 0, right)  =>  \lim_{x \to 0^{+}} \frac{1}{x}
    lim(f(x), x, inf)  =>  \lim_{x \to \infty} f(x)
    taylor(sin(x), x, 0, 5)  =>  \operatorname{taylor}(\sin(x), x, 0, 5)
    ");
}

// ---- Vectors and matrices ----

#[test]
fn t11_vectors_and_matrices() {
    assert_snapshot!(table(&[
        "[1, 2, 3]",
        "[x + 1, y]",
        "[[1, 2], [3, 4]]",
        "[[x]]",
    ]), @r"
    [1, 2, 3]  =>  [1, 2, 3]
    [x + 1, y]  =>  [x + 1, y]
    [[1, 2], [3, 4]]  =>  \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}
    [[x]]  =>  \begin{pmatrix} x \end{pmatrix}
    ");
}

// ---- Nested groups show their parentheses ----

#[test]
fn c7_nested_groups() {
    let (a, b, c) = (sym("a"), sym("b"), sym("c"));
    assert_snapshot!(built(vec![
        ("2 + 3 + (x + 1)", add(vec![int(2), int(3), add(vec![x(), int(1)])])),
        ("(x + 1) + 2", add(vec![add(vec![x(), int(1)]), int(2)])),
        ("a*(b*c)", mul(vec![a.clone(), mul(vec![b.clone(), c.clone()])])),
        ("(a*b)*c", mul(vec![mul(vec![a, b]), c])),
    ]), @r"
    2 + 3 + (x + 1)  =>  2 + 3 + (x + 1)
    (x + 1) + 2  =>  (x + 1) + 2
    a*(b*c)  =>  a (b c)
    (a*b)*c  =>  (a b) c
    ");
}

#[test]
fn an_equation_in_a_list_or_as_the_equation_of_solve_is_not_parenthesized() {
    let latex = |input: &str| {
        print_latex(&parse_canonical(input).unwrap_or_else(|e| panic!("{input:?}: {e}")))
    };
    assert_eq!(latex("[x = 1, y = 2]"), "[x = 1, y = 2]");
    assert_eq!(latex("solve(x = 1, x)"), r"\operatorname{solve}(x = 1, x)");
    assert_eq!(
        latex("solve([x + y = 3, x - y = 1], [x, y])"),
        r"\operatorname{solve}([x + y = 3, x - y = 1], [x, y])"
    );
    // Any other call keeps the parentheses around an equation argument.
    let call_with_equation = call("f", vec![eq(sym("x"), int(1))]);
    assert_eq!(print_latex(&call_with_equation), r"f((x = 1))");
}

#[test]
fn a_ragged_list_prints_every_item() {
    let list = parse_canonical("[[1, 2], [3]]").expect("a list");
    let latex = print_latex(&list);
    for item in ["1", "2", "3"] {
        assert!(latex.contains(item), "{latex}");
    }
}

#[test]
fn a_function_name_has_its_subscripts() {
    assert_snapshot!(table(&[
        "Z_rlc(R, L)", "angle_between(u, v)", "f_1(x)^2", "phi(x)", "Z_rlc(w) := w",
    ]), @r"
    Z_rlc(R, L)  =>  Z_{\mathrm{rlc}}(R, L)
    angle_between(u, v)  =>  \operatorname{angle}_{\mathrm{between}}(u, v)
    f_1(x)^2  =>  f_{1}(x)^{2}
    phi(x)  =>  \phi(x)
    Z_rlc(w) := w  =>  Z_{\mathrm{rlc}}(w) := w
    ");
}
