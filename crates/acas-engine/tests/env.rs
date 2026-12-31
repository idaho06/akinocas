//! Definitions expanded before every operation.
//! Results are compared as trees: expansion does not simplify, and inserted values keep their
//! own nodes.

mod common;
use common::canon;

use acas_engine::{EngineError, Env, EnvDef};
use acas_expr::build::*;
use acas_expr::{Expr, Head};

fn env(defs: &[(Expr, Expr)]) -> Env {
    Env {
        defs: defs
            .iter()
            .map(|(target, value)| EnvDef {
                target: target.clone(),
                value: value.clone(),
            })
            .collect(),
    }
}

fn expand(defs: &[(Expr, Expr)], expr: &Expr) -> Result<Expr, EngineError> {
    env(defs).expand(expr)
}

fn recursive(name: &str) -> Result<Expr, EngineError> {
    Err(EngineError::Math(
        format!("recursive definition of {name}").into(),
    ))
}

// ---------------------------------------------------------------- variables

#[test]
fn no_definitions_change_nothing() {
    let e = add(vec![sym("a"), call("f", vec![sym("x")])]);
    assert_eq!(expand(&[], &e), Ok(e));
}

#[test]
fn a_defined_variable_is_replaced() {
    let e = add(vec![sym("a"), sym("x")]);
    assert_eq!(
        expand(&[(sym("a"), int(3))], &e),
        Ok(add(vec![int(3), sym("x")]))
    );
}

#[test]
fn values_are_expanded_until_no_defined_name_is_left() {
    // a := b + 1, b := 2: a·b → (2 + 1)·2.
    let defs = [(sym("a"), add(vec![sym("b"), int(1)])), (sym("b"), int(2))];
    assert_eq!(
        expand(&defs, &mul(vec![sym("a"), sym("b")])),
        Ok(mul(vec![add(vec![int(2), int(1)]), int(2)]))
    );
}

#[test]
fn a_name_used_twice_is_expanded_twice() {
    assert_eq!(
        expand(&[(sym("a"), int(2))], &add(vec![sym("a"), sym("a")])),
        Ok(add(vec![int(2), int(2)]))
    );
}

#[test]
fn the_order_of_definitions_does_not_matter() {
    let defs = [(sym("b"), int(2)), (sym("a"), add(vec![sym("b"), int(1)]))];
    assert_eq!(expand(&defs, &sym("a")), Ok(add(vec![int(2), int(1)])));
}

// ---------------------------------------------------------------- functions

#[test]
fn a_call_becomes_the_body_with_the_arguments() {
    let defs = [(call("f", vec![sym("x")]), pow(sym("x"), int(2)))];
    assert_eq!(
        expand(&defs, &call("f", vec![int(3)])),
        Ok(pow(int(3), int(2)))
    );
    let y1 = add(vec![sym("y"), int(1)]);
    assert_eq!(
        expand(&defs, &call("f", vec![y1.clone()])),
        Ok(pow(y1, int(2)))
    );
}

#[test]
fn parameters_are_replaced_simultaneously() {
    let defs = [(
        call("g", vec![sym("x"), sym("y")]),
        add(vec![sym("x"), neg(sym("y"))]),
    )];
    assert_eq!(
        expand(&defs, &call("g", vec![sym("y"), sym("x")])),
        Ok(add(vec![sym("y"), neg(sym("x"))]))
    );
}

#[test]
fn a_call_with_another_arity_stays() {
    let defs = [(call("f", vec![sym("x")]), pow(sym("x"), int(2)))];
    let e = call("f", vec![int(1), int(2)]);
    assert_eq!(expand(&defs, &e), Ok(e));
}

#[test]
fn an_undefined_call_stays_but_its_arguments_expand() {
    let defs = [(sym("a"), int(1))];
    assert_eq!(
        expand(&defs, &call("h", vec![sym("a")])),
        Ok(call("h", vec![int(1)]))
    );
    assert_eq!(
        expand(&defs, &func("sin", vec![sym("a")])),
        Ok(func("sin", vec![int(1)]))
    );
}

#[test]
fn definitions_may_use_each_other() {
    // f(x) := x^2, g(x) := f(x) + 1: g(2) → 2^2 + 1.
    let defs = [
        (call("f", vec![sym("x")]), pow(sym("x"), int(2))),
        (
            call("g", vec![sym("x")]),
            add(vec![call("f", vec![sym("x")]), int(1)]),
        ),
    ];
    assert_eq!(
        expand(&defs, &call("g", vec![int(2)])),
        Ok(add(vec![pow(int(2), int(2)), int(1)]))
    );
}

