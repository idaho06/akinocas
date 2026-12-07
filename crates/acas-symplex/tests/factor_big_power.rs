//! Factoring into a high power answers at once (ADR 0030 §7; implementation-plan R2b). The
//! factor order's keys used to expand every power into unsimplified coefficient trees, so a
//! factor `(x + 1)^30` built about 2^30 nodes. A watchdog aborts the process if a case hangs,
//! because an abandoned thread would keep allocating.

mod common;
use common::*;

use std::time::Duration;

use acas_engine::{EngineOp, FactorAmount};

/// Aborts the whole test process if it is still running after `secs` seconds.
fn watchdog(secs: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(secs));
        eprintln!("factor_big_power: still running after {secs} s, aborting");
        std::process::abort();
    });
}

/// The product of polynomials given by ascending coefficients.
fn product(factors: &[Vec<i128>]) -> Vec<i128> {
    factors.iter().fold(vec![1], |acc, f| {
        let mut out = vec![0; acc.len() + f.len() - 1];
        for (i, a) in acc.iter().enumerate() {
            for (j, b) in f.iter().enumerate() {
                out[i + j] += a * b;
            }
        }
        out
    })
}

/// `poly^k` repeated as factors.
fn power(poly: &[i128], k: usize) -> Vec<Vec<i128>> {
    vec![poly.to_vec(); k]
}

/// The expanded polynomial as typed text, highest power first: `x^2 + 2*x + 1`.
fn expanded(coeffs: &[i128]) -> String {
    let mut text = String::new();
    for (k, &c) in coeffs.iter().enumerate().rev().filter(|(_, c)| **c != 0) {
        let sign = if c < 0 { "-" } else { "+" };
        let size = c.abs();
        let monomial = match k {
            0 => size.to_string(),
            1 if size == 1 => "x".to_string(),
            1 => format!("{size}*x"),
            _ if size == 1 => format!("x^{k}"),
            _ => format!("{size}*x^{k}"),
        };
        if text.is_empty() {
            if c < 0 {
                text.push('-');
            }
        } else {
            text.push_str(&format!(" {sign} "));
        }
        text.push_str(&monomial);
    }
    text
}

fn factor(text: &str) -> String {
    canonical_one(run_default(EngineOp::Factor {
        expr: typed(text),
        amount: FactorAmount::Rational,
        vars: Vec::new(),
    }))
}

#[test]
fn the_expansion_helper_writes_typed_text() {
    assert_eq!(expanded(&product(&power(&[1, 1], 2))), "x^2 + 2*x + 1");
    assert_eq!(
        expanded(&product(&[vec![-2, 1], vec![1, 1]])),
        "x^2 - x - 2"
    );
}

#[test]
fn high_powers_factor_at_once() {
    watchdog(20);
    let x_plus_1 = vec![1, 1];
    let x_minus_2 = vec![-2, 1];
    let quadratic = vec![1, 1, 1];

    assert_eq!(
        factor(&expanded(&product(&power(&x_plus_1, 30)))),
        "(x + 1)^30"
    );

    let mut factors = power(&x_minus_2, 40);
    factors.push(x_plus_1.clone());
    assert_eq!(factor(&expanded(&product(&factors))), "(x + 1)*(x - 2)^40");

    let mut factors = power(&quadratic, 20);
    factors.push(vec![-3, 0, 1]);
    assert_eq!(
        factor(&expanded(&product(&factors))),
        "(x^2 - 3)*(x^2 + x + 1)^20"
    );
}
