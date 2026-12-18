//! Function application.
//! Character mode (the default) unless a test says otherwise.

use acas_expr::build::*;
use acas_expr::names::{UserName, builtin_accepts, greek_letter_name};
use acas_expr::parser::ParseContext;
use acas_expr::{Expr, Head, ParseError, ParseErrorKind};

mod common;
use common::{leak, parse_err, parse_ok, user_names, word_ctx, x, y};

fn ctx_with(names: &[(&str, UserName)]) -> ParseContext<'static> {
    ParseContext {
        user_names: leak(user_names(names)),
        ..Default::default()
    }
}

/// Character mode, no user names.
fn c(input: &str) -> Expr {
    parse_ok(input, &ParseContext::default())
}

/// Word mode.
fn w(input: &str) -> Expr {
    parse_ok(input, &word_ctx())
}

fn err(input: &str) -> ParseError {
    parse_err(input, &ParseContext::default())
}

fn sin(a: Expr) -> Expr {
    func("sin", vec![a])
}
fn cos(a: Expr) -> Expr {
    func("cos", vec![a])
}
fn f_fn() -> (&'static str, UserName) {
    ("f", UserName::Function { arity: 1 })
}

// ---- tables ----

#[test]
fn builtin_arities() {
    assert!(builtin_accepts("sin", 1));
    assert!(!builtin_accepts("sin", 2));
    assert!(builtin_accepts("log", 1) && builtin_accepts("log", 2));
    assert!(builtin_accepts("max", 2) && builtin_accepts("max", 5) && !builtin_accepts("max", 1));
    assert!(builtin_accepts("int", 2) && builtin_accepts("int", 4) && !builtin_accepts("int", 3));
    assert!(builtin_accepts("diff", 2) && builtin_accepts("diff", 3));
    assert!(!builtin_accepts("f", 1));
}

#[test]
fn greek_letter_names() {
    assert_eq!(greek_letter_name("α"), Some("alpha"));
    assert_eq!(greek_letter_name("π"), Some("pi"));
    assert_eq!(greek_letter_name("ω"), Some("omega"));
    assert_eq!(greek_letter_name("x"), None);
    assert_eq!(greek_letter_name("αβ"), None);
}

// ---- Name( is an application for built-in and user functions ----

#[test]
fn f1_builtin_with_parentheses() {
    assert_eq!(c("sin(x)"), sin(x()));
    assert_eq!(c("sinh(x)"), func("sinh", vec![x()]));
    assert_eq!(c("sqrt(x+1)"), func("sqrt", vec![add(vec![x(), int(1)])]));
    assert_eq!(c("sin (x)"), sin(x())); // F2a: a space before ( changes nothing
    assert_eq!(w("sin(x)"), sin(x()));
}

#[test]
fn f1_user_function() {
    assert_eq!(c("f(x+1)"), mul(vec![sym("f"), add(vec![x(), int(1)])]));
    let ctx = ctx_with(&[f_fn()]);
    assert_eq!(
        parse_ok("f(x+1)", &ctx),
        call("f", vec![add(vec![x(), int(1)])])
    );
}

#[test]
fn f1_user_variable_is_not_a_function() {
    let ctx = ctx_with(&[("a", UserName::Variable)]);
    assert_eq!(
        parse_ok("a(x+1)", &ctx),
        mul(vec![sym("a"), add(vec![x(), int(1)])])
    );
}

#[test]
fn f1_multi_letter_user_function_in_character_mode() {
    let ctx = ctx_with(&[("rate", UserName::Function { arity: 1 })]);
    assert_eq!(parse_ok("rate(2)", &ctx), call("rate", vec![int(2)]));
    assert_eq!(
        parse_ok("2rate(t)", &ctx),
        mul(vec![int(2), call("rate", vec![sym("t")])])
    );
}

#[test]
fn f1_applications_are_operands() {
    assert_eq!(c("sin(x)cos(x)"), mul(vec![sin(x()), cos(x())]));
    assert_eq!(c("xsin(y)"), mul(vec![x(), sin(y())]));
    assert_eq!(c("sin(x)^2"), pow(sin(x()), int(2)));
    assert_eq!(
        c("2sin(x)+1"),
        add(vec![mul(vec![int(2), sin(x())]), int(1)])
    );
    assert_eq!(c("-sin(x)"), neg(sin(x())));
}

#[test]
fn f1_word_mode_row_8() {
    // word mode: {xsin}·(y)
    assert_eq!(w("xsin(y)"), mul(vec![sym("xsin"), y()]));
}

// ---- Built-in with one simple argument, no parentheses ----

