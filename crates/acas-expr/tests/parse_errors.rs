//! Parse errors: hints (input-syntax.md E1–E2) and the nesting limit (E3; implementation-plan
//! P1.8). Character mode (the default). Error kinds and spans are tested with each feature; this
//! file tests the `hint` field and `TooDeep`.

use acas_expr::parser::{Entries, MAX_DEPTH, ParseContext, parse, parse_input};
use acas_expr::{Hint, ParseError, ParseErrorKind, build::int, is_normal_form};

fn err(input: &str) -> ParseError {
    err_in(input, &ParseContext::default())
}

fn err_in(input: &str, ctx: &ParseContext) -> ParseError {
    match parse(input, ctx) {
        Ok(e) => panic!("parse({input:?}) should fail, got {e:?}"),
        Err(e) => e,
    }
}

fn hint(input: &str) -> Option<Hint> {
    err(input).hint
}

fn either(a: &str, b: &str) -> Option<Hint> {
    Some(Hint::WriteEither(a.to_string(), b.to_string()))
}

// ---- E2: ambiguous function argument (F2, F2a) ----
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

// ---- E2: definitions and entries ----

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
        entries,
        ..Default::default()
    };
    let e = err_in("x + #9", &ctx);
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
        "a < b < c",
        "[[1], [2, 3]]",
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

// ---- E3: nesting limit ----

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
    // each `!` nests the tree one level deeper; the 101st `!` is at byte 101
    let fact = |n: usize| format!("x{}", "!".repeat(n));
    assert!(parse(&fact(MAX_DEPTH), &ParseContext::default()).is_ok());
    assert_too_deep(&fact(MAX_DEPTH + 1), 101..102);
}

#[test]
fn e3_long_flat_input_is_fine() {
    // sums and products are flat: their length is not nesting
    let sum = vec!["x"; 5000].join(" + ");
    assert!(parse(&sum, &ParseContext::default()).is_ok());
    let product = vec!["x"; 5000].join("*");
    assert!(parse(&product, &ParseContext::default()).is_ok());
}
