//! Tree substitution. Results are compared as trees:
//! substitution does not simplify and keeps inserted values as their own nodes.

use acas_expr::build::*;
use acas_expr::{
    Expr, Head, free_variables, parse_canonical, print_canonical, substitute, substitute_text,
};

fn pairs(list: &[(Expr, Expr)]) -> Vec<(Expr, Expr)> {
    list.to_vec()
}

fn sub(expr: &Expr, list: &[(Expr, Expr)]) -> Expr {
    substitute(expr, &pairs(list))
}

fn integral(body: Expr, var: &str) -> Expr {
    node(Head::Integral, vec![body, sym(var)])
}

fn definite(body: Expr, var: &str, a: Expr, b: Expr) -> Expr {
    node(Head::Integral, vec![body, sym(var), a, b])
}

// ---------------------------------------------------------------- basics

#[test]
fn no_pairs_change_nothing() {
    let e = add(vec![pow(sym("x"), int(2)), sym("y")]);
    assert_eq!(sub(&e, &[]), e);
}

#[test]
fn a_symbol_is_replaced_everywhere_and_nothing_is_simplified() {
    let e = add(vec![pow(sym("x"), int(2)), sym("x")]);
    assert_eq!(
        sub(&e, &[(sym("x"), int(2))]),
        add(vec![pow(int(2), int(2)), int(2)])
    );
}

#[test]
fn pairs_apply_simultaneously() {
    let e = add(vec![sym("x"), neg(sym("y"))]);
    assert_eq!(
        sub(&e, &[(sym("x"), sym("y")), (sym("y"), sym("x"))]),
        add(vec![sym("y"), neg(sym("x"))])
    );
}

#[test]
fn an_inserted_value_is_not_searched_again() {
    let x_plus_1 = add(vec![sym("x"), int(1)]);
    assert_eq!(
        sub(&pow(sym("x"), int(2)), &[(sym("x"), x_plus_1.clone())]),
        pow(x_plus_1, int(2))
    );
}

#[test]
fn a_compound_pattern_matches_equal_subtrees_only() {
    let x2 = pow(sym("x"), int(2));
    let e = add(vec![x2.clone(), func("sin", vec![x2.clone()]), sym("x")]);
    assert_eq!(
        sub(&e, &[(x2, sym("u"))]),
        add(vec![sym("u"), func("sin", vec![sym("u")]), sym("x")])
    );
}

#[test]
fn the_outermost_match_wins_then_the_first_pair() {
    let x_plus_1 = add(vec![sym("x"), int(1)]);
    let e = func("sin", vec![x_plus_1.clone()]);
    // The whole `x + 1` matches before its child `x` is looked at.
    assert_eq!(
        sub(&e, &[(sym("x"), sym("w")), (x_plus_1.clone(), sym("z"))]),
        func("sin", vec![sym("z")])
    );
    // Two patterns equal to the same subtree: the first pair is used.
    assert_eq!(
        sub(&sym("x"), &[(sym("x"), int(1)), (sym("x"), int(2))]),
        int(1)
    );
}

#[test]
fn a_sum_inserted_into_a_sum_stays_nested() {
    let e = add(vec![sym("a"), sym("d")]);
    let b_plus_c = add(vec![sym("b"), sym("c")]);
    assert_eq!(
        sub(&e, &[(sym("a"), b_plus_c.clone())]),
        add(vec![b_plus_c, sym("d")])
    );
}

#[test]
fn relations_and_vectors_are_substituted_inside() {
    let e = eq(pow(sym("x"), int(3)), neg(int(8)));
    assert_eq!(
        sub(&e, &[(sym("x"), neg(int(2)))]),
        eq(pow(neg(int(2)), int(3)), neg(int(8)))
    );
    let v = vector(vec![sym("x"), sym("y")]);
    assert_eq!(
        sub(&v, &[(sym("y"), int(3))]),
        vector(vec![sym("x"), int(3)])
    );
}

#[test]
fn a_symbol_pattern_never_matches_a_function_name() {
    let e = call("f", vec![sym("x")]);
    assert_eq!(sub(&e, &[(sym("f"), sym("g"))]), e);
    assert_eq!(sub(&e, &[(sym("x"), int(1))]), call("f", vec![int(1)]));
    let s = func("sin", vec![sym("sin")]);
    assert_eq!(sub(&s, &[(sym("sin"), int(0))]), func("sin", vec![int(0)]));
}