#[test]
fn a_function_body_may_use_a_defined_variable() {
    // f(x) := a·x, a := 3: f(2) → 3·2.
    let defs = [
        (call("f", vec![sym("x")]), mul(vec![sym("a"), sym("x")])),
        (sym("a"), int(3)),
    ];
    assert_eq!(
        expand(&defs, &call("f", vec![int(2)])),
        Ok(mul(vec![int(3), int(2)]))
    );
}

#[test]
fn a_parameter_shadows_a_defined_variable_of_the_same_name() {
    // x := 5, f(x) := x + 1: f(2) → 2 + 1, not 5 + 1.
    let defs = [
        (sym("x"), int(5)),
        (call("f", vec![sym("x")]), add(vec![sym("x"), int(1)])),
    ];
    assert_eq!(
        expand(&defs, &call("f", vec![int(2)])),
        Ok(add(vec![int(2), int(1)]))
    );
}

// ---------------------------------------------------------------- recursion guard

#[test]
fn a_self_referring_variable_is_an_error() {
    let defs = [(sym("a"), add(vec![sym("a"), int(1)]))];
    assert_eq!(expand(&defs, &sym("a")), recursive("a"));
}

#[test]
fn a_cycle_of_variables_is_an_error() {
    let defs = [(sym("a"), sym("b")), (sym("b"), sym("a"))];
    assert!(
        matches!(expand(&defs, &sym("a")), Err(EngineError::Math(m)) if m.starts_with("recursive definition of ")),
    );
}

#[test]
fn a_recursive_function_is_an_error() {
    // f(x) := f(x - 1) + 1.
    let defs = [(
        call("f", vec![sym("x")]),
        add(vec![
            call("f", vec![add(vec![sym("x"), neg(int(1))])]),
            int(1),
        ]),
    )];
    assert_eq!(expand(&defs, &call("f", vec![int(3)])), recursive("f"));
}

#[test]
fn expansions_nest_at_most_max_depth() {
    assert_eq!(Env::MAX_DEPTH, 64);
    // v0 := v1, v1 := v2, …, v(n-1) := 1.
    let chain = |n: usize| -> Vec<(Expr, Expr)> {
        (0..n)
            .map(|i| {
                let value = if i + 1 == n {
                    int(1)
                } else {
                    sym(&format!("v{}", i + 1))
                };
                (sym(&format!("v{i}")), value)
            })
            .collect()
    };
    assert_eq!(expand(&chain(10), &sym("v0")), Ok(int(1)));
    assert!(matches!(
        expand(&chain(70), &sym("v0")),
        Err(EngineError::Math(m)) if m.starts_with("recursive definition of ")
    ));
}

// ---------------------------------------------------------------- bound variables

#[test]
fn a_bound_variable_is_not_expanded_in_the_body() {
    // x := 3, a := 2: ∫ x·a dx → ∫ x·2 dx.
    let defs = [(sym("x"), int(3)), (sym("a"), int(2))];
    let e = node(
        Head::Integral,
        vec![mul(vec![sym("x"), sym("a")]), sym("x")],
    );
    assert_eq!(
        expand(&defs, &e),
        Ok(node(
            Head::Integral,
            vec![mul(vec![sym("x"), int(2)]), sym("x")]
        ))
    );
}

#[test]
fn bounds_are_outside_the_binding() {
    // x := 3: ∫_0^x x dx → ∫_0^3 x dx.
    let defs = [(sym("x"), int(3))];
    let e = node(Head::Integral, vec![sym("x"), sym("x"), int(0), sym("x")]);
    assert_eq!(
        expand(&defs, &e),
        Ok(node(
            Head::Integral,
            vec![sym("x"), sym("x"), int(0), int(3)]
        ))
    );
}

// ---------------------------------------------------------------- bound variables through definitions
// A binder's own variable stays symbolic even when a defined value or a function body reaches
// it, and a free name in a function body is captured by the binder.

#[test]
fn a_defined_value_does_not_expand_the_bound_variable() {
    // x := 3, a := x: ∫ a dx → ∫ x dx.
    let defs = [(sym("x"), int(3)), (sym("a"), sym("x"))];
    let e = node(Head::Integral, vec![sym("a"), sym("x")]);
    assert_eq!(
        expand(&defs, &e),
        Ok(node(Head::Integral, vec![sym("x"), sym("x")]))
    );
}

#[test]
fn a_function_argument_does_not_expand_the_bound_variable() {
    // f(t) := t^2, x := 3: ∫ f(x) dx → ∫ x^2 dx.
    let defs = [
        (call("f", vec![sym("t")]), pow(sym("t"), int(2))),
        (sym("x"), int(3)),
    ];
    let e = node(Head::Integral, vec![call("f", vec![sym("x")]), sym("x")]);
    assert_eq!(
        expand(&defs, &e),
        Ok(node(Head::Integral, vec![pow(sym("x"), int(2)), sym("x")]))
    );
}

