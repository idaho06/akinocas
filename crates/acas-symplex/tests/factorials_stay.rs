//! Simplify answers in factorials when the input is written with factorials, and in `gamma` when
//! the input has a `gamma` call.

mod common;
use common::*;

use acas_engine::{EngineOp, SimplifyOptions};

fn simplify(text: &str) -> String {
    canonical_one(run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }))
}

#[test]
fn a_difference_of_factorials_stays_in_factorials() {
    assert_eq!(simplify("(n+1)! - n!"), "n*n!");
    assert_eq!(simplify("n! - (n-1)!"), "(n - 1)*(n - 1)!");
    let got = simplify("(n+1)! - (n+2)!");
    assert!(!got.contains("gamma") && got.contains('!'), "{got}");
}

#[test]
fn an_input_with_gamma_keeps_gamma() {
    for text in ["gamma(n+2) - gamma(n+1)", "gamma(n+2) - gamma(n+1) + n!"] {
        let got = simplify(text);
        assert!(
            got.contains("gamma(") && !got.contains('!'),
            "{text}: {got}"
        );
    }
}
