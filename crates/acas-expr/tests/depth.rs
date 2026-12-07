//! `Expr::depth` (ADR 0030 §8; implementation-plan R1c): the number of levels, computed
//! without recursion so the engine can refuse a too-deep result before it prints it.

use acas_expr::build::*;
use acas_expr::{Expr, parse_canonical};

fn parsed(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("parse_canonical({text:?}): {e}"))
}

#[test]
fn a_leaf_has_depth_one() {
    assert_eq!(int(3).depth(), 1);
    assert_eq!(sym("x").depth(), 1);
    assert_eq!(dec(15, -1).depth(), 1);
}

#[test]
fn a_node_is_one_more_than_its_deepest_child() {
    assert_eq!(neg(sym("x")).depth(), 2);
    assert_eq!(parsed("x + y").depth(), 2);
    // Add [x, Mul [2, Pow [y, 3]]]: the Pow is the deepest branch.
    assert_eq!(parsed("x + 2*y^3").depth(), 4);
    assert_eq!(parsed("sin(cos(x))").depth(), 3);
}

#[test]
fn an_empty_node_has_depth_one() {
    assert_eq!(node(acas_expr::Head::Vector, vec![]).depth(), 1);
}

#[test]
fn a_very_deep_chain_is_measured_without_recursion() {
    const LEVELS: usize = 1_000_000;
    let mut expr = sym("x");
    for _ in 0..LEVELS {
        expr = neg(expr);
    }
    assert_eq!(expr.depth(), LEVELS + 1);
    // Dropping a tree this deep recurses once per level; the test leaks it instead.
    std::mem::forget(expr);
}
