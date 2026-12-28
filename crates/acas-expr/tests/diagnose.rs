//! `diagnose`: the warnings about an input that may not say what its writer means. In character
//! mode, a number glued to a variable (`x0`) is a product, and the warning offers the subscript
//! name (`x_0`). In word mode, `log10(u)` and `log2(u)` are products too, and the warning offers
//! the call of `log` with a base. A name subscripted with the index of a `sum`, `prod`, `vector`
//! or `lim` around it (`a_k`) is one name whatever the index, and the warning says so.

use std::ops::Range;

use acas_expr::names::{UserName, UserNames};
use acas_expr::parser::{ImplicitMul, ParseContext};
use acas_expr::{Diagnostic, DiagnosticKind, diagnose, product_calls};

mod common;
use common::{user_names, word_ctx};

/// The default context: character mode, base 10, no user names.
fn character() -> ParseContext<'static> {
    ParseContext::default()
}

fn with_user(user: &UserNames) -> ParseContext<'_> {
    ParseContext {
        user_names: user,
        ..Default::default()
    }
}

/// The subscript names offered for `input` and the span of the warning, which there is at most
/// one of.
fn offered(input: &str, ctx: &ParseContext) -> Option<(Vec<String>, Range<usize>)> {
    let mut found = diagnose(input, ctx);
    assert!(found.len() <= 1, "{input}: {found:?}");
    found.pop().map(|Diagnostic { kind, span, .. }| {
        let DiagnosticKind::Subscript { names } = kind else {
            panic!("{input}: {kind:?}");
        };
        (names, span)
    })
}

fn names(input: &str, ctx: &ParseContext) -> Vec<String> {
    offered(input, ctx)
        .map(|(names, _)| names)
        .unwrap_or_default()
}

fn assert_silent(inputs: &[&str], ctx: &ParseContext) {
    for input in inputs {
        assert_eq!(diagnose(input, ctx), [], "{input}");
    }
}

#[test]
fn a_digit_after_a_variable_offers_the_subscript() {
    assert_eq!(
        offered("x0+1", &character()),
        Some((vec!["x_0".into()], 0..2))
    );
    assert_eq!(
        offered("1 + v12", &character()),
        Some((vec!["v_12".into()], 4..7))
    );
}

#[test]
fn a_greek_name_takes_a_subscript_too() {
    assert_eq!(names("alpha1", &character()), ["alpha_1"]);
}

#[test]
fn a_variable_inside_a_longer_run_is_found() {
    assert_eq!(
        offered("ab1", &character()),
        Some((vec!["b_1".into()], 1..3))
    );
    assert_eq!(names("x2y", &character()), ["x_2"]);
    assert_eq!(names("sin(x1)", &character()), ["x_1"]);
}

#[test]
fn several_splits_make_one_warning_without_repeats() {
    assert_eq!(
        offered("a1*b1 + a1", &character()),
        Some((vec!["a_1".into(), "b_1".into()], 0..2))
    );
}

#[test]
fn a_guess_a_relation_and_tight_mode_warn_too() {
    assert_eq!(names("x1 + 1 =", &character()), ["x_1"]);
    assert_eq!(names("x1 = 2", &character()), ["x_1"]);
    let tight = ParseContext {
        implicit_mul: ImplicitMul::Tight,
        ..Default::default()
    };
    assert_eq!(names("1/x1", &tight), ["x_1"]);
}

#[test]
fn a_number_after_a_function_or_a_constant_is_silent() {
    assert_silent(&["sqrt25", "sin2", "pi2", "e2 + i2", "deg2"], &character());
}

#[test]
fn what_is_no_split_name_is_silent() {
    assert_silent(
        &[
            "x_0 + 1", "x 0", "x*0", "2x", "x^2", "x²", "2e3", "@1 + @n1", "",
        ],
        &character(),
    );
}

