//! Canonical text: layout examples, the
//! canonical parse context, nested groups, engine-only nodes, and the round-trip property over
//! generated parser-shaped trees, with and without nested groups.

use acas_expr::build::*;
use acas_expr::parser::ParseContext;
use acas_expr::{
    Decimal, Expr, Head, Name, ParseErrorKind, is_normal_form, parse_canonical, print_canonical,
};
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;
use proptest::strategy::ValueTree;

mod common;
use common::generate::{grouped, top};
use common::parse_ok;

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

// ---- Layout ----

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
    check(add(vec![a(), mul(vec![neg(int(2)), x()])]), "a + (-2*x)");
    check(add(vec![a(), neg(neg(b()))]), "a - (-b)");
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
    check(fact(fact(sym("n"))), "(n!)!");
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
    // `gamma` without `(` is the Greek variable, also in canonical text
    check(sym("gamma"), "gamma");
    check(func("gamma", vec![x()]), "gamma(x)");
    check(sym("x_1"), "x_1");
    check(mul(vec![int(2), sym("pi")]), "2*pi");
}

#[test]
fn a_huge_exponent_prints_compactly_on_both_signs() {
    // Past the positional cap a decimal-point form would pad |exp10| zeros into a huge
    // string, so both signs print as `{mantissa}e{exp10}` — the form a positive exponent
    // already had. These decimals cannot come from the lexer, only from a built tree.
    assert_eq!(print_canonical(&dec(1, -1_001)), "1e-1001");
    assert_eq!(print_canonical(&dec(1, 1_000_000_000)), "1e1000000000");
    assert_eq!(print_canonical(&dec(1, -1_000_000_000)), "1e-1000000000");
    assert_eq!(
        print_canonical(&dec(150, -1_000_000_000)),
        "150e-1000000000"
    );
    assert_eq!(print_canonical(&dec(-1, i32::MIN)), "-1e-2147483648");
    // At the cap the decimal-point form is still written; ordinary decimals never move.
    let at_cap = print_canonical(&dec(1, -1_000));
    assert_eq!(
        (
            at_cap.len(),
            at_cap.starts_with("0."),
            at_cap.ends_with('1')
        ),
        (1_002, true, true)
    );
    assert_eq!(print_canonical(&dec(5, -1)), "0.5");
    assert_eq!(print_canonical(&dec(125, -2)), "1.25");
    assert_eq!(print_canonical(&dec(25, -4)), "0.0025");
}

// ---- The canonical context ----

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

// ---- Nested groups ----

#[test]
fn c7_nested_sum_stays_nested() {
    check(
        add(vec![int(2), int(3), add(vec![x(), int(1)])]),
        "2 + 3 + (x + 1)",
    );
    check(add(vec![add(vec![x(), int(1)]), int(2)]), "(x + 1) + 2");
    check(add(vec![a(), add(vec![neg(b()), c()])]), "a + (-b + c)");
    check(
        add(vec![a(), add(vec![b(), add(vec![c(), x()])])]),
        "a + (b + (c + x))",
    );
}

#[test]
fn c7_nested_product_stays_nested() {
    check(mul(vec![a(), mul(vec![b(), c()])]), "a*(b*c)");
    check(mul(vec![mul(vec![a(), b()]), c()]), "(a*b)*c");
    check(mul(vec![mul(vec![neg(int(2)), x()]), sym("y")]), "(-2*x)*y");
    check(mul(vec![mul(vec![div(a(), b()), c()]), x()]), "(a/b*c)*x");
}

#[test]
fn c7_printer_brackets_a_leading_product() {
    // the first factor is written at product level; a same-head group still needs parentheses
    let leading = mul(vec![mul(vec![a(), b()]), c()]);
    assert_eq!(print_canonical(&leading), "(a*b)*c");
    let flat = mul(vec![div(a(), b()), c()]);
    assert_eq!(print_canonical(&flat), "a/b*c");
}

#[test]
fn c7_a_negated_sum_is_already_normal_form() {
    // `a - (b + c)` is `Add[a, Neg(Add[b, c])]`: the inner sum is under a `Neg`, not a group
    check(add(vec![a(), neg(add(vec![b(), c()]))]), "a - (b + c)");
}

#[test]
fn c7_extra_parentheses_make_one_group() {
    let grouped = add(vec![a(), add(vec![b(), c()])]);
    assert_eq!(parse_canonical("a + ((b + c))"), Ok(grouped));
    assert_eq!(parse_canonical("((a + b))"), Ok(add(vec![a(), b()])));
}

#[test]
fn c7_typed_input_still_flattens() {
    let ctx = ParseContext::default();
    assert_eq!(
        parse_ok("2 + 3 + (x + 1)", &ctx),
        add(vec![int(2), int(3), x(), int(1)])
    );
    assert_eq!(parse_ok("(a*b)*c", &ctx), mul(vec![a(), b(), c()]));
    assert_eq!(parse_ok("a*(b*c)", &ctx), mul(vec![a(), b(), c()]));
}

// ---- Engine-only nodes ----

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

// ---- Round trip over parser-shaped trees ----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10_000))]

    #[test]
    fn c3_round_trip(e in top()) {
        prop_assume!(is_normal_form(&e), "generator produced a non-normal tree");
        let text = print_canonical(&e);
        prop_assert_eq!(parse_canonical(&text), Ok(e), "text: {}", text);
    }

    #[test]
    fn c7_round_trip_with_nested_groups(e in grouped()) {
        let text = print_canonical(&e);
        prop_assert_eq!(parse_canonical(&text), Ok(e), "text: {}", text);
    }
}

#[test]
fn grouped_generator_produces_nested_groups() {
    // guards the generator: the round-trip property must see same-head groups, not only flat trees
    let mut runner = proptest::test_runner::TestRunner::default();
    let nested = (0..500)
        .map(|_| grouped().new_tree(&mut runner).expect("tree").current())
        .filter(|tree| !is_normal_form(tree))
        .count();
    assert!(
        nested > 100,
        "only {nested} of 500 trees have a nested group"
    );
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