#[test]
fn a_free_name_in_a_function_body_is_captured_by_the_binder() {
    // f(t) := t^2 + x, x := 3: ∫ f(2) dx → ∫ (2^2 + x) dx.
    let defs = [
        (
            call("f", vec![sym("t")]),
            add(vec![pow(sym("t"), int(2)), sym("x")]),
        ),
        (sym("x"), int(3)),
    ];
    let e = node(Head::Integral, vec![call("f", vec![int(2)]), sym("x")]);
    assert_eq!(
        expand(&defs, &e),
        Ok(node(
            Head::Integral,
            vec![add(vec![pow(int(2), int(2)), sym("x")]), sym("x")]
        ))
    );
}

#[test]
fn outside_a_binder_a_function_body_still_expands_every_name() {
    // f(t) := t^2 + x, x := 3: f(2) → 2^2 + 3.
    let defs = [
        (
            call("f", vec![sym("t")]),
            add(vec![pow(sym("t"), int(2)), sym("x")]),
        ),
        (sym("x"), int(3)),
    ];
    assert_eq!(
        expand(&defs, &call("f", vec![int(2)])),
        Ok(add(vec![pow(int(2), int(2)), int(3)]))
    );
}

// ---------------------------------------------------------------- binders in a function body
// A call's argument replaces the parameter everywhere in the body, the variable of a binder
// included; the result is not evaluated.

fn derivative_of_cube(var: &str) -> Expr {
    node(Head::Diff, vec![pow(sym(var), int(3)), sym(var), int(1)])
}

#[test]
fn an_argument_replaces_the_parameter_that_is_also_a_binders_variable() {
    // g(x) := diff(x^3, x): g(2) is the derivative evaluated at 2; g(y) → diff(y^3, y).
    let defs = [(call("g", vec![sym("x")]), derivative_of_cube("x"))];
    assert_eq!(
        expand(&defs, &call("g", vec![int(2)])),
        Ok(func(
            "iterate",
            vec![derivative_of_cube("x"), sym("x"), int(2), int(1)]
        ))
    );
    assert_eq!(
        expand(&defs, &call("g", vec![sym("y")])),
        Ok(derivative_of_cube("y"))
    );
    assert_eq!(
        expand(&defs, &call("g", vec![sym("x")])),
        Ok(derivative_of_cube("x"))
    );
}

#[test]
fn a_value_passed_for_the_index_of_a_sum_leaves_the_index() {
    // h(k) := sum(k^2, k, 1, 3): h(5) has no index to replace; h(y) renames it.
    let sum = |k: Expr| node(Head::Sum, vec![pow(k.clone(), int(2)), k, int(1), int(3)]);
    let defs = [(call("h", vec![sym("k")]), sum(sym("k")))];
    assert_eq!(expand(&defs, &call("h", vec![int(5)])), Ok(sum(sym("k"))));
    assert_eq!(expand(&defs, &call("h", vec![sym("y")])), Ok(sum(sym("y"))));
}

#[test]
fn a_parameter_in_the_bounds_of_a_binder_is_replaced_as_before() {
    // m(n) := sum(k, k, 1, n): m(3) → sum(k, k, 1, 3).
    let sum = |upper: Expr| node(Head::Sum, vec![sym("k"), sym("k"), int(1), upper]);
    let defs = [(call("m", vec![sym("n")]), sum(sym("n")))];
    assert_eq!(expand(&defs, &call("m", vec![int(3)])), Ok(sum(int(3))));
}

#[test]
fn a_defined_name_passed_for_a_bound_parameter_stays_the_variable() {
    // y := 3: g(y) → diff(y^3, y), a derivative with respect to y, not to 3.
    let defs = [
        (call("g", vec![sym("x")]), derivative_of_cube("x")),
        (sym("y"), int(3)),
    ];
    assert_eq!(
        expand(&defs, &call("g", vec![sym("y")])),
        Ok(derivative_of_cube("y"))
    );
}

// ---------------------------------------------------------------- list generators
// A solve with a vector of unknowns binds every name in the vector, so definitions do not
// expand inside the equation body or the unknowns vector.

#[test]
fn a_solve_vector_keeps_its_unknowns_symbolic() {
    // x := 3: solve(x + y = 5, [x, y]) stays solve(x + y = 5, [x, y]).
    let defs = [(sym("x"), int(3))];
    let body = eq(add(vec![sym("x"), sym("y")]), int(5));
    let unknowns = vector(vec![sym("x"), sym("y")]);
    let e = func("solve", vec![body.clone(), unknowns.clone()]);
    assert_eq!(expand(&defs, &e), Ok(e));
}

