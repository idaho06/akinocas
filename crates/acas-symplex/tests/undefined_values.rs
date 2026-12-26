//! The engine's undirected infinity (`zoo`) and undefined (`nan`) values: the tree conversion
//! both ways, Simplify, a list with an undefined element, and Approximate keeping the values.

mod common;
use common::*;

use acas_engine::{
    AngleUnit, EngineOp, EngineOutput, EngineResponse, EvalSettings, SimplifyOptions,
};
use acas_expr::build::sym;
use acas_expr::{Expr, Head};
use acas_symplex::{from_tree, to_tree};
use symplex::tree::ExprTree as T;

/// The one result, next to which only the warnings for an unbounded or undefined value stand.
fn canonical_one(response: EngineResponse) -> String {
    canonical_warned(response, &SPECIAL_VALUES)
}

fn simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

fn approximate(text: &str, digits: u32) -> EngineResponse {
    run_default(EngineOp::Approximate {
        expr: typed(text),
        digits,
    })
}

#[test]
fn the_constants_convert_to_the_engine_values_and_back() {
    assert_eq!(to_tree(&sym("zoo")).unwrap(), T::ComplexInfinity);
    assert_eq!(to_tree(&sym("nan")).unwrap(), T::NaN);
    assert_eq!(from_tree(&T::ComplexInfinity).unwrap(), sym("zoo"));
    assert_eq!(from_tree(&T::NaN).unwrap(), sym("nan"));
}

#[test]
fn simplify_gives_the_undirected_infinity_and_undefined() {
    let cases = [
        ("1/0", "zoo"),
        ("tan(pi/2)", "zoo"),
        ("cot(0)", "zoo"),
        ("zoo + 1", "zoo"),
        ("2*zoo", "zoo"),
        ("1/zoo", "0"),
        ("uinf + 1", "zoo"),
        ("0/0", "nan"),
        ("inf - inf", "nan"),
        ("0*zoo", "nan"),
        ("undef", "nan"),
    ];
    let mut failures = Vec::new();
    for (input, expected) in cases {
        let got = canonical_one(simplify(input));
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_list_keeps_an_undefined_element_next_to_the_others() {
    assert_eq!(canonical_one(simplify("[1/0, 2]")), "[zoo, 2]");
    assert_eq!(canonical_one(simplify("[0/0, 1/0, 3]")), "[nan, zoo, 3]");
}

#[test]
fn a_generator_survives_the_poles_of_the_tangent() {
    // The tangent of 90° in degree mode, the book's trigonometric table.
    let settings = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..Default::default()
    };
    let response = run(
        EngineOp::Simplify {
            expr: typed("vector(tan(n*30), n, 0, 6)"),
            options: SimplifyOptions::default(),
        },
        settings,
    );
    let Ok(EngineOutput { results, .. }) = response else {
        panic!("{response:?}");
    };
    let Some(Expr::Node(Head::Vector, items)) = results.first() else {
        panic!("{results:?}");
    };
    assert_eq!(items.len(), 7);
    assert_eq!(items[3], sym("zoo"), "{items:?}");
}

#[test]
fn degree_mode_tangent_of_ninety_is_the_undirected_infinity() {
    let settings = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..Default::default()
    };
    for input in ["tan(90)", "cot(0)"] {
        let response = run(
            EngineOp::Simplify {
                expr: typed(input),
                options: SimplifyOptions::default(),
            },
            settings.clone(),
        );
        assert_eq!(canonical_one(response), "zoo", "{input}");
    }
}

#[test]
fn approximate_keeps_infinite_and_undefined_values() {
    assert_eq!(canonical_one(approximate("1/0", 10)), "zoo");
    assert_eq!(canonical_one(approximate("tan(pi/2)", 10)), "zoo");
    assert_eq!(canonical_one(approximate("inf", 10)), "inf");
    assert_eq!(canonical_one(approximate("0/0", 10)), "nan");
    assert_eq!(
        canonical_one(approximate("[1/0, 1/3]", 5)),
        "[zoo, 0.33333]"
    );
}
