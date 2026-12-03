//! Canonical text (input-syntax.md C1–C6; implementation-plan P1.9): layout examples, the
//! canonical parse context, engine-only nodes, and the round-trip property over generated
//! parser-shaped trees.

use acas_expr::build::*;
use acas_expr::{
    Decimal, Expr, Head, Name, ParseErrorKind, is_normal_form, parse_canonical, print_canonical,
};
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;
use proptest::strategy::ValueTree;

fn x() -> Expr {
    sym("x")
}
fn a() -> Expr {
    sym("a")
}
fn b() -> Expr {
    sym("b")
}
fn c() -> Expr {
    sym("c")
}

/// Prints `expr`, checks the text, and checks that it reads back as `expr`.
fn check(expr: Expr, text: &str) {
    assert_eq!(print_canonical(&expr), text);
    assert_eq!(parse_canonical(text), Ok(expr), "{text}");
}

fn dec(mantissa: i64, exp10: i32) -> Expr {
    Expr::Decimal(Decimal {
        mantissa: BigInt::from(mantissa),
        exp10,
    })
}

// ---- C5: layout ----

#[test]
fn c5_doc_examples() {
    check(div(mul(vec![int(2), x(), sym("y")]), int(3)), "2*x*y/3");
    check(
        eq(
            add(vec![
                div(mul(vec![int(2), x(), sym("y")]), int(3)),
                pow(func("sin", vec![x()]), int(2)),
                neg(int(1)),
            ]),
            int(0),
        ),
        "2*x*y/3 + sin(x)^2 - 1 = 0",
    );
    check(vector(vec![int(1), int(2)]), "[1, 2]");
    check(
        define(call("f", vec![x(), sym("y")]), mul(vec![x(), sym("y")])),
        "f(x, y) := x*y",
    );
    check(div(a(), add(vec![b(), c()])), "a/(b + c)");
    check(pow(x(), neg(int(2))), "x^-2");
}

#[test]
fn c5_signs() {
    check(add(vec![neg(a()), b()]), "-a + b");
    check(add(vec![a(), neg(mul(vec![int(2), x()]))]), "a - 2*x");
    check(add(vec![a(), mul(vec![neg(int(2)), x()])]), "a + -2*x");
    check(add(vec![a(), neg(neg(b()))]), "a - -b");
    check(add(vec![a(), neg(add(vec![b(), c()]))]), "a - (b + c)");
    check(mul(vec![neg(int(2)), pow(x(), int(2))]), "-2*x^2");
    check(neg(pow(x(), int(2))), "-x^2");
    check(neg(mul(vec![int(2), x()])), "-(2*x)");
    check(neg(add(vec![a(), b()])), "-(a + b)");
    check(neg(div(a(), b())), "-(a/b)");
    check(mul(vec![a(), neg(b())]), "a*(-b)");
    check(div(a(), neg(b())), "a/(-b)");
    check(div(neg(a()), b()), "-a/b");
    check(pow(neg(x()), int(2)), "(-x)^2");
}

#[test]
fn c5_products_and_quotients() {
    check(mul(vec![int(2), add(vec![x(), int(1)])]), "2*(x + 1)");
    check(mul(vec![div(a(), b()), c()]), "a/b*c");
    check(mul(vec![a(), div(b(), c())]), "a*(b/c)");
    check(div(div(a(), b()), c()), "a/b/c");
    check(div(a(), div(b(), c())), "a/(b/c)");
    check(div(a(), mul(vec![b(), c()])), "a/(b*c)");
    check(div(mul(vec![a(), b()]), c()), "a*b/c");
}

#[test]
fn c5_powers_and_factorials() {
    check(pow(a(), pow(b(), c())), "a^b^c");
    check(pow(pow(a(), b()), c()), "(a^b)^c");
    check(pow(a(), add(vec![b(), c()])), "a^(b + c)");
    check(pow(a(), mul(vec![b(), c()])), "a^(b*c)");
    check(fact(sym("n")), "n!");
    check(fact(fact(sym("n"))), "n!!");
    check(fact(add(vec![sym("n"), int(1)])), "(n + 1)!");
    check(fact(pow(x(), int(2))), "(x^2)!");
    check(pow(fact(sym("n")), int(2)), "n!^2");
}

#[test]
fn c5_functions_and_calls() {
    check(func("sin", vec![x()]), "sin(x)");
    check(func("log", vec![x(), int(2)]), "log(x, 2)");
    check(call("f", vec![add(vec![x(), int(1)])]), "f(x + 1)");
    check(mul(vec![sym("f"), add(vec![x(), int(1)])]), "f*(x + 1)");
    check(
        node(Head::Diff, vec![pow(x(), int(2)), x(), int(1)]),
        "diff(x^2, x)",
    );
    check(
        node(Head::Diff, vec![pow(x(), int(2)), x(), int(2)]),
        "diff(x^2, x, 2)",
    );
    check(
        node(Head::Integral, vec![x(), x(), int(0), int(1)]),
        "int(x, x, 0, 1)",
    );
    check(
        node(
            Head::Limit,
            vec![div(int(1), x()), x(), int(0), sym("right")],
        ),
        "lim(1/x, x, 0, right)",
    );
    check(
        node(Head::Sum, vec![sym("k"), sym("k"), int(1), sym("n")]),
        "sum(k, k, 1, n)",
    );
}