#[test]
fn a_solve_vector_expands_names_outside_its_unknowns() {
    // x := 3, a := 2: solve(a·x + y = 5, [x, y]) → solve(2·x + y = 5, [x, y]).
    let defs = [(sym("x"), int(3)), (sym("a"), int(2))];
    let body = eq(add(vec![mul(vec![sym("a"), sym("x")]), sym("y")]), int(5));
    let unknowns = vector(vec![sym("x"), sym("y")]);
    let e = func("solve", vec![body, unknowns.clone()]);
    let expected_body = eq(add(vec![mul(vec![int(2), sym("x")]), sym("y")]), int(5));
    assert_eq!(
        expand(&defs, &e),
        Ok(func("solve", vec![expected_body, unknowns]))
    );
}

// ---------------------------------------------------------------- expansion size cap
// Diamond definitions (each one twice the previous) grow the expanded tree exponentially.
// A work cap refuses the expansion before it exhausts memory.

#[test]
fn a_diamond_definition_chain_over_the_work_cap_is_too_large() {
    // a1 := x + x, a2 := a1 + a1, …: each level doubles the expanded tree.
    let mut defs: Vec<(Expr, Expr)> = vec![(sym("a1"), add(vec![sym("x"), sym("x")]))];
    for i in 2..=30 {
        let prev = sym(&format!("a{}", i - 1));
        defs.push((sym(&format!("a{i}")), add(vec![prev.clone(), prev])));
    }
    let result = expand(&defs, &sym("a30"));
    assert!(matches!(result, Err(EngineError::TooLarge(_))));
}

#[test]
fn a_shallow_diamond_chain_within_the_work_cap_expands() {
    // A small chain stays under the cap and expands normally.
    let defs = [
        (sym("a1"), add(vec![sym("x"), sym("x")])),
        (sym("a2"), add(vec![sym("a1"), sym("a1")])),
        (sym("a3"), add(vec![sym("a2"), sym("a2")])),
    ];
    let result = expand(&defs, &sym("a3"));
    assert!(result.is_ok());
}

// ---------------------------------------------------------------- variables that a helper binds

/// Expands `expr` under `defs`, each a `target := value` pair of canonical texts, and compares
/// with the canonical text `expected`.
fn assert_expands(defs: &[(&str, &str)], expr: &str, expected: &str) {
    let defs: Vec<(Expr, Expr)> = defs.iter().map(|(t, v)| (canon(t), canon(v))).collect();
    assert_eq!(expand(&defs, &canon(expr)), Ok(canon(expected)), "{expr}");
}

const TANGENT: (&str, &str) = (
    "tangent(u, x, a)",
    "iterate(u, x, a, 1) + iterate(diff(u, x), x, a, 1)*(x - a)",
);

#[test]
fn the_name_passed_for_a_bound_variable_is_not_expanded_in_the_arguments() {
    // The tangent line `2x - 1`, evaluated at the defined `x` outside the binders.
    assert_expands(
        &[("x", "3"), TANGENT],
        "tangent(x^2, x, 1)",
        "iterate(x^2, x, 1, 1) + iterate(diff(x^2, x), x, 1, 1)*(3 - 1)",
    );
    assert_expands(
        &[
            ("x", "3"),
            (
                "newton_iter(u, x, x0, n)",
                "iterates(x - u/diff(u, x), x, x0, n)",
            ),
        ],
        "newton_iter(x^2 - 2, x, 1, 2)",
        "iterates(x - (x^2 - 2)/diff(x^2 - 2, x), x, 1, 2)",
    );
}

#[test]
fn a_value_that_holds_the_name_keeps_it_too() {
    assert_expands(
        &[("x", "3"), ("u", "x^2"), ("slope(y, t)", "diff(y, t)")],
        "slope(u, x)",
        "diff(x^2, x)",
    );
}

#[test]
fn a_helper_that_passes_its_variable_to_another_helper_binds_it() {
    let defs = [
        ("x", "3"),
        ("inner(u, v)", "diff(u, v)"),
        ("outer(u, v)", "inner(u, v) + v"),
    ];
    assert_expands(&defs, "outer(x^2, x)", "diff(x^2, x) + 3");
    // The order of the definitions does not matter.
    let reversed = [defs[0], defs[2], defs[1]];
    assert_expands(&reversed, "outer(x^2, x)", "diff(x^2, x) + 3");
}

#[test]
fn two_bound_variables_are_both_kept() {
    assert_expands(
        &[
            ("x", "3"),
            ("y", "4"),
            ("f(r, a, b)", "diff(diff(r, a), b)"),
        ],
        "f(x*y, x, y)",
        "diff(diff(x*y, x), y)",
    );
}

