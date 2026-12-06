//! Path navigation and replacement (implementation-plan P1.1).

use acas_expr::build::*;
use acas_expr::{Expr, Path, PathError, is_normal_form};

fn p(indices: &[usize]) -> Path {
    Path(indices.to_vec())
}

fn x() -> Expr {
    sym("x")
}

/// `2x - x^2 + 1` = `Add[Mul[2, x], Neg(Pow(x, 2)), 1]`.
fn tree() -> Expr {
    add(vec![mul(vec![int(2), x()]), neg(pow(x(), int(2))), int(1)])
}

// ---- Path basics ----

#[test]
fn root_is_the_empty_path() {
    assert_eq!(Path::root(), p(&[]));
    assert!(Path::root().is_root());
    assert!(!p(&[0]).is_root());
}

#[test]
fn parent_drops_the_last_index() {
    assert_eq!(p(&[0, 1]).parent(), Some(p(&[0])));
    assert_eq!(p(&[2]).parent(), Some(Path::root()));
    assert_eq!(Path::root().parent(), None);
}

#[test]
fn child_appends_an_index() {
    assert_eq!(Path::root().child(2), p(&[2]));
    assert_eq!(p(&[0]).child(1), p(&[0, 1]));
}

// ---- get ----

#[test]
fn get_root_is_the_whole_tree() {
    let e = tree();
    assert_eq!(e.get(&Path::root()), Some(&e));
}

#[test]
fn get_follows_child_indices() {
    let e = tree();
    assert_eq!(e.get(&p(&[0])), Some(&mul(vec![int(2), x()])));
    assert_eq!(e.get(&p(&[0, 1])), Some(&x()));
    assert_eq!(e.get(&p(&[1, 0, 1])), Some(&int(2)));
    assert_eq!(e.get(&p(&[2])), Some(&int(1)));
}

#[test]
fn get_outside_the_tree_is_none() {
    let e = tree();
    assert_eq!(e.get(&p(&[3])), None);
    assert_eq!(e.get(&p(&[0, 1, 0])), None); // x is an atom
    assert_eq!(e.get(&p(&[5, 0])), None);
}

// ---- siblings ----

#[test]
fn next_sibling_moves_right() {
    let e = tree();
    assert_eq!(p(&[0]).next_sibling(&e), Some(p(&[1])));
    assert_eq!(p(&[1]).next_sibling(&e), Some(p(&[2])));
    assert_eq!(p(&[0, 0]).next_sibling(&e), Some(p(&[0, 1])));
}

#[test]
fn next_sibling_stops_at_the_last_child() {
    let e = tree();
    assert_eq!(p(&[2]).next_sibling(&e), None);
    assert_eq!(p(&[1, 0]).next_sibling(&e), None); // Neg has one child
}

#[test]
fn prev_sibling_moves_left() {
    let e = tree();
    assert_eq!(p(&[1]).prev_sibling(&e), Some(p(&[0])));
    assert_eq!(p(&[0, 1]).prev_sibling(&e), Some(p(&[0, 0])));
}

#[test]
fn prev_sibling_stops_at_the_first_child() {
    let e = tree();
    assert_eq!(p(&[0]).prev_sibling(&e), None);
    assert_eq!(p(&[1, 0, 0]).prev_sibling(&e), None);
}

#[test]
fn root_has_no_siblings() {
    let e = tree();
    assert_eq!(Path::root().next_sibling(&e), None);
    assert_eq!(Path::root().prev_sibling(&e), None);
}

#[test]
fn siblings_of_a_path_outside_the_tree_are_none() {
    let e = tree();
    assert_eq!(p(&[9]).next_sibling(&e), None);
    assert_eq!(p(&[9]).prev_sibling(&e), None);
    assert_eq!(p(&[0, 1, 0]).prev_sibling(&e), None);
}

// ---- first child ----

#[test]
fn first_child_goes_down() {
    let e = tree();
    assert_eq!(Path::root().first_child(&e), Some(p(&[0])));
    assert_eq!(p(&[1]).first_child(&e), Some(p(&[1, 0])));
    assert_eq!(p(&[1, 0]).first_child(&e), Some(p(&[1, 0, 0])));
}

#[test]
fn first_child_of_an_atom_is_none() {
    let e = tree();
    assert_eq!(p(&[0, 1]).first_child(&e), None);
    assert_eq!(Path::root().first_child(&x()), None);
}

#[test]
fn first_child_of_a_node_without_children_is_none() {
    let e = call("f", vec![]);
    assert_eq!(Path::root().first_child(&e), None);
}