#[test]
fn f2_simple_argument() {
    assert_eq!(c("sin x"), sin(x())); // row 6
    assert_eq!(c("sinx"), sin(x())); // row 7
    assert_eq!(c("sqrt 25"), func("sqrt", vec![int(25)])); // row 8
    assert_eq!(c("sin 2"), sin(int(2)));
    assert_eq!(c("ln 1.5"), func("ln", vec![dec(15, -1)]));
    assert_eq!(c("log x"), func("log", vec![x()]));
    assert_eq!(w("sin x"), sin(x()));
}

#[test]
fn f2_application_then_other_operators() {
    assert_eq!(c("sin x + 1"), add(vec![sin(x()), int(1)]));
    assert_eq!(c("sin x/2"), div(sin(x()), int(2)));
    assert_eq!(c("2sin x"), mul(vec![int(2), sin(x())]));
    assert_eq!(c("sin x = 1"), eq(sin(x()), int(1)));
}

#[test]
fn f2_ambiguous_continuation_is_an_error() {
    // ambiguous-continuation examples
    for (input, span) in [
        ("sin 2x", 0..6),
        ("sin x y", 0..7),
        ("sinxy", 0..5),
        ("sin x (x+1)", 0..7),
    ] {
        let e = err(input);
        assert_eq!(e.kind, ParseErrorKind::AmbiguousArgument, "{input}");
        assert_eq!(e.span, span, "{input}");
    }
}

#[test]
fn f2a_power_after_simple_argument_is_an_error() {
    // row 10
    let e = err("sin x^2");
    assert_eq!(e.kind, ParseErrorKind::AmbiguousArgument);
    assert_eq!(e.span, 0..6);
}

#[test]
fn f2a_minus_argument_is_an_error() {
    let e = err("sin -x");
    assert_eq!(e.kind, ParseErrorKind::AmbiguousArgument);
    assert_eq!(e.span, 0..5);
}

#[test]
fn f2_missing_argument() {
    for (input, span) in [("sin", 0..3), ("sin + 1", 0..3), ("(sin)", 1..4)] {
        let e = err(input);
        assert_eq!(e.kind, ParseErrorKind::MissingArgument, "{input}");
        assert_eq!(e.span, span, "{input}");
    }
}

#[test]
fn f2_does_not_apply_to_user_functions() {
    // row 12: fx with f(x) := x^2 defined is f·x
    let ctx = ctx_with(&[f_fn()]);
    assert_eq!(parse_ok("fx", &ctx), mul(vec![sym("f"), x()]));
    assert_eq!(parse_ok("f x", &ctx), mul(vec![sym("f"), x()]));
}

#[test]
fn f2_needs_a_one_argument_function() {
    let e = err("max x");
    assert_eq!(
        e.kind,
        ParseErrorKind::ArgumentCount {
            name: "max".into(),
            found: 1
        }
    );
    assert_eq!(e.span, 0..5);
}

// ---- A function name after the simple argument starts a new factor ----

#[test]
fn f2b_function_after_simple_argument() {
    assert_eq!(c("sin x cos x"), mul(vec![sin(x()), cos(x())]));
    assert_eq!(c("2 sin x cos x"), mul(vec![int(2), sin(x()), cos(x())])); // row 11
    assert_eq!(c("sinxcosx"), mul(vec![sin(x()), cos(x())]));
}

#[test]
fn f2b_a_function_alias_after_the_simple_argument_is_a_new_factor() {
    // The name after the argument is normalized like the argument itself, so an alias
    // (`conjugate`, `arg`, `erfc`) is a function here, not an ambiguous factor.
    assert_eq!(c("sin x conjugate y"), c("sin x conj y"));
    assert_eq!(
        c("sin x conjugate y"),
        mul(vec![sin(x()), func("conj", vec![y()])])
    );
    assert_eq!(c("sin x arg y"), c("sin x phase y"));
    assert_eq!(c("sin x erfc y"), c("sin x Erfc y"));
    assert_eq!(w("sin x conjugate y"), w("sin x conj y"));
    assert_eq!(c("sin x sin y"), mul(vec![sin(x()), sin(y())]));
    // A plain factor after the argument is still ambiguous.
    assert_eq!(err("sin 2x").kind, ParseErrorKind::AmbiguousArgument);
}

// ---- Comma-separated arguments ----

#[test]
fn f3_several_arguments() {
    assert_eq!(c("log(8, 2)"), func("log", vec![int(8), int(2)]));
    assert_eq!(c("max(1, x, 3)"), func("max", vec![int(1), x(), int(3)]));
    let ctx = ctx_with(&[("g", UserName::Function { arity: 2 })]);
    assert_eq!(parse_ok("g(x, y)", &ctx), call("g", vec![x(), y()]));
}