#[test]
fn a_number_passed_for_the_bound_variable_is_substituted() {
    let defs = [("x", "3"), ("g(v)", "diff(v^3, v)")];
    assert_expands(&defs, "g(2)", "iterate(diff(v^3, v), v, 2, 1)");
    assert_expands(&defs, "g(x)", "diff(x^3, x)");
}

#[test]
fn a_vector_of_unknowns_is_kept() {
    assert_expands(
        &[("x", "3"), ("y", "4"), ("system(q, v)", "solve(q, v)")],
        "system([x + y = 1, x - y = 2], [x, y])",
        "solve([x + y = 1, x - y = 2], [x, y])",
    );
}

#[test]
fn a_function_that_binds_nothing_expands_its_arguments() {
    assert_expands(&[("x", "3"), ("sq(t)", "t^2")], "sq(x)", "3^2");
}

#[test]
fn a_recursive_helper_with_a_bound_variable_is_still_an_error() {
    for defs in [
        vec![("r(v)", "r(v) + diff(v, v)")],
        vec![("r(v)", "s(v)"), ("s(v)", "r(v) + diff(v, v)")],
    ] {
        let defs: Vec<(Expr, Expr)> = defs.iter().map(|(t, v)| (canon(t), canon(v))).collect();
        assert_eq!(expand(&defs, &canon("r(x)")), recursive("r"));
    }
}

// ---------------------------------------------------------------- generator indices
// An argument that holds the name of a sum, product or vector index stays free: the index
// takes another name. Every other binder captures it.

const SHIFT: (&str, &str) = ("h(p)", "vector(r + p, r, 3)");

#[test]
fn a_vector_index_is_renamed_away_from_an_argument() {
    assert_expands(&[SHIFT], "h(r)", "vector(r_1 + r, r_1, 3)");
    assert_expands(&[SHIFT], "h(s)", "vector(r + s, r, 3)");
    assert_expands(&[SHIFT, ("a", "r")], "h(a)", "vector(r_1 + r, r_1, 3)");
}

#[test]
fn a_renamed_index_reaches_a_binder_that_binds_nothing() {
    // `element(v, k)` is no variable, so the `diff` binds no name and its `k` is the index.
    assert_expands(
        &[("g(u, v)", "vector(diff(u, element(v, k)), k, 2)")],
        "g(k*x, [k, x])",
        "vector(diff(k*x, element([k, x], k_1)), k_1, 2)",
    );
}

#[test]
fn sum_and_product_indices_are_renamed_too() {
    let defs = [("s(u)", "sum(u, k, 1, n)"), ("q(u)", "prod(u, k, 1, n)")];
    assert_expands(&defs, "s(k^2)", "sum(k^2, k_1, 1, n)");
    assert_expands(&defs, "q(k^2)", "prod(k^2, k_1, 1, n)");
}

#[test]
fn a_nested_generator_renames_only_the_index_that_clashes() {
    let defs = [("m(p)", "vector(vector(p + j, j, 2), r, 2)")];
    assert_expands(&defs, "m(r)", "vector(vector(r + j, j, 2), r_1, 2)");
    assert_expands(&defs, "m(j)", "vector(vector(j + j_1, j_1, 2), r, 2)");
}

#[test]
fn the_new_index_name_is_unused() {
    // Taken by the argument, by the body, and by a parameter the body does not use.
    assert_expands(&[SHIFT], "h(r*r_1)", "vector(r_2 + r*r_1, r_2, 3)");
    assert_expands(
        &[("g(p)", "vector(r*r_1 + p, r, 3)")],
        "g(r)",
        "vector(r_2*r_1 + r, r_2, 3)",
    );
    assert_expands(
        &[("g(p, r_1)", "vector(r + p, r, 3)")],
        "g(r, 0)",
        "vector(r_2 + r, r_2, 3)",
    );
}

#[test]
fn the_bounds_of_a_renamed_generator_keep_the_name() {
    assert_expands(&[("s(u)", "sum(u, k, 1, u)")], "s(k)", "sum(k, k_1, 1, k)");
}

#[test]
fn an_integral_inside_a_renamed_generator_still_captures() {
    assert_expands(
        &[("g(p)", "vector(int(p*r, r, 0, 1), r, 2)")],
        "g(r)",
        "vector(int(r*r, r, 0, 1), r_1, 2)",
    );
    // The integral's bound is outside its binding, so it belongs to the generator.
    assert_expands(
        &[("g(p)", "vector(int(p, r, 0, r), r, 2)")],
        "g(r)",
        "vector(int(r, r, 0, r_1), r_1, 2)",
    );
}

