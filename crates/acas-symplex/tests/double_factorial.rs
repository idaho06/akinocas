//! The double factorial `n!!` of whole numbers, and of a symbol, which stays as typed.

mod common;
use common::*;

use acas_engine::{EngineOp, SimplifyOptions};

fn simplified(text: &str) -> String {
    canonical_one(run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }))
}

#[test]
fn a_whole_number_is_evaluated() {
    for (text, expected) in [
        ("0!!", "1"),
        ("1!!", "1"),
        ("3!!", "3"),
        ("4!!", "8"),
        ("5!!", "15"),
        ("10!!", "3840"),
        ("(3!)!!", "48"),
        ("(3!!)!", "6"),
    ] {
        assert_eq!(simplified(text), expected, "{text}");
    }
}

#[test]
fn a_factorial_of_a_factorial_is_not_a_double_factorial() {
    assert_eq!(simplified("(4!)!"), "620448401733239439360000");
}

#[test]
fn a_symbol_stays() {
    for text in ["n!!", "(n!)!", "(n!!)!"] {
        assert_eq!(simplified(text), text);
    }
}
