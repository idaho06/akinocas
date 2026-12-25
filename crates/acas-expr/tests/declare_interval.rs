//! Declarations with an interval of exact bounds: `b :∈ Real (1, inf)`, `Real [1, inf)`,
//! `Real (-inf, 5]`, `Real (-1/2, 3)`. Each bound is an integer, a decimal or a fraction with
//! an optional minus, or `inf` / `-inf`; the left bound is less than the right one; an infinite
//! end is open; Complex takes none. The four zero-bounded intervals keep their stored words
//! and `(-inf, inf)` is `all`; any other interval is the word `range` with two more children,
//! `[Sym(name), Sym(domain), Sym(range), Lower, Upper]`, each end `open(v)` or `closed(v)` over
//! the bound as the parser reads it. `Expr::declaration_interval` reads the bounds back.

use acas_expr::build::{call, declare, sym};
use acas_expr::names::{DECLARATION_INTERVALS, DECLARATION_RANGE};
use acas_expr::parser::ParseContext;
use acas_expr::{
    Bound, Expr, Head, Interval, MathTheme, ParseErrorKind, exact_number, free_variable_names,
    is_normal_form, parse_canonical, print_canonical, print_latex, print_mathml, substitute,
};
use num_bigint::BigInt;
use num_rational::BigRational;

mod common;
use common::{parse_err, parse_ok};

fn p(input: &str) -> Expr {
    parse_ok(input, &ParseContext::default())
}

fn err(input: &str) -> ParseErrorKind {
    parse_err(input, &ParseContext::default()).kind
}

/// An interval end: `open(v)` or `closed(v)` over the bound `text` read as an expression.
fn end(closed: bool, text: &str) -> Expr {
    call(if closed { "closed" } else { "open" }, vec![p(text)])
}

/// The declaration `name :∈ domain` over a ranged interval, built node by node.
fn range(name: &str, domain: &str, lower: Expr, upper: Expr) -> Expr {
    Expr::Node(
        Head::Declare,
        vec![sym(name), sym(domain), sym("range"), lower, upper],
    )
}

/// The exact value `n / d`.
fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(BigInt::from(n), BigInt::from(d))
}

/// A finite bound.
fn at(value: BigRational, closed: bool) -> Bound {
    Bound {
        value: Some(value),
        closed,
    }
}

/// An infinite end, always open.
fn infinite() -> Bound {
    Bound {
        value: None,
        closed: false,
    }
}

// ---------------------------------------------------------------- parsing

#[test]
fn a_bounded_interval_is_a_range() {
    for (text, lower, upper) in [
        ("b :∈ Real (1, inf)", end(false, "1"), end(false, "inf")),
        ("b :∈ Real [1, inf)", end(true, "1"), end(false, "inf")),
        ("b :∈ Real (-inf, 5]", end(false, "-inf"), end(true, "5")),
        ("b :∈ Real (0, 1)", end(false, "0"), end(false, "1")),
        ("b :∈ Real [0, 5)", end(true, "0"), end(false, "5")),
        ("b :∈ Real (-3, 0)", end(false, "-3"), end(false, "0")),
        ("b :∈ Real (-1/2, 3)", end(false, "-1/2"), end(false, "3")),
        ("b :∈ Real [0.5, 2.5]", end(true, "0.5"), end(true, "2.5")),
        ("b :∈ Real (−1, 3)", end(false, "-1"), end(false, "3")),
        ("b :∈ Real (1, ∞)", end(false, "1"), end(false, "inf")),
    ] {
        assert_eq!(p(text), range("b", "real", lower, upper), "{text}");
    }
}

#[test]
fn a_range_parses_with_either_spelling_and_any_domain_case() {
    let expected = range("b", "real", end(false, "1"), end(false, "inf"));
    assert_eq!(p("b :epsilon Real (1, inf)"), expected);
    // The compact saved form, with no spaces.
    assert_eq!(p("b:epsilonReal (1,inf)"), expected);
    assert_eq!(p("b :∈ REAL(1,inf)"), expected);
    assert_eq!(
        p("n :∈ Integer [1, inf)"),
        range("n", "integer", end(true, "1"), end(false, "inf"))
    );
}

