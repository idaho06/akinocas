//! Approximate.
//! Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{
    Capability, Engine, EngineError, EngineOp, EngineOutput, EngineResponse, EvalSettings, OpKind,
    Precision, SimplifyOptions,
};
use acas_expr::{Decimal, Expr, print_canonical};
use acas_symplex::SymplexEngine;

fn run(text: &str, digits: u32) -> EngineResponse {
    run_default(EngineOp::Approximate {
        expr: typed(text),
        digits,
    })
}

/// The one result, or a panic with the response.
fn approximate_expr(text: &str, digits: u32) -> Expr {
    match run(text, digits) {
        Ok(EngineOutput {
            mut results,
            note: None,
            warning: None,
        }) if results.len() == 1 => results.remove(0),
        other => panic!("{text}: {other:?}"),
    }
}

/// `(digits, input, expected canonical text)`.
fn golden() -> Vec<(u32, String, String)> {
    golden_lines(include_str!("fixtures/approximate.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let (digits, input) = left.split_once('|').expect("`digits | input`");
            (
                digits.trim().parse().expect("digits"),
                input.trim().to_string(),
                expected,
            )
        })
        .collect()
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (digits, input, expected) in golden() {
        let got = canonical_warned(run(&input, digits), &["the real root is "]);
        if got != expected {
            failures.push(format!(
                "{digits} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 20);
}

#[test]
fn the_result_is_a_decimal_node() {
    assert_eq!(
        approximate_expr("sqrt(2)", 6),
        Expr::Decimal(Decimal {
            mantissa: 141421.into(),
            exp10: -5,
        })
    );
}

#[test]
fn approximating_twice_changes_nothing() {
    let once = approximate_expr("sin(x) + pi*x", 6);
    let twice = approximate_expr(&print_canonical(&once), 6);
    assert_eq!(twice, once);
}

#[test]
fn the_capabilities_list_approximate() {
    assert!(
        SymplexEngine::new()
            .capabilities()
            .supports(&Capability::Op(OpKind::Approximate))
    );
}

#[test]
fn a_closed_integral_or_sum_is_numeric() {
    // Bound variables are not free: the value is computed.
    let approx = |text| print_canonical(&approximate_expr(text, 6));
    assert_eq!(approx("int(t, t, 0, 1)"), "0.5");
    assert_eq!(approx("sum(1/k, k, 1, 3)"), "1.83333");
    assert_eq!(approx("x + int(t, t, 0, 1)"), "x + 0.5");
}

// A result past the decimal cap is "too large", not an internal error.

#[test]
fn a_result_past_the_decimal_cap_is_too_large() {
    match run("10^(-200000)", 6) {
        Err(EngineError::TooLarge(_)) => {}
        other => panic!("{other:?}"),
    }
}

// An expression with no direct value is simplified first and its result is approximated.

/// Neither attempt succeeds, so the answer is the error of the direct one, not Simplify's
/// complaint about the shapes, nor the failure to approximate the call it echoes.
#[test]
fn what_fails_both_ways_keeps_the_direct_error() {
    for text in ["[1, 2] + [1, 2, 3]", "element([1, 2], 5)"] {
        match run(text, 6) {
            Err(EngineError::Unsupported(message)) => {
                assert!(
                    message.starts_with("a vector cannot be used"),
                    "{text}: {message}"
                )
            }
            other => panic!("{text}: {other:?}"),
        }
    }
}

#[test]
fn the_warning_of_the_simplification_stays_on_the_answer() {
    let output = run("[1, 1]*[1, 1]*int(x^n, x, 1, b)", 6).expect("an answer");
    let warning = output.warning.expect("a warning");
    assert!(warning.contains("F(b) - F(a)"), "{warning}");
}

#[test]
fn a_signed_divergent_integral_is_approximated_as_its_infinity() {
    for (text, value) in [
        ("int(1/x^2, x, -1, 1)", "inf"),
        ("int(-1/x^2, x, -1, 1)", "-inf"),
        ("1 + int(1/x^2, x, -1, 1)", "inf"),
    ] {
        match run(text, 6) {
            Ok(output) => assert_eq!(print_canonical(&output.results[0]), value, "{text}"),
            other => panic!("{text}: {other:?}"),
        }
    }
}

#[test]
fn a_divergent_integral_without_a_value_says_that_it_diverges() {
    let both = "the integral diverges at x = 0 (inf - inf)";
    for (text, expected) in [
        ("int(1/x, x, -1, 1)", both),
        ("1 + int(1/x, x, -1, 1)", both),
        ("[int(1/x, x, -1, 1), 2]", both),
        ("int(1/x, x, -1, 1) = 0", both),
        (
            "int(x^3/(x^4+1), x, -inf, inf)",
            "the integral diverges at x = -inf, inf (inf - inf)",
        ),
        ("int(1/x^2 + i, x, 0, 1)", "the integral diverges at x = 0"),
    ] {
        match run(text, 6) {
            Err(EngineError::Math(message)) => assert_eq!(message, expected, "{text}"),
            other => panic!("{text}: {other:?}"),
        }
    }
}

/// Divergence that only the numeric evaluation proves: Simplify leaves these integrals as typed
/// without a warning.
#[test]
fn a_divergence_found_numerically_names_the_variable_and_the_point() {
    for (text, expected) in [
        ("int(1/Si(x), x, 0, 1)", "the integral diverges at x = 0"),
        (
            "int(1/(t - sin(t)), t, 0, 1)",
            "the integral diverges at t = 0",
        ),
        (
            "int(1/Si(1 - t), t, 0, 1)",
            "the integral diverges at t = 1",
        ),
        (
            "int(1/(x + sin(x)), x, 1, inf)",
            "the integral diverges at x = inf",
        ),
        (
            "int(1/(t + sin(t)), t, -inf, -1)",
            "the integral diverges at t = -inf",
        ),
        (
            "1 + int(1/Si(x), x, 0, 1)",
            "the integral diverges at x = 0",
        ),
        // With a sum around it, the integral may not be what diverges.
        ("sum(int(1/x^k, x, 0, 1), k, 1, 2)", "this diverges"),
    ] {
        match run(text, 6) {
            Err(EngineError::Math(message)) => assert_eq!(message, expected, "{text}"),
            other => panic!("{text}: {other:?}"),
        }
    }
}

#[test]
fn the_precision_pass_keeps_a_divergent_integral_with_its_warning() {
    for precision in [Precision::Approximate, Precision::Mixed] {
        let settings = EvalSettings {
            precision,
            ..EvalSettings::default()
        };
        let op = EngineOp::Simplify {
            expr: typed("int(1/x, x, -1, 1)"),
            options: SimplifyOptions::default(),
        };
        match common::run(op, settings) {
            Ok(output) => {
                assert_eq!(print_canonical(&output.results[0]), "int(1/x, x, -1, 1)");
                assert_eq!(
                    output.warning.as_deref(),
                    Some("the integral diverges at x = 0 (inf - inf)")
                );
            }
            other => panic!("{precision:?}: {other:?}"),
        }
    }
}

/// The infinity of one term absorbs a term that diverges with no value, so the answer keeps the
/// warning, as Simplify's does.
#[test]
fn an_infinity_that_absorbs_an_undefined_term_keeps_the_warning() {
    for text in [
        "int(1/x^2, x, -1, 1) + int(1/x, x, -1, 1)",
        "int(1/x^2, x, -1, 1) - int(1/x, x, -1, 1)",
    ] {
        match run(text, 6) {
            Ok(output) => {
                assert_eq!(print_canonical(&output.results[0]), "inf", "{text}");
                assert_eq!(
                    output.warning.as_deref(),
                    Some("the integral diverges at x = 0 (inf - inf)"),
                    "{text}"
                );
            }
            other => panic!("{text}: {other:?}"),
        }
    }
}

#[test]
fn a_numeric_integral_counts_every_narrow_part_of_its_integrand() {
    let text = "int(e^(-(x - 64)^2/2)/sqrt(2*pi) + e^(-x^2/2)/sqrt(2*pi), x, -inf, inf)";
    assert_eq!(print_canonical(&approximate_expr(text, 10)), "2");
}

#[test]
fn an_integral_with_no_certain_numeric_value_says_so() {
    for text in ["int(cos(x^2)*ln(x), x, 0, inf)", "int(floor(1/x), x, 0, 1)"] {
        let result = run(text, 10);
        let Err(EngineError::Math(message)) = result else {
            panic!("{text}: {result:?}");
        };
        assert_eq!(
            message, "no reliable numeric value for this integral; try rewriting the integrand",
            "{text}"
        );
    }
}

#[test]
#[ignore = "the quadrature spends its whole budget"]
fn an_integral_that_spends_the_whole_budget_has_no_reliable_value() {
    let result = run("int(sin(x^3), x, 0, 100)", 10);
    let Err(EngineError::Math(message)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(
        message,
        "no reliable numeric value for this integral; try rewriting the integrand"
    );
}

#[test]
fn a_function_taken_element_by_element_gives_numbers() {
    for (input, expected) in [
        ("re([1/3 + i, 2])", "[0.3333333333, 2]"),
        ("floor([1.5, 2.5])", "[1, 2]"),
        ("mod([5, 7, 9], 3)", "[2, 1, 0]"),
    ] {
        let op = EngineOp::Approximate {
            expr: typed(input),
            digits: 10,
        };
        assert_eq!(canonical_one(run_default(op)), expected, "{input}");
    }
}

#[test]
fn approximate_takes_a_list_with_symbols_element_by_element() {
    for (input, expected) in [
        ("floor([x, 1.5])", "[floor(x), 1]"),
        ("mod([5, 7], x)", "[mod(5, x), mod(7, x)]"),
        ("re([a, b])", "[a, b]"),
    ] {
        let op = EngineOp::Approximate {
            expr: typed(input),
            digits: 10,
        };
        assert_eq!(canonical_one(run_default(op)), expected, "{input}");
    }
}

#[test]
fn approximate_keeps_a_list_that_is_not_taken_element_by_element() {
    for input in [
        "mod(5, [2, 3])",
        "floor([1, [2, 3]])",
        "mod([5, 7], [2, 3])",
    ] {
        let op = EngineOp::Approximate {
            expr: typed(input),
            digits: 10,
        };
        let output = run_default(op).unwrap_or_else(|error| panic!("{input}: {error:?}"));
        assert_eq!(
            acas_expr::print_canonical(&output.results[0]),
            acas_expr::print_canonical(&typed(input)),
            "{input}"
        );
    }
}
