//! `serde` support: an `Expr` serializes as its canonical text and reads back with
//! `parse_canonical`. Needs the `serde` feature (`just test` enables
//! all features).

#![cfg(feature = "serde")]

use acas_expr::build::*;
use acas_expr::{Expr, Head, parse_canonical, print_canonical};

fn json(e: &Expr) -> String {
    serde_json::to_string(e).expect("serializes")
}

fn from_json(text: &str) -> Result<Expr, serde_json::Error> {
    serde_json::from_str(text)
}

#[test]
fn serializes_as_canonical_text() {
    let e = add(vec![mul(vec![int(2), sym("x")]), neg(int(1))]);
    assert_eq!(json(&e), "\"2*x - 1\"");
    assert_eq!(json(&define(sym("a"), int(3))), "\"a := 3\"");
}

#[test]
fn serialized_string_is_print_canonical() {
    let e = node(
        Head::Lt,
        vec![func("sin", vec![sym("x")]), div(int(1), int(2))],
    );
    assert_eq!(
        json(&e),
        serde_json::to_string(&print_canonical(&e)).unwrap()
    );
}

#[test]
fn round_trips() {
    let cases = [
        int(0),
        sym("gamma"),
        neg(pow(sym("x"), int(2))),
        eq(add(vec![sym("x"), int(1)]), int(2)),
        node(
            Head::Limit,
            vec![div(int(1), sym("x")), sym("x"), int(0), sym("right")],
        ),
        define(call("f", vec![sym("x")]), pow(sym("x"), int(2))),
    ];
    for e in cases {
        assert_eq!(from_json(&json(&e)).expect("reads back"), e, "{e:?}");
    }
}

#[test]
fn reads_canonical_text() {
    let text = "x^2 + 1";
    assert_eq!(
        from_json(&format!("\"{text}\"")).expect("reads"),
        parse_canonical(text).expect("parses")
    );
}

#[test]
fn inside_a_larger_structure() {
    let entries = vec![int(1), sym("x")];
    let text = serde_json::to_string(&entries).unwrap();
    assert_eq!(text, "[\"1\",\"x\"]");
    let back: Vec<Expr> = serde_json::from_str(&text).unwrap();
    assert_eq!(back, entries);
}

#[test]
fn invalid_text_is_an_error() {
    // not canonical (juxtaposition), and not text at all
    for text in ["\"2x\"", "\"x +\"", "\"\"", "42", "null", "[\"x\"]"] {
        assert!(from_json(text).is_err(), "{text}");
    }
}

#[test]
fn error_message_names_the_parse_error() {
    let err = from_json("\"x +\"").unwrap_err().to_string();
    assert!(err.contains("unexpected end of input"), "{err}");
}

// A `Name` serializes as its text.

#[test]
fn name_serializes_as_its_text() {
    let name = acas_expr::Name::new("x1");
    assert_eq!(serde_json::to_string(&name).unwrap(), "\"x1\"");
}

#[test]
fn name_round_trips() {
    for text in ["x", "alpha", "x_2"] {
        let name = acas_expr::Name::new(text);
        let json = serde_json::to_string(&name).unwrap();
        let back: acas_expr::Name = serde_json::from_str(&json).unwrap();
        assert_eq!(back, name);
    }
}

#[test]
fn empty_name_is_refused() {
    assert!(serde_json::from_str::<acas_expr::Name>("\"\"").is_err());
    assert!(serde_json::from_str::<acas_expr::Name>("3").is_err());
}

// ---- names ----

fn name_from_json(text: &str) -> Result<acas_expr::Name, serde_json::Error> {
    serde_json::from_str(&serde_json::to_string(text).expect("a string"))
}

#[test]
fn a_name_reads_back_when_the_lexer_would_accept_it() {
    for text in ["x", "x_1", "alpha_2", "αβ", &"a".repeat(255)] {
        assert_eq!(name_from_json(text).expect("accepted").as_str(), text);
    }
}

#[test]
fn a_name_the_lexer_would_refuse_is_refused() {
    for text in [
        "",
        "1x",
        "a b",
        "a\\mathrm{b}",
        "a}b",
        "a<b",
        &"a".repeat(256),
    ] {
        assert!(name_from_json(text).is_err(), "{text:?}");
    }
}

#[test]
fn a_piecewise_call_round_trips() {
    let e = func(
        "piecewise",
        vec![sym("m"), eq(sym("r"), int(1)), div(int(1), sym("f"))],
    );
    assert_eq!(json(&e), "\"piecewise(m, r = 1, 1/f)\"");
    assert_eq!(from_json(&json(&e)).expect("reads back"), e);
}