#[test]
fn the_whole_expression_can_match() {
    let e = add(vec![sym("a"), sym("b")]);
    assert_eq!(sub(&e, &[(e.clone(), sym("s"))]), sym("s"));
}

// ---------------------------------------------------------------- bound variables (P)

#[test]
fn an_integrals_variable_is_bound_in_its_body() {
    let e = integral(mul(vec![sym("a"), sym("x")]), "x");
    assert_eq!(
        sub(&e, &[(sym("x"), int(2)), (sym("a"), int(3))]),
        integral(mul(vec![int(3), sym("x")]), "x")
    );
}

#[test]
fn a_definite_integrals_bounds_are_outside_the_binding() {
    let e = definite(sym("x"), "x", sym("a"), sym("x"));
    assert_eq!(
        sub(&e, &[(sym("a"), int(0)), (sym("x"), int(5))]),
        definite(sym("x"), "x", int(0), int(5))
    );
}

#[test]
fn a_pattern_containing_the_bound_variable_does_not_match_in_the_body() {
    let x2 = pow(sym("x"), int(2));
    let e = add(vec![x2.clone(), integral(x2.clone(), "x")]);
    assert_eq!(
        sub(&e, &[(x2.clone(), sym("u"))]),
        add(vec![sym("u"), integral(x2, "x")])
    );
}

#[test]
fn a_pattern_without_the_bound_variable_matches_in_the_body() {
    let a2 = pow(sym("a"), int(2));
    let e = integral(mul(vec![a2.clone(), sym("x")]), "x");
    assert_eq!(
        sub(&e, &[(a2, sym("c"))]),
        integral(mul(vec![sym("c"), sym("x")]), "x")
    );
}

#[test]
fn a_sum_and_a_product_bind_their_index() {
    for head in [Head::Sum, Head::Product] {
        let e = node(
            head.clone(),
            vec![mul(vec![sym("k"), sym("n")]), sym("k"), int(1), sym("n")],
        );
        assert_eq!(
            sub(&e, &[(sym("k"), int(2)), (sym("n"), int(10))]),
            node(
                head,
                vec![mul(vec![sym("k"), int(10)]), sym("k"), int(1), int(10)]
            )
        );
    }
}

#[test]
fn a_derivative_binds_its_variable_but_not_its_order() {
    let e = node(
        Head::Diff,
        vec![pow(sym("x"), sym("n")), sym("x"), sym("n")],
    );
    assert_eq!(
        sub(&e, &[(sym("x"), int(2)), (sym("n"), int(3))]),
        node(Head::Diff, vec![pow(sym("x"), int(3)), sym("x"), int(3)])
    );
}

#[test]
fn a_limit_binds_its_variable_and_keeps_its_direction() {
    let e = node(
        Head::Limit,
        vec![div(int(1), sym("x")), sym("x"), sym("p"), sym("left")],
    );
    assert_eq!(
        sub(
            &e,
            &[
                (sym("x"), int(1)),
                (sym("p"), int(0)),
                (sym("left"), int(9))
            ]
        ),
        node(
            Head::Limit,
            vec![div(int(1), sym("x")), sym("x"), int(0), sym("left")]
        )
    );
    let two_sided = node(Head::Limit, vec![sym("x"), sym("x"), sym("p")]);
    assert_eq!(
        sub(&two_sided, &[(sym("p"), int(0))]),
        node(Head::Limit, vec![sym("x"), sym("x"), int(0)])
    );
}

#[test]
fn a_taylor_polynomial_binds_its_variable_only() {
    let e = node(
        Head::Taylor,
        vec![func("exp", vec![sym("x")]), sym("x"), sym("p"), sym("n")],
    );
    assert_eq!(
        sub(
            &e,
            &[(sym("x"), int(7)), (sym("p"), int(0)), (sym("n"), int(4))]
        ),
        node(
            Head::Taylor,
            vec![func("exp", vec![sym("x")]), sym("x"), int(0), int(4)]
        )
    );
}

#[test]
fn a_binder_with_another_variable_does_not_shield_x() {
    let e = integral(mul(vec![sym("x"), sym("t")]), "t");
    assert_eq!(
        sub(&e, &[(sym("x"), int(2))]),
        integral(mul(vec![int(2), sym("t")]), "t")
    );
}

