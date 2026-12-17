//! `iterate`, `iterates` without a count, `solve`, `factor`, `expand` and the empty list: built-in
//! function names in every input mode, with the arities the engine gives them. `iterate`, `iterates`
//! and `solve` bind their second argument, so free variables, substitution and canonical text
//! treat them like `sum`.

use std::collections::BTreeSet;

use acas_expr::ast::BinderRole;
use acas_expr::build::*;
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::{
    Expr, MathTheme, Name, ParseErrorKind, free_variables, is_normal_form, parse_canonical,
    print_canonical, print_latex, print_mathml, substitute,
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

fn free(expr: &Expr) -> Vec<String> {
    let names: BTreeSet<Name> = free_variables(expr);
    names.iter().map(|n| n.as_str().to_owned()).collect()
}

fn x() -> Expr {
    sym("x")
}

fn y() -> Expr {
    sym("y")
}

#[test]
fn iterate_takes_four_arguments() {
    let expected = func(
        "iterate",
        vec![add(vec![int(1), div(int(1), x())]), x(), int(1), int(4)],
    );
    assert_eq!(p("iterate(1+1/x, x, 1, 4)"), expected);
}

#[test]
fn iterates_takes_three_or_four_arguments() {
    let body = add(vec![int(1), div(int(1), x())]);
    assert_eq!(
        p("iterates(1+1/x, x, 1)"),
        func("iterates", vec![body.clone(), x(), int(1)])
    );
    assert_eq!(
        p("iterates(1+1/x, x, 1, 4)"),
        func("iterates", vec![body, x(), int(1), int(4)])
    );
}

#[test]
fn solve_takes_an_equation_and_the_unknown() {
    let sin_half = eq(func("sin", vec![x()]), div(int(1), int(2)));
    assert_eq!(
        p("solve(sin(x) = 1/2, x)"),
        func("solve", vec![sin_half, x()])
    );
}

#[test]
fn solve_takes_a_system_and_a_vector_of_unknowns() {
    let system = vector(vec![
        eq(add(vec![x(), y()]), int(27)),
        eq(add(vec![x(), neg(y())]), int(5)),
    ]);
    assert_eq!(
        p("solve([x+y = 27, x-y = 5], [x, y])"),
        func("solve", vec![system, vector(vec![x(), y()])])
    );
    assert_eq!(
        p("solve(x+y = 27, [x, y])"),
        func(
            "solve",
            vec![eq(add(vec![x(), y()]), int(27)), vector(vec![x(), y()])]
        )
    );
}

#[test]
fn factor_and_expand_take_one_argument() {
    assert_eq!(
        p("factor(x^2 - 1)"),
        func("factor", vec![add(vec![pow(x(), int(2)), neg(int(1))])])
    );
    assert_eq!(
        p("expand((x+1)^3)"),
        func("expand", vec![pow(add(vec![x(), int(1)]), int(3))])
    );
}

#[test]
fn the_names_are_functions_in_character_mode_too() {
    let character = ctx(InputMode::Character);
    for (text, name) in [
        ("solve(x^2 = 4, x)", "solve"),
        ("factor(x^2 - 1)", "factor"),
        ("expand((x+1)^3)", "expand"),
        ("iterate(cos x, x, 0.3, 4)", "iterate"),
        ("iterates(cos x, x, 0.3)", "iterates"),
    ] {
        let e = parse(text, &character).unwrap_or_else(|e| panic!("{text}: {e}"));
        let Expr::Node(acas_expr::Head::Fn(head), _) = &e else {
            panic!("{text}: not a function application: {e:?}");
        };
        assert_eq!(head.as_str(), name, "{text}");
    }
}

#[test]
fn a_wrong_argument_count_is_an_error_naming_the_function() {
    for (text, name, found) in [
        ("iterate(x, x, 1)", "iterate", 3),
        ("iterate(x, x, 1, 2, 3)", "iterate", 5),
        ("iterates(x, x)", "iterates", 2),
        ("iterates(x, x, 1, 2, 3)", "iterates", 5),
        ("solve(x = 1)", "solve", 1),
        ("solve(x = 1, x, y)", "solve", 3),
        ("factor(x, x)", "factor", 2),
        ("expand(x, x)", "expand", 2),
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
        "iterate(1 + 1/x, x, 1, 4)",
        "iterates(1 + 1/x, x, 1)",
        "solve(sin(x) = 1/2, x)",
        "solve([x + y = 27, x - y = 5], [x, y])",
        "factor(x^2 - 1)",
        "expand((x + 1)^3)",
    ] {
        let e = p(text);
        assert_eq!(print_canonical(&e), text);
        assert_eq!(parse_canonical(text), Ok(e), "{text}");
    }
}

#[test]
fn the_second_argument_is_bound_and_the_rest_are_free() {
    assert_eq!(free(&p("iterate(x + a, x, b, 3)")), ["a", "b"]);
    assert_eq!(free(&p("iterates(x + a, x, b)")), ["a", "b"]);
    assert_eq!(free(&p("solve(x^2 = a, x)")), ["a"]);
    assert_eq!(
        free(&p("solve([x + y = a, x - y = b], [x, y])")),
        ["a", "b"]
    );
    assert_eq!(free(&p("factor(x^2 - a)")), ["a", "x"]);
    assert_eq!(free(&p("expand((x + a)^2)")), ["a", "x"]);
}

#[test]
fn the_unknown_of_solve_has_a_binder_role() {
    let e = p("solve(x^2 = a, x)");
    assert_eq!(e.binder_role(0), Some(BinderRole::Body));
    assert_eq!(e.binder_role(1), Some(BinderRole::BoundVariable));
    assert_eq!(e.bound_variable(), Some(&Name::new("x")));
    // A plain function is not a binder.
    assert_eq!(p("factor(x^2 - 1)").binder_role(0), None);
}

#[test]
fn substitution_keeps_the_unknowns_and_replaces_the_rest() {
    let e = p("solve([x + y = a, x - y = b], [x, y])");
    let got = substitute(&e, &[(x(), int(7)), (y(), int(8)), (sym("a"), int(2))]);
    assert_eq!(
        got,
        p("solve([x + y = 2, x - y = b], [x, y])"),
        "the unknowns stay and a is replaced"
    );
    let e = p("solve(x^2 = a, x)");
    assert_eq!(
        substitute(&e, &[(x(), int(7)), (sym("a"), int(4))]),
        p("solve(x^2 = 4, x)")
    );
    let e = p("iterates(x + a, x, b)");
    assert_eq!(
        substitute(&e, &[(x(), int(7)), (sym("b"), int(1))]),
        p("iterates(x + a, x, 1)")
    );
}

#[test]
fn the_latex_form_names_the_function() {
    for (text, name) in [
        ("iterate(1+1/x, x, 1, 4)", "iterate"),
        ("iterates(1+1/x, x, 1)", "iterates"),
        ("solve(x^2 = 4, x)", "solve"),
        ("factor(x^2 - 1)", "factor"),
        ("expand((x+1)^3)", "expand"),
    ] {
        let latex = print_latex(&p(text));
        assert!(latex.contains(name), "{text}: {latex}");
    }
}

#[test]
fn the_empty_list_is_a_value() {
    for mode in [InputMode::Character, InputMode::Word] {
        for text in ["[]", "[ ]"] {
            let e = parse(text, &ctx(mode)).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(e, vector(Vec::new()), "{text}");
            assert!(is_normal_form(&e), "{text}");
        }
    }
}

#[test]
fn the_empty_list_prints_and_round_trips() {
    let empty = vector(Vec::new());
    assert_eq!(print_canonical(&empty), "[]");
    assert_eq!(parse_canonical("[]"), Ok(empty.clone()));
    assert!(!print_latex(&empty).is_empty());
    assert!(!print_mathml(&empty, None, &MathTheme::default()).is_empty());
    // Inside a longer expression and as a function argument.
    let e = parse_canonical("f([])").expect("a call of one argument");
    assert_eq!(print_canonical(&e), "f([])");
    assert_eq!(free(&p("[]")), Vec::<String>::new());
}
