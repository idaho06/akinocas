//! `vector` and `iterates`: evaluation by every operation that works on an expression, the
//! length cap, and the empty range, which is the empty list.

mod common;
use common::*;

use acas_engine::{EngineError, EngineOp, EngineResponse, SimplifyOptions};
use acas_expr::{Expr, Head};

fn run_simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

/// The canonical text of the one result of `op`.
fn one(op: EngineOp) -> String {
    canonical_one(run_default(op))
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in golden_lines(include_str!("fixtures/lists.txt")) {
        let got = canonical_one(run_simplify(&input));
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn expand_evaluates_the_generator_then_expands_each_element() {
    let got = one(EngineOp::Expand {
        expr: typed("vector((a+b)^k, k, 1, 3)"),
        vars: vec![],
    });
    assert_eq!(
        got,
        "[a + b, a^2 + 2*a*b + b^2, a^3 + 3*a^2*b + 3*a*b^2 + b^3]"
    );
}

#[test]
fn approximate_evaluates_the_generator_then_approximates_each_element() {
    let got = one(EngineOp::Approximate {
        expr: typed("vector(1/k, k, 1, 3)"),
        digits: 3,
    });
    assert_eq!(got, "[1, 0.5, 0.333]");
}

#[test]
fn factor_evaluates_the_generator_then_factors_each_element() {
    let got = one(EngineOp::Factor {
        expr: typed("vector(x^k - 1, k, 1, 3)"),
        amount: acas_engine::FactorAmount::Rational,
        vars: vec![],
    });
    assert_eq!(got, "[x - 1, (x + 1)*(x - 1), (x - 1)*(x^2 + x + 1)]");
}

#[test]
fn the_length_cap_is_a_thousand_elements() {
    let Ok(output) = run_simplify("vector(k, k, 1000)") else {
        panic!("a thousand elements are allowed");
    };
    let [Expr::Node(Head::Vector, children)] = output.results.as_slice() else {
        panic!("{output:?}");
    };
    assert_eq!(children.len(), 1000);
    for text in [
        "vector(k, k, 1001)",
        "vector(k, k, 1, 5000)",
        "vector(k, k, 0, 1, 1/1000)",
        "iterates(2*x, x, 1, 1001)",
    ] {
        let Err(error) = run_simplify(text) else {
            panic!("{text} should be refused");
        };
        assert!(
            matches!(error, EngineError::Unsupported(_)),
            "{text}: {error:?}"
        );
        assert!(error.to_string().contains("1000"), "{text}: {error}");
    }
}

#[test]
fn a_range_that_never_reaches_its_bound_is_the_empty_list() {
    for text in [
        "vector(k, k, 5, 1)",
        "vector(k, k, 1, 5, -1)",
        "vector(k, k, 0)",
    ] {
        assert_eq!(canonical_one(run_simplify(text)), "[]", "{text}");
    }
}

#[test]
fn every_operation_maps_over_an_empty_family() {
    let expr = || typed("vector((a+b)^k, k, 3, 1)");
    assert_eq!(
        one(EngineOp::Expand {
            expr: expr(),
            vars: vec![]
        }),
        "[]"
    );
    assert_eq!(
        one(EngineOp::Factor {
            expr: expr(),
            amount: acas_engine::FactorAmount::Rational,
            vars: vec![]
        }),
        "[]"
    );
    assert_eq!(
        one(EngineOp::Approximate {
            expr: expr(),
            digits: 10
        }),
        "[]"
    );
    // A calculus command applies to each element of the list, and there are none.
    assert_eq!(
        canonical_one(run_simplify("diff(vector(x^n, n, 0), x)")),
        "[]"
    );
}

#[test]
fn a_zero_step_is_an_error() {
    let Err(error) = run_simplify("vector(k, k, 1, 5, 0)") else {
        panic!("a zero step never ends");
    };
    assert!(error.to_string().contains("step"), "{error}");
}

#[test]
fn a_negative_step_counts_down() {
    assert_eq!(
        canonical_one(run_simplify("vector(k, k, 5, 1, -2)")),
        "[5, 3, 1]"
    );
}

// ---- An inner binder on the generator's variable is evaluated first ----
// The generator substitutes its value for the variable, but a `diff`, `sum`, … inside the
// body binds that variable itself, so it has to be evaluated before the substitution.

#[test]
fn iterates_of_a_newton_step_gives_numbers() {
    assert_eq!(
        canonical_one(run_simplify(
            "iterates(x - (x^3 - 3x)/diff(x^3 - 3x, x), x, 2, 3)"
        )),
        "[2, 16/9, 8192/4725, 1099511627776/634802412825]"
    );
}

#[test]
fn iterates_evaluates_an_inner_diff_at_each_term() {
    assert_eq!(
        canonical_one(run_simplify("iterates(x + diff(x^2, x), x, 3, 2)")),
        "[3, 9, 27]"
    );
}

#[test]
fn vector_evaluates_an_inner_diff_at_each_value() {
    assert_eq!(
        canonical_one(run_simplify("vector(x + diff(x^2, x), x, 3)")),
        "[3, 6, 9]"
    );
}

#[test]
fn vector_evaluates_an_inner_sum_over_the_generator_variable() {
    assert_eq!(
        canonical_one(run_simplify("vector(sum(x, x, 1, 3) + x, x, 3)")),
        "[7, 8, 9]"
    );
}

#[test]
fn an_inner_binder_on_another_variable_is_still_evaluated() {
    assert_eq!(
        canonical_one(run_simplify("vector(k + diff(x^2, x), k, 3)")),
        "[2*x + 1, 2*x + 2, 2*x + 3]"
    );
}

#[test]
fn an_inner_binder_that_cannot_be_evaluated_stays() {
    let inner = canonical_one(run_simplify("sum(x^x, x, 1, n)"));
    let got = canonical_one(run_simplify("vector(x + sum(x^x, x, 1, n), x, 2)"));
    assert_eq!(got.matches(&inner).count(), 2, "{got}");
}

#[test]
fn a_cell_with_a_free_index_waits_in_nested_generators() {
    let generated = "vector(vector(vector(element([[1, 2], [3, 4]], r, k), k, 2) . [c, 1], \
                     c, 2), r, 2)";
    let written = "vector(vector([element([[1, 2], [3, 4]], r, 1), \
                   element([[1, 2], [3, 4]], r, 2)] . [c, 1], c, 2), r, 2)";
    for text in [generated, written] {
        assert_eq!(
            canonical_one(run_simplify(text)),
            "[[3, 4], [7, 10]]",
            "{text}"
        );
    }
}

#[test]
fn a_product_of_cells_with_a_free_index_stays_as_typed() {
    let text = "[element([[1, 2], [3, 4]], r, 1), 1] . [c, 1]";
    assert_eq!(
        canonical_one(run_simplify(text)),
        acas_expr::print_canonical(&typed(text))
    );
}