#[test]
fn first_child_outside_the_tree_is_none() {
    assert_eq!(p(&[9]).first_child(&tree()), None);
}

// ---- last child, first and last sibling (P6.1a; derive-reference §2d checks 19) ----

#[test]
fn last_child_goes_down_to_the_last_operand() {
    let e = tree();
    assert_eq!(Path::root().last_child(&e), Some(p(&[2])));
    assert_eq!(p(&[0]).last_child(&e), Some(p(&[0, 1])));
    assert_eq!(p(&[1]).last_child(&e), Some(p(&[1, 0])));
}

#[test]
fn last_child_of_an_atom_or_an_empty_node_is_none() {
    assert_eq!(p(&[0, 1]).last_child(&tree()), None);
    assert_eq!(Path::root().last_child(&call("f", vec![])), None);
}

#[test]
fn last_child_outside_the_tree_is_none() {
    assert_eq!(p(&[9]).last_child(&tree()), None);
}

#[test]
fn first_sibling_goes_to_the_first_operand() {
    let e = tree();
    assert_eq!(p(&[2]).first_sibling(&e), Some(p(&[0])));
    assert_eq!(p(&[1, 0, 1]).first_sibling(&e), Some(p(&[1, 0, 0])));
}

#[test]
fn last_sibling_goes_to_the_last_operand() {
    let e = tree();
    assert_eq!(p(&[0]).last_sibling(&e), Some(p(&[2])));
    assert_eq!(p(&[0, 0]).last_sibling(&e), Some(p(&[0, 1])));
}

#[test]
fn first_and_last_sibling_stay_put_at_the_ends() {
    // Derive's Home/End at the first/last operand keeps the highlight where it is.
    let e = tree();
    assert_eq!(p(&[0]).first_sibling(&e), Some(p(&[0])));
    assert_eq!(p(&[2]).last_sibling(&e), Some(p(&[2])));
}

#[test]
fn an_only_child_is_its_own_first_and_last_sibling() {
    let e = tree();
    assert_eq!(p(&[1, 0]).first_sibling(&e), Some(p(&[1, 0])));
    assert_eq!(p(&[1, 0]).last_sibling(&e), Some(p(&[1, 0])));
}

#[test]
fn root_has_no_first_or_last_sibling() {
    let e = tree();
    assert_eq!(Path::root().first_sibling(&e), None);
    assert_eq!(Path::root().last_sibling(&e), None);
}

#[test]
fn first_and_last_sibling_outside_the_tree_are_none() {
    let e = tree();
    assert_eq!(p(&[9]).first_sibling(&e), None);
    assert_eq!(p(&[9]).last_sibling(&e), None);
    assert_eq!(p(&[0, 1, 0]).first_sibling(&e), None);
}

// ---- replace_at ----

#[test]
fn replace_at_root_returns_the_new_expression() {
    assert_eq!(tree().replace_at(&Path::root(), sym("y")), Ok(sym("y")));
}

#[test]
fn replace_at_a_leaf() {
    let expected = add(vec![
        mul(vec![int(2), sym("y")]),
        neg(pow(x(), int(2))),
        int(1),
    ]);
    assert_eq!(tree().replace_at(&p(&[0, 1]), sym("y")), Ok(expected));
}

#[test]
fn replace_at_a_deep_node() {
    let expected = add(vec![mul(vec![int(2), x()]), neg(pow(x(), int(3))), int(1)]);
    assert_eq!(tree().replace_at(&p(&[1, 0, 1]), int(3)), Ok(expected));
}

#[test]
fn replace_at_leaves_the_original_unchanged() {
    let e = tree();
    let _ = e.replace_at(&p(&[0]), sym("y"));
    assert_eq!(e, tree());
}

#[test]
fn replace_at_outside_the_tree_is_an_error() {
    assert_eq!(
        tree().replace_at(&p(&[3]), sym("y")),
        Err(PathError::NotFound(p(&[3])))
    );
    assert_eq!(
        tree().replace_at(&p(&[0, 1, 0]), sym("y")),
        Err(PathError::NotFound(p(&[0, 1, 0])))
    );
}

#[test]
fn replace_at_does_not_normalize() {
    let e = tree()
        .replace_at(&p(&[2]), add(vec![sym("a"), sym("b")]))
        .expect("path exists");
    assert_eq!(e.get(&p(&[2])), Some(&add(vec![sym("a"), sym("b")])));
    assert!(!is_normal_form(&e));
}

#[test]
fn path_error_message_names_the_path() {
    let msg = PathError::NotFound(p(&[3])).to_string();
    assert!(msg.contains("no subexpression"), "{msg}");
    assert!(msg.contains('3'), "{msg}");
}
