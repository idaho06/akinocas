//! Parser core with explicit operators (input-syntax.md §6, P1–P2; implementation-plan P1.3).
//! Word mode throughout; no implicit multiplication yet.

use acas_expr::build::*;
use acas_expr::lexer::LexErrorKind;
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::{Expr, Head, ParseError, ParseErrorKind, is_normal_form};

fn ctx() -> ParseContext {
    ParseContext {
        input_mode: InputMode::Word,
        ..Default::default()
    }
}

/// Parses in word mode, and checks the result is in normal form.
fn p(input: &str) -> Expr {
    let e = parse(input, &ctx()).unwrap_or_else(|err| panic!("parse({input:?}) failed: {err}"));
    assert!(
        is_normal_form(&e),
        "parse({input:?}) not in normal form: {e:?}"
    );
    e
}

fn err(input: &str) -> ParseError {
    match parse(input, &ctx()) {
        Ok(e) => panic!("parse({input:?}) should fail, got {e:?}"),
        Err(e) => e,
    }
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
fn x() -> Expr {
    sym("x")
}

// ---- atoms and parentheses ----

#[test]
fn atoms() {
    assert_eq!(p("42"), int(42));
    assert_eq!(p("1.5"), dec(15, -1));
    assert_eq!(p("2e3"), dec(2, 3));
    assert_eq!(p("x"), x());
    assert_eq!(p("rate"), sym("rate"));
    assert_eq!(p("α"), sym("alpha")); // N6a
}

#[test]
fn parentheses_vanish() {
    assert_eq!(p("(x)"), x());
    assert_eq!(p("((x))"), x());
    assert_eq!(p(" ( 1 ) "), int(1));
}

// ---- level 3: + and - (left), flat sums, subtraction as Neg terms ----

#[test]
fn sums_are_flat() {
    assert_eq!(p("a+b"), add(vec![a(), b()]));
    assert_eq!(p("a+b+c"), add(vec![a(), b(), c()]));
    assert_eq!(p("(a+b)+c"), add(vec![a(), b(), c()]));
    assert_eq!(p("a+(b+c)"), add(vec![a(), b(), c()]));
}

#[test]
fn subtraction_is_a_negated_term() {
    assert_eq!(p("a-b"), add(vec![a(), neg(b())]));
    assert_eq!(p("a-b+c"), add(vec![a(), neg(b()), c()]));
    assert_eq!(p("a-b-c"), add(vec![a(), neg(b()), neg(c())]));
    assert_eq!(p("a−b"), add(vec![a(), neg(b())])); // Unicode minus
}

#[test]
fn subtracting_a_sum_keeps_it_together() {
    assert_eq!(p("a-(b+c)"), add(vec![a(), neg(add(vec![b(), c()]))]));
}

#[test]
fn subtracting_a_product() {
    // a - 2*x = Add[a, Neg(Mul[2, x])]
    assert_eq!(p("a-2*x"), add(vec![a(), neg(mul(vec![int(2), x()]))]));
}

// ---- level 4: * and / (left), flat products ----

#[test]
fn products_are_flat() {
    assert_eq!(p("a*b"), mul(vec![a(), b()]));
    assert_eq!(p("a*b*c"), mul(vec![a(), b(), c()]));
    assert_eq!(p("a*(b*c)"), mul(vec![a(), b(), c()]));
    assert_eq!(p("a·b×c"), mul(vec![a(), b(), c()]));
}

#[test]
fn division_is_binary_and_left_associative() {
    assert_eq!(p("a/b"), div(a(), b()));
    assert_eq!(p("a/b/c"), div(div(a(), b()), c()));
    assert_eq!(p("a/(b/c)"), div(a(), div(b(), c())));
}

#[test]
fn mixed_multiplication_and_division_left_to_right() {
    // table row 5: a/b*c = (a/b)·c
    assert_eq!(p("a/b*c"), mul(vec![div(a(), b()), c()]));
    assert_eq!(p("a*b/c"), div(mul(vec![a(), b()]), c()));
    // table row 3: 1/2*x = (1/2)·x
    assert_eq!(p("1/2*x"), mul(vec![div(int(1), int(2)), x()]));
}

#[test]
fn products_bind_tighter_than_sums() {
    assert_eq!(p("a+b*c"), add(vec![a(), mul(vec![b(), c()])]));
    assert_eq!(p("a*b+c"), add(vec![mul(vec![a(), b()]), c()]));
    assert_eq!(p("(a+b)*c"), mul(vec![add(vec![a(), b()]), c()]));
}

// ---- level 5: prefix - and + ----

#[test]
fn prefix_minus() {
    assert_eq!(p("-x"), neg(x()));
    assert_eq!(p("-3"), neg(int(3)));
    assert_eq!(p("--x"), neg(neg(x())));
    assert_eq!(p("-(a+b)"), neg(add(vec![a(), b()])));
}

#[test]
fn prefix_plus_is_dropped() {
    assert_eq!(p("+x"), x());
    assert_eq!(p("a*+b"), mul(vec![a(), b()]));
}

#[test]
fn prefix_minus_binds_tighter_than_product() {
    // table row 7, explicit: -2*x^2 = (−2)·x^2
    assert_eq!(p("-2*x^2"), mul(vec![neg(int(2)), pow(x(), int(2))]));
    assert_eq!(p("2*-x"), mul(vec![int(2), neg(x())]));
    assert_eq!(p("-a/b"), div(neg(a()), b()));
}

#[test]
fn prefix_minus_inside_a_sum() {
    assert_eq!(p("-a+b"), add(vec![neg(a()), b()]));
    // table row 10: a - -b
    assert_eq!(p("a - -b"), add(vec![a(), neg(neg(b()))]));
    assert_eq!(p("a + -b"), add(vec![a(), neg(b())]));
}

// ---- level 6: ^ (right), P1, P2 ----

#[test]
fn power_is_right_associative() {
    // P2
    assert_eq!(p("2^3^2"), pow(int(2), pow(int(3), int(2))));
    assert_eq!(p("(2^3)^2"), pow(pow(int(2), int(3)), int(2)));
}

#[test]
fn power_binds_tighter_than_prefix_minus() {
    // P1, table row 9
    assert_eq!(p("-x^2"), neg(pow(x(), int(2))));
    assert_eq!(p("-2^2"), neg(pow(int(2), int(2))));
}

#[test]
fn exponent_may_start_with_minus() {
    // P1
    assert_eq!(p("x^-2"), pow(x(), neg(int(2))));
    assert_eq!(p("x^-y^2"), pow(x(), neg(pow(sym("y"), int(2)))));
}

#[test]
fn power_binds_tighter_than_product() {
    assert_eq!(p("2*x^2"), mul(vec![int(2), pow(x(), int(2))]));
    assert_eq!(p("x^2/2"), div(pow(x(), int(2)), int(2)));
}

// ---- level 7: postfix ! ----

#[test]
fn factorial() {
    assert_eq!(p("n!"), fact(sym("n")));
    assert_eq!(p("n!!"), fact(fact(sym("n"))));
    assert_eq!(p("(a+b)!"), fact(add(vec![a(), b()])));
}

#[test]
fn factorial_binds_tighter_than_power_and_minus() {
    assert_eq!(p("x^2!"), pow(x(), fact(int(2))));
    assert_eq!(p("2!^x"), pow(fact(int(2)), x()));
    assert_eq!(p("-n!"), neg(fact(sym("n"))));
}

// ---- level 2: relations (non-associative) ----

#[test]
fn relations() {
    assert_eq!(p("x=1"), eq(x(), int(1)));
    for (input, head) in [
        ("x/=1", Head::Ne),
        ("x≠1", Head::Ne),
        ("x<1", Head::Lt),
        ("x<=1", Head::Le),
        ("x≤1", Head::Le),
        ("x>1", Head::Gt),
        ("x>=1", Head::Ge),
        ("x≥1", Head::Ge),
    ] {
        assert_eq!(p(input), node(head, vec![x(), int(1)]), "{input}");
    }
}

#[test]
fn relations_bind_loosest() {
    assert_eq!(
        p("x+1 = 2*y"),
        eq(add(vec![x(), int(1)]), mul(vec![int(2), sym("y")]))
    );
    assert_eq!(p("-x < -1"), node(Head::Lt, vec![neg(x()), neg(int(1))]));
}

#[test]
fn chained_relations_are_an_error() {
    let e = err("a<b<c");
    assert_eq!(e.kind, ParseErrorKind::ChainedRelation);
    assert_eq!(e.span, 3..4);
    assert_eq!(err("a = b = c").kind, ParseErrorKind::ChainedRelation);
}

// ---- whitespace ----

#[test]
fn whitespace_around_operators_is_ignored() {
    assert_eq!(p("  a +  b * c "), p("a+b*c"));
    assert_eq!(p("x ^ 2"), pow(x(), int(2)));
}

// ---- errors ----

#[test]
fn empty_input_is_unexpected_end() {
    assert_eq!(err("").kind, ParseErrorKind::UnexpectedEnd);
    assert_eq!(err("   ").kind, ParseErrorKind::UnexpectedEnd);
}

#[test]
fn missing_operand_at_end() {
    let e = err("1 +");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedEnd);
    assert_eq!(e.span, 3..3);
    assert_eq!(err("x^").kind, ParseErrorKind::UnexpectedEnd);
    assert_eq!(err("-").kind, ParseErrorKind::UnexpectedEnd);
}

#[test]
fn unclosed_parenthesis() {
    let e = err("(1+2");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedEnd);
    assert_eq!(e.span, 4..4);
}

#[test]
fn unexpected_tokens() {
    let e = err("1 + * 2");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 4..5);

    let e = err(")");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 0..1);

    let e = err("(1+2))");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 5..6);

    assert_eq!(err("()").kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(err("!x").kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(err("= 1").kind, ParseErrorKind::UnexpectedToken);
}

#[test]
fn lex_errors_are_passed_on() {
    let e = err("x + $");
    assert_eq!(
        e.kind,
        ParseErrorKind::Lex(LexErrorKind::UnexpectedChar('$'))
    );
    assert_eq!(e.span, 4..5);
}

#[test]
fn parse_error_message_mentions_the_problem() {
    let msg = err("1 +").to_string();
    assert!(msg.contains("unexpected end"), "{msg}");
}