#[test]
fn a_bound_variable_child_that_is_not_a_symbol_is_still_never_replaced() {
    // `diff(x, x+1, 2)` binds no plain symbol (child 1 is not a `Sym`), yet child 1 is the
    // bound-variable child and is never replaced; the body and the outside children are
    // substituted.
    let e = node(
        Head::Diff,
        vec![sym("x"), add(vec![sym("x"), int(1)]), int(2)],
    );
    assert_eq!(
        sub(&e, &[(sym("x"), int(9))]),
        node(
            Head::Diff,
            vec![int(9), add(vec![sym("x"), int(1)]), int(2)]
        )
    );
}

#[test]
fn a_vector_in_a_non_solve_binders_variable_child_is_kept_but_binds_nothing() {
    // Only `solve` binds a vector of unknowns; `sum(k, [k], 1, 3)` binds nothing, so the body's
    // `k` is replaced — while child 1 is still the bound-variable child and is kept as is.
    let e = node(
        Head::Sum,
        vec![sym("k"), vector(vec![sym("k")]), int(1), int(3)],
    );
    assert_eq!(
        sub(&e, &[(sym("k"), int(9))]),
        node(
            Head::Sum,
            vec![int(9), vector(vec![sym("k")]), int(1), int(3)]
        )
    );
}

#[test]
fn a_binder_function_application_protects_its_variable_like_the_parsed_head() {
    // A `Fn("diff")` node binds child 1 in child 0 exactly like the `Head::Diff` node the same
    // text parses to, so substitution is stable across a print/parse round trip.
    let built = func("diff", vec![pow(sym("x"), int(2)), sym("x"), int(1)]);
    assert_eq!(sub(&built, &[(sym("x"), int(9))]), built);
    let parsed = node(Head::Diff, vec![pow(sym("x"), int(2)), sym("x"), int(1)]);
    assert_eq!(sub(&parsed, &[(sym("x"), int(9))]), parsed);
    // The children outside the binding are still substituted.
    let built = func("diff", vec![sym("n"), sym("x"), sym("n")]);
    assert_eq!(
        sub(&built, &[(sym("n"), int(3))]),
        func("diff", vec![int(3), sym("x"), int(3)])
    );
}

// ---------------------------------------------------------------- textual substitution
// `substitute_text` replaces everywhere, a binder's variable included: a function call's
// argument is pasted into the function's body.

fn text(expr: &Expr, list: &[(Expr, Expr)]) -> Expr {
    substitute_text(expr, &pairs(list))
}

#[test]
fn textual_substitution_replaces_the_variable_of_a_derivative_and_its_body() {
    let e = node(Head::Diff, vec![pow(sym("x"), int(3)), sym("x"), int(1)]);
    assert_eq!(
        text(&e, &[(sym("x"), int(2))]),
        node(Head::Diff, vec![pow(int(2), int(3)), int(2), int(1)])
    );
    assert_eq!(
        text(&e, &[(sym("x"), sym("y"))]),
        node(Head::Diff, vec![pow(sym("y"), int(3)), sym("y"), int(1)])
    );
}

