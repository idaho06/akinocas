//! Matrix function names and the transpose backquote. Character mode (the default).
//! The transpose is its own head, `Head::Transpose`.

use acas_expr::build::*;
use acas_expr::parser::ParseContext;
use acas_expr::{
    Expr, Head, MathTheme, is_normal_form, parse_canonical, print_canonical, print_latex,
    print_mathml,
};

mod common;
use common::{parse_err, parse_ok, word_ctx};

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
    // The matrix names, lowercase as the other built-ins; known in character mode, so
    // `det` is not d·e·t.
    for name in ["det", "row_reduce", "eigenvalues"] {
        assert_eq!(p(&format!("{name}(A)")), func(name, vec![a()]), "{name}");
    }
}

#[test]
fn the_backquote_is_postfix_transpose() {
    // The transpose is a postfix backquote, stored as `Head::Transpose`; a typed
    // one-argument `transpose(A)` is the same node.
    assert_eq!(p("A`"), transpose(a()));
    assert_eq!(p("[[1, 2], [3, 4]]`"), transpose(m()));
    assert_eq!(p("transpose(A)"), transpose(a()));
    // It binds like `!`: tighter than `^` and products, and it repeats.
    assert_eq!(p("2*A`"), mul(vec![int(2), transpose(a())]));
    assert_eq!(p("A``"), transpose(transpose(a())));
    assert_eq!(p("(A + B)`"), transpose(add(vec![a(), sym("B")])));
}

#[test]
fn transpose_prints_as_a_backquote() {
    assert_eq!(print_canonical(&transpose(a())), "A`");
    assert_eq!(print_canonical(&transpose(m())), "[[1, 2], [3, 4]]`");
    assert_eq!(
        print_canonical(&transpose(add(vec![a(), sym("B")]))),
        "(A + B)`"
    );
}

#[test]
fn transpose_round_trips_through_canonical_text() {
    for e in [
        transpose(a()),
        transpose(m()),
        transpose(add(vec![a(), sym("B")])),
        mul(vec![int(2), transpose(a())]),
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
    assert_eq!(print_latex(&transpose(a())), "A^{\\mathsf{T}}");
}

#[test]
fn transpose_in_latex_parenthesises_a_sum_and_a_power_base() {
    assert_eq!(
        print_latex(&transpose(add(vec![a(), sym("B")]))),
        "(A + B)^{\\mathsf{T}}"
    );
    assert_eq!(
        print_latex(&pow(transpose(a()), int(2))),
        "(A^{\\mathsf{T}})^{2}"
    );
}

#[test]
fn transpose_in_mathml_is_a_superscript_t() {
    let ml = |e: &Expr| print_mathml(e, None, &MathTheme::default());
    assert_eq!(
        ml(&transpose(a())),
        r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mrow><msup><mi>A</mi><mi mathvariant="sans-serif">T</mi></msup></mrow></math>"#
    );
    assert_eq!(
        ml(&transpose(add(vec![a(), sym("B")]))),
        r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mrow><msup><mrow><mo>(</mo><mrow><mi>A</mi><mo>+</mo><mi>B</mi></mrow><mo>)</mo></mrow><mi mathvariant="sans-serif">T</mi></msup></mrow></math>"#
    );
}

#[test]
fn transpose_has_exactly_one_child_in_normal_form() {
    assert!(is_normal_form(&transpose(a())));
    assert!(!is_normal_form(&Expr::Node(Head::Transpose, vec![])));
    assert!(!is_normal_form(&Expr::Node(
        Head::Transpose,
        vec![a(), sym("B")]
    )));
}

#[test]
fn transpose_takes_exactly_one_argument() {
    // `transpose` is a known one-argument name, so two arguments are refused.
    let err = parse_err("transpose(A, B)", &ParseContext::default());
    assert_eq!(
        err.to_string(),
        "transpose cannot take 2 argument(s) at bytes 0..15"
    );
}

#[test]
fn charpoly_is_a_matrix_function_of_one_or_two_arguments() {
    for ctx in [ParseContext::default(), word_ctx()] {
        assert_eq!(parse_ok("charpoly(A)", &ctx), func("charpoly", vec![a()]));
        assert_eq!(
            parse_ok("charpoly(A, x)", &ctx),
            func("charpoly", vec![a(), sym("x")])
        );
        parse_err("charpoly(A, x, y)", &ctx);
    }
}