#[test]
fn an_index_that_is_a_parameter_takes_the_argument() {
    assert_expands(&[("f(k)", "sum(k, k, 1, 3)")], "f(k)", "sum(k, k, 1, 3)");
}

#[test]
fn a_call_inside_a_generator_renames_its_own_index() {
    assert_expands(
        &[SHIFT],
        "vector(h(r), r, 2)",
        "vector(vector(r_1 + r, r_1, 3), r, 2)",
    );
}

#[test]
fn a_renamed_index_reads_back_from_canonical_text() {
    let defs = [(canon("s(u)"), canon("sum(u, k, 1, n)"))];
    let expanded = expand(&defs, &canon("s(k)")).expect("expands");
    assert_eq!(canon(&acas_expr::print_canonical(&expanded)), expanded);
}

// ---------------------------------------------------------------- values for bound parameters
// An argument that is no variable name cannot be a binder's variable: the variable stays, and
// the argument goes to the bounds, the points and the free occurrences.

/// The arguments that are not variable names.
const VALUES: [&str; 5] = ["3", "-1/2", "2*t", "x + 1", "pi"];

#[test]
fn every_binder_keeps_its_variable_for_a_value() {
    // For each binder: a definition body with `@` for the parameter outside the binding, and
    // what a value at `@` expands to.
    let case_of = |name: &str| {
        let closed = |body: &'static str| (body, body.to_owned());
        match name {
            "sum" => closed("@ + sum(x^2, x, 1, @)"),
            "prod" => closed("@ + prod(x^2, x, 1, @)"),
            "lim" => closed("@ + lim(x^2, x, @)"),
            "vector" => closed("@ + vector(x^2, x, 1, @)"),
            "iterate" => closed("@ + iterate(x^2, x, @, 2)"),
            "iterates" => closed("@ + iterates(x^2, x, @, 2)"),
            "solve" => closed("@ + solve(x^2 = 4, x)"),
            // A definite integral keeps its variable, an indefinite one is evaluated at the
            // value.
            "int" => (
                "@ + int(x^2, x, 0, @) + int(x^3, x)",
                "@ + int(x^2, x, 0, @) + iterate(int(x^3, x), x, @, 1)".to_owned(),
            ),
            "diff" => (
                "@ + diff(x^2, x)",
                "@ + iterate(diff(x^2, x), x, @, 1)".to_owned(),
            ),
            "taylor" => (
                "@ + taylor(x^3, x, @, 2)",
                "@ + iterate(taylor(x^3, x, @, 2), x, @, 1)".to_owned(),
            ),
            other => panic!("{other} is a binder with no case here"),
        }
    };
    let names = acas_expr::names::CALCULUS_FUNCTIONS
        .iter()
        .chain(acas_expr::names::LIST_GENERATORS);
    for name in names {
        let (definition, expected) = case_of(name);
        let definition = definition.replace('@', "x");
        for value in VALUES {
            assert_expands(
                &[("f(x)", &definition)],
                &format!("f({value})"),
                &expected.replace('@', &format!("({value})")),
            );
        }
    }
}

#[test]
fn a_value_reaches_the_other_parameters_of_a_body_with_a_bound_one() {
    let w = ("w(x, p)", "x + sum(x*p, x, 1, 3)");
    assert_expands(&[w], "w(5, 2)", "5 + sum(x*2, x, 1, 3)");
    // The index gives way to another argument's name.
    assert_expands(&[w], "w(5, x)", "5 + sum(x_1*x, x_1, 1, 3)");
    assert_expands(&[w], "w(5, x*x_1)", "5 + sum(x_2*(x*x_1), x_2, 1, 3)");
    // So does the variable of a limit.
    assert_expands(
        &[("m(x, p)", "lim(x*p, x, 1)")],
        "m(5, x)",
        "lim(x_1*x, x_1, 1)",
    );
    // Two parameters bound, one inside the other.
    assert_expands(
        &[("n(i, j)", "sum(sum(i*j, i, 1, j), j, 1, i)")],
        "n(2, 3)",
        "sum(sum(i*j, i, 1, j), j, 1, 2)",
    );
}

#[test]
fn a_value_passed_through_another_function_keeps_the_variable() {
    let inner = ("inner(k)", "sum(k^2, k, 1, 3)");
    assert_expands(
        &[inner, ("outer(x)", "inner(x)")],
        "outer(5)",
        "sum(x^2, x, 1, 3)",
    );
    assert_expands(
        &[inner, ("outer(x)", "x + inner(x)")],
        "outer(5)",
        "5 + sum(x^2, x, 1, 3)",
    );
    assert_expands(
        &[
            inner,
            ("middle(y)", "inner(y)"),
            ("outer(x)", "middle(x) + x"),
        ],
        "outer(2*t)",
        "sum(x^2, x, 1, 3) + 2*t",
    );
}

