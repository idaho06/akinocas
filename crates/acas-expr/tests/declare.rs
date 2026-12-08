//! Declarations (implementation-plan P9.8b; ADR 0031 §7; derive-reference checks 44–48):
//! Derive's Declare Variable entry `x :∈ Real (0, ∞)` is its own head,
//! `Declare[Sym(name), Sym(domain), Sym(interval)]`, typed with `:∈` or Derive's ASCII
//! `:epsilon`, only as the whole input. The domain is Real, Integer or Complex (any case); the
//! interval is one of Derive's four, `(0, ∞)`, `[0, ∞)`, `(-∞, 0)`, `(-∞, 0]`, with `inf` for
//! `∞`, or absent (All). Complex takes no interval. Canonical text writes
//! `x :∈ Real (0, inf)` (P).

use acas_expr::build::*;
use acas_expr::parser::ParseContext;
use acas_expr::{
    Expr, Head, MathTheme, ParseErrorKind, free_variable_names, is_normal_form, parse_canonical,
    print_canonical, print_latex, print_mathml,
};

mod common;
use common::{parse_err, parse_ok};

fn p(input: &str) -> Expr {
    parse_ok(input, &ParseContext::default())
}

fn err(input: &str) -> ParseErrorKind {
    parse_err(input, &ParseContext::default()).kind
}

// ---------------------------------------------------------------- parsing

#[test]
fn a_declaration_parses_with_either_spelling() {
    let positive = declare("x", "real", "positive");
    assert_eq!(p("x :∈ Real (0, ∞)"), positive);
    assert_eq!(p("x :epsilon Real (0, inf)"), positive);
    // Derive's own saved form, with no spaces (derive-reference check 44a).
    assert_eq!(p("x:epsilonReal (0, inf)"), positive);
}

#[test]
fn the_four_intervals_and_all() {
    for (text, interval) in [
        ("x :∈ Real", "all"),
        ("x :∈ Real (0, inf)", "positive"),
        ("x :∈ Real [0, inf)", "nonnegative"),
        ("x :∈ Real (-inf, 0)", "negative"),
        ("x :∈ Real (-inf, 0]", "nonpositive"),
        ("x :∈ Real (−∞, 0]", "nonpositive"),
    ] {
        assert_eq!(p(text), declare("x", "real", interval), "{text}");
    }
}

#[test]
fn the_three_domains_in_any_case() {
    assert_eq!(p("n :∈ Integer"), declare("n", "integer", "all"));
    assert_eq!(
        p("n :∈ integer (0, inf)"),
        declare("n", "integer", "positive")
    );
    assert_eq!(p("z :∈ COMPLEX"), declare("z", "complex", "all"));
}

#[test]
fn a_multi_letter_name_is_one_name_in_character_mode() {
    // As on the left of `:=` (N7), the declared name is read in word mode.
    assert_eq!(
        p("rate :∈ Real (0, inf)"),
        declare("rate", "real", "positive")
    );
}

#[test]
fn bad_declarations_are_refused() {
    for text in [
        "x :∈ Real (0, 1)",
        "x :∈ Real (1, inf)",
        "x :∈ Complex (0, inf)",
        "x :∈ Rational",
        "x :∈",
        "x + 1 :∈ Real",
        ":∈ Real",
        "x :∈ Real (0, inf) + 1",
    ] {
        assert_eq!(err(text), ParseErrorKind::BadDeclaration, "{text}");
    }
}

#[test]
fn a_declaration_is_only_the_whole_input() {
    for text in [
        "(x :∈ Real)",
        "[x :∈ Real]",
        "2 + (x :∈ Real)",
        "a := x :∈ Real",
    ] {
        assert_eq!(err(text), ParseErrorKind::BadDeclaration, "{text}");
    }
}

#[test]
fn a_reserved_name_cannot_be_declared() {
    assert_eq!(err("pi :∈ Real"), ParseErrorKind::ReservedName);
}

