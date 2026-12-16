//! Declarations:
//! Derive's Declare Variable entry `x :∈ Real (0, ∞)` is its own head,
//! `Declare[Sym(name), Sym(domain), Sym(interval)]`, typed with `:∈` or Derive's ASCII
//! `:epsilon`, only as the whole input. The domain is Real, Integer or Complex (any case); the
//! interval is one of Derive's four, `(0, ∞)`, `[0, ∞)`, `(-∞, 0)`, `(-∞, 0]`, with `inf` for
//! `∞`, or absent (All); an interval of other exact bounds is its own file. Complex takes no
//! interval. Canonical text writes `x :∈ Real (0, inf)` (P).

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
    // Derive's own saved form, with no spaces.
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
    // As on the left of `:=`, the declared name is read in word mode.
    assert_eq!(
        p("rate :∈ Real (0, inf)"),
        declare("rate", "real", "positive")
    );
}

#[test]
fn bad_declarations_are_refused() {
    for text in [
        "x :∈ Real (1, 0)",
        "x :∈ Real (a, inf)",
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
    // All four constants are reserved — as in Derive, which refuses to redefine `pi` and
    // `î` even though `i` is an ordinary variable in the real domain.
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
        "x \\mathrel{:\\in} \\mathbb{R}\\ (0, \\infty)"
    );
    assert_eq!(
        print_latex(&declare("x", "real", "nonpositive")),
        "x \\mathrel{:\\in} \\mathbb{R}\\ (-\\infty, 0]"
    );
    assert_eq!(
        print_latex(&declare("n", "integer", "all")),
        "n \\mathrel{:\\in} \\mathbb{Z}"
    );
}

#[test]
fn mathml_shows_the_name_the_domain_and_the_interval() {
    let ml = print_mathml(
        &declare("x", "real", "nonnegative"),
        None,
        &MathTheme::default(),
    );
    for part in ["<mi>x</mi>", ":∈", ">ℝ<", "[", "∞", ")"] {
        assert!(ml.contains(part), "{part} in {ml}");
    }
    // A space between the domain and the interval, as Derive shows `Real (0, ∞)`.
    assert!(
        ml.contains("ℝ</mi><mspace width=\"0.333em\"/><mo>[</mo>"),
        "{ml}"
    );
    let all = print_mathml(&declare("n", "integer", "all"), None, &MathTheme::default());
    assert!(!all.contains('∞'), "{all}");
    assert!(!all.contains("mspace"), "{all}");
}

#[test]
fn the_domains_print_as_their_double_struck_letters() {
    for (domain, letter, latex) in [
        ("real", "ℝ", "\\mathbb{R}"),
        ("integer", "ℤ", "\\mathbb{Z}"),
        ("complex", "ℂ", "\\mathbb{C}"),
    ] {
        let e = declare("x", domain, "all");
        let ml = print_mathml(&e, None, &MathTheme::default());
        assert!(
            ml.contains(&format!("<mi mathvariant=\"normal\">{letter}</mi>")),
            "{ml}"
        );
        assert_eq!(
            print_latex(&e),
            format!("x \\mathrel{{:\\in}} {latex}"),
            "{domain}"
        );
        // The canonical text, the input form, keeps the word.
        assert!(
            print_canonical(&e).ends_with(&capitalize(domain)),
            "{domain}"
        );
    }
}

/// `word` with its first letter uppercased.
fn capitalize(word: &str) -> String {
    word[..1].to_uppercase() + &word[1..]
}