#[test]
fn the_four_zero_bounded_intervals_keep_their_words() {
    for (text, interval) in [
        ("x :∈ Real (0, inf)", "positive"),
        ("x :∈ Real [0, inf)", "nonnegative"),
        ("x :∈ Real (-inf, 0)", "negative"),
        ("x :∈ Real (-inf, 0]", "nonpositive"),
    ] {
        assert_eq!(p(text), declare("x", "real", interval), "{text}");
    }
}

#[test]
fn the_whole_line_is_all() {
    for text in ["x :∈ Real (-inf, inf)", "x :∈ Real (−∞, ∞)"] {
        assert_eq!(p(text), declare("x", "real", "all"), "{text}");
    }
    assert_eq!(
        p("n :∈ Integer (-inf, inf)"),
        declare("n", "integer", "all")
    );
}

#[test]
fn bad_bounds_are_refused() {
    for text in [
        // The left bound is not less than the right one.
        "b :∈ Real (1, 0)",
        "b :∈ Real (1, 1)",
        "b :∈ Real [1, 1]",
        "b :∈ Real (inf, 1)",
        "b :∈ Real (1, -inf)",
        "b :∈ Real (inf, -inf)",
        // An infinite end is open.
        "b :∈ Real (1, inf]",
        "b :∈ Real [-inf, 0)",
        // A bound is a plain number.
        "b :∈ Real (a, 2)",
        "b :∈ Real (1, a)",
        "b :∈ Real (1 + 1, 3)",
        "b :∈ Real (2^3, 9)",
        "b :∈ Real (1/0, 3)",
        "b :∈ Real (sqrt(2), 3)",
        // The wrong shape.
        "b :∈ Real (1, 2, 3)",
        "b :∈ Real (1 2)",
        "b :∈ Real (1,)",
        "b :∈ Real (, 2)",
        "b :∈ Real 1, 2",
        "b :∈ Real (1, 2",
        "b :∈ Real 1, 2)",
        "b :∈ Real {1, 2}",
        // Complex takes none.
        "z :∈ Complex (1, 2)",
        "z :∈ Complex (0, inf)",
    ] {
        assert_eq!(err(text), ParseErrorKind::BadDeclaration, "{text}");
    }
}

// ---------------------------------------------------------------- the node

#[test]
fn a_range_is_normal_with_two_well_formed_ends() {
    assert!(is_normal_form(&range(
        "b",
        "real",
        end(false, "1"),
        end(false, "inf")
    )));
    assert!(is_normal_form(&range(
        "b",
        "integer",
        end(true, "-1/2"),
        end(true, "3")
    )));
    assert!(is_normal_form(&range(
        "b",
        "real",
        end(false, "-inf"),
        end(true, "0.5")
    )));
}

#[test]
fn a_malformed_range_is_not_normal() {
    let ok = range("b", "real", end(false, "1"), end(false, "inf"));
    assert!(is_normal_form(&ok));
    // The word `range` with the old three children, or an old word with five.
    assert!(!is_normal_form(&declare("b", "real", "range")));
    assert!(!is_normal_form(&Expr::Node(
        Head::Declare,
        vec![
            sym("b"),
            sym("real"),
            sym("positive"),
            end(false, "1"),
            end(false, "inf"),
        ]
    )));
    // One end missing.
    assert!(!is_normal_form(&Expr::Node(
        Head::Declare,
        vec![sym("b"), sym("real"), sym("range"), end(false, "1")]
    )));
    // An end that is not `open(v)` / `closed(v)`.
    assert!(!is_normal_form(&range(
        "b",
        "real",
        call("shut", vec![p("1")]),
        end(false, "inf")
    )));
    assert!(!is_normal_form(&range(
        "b",
        "real",
        p("1"),
        end(false, "inf")
    )));
    assert!(!is_normal_form(&range(
        "b",
        "real",
        call("open", vec![p("1"), p("2")]),
        end(false, "inf")
    )));
    // A bound that is not a number.
    assert!(!is_normal_form(&range(
        "b",
        "real",
        end(false, "a"),
        end(false, "inf")
    )));
    assert!(!is_normal_form(&range(
        "b",
        "real",
        end(false, "1 + 1"),
        end(false, "inf")
    )));
    // The ends out of order, equal, or an infinite end closed.
    assert!(!is_normal_form(&range(
        "b",
        "real",
        end(false, "1"),
        end(false, "0")
    )));
    assert!(!is_normal_form(&range(
        "b",
        "real",
        end(false, "1"),
        end(false, "1")
    )));
    assert!(!is_normal_form(&range(
        "b",
        "real",
        end(false, "1"),
        end(true, "inf")
    )));
    assert!(!is_normal_form(&range(
        "b",
        "real",
        end(true, "-inf"),
        end(false, "0")
    )));
    // Complex takes no interval.
    assert!(!is_normal_form(&range(
        "z",
        "complex",
        end(false, "1"),
        end(false, "inf")
    )));
}

