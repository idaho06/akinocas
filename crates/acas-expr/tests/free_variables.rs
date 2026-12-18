//! Free variables that respect binders: the
//! bound variable of `diff`, `int`, `lim`, `sum`, `prod` and `taylor` and a limit's direction
//! are not free; bounds, points and orders are. Constants (`pi`, `e`, `i`, `inf`) are not
//! variables.

use std::collections::BTreeSet;

use acas_expr::build::{self, int, sym};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name, free_variables};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn free(text: &str) -> Vec<String> {
    let names: BTreeSet<Name> = free_variables(&typed(text));
    names.iter().map(|n| n.as_str().to_string()).collect()
}

#[test]
fn every_symbol_of_a_plain_expression_is_free_in_order() {
    assert_eq!(free("y + x^2 + a*x"), ["a", "x", "y"]);
}

#[test]
fn constants_are_not_variables() {
    assert_eq!(free("pi*x + e + inf"), ["x"]);
}

#[test]
fn a_number_has_no_free_variables() {
    assert!(free("2 + 3/4").is_empty());
}

#[test]
fn an_integral_binds_its_variable() {
    assert_eq!(free("int(t*y, t)"), ["y"]);
}

#[test]
fn bounds_are_outside_the_binding() {
    assert_eq!(free("int(t, t, 0, a)"), ["a"]);
}

#[test]
fn a_bound_variable_free_elsewhere_stays_free() {
    assert_eq!(free("x + int(x, x)"), ["x"]);
}

#[test]
fn a_bound_variable_alone_is_not_free() {
    assert_eq!(free("x + int(t, t)"), ["x"]);
}

#[test]
fn the_order_of_a_derivative_is_outside() {
    assert_eq!(free("diff(x^n, x, m)"), ["m", "n"]);
}

#[test]
fn a_sum_binds_its_index_but_not_its_limits() {
    assert_eq!(free("sum(k^2, k, 1, n)"), ["n"]);
}

#[test]
fn a_product_binds_its_index() {
    assert_eq!(free("prod(k, k, a, 3)"), ["a"]);
}

#[test]
fn a_limit_binds_its_variable_and_its_direction_is_no_variable() {
    assert_eq!(free("lim(a/x, x, 0, right)"), ["a"]);
    assert_eq!(free("lim(a/x, x, 0, left)"), ["a"]);
}

#[test]
fn a_limit_point_is_outside() {
    assert_eq!(free("lim(x, x, p)"), ["p"]);
}

#[test]
fn taylor_binds_its_variable_but_not_point_or_order() {
    assert_eq!(free("taylor(sin(x), x, p, n)"), ["n", "p"]);
}

#[test]
fn nested_binders_each_bind_their_own_variable() {
    assert_eq!(free("diff(int(t*y*z, t), y)"), ["z"]);
}

#[test]
fn a_vector_in_a_non_solve_binders_variable_child_binds_nothing() {
    // Only `solve` takes a vector of unknowns in child 1; for any other binder a vector there
    // binds nothing, so the body's `k` is free and `bound_variables` is empty.
    for text in ["sum(k, [k], 1, 3)", "prod(k, [k], 1, 3)", "diff(k, [k], 2)"] {
        assert!(typed(text).bound_variables().is_empty(), "{text}");
        assert_eq!(free(text), ["k"], "{text}");
    }
}

#[test]
fn solve_binds_every_unknown_in_its_vector() {
    let e = typed("solve(x + y = 0, [x, y])");
    let bound: Vec<&str> = e
        .bound_variables()
        .iter()
        .map(|n| n.as_str())
        .collect();
    assert_eq!(bound, ["x", "y"]);
    assert_eq!(free("solve(x + y = 0, [x, y])"), Vec::<String>::new());
    assert_eq!(free("solve(x + y = a, [x, y])"), ["a"]);
}

#[test]
fn a_binder_function_application_binds_like_the_parsed_head() {
    // A `Fn("diff")` node binds child 1 in child 0 exactly like the `Head::Diff` node the same
    // text parses to, so the free-variable set survives a print/parse round trip.
    for (built, text) in [
        (
            build::func(
                "diff",
                vec![build::pow(sym("x"), int(2)), sym("x"), int(1)],
            ),
            "diff(x^2, x, 1)",
        ),
        (
            build::func(
                "sum",
                vec![
                    build::mul(vec![sym("k"), sym("n")]),
                    sym("k"),
                    int(1),
                    sym("n"),
                ],
            ),
            "sum(k*n, k, 1, n)",
        ),
        (
            build::func("vector", vec![sym("k"), sym("k"), int(3)]),
            "vector(k, k, 3)",
        ),
    ] {
        assert_eq!(
            free_variables(&built),
            free_variables(&typed(text)),
            "{text}"
        );
    }
    let built = build::func(
        "diff",
        vec![build::pow(sym("x"), int(2)), sym("x"), int(1)],
    );
    assert!(free_variables(&built).is_empty());
}
