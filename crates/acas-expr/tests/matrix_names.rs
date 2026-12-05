//! Matrix function names and the transpose backquote (implementation-plan P4.18b-1;
//! derive-reference §2b checks 3 and 12; input-syntax F5). Character mode (the default).

use acas_expr::build::*;
use acas_expr::parser::ParseContext;
use acas_expr::{Expr, parse_canonical, print_canonical, print_latex};

mod common;
use common::parse_ok;

fn p(input: &str) -> Expr {
    parse_ok(input, &ParseContext::default())
}

fn a() -> Expr {
    sym("A")
}

fn m() -> Expr {
    matrix(vec![vec![int(1), int(2)], vec![int(3), int(4)]])
}

#[test]
fn matrix_functions_are_built_in_names() {
    // Derive's names (check 3), lowercase as our other built-ins; known in character mode, so
    // `det` is not d·e·t.
    for name in ["det", "row_reduce", "eigenvalues"] {
        assert_eq!(p(&format!("{name}(A)")), func(name, vec![a()]), "{name}");
    }
}

#[test]
fn the_backquote_is_postfix_transpose() {
    // Check 3: Derive's transpose is a postfix backquote, stored as transpose(A) (P).
    assert_eq!(p("A`"), func("transpose", vec![a()]));
    assert_eq!(p("[[1, 2], [3, 4]]`"), func("transpose", vec![m()]));
    assert_eq!(p("transpose(A)"), func("transpose", vec![a()]));
    // It binds like `!`: tighter than `^` and products, and it repeats.
    assert_eq!(p("2*A`"), mul(vec![int(2), func("transpose", vec![a()])]));
    assert_eq!(
        p("A``"),
        func("transpose", vec![func("transpose", vec![a()])])
    );
    assert_eq!(
        p("(A + B)`"),
        func("transpose", vec![add(vec![a(), sym("B")])])
    );
}

#[test]
fn transpose_prints_as_a_backquote() {
    assert_eq!(print_canonical(&func("transpose", vec![a()])), "A`");
    assert_eq!(
        print_canonical(&func("transpose", vec![m()])),
        "[[1, 2], [3, 4]]`"
    );
    assert_eq!(
        print_canonical(&func("transpose", vec![add(vec![a(), sym("B")])])),
        "(A + B)`"
    );
}

#[test]
fn transpose_round_trips_through_canonical_text() {
    for e in [
        func("transpose", vec![a()]),
        func("transpose", vec![m()]),
        func("transpose", vec![add(vec![a(), sym("B")])]),
        mul(vec![int(2), func("transpose", vec![a()])]),
        func("det", vec![m()]),
        func("row_reduce", vec![m()]),
        func("eigenvalues", vec![m()]),
    ] {
        let text = print_canonical(&e);
        assert_eq!(parse_canonical(&text), Ok(e.clone()), "{text}");
    }
}

#[test]
fn transpose_in_latex_is_a_superscript_t() {
    assert_eq!(
        print_latex(&func("transpose", vec![a()])),
        "A^{\\mathsf{T}}"
    );
}
