//! Simplify's rational pass reaches the places Simplify walks: the two sides of a relation, the
//! entries of a vector and a matrix, and a quotient inside a sum. The golden file holds the
//! single-expression rows.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineOutput, SimplifyOptions};
use acas_expr::print_canonical;

/// The canonical text of Simplify's single result for `text`, panicking with the response on
/// an error.
fn simplified(text: &str) -> String {
    let response = run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    });
    let Ok(EngineOutput { results, .. }) = response else {
        panic!("{text}: {response:?}");
    };
    assert_eq!(results.len(), 1, "{text}: Simplify gives one result");
    print_canonical(&results[0])
}

#[test]
fn both_sides_of_a_relation_are_cancelled() {
    assert_eq!(
        simplified("(x^2 - y^2)/(x - y) = (a*b + a*c)/(a*d)"),
        "x + y = (b + c)/d"
    );
}

#[test]
fn every_entry_of_a_vector_is_cancelled() {
    assert_eq!(
        simplified("[(x^2 - y^2)/(x - y), 1/x + 1/y, (a*c*g - b*c*d)/(a*g - b*d)]"),
        "[x + y, 1/x + 1/y, c]"
    );
}

#[test]
fn every_entry_of_a_matrix_is_cancelled() {
    assert_eq!(
        simplified("[[(x^2 - y^2)/(x - y), 1], [1/x, (a*x + a*y)/(x + y)]]"),
        "[[x + y, 1], [1/x, a]]"
    );
}

#[test]
fn a_system_of_relations_keeps_its_shape() {
    assert_eq!(
        simplified(
            "[a*((c*g - b*f)/(a*g - b*d)) + b*((a*f - c*d)/(a*g - b*d)) = c, \
             d*((c*g - b*f)/(a*g - b*d)) + g*((a*f - c*d)/(a*g - b*d)) = f]"
        ),
        "[c = c, f = f]"
    );
}

#[test]
fn a_cancelled_quotient_inside_a_sum_joins_the_other_terms() {
    assert_eq!(simplified("(x^2 - y^2)/(x - y) + 2*(x + y)"), "3*x + 3*y");
}

#[test]
fn the_result_is_a_fixed_point() {
    for text in [
        "(a*c*g - b*c*d)/(a*g - b*h)",
        "a*x/(x + y) + a*y/(x + y) + 1",
        "4*(3*x + 2)/(4*(2*x + 1))",
    ] {
        let once = simplified(text);
        assert_eq!(simplified(&once), once, "{text}");
    }
}