#[test]
fn c5_relations_definitions_vectors() {
    check(node(Head::Le, vec![x(), int(1)]), "x <= 1");
    check(node(Head::Ge, vec![x(), int(1)]), "x >= 1");
    check(node(Head::Lt, vec![x(), int(1)]), "x < 1");
    check(node(Head::Ne, vec![x(), int(1)]), "x /= 1");
    check(define(a(), int(3)), "a := 3");
    check(define(sym("e2"), eq(x(), int(3))), "e2 := x = 3");
    check(
        matrix(vec![vec![int(1), int(2)], vec![int(3), int(4)]]),
        "[[1, 2], [3, 4]]",
    );
    check(pow(vector(vec![int(1), int(2)]), int(2)), "[1, 2]^2");
}

#[test]
fn c5_numbers_and_names() {
    check(int(0), "0");
    check(
        Expr::Int("123456789012345678901234567890".parse().expect("int")),
        "123456789012345678901234567890",
    );
    check(dec(150, -2), "1.50");
    check(dec(15, -4), "0.0015");
    check(dec(0, -1), "0.0");
    check(dec(2, 3), "2e3");
    check(dec(5, 0), "5e0");
    check(sym("alpha"), "alpha");
    // `gamma` without `(` is the Greek variable (F1), also in canonical text
    check(sym("gamma"), "gamma");
    check(func("gamma", vec![x()]), "gamma(x)");
    check(sym("x_1"), "x_1");
    check(mul(vec![int(2), sym("pi")]), "2*pi");
}

// ---- C2: the canonical context ----

#[test]
fn c2_every_name_paren_is_an_application() {
    assert_eq!(parse_canonical("f(x)"), Ok(call("f", vec![x()])));
    assert_eq!(
        parse_canonical("g(x, 1, y)"),
        Ok(call("g", vec![x(), int(1), sym("y")]))
    );
    assert_eq!(parse_canonical("sin(x)"), Ok(func("sin", vec![x()])));
}

#[test]
fn c2_word_mode_and_no_juxtaposition() {
    assert_eq!(parse_canonical("ab*c"), Ok(mul(vec![sym("ab"), c()])));
    let e = parse_canonical("2x").expect_err("juxtaposition");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 1..2);
    let e = parse_canonical("sin x").expect_err("no simple argument");
    assert_eq!(e.span.start, 0);
}

#[test]
fn c2_no_entries_or_guesses() {
    assert!(matches!(
        parse_canonical("#1").map_err(|e| e.kind),
        Err(ParseErrorKind::UnknownEntry(1))
    ));
    assert!(parse_canonical("x =").is_err());
}

// ---- C6: engine-only nodes ----

#[test]
fn c6_rational_prints_as_a_quotient() {
    let half = Expr::Rational(BigRational::new(BigInt::from(1), BigInt::from(2)));
    assert_eq!(print_canonical(&half), "1/2");
    assert_eq!(parse_canonical("1/2"), Ok(div(int(1), int(2))));
    assert_eq!(print_canonical(&pow(half.clone(), x())), "(1/2)^x");
    assert_eq!(print_canonical(&mul(vec![int(3), half])), "3*(1/2)");
}

#[test]
fn c6_engine_functions_print_as_calls() {
    let opaque = node(Head::Opaque("RootOf".into()), vec![x(), int(1)]);
    assert_eq!(print_canonical(&opaque), "RootOf(x, 1)");
    let engine_fn = node(Head::Fn(Name::new("RootOf")), vec![x()]);
    assert_eq!(print_canonical(&engine_fn), "RootOf(x)");
    assert_eq!(parse_canonical("RootOf(x)"), Ok(call("RootOf", vec![x()])));
}

// ---- C3: round trip over parser-shaped trees ----

const VARS: &[&str] = &[
    "x", "y", "a", "b", "n", "k", "alpha", "gamma", "x_1", "pi", "e", "i",
];
const USER_FUNCTIONS: &[&str] = &["f", "g", "h_2"];
const DEFINED: &[&str] = &["v", "c2", "total"];
const PARAMS: &[&str] = &["s", "t", "u"];

fn var() -> impl Strategy<Value = Expr> {
    proptest::sample::select(VARS).prop_map(sym)
}

fn leaf() -> impl Strategy<Value = Expr> {
    prop_oneof![
        (0u64..1000).prop_map(int),
        any::<u128>().prop_map(|n| Expr::Int(BigInt::from(n))),
        (0i64..100_000, -6i32..=6).prop_map(|(m, e)| dec(m, e)),
        var(),
    ]
}

/// Builds the n-ary `head` over `children`, splicing same-head children (normal form).
fn flat(head: Head, children: Vec<Expr>) -> Expr {
    let mut out = Vec::new();
    for child in children {
        match child {
            Expr::Node(h, grand) if h == head => out.extend(grand),
            other => out.push(other),
        }
    }
    node(head, out)
}

