//! The tree walkers `Expr::any`, `Expr::map_bottom_up` and `Expr::try_map_bottom_up`: which
//! nodes they visit, in which order, and what they rebuild.

use acas_expr::{Expr, Head, parse_canonical, print_canonical};

fn parsed(text: &str) -> Expr {
    parse_canonical(text).unwrap()
}

/// The canonical text of every node `map_bottom_up` hands to its function, in order.
fn visits(text: &str) -> Vec<String> {
    let mut seen = Vec::new();
    parsed(text).map_bottom_up(|node| {
        seen.push(print_canonical(&node));
        node
    });
    seen
}

#[test]
fn any_tests_the_root_and_every_node_below_it() {
    let expr = parsed("sin(x + 2)*y");
    for name in ["x", "y"] {
        assert!(expr.any(|node| *node == parsed(name)), "{name}");
    }
    assert!(expr.any(|node| *node == expr));
    assert!(expr.any(|node| matches!(node, Expr::Node(Head::Fn(_), _))));
    assert!(!expr.any(|node| *node == parsed("z")));
    assert!(parsed("x").any(|node| *node == parsed("x")));
}

#[test]
fn any_stops_at_the_first_match() {
    let calls = std::cell::Cell::new(0);
    assert!(parsed("a + b + c").any(|node| {
        calls.set(calls.get() + 1);
        *node == parsed("a")
    }));
    // The sum itself, then its first term.
    assert_eq!(calls.get(), 2);
}

#[test]
fn map_bottom_up_visits_leaves_and_nodes_children_first_and_left_to_right() {
    assert_eq!(visits("sin(a)*b"), ["a", "sin(a)", "b", "sin(a)*b"]);
    assert_eq!(visits("x"), ["x"]);
}

#[test]
fn map_bottom_up_hands_a_node_its_mapped_children() {
    let mapped = parsed("sin(x)*x").map_bottom_up(|node| {
        if node == parsed("x") {
            parsed("y")
        } else if node == parsed("sin(y)") {
            parsed("z")
        } else {
            node
        }
    });
    assert_eq!(mapped, parsed("z*y"));
}

#[test]
fn try_map_bottom_up_rebuilds_like_map_bottom_up() {
    let mapped: Result<Expr, String> = parsed("[x, x^2]").try_map_bottom_up(|node| {
        Ok(if node == parsed("x") {
            parsed("3")
        } else {
            node
        })
    });
    assert_eq!(mapped.unwrap(), parsed("[3, 3^2]"));
}

#[test]
fn try_map_bottom_up_stops_at_the_first_error() {
    let mut seen = Vec::new();
    let failed = parsed("a + b + c").try_map_bottom_up(|node| {
        seen.push(print_canonical(&node));
        if node == parsed("b") {
            Err("b")
        } else {
            Ok(node)
        }
    });
    assert_eq!(failed, Err("b"));
    assert_eq!(seen, ["a", "b"]);
}
