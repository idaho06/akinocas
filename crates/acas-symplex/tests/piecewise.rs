//! `piecewise(v1, c1, …)` through the operations: a decided condition picks its value, an
//! undecided one keeps the cases, the values of the cases are approximated, and a condition with
//! an undefined side is never decided by any operation.

mod common;
use common::*;

use acas_engine::{
    CancelToken, EngineOp, EngineRequest, EngineResponse, EvalOrder, EvalSettings, FactorAmount,
    Precision, SimplifyOptions, run_ordered,
};
use acas_expr::print_canonical;
use acas_symplex::SymplexEngine;

fn run_simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

fn approximate(text: &str) -> String {
    canonical_one(run_default(EngineOp::Approximate {
        expr: typed(text),
        digits: 10,
    }))
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in golden_lines(include_str!("fixtures/piecewise.txt")) {
        let got = canonical_one(run_simplify(&input));
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn approximate_of_a_decided_piecewise_is_the_decimal_of_its_value() {
    assert_eq!(approximate("piecewise(1/3, 2 /= 1, 2)"), "0.3333333333");
}

#[test]
fn approximate_keeps_an_undecided_piecewise_and_approximates_its_values() {
    assert_eq!(
        approximate("piecewise(1/3, r /= 1, 1/7)"),
        "piecewise(0.3333333333, r /= 1, 0.1428571429)"
    );
}

#[test]
fn a_piecewise_inside_a_larger_expression_is_evaluated_in_place() {
    assert_eq!(
        canonical_one(run_simplify("2*piecewise(m, 1 = 1, f) + 1")),
        "2*m + 1"
    );
}

#[test]
fn simplify_is_stable_on_its_own_answer() {
    let first = canonical_one(run_simplify("piecewise(m, r = 1, f, r /= 1)"));
    assert_eq!(canonical_one(run_simplify(&first)), first);
}

/// A `piecewise` whose first condition has an undefined side, so neither value is selected.
const UNDEFINED_CASES: &str = "piecewise(1, 0/0 = 0/0, 2)";

/// The canonical text of `text` as typed, the answer of an operation that leaves it alone.
fn as_typed(text: &str) -> String {
    print_canonical(&typed(text))
}

fn run_expand(text: &str) -> EngineResponse {
    run_default(EngineOp::Expand {
        expr: typed(text),
        vars: Vec::new(),
    })
}

#[test]
fn simplify_keeps_an_undefined_condition_in_every_precision() {
    for precision in [Precision::Exact, Precision::Mixed, Precision::Approximate] {
        let response = run(
            EngineOp::Simplify {
                expr: typed(UNDEFINED_CASES),
                options: SimplifyOptions::default(),
            },
            EvalSettings {
                precision,
                ..EvalSettings::default()
            },
        );
        assert_eq!(
            canonical_one(response),
            as_typed(UNDEFINED_CASES),
            "{precision:?}"
        );
    }
}

#[test]
fn approximate_expand_and_factor_keep_an_undefined_condition() {
    let expected = as_typed(UNDEFINED_CASES);
    assert_eq!(approximate(UNDEFINED_CASES), expected);
    assert_eq!(canonical_one(run_expand(UNDEFINED_CASES)), expected);
    let factored = run_default(EngineOp::Factor {
        expr: typed(UNDEFINED_CASES),
        amount: FactorAmount::Rational,
        vars: Vec::new(),
    });
    assert_eq!(canonical_one(factored), expected);
}

#[test]
fn an_undefined_condition_is_kept_inside_another_expression() {
    for text in [
        "piecewise(piecewise(1, 0/0 = 0/0, 2), x > 0, 3)",
        "sqrt(2) + piecewise(1, 0/0 = 0/0, 2)",
    ] {
        assert_eq!(canonical_one(run_expand(text)), as_typed(text), "{text}");
    }
    assert_eq!(
        approximate("sqrt(2) + piecewise(1, 0/0 = 0/0, 2)"),
        as_typed("1.414213562 + piecewise(1, 0/0 = 0/0, 2)")
    );
}

#[test]
fn expand_expands_beside_an_undefined_condition() {
    assert_eq!(
        canonical_one(run_expand("(x + 1)^2 + piecewise(1, 0/0 = 0/0, 2)")),
        "x^2 + 2*x + 1 + piecewise(1, 0/0 = 0/0, 2)"
    );
}

#[test]
fn check_cannot_decide_over_an_undefined_condition() {
    for text in [
        "piecewise(1, 0/0 = 0/0, 2) = 2",
        "piecewise(1, 0/0 = 0/0, 2) = 1",
        "piecewise(1, 0/0 = 0/0, 2) < 5",
    ] {
        let output = run_default(EngineOp::Check(typed(text))).expect(text);
        assert_eq!(output.note.as_deref(), Some("undefined"), "{text}");
        assert_eq!(
            print_canonical(&output.results[0]),
            as_typed(text),
            "{text}"
        );
    }
}

#[test]
fn check_decides_when_an_earlier_condition_selects_the_value() {
    let response = run_default(EngineOp::Check(typed(
        "piecewise(1, 1 = 1, 3, 0/0 = 0/0, 2) = 1",
    )));
    assert_eq!(canonical_one(response), "true");
}

#[test]
fn calculus_over_an_undefined_condition_stays_as_typed() {
    for text in [
        "int(piecewise(x, 0/0 = 0/0, x^2), x, 0, 1)",
        "sum(piecewise(k, 0/0 = 0/0, 2), k, 1, 3)",
        "lim(piecewise(x, 0/0 = 0/0, x^2), x, 2)",
        "diff(piecewise(x, 0/0 = 0/0, x^2), x)",
    ] {
        assert_eq!(canonical_one(run_simplify(text)), as_typed(text), "{text}");
    }
}

#[test]
fn solve_keeps_an_equation_with_an_undefined_condition() {
    let text = "piecewise(x, 0/0 = 0/0, x - 2) = 0";
    let solve = EngineOp::Solve {
        expr: typed(text),
        vars: Vec::new(),
    };
    let solve_general = EngineOp::SolveGeneral {
        expr: typed(text),
        var: None,
        interval: None,
    };
    for op in [solve, solve_general] {
        let output = run_default(op).expect(text);
        let results: Vec<String> = output.results.iter().map(print_canonical).collect();
        assert_eq!(results, [as_typed(text)]);
    }
}

#[test]
fn the_innermost_first_order_keeps_an_undefined_condition_as_typed() {
    for text in [UNDEFINED_CASES, "2*piecewise(1, x > 0, 3, 1 = 0/0, 4)"] {
        for op in [
            EngineOp::Simplify {
                expr: typed(text),
                options: SimplifyOptions::default(),
            },
            EngineOp::Expand {
                expr: typed(text),
                vars: Vec::new(),
            },
        ] {
            let request = EngineRequest {
                order: EvalOrder::InnermostFirst,
                ..request(op, EvalSettings::default())
            };
            let response = run_ordered(&mut SymplexEngine::new(), &request, &CancelToken::new());
            assert_eq!(canonical_one(response), as_typed(text), "{text}");
        }
    }
}

// ---- Conditions joined by `and` and `or` ----

#[test]
fn simplify_decides_and_keeps_and_or_conditions() {
    for (input, expected) in [
        ("piecewise(1, 2 > 1 and 3 > 1, 0)", "1"),
        ("piecewise(1, 2 > 1 and 1 > 3, 0)", "0"),
        ("piecewise(1, 1 > 2 or 3 > 1, 0)", "1"),
        ("piecewise(1, 0 < 1 < 3, 0)", "1"),
        (
            "piecewise(x + x, x > 0 and x < 1, 0)",
            "piecewise(2*x, x > 0 and x < 1, 0)",
        ),
    ] {
        assert_eq!(canonical_one(run_simplify(input)), expected, "{input}");
    }
}

#[test]
fn an_undefined_side_in_an_and_condition_decides_nothing() {
    let input = "piecewise(1, 0/0 = 0/0 and x > 0, 0)";
    let got = run_simplify(input).unwrap_or_else(|e| panic!("{input}: {e:?}"));
    assert_eq!(got.results.len(), 1, "{got:?}");
    assert_eq!(
        print_canonical(&got.results[0]),
        print_canonical(&typed(input))
    );
}

#[test]
fn operations_work_on_each_side_of_an_and_condition() {
    let ops: [fn(&str) -> EngineOp; 4] = [
        |text| EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        |text| EngineOp::Expand {
            expr: typed(text),
            vars: Vec::new(),
        },
        |text| EngineOp::Factor {
            expr: typed(text),
            amount: FactorAmount::Rational,
            vars: Vec::new(),
        },
        |text| EngineOp::Approximate {
            expr: typed(text),
            digits: 10,
        },
    ];
    let (left, right) = ("x + x > 0", "(x + 1)^2 > 0");
    for op in ops {
        let alone = |text: &str| {
            let out = run_default(op(text)).unwrap_or_else(|e| panic!("{text}: {e:?}"));
            print_canonical(&out.results[0])
        };
        assert_eq!(
            alone(&format!("{left} and {right}")),
            format!("{} and {}", alone(left), alone(right))
        );
    }
}