fn is_vector(e: &Expr) -> bool {
    matches!(e, Expr::Node(Head::Vector, _))
}

/// Builtin functions with the argument counts the parser accepts.
fn builtin(inner: BoxedStrategy<Expr>) -> impl Strategy<Value = Expr> {
    let one = proptest::sample::select(&["sqrt", "exp", "ln", "abs", "sin", "atan", "gamma"][..]);
    prop_oneof![
        (one, inner.clone()).prop_map(|(f, a)| func(f, vec![a])),
        proptest::collection::vec(inner.clone(), 1..=2).prop_map(|args| func("log", args)),
        proptest::collection::vec(inner.clone(), 2..=3).prop_map(|args| func("max", args)),
        proptest::collection::vec(inner, 2..=2).prop_map(|args| func("comb", args)),
    ]
}

fn calculus(inner: BoxedStrategy<Expr>) -> impl Strategy<Value = Expr> {
    let i = || inner.clone();
    prop_oneof![
        (i(), var(), i()).prop_map(|(f, v, n)| node(Head::Diff, vec![f, v, n])),
        (i(), var()).prop_map(|(f, v)| node(Head::Integral, vec![f, v])),
        (i(), var(), i(), i()).prop_map(|(f, v, a, b)| node(Head::Integral, vec![f, v, a, b])),
        (i(), var(), i()).prop_map(|(f, v, p)| node(Head::Limit, vec![f, v, p])),
        (
            i(),
            var(),
            i(),
            proptest::sample::select(&["left", "right"][..])
        )
            .prop_map(|(f, v, p, d)| node(Head::Limit, vec![f, v, p, sym(d)])),
        (i(), var(), i(), i()).prop_map(|(f, v, a, b)| node(Head::Sum, vec![f, v, a, b])),
        (i(), var(), i(), i()).prop_map(|(f, v, a, b)| node(Head::Product, vec![f, v, a, b])),
        (i(), var(), i(), i()).prop_map(|(f, v, p, n)| node(Head::Taylor, vec![f, v, p, n])),
    ]
}

/// Expressions without relations or definitions, shaped like parser output.
fn expr() -> impl Strategy<Value = Expr> {
    leaf().prop_recursive(4, 40, 4, |inner| {
        let i = || inner.clone();
        let item = inner.clone().prop_filter("not a vector", |e| !is_vector(e));
        prop_oneof![
            proptest::collection::vec(i(), 2..=4).prop_map(|cs| flat(Head::Add, cs)),
            proptest::collection::vec(i(), 2..=4).prop_map(|cs| flat(Head::Mul, cs)),
            i().prop_map(neg),
            (i(), i()).prop_map(|(a, b)| div(a, b)),
            (i(), i()).prop_map(|(a, b)| pow(a, b)),
            i().prop_map(fact),
            builtin(i().boxed()),
            (
                proptest::sample::select(USER_FUNCTIONS),
                proptest::collection::vec(i(), 1..=3)
            )
                .prop_map(|(f, args)| call(f, args)),
            proptest::collection::vec(item.clone(), 1..=3).prop_map(vector),
            (1usize..=3, 1usize..=3)
                .prop_flat_map(move |(r, c)| proptest::collection::vec(
                    proptest::collection::vec(item.clone(), c),
                    r
                ))
                .prop_map(matrix),
            calculus(i().boxed()),
        ]
    })
}

fn relation() -> impl Strategy<Value = Expr> {
    let heads =
        proptest::sample::select(&[Head::Eq, Head::Ne, Head::Lt, Head::Le, Head::Gt, Head::Ge][..]);
    (heads, expr(), expr()).prop_map(|(h, l, r)| node(h, vec![l, r]))
}

fn definition() -> impl Strategy<Value = Expr> {
    let target = prop_oneof![
        proptest::sample::select(DEFINED).prop_map(sym),
        (
            proptest::sample::select(USER_FUNCTIONS),
            proptest::sample::subsequence(PARAMS, 1..=3)
        )
            .prop_map(|(f, ps)| call(f, ps.into_iter().map(sym).collect())),
    ];
    (target, prop_oneof![expr(), relation()]).prop_map(|(t, rhs)| define(t, rhs))
}

fn top() -> impl Strategy<Value = Expr> {
    prop_oneof![6 => expr(), 2 => relation(), 1 => definition()]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10_000))]

    #[test]
    fn c3_round_trip(e in top()) {
        prop_assume!(is_normal_form(&e), "generator produced a non-normal tree");
        let text = print_canonical(&e);
        prop_assert_eq!(parse_canonical(&text), Ok(e), "text: {}", text);
    }
}

#[test]
fn generator_produces_normal_form() {
    // guards the generator: prop_assume above must not discard silently
    let mut runner = proptest::test_runner::TestRunner::default();
    for _ in 0..500 {
        let tree = top().new_tree(&mut runner).expect("tree").current();
        assert!(is_normal_form(&tree), "{tree:?}");
    }
}