#[test]
fn f3_wrong_argument_count() {
    let e = err("sin(x, y)");
    assert_eq!(
        e.kind,
        ParseErrorKind::ArgumentCount {
            name: "sin".into(),
            found: 2
        }
    );
    assert_eq!(e.span, 0..9);
    let ctx = ctx_with(&[f_fn()]);
    let e = parse_err("f(1, 2)", &ctx);
    assert_eq!(
        e.kind,
        ParseErrorKind::ArgumentCount {
            name: "f".into(),
            found: 2
        }
    );
}

#[test]
fn f3_comma_outside_a_call_is_an_error() {
    // f is not a function: f·(x, y) has a stray comma
    assert_eq!(err("f(x, y)").kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(err("sin(x,)").kind, ParseErrorKind::UnexpectedToken);
}

// ---- Calculus forms build calculus nodes ----

#[test]
fn f4_diff() {
    assert_eq!(
        c("diff(x^2, x)"),
        node(Head::Diff, vec![pow(x(), int(2)), x(), int(1)])
    );
    assert_eq!(
        c("diff(x^3, x, 2)"),
        node(Head::Diff, vec![pow(x(), int(3)), x(), int(2)])
    );
}

#[test]
fn f4_int() {
    assert_eq!(c("int(x, x)"), node(Head::Integral, vec![x(), x()]));
    assert_eq!(
        c("int(x, x, 0, 1)"),
        node(Head::Integral, vec![x(), x(), int(0), int(1)])
    );
    assert_eq!(
        err("int(x, x, 0)").kind,
        ParseErrorKind::ArgumentCount {
            name: "int".into(),
            found: 3
        }
    );
}

#[test]
fn f4_lim_sum_prod_taylor() {
    assert_eq!(
        c("lim(sin(x)/x, x, 0)"),
        node(Head::Limit, vec![div(sin(x()), x()), x(), int(0)])
    );
    assert_eq!(
        c("sum(k^2, k, 1, n)"),
        node(
            Head::Sum,
            vec![pow(sym("k"), int(2)), sym("k"), int(1), sym("n")]
        )
    );
    assert_eq!(
        c("prod(k, k, 1, n)"),
        node(Head::Product, vec![sym("k"), sym("k"), int(1), sym("n")])
    );
    assert_eq!(
        c("taylor(exp(x), x, 0, 5)"),
        node(
            Head::Taylor,
            vec![func("exp", vec![x()]), x(), int(0), int(5)]
        )
    );
}

// ---- Gamma ----

#[test]
fn f5_gamma_with_parenthesis_is_the_function() {
    assert_eq!(c("gamma(x)"), func("gamma", vec![x()]));
}

#[test]
fn f5_gamma_without_parenthesis_is_the_variable() {
    assert_eq!(c("gamma"), sym("gamma"));
    assert_eq!(c("gamma x"), mul(vec![sym("gamma"), x()]));
    assert_eq!(c("2gammax"), mul(vec![int(2), sym("gamma"), x()]));
}

// ---- Greek letters are stored by name ----

#[test]
fn n6a_greek_letters_are_stored_by_name() {
    assert_eq!(c("α"), sym("alpha"));
    assert_eq!(c("2πr"), mul(vec![int(2), sym("pi"), sym("r")]));
    assert_eq!(w("θ"), sym("theta"));
    assert_eq!(c("αx"), c("alphax"));
    // a longer word-mode name containing a Greek letter is kept as typed
    assert_eq!(w("πr"), sym("πr"));
}

// ---- One-sided limits ----

#[test]
fn f4a_one_sided_limit() {
    for dir in ["left", "right"] {
        let input = format!("lim(1/x, x, 0, {dir})");
        let expected = node(Head::Limit, vec![div(int(1), x()), x(), int(0), sym(dir)]);
        assert_eq!(c(&input), expected, "{input}");
        assert_eq!(w(&input), expected, "{input}");
    }
}

#[test]
fn f4a_left_and_right_are_whole_words_in_character_mode() {
    assert_eq!(c("right"), sym("right"));
    assert_eq!(c("2left"), mul(vec![int(2), sym("left")]));
    // inside a longer word the letters are split as usual
    assert_eq!(
        c("lefts"),
        mul(vec![sym("l"), sym("e"), sym("f"), sym("t"), sym("s")])
    );
}

#[test]
fn f4a_other_direction_is_an_error() {
    for input in ["lim(x, x, 0, up)", "lim(x, x, 0, 2)", "lim(x, x, 0, -left)"] {
        let e = err(input);
        assert_eq!(e.kind, ParseErrorKind::BadLimitDirection, "{input}");
        assert_eq!(e.span, 0..input.len(), "{input}");
    }
    assert_eq!(
        err("lim(x, x, 0, left, 1)").kind,
        ParseErrorKind::ArgumentCount {
            name: "lim".into(),
            found: 5
        }
    );
}
