//! Parse errors: hints and the nesting limit. Character mode (the default). Error kinds and
//! spans are tested with each feature; this
//! file tests the `hint` field and `TooDeep`.

use acas_expr::parser::{Entries, MAX_DEPTH, ParseContext, parse, parse_input};
use acas_expr::{
    Hint, ParseError, ParseErrorKind, build::int, is_normal_form, parse_canonical, print_canonical,
};

mod common;
use common::parse_err;

fn err(input: &str) -> ParseError {
    parse_err(input, &ParseContext::default())
}

fn hint(input: &str) -> Option<Hint> {
    err(input).hint
}

fn either(a: &str, b: &str) -> Option<Hint> {
    Some(Hint::WriteEither(a.to_string(), b.to_string()))
}

// ---- Ambiguous function argument ----
// The first reading puts everything from the argument to the end of the next factor in
// parentheses, as typed; the second keeps the simple argument and multiplies by (or raises to)
// the next factor. Both readings are valid input.

#[test]
fn e2_implicit_factor_after_simple_argument() {
    assert_eq!(hint("sin 2x"), either("sin(2x)", "sin(2)·x"));
    assert_eq!(hint("sin x y"), either("sin(x y)", "sin(x)·y"));
    assert_eq!(hint("sinxy"), either("sin(xy)", "sin(x)·y"));
    assert_eq!(hint("sin x (x+1)"), either("sin(x (x+1))", "sin(x)·(x+1)"));
    assert_eq!(hint("sqrt 25 x"), either("sqrt(25 x)", "sqrt(25)·x"));
}

#[test]
fn e2_hint_uses_the_function_as_typed_inside_larger_input() {
    assert_eq!(hint("1 + cos 2x"), either("cos(2x)", "cos(2)·x"));
}

#[test]
fn e2_power_after_simple_argument() {
    assert_eq!(hint("sin x^2"), either("sin(x^2)", "sin(x)^2"));
    assert_eq!(hint("sin x^(a+1)"), either("sin(x^(a+1))", "sin(x)^(a+1)"));
}

#[test]
fn e2_sign_after_function_name() {
    assert_eq!(hint("sin -x"), Some(Hint::Write("sin(-x)".to_string())));
    assert_eq!(
        hint("sin -(x+1)"),
        Some(Hint::Write("sin(-(x+1))".to_string()))
    );
}

#[test]
fn e2_hint_readings_parse() {
    for input in ["sin 2x", "sin x y", "sin x (x+1)", "sin x^2"] {
        let Some(Hint::WriteEither(a, b)) = hint(input) else {
            panic!("{input}: expected two readings");
        };
        for reading in [a, b] {
            let e = parse(&reading, &ParseContext::default())
                .unwrap_or_else(|err| panic!("{input}: reading {reading:?} failed: {err}"));
            assert!(is_normal_form(&e));
        }
    }
}

// ---- Definitions and entries ----

#[test]
fn e2_define_not_at_top_level() {
    for input in ["(a := 3)", "1 + (a := 2)", "a := b := c"] {
        let e = err(input);
        assert_eq!(e.kind, ParseErrorKind::DefineNotTopLevel, "{input}");
        assert_eq!(e.hint, Some(Hint::DefinitionAlone), "{input}");
    }
}

#[test]
fn e2_unknown_entry_names_the_range() {
    let mut entries = Entries::new();
    entries.insert(1, int(1));
    entries.insert(2, int(2));
    entries.insert(5, int(5));
    let ctx = ParseContext {
        entries: &entries,
        ..Default::default()
    };
    let e = parse_err("x + #9", &ctx);
    assert_eq!(e.kind, ParseErrorKind::UnknownEntry(9));
    assert_eq!(e.hint, Some(Hint::EntryRange { first: 1, last: 5 }));
    let e = parse_input("#0 =", &ctx).expect_err("no entry 0");
    assert_eq!(e.hint, Some(Hint::EntryRange { first: 1, last: 5 }));
}

#[test]
fn e2_unknown_entry_without_entries() {
    assert_eq!(hint("#1"), Some(Hint::NoEntries));
}

// ---- no hint for other errors ----

#[test]
fn other_errors_have_no_hint() {
    for input in [
        "x +",
        "(x + 1",
        "x + 1)",
        "a < b > c",
        "1.",
        "sin",
        "f(x, x) := 1",
    ] {
        assert_eq!(hint(input), None, "{input}");
    }
}

