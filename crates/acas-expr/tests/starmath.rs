//! StarMath, the formula language of LibreOffice Math. Each test is an inline snapshot of a
//! table: canonical input on the left, StarMath on the right. Trees the canonical form cannot
//! write directly are built by hand.

use acas_expr::build::*;
use acas_expr::{
    Decimal, Expr, Head, NumberStyle, parse_canonical, print_starmath, print_starmath_in,
};
use insta::assert_snapshot;
use num_bigint::BigInt;
use num_rational::BigRational;

/// One line per input: `input  =>  starmath`.
fn table(inputs: &[&str]) -> String {
    inputs
        .iter()
        .map(|i| {
            let e = parse_canonical(i).unwrap_or_else(|e| panic!("parse_canonical({i:?}): {e}"));
            format!("{i}  =>  {}", print_starmath(&e))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Like [`table`], for hand-built trees with a label.
fn built(cases: Vec<(&str, Expr)>) -> String {
    cases
        .into_iter()
        .map(|(label, e)| format!("{label}  =>  {}", print_starmath(&e)))
        .collect::<Vec<_>>()
        .join("\n")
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

#[test]
fn names() {
    assert_snapshot!(table(&[
        "x", "alpha", "gamma", "omicron", "pi", "inf", "rate", "in", "x2", "x_2", "v_max",
        "a_b_c", "x_alpha", "f(x)", "f(x, y)", "area(r)",
    ]), @r#"
    x  =>  x
    alpha  =>  α
    gamma  =>  γ
    omicron  =>  ο
    pi  =>  π
    inf  =>  infinity
    rate  =>  "rate"
    in  =>  "in"
    x2  =>  "x2"
    x_2  =>  x_{2}
    v_max  =>  v_{"max"}
    a_b_c  =>  a_{b_{c}}
    x_alpha  =>  x_{α}
    f(x)  =>  f left ( x right )
    f(x, y)  =>  f left ( x , y right )
    area(r)  =>  "area" left ( r right )
    "#);
}

#[test]
fn fractions_are_inline_inside_exponents() {
    assert_snapshot!(table(&[
        "1/2", "(x + 1)/(x - 1)", "a/b/c", "x^(1/2)", "x^((a + 1)/2)", "x^(a/b*c)",
        "a*(1/x + 1)",
    ]), @r"
    1/2  =>  {1} over {2}
    (x + 1)/(x - 1)  =>  {x + 1} over {x - 1}
    a/b/c  =>  {{a} over {b}} over {c}
    x^(1/2)  =>  x^{1 / 2}
    x^((a + 1)/2)  =>  x^{left ( a + 1 right ) / 2}
    x^(a/b*c)  =>  x^{left ( a / b right ) c}
    a*(1/x + 1)  =>  a left ( {1} over {x} + 1 right )
    ");
    assert_snapshot!(built(vec![
        ("1/3", rational(1, 3)),
        ("x^(1/3)", pow(sym("x"), rational(1, 3))),
    ]), @r"
    1/3  =>  {1} over {3}
    x^(1/3)  =>  x^{1 / 3}
    ");
}

#[test]
fn sums_signs_and_products() {
    assert_snapshot!(table(&[
        "x + 1", "a - b + c", "-x", "-(x + 1)", "a - (b + c)", "2*x*y", "2*3", "x*2",
        "(a + b)*(c + d)", "sin(x)*cos(x)",
    ]), @r"
    x + 1  =>  x + 1
    a - b + c  =>  a - b + c
    -x  =>  - x
    -(x + 1)  =>  - left ( x + 1 right )
    a - (b + c)  =>  a - left ( b + c right )
    2*x*y  =>  2 x y
    2*3  =>  2 cdot 3
    x*2  =>  x cdot 2
    (a + b)*(c + d)  =>  left ( a + b right ) left ( c + d right )
    sin(x)*cos(x)  =>  sin left ( x right ) cos left ( x right )
    ");
    assert_snapshot!(built(vec![
        ("x*(-2)", mul(vec![sym("x"), neg(int(2))])),
        ("1.5", dec(15, -1)),
        ("25e2", dec(25, 2)),
        ("25e2^2", pow(dec(25, 2), int(2))),
    ]), @r"
    x*(-2)  =>  x cdot left ( - 2 right )
    1.5  =>  1.5
    25e2  =>  25 cdot 10^{2}
    25e2^2  =>  left ( 25 cdot 10^{2} right )^{2}
    ");
}

#[test]
fn powers_and_factorials() {
    assert_snapshot!(table(&[
        "x^2", "(x + 1)^2", "(-2)^x", "(x^2)^3", "x_1^2", "sin(x)^2", "f(x)^2", "n!",
        "(n + 1)!", "n!^2", "n!!",
    ]), @r#"
    x^2  =>  x^{2}
    (x + 1)^2  =>  left ( x + 1 right )^{2}
    (-2)^x  =>  left ( - 2 right )^{x}
    (x^2)^3  =>  left ( x^{2} right )^{3}
    x_1^2  =>  {x_{1}}^{2}
    sin(x)^2  =>  {sin left ( x right )}^{2}
    f(x)^2  =>  {f left ( x right )}^{2}
    n!  =>  fact{n}
    (n + 1)!  =>  fact{left ( n + 1 right )}
    n!^2  =>  left ( fact{n} right )^{2}
    n!!  =>  {n} "!!"
    "#);
}

#[test]
fn relations_conditions_and_definitions() {
    let rel = |head: Head| node(head, vec![sym("x"), int(1)]);
    assert_snapshot!(built(vec![
        ("=", rel(Head::Eq)),
        ("/=", rel(Head::Ne)),
        ("<", rel(Head::Lt)),
        ("<=", rel(Head::Le)),
        (">", rel(Head::Gt)),
        (">=", rel(Head::Ge)),
    ]), @r"
    =  =>  x = 1
    /=  =>  x <> 1
    <  =>  x < 1
    <=  =>  x <= 1
    >  =>  x > 1
    >=  =>  x >= 1
    ");
    assert_snapshot!(table(&[
        "0 < x <= 3", "x > 0 and x < 1", "x < 0 or x > 1", "a := 3", "f(x) := x^2",
    ]), @r"
    0 < x <= 3  =>  0 < x <= 3
    x > 0 and x < 1  =>  x > 0 and x < 1
    x < 0 or x > 1  =>  x < 0 or x > 1
    a := 3  =>  a ≔ 3
    f(x) := x^2  =>  f left ( x right ) ≔ x^{2}
    ");
}

#[test]
fn functions() {
    assert_snapshot!(table(&[
        "sin(x)", "tanh(x)", "ln(x)", "exp(x)", "asin(x)", "atan(x)", "max(a, b)", "gcd(a, b)",
        "erf(x)", "re(z)",
    ]), @r#"
    sin(x)  =>  sin left ( x right )
    tanh(x)  =>  tanh left ( x right )
    ln(x)  =>  ln left ( x right )
    exp(x)  =>  exp left ( x right )
    asin(x)  =>  arcsin left ( x right )
    atan(x)  =>  arctan left ( x right )
    max(a, b)  =>  func max left ( a , b right )
    gcd(a, b)  =>  func gcd left ( a , b right )
    erf(x)  =>  "erf" left ( x right )
    re(z)  =>  "Re" left ( z right )
    "#);
    assert_snapshot!(table(&[
        "sqrt(x + 1)", "abs(x)", "floor(x)", "ceil(x)", "log(x, 2)", "comb(n, k)", "gamma(x)",
        "mod(a, b)", "2*mod(a, b)", "conj(z)",
    ]), @r#"
    sqrt(x + 1)  =>  sqrt{x + 1}
    abs(x)  =>  abs{x}
    floor(x)  =>  left lfloor x right rfloor
    ceil(x)  =>  left lceil x right rceil
    log(x, 2)  =>  log_{2} left ( x right )
    comb(n, k)  =>  left ( binom{n}{k} right )
    gamma(x)  =>  Γ left ( x right )
    mod(a, b)  =>  a "mod" b
    2*mod(a, b)  =>  2 left ( a "mod" b right )
    conj(z)  =>  overline{z}
    "#);
    assert_snapshot!(built(vec![
        ("BesselJ", func("BesselJ", vec![sym("n"), sym("z")])),
        ("LambertW", func("LambertW", vec![sym("z"), neg(int(1))])),
    ]), @r"
    BesselJ  =>  J_{n} left ( z right )
    LambertW  =>  W_{- 1} left ( z right )
    ");
}

#[test]
fn calculus() {
    assert_snapshot!(table(&[
        "diff(x^2, x)", "diff(f(x), x, 2)", "int(x^2, x)", "int(x + 1, x, 0, 1)",
        "sum(k^2, k, 1, n)", "prod(k, k, 1, n)", "lim(1/x, x, 0)", "lim(1/x, x, 0, left)",
        "lim(1/x, x, 0, right)", "taylor(sin(x), x, 0, 5)", "solve(x = 1, x)",
    ]), @r#"
    diff(x^2, x)  =>  {d} over {d x} x^{2}
    diff(f(x), x, 2)  =>  {d^{2}} over {d x^{2}} f left ( x right )
    int(x^2, x)  =>  int {x^{2} ` d x}
    int(x + 1, x, 0, 1)  =>  int from{0} to{1} {left ( x + 1 right ) ` d x}
    sum(k^2, k, 1, n)  =>  sum from{k = 1} to{n} {k^{2}}
    prod(k, k, 1, n)  =>  prod from{k = 1} to{n} {k}
    lim(1/x, x, 0)  =>  lim from{x toward 0} {{1} over {x}}
    lim(1/x, x, 0, left)  =>  lim from{x toward {0}^{"-"}} {{1} over {x}}
    lim(1/x, x, 0, right)  =>  lim from{x toward {0}^{"+"}} {{1} over {x}}
    taylor(sin(x), x, 0, 5)  =>  "taylor" left ( sin left ( x right ) , x , 0 , 5 right )
    solve(x = 1, x)  =>  "solve" left ( x = 1 , x right )
    "#);
}

#[test]
fn lists_matrices_and_piecewise() {
    assert_snapshot!(table(&[
        "[1, 2, 3]", "[[1, 2], [3, 4]]", "transpose(A)", "piecewise(-x, x < 0, x)",
    ]), @r#"
    [1, 2, 3]  =>  left [ 1 , 2 , 3 right ]
    [[1, 2], [3, 4]]  =>  left ( matrix{1 # 2 ## 3 # 4} right )
    transpose(A)  =>  A^{"T"}
    piecewise(-x, x < 0, x)  =>  left lbrace matrix{alignl {- x} # alignl {"if " x < 0} ## alignl {x} # alignl {"otherwise"}} right none
    "#);
}

#[test]
fn numbers_follow_the_output_base() {
    let e = parse_canonical("x^2 + 31").expect("parses");
    assert_eq!(
        print_starmath_in(&e, &NumberStyle::new(16, 10)),
        r#"x^{2} + "1F""#
    );
}

#[test]
fn declarations() {
    assert_snapshot!(table(&[
        "x :∈ Real", "x :∈ Real (0, inf)", "n :∈ Integer [0, 5)", "x :∈ Real (-inf, 0]",
    ]), @r"
    x :∈ Real  =>  x : in setR
    x :∈ Real (0, inf)  =>  x : in setR ~ left ( 0 , infinity right )
    n :∈ Integer [0, 5)  =>  n : in setZ ~ left [ 0 , 5 right )
    x :∈ Real (-inf, 0]  =>  x : in setR ~ left ( - infinity , 0 right ]
    ");
}

#[test]
fn a_trailing_degree_unit_is_the_degree_sign() {
    assert_snapshot!(table(&["30*deg", "2*x*deg", "sin(30*deg)"]), @r"
    30*deg  =>  30°
    2*x*deg  =>  2 x°
    sin(30*deg)  =>  sin left ( 30° right )
    ");
}

#[test]
fn a_quoted_number_still_counts_as_a_number_in_a_product() {
    let e = parse_canonical("x*31").expect("parses");
    assert_eq!(
        print_starmath_in(&e, &NumberStyle::new(16, 10)),
        r#"x cdot "1F""#
    );
}

#[test]
fn a_function_name_has_its_subscripts() {
    assert_snapshot!(table(&[
        "Z_rlc(R, L)", "angle_between(u, v)", "f_1(x)^2", "Z_rlc(w) := w",
    ]), @r#"
    Z_rlc(R, L)  =>  Z_{"rlc"} left ( R , L right )
    angle_between(u, v)  =>  "angle"_{"between"} left ( u , v right )
    f_1(x)^2  =>  {f_{1} left ( x right )}^{2}
    Z_rlc(w) := w  =>  Z_{"rlc"} left ( w right ) ≔ w
    "#);
}
