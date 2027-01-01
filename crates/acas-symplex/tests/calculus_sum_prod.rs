//! Calculus evaluated by Simplify: Sum and Product. Results are compared as canonical
//! text.

mod common;
use common::*;

use acas_engine::{EngineError, EngineOp, EvalSettings, FactorAmount, SimplifyOptions};
use acas_expr::parse_canonical;

fn simplify(text: &str) -> String {
    canonical_one(run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }))
}

/// `(input, expected canonical text)`.
fn golden() -> Vec<(String, String)> {
    golden_lines(include_str!("fixtures/calculus_sum_prod.txt"))
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in golden() {
        let got = simplify(&input);
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 14);
}

#[test]
fn an_unevaluated_sum_simplifies_to_itself() {
    let once = simplify("sum(k^k, k, 1, n)");
    assert_eq!(simplify(&once), once);
}

// ---- A reserved name as the bound variable ----
// The parser refuses such an input, but a saved file or a GUI form can still hold one; the
// engine gives an error then, never a number.

/// The response of `op` run with the default settings on the canonical text `text`.
fn simplify_canonical(text: &str) -> acas_engine::EngineResponse {
    run_default(EngineOp::Simplify {
        expr: parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}")),
        options: SimplifyOptions::default(),
    })
}

#[test]
fn a_reserved_bound_variable_is_unsupported_for_every_binder() {
    for text in [
        "sum(i^2, i, 1, 4)",
        "prod(i, i, 1, 4)",
        "lim(i, i, 0)",
        "taylor(i, i, 0, 3)",
        "diff(i^2, i)",
        "int(i, i)",
        "vector(i, i, 3)",
        "iterates(i, i, 1, 2)",
        "diff(x*e, e)",
        "vector(pi, pi, 3)",
    ] {
        assert!(
            matches!(simplify_canonical(text), Err(EngineError::Unsupported(_))),
            "{text}: {:?}",
            simplify_canonical(text)
        );
    }
}

#[test]
fn a_reserved_bound_variable_nested_in_an_expression_is_unsupported() {
    for text in ["1 + sum(i, i, 1, 3)", "x*sum(sum(i, i, 1, 2), k, 1, 3)"] {
        assert!(
            matches!(simplify_canonical(text), Err(EngineError::Unsupported(_))),
            "{text}"
        );
    }
}

#[test]
fn the_error_names_the_constant() {
    let Err(EngineError::Unsupported(message)) = simplify_canonical("sum(i^2, i, 1, 4)") else {
        panic!("expected Unsupported");
    };
    assert!(
        message.contains("`i`") && message.contains("imaginary unit"),
        "{message}"
    );
}

#[test]
fn every_operation_refuses_a_reserved_bound_variable() {
    let expr = || parse_canonical("sum(i, i, 1, 3)").expect("canonical");
    for op in [
        EngineOp::Expand {
            expr: expr(),
            vars: vec![],
        },
        EngineOp::Factor {
            expr: expr(),
            amount: FactorAmount::Rational,
            vars: vec![],
        },
        EngineOp::Approximate {
            expr: expr(),
            digits: 10,
        },
        EngineOp::Solve {
            expr: expr(),
            vars: vec![],
        },
    ] {
        let label = format!("{op:?}");
        assert!(
            matches!(run_default(op), Err(EngineError::Unsupported(_))),
            "{label}"
        );
    }
}

#[test]
fn an_ordinary_variable_still_sums() {
    assert_eq!(simplify("sum(k^2, k, 1, 4)"), "30");
    assert_eq!(simplify("prod(k, k, 1, 4)"), "24");
}

// ---- An index that is not a name ----
// `sum(5^2, 5, 1, 3)` has no index to sum over (it comes from a function call whose argument
// replaces the index): like a derivative or an integral with a number as variable, it stays.

#[test]
fn a_sum_or_product_whose_index_is_not_a_name_stays() {
    for (input, expected) in [
        ("sum(5^2, 5, 1, 3)", "sum(25, 5, 1, 3)"),
        ("prod(5^2, 5, 1, 3)", "prod(25, 5, 1, 3)"),
        ("sum(k, x + 1, 1, 3)", "sum(k, x + 1, 1, 3)"),
    ] {
        let got = simplify_canonical(input);
        assert_eq!(canonical_one(got), expected, "{input}");
        assert_eq!(simplify(expected), expected, "{input} is stable");
    }
}

