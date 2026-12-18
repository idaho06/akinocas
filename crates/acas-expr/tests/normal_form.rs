//! Normal form of the expression tree.

use acas_expr::build::*;
use acas_expr::{Decimal, Expr, Head, is_normal_form};
use num_bigint::BigInt;
use num_rational::BigRational;

fn x() -> Expr {
    sym("x")
}

fn assert_normal(e: Expr) {
    assert!(is_normal_form(&e), "expected normal form: {e:?}");
}

fn assert_not_normal(e: Expr) {
    assert!(!is_normal_form(&e), "expected NOT normal form: {e:?}");
}

// ---- atoms ----

#[test]
fn atoms_are_normal() {
    assert_normal(int(0));
    assert_normal(int(42));
    assert_normal(dec(15, -1));
    assert_normal(dec(2, 3));
    assert_normal(x());
}

// ---- rule 1: no negative literals ----

#[test]
fn r1_negative_int_is_not_normal() {
    assert_not_normal(Expr::Int(BigInt::from(-3)));
}

#[test]
fn r1_negative_decimal_mantissa_is_not_normal() {
    assert_not_normal(Expr::Decimal(Decimal {
        mantissa: BigInt::from(-15),
        exp10: -1,
    }));
}

#[test]
fn r1_negative_value_is_neg_of_literal() {
    assert_normal(neg(int(3)));
    assert_normal(neg(dec(15, -1)));
}

#[test]
fn r1_negative_literal_deep_inside_is_found() {
    assert_not_normal(add(vec![x(), mul(vec![Expr::Int(BigInt::from(-2)), x()])]));
}

// ---- rule 2: flat n-ary Add and Mul with at least two children ----

#[test]
fn r2_add_and_mul_with_two_or_more_children() {
    assert_normal(add(vec![x(), int(1)]));
    assert_normal(add(vec![x(), int(1), sym("y")]));
    assert_normal(mul(vec![int(2), x()]));
    assert_normal(mul(vec![int(2), x(), sym("y")]));
}

#[test]
fn r2_add_with_fewer_than_two_children_is_not_normal() {
    assert_not_normal(add(vec![]));
    assert_not_normal(add(vec![x()]));
}

#[test]
fn r2_mul_with_fewer_than_two_children_is_not_normal() {
    assert_not_normal(mul(vec![]));
    assert_not_normal(mul(vec![x()]));
}

#[test]
fn r2_nested_add_is_not_normal() {
    assert_not_normal(add(vec![x(), add(vec![sym("y"), int(1)])]));
}

#[test]
fn r2_nested_mul_is_not_normal() {
    assert_not_normal(mul(vec![mul(vec![int(2), x()]), sym("y")]));
}

#[test]
fn r2_mixed_nesting_is_normal() {
    assert_normal(add(vec![x(), mul(vec![int(2), sym("y")])]));
    assert_normal(mul(vec![int(2), add(vec![x(), int(1)])]));
}

#[test]
fn r2_sum_under_neg_inside_sum_is_normal() {
    // a - (b + c)
    assert_normal(add(vec![sym("a"), neg(add(vec![sym("b"), sym("c")]))]));
}

// ---- rule 3: subtraction is a negated term ----

#[test]
fn r3_subtraction_shapes() {
    // a - b + c
    assert_normal(add(vec![sym("a"), neg(sym("b")), sym("c")]));
    // a - 2x
    assert_normal(add(vec![sym("a"), neg(mul(vec![int(2), x()]))]));
    // -2x^2
    assert_normal(mul(vec![neg(int(2)), pow(x(), int(2))]));
    // -x^2
    assert_normal(neg(pow(x(), int(2))));
    // a - -b
    assert_normal(add(vec![sym("a"), neg(neg(sym("b")))]));
}

// ---- rule 4: fixed arities ----

#[test]
fn r4_binary_heads_need_exactly_two_children() {
    for head in [
        Head::Div,
        Head::Pow,
        Head::Eq,
        Head::Ne,
        Head::Lt,
        Head::Le,
        Head::Gt,
        Head::Ge,
        Head::Define,
    ] {
        assert_normal(node(head.clone(), vec![x(), int(1)]));
        assert_not_normal(node(head.clone(), vec![x()]));
        assert_not_normal(node(head.clone(), vec![x(), int(1), int(2)]));
    }
}

#[test]
fn r4_unary_heads_need_exactly_one_child() {
    for head in [Head::Neg, Head::Factorial] {
        assert_normal(node(head.clone(), vec![x()]));
        assert_not_normal(node(head.clone(), vec![]));
        assert_not_normal(node(head.clone(), vec![x(), int(1)]));
    }
}

#[test]
fn r4_vector_may_be_empty() {
    assert_normal(vector(vec![int(1)]));
    assert_normal(vector(vec![int(1), x(), int(3)]));
    assert_normal(vector(vec![]));
}

#[test]
fn r4_matrix_of_equal_rows_is_normal() {
    assert_normal(matrix(vec![vec![int(1), int(2)], vec![int(3), int(4)]]));
    assert_normal(matrix(vec![vec![x()]]));
}

#[test]
fn r4_matrix_shape_violations_are_not_normal() {
    // no rows
    assert_not_normal(matrix(vec![]));
    // ragged rows
    assert_not_normal(matrix(vec![vec![int(1), int(2)], vec![int(3)]]));
    // a row that is not a Vector
    assert_not_normal(node(Head::Matrix, vec![int(1)]));
}

