//! `mod`, `gcd`, `lcm` and `comb` on exact numbers: the golden results in Simplify, the same
//! evaluation before every other operation, and the size cap of `comb`.

mod common;
use common::*;

use acas_engine::Assumption;
use acas_engine::{
    AngleUnit, CancelToken, Engine, EngineOp, EngineResponse, EvalSettings, FactorAmount,
    Precision, SimplifyOptions,
};
use acas_expr::{Expr, Head, Name, print_canonical};
use acas_symplex::SymplexEngine;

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
    for (input, expected) in golden_lines(include_str!("fixtures/integers.txt")) {
        let got = canonical_one(run_simplify(&input));
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_large_comb_stays_unevaluated() {
    assert_eq!(
        canonical_one(run_simplify("comb(5000, 2000)")),
        "comb(5000, 2000)"
    );
    assert_eq!(
        canonical_one(run_simplify("comb(1/2, 5000)")),
        "comb(1/2, 5000)"
    );
}

#[test]
fn a_comb_with_k_near_n_takes_the_shorter_product() {
    // `comb(n, k) = comb(n, n - k)`: the cap bounds the factors multiplied, not `k`.
    assert_eq!(canonical_one(run_simplify("comb(2000, 1999)")), "2000");
    assert_eq!(
        canonical_one(run_simplify("comb(10^30, 10^30 - 1)")),
        "1000000000000000000000000000000"
    );
}

#[test]
fn a_comb_with_both_products_beyond_the_cap_stays_unevaluated() {
    assert_eq!(
        canonical_one(run_simplify("comb(3000, 1001)")),
        "comb(3000, 1001)"
    );
}

#[test]
fn a_comb_beyond_the_range_is_zero_whatever_its_size() {
    assert_eq!(canonical_one(run_simplify("comb(5, 5000)")), "0");
}

#[test]
fn expand_evaluates_the_calls_first() {
    let got = one(EngineOp::Expand {
        expr: typed("(x + mod(17, 5))^2"),
        vars: vec![],
    });
    assert_eq!(got, "x^2 + 4*x + 4");
}

#[test]
fn factor_evaluates_the_calls_first() {
    let got = one(EngineOp::Factor {
        expr: typed("x^2 - gcd(84, 36)*x + 11*x"),
        amount: FactorAmount::Rational,
        vars: vec![],
    });
    assert_eq!(got, "x*(x - 1)");
}

#[test]
fn approximate_evaluates_the_calls_first() {
    let got = one(EngineOp::Approximate {
        expr: typed("gcd(84, 36)/5"),
        digits: 3,
    });
    assert_eq!(got, "2.4");
}

#[test]
fn solve_evaluates_the_calls_first() {
    let got = one(EngineOp::Solve {
        expr: typed("x = mod(17, 5)*3"),
        vars: vec![],
    });
    assert_eq!(got, "x = 6");
}

#[test]
fn check_evaluates_the_calls() {
    for (text, expected) in [
        ("gcd(84, 36) = 12", "true"),
        ("gcd(84, 36) = 13", "false"),
        ("mod(-7, 3) = 2", "true"),
        ("comb(5, 2) = lcm(2, 5)", "true"),
    ] {
        let got = canonical_one(run_default(EngineOp::Check(typed(text))));
        assert_eq!(got, expected, "{text}");
    }
}

fn simplify_with(text: &str, angle_unit: AngleUnit, precision: Precision) -> String {
    let settings = EvalSettings {
        angle_unit,
        precision,
        ..EvalSettings::default()
    };
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    canonical_one(SymplexEngine::new().run(&request(op, settings), &CancelToken::new()))
}

#[test]
fn degree_mode_evaluates_calls_with_an_angle_argument() {
    let mut failures = Vec::new();
    for (input, expected) in [
        ("gcd(60*sin(30), 45)", "15"),
        ("mod(asin(1), 7)", "6"),
        ("comb(10*sin(30), 2)", "10"),
        ("element([10, 20, 30], 4*sin(30))", "20"),
        ("identity_matrix(4*sin(30))", "[[1, 0], [0, 1]]"),
    ] {
        for precision in [Precision::Exact, Precision::Mixed] {
            let got = simplify_with(input, AngleUnit::Degree, precision);
            if got != expected {
                failures.push(format!(
                    "{input} {precision:?}: expected {expected}, got {got}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_argument_holding_pi_is_evaluated_when_it_reduces_to_a_number() {
    let got = simplify_with("gcd(60*sin(pi/6), 45)", AngleUnit::Radian, Precision::Exact);
    assert_eq!(got, "15");
}

#[test]
fn an_argument_holding_another_constant_is_evaluated_too() {
    for (input, expected) in [("gcd(6*ln(e), 4)", "2"), ("mod(i^2, 5)", "4")] {
        let got = simplify_with(input, AngleUnit::Radian, Precision::Exact);
        assert_eq!(got, expected, "{input}");
    }
}

#[test]
fn a_call_with_an_argument_that_is_no_exact_number_stays_as_typed() {
    for input in [
        "gcd(2*pi, 4)",
        "gcd(2*e, 4)",
        "gcd(sin(10), 4)",
        "lcm(x, 4)",
    ] {
        for angle_unit in [AngleUnit::Radian, AngleUnit::Degree] {
            let got = simplify_with(input, angle_unit, Precision::Exact);
            assert_eq!(got, input, "{angle_unit:?}");
        }
    }
}

#[test]
fn degree_mode_solve_evaluates_a_call_with_an_angle_argument() {
    let op = EngineOp::Solve {
        expr: typed("gcd(60*sin(30), 45)*x = 30"),
        vars: vec![],
    };
    let settings = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    let got = canonical_one(SymplexEngine::new().run(&request(op, settings), &CancelToken::new()));
    assert_eq!(got, "x = 2");
}

#[test]
fn a_call_holding_a_variable_is_not_evaluated_even_when_the_variable_cancels() {
    let got = simplify_with("gcd(x/x, 4)", AngleUnit::Radian, Precision::Exact);
    assert_eq!(got, "gcd(1, 4)");
}

#[test]
fn the_calls_a_sum_or_product_produces_are_evaluated() {
    for (input, expected) in [
        ("sum(comb(5, k), k, 0, 2)", "16"),
        ("sum(gcd(12, k), k, 2, 4)", "9"),
        ("prod(perm(4, k), k, 1, 2)", "48"),
        ("sum(mod(k, 3), k, 1, 5)", "6"),
        ("sum(comb(5, k), k, 0, n)", "sum(comb(5, k), k, 0, n)"),
    ] {
        assert_eq!(canonical_one(run_simplify(input)), expected, "{input}");
    }
}

/// Simplify with `n` declared a non-negative integer.
fn run_simplify_counting(text: &str) -> EngineResponse {
    run(
        EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        EvalSettings {
            assumptions: ["n integer", "n >= 0"]
                .iter()
                .map(|text| Assumption::parse(text).expect("assumption"))
                .collect(),
            ..EvalSettings::default()
        },
    )
}

#[test]
fn binomial_sums_have_a_closed_form() {
    for (input, expected) in [
        ("sum(comb(n, k), k, 0, n)", "2^n"),
        ("sum(k*comb(n, k), k, 0, n)", "n*2^n/2"),
        ("sum(comb(n, k)^2, k, 0, n)", "comb(2*n, n)"),
    ] {
        assert_eq!(
            canonical_one(run_simplify_counting(input)),
            expected,
            "{input}"
        );
    }
}

#[test]
fn a_binomial_sum_over_an_undeclared_limit_carries_its_condition() {
    let text = "sum(comb(n, k), k, 0, n)";
    assert_eq!(
        canonical_one(run_simplify(text)),
        format!("piecewise(2^n, n >= 0, {text})")
    );
}

#[test]
fn a_symbolic_comb_keeps_its_name() {
    assert_eq!(canonical_one(run_simplify("comb(x, 2)")), "comb(x, 2)");
    let expanded = one(EngineOp::Expand {
        expr: typed("comb(x, 2) + (x + 1)^2"),
        vars: Vec::new(),
    });
    assert!(expanded.contains("comb(x, 2)"), "{expanded}");
    let factored = one(EngineOp::Factor {
        expr: typed("x*comb(m, k) + comb(m, k)"),
        amount: FactorAmount::Rational,
        vars: Vec::new(),
    });
    assert!(factored.contains("comb(m, k)"), "{factored}");
}

#[test]
fn a_comb_beyond_the_cap_answers_promptly() {
    let started = std::time::Instant::now();
    let response = run_simplify("comb(10^9, 5*10^8)");
    assert!(response.is_ok(), "{response:?}");
    assert!(started.elapsed().as_secs() < 10);
}

#[test]
fn a_call_named_binomial_is_not_comb() {
    let expr = Expr::Node(
        Head::Call(Name::new("binomial")),
        vec![typed("x"), typed("2")],
    );
    let response = run_default(EngineOp::Simplify {
        expr: expr.clone(),
        options: SimplifyOptions::default(),
    });
    assert_eq!(canonical_one(response), print_canonical(&expr));
}

#[test]
fn a_perm_of_a_rational_is_its_falling_factorial() {
    for (input, expected) in [("perm(3/2, 2)", "3/4"), ("perm(-1/2, 2)", "3/4")] {
        assert_eq!(canonical_one(run_simplify(input)), expected, "{input}");
    }
}

#[test]
fn a_logarithm_of_an_exact_power_of_its_base_is_the_exponent() {
    for (input, expected) in [
        ("log(10^100, 10)", "100"),
        ("log(3^200, 3)", "200"),
        ("log(2^500, 2)", "500"),
        ("log(3^100, 3)", "100"),
        ("log(2^200, 2)", "200"),
        ("log(1/8, 2)", "-3"),
        ("log(8, 1/2)", "-3"),
        ("log(1/10^100, 10)", "-100"),
        ("log(1, 7)", "0"),
    ] {
        assert_eq!(canonical_one(run_simplify(input)), expected, "{input}");
    }
}

#[test]
fn other_logarithms_are_not_rounded_to_an_integer() {
    for input in [
        "log(10^100 + 1, 10)",
        "log(10, 1)",
        "log(-8, 2)",
        "log(12, 2)",
        "log(x, 10)",
    ] {
        let response = run_simplify(input);
        let Ok(output) = &response else { continue };
        let result = print_canonical(&output.results[0]);
        assert!(result.parse::<i64>().is_err(), "{input}: {result}");
    }
}
