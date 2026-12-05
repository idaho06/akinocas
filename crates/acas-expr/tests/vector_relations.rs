//! Relations inside vectors (input-syntax.md R5; ADR 0025; implementation-plan P4.15b-1):
//! systems for Solve and `EIGENVALUES` results. Character mode (the default).

use acas_expr::build::*;
use acas_expr::parser::{Entries, ParseContext};
use acas_expr::{Expr, Head, ParseErrorKind, parse_canonical, print_canonical};

mod common;
use common::{leak, parse_err, parse_ok, x, y};

/// #4: x = 3
fn ctx() -> ParseContext<'static> {
    let mut entries = Entries::new();
    entries.insert(4, eq(x(), int(3)));
    ParseContext {
        entries: leak(entries),
        ..Default::default()
    }
}

fn p(input: &str) -> Expr {
    parse_ok(input, &ctx())
}

fn sub(a: Expr, b: Expr) -> Expr {
    add(vec![a, neg(b)])
}

#[test]
fn a_system_of_equations_is_a_vector() {
    assert_eq!(
        p("[x + y = 3, x - y = 1]"),
        vector(vec![
            eq(add(vec![x(), y()]), int(3)),
            eq(sub(x(), y()), int(1)),
        ])
    );
}

#[test]
fn inequalities_and_a_mixed_vector_are_allowed() {
    assert_eq!(
        p("[x < 1, y >= 2]"),
        vector(vec![
            node(Head::Lt, vec![x(), int(1)]),
            node(Head::Ge, vec![y(), int(2)]),
        ])
    );
    assert_eq!(p("[x = 1, 2]"), vector(vec![eq(x(), int(1)), int(2)]));
}

#[test]
fn an_entry_reference_to_a_relation_is_allowed_in_a_vector() {
    // `[#4, 1]` was an R4 error before ADR 0025.
    assert_eq!(p("[#4, 1]"), vector(vec![eq(x(), int(3)), int(1)]));
}

#[test]
fn matrix_rows_still_refuse_relations() {
    let e = parse_err("[[x = 1, 2], [3, 4]]", &ctx());
    assert_eq!(e.kind, ParseErrorKind::RelationOperand);
}

#[test]
fn a_relation_in_a_vector_inside_arithmetic_is_still_refused() {
    // R4 is unchanged outside the vector itself: `x = 1` as a term of a sum inside the vector.
    let e = parse_err("[x = 1 + (y = 2), 3]", &ctx());
    assert_eq!(e.kind, ParseErrorKind::RelationOperand);
}

#[test]
fn a_vector_of_equations_round_trips_through_canonical_text() {
    for e in [
        vector(vec![
            eq(add(vec![x(), y()]), int(3)),
            eq(sub(x(), y()), int(1)),
        ]),
        vector(vec![eq(sym("w"), int(2)), eq(sym("w"), int(3))]),
        vector(vec![eq(x(), int(1)), int(2)]),
    ] {
        let text = print_canonical(&e);
        assert_eq!(parse_canonical(&text), Ok(e.clone()), "{text}");
    }
    assert_eq!(
        print_canonical(&vector(vec![eq(sym("w"), int(2)), eq(sym("w"), int(3))])),
        "[w = 2, w = 3]"
    );
}