#[test]
fn a_defined_variable_in_the_body_of_such_a_function_expands_as_ever() {
    assert_expands(
        &[("a", "x + 1"), ("f(x)", "a*sum(x, x, 1, 3)")],
        "f(5)",
        "(x + 1)*sum(x, x, 1, 3)",
    );
    // Expansion does not flatten, so the body stays a node of its own inside the sum that
    // holds the call.
    let sum = node(Head::Sum, vec![sym("x"), sym("x"), int(1), int(3)]);
    assert_eq!(
        expand(
            &[(call("g", vec![sym("x")]), canon("x + sum(x, x, 1, 3)"))],
            &add(vec![call("g", vec![int(7)]), sym("y")]),
        ),
        Ok(add(vec![add(vec![int(7), sum]), sym("y")]))
    );
}

#[test]
fn a_variable_slot_takes_the_value_as_text() {
    // The binder's own body never mentions its variable: the parameter only names it.
    assert_expands(
        &[("total(u, k)", "sum(u, k, 1, 3)")],
        "total(x, 5)",
        "sum(x, 5, 1, 3)",
    );
}

#[test]
fn only_the_outermost_open_binder_is_evaluated_at_the_value() {
    assert_expands(
        &[("f(x)", "diff(x*diff(x^2, x), x)")],
        "f(3)",
        "iterate(diff(x*diff(x^2, x), x), x, 3, 1)",
    );
    // Inside a sum over the same name the derivative belongs to the sum.
    assert_expands(
        &[("f(x)", "sum(diff(x^2, x), x, 1, x)")],
        "f(3)",
        "sum(diff(x^2, x), x, 1, 3)",
    );
}

#[test]
fn an_open_binder_reached_through_another_function_is_evaluated_at_the_value() {
    let slope = ("slope(u, t)", "diff(u, t)");
    assert_expands(
        &[slope, ("d(x)", "slope(x^2, x)")],
        "d(3)",
        "iterate(diff(x^2, x), x, 3, 1)",
    );
    assert_expands(
        &[("g(t)", "diff(t^2, t)"), ("d(x)", "g(x) + x")],
        "d(3)",
        "iterate(diff(x^2, x), x, 3, 1) + 3",
    );
    // A function of the body that binds nothing expands inside the binder.
    assert_expands(
        &[("c(t)", "t^3"), ("dc(x)", "diff(c(x), x)")],
        "dc(2)",
        "iterate(diff(x^3, x), x, 2, 1)",
    );
}

#[test]
fn the_other_parameters_of_an_open_binder_are_pasted() {
    let h = ("h(x, y)", "diff(x*y, x)");
    assert_expands(&[h], "h(3, 2)", "iterate(diff(x*2, x), x, 3, 1)");
    assert_expands(&[h], "h(3, y)", "iterate(diff(x*y, x), x, 3, 1)");
    // The derivative's variable steps aside for the name another argument uses.
    assert_expands(
        &[h],
        "h(3, x + 1)",
        "iterate(diff(x_1*(x + 1), x_1), x_1, 3, 1)",
    );
    assert_expands(&[h], "h(x + 1, 2)", "iterate(diff(x*2, x), x, x + 1, 1)");
    assert_expands(
        &[("k(x, y)", "diff(x^2*y, x) + diff(y^2, y)")],
        "k(3, 4)",
        "iterate(diff(x^2*4, x), x, 3, 1) + iterate(diff(y^2, y), y, 4, 1)",
    );
    assert_expands(
        &[("n(x, y)", "diff(diff(x^2*y^2, x), y)")],
        "n(3, 4)",
        "iterate(diff(iterate(diff(x^2*y^2, x), x, 3, 1), y), y, 4, 1)",
    );
}

#[test]
fn a_variable_slot_of_a_derivative_stays_textual() {
    // `slope` only names its variable: a value there is no point to evaluate at.
    assert_expands(
        &[("slope(u, t)", "diff(u, t)")],
        "slope(x^2, 3)",
        "diff(x^2, 3)",
    );
}

// ---------------------------------------------------------------- names of an inner function
// The names of a function reached through another stay its own: they are neither taken for the
// caller's parameter nor bound over the caller's arguments.