#[test]
fn textual_substitution_replaces_the_variable_of_every_binder() {
    let two = || int(2);
    let cases = [
        (
            node(Head::Integral, vec![sym("x"), sym("x"), sym("x"), int(5)]),
            node(Head::Integral, vec![two(), two(), two(), int(5)]),
        ),
        (
            node(Head::Sum, vec![sym("x"), sym("x"), int(1), sym("x")]),
            node(Head::Sum, vec![two(), two(), int(1), two()]),
        ),
        (
            node(Head::Product, vec![sym("x"), sym("x"), int(1), int(3)]),
            node(Head::Product, vec![two(), two(), int(1), int(3)]),
        ),
        (
            node(Head::Taylor, vec![sym("x"), sym("x"), int(0), int(3)]),
            node(Head::Taylor, vec![two(), two(), int(0), int(3)]),
        ),
        (
            func("vector", vec![sym("x"), sym("x"), int(3)]),
            func("vector", vec![two(), two(), int(3)]),
        ),
        (
            func("iterates", vec![sym("x"), sym("x"), int(1), int(3)]),
            func("iterates", vec![two(), two(), int(1), int(3)]),
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(text(&input, &[(sym("x"), int(2))]), expected, "{input:?}");
    }
}

#[test]
fn textual_substitution_keeps_a_limits_direction() {
    let e = node(Head::Limit, vec![sym("x"), sym("x"), int(0), sym("left")]);
    assert_eq!(
        text(&e, &[(sym("x"), int(2))]),
        node(Head::Limit, vec![int(2), int(2), int(0), sym("left")])
    );
    // The direction is a word: a pattern equal to it does not match.
    assert_eq!(text(&e, &[(sym("left"), int(9))]), e);
}

#[test]
fn textual_substitution_keeps_a_declarations_domain_and_interval() {
    let e = declare("x", "real", "positive");
    assert_eq!(
        text(&e, &[(sym("x"), sym("y"))]),
        declare("y", "real", "positive")
    );
}

#[test]
fn textual_substitution_is_substitution_outside_binders() {
    let e = add(vec![
        pow(sym("x"), int(2)),
        mul(vec![sym("y"), sym("x")]),
        func("sin", vec![sym("x")]),
    ]);
    let list = [(sym("x"), add(vec![sym("y"), int(1)])), (sym("y"), int(4))];
    assert_eq!(text(&e, &list), sub(&e, &list));
}

#[test]
fn textual_substitution_is_simultaneous_and_the_first_pair_wins() {
    let e = node(
        Head::Diff,
        vec![add(vec![sym("x"), sym("y")]), sym("x"), int(1)],
    );
    assert_eq!(
        text(&e, &[(sym("x"), sym("y")), (sym("y"), sym("x"))]),
        node(
            Head::Diff,
            vec![add(vec![sym("y"), sym("x")]), sym("y"), int(1)]
        )
    );
    assert_eq!(
        text(&sym("x"), &[(sym("x"), int(1)), (sym("x"), int(2))]),
        int(1)
    );
    // An inserted value is not searched again.
    assert_eq!(
        text(&sym("x"), &[(sym("x"), add(vec![sym("x"), int(1)]))]),
        add(vec![sym("x"), int(1)])
    );
}

// ---------------------------------------------------------------- lists

#[test]
fn a_substituted_list_is_the_tree_its_text_reads_back_as() {
    let list = |text: &str| parse_canonical(text).expect(text);
    for (expr, value, expected) in [
        ("[y, y]", "[1, 2]", "[[1, 2], [1, 2]]"),
        ("[[y, 0], [0, 1]]", "[1, 2]", "[[[1, 2], 0], [0, 1]]"),
        ("[[y, 2], [3, 4]]", "x = 1", "[[x = 1, 2], [3, 4]]"),
        ("[y, 1]", "[1, 2]", "[[1, 2], 1]"),
    ] {
        let got = sub(&list(expr), &[(sym("y"), list(value))]);
        assert_eq!(print_canonical(&got), expected, "{expr}");
        assert_eq!(got, list(expected), "{expr} with y = {value}");
    }
}

// ---------------------------------------------------------------- RootOf

/// `text` as read back from canonical text, where an engine name is a `Call`, and as the engine
/// builds it, where it is a `Fn`.
fn both_heads(text: &str) -> [Expr; 2] {
    let read = parse_canonical(text).expect(text);
    let built = match &read {
        Expr::Node(Head::Call(name), children) => func(name.as_str(), children.clone()),
        other => panic!("{text} is not a call: {other:?}"),
    };
    [read, built]
}

fn free(expr: &Expr) -> Vec<String> {
    free_variables(expr)
        .iter()
        .map(|name| name.as_str().to_owned())
        .collect()
}

#[test]
fn a_root_of_binds_the_variable_of_its_polynomial() {
    for text in ["RootOf(x^5 + 3*x - 5, 4)", "RootOf(x^5 + e*x - pi, 0)"] {
        for root in both_heads(text) {
            assert_eq!(free(&root), Vec::<String>::new(), "{text}");
            assert_eq!(sub(&root, &[(sym("x"), int(2))]), root, "{text}");
        }
    }
}

#[test]
fn a_root_of_with_a_named_variable_leaves_the_parameters_free() {
    for root in both_heads("RootOf(x^5 + a*x - 5, x, 1)") {
        assert_eq!(free(&root), ["a"]);
        let got = sub(&root, &[(sym("x"), int(2)), (sym("a"), int(3))]);
        assert_eq!(print_canonical(&got), "RootOf(x^5 + 3*x - 5, x, 1)");
    }
}

#[test]
fn a_root_of_with_several_symbols_and_no_variable_binds_nothing() {
    for root in both_heads("RootOf(x^5 + a*x - 5, 1)") {
        assert_eq!(free(&root), ["a", "x"]);
    }
}