#[test]
fn the_range_word_is_not_one_of_the_five_intervals() {
    assert_eq!(DECLARATION_RANGE, "range");
    assert!(!DECLARATION_INTERVALS.contains(&DECLARATION_RANGE));
    assert_eq!(DECLARATION_INTERVALS.len(), 5);
}

#[test]
fn declaration_keeps_its_triple_and_says_range() {
    let d = p("b :∈ Real (1, inf)");
    let (name, domain, interval) = d.declaration().expect("a declaration");
    assert_eq!(name.as_str(), "b");
    assert_eq!((domain, interval), ("real", "range"));
    let old = declare("x", "real", "positive");
    assert_eq!(
        old.declaration()
            .map(|(_, domain, interval)| (domain, interval)),
        Some(("real", "positive"))
    );
}

#[test]
fn the_interval_reads_back_its_exact_bounds() {
    for (text, lower, upper) in [
        ("b :∈ Real (1, inf)", at(q(1, 1), false), infinite()),
        ("b :∈ Real [1, inf)", at(q(1, 1), true), infinite()),
        ("b :∈ Real (-inf, 5]", infinite(), at(q(5, 1), true)),
        (
            "b :∈ Real (-1/2, 3)",
            at(q(-1, 2), false),
            at(q(3, 1), false),
        ),
        ("b :∈ Real [0.5, 2.5]", at(q(1, 2), true), at(q(5, 2), true)),
        ("b :∈ Real (-3, 0)", at(q(-3, 1), false), at(q(0, 1), false)),
    ] {
        assert_eq!(
            p(text).declaration_interval(),
            Some(Interval { lower, upper }),
            "{text}"
        );
    }
}

#[test]
fn the_interval_of_the_four_words_is_their_bounds() {
    for (interval, lower, upper) in [
        ("positive", at(q(0, 1), false), infinite()),
        ("nonnegative", at(q(0, 1), true), infinite()),
        ("negative", infinite(), at(q(0, 1), false)),
        ("nonpositive", infinite(), at(q(0, 1), true)),
    ] {
        assert_eq!(
            declare("x", "real", interval).declaration_interval(),
            Some(Interval { lower, upper }),
            "{interval}"
        );
    }
}

#[test]
fn all_and_other_expressions_have_no_interval() {
    assert_eq!(declare("x", "real", "all").declaration_interval(), None);
    assert_eq!(declare("n", "integer", "all").declaration_interval(), None);
    assert_eq!(p("x + 1").declaration_interval(), None);
    assert_eq!(sym("x").declaration_interval(), None);
}

#[test]
fn only_the_declared_name_is_free_in_a_range() {
    let names: Vec<String> = free_variable_names(&p("b :∈ Real (-1/2, inf)"))
        .into_iter()
        .map(|n| n.as_str().to_string())
        .collect();
    assert_eq!(names, ["b"]);
}

#[test]
fn substituting_into_a_range_replaces_only_the_name() {
    let d = p("b :∈ Real (1, inf)");
    let swapped = substitute(&d, &[(sym("b"), sym("c")), (p("1"), p("7"))]);
    assert_eq!(swapped, p("c :∈ Real (1, inf)"));
}

// ---------------------------------------------------------------- printing