#[test]
fn word_mode_and_another_input_radix_are_silent() {
    assert_silent(&["x0", "a1*b1"], &word_ctx());
    let hex = ParseContext {
        radix_in: 16,
        ..Default::default()
    };
    assert_silent(&["x0"], &hex);
}

#[test]
fn a_defined_name_is_read_whole_and_is_silent() {
    let user = user_names(&[("x0", UserName::Variable)]);
    assert_silent(&["x0 + 1"], &with_user(&user));
}

#[test]
fn a_number_after_a_defined_function_is_silent() {
    let user = user_names(&[("f", UserName::Function { arity: 1 })]);
    assert_silent(&["f2"], &with_user(&user));
}

#[test]
fn names_introduced_by_the_input_itself_are_silent() {
    assert_silent(
        &[
            "x0 := 3",
            "f(x0) := x0^2",
            "x0 :∈ Real",
            "f(a1, b1) := a1 b1",
        ],
        &character(),
    );
    assert_eq!(names("y := a1 + 1", &character()), ["a_1"]);
}

#[test]
fn an_input_that_does_not_lex_is_silent() {
    assert_silent(&["x0 + $"], &character());
}

#[test]
fn the_message_names_every_subscript() {
    let message = |input: &str| diagnose(input, &character())[0].to_string();
    assert_eq!(message("x0"), "did you mean a subscript `x_0`?");
    assert_eq!(
        message("a1 b1"),
        "did you mean the subscripts `a_1` and `b_1`?"
    );
    assert_eq!(
        message("a1 b1 c1"),
        "did you mean the subscripts `a_1`, `b_1` and `c_1`?"
    );
}