#[test]
fn r4_functions_take_any_number_of_arguments() {
    assert_normal(func("sin", vec![x()]));
    // `RootOf` is an engine function name, not a built-in: its printed text reads back as a
    // call, so the `Fn` node is not a print/parse fixed point
    assert_not_normal(func("RootOf", vec![x(), int(1)]));
    assert_normal(call("f", vec![]));
    assert_normal(call("g", vec![x(), sym("y"), int(3)]));
}

// ---- rule 4: a function or call name must read back as the same head ----

#[test]
fn r4_fn_names_with_a_head_of_their_own_are_not_normal() {
    // The parser maps these built-ins to a calculus head, the transpose head or piecewise,
    // so the printed text reparses to a different node.
    for name in [
        "diff",
        "int",
        "lim",
        "sum",
        "prod",
        "taylor",
        "transpose",
        "if",
    ] {
        assert_not_normal(func(name, vec![x(), x(), int(1), int(2)]));
    }
}

#[test]
fn r4_fn_names_unknown_to_the_parser_are_not_normal() {
    // An unknown name reads back as a call, an alias under its canonical name.
    assert_not_normal(func("myfun", vec![x()]));
    assert_not_normal(func("conjugate", vec![x()]));
}

#[test]
fn r4_fn_names_that_stay_fn_are_normal() {
    assert_normal(func("sin", vec![x()]));
    // The list generators and piecewise are built-ins the parser keeps as `Fn`.
    assert_normal(func("solve", vec![eq(x(), int(1)), x()]));
    assert_normal(func("vector", vec![x(), sym("k"), int(3)]));
    assert_normal(func(
        "piecewise",
        vec![int(1), node(Head::Lt, vec![x(), int(0)]), int(0)],
    ));
}

#[test]
fn r4_call_names_known_to_the_parser_are_not_normal() {
    // A built-in name reads back as `Fn` or a calculus head …
    assert_not_normal(call("sin", vec![x()]));
    assert_not_normal(call("sum", vec![x(), x(), int(1), int(2)]));
    // … and an alias normalizes to its canonical name on reparse.
    assert_not_normal(call("conjugate", vec![x()]));
    assert_not_normal(call("uinf", vec![x()]));
    assert_normal(call("myfun", vec![x()]));
    assert_normal(call("h_2", vec![x(), int(1)]));
}

// ---- rule 5: calculus nodes ----

#[test]
fn r5_diff_has_three_children() {
    assert_normal(node(Head::Diff, vec![x(), x(), int(1)]));
    assert_not_normal(node(Head::Diff, vec![x(), x()]));
}

#[test]
fn r5_integral_has_two_or_four_children() {
    assert_normal(node(Head::Integral, vec![x(), x()]));
    assert_normal(node(Head::Integral, vec![x(), x(), int(0), int(1)]));
    assert_not_normal(node(Head::Integral, vec![x(), x(), int(0)]));
    assert_not_normal(node(Head::Integral, vec![x()]));
}

#[test]
fn r5_limit_has_three_or_four_children() {
    assert_normal(node(Head::Limit, vec![x(), x(), int(0)]));
    assert_normal(node(Head::Limit, vec![x(), x(), int(0), sym("left")]));
    assert_normal(node(Head::Limit, vec![x(), x(), int(0), sym("right")]));
    assert_not_normal(node(Head::Limit, vec![x(), x()]));
    assert_not_normal(node(
        Head::Limit,
        vec![x(), x(), int(0), sym("left"), int(1)],
    ));
}

#[test]
fn r5_limit_direction_is_left_or_right() {
    assert_not_normal(node(Head::Limit, vec![x(), x(), int(0), sym("up")]));
    assert_not_normal(node(Head::Limit, vec![x(), x(), int(0), int(1)]));
}

#[test]
fn r5_sum_and_product_have_four_children() {
    for head in [Head::Sum, Head::Product] {
        let k = || sym("k");
        assert_normal(node(head.clone(), vec![k(), k(), int(1), sym("n")]));
        assert_not_normal(node(head.clone(), vec![k(), k(), int(1)]));
    }
}

#[test]
fn r5_taylor_has_four_children() {
    assert_normal(node(Head::Taylor, vec![x(), x(), int(0), int(5)]));
    assert_not_normal(node(Head::Taylor, vec![x(), x(), int(0)]));
}

// ---- rule 6: no Rational, no Opaque ----

#[test]
fn r6_rational_is_not_normal() {
    let half = BigRational::new(BigInt::from(1), BigInt::from(2));
    assert_not_normal(Expr::Rational(half.clone()));
    assert_not_normal(add(vec![x(), Expr::Rational(half)]));
}

#[test]
fn r6_opaque_is_not_normal() {
    assert_not_normal(node(Head::Opaque("Foo".into()), vec![x()]));
}

// ---- the check is recursive ----

#[test]
fn violations_are_found_at_any_depth() {
    assert_not_normal(func("sin", vec![add(vec![x()])]));
    assert_not_normal(eq(x(), neg(node(Head::Neg, vec![]))));
    assert_not_normal(call("f", vec![int(1), matrix(vec![])]));
    assert_not_normal(define(
        sym("a"),
        pow(x(), add(vec![int(1), add(vec![x(), x()])])),
    ));
}

#[test]
fn deep_normal_tree_is_normal() {
    // f(x) := sin(x)^2 + 3/(x - 1)!
    let e = define(
        call("f", vec![x()]),
        add(vec![
            pow(func("sin", vec![x()]), int(2)),
            div(int(3), fact(add(vec![x(), neg(int(1))]))),
        ]),
    );
    assert_normal(e);
}