#[test]
fn canonical_text_is_the_input_form() {
    for text in [
        "b :∈ Real (1, inf)",
        "b :∈ Real [1, inf)",
        "b :∈ Real (-inf, 5]",
        "b :∈ Real (0, 1)",
        "b :∈ Real [0, 5)",
        "b :∈ Real (-3, 0)",
        "b :∈ Real (-1/2, 3)",
        "b :∈ Real [0.5, 2.5]",
        "n :∈ Integer [1, inf)",
    ] {
        let e = p(text);
        assert_eq!(print_canonical(&e), text);
        assert_eq!(parse_canonical(text), Ok(e), "{text}");
    }
}

#[test]
fn a_spelled_differently_range_prints_in_the_canonical_form() {
    assert_eq!(
        print_canonical(&p("b:epsilonReal (1,∞)")),
        "b :∈ Real (1, inf)"
    );
    assert_eq!(print_canonical(&p("x :∈ Real (-inf, inf)")), "x :∈ Real");
}

#[test]
fn latex_shows_the_bounds() {
    assert_eq!(
        print_latex(&p("b :∈ Real (1, inf)")),
        "b \\mathrel{:\\in} \\mathbb{R}\\ (1, \\infty)"
    );
    assert_eq!(
        print_latex(&p("b :∈ Real (-inf, 5]")),
        "b \\mathrel{:\\in} \\mathbb{R}\\ (-\\infty, 5]"
    );
    assert_eq!(
        print_latex(&p("b :∈ Real [0, 1)")),
        "b \\mathrel{:\\in} \\mathbb{R}\\ [0, 1)"
    );
    assert_eq!(
        print_latex(&p("b :∈ Real (-1/2, 3)")),
        "b \\mathrel{:\\in} \\mathbb{R}\\ (\\frac{-1}{2}, 3)"
    );
}

#[test]
fn mathml_shows_the_bounds_after_a_space() {
    let ml = print_mathml(&p("b :∈ Real [1, inf)"), None, &MathTheme::default());
    assert!(
        ml.contains("ℝ</mi><mspace width=\"0.333em\"/><mo>[</mo>"),
        "{ml}"
    );
    for part in [
        "<mi>b</mi>",
        ":∈",
        "<mn>1</mn>",
        "<mo>,</mo>",
        "∞",
        "<mo>)</mo>",
    ] {
        assert!(ml.contains(part), "{part} in {ml}");
    }
    let negative = print_mathml(&p("b :∈ Real (-inf, 5]"), None, &MathTheme::default());
    assert!(
        negative.contains("<mo form=\"prefix\">−</mo><mi>∞</mi><mo>,</mo><mn>5</mn>"),
        "{negative}"
    );
    assert!(negative.contains("<mo>]</mo>"), "{negative}");
}

/// A minus inside an interval is a sign, not the space-padded operator of a subtraction.
#[test]
fn mathml_writes_the_minus_of_a_bound_as_a_prefix() {
    for (text, row) in [
        (
            "x :∈ Real (-inf, 0)",
            "<mo form=\"prefix\">−</mo><mi>∞</mi><mo>,</mo><mn>0</mn>",
        ),
        (
            "b :∈ Real (-3, -1]",
            "<mo form=\"prefix\">−</mo><mn>3</mn><mo>,</mo><mo form=\"prefix\">−</mo><mn>1</mn>",
        ),
    ] {
        let ml = print_mathml(&p(text), None, &MathTheme::default());
        assert!(ml.contains(row), "{row} in {ml}");
    }
}

// ---------------------------------------------------------------- exact numbers

#[test]
fn an_exact_number_reads_its_value() {
    for (text, value) in [
        ("3", q(3, 1)),
        ("-3", q(-3, 1)),
        ("1/2", q(1, 2)),
        ("-1/2", q(-1, 2)),
        ("6/4", q(3, 2)),
        ("0.5", q(1, 2)),
        ("-0.25", q(-1, 4)),
        ("0", q(0, 1)),
        ("0/5", q(0, 1)),
    ] {
        assert_eq!(exact_number(&p(text)), Some(value), "{text}");
    }
}

#[test]
fn anything_else_is_not_an_exact_number() {
    for text in [
        "inf", "-inf", "a", "1 + 1", "2^3", "sqrt(2)", "1/0", "pi", "1/x",
    ] {
        let parsed = parse_ok(text, &ParseContext::default());
        assert_eq!(exact_number(&parsed), None, "{text}");
    }
}