// ---- hint wording (English Display) ----

#[test]
fn hint_display() {
    let cases = [
        (
            Hint::WriteEither("sin(2x)".into(), "sin(2)·x".into()),
            "write sin(2x) or sin(2)·x",
        ),
        (Hint::Write("sin(-x)".into()), "write sin(-x)"),
        (
            Hint::DefinitionAlone,
            "a definition must be the whole input: name := value",
        ),
        (
            Hint::EntryRange { first: 1, last: 5 },
            "the entries are #1 to #5",
        ),
        (Hint::NoEntries, "there are no entries yet"),
    ];
    for (hint, text) in cases {
        assert_eq!(hint.to_string(), text);
    }
}

// ---- Nesting limit ----

/// `n` levels of `open`, then `x`, then `close` `n` times.
fn nested(open: &str, close: &str, n: usize) -> String {
    format!("{}x{}", open.repeat(n), close.repeat(n))
}

fn assert_too_deep(input: &str, span: std::ops::Range<usize>) {
    let e = err(input);
    assert_eq!(e.kind, ParseErrorKind::TooDeep, "{}…", &input[..20]);
    assert_eq!(e.span, span, "{}…", &input[..20]);
}

#[test]
fn e3_limit_is_100() {
    assert_eq!(MAX_DEPTH, 100);
}

#[test]
fn e3_parentheses() {
    assert!(parse(&nested("(", ")", MAX_DEPTH), &ParseContext::default()).is_ok());
    assert_too_deep(&nested("(", ")", MAX_DEPTH + 1), 100..101);
}

#[test]
fn e3_brackets() {
    assert!(parse(&nested("[", "]", MAX_DEPTH), &ParseContext::default()).is_ok());
    assert_too_deep(&nested("[", "]", MAX_DEPTH + 1), 100..101);
}

#[test]
fn e3_signs() {
    assert!(parse(&nested("-", "", MAX_DEPTH), &ParseContext::default()).is_ok());
    assert_too_deep(&nested("-", "", MAX_DEPTH + 1), 100..101);
}

#[test]
fn e3_function_calls() {
    // each `sin(` is 4 bytes; the 101st `(` is at byte 4·100 + 3
    assert!(parse(&nested("sin(", ")", MAX_DEPTH), &ParseContext::default()).is_ok());
    assert_too_deep(&nested("sin(", ")", MAX_DEPTH + 1), 403..404);
}

#[test]
fn e3_power_towers() {
    // `x^x^…^x`: the k-th `^` is at byte 2k - 1
    let tower = |n: usize| format!("x{}", "^x".repeat(n));
    assert!(parse(&tower(MAX_DEPTH), &ParseContext::default()).is_ok());
    assert_too_deep(&tower(MAX_DEPTH + 1), 201..202);
}

#[test]
fn e3_definition_right_side() {
    let input = format!("a := {}", nested("(", ")", MAX_DEPTH + 1));
    assert_too_deep(&input, 105..106);
}

#[test]
fn e3_factorials() {
    // each `!` nests the tree one level deeper; the marks are spaced, as adjacent ones are
    // one operator, so the 101st `!` is at byte 201
    let fact = |n: usize| format!("x{}", "! ".repeat(n));
    assert!(parse(&fact(MAX_DEPTH), &ParseContext::default()).is_ok());
    assert_too_deep(&fact(MAX_DEPTH + 1), 201..202);
}

#[test]
fn e3_long_flat_input_is_fine() {
    // sums and products are flat: their length is not nesting
    let sum = vec!["x"; 5000].join(" + ");
    assert!(parse(&sum, &ParseContext::default()).is_ok());
    let product = vec!["x"; 5000].join("*");
    assert!(parse(&product, &ParseContext::default()).is_ok());
}

#[test]
fn e3_slash_chains() {
    // `1/2/2/…`: each `/` folds the accumulated product into one more level of a left-deep
    // `Div`, so the chain counts toward the limit like any other nesting. The k-th `/` of
    // `1/2/2/…` sits at byte 2k - 1.
    let chain = |n: usize| format!("1{}", "/2".repeat(n));
    assert!(parse(&chain(MAX_DEPTH), &ParseContext::default()).is_ok());
    assert_too_deep(&chain(MAX_DEPTH + 1), 201..202);
    assert_too_deep(&format!("1/2{}", "/2".repeat(200)), 201..202);
}

