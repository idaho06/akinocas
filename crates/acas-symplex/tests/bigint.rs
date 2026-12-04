//! Exact large integers (implementation-plan P4.5; ADR 0021 §5; research/phase4-probes.md). Derive
//! simplified `1000!` to its full exact value (derive-reference §2a item 6); symplex's default
//! caps (`max_pow_exponent` 1000, `max_result_digits` 5000) would leave `2^1001` unevaluated.

use acas_engine::{CancelToken, Engine, EngineOp, EngineOutput, EngineRequest, SimplifyOptions};
use acas_expr::Expr;
use acas_expr::parser::{ParseContext, parse};
use acas_symplex::SymplexEngine;
use num_bigint::BigInt;

fn simplify(text: &str) -> Expr {
    let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr,
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 30_000,
    };
    match SymplexEngine::new().run(&request, &CancelToken::new()) {
        Ok(EngineOutput { mut results, .. }) if results.len() == 1 => results.remove(0),
        other => panic!("{text}: {other:?}"),
    }
}

fn factorial(n: u32) -> BigInt {
    (1..=n).map(BigInt::from).product()
}

#[test]
fn a_thousand_factorial_is_exact() {
    assert_eq!(simplify("1000!"), Expr::Int(factorial(1000)));
}

#[test]
fn a_power_over_the_default_exponent_cap_is_exact() {
    assert_eq!(simplify("2^1001"), Expr::Int(BigInt::from(2).pow(1001)));
}

#[test]
fn a_result_over_the_default_digit_cap_is_exact() {
    // 5002 digits; symplex's default stops at 5000.
    assert_eq!(simplify("10^5001"), Expr::Int(BigInt::from(10).pow(5001)));
}

#[test]
fn a_factorial_over_the_default_digit_cap_is_exact() {
    // 2000! has 5736 digits.
    assert_eq!(simplify("2000!"), Expr::Int(factorial(2000)));
}

#[test]
fn exact_integers_mix_with_symbols() {
    // The caps apply inside larger expressions too.
    let got = simplify("2^1001 - 2*2^1000");
    assert_eq!(got, Expr::Int(BigInt::from(0)));
}