#[test]
fn a_sum_whose_index_is_not_a_name_keeps_its_place_in_a_larger_expression() {
    let got = simplify("2*sum(5^2, 5, 1, 3) + 1");
    assert!(got.contains("sum(25, 5, 1, 3)"), "{got}");
    assert!(!got.contains("75") && !got.contains("151"), "{got}");
}

// ---- A closed form that holds under a condition ----
// The answer is the form where the condition holds, and the sum or product itself elsewhere.

#[test]
fn a_closed_form_with_a_condition_keeps_the_sum_for_the_other_case() {
    for (input, expected) in [
        (
            "sum(k*k!, k, m, n)",
            "piecewise((n + 1)! - m!, m >= 0, sum(k*k!, k, m, n))",
        ),
        (
            "prod(k, k, m, n)",
            "piecewise(n!/gamma(m), m >= 1, prod(k, k, m, n))",
        ),
        (
            "sum(r^s, s, 2, inf)",
            "piecewise(r^2/(1 - r), abs(r) < 1, sum(r^s, s, 2, inf))",
        ),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
    }
}

#[test]
fn a_declaration_that_settles_the_condition_gives_the_plain_form() {
    let got = canonical_one(run(
        EngineOp::Simplify {
            expr: typed("sum(k*k!, k, m, n)"),
            options: SimplifyOptions::default(),
        },
        declared(EvalSettings::default(), &["m > 0"]),
    ));
    assert_eq!(got, "(n + 1)! - m!");
}

#[test]
fn a_conditional_sum_simplifies_to_itself() {
    for input in [
        "sum(k*k!, k, m, n)",
        "prod(k, k, m, n)",
        "sum((x-1)^k/k, k, 1, inf)",
        "sum((-1)^k*x^(2k+1)/(2k+1), k, 0, inf)",
        "sum(x^k/(k+1), k, 0, inf)",
        "[sum(k*k!, k, m, n), 1]",
        "2*sum(k*k!, k, m, n) + 1",
    ] {
        let once = simplify(input);
        assert!(once.contains("piecewise"), "{input}: {once}");
        assert_eq!(once.matches("piecewise").count(), 1, "{input}: {once}");
        assert_eq!(simplify(&once), once, "{input}");
    }
}

#[test]
fn a_closed_form_that_holds_under_an_and_condition_is_a_piecewise() {
    let got = simplify("sum(x^k/k, k, 1, inf)");
    assert!(got.starts_with("piecewise(-ln(1 - x), "), "{got}");
    assert!(got.contains(" and "), "{got}");
    assert!(got.ends_with(", sum(x^k/k, k, 1, inf))"), "{got}");
}

// ---- The conditions of answers are short and hold ----

#[test]
fn the_condition_of_a_closed_form_is_short_and_holds() {
    let mut failures = Vec::new();
    for (input, value, condition) in [
        (
            "sum(x^k/k, k, 1, inf)",
            "-ln(1 - x)",
            "abs(x) <= 1 and x /= 1",
        ),
        (
            "sum((x-1)^k/k, k, 1, inf)",
            "-ln(2 - x)",
            "abs(x - 1) <= 1 and x /= 2",
        ),
        (
            "sum((-1)^k*x^(2k+1)/(2k+1), k, 0, inf)",
            "atan(x)",
            "abs(x) <= 1",
        ),
    ] {
        let expected = format!(
            "piecewise({value}, {condition}, {})",
            acas_expr::print_canonical(&typed(input))
        );
        let got = simplify(input);
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_closed_form_is_not_claimed_where_it_is_undefined() {
    // The closed form `-ln(1 - x)/x` has no value at 0, where the sum is 1.
    let got = simplify("sum(x^k/(k+1), k, 0, inf)");
    assert!(got.contains("abs(x) <= 1 and x /= 1 and x /= 0"), "{got}");
}

#[test]
fn a_condition_that_the_declarations_settle_is_dropped() {
    let got = canonical_one(run(
        EngineOp::Simplify {
            expr: typed("sum(x^k/k, k, 1, inf)"),
            options: SimplifyOptions::default(),
        },
        declared(EvalSettings::default(), &["x > 0", "x < 1"]),
    ));
    assert_eq!(got, "-ln(1 - x)");
}
