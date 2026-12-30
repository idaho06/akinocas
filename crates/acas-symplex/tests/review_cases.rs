//! Cases at the edges of several passes: large `comb` terms under a sum, calls Approximate must
//! keep, undefined `piecewise` conditions in Solve and in matrices, list values that stay as
//! typed in approximate precision, a sum over a matrix call and the parameter warning.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineOutput, EvalSettings, Precision, SimplifyOptions};
use acas_expr::print_canonical;

fn simplify_op(text: &str) -> EngineOp {
    EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }
}

fn approximate_op(text: &str) -> EngineOp {
    EngineOp::Approximate {
        expr: typed(text),
        digits: 10,
    }
}

/// The canonical texts of the results and the warning of a successful response.
fn answer(op: EngineOp, settings: EvalSettings) -> (Vec<String>, Option<String>) {
    let name = format!("{op:?}");
    match run(op, settings) {
        Ok(EngineOutput {
            results, warning, ..
        }) => (
            results.iter().map(print_canonical).collect(),
            warning.map(String::from),
        ),
        Err(error) => panic!("{name}: {error:?}"),
    }
}

fn results(op: EngineOp) -> Vec<String> {
    answer(op, EvalSettings::default()).0
}

fn as_typed(text: &str) -> String {
    print_canonical(&typed(text))
}

#[test]
fn a_large_comb_under_a_sum_or_product_answers_promptly() {
    for text in [
        "sum(comb(1000000, k), k, 500000, 500000)",
        "sum(comb(10^9, k), k, 500000000, 500000000)",
        "prod(comb(10^9, k), k, 500000000, 500000000)",
    ] {
        let started = std::time::Instant::now();
        let response = run_default(simplify_op(text));
        assert!(response.is_ok(), "{text}: {response:?}");
        assert!(started.elapsed().as_secs() < 10, "{text}");
    }
}

#[test]
fn approximate_keeps_a_perm_that_has_no_value() {
    for text in ["perm(-3, 2)", "perm(5, -1)"] {
        assert_eq!(results(approximate_op(text)), [as_typed(text)], "{text}");
    }
}

#[test]
fn approximate_evaluates_a_sum_of_integer_calls() {
    for (text, expected) in [
        ("sum(gcd(12,k), k, 2, 4)", "9"),
        ("sum(perm(4,k), k, 1, 2)", "16"),
    ] {
        assert_eq!(results(approximate_op(text)), [expected], "{text}");
    }
}

#[test]
fn an_unused_piecewise_branch_gives_no_parameter_warning() {
    for text in [
        "piecewise(rank([[1,1],[1,a]]), 1 = 2, 5)",
        "piecewise(5, 1 = 1, rank([[1,1],[1,a]]))",
    ] {
        let (_, warning) = answer(simplify_op(text), EvalSettings::default());
        assert_eq!(warning, None, "{text}");
    }
    let text = "piecewise(5, 1 = 2, rank([[1,1],[1,a]]))";
    let (_, warning) = answer(simplify_op(text), EvalSettings::default());
    assert!(warning.is_some(), "{text}");
}

#[test]
fn solve_keeps_an_undefined_condition_wherever_it_is() {
    let single = "x = piecewise(1, 0/0 = 0/0, 2)";
    let system = "[x = piecewise(1, 0/0 = 0/0, 2), y = 1]";
    let inequality = "x > piecewise(1, 0/0 = 0/0, 2)";
    for text in [single, system, inequality] {
        let op = EngineOp::Solve {
            expr: typed(text),
            vars: Vec::new(),
        };
        assert_eq!(results(op), [as_typed(text)], "{text}");
    }
    let general = EngineOp::SolveGeneral {
        expr: typed(single),
        var: None,
        interval: None,
    };
    assert_eq!(results(general), [as_typed(single)]);
}

#[test]
fn a_matrix_call_keeps_an_undefined_condition() {
    for text in [
        "rank([[piecewise(0, 0/0 = 0/0, 1)]])",
        "det([[piecewise(1, 0/0 = 0/0, 2), 1], [1, 1]])",
    ] {
        assert_eq!(results(simplify_op(text)), [as_typed(text)], "{text}");
    }
    let check = EngineOp::Check(typed("rank([[piecewise(0, 0/0 = 0/0, 1)]]) = 1"));
    let output = run_default(check).expect("check");
    assert!(output.note.is_some(), "{output:?}");
}

#[test]
fn a_list_value_stays_as_typed_in_approximate_precision() {
    for text in [
        "piecewise([1,2], x > 0, [3,4]) . [1,1]",
        "[element([[1,2],[3,4]], r, 1), 1] . [c, 1]",
    ] {
        for precision in [Precision::Mixed, Precision::Approximate] {
            let settings = EvalSettings {
                precision,
                ..EvalSettings::default()
            };
            let (found, _) = answer(simplify_op(text), settings);
            assert_eq!(found, [as_typed(text)], "{text} {precision:?}");
        }
        assert_eq!(results(approximate_op(text)), [as_typed(text)], "{text}");
    }
}

#[test]
fn a_sum_over_a_matrix_call_takes_each_index_on_its_own() {
    for (text, expected) in [
        ("sum(rank([[k,1],[1,1]]), k, 1, 3)", "5"),
        ("prod(rank([[k,1],[1,1]]), k, 1, 3)", "4"),
    ] {
        assert_eq!(results(simplify_op(text)), [expected], "{text}");
    }
    for (text, expected) in [
        ("sum(rank([[k,1],[1,1]]), k, 1, 0)", "0"),
        ("prod(rank([[k,1],[1,1]]), k, 1, 0)", "1"),
    ] {
        assert_eq!(results(simplify_op(text)), [expected], "{text}");
    }
    let text = "sum(rank([[k,1],[1,1]]), k, 1, n)";
    assert_eq!(results(simplify_op(text)), [as_typed(text)]);
}

#[test]
fn a_binder_around_a_sum_over_a_matrix_call_gives_no_error() {
    let text = "sum(sum(rank([[k,1],[1,1]]), k, 1, j), j, 1, 3)";
    assert_eq!(results(simplify_op(text)), ["9"], "{text}");
    for text in [
        "sum(sum(rank([[k,1],[1,1]]), k, 1, j), j, 1, n)",
        "sum(sum(rank([[k,1],[1,1]]), k, 1, n), j, 1, 3)",
        "int(sum(rank([[k,1],[1,1]]), k, 1, n), x)",
    ] {
        assert_eq!(results(simplify_op(text)), [as_typed(text)], "{text}");
    }
}