/// The messages of the warnings about `input`.
fn messages(input: &str, ctx: &ParseContext) -> Vec<String> {
    diagnose(input, ctx)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_log_with_its_base_in_the_name_offers_the_two_argument_call() {
    for (input, call) in [
        ("log10(100)", "log(100, 10)"),
        ("1 + log2(8)", "log(8, 2)"),
        ("log10((x+1)^2)", "log((x+1)^2, 10)"),
        ("y := log2(x)", "log(x, 2)"),
        ("log10(log10(x))", "log(log10(x), 10)"),
    ] {
        assert_eq!(
            messages(input, &word_ctx()),
            [format!("did you mean `{call}`?")],
            "{input}"
        );
    }
}

#[test]
fn the_log_warning_spans_the_call() {
    let found = diagnose("1 + log2(8)", &word_ctx());
    assert_eq!(found[0].span, 4..11);
}

#[test]
fn a_log_name_that_is_no_call_or_is_defined_is_silent() {
    assert_silent(
        &[
            "log10",
            "2 log10",
            "log10()",
            "log10(100",
            "log3(9)",
            "log(100, 10)",
            "log10(x) := x",
        ],
        &word_ctx(),
    );
    let user = user_names(&[("log10", UserName::Function { arity: 1 })]);
    let defined = ParseContext {
        user_names: &user,
        ..word_ctx()
    };
    assert_silent(&["log10(100)"], &defined);
}

/// The message about the subscripted `name` inside a binder of `index`.
fn same_for_every(name: &str, index: &str) -> String {
    format!("`{name}` is one name, the same for every `{index}`")
}

#[test]
fn a_subscript_equal_to_the_index_is_one_name() {
    for (input, name, index) in [
        ("sum(a_k x^k, k, 0, 2)", "a_k", "k"),
        ("prod(x_j, j, 1, 3)", "x_j", "j"),
        ("vector(x_k, k, 1, 3)", "x_k", "k"),
        ("lim(a_n + 1/n, n, inf)", "a_n", "n"),
        ("sum(x_k_max, k, 1, 3)", "x_k_max", "k"),
        ("sum(a_mu, mu, 1, 3)", "a_mu", "mu"),
        ("1 + sum(int(a_k x, x), k, 1, 3)", "a_k", "k"),
        ("s(n) := sum(a_k, k, 1, n)", "a_k", "k"),
    ] {
        assert_eq!(
            messages(input, &character()),
            [same_for_every(name, index)],
            "{input}"
        );
    }
    assert_eq!(
        messages("sum(a_k, k, 1, 3)", &word_ctx()),
        [same_for_every("a_k", "k")]
    );
}

#[test]
fn each_indexed_name_is_told_once() {
    assert_eq!(
        messages("sum(a_k b_k + a_k, k, 0, 2)", &character()),
        [same_for_every("a_k", "k"), same_for_every("b_k", "k")]
    );
}

#[test]
fn an_index_warning_is_given_in_another_base_too() {
    let hex = ParseContext {
        radix_in: 16,
        ..Default::default()
    };
    assert_eq!(
        messages("sum(x_k, k, 0, 2)", &hex),
        [same_for_every("x_k", "k")]
    );
}

#[test]
fn a_subscript_that_is_no_index_is_silent() {
    assert_silent(
        &[
            "sum(a_1 x^k, k, 0, 2)",
            "sum(a_ik, k, 0, 2)",
            "sum(k_1, k, 0, 2)",
            "a_k x^k",
            "a_k + sum(x^k, k, 0, 2)",
            "sum(x^k, k, 0, a_k)",
            "sum(i_k, i_k, 0, 2)",
            "int(v_x, x)",
            "diff(v_x x, x)",
            "taylor(v_x, x, 0, 2)",
            "solve(v_x = x, x)",
            "iterate(v_x + x, x, 1, 2)",
            "sum(a_k, k, 1,",
        ],
        &character(),
    );
    let user = user_names(&[("a_k", UserName::Variable)]);
    assert_silent(&["sum(a_k, k, 1, 3)"], &with_user(&user));
}

fn warned_calls(input: &str) -> Vec<String> {
    product_calls(input, &character(), None)
        .into_iter()
        .map(|call| call.name)
        .collect()
}

#[test]
fn a_long_run_of_letters_before_a_parenthesis_warns_for_any_argument() {
    for name in ["range", "domain", "complete", "propfrac"] {
        assert_eq!(warned_calls(&format!("{name}(x^3)")), [name]);
    }
    assert_eq!(warned_calls("range(sqrt(x-5)) + 1"), ["range"]);
}

#[test]
fn a_short_run_and_a_run_ending_in_a_function_stay_silent() {
    for input in ["ab(x+1)", "xyz(x+1)", "xsin(x)", "abcdsin(x^2)", "2x(x+1)"] {
        assert_eq!(warned_calls(input), Vec::<String>::new(), "{input}");
    }
    let user = user_names(&[("rate", UserName::Variable)]);
    assert!(product_calls("rate(x+1)", &with_user(&user), None).is_empty());
}

#[test]
fn command_names_that_end_in_a_function_warn() {
    for (input, name) in [
        ("ilog(8, 2)", "ilog"),
        ("nsolve(cos(x) = x, x)", "nsolve"),
        ("rsolve(x^2, x)", "rsolve"),
    ] {
        assert_eq!(warned_calls(input), [name], "{input}");
    }
}

#[test]
fn a_boolean_word_between_operands_warns() {
    let message = |word: &str| format!("there are no boolean operators: `{word}` is a product");
    for ctx in [character(), word_ctx()] {
        assert_eq!(messages("sin(x) or cos(x)", &ctx), [message("or")]);
        assert_eq!(messages("14 < 2^n and 2^n < 34", &ctx), [message("and")]);
        assert_eq!(messages("a xor b", &ctx), [message("xor")]);
        assert_eq!(messages("not x", &ctx), [message("not")]);
    }
}

#[test]
fn a_boolean_word_that_is_no_operator_is_silent() {
    for input in ["or", "a*or", "or + 1", "floor x", "xor", "2 nothing"] {
        let found = messages(input, &character());
        assert!(
            found.iter().all(|m| !m.contains("boolean")),
            "{input}: {found:?}"
        );
    }
    let user = user_names(&[("or", UserName::Variable)]);
    assert!(diagnose("a or b", &with_user(&user)).is_empty());
}
