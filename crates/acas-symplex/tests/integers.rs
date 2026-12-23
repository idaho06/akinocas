//! `mod`, `gcd`, `lcm` and `comb` on exact numbers: the golden results in Simplify, the same
//! evaluation before every other operation, and the size cap of `comb`.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineResponse, FactorAmount, SimplifyOptions};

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
