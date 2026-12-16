//! Chained relations `a < x < b`: parsing in both input modes, the errors for every other chain,
//! the canonical text and its round trip, the LaTeX and MathML printers, free variables and
//! substitution, normal form, and arithmetic on a chain.

use acas_expr::build::*;
use acas_expr::parser::{Entries, InputMode, ParseContext, parse};
use acas_expr::{
    ChainKind, Expr, Head, MathTheme, ParseErrorKind, Path, free_variables, is_normal_form,
    parse_canonical, print_canonical, print_latex, print_mathml, substitute,
};

fn ctx(mode: InputMode) -> ParseContext<'static> {
    ParseContext {
        input_mode: mode,
        ..Default::default()
    }
}

fn p(text: &str) -> Expr {
    let e = parse(text, &ctx(InputMode::Character)).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert!(is_normal_form(&e), "{text}: {e:?}");
    e
}

fn x() -> Expr {
    sym("x")
}

fn chain(kind: ChainKind, lo: Expr, mid: Expr, hi: Expr) -> Expr {
    node(Head::Chain(kind), vec![lo, mid, hi])
}

/// `-3 < x < 3`
fn between_minus_three_and_three() -> Expr {
    chain(ChainKind::LtLt, neg(int(3)), x(), int(3))
}

fn assert_chain_error(text: &str, span: std::ops::Range<usize>) {
    let e = parse(text, &ctx(InputMode::Character)).expect_err(text);
    assert_eq!(e.kind, ParseErrorKind::ChainedRelation, "{text}");
    assert_eq!(e.span, span, "{text}");
}

// ---- Parsing ----

#[test]
fn an_ascending_chain_parses_in_each_of_its_four_kinds() {
    assert_eq!(p("-3 < x < 3"), between_minus_three_and_three());
    assert_eq!(p("1 <= x < 5"), chain(ChainKind::LeLt, int(1), x(), int(5)));
    assert_eq!(p("1 < x <= 5"), chain(ChainKind::LtLe, int(1), x(), int(5)));
    assert_eq!(
        p("1 <= x <= 5"),
        chain(ChainKind::LeLe, int(1), x(), int(5))
    );
    assert_eq!(p("1 ≤ x ≤ 5"), chain(ChainKind::LeLe, int(1), x(), int(5)));
}

#[test]
fn a_chain_of_plain_names_parses() {
    assert_eq!(
        p("a < x < b"),
        chain(ChainKind::LtLt, sym("a"), x(), sym("b"))
    );
}

#[test]
fn a_chain_parses_in_word_mode_and_with_expressions_between() {
    let e = parse("0 < 2*x + 1 < y", &ctx(InputMode::Word)).unwrap();
    assert_eq!(
        e,
        chain(
            ChainKind::LtLt,
            int(0),
            add(vec![mul(vec![int(2), x()]), int(1)]),
            sym("y")
        )
    );
}

#[test]
fn a_chain_may_sit_in_a_vector_like_any_other_relation() {
    assert_eq!(
        p("[-3 < x < 3, x > 5]"),
        vector(vec![
            between_minus_three_and_three(),
            node(Head::Gt, vec![x(), int(5)])
        ])
    );
}

#[test]
fn every_other_chain_is_still_an_error_at_the_second_relation() {
    assert_chain_error("a < b > c", 6..7);
    assert_chain_error("a > b > c", 6..7);
    assert_chain_error("a >= b >= c", 7..9);
    assert_chain_error("a = b = c", 6..7);
    assert_chain_error("a < b = c", 6..7);
    assert_chain_error("a /= b < c", 7..8);
}

#[test]
fn a_chain_of_three_relations_is_an_error_at_the_third() {
    assert_chain_error("1 < x < 5 < 7", 10..11);
}

// ---- Normal form and the head ----

#[test]
fn a_chain_has_exactly_three_children() {
    assert!(is_normal_form(&between_minus_three_and_three()));
    assert!(!is_normal_form(&node(
        Head::Chain(ChainKind::LtLt),
        vec![int(1), x()]
    )));
}

#[test]
fn a_chain_is_not_a_relation_head() {
    assert!(!Head::Chain(ChainKind::LtLt).is_relation());
}

#[test]
fn the_kind_says_which_ends_are_closed() {
    assert_eq!(ChainKind::new(false, false), ChainKind::LtLt);
    assert_eq!(ChainKind::new(true, false), ChainKind::LeLt);
    assert_eq!(ChainKind::new(false, true), ChainKind::LtLe);
    assert_eq!(ChainKind::new(true, true), ChainKind::LeLe);
    assert!(ChainKind::LeLt.lower_closed() && !ChainKind::LeLt.upper_closed());
    assert!(!ChainKind::LtLe.lower_closed() && ChainKind::LtLe.upper_closed());
}