#[test]
fn every_constant_is_reserved() {
    // Derive refuses to redefine its constants `pi` and `î` (checked 2026-12-08). The owner
    // chose to reserve all four of ours, `i` included, though in the real domain `i` is an
    // ordinary variable (N5).
    for name in ["pi", "e", "i", "inf"] {
        assert_eq!(
            err(&format!("{name} :∈ Real")),
            ParseErrorKind::ReservedName,
            "{name}"
        );
        assert_eq!(
            err(&format!("{name} := 3")),
            ParseErrorKind::ReservedName,
            "{name}"
        );
    }
}

#[test]
fn a_lone_colon_is_still_a_lex_error() {
    assert!(matches!(err("x : 3"), ParseErrorKind::Lex(_)));
}

// ---------------------------------------------------------------- the node

#[test]
fn a_declaration_is_normal_with_known_words_only() {
    assert!(is_normal_form(&declare("x", "real", "positive")));
    assert!(is_normal_form(&declare("n", "integer", "all")));
    assert!(!is_normal_form(&declare("x", "rational", "all")));
    assert!(!is_normal_form(&declare("x", "real", "small")));
    assert!(!is_normal_form(&declare("x", "complex", "positive")));
    assert!(!is_normal_form(&Expr::Node(
        Head::Declare,
        vec![sym("x"), sym("real")]
    )));
    assert!(!is_normal_form(&Expr::Node(
        Head::Declare,
        vec![int(1), sym("real"), sym("all")]
    )));
}

#[test]
fn only_the_declared_name_is_free() {
    let names: Vec<String> = free_variable_names(&declare("x", "real", "positive"))
        .into_iter()
        .map(|n| n.as_str().to_string())
        .collect();
    assert_eq!(names, ["x"]);
}

// ---------------------------------------------------------------- printing

#[test]
fn canonical_text_is_derives_form_with_inf() {
    for (e, text) in [
        (declare("x", "real", "positive"), "x :∈ Real (0, inf)"),
        (declare("x", "real", "nonnegative"), "x :∈ Real [0, inf)"),
        (declare("x", "real", "negative"), "x :∈ Real (-inf, 0)"),
        (declare("x", "real", "nonpositive"), "x :∈ Real (-inf, 0]"),
        (declare("n", "integer", "all"), "n :∈ Integer"),
        (declare("z", "complex", "all"), "z :∈ Complex"),
        (declare("rate", "real", "positive"), "rate :∈ Real (0, inf)"),
    ] {
        assert_eq!(print_canonical(&e), text);
        assert_eq!(parse_canonical(text), Ok(e.clone()), "{text}");
    }
}

#[test]
fn latex_uses_in_and_infinity() {
    assert_eq!(
        print_latex(&declare("x", "real", "positive")),
        "x \\mathrel{:\\in} \\mathrm{Real}\\ (0, \\infty)"
    );
    assert_eq!(
        print_latex(&declare("x", "real", "nonpositive")),
        "x \\mathrel{:\\in} \\mathrm{Real}\\ (-\\infty, 0]"
    );
    assert_eq!(
        print_latex(&declare("n", "integer", "all")),
        "n \\mathrel{:\\in} \\mathrm{Integer}"
    );
}

#[test]
fn mathml_shows_the_name_the_domain_and_the_interval() {
    let ml = print_mathml(
        &declare("x", "real", "nonnegative"),
        None,
        &MathTheme::default(),
    );
    for part in ["<mi>x</mi>", ":∈", ">Real<", "[", "∞", ")"] {
        assert!(ml.contains(part), "{part} in {ml}");
    }
    // A space between the domain and the interval, as Derive shows `Real (0, ∞)` (owner's P9.8
    // live check).
    assert!(
        ml.contains("Real</mi><mspace width=\"0.333em\"/><mo>[</mo>"),
        "{ml}"
    );
    let all = print_mathml(&declare("n", "integer", "all"), None, &MathTheme::default());
    assert!(!all.contains('∞'), "{all}");
    assert!(!all.contains("mspace"), "{all}");
}