#[test]
fn a_free_name_of_an_inner_function_is_not_the_outer_parameter() {
    let p = ("p(t)", "x*diff(t^2, t)");
    assert_expands(&[p, ("q(x)", "p(x)")], "q(y)", "x*diff(y^2, y)");
    assert_expands(
        &[p, ("q(x)", "p(x)")],
        "q(3)",
        "x*iterate(diff(x_1^2, x_1), x_1, 3, 1)",
    );
    assert_expands(
        &[p, ("q(x)", "p(x) + x")],
        "q(3)",
        "x*iterate(diff(x_1^2, x_1), x_1, 3, 1) + 3",
    );
    // Two calls deep, under another parameter name on the way.
    assert_expands(
        &[p, ("m(u)", "p(u)"), ("q(x)", "m(x)")],
        "q(3)",
        "x*iterate(diff(x_1^2, x_1), x_1, 3, 1)",
    );
}

#[test]
fn an_index_of_an_inner_function_does_not_take_the_callers_argument() {
    let h = ("h(k, p)", "sum(sum(k*p, j, 1, 2), k, 1, 3)");
    let o = ("o(x)", "h(x, j)");
    assert_expands(&[h, o], "o(y)", "sum(sum(y*j, j_1, 1, 2), y, 1, 3)");
    assert_expands(&[h, o], "o(5)", "sum(sum(x*j, j_1, 1, 2), x, 1, 3)");
}

// ------------------------------------------------------- another argument uses the variable
// A parameter given a value is only a name inside its binder, so it is renamed rather than
// left to capture the same name in another argument. A variable of the body's own is the one
// the arguments are written in.

#[test]
fn every_binder_of_a_parameter_steps_aside_for_another_arguments_name() {
    for (body, expected) in [
        ("sum(x*p, x, 1, 3)", "sum(x_1*x, x_1, 1, 3)"),
        ("prod(x*p, x, 1, 3)", "prod(x_1*x, x_1, 1, 3)"),
        ("vector(x*p, x, 1, 3)", "vector(x_1*x, x_1, 1, 3)"),
        ("lim(x*p, x, 1)", "lim(x_1*x, x_1, 1)"),
        ("int(x*p, x, 0, 1)", "int(x_1*x, x_1, 0, 1)"),
        ("solve(x = p, x)", "solve(x_1 = x, x_1)"),
        ("iterate(x*p, x, x, 2)", "iterate(x_1*x, x_1, 5, 2)"),
        ("iterates(x*p, x, x, 2)", "iterates(x_1*x, x_1, 5, 2)"),
        ("diff(x*p, x)", "iterate(diff(x_1*x, x_1), x_1, 5, 1)"),
        ("int(x*p, x)", "iterate(int(x_1*x, x_1), x_1, 5, 1)"),
        (
            "taylor(x*p, x, 0, 2)",
            "iterate(taylor(x_1*x, x_1, 0, 2), x_1, 5, 1)",
        ),
    ] {
        assert_expands(&[("f(x, p)", body)], "f(5, x)", expected);
    }
}

#[test]
fn a_renamed_variable_is_one_the_call_does_not_use() {
    let h = ("h(x, y)", "diff(x*y, x)");
    assert_expands(
        &[h],
        "h(y + 1, x)",
        "iterate(diff(x_1*x, x_1), x_1, y + 1, 1)",
    );
    assert_expands(
        &[h],
        "h(3, x + x_1)",
        "iterate(diff(x_2*(x + x_1), x_2), x_2, 3, 1)",
    );
    // Through another function.
    assert_expands(
        &[h, ("o(x, y)", "h(x, y)")],
        "o(3, x)",
        "iterate(diff(x_1*x, x_1), x_1, 3, 1)",
    );
}

#[test]
fn a_variable_of_the_bodys_own_is_the_one_the_argument_is_written_in() {
    assert_expands(&[("d(u)", "diff(u, t)")], "d(t^2)", "diff(t^2, t)");
    assert_expands(
        &[("area(u)", "int(u, t, 0, 1)")],
        "area(t^2)",
        "int(t^2, t, 0, 1)",
    );
}

// ---------------------------------------------------------------- RootOf

#[test]
fn a_definition_does_not_reach_the_variable_of_a_root_of() {
    let defs = [(sym("x"), int(3))];
    for root in [
        canon("RootOf(x^5 + 3*x - 5, 4)"),
        canon("RootOf(x^5 + 3*x - 5, x, 4)"),
    ] {
        let e = add(vec![root.clone(), sym("x")]);
        assert_eq!(expand(&defs, &e), Ok(add(vec![root, int(3)])));
    }
}

#[test]
fn a_definition_reaches_the_parameters_of_a_root_of() {
    let defs = [(sym("x"), int(3)), (sym("a"), int(2))];
    assert_eq!(
        expand(&defs, &canon("RootOf(x^5 + a*x - 5, x, 1)")),
        Ok(canon("RootOf(x^5 + 2*x - 5, x, 1)"))
    );
}
