//! Binders whose body holds a list that waits for the bound variable, such as `element(v, k)`
//! or an `iterate` of a vector: a sum or product over a short integer range is evaluated term
//! by term, any other binder stays as typed, and no command fails on the list.

mod common;
use common::*;

use acas_engine::{EngineOp, FactorAmount, SimplifyOptions};
use acas_expr::{Name, print_canonical};

/// The `k`-th Fibonacci number, as the sequences library defines it.
const FIB: &str =
    "element(iterate([element(v_, 2), element(v_, 1) + element(v_, 2)], v_, [0, 1], k), 1)";

fn simplify(text: &str) -> EngineOp {
    EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }
}

fn simplified(text: &str) -> String {
    let output = run_default(simplify(text)).unwrap_or_else(|error| panic!("{text}: {error:?}"));
    print_canonical(&output.results[0])
}

/// The canonical text of `text` as typed.
fn canonical(text: &str) -> String {
    print_canonical(&typed(text))
}

fn assert_simplified(cases: &[(&str, &str)]) {
    for (input, expected) in cases {
        assert_eq!(simplified(input), canonical(expected), "{input}");
    }
}

#[test]
fn elements_over_a_short_range_are_added_and_multiplied() {
    assert_simplified(&[
        ("sum(element([1, 2, 3], k), k, 1, 3)", "6"),
        ("prod(element([1, 2, 3], k), k, 1, 3)", "6"),
        ("sum(element([1, 2, 3], k)^2, k, 2, 3)", "13"),
        ("sum(element([x, x^2], k), k, 1, 2)", "x^2 + x"),
        ("sum(element([1, 2, 3], k), k, 1, 0)", "0"),
        ("sum(sum(element([1, 2, 3], j), j, 1, k), k, 1, 3)", "10"),
        ("sum(element(vector(j^2, j, 1, 5), k), k, 1, 3)", "14"),
    ]);
}

#[test]
fn an_index_past_the_list_stays_as_a_call() {
    // What holds a list is simplified part by part, so the numbers beside the call stay apart.
    assert_simplified(&[(
        "sum(element([1, 2], k), k, 1, 3)",
        "1 + 2 + element([1, 2], 3)",
    )]);
}

#[test]
fn generators_that_count_with_the_index_are_evaluated() {
    assert_simplified(&[
        ("sum(iterate(2a, a, 1, k), k, 0, 3)", "15"),
        ("sum(dimension(vector(j, j, 1, k)), k, 1, 3)", "6"),
        ("sum(dimension(iterates(2a, a, 1, k)), k, 0, 2)", "6"),
        // The inner sum waits for its own index, so the outer one is taken term by term too.
        ("sum(sum(iterate(2a, a, 1, j), j, 1, k), k, 1, 3)", "22"),
    ]);
    assert_eq!(simplified(&format!("sum({FIB}, k, 0, 5)")), "12");
    assert_eq!(simplified(&format!("sum(({FIB})^2, k, 0, 5)")), "40");
}

#[test]
fn a_long_fibonacci_sum_answers() {
    assert_eq!(
        simplified(&format!("sum({FIB}, k, 0, 100)")),
        "927372692193078999175"
    );
}

#[test]
fn a_binder_that_cannot_take_terms_stays_as_typed() {
    for text in [
        "sum(element([1, 2, 3], k), k, 1, n)",
        "prod(element([1, 2, 3], k), k, 1, inf)",
        "diff(element([x, x^2], k), x)",
        "int(element([x, x^2], k), x)",
        "int(element([x, x^2], k), x, 0, 1)",
        "lim(element([x, x^2], k), x, 1)",
        "taylor(element([x, x^2], k), x, 0, 2)",
        "sum(diff(element([k, k^2], j), k), k, 1, 3)",
        // Equations do not add or multiply into anything.
        "prod(x - element([x = 1, x = 2], k), k, 1, 2)",
        "sum(element([x = 1, x = 2], k), k, 1, 2)",
    ] {
        assert_eq!(simplified(text), canonical(text), "{text}");
    }
}

#[test]
fn each_entry_of_a_list_body_takes_its_own_terms() {
    assert_simplified(&[
        ("sum([element([1, 2, 3], k), 1], k, 1, 3)", "[6, 3]"),
        ("prod([element([1, 2, 3], k), 2], k, 1, 3)", "[6, 8]"),
        ("sum([iterate(2a, a, 1, k), 1], k, 0, 3)", "[15, 4]"),
        (
            "sum([[element([1, 2], k), 0], [0, k]], k, 1, 2)",
            "[[3, 0], [0, 3]]",
        ),
        (
            "sum([element([1, 2, 3], k), k], k, 1, n)",
            "[sum(element([1, 2, 3], k), k, 1, n), n*(n + 1)/2]",
        ),
    ]);
}

#[test]
fn what_already_has_a_closed_form_keeps_it() {
    assert_simplified(&[
        (
            "sum(det([[k, 1], [1, k]]), k, 1, n)",
            "n*(2*n^2 + 3*n - 5)/6",
        ),
        (
            "sum(element([k, k^2], 2), k, 1, n)",
            "n*(2*n^2 + 3*n + 1)/6",
        ),
    ]);
}

#[test]
fn no_command_fails_on_a_waiting_list() {
    let sum = "sum(element([1, 2, 3], k), k, 1, n)";
    let number = "sum(element([1, 2, 3], k), k, 1, 3)";
    let x = Name::new("x");
    let ops = [
        EngineOp::Expand {
            expr: typed(sum),
            vars: Vec::new(),
        },
        EngineOp::Factor {
            expr: typed(sum),
            amount: FactorAmount::default(),
            vars: Vec::new(),
        },
        EngineOp::Approximate {
            expr: typed(sum),
            digits: 10,
        },
        EngineOp::Check(typed(&format!("{sum} = 6"))),
        EngineOp::Solve {
            expr: typed(&format!("x = {sum}")),
            vars: vec![x.clone()],
        },
        EngineOp::Check(typed(&format!("{number} = 6"))),
        EngineOp::Approximate {
            expr: typed(number),
            digits: 10,
        },
        EngineOp::Solve {
            expr: typed(&format!("x = {number}")),
            vars: vec![x],
        },
    ];
    for op in ops {
        let shown = format!("{op:?}");
        if let Err(error) = run_default(op) {
            let message = format!("{error:?}");
            assert!(!message.contains("symplex"), "{shown}: {message}");
        }
    }
    assert_eq!(
        canonical_one(run_default(EngineOp::Check(typed(&format!(
            "{number} = 6"
        ))))),
        "true"
    );
}
