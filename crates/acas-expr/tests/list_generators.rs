//! `vector` and `iterates`: built-in names whose first argument is the body and whose second is
//! the variable it is bound in, so free variables, substitution and canonical text treat them
//! like `sum`.

use std::collections::BTreeSet;

use acas_expr::ast::BinderRole;
use acas_expr::build::*;
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::{
    Expr, Name, ParseErrorKind, free_variables, is_normal_form, parse_canonical, print_canonical,
    print_latex, substitute,
};

fn ctx(mode: InputMode) -> ParseContext<'static> {
    ParseContext {
        input_mode: mode,
        ..Default::default()
    }
}

fn p(text: &str) -> Expr {
    let e = parse(text, &ctx(InputMode::Word)).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert!(is_normal_form(&e), "{text}: {e:?}");
    e
}

fn k() -> Expr {
    sym("k")
}

fn free(expr: &Expr) -> Vec<String> {
    let names: BTreeSet<Name> = free_variables(expr);
    names.iter().map(|n| n.as_str().to_owned()).collect()
}

#[test]
fn vector_takes_three_four_or_five_arguments() {
    assert_eq!(
        p("vector(k^2, k, 5)"),
        func("vector", vec![pow(k(), int(2)), k(), int(5)])
    );
    assert_eq!(
        p("vector(k^2, k, 1, 5)"),
        func("vector", vec![pow(k(), int(2)), k(), int(1), int(5)])
    );
    assert_eq!(
        p("vector(k, k, 2, 10, 3)"),
        func("vector", vec![k(), k(), int(2), int(10), int(3)])
    );
}

#[test]
fn iterates_takes_four_arguments() {
    assert_eq!(
        p("iterates(1+1/x, x, 1, 4)"),
        func(
            "iterates",
            vec![
                add(vec![int(1), div(int(1), sym("x"))]),
                sym("x"),
                int(1),
                int(4)
            ]
        )
    );
}

#[test]
fn the_names_are_functions_in_character_mode_too() {
    let character = ctx(InputMode::Character);
    let e = parse("vector(k n, k, 1, 10)", &character).expect("parses");
    assert_eq!(
        e,
        func(
            "vector",
            vec![mul(vec![k(), sym("n")]), k(), int(1), int(10)]
        )
    );
    let e = parse("iterates(cos x, x, 0.3, 4)", &character).expect("parses");
    assert_eq!(
        e,
        func(
            "iterates",
            vec![func("cos", vec![sym("x")]), sym("x"), dec(3, -1), int(4)]
        )
    );
}

#[test]
fn a_wrong_argument_count_is_an_error_naming_the_function() {
    for (text, name, found) in [
        ("vector(k, k)", "vector", 2),
        ("vector(k, k, 1, 2, 3, 4)", "vector", 6),
        ("iterates(x, x, 1)", "iterates", 3),
        ("iterates(x, x, 1, 2, 3)", "iterates", 5),
    ] {
        let err = parse(text, &ctx(InputMode::Word)).expect_err(text);
        assert_eq!(
            err.kind,
            ParseErrorKind::ArgumentCount {
                name: name.into(),
                found
            },
            "{text}"
        );
    }
}

#[test]
fn the_canonical_text_round_trips() {
    for text in [
        "vector(k^2, k, 1, 5)",
        "vector(k, k, 5)",
        "vector(k, k, 2, 10, 3)",
        "iterates(1 + 1/x, x, 1, 4)",
    ] {
        let e = p(text);
        assert_eq!(print_canonical(&e), text);
        assert_eq!(parse_canonical(text), Ok(e), "{text}");
    }
}

#[test]
fn the_second_argument_is_bound_and_the_rest_are_free() {
    assert_eq!(free(&p("vector(k^2*n, k, 1, m)")), ["m", "n"]);
    assert_eq!(free(&p("vector(k^2, k, 5)")), Vec::<String>::new());
    assert_eq!(free(&p("iterates(x + a, x, b, 3)")), ["a", "b"]);
}

#[test]
fn the_children_have_binder_roles() {
    let e = p("vector(k^2, k, 1, 5)");
    assert_eq!(e.binder_role(0), Some(BinderRole::Body));
    assert_eq!(e.binder_role(1), Some(BinderRole::BoundVariable));
    assert_eq!(e.binder_role(2), Some(BinderRole::Outside));
    assert_eq!(e.binder_role(3), Some(BinderRole::Outside));
    assert_eq!(e.bound_variable(), Some(&Name::new("k")));
    let e = p("iterates(x + a, x, b, 3)");
    assert_eq!(e.binder_role(0), Some(BinderRole::Body));
    assert_eq!(e.binder_role(1), Some(BinderRole::BoundVariable));
    assert_eq!(e.bound_variable(), Some(&Name::new("x")));
    // A plain function is not a binder.
    assert_eq!(p("sin(x)").binder_role(0), None);
}

#[test]
fn substitution_keeps_the_bound_variable_and_replaces_the_rest() {
    let e = p("vector(k^2*n, k, 1, m)");
    // The pattern naming the bound variable does not match in the body, the free ones are
    // replaced in the body and the bounds.
    let got = substitute(&e, &[(k(), int(7)), (sym("n"), int(2)), (sym("m"), int(9))]);
    assert_eq!(
        got,
        func(
            "vector",
            vec![mul(vec![pow(k(), int(2)), int(2)]), k(), int(1), int(9)]
        )
    );
}

#[test]
fn the_latex_form_names_the_function() {
    let latex = print_latex(&p("vector(k^2, k, 1, 5)"));
    assert!(latex.contains("vector"), "{latex}");
    let latex = print_latex(&p("iterates(1+1/x, x, 1, 4)"));
    assert!(latex.contains("iterates"), "{latex}");
}
