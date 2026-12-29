//! Integer powers of complex numbers built from rationals, `i` and roots of rationals: Simplify
//! and Expand give their rectangular value for every exponent, positive or negative. A base with a
//! nested radical keeps its power, and so does a real surd. A value is checked for the absence of
//! a power of the base and, where the order of its terms is not fixed, by Check.

mod common;
use common::*;

use acas_engine::{EngineOp, SimplifyOptions};
use acas_expr::{Expr, Head, print_canonical};

/// The one result of `op`, panicking with the response on an error or any other shape.
fn one(op: EngineOp) -> Expr {
    let shown = format!("{op:?}");
    let output = run_default(op).unwrap_or_else(|error| panic!("{shown}: {error:?}"));
    assert_eq!(output.results.len(), 1, "{shown}");
    output.results[0].clone()
}

fn simplified(text: &str) -> Expr {
    one(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

fn expanded(text: &str) -> Expr {
    one(EngineOp::Expand {
        expr: typed(text),
        vars: Vec::new(),
    })
}

fn has_i(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Sym(name) if name.as_str() == "i"))
}

/// Whether `expr` holds a power of something with `i` in it.
fn has_complex_power(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Pow, children) if children.first().is_some_and(has_i))
    })
}

/// Asserts that `result` is free of complex powers and equals `value`.
fn assert_value(result: &Expr, value: &str, input: &str) {
    let text = print_canonical(result);
    assert!(!has_complex_power(result), "{input}: {text}");
    let verdict = canonical_one(run_default(EngineOp::Check(typed(&format!(
        "{text} = {value}"
    )))));
    assert_eq!(verdict, "true", "{input} gave {text}");
}

const ROOT_OF_UNITY: &str = "(-1/2 + sqrt(3)/2 i)";

#[test]
fn a_power_of_a_surd_complex_number_past_ten_is_evaluated() {
    for (exponent, value) in [(11, "-1/2 - sqrt(3) i/2"), (100, "-1/2 + sqrt(3) i/2")] {
        let input = format!("{ROOT_OF_UNITY}^{exponent}");
        assert_value(&simplified(&input), value, &input);
    }
    for exponent in [12, 33, 999] {
        let input = format!("{ROOT_OF_UNITY}^{exponent}");
        assert_eq!(print_canonical(&simplified(&input)), "1", "{input}");
    }
}

#[test]
fn a_power_inside_a_larger_expression_is_evaluated() {
    let input = format!("x + 2 {ROOT_OF_UNITY}^12");
    assert_value(&simplified(&input), "x + 2", &input);
}

#[test]
fn a_negative_power_is_rectangular() {
    let input = "(1 + sqrt(2) i)^(-40)";
    let result = simplified(input);
    assert!(
        !result.any(|node| matches!(node, Expr::Node(Head::Fn(_), args)
            if args.iter().any(has_i) || args.len() > 1)),
        "{}",
        print_canonical(&result)
    );
    assert_value(
        &result,
        "3037005137/12157665459056928801 - 1211252504 sqrt(2) i/12157665459056928801",
        input,
    );
}

#[test]
fn two_surds_are_evaluated_together() {
    let input = "((sqrt(2) + sqrt(3) i)/sqrt(5))^12 * ((sqrt(2) - sqrt(3) i)/sqrt(5))^12";
    assert_eq!(print_canonical(&simplified(input)), "1", "{input}");
}

#[test]
fn expand_evaluates_a_numeric_complex_power() {
    let input = "(1/2 + sqrt(2) i)^11";
    assert_value(&expanded(input), "99529/2048 + 51811 sqrt(2) i/1024", input);
}

#[test]
fn expand_evaluates_the_powers_left_in_a_binomial_expansion() {
    let input = "(x + sqrt(2) i)^12";
    let result = expanded(input);
    assert!(!has_complex_power(&result), "{}", print_canonical(&result));
}

#[test]
fn a_nested_radical_or_a_real_surd_keeps_its_power() {
    for input in [
        "(sqrt(1 + sqrt(2)) + i)^20",
        "(1 + sqrt(2))^12",
        "(x + i)^12",
    ] {
        let result = simplified(input);
        assert!(
            result.any(|node| matches!(node, Expr::Node(Head::Pow, children)
                if matches!(children.first(), Some(Expr::Node(Head::Add, _))))),
            "{input}: {}",
            print_canonical(&result)
        );
    }
}

#[test]
fn expand_distributes_a_large_power_over_a_product() {
    for input in ["(x + sqrt(2) y)^12", "(x + sqrt(2) i y)^12", "(x y)^20"] {
        let result = expanded(input);
        assert!(
            !result.any(|node| matches!(node, Expr::Node(Head::Pow, children)
                if matches!(children.first(), Some(Expr::Node(Head::Mul, _))))),
            "{input}: {}",
            print_canonical(&result)
        );
    }
}

#[test]
fn expand_keeps_its_partial_fractions_with_i() {
    for (input, expected) in [
        ("1/(x - i)", "1/(x - i)"),
        ("i/(x^2 + 1)", "1/(2*(x - i)) - 1/(2*(x + i))"),
    ] {
        assert_eq!(print_canonical(&expanded(input)), expected, "{input}");
    }
}