#[test]
fn e3_slash_chain_inside_parentheses() {
    // the `(` already took one level, so the 100th `/` is the one past the limit
    let input = format!("(1{})", "/2".repeat(MAX_DEPTH));
    assert_too_deep(&input, 200..201);
}

#[test]
fn e3_slash_chain_prints_the_same() {
    // a chain within the limit parses to the same left-deep `Div` tree and prints back flat
    let chain = format!("1{}", "/2".repeat(20));
    let expr = parse(&chain, &ParseContext::default()).unwrap_or_else(|e| panic!("{chain}: {e}"));
    assert_eq!(print_canonical(&expr), chain);
    assert_eq!(expr.depth(), 21);
}

// ---- A reserved name as the variable of a binder ----
// `i` is the imaginary unit, so a body's `i` never meets a bound variable named `i`; every
// binder refuses a constant as its variable, at the variable's span, with the reason as hint.

fn reserved(name: &str, meaning: &'static str) -> Option<Hint> {
    Some(Hint::ReservedConstant {
        name: name.to_string(),
        meaning,
    })
}

#[test]
fn a_reserved_variable_of_a_binder_is_refused_at_its_span() {
    for (input, span, name, meaning) in [
        ("sum(i,i,1,3)", 6..7, "i", "the imaginary unit"),
        ("diff(x,e)", 7..8, "e", "Euler's number"),
        ("vector(pi,pi,3)", 10..12, "pi", "the number pi"),
        ("iterates(i,i,1,2)", 11..12, "i", "the imaginary unit"),
        ("prod(i,i,1,4)", 7..8, "i", "the imaginary unit"),
        ("int(x,e)", 6..7, "e", "Euler's number"),
        ("lim(x,i,0)", 6..7, "i", "the imaginary unit"),
        ("taylor(x,e,0,3)", 9..10, "e", "Euler's number"),
        ("solve(x = 1, i)", 13..14, "i", "the imaginary unit"),
    ] {
        let error = err(input);
        assert_eq!(error.kind, ParseErrorKind::ReservedName, "{input}");
        assert_eq!(error.span, span, "{input}");
        assert_eq!(error.hint, reserved(name, meaning), "{input}");
    }
}

#[test]
fn a_reserved_unknown_inside_a_solve_vector_is_refused() {
    // `solve(eq, [x, y])` binds every unknown in the vector, so each one is checked like a
    // single bound variable; the error spans the whole unknowns vector.
    for (input, span) in [
        ("solve(x = 1, [i, y])", 13..19),
        ("solve(x = 1, [y, i])", 13..19),
        ("solve([x = 1, y = 2], [x, i])", 22..28),
    ] {
        let error = err(input);
        assert_eq!(error.kind, ParseErrorKind::ReservedName, "{input}");
        assert_eq!(error.span, span, "{input}");
        assert_eq!(error.hint, reserved("i", "the imaginary unit"), "{input}");
    }
}

#[test]
fn a_reserved_variable_is_refused_inside_larger_input() {
    let error = err("1 + sum(i^2, i, 1, 4)");
    assert_eq!(error.kind, ParseErrorKind::ReservedName);
    assert_eq!(error.span, 13..14);
}

#[test]
fn the_reserved_variable_hint_reads_as_the_reason() {
    assert_eq!(
        hint("sum(i,i,1,3)").map(|h| h.to_string()),
        Some("`i` is the imaginary unit".to_string())
    );
}

#[test]
fn an_ordinary_variable_of_a_binder_parses() {
    for input in [
        "sum(k,k,1,3)",
        "diff(x,x)",
        "vector(k,k,3)",
        "iterates(x,x,1,2)",
        "solve(x = 1, x)",
        "solve(x = 1, [x, y])",
    ] {
        assert!(parse(input, &ParseContext::default()).is_ok(), "{input}");
    }
}

#[test]
fn canonical_text_may_hold_a_reserved_variable() {
    // A saved file written before the rule must still open.
    for input in [
        "sum(i, i, 1, 3)",
        "diff(x, e)",
        "vector(pi, pi, 3)",
        "iterates(i, i, 1, 2)",
        "solve(x = 1, i)",
        "solve(x = 1, [i, y])",
    ] {
        assert!(parse_canonical(input).is_ok(), "{input}");
    }
}