// ---- Arithmetic on a chain ----

#[test]
fn arithmetic_on_a_referenced_chain_is_a_relation_operand_error() {
    let mut entries = Entries::new();
    entries.insert(1, between_minus_three_and_three());
    let ctx = ParseContext {
        entries: Box::leak(Box::new(entries)),
        ..Default::default()
    };
    for text in ["#1 + 1", "2 * #1", "#1 / 2"] {
        let e = parse(text, &ctx).expect_err(text);
        assert_eq!(e.kind, ParseErrorKind::RelationOperand, "{text}");
    }
    // The reference alone is the chain itself.
    assert_eq!(parse("#1", &ctx).unwrap(), between_minus_three_and_three());
}

// ---- Canonical text ----

#[test]
fn the_canonical_text_is_the_chain_and_reads_back() {
    let cases = [
        (between_minus_three_and_three(), "-3 < x < 3"),
        (chain(ChainKind::LeLt, int(1), x(), int(5)), "1 <= x < 5"),
        (chain(ChainKind::LtLe, int(1), x(), int(5)), "1 < x <= 5"),
        (chain(ChainKind::LeLe, int(1), x(), int(5)), "1 <= x <= 5"),
        (
            chain(ChainKind::LtLt, sym("a"), add(vec![x(), int(1)]), sym("b")),
            "a < x + 1 < b",
        ),
    ];
    for (expr, text) in cases {
        assert_eq!(print_canonical(&expr), text);
        assert_eq!(parse_canonical(text), Ok(expr), "{text}");
    }
}

#[test]
fn a_chain_in_a_vector_round_trips_through_the_canonical_text() {
    let e = vector(vec![
        between_minus_three_and_three(),
        node(Head::Gt, vec![x(), int(5)]),
    ]);
    let text = print_canonical(&e);
    assert_eq!(text, "[-3 < x < 3, x > 5]");
    assert_eq!(parse_canonical(&text), Ok(e));
}

#[test]
fn a_chain_inside_a_sum_is_parenthesised() {
    let e = add(vec![between_minus_three_and_three(), int(1)]);
    assert_eq!(print_canonical(&e), "(-3 < x < 3) + 1");
}

// ---- LaTeX and MathML ----

#[test]
fn the_latex_text_writes_each_relation() {
    assert_eq!(print_latex(&between_minus_three_and_three()), "-3 < x < 3");
    assert_eq!(
        print_latex(&chain(ChainKind::LeLe, int(1), x(), int(5))),
        r"1 \le x \le 5"
    );
    assert_eq!(
        print_latex(&chain(ChainKind::LeLt, int(1), x(), int(5))),
        r"1 \le x < 5"
    );
}

#[test]
fn the_mathml_has_both_operators_and_the_middle_can_be_selected() {
    let plain = print_mathml(
        &chain(ChainKind::LeLt, int(1), x(), int(5)),
        None,
        &MathTheme::default(),
    );
    assert!(plain.contains("<mo>≤</mo>"), "{plain}");
    assert!(plain.contains("<mo>&lt;</mo>"), "{plain}");
    assert!(plain.find('≤') < plain.find("&lt;"), "{plain}");
    let selected = print_mathml(
        &between_minus_three_and_three(),
        Some(&Path(vec![1])),
        &MathTheme::default(),
    );
    assert!(selected.contains("mathbackground"), "{selected}");
}

// ---- Free variables and substitution ----

#[test]
fn the_free_variables_are_those_of_the_three_parts() {
    let e = chain(ChainKind::LtLt, sym("a"), x(), sym("b"));
    let names: Vec<String> = free_variables(&e)
        .iter()
        .map(|n| n.as_str().to_owned())
        .collect();
    assert_eq!(names, ["a", "b", "x"]);
}

#[test]
fn substitution_reaches_every_part() {
    let e = chain(ChainKind::LtLt, sym("a"), x(), sym("b"));
    assert_eq!(
        substitute(&e, &[(x(), int(2))]),
        chain(ChainKind::LtLt, sym("a"), int(2), sym("b"))
    );
}

#[cfg(feature = "serde")]
#[test]
fn a_chain_serializes_as_its_canonical_text() {
    let e = chain(ChainKind::LeLe, int(1), x(), int(5));
    let text = serde_json::to_string(&e).unwrap();
    assert_eq!(text, "\"1 <= x <= 5\"");
    assert_eq!(serde_json::from_str::<Expr>(&text).unwrap(), e);
}
