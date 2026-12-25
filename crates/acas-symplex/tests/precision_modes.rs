//! The session precision mode: Exact leaves results alone, Mixed turns the irrational numbers
//! of a Simplify, Expand, Factor or Solve result into decimals and keeps the exact rationals,
//! Approximate turns every non-integer number into a decimal. Integers stay exact in both. The
//! Approximate command ignores the mode. Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{AngleUnit, EngineOp, EvalSettings, FactorAmount, Precision, SimplifyOptions};
use acas_expr::build::{add, div, eq, int, mul, neg, sym};
use acas_expr::{Expr, parse_canonical};

fn settings(precision: Precision, digits: u32) -> EvalSettings {
    EvalSettings {
        precision,
        precision_digits: digits,
        ..EvalSettings::default()
    }
}

fn simplify_in(precision: Precision, digits: u32, text: &str) -> String {
    canonical_one(run(
        EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        settings(precision, digits),
    ))
}

fn simplify_with(precision: Precision, text: &str) -> String {
    simplify_in(precision, 6, text)
}

/// The Approximate command on `text`, in the Exact mode.
fn approximate(text: &str, digits: u32) -> String {
    canonical_one(run_default(EngineOp::Approximate {
        expr: typed(text),
        digits,
    }))
}

// ---- Exact ----

#[test]
fn exact_leaves_results_alone() {
    assert_eq!(simplify_with(Precision::Exact, "sqrt(2)"), "sqrt(2)");
    assert_eq!(simplify_with(Precision::Exact, "1/3"), "1/3");
    assert_eq!(simplify_with(Precision::Exact, "x/2"), "x/2");
}

// ---- Approximate ----

#[test]
fn approximate_turns_every_number_that_is_not_an_integer_into_a_decimal() {
    for (input, expected) in [
        ("sqrt(2)", "1.41421"),
        ("1/3", "0.333333"),
        ("sin(1)", "0.841471"),
        ("pi", "3.14159"),
        ("-1/4", "-0.25"),
    ] {
        assert_eq!(
            simplify_with(Precision::Approximate, input),
            expected,
            "{input}"
        );
    }
}

#[test]
fn approximate_keeps_integers_exact() {
    assert_eq!(
        simplify_with(Precision::Approximate, "2^100"),
        "1267650600228229401496703205376"
    );
    assert_eq!(simplify_with(Precision::Approximate, "x + 3"), "x + 3");
    assert_eq!(simplify_with(Precision::Approximate, "3*x"), "3*x");
}

#[test]
fn approximate_with_symbols_is_the_approximation_of_the_exact_result() {
    for input in [
        "x/2",
        "x^2/3 + sqrt(2)*x",
        "sin(1)*x + 1/7",
        "x^(1/2)",
        "2*sqrt(3)*y",
    ] {
        let exact = simplify_with(Precision::Exact, input);
        assert_eq!(
            simplify_with(Precision::Approximate, input),
            approximate(&exact, 6),
            "{input}"
        );
    }
}

#[test]
fn approximate_uses_the_digits_of_the_settings() {
    assert_eq!(
        simplify_in(Precision::Approximate, 12, "sqrt(2)"),
        "1.41421356237"
    );
    assert_eq!(simplify_in(Precision::Approximate, 3, "sqrt(2)"), "1.41");
}

#[test]
fn approximate_works_on_each_side_of_a_relation() {
    assert_eq!(
        simplify_with(Precision::Approximate, "x = 1/3"),
        "x = 0.333333"
    );
}

#[test]
fn approximate_simplify_of_iterates_compares_the_terms_at_the_precision() {
    let got = simplify_in(Precision::Approximate, 10, "iterates(5-6/x, x, 1.8)");
    assert!(
        got.starts_with("[1.8, 1.666666667, 1.4, 0.7142857143, -3.4, 6.764705882"),
        "{got}"
    );
    assert!(got.ends_with(", 3, 3]"), "{got}");
}

// ---- Mixed ----

#[test]
fn mixed_keeps_a_rational_and_approximates_the_rest() {
    assert_eq!(simplify_with(Precision::Mixed, "1/3"), "1/3");
    assert_eq!(simplify_with(Precision::Mixed, "x/2"), "x/2");
    assert_eq!(simplify_with(Precision::Mixed, "sqrt(2)"), "1.41421");
    assert_eq!(simplify_with(Precision::Mixed, "sin(1)"), "0.841471");
    assert_eq!(
        simplify_with(Precision::Mixed, "2^100"),
        simplify_with(Precision::Exact, "2^100")
    );
}

#[test]
fn mixed_keeps_a_rational_coefficient_and_approximates_an_irrational_product() {
    // The exact Simplify result is `x*(x + 3*sqrt(2))/3`: the factor `3*sqrt(2)` is one
    // irrational number and becomes one decimal, the division by 3 stays exact.
    let got = simplify_with(Precision::Mixed, "x^2/3 + sqrt(2)*x");
    assert!(got.contains("4.24264"), "{got}");
    assert!(
        got.contains("/3"),
        "a rational coefficient stays exact: {got}"
    );
    assert!(!got.contains("sqrt"), "{got}");
    assert!(!got.contains("0.33"), "{got}");
    assert!(
        !got.contains("3*1.41421"),
        "no half-evaluated product: {got}"
    );
}

#[test]
fn mixed_with_digits() {
    assert_eq!(
        simplify_in(Precision::Mixed, 12, "sqrt(2)"),
        "1.41421356237"
    );
}

// ---- the other operations ----

#[test]
fn expand_follows_the_mode() {
    let expand = |precision, text: &str| {
        canonical_one(run(
            EngineOp::Expand {
                expr: typed(text),
                vars: vec![],
            },
            settings(precision, 6),
        ))
    };
    assert!(expand(Precision::Approximate, "(x + 1/3)^2").contains("0.111111"));
    let mixed = expand(Precision::Mixed, "(x + 1/3)^2");
    assert!(mixed.contains("1/9"), "{mixed}");
    assert!(expand(Precision::Exact, "(x + 1/3)^2").contains("1/9"));
}

#[test]
fn factor_with_complex_roots_follows_the_mode() {
    let factor = |precision| {
        canonical_one(run(
            EngineOp::Factor {
                expr: typed("x^2 - 5x + 7"),
                amount: FactorAmount::Complex,
                vars: vec![],
            },
            settings(precision, 6),
        ))
    };
    let approximate = factor(Precision::Approximate);
    assert_eq!(
        approximate, "(x - 2.5 + 0.866025*i)*(x - 2.5 - 0.866025*i)",
        "a negative imaginary part is a subtraction"
    );
    let exact = factor(Precision::Exact);
    assert!(exact.contains("sqrt(3)"), "{exact}");
}

#[test]
fn solve_follows_the_mode() {
    // Two roots come back, so the results are read one by one.
    let roots = |precision| match run(
        EngineOp::Solve {
            expr: typed("x^2 - 5x + 7 = 0"),
            vars: vec![],
        },
        settings(precision, 6),
    ) {
        Ok(output) => output
            .results
            .iter()
            .map(acas_expr::print_canonical)
            .collect::<Vec<_>>()
            .join("\n"),
        Err(error) => panic!("{error:?}"),
    };
    let mixed = roots(Precision::Mixed);
    assert_eq!(
        mixed, "x = 5/2 + 0.866025*i\nx = 5/2 - 0.866025*i",
        "the rational part stays exact, the imaginary part is a decimal"
    );
    let approximate = roots(Precision::Approximate);
    assert!(approximate.contains("2.5"), "{approximate}");
    assert!(approximate.contains("0.866025"), "{approximate}");
    let exact = roots(Precision::Exact);
    assert!(exact.contains("sqrt(3)"), "{exact}");
}

// ---- the Approximate command ----

#[test]
fn the_approximate_command_ignores_the_mode() {
    for precision in [Precision::Exact, Precision::Mixed, Precision::Approximate] {
        let got = canonical_one(run(
            EngineOp::Approximate {
                expr: typed("1/3"),
                digits: 4,
            },
            settings(precision, 20),
        ));
        assert_eq!(got, "0.3333", "{precision:?}");
    }
}

#[test]
fn a_negative_imaginary_decimal_prints_as_a_subtraction() {
    // The Approximate command, whose result the precision pass shares.
    for (input, expected) in [
        ("x - sqrt(3)*i/2", "x - 0.866025*i"),
        ("x - 5/2 - sqrt(3)*i/2", "x - 2.5 - 0.866025*i"),
        ("x - 5/2 + sqrt(3)*i/2", "x - 2.5 + 0.866025*i"),
        ("2 - sqrt(3)*i", "2 - 1.73205*i"),
    ] {
        assert_eq!(approximate(input, 6), expected, "{input}");
    }
}

#[test]
fn a_mixed_complex_root_keeps_its_rational_part_and_its_shape() {
    // The roots are compared as trees: the real part is an exact rational of either sign or
    // zero, a negative one is the negation of its magnitude, and the imaginary term is added
    // or subtracted whole.
    let term = |digits: &str| mul(vec![parse_canonical(digits).unwrap(), sym("i")]);
    let conjugates = |re: Expr, im: Expr| {
        [
            eq(sym("x"), add(vec![re.clone(), im.clone()])),
            eq(sym("x"), add(vec![re, neg(im)])),
        ]
    };
    for (equation, expected) in [
        (
            "x^2 - 5x + 7 = 0",
            conjugates(div(int(5), int(2)), term("0.866025")),
        ),
        (
            "x^2 + 5x + 7 = 0",
            conjugates(neg(div(int(5), int(2))), term("0.866025")),
        ),
        ("x^2 - 6x + 11 = 0", conjugates(int(3), term("1.41421"))),
        (
            "x^2 - 6x + 10 = 0",
            conjugates(int(3), mul(vec![int(1), sym("i")])),
        ),
        (
            "x^2 + 3 = 0",
            [
                eq(sym("x"), term("1.73205")),
                eq(sym("x"), neg(term("1.73205"))),
            ],
        ),
    ] {
        let output = run(
            EngineOp::Solve {
                expr: typed(equation),
                vars: vec![],
            },
            settings(Precision::Mixed, 6),
        )
        .expect("the equation solves");
        assert_eq!(output.results, expected, "{equation}");
    }
}

#[test]
fn eigenvectors_are_given_in_decimals() {
    let text = "eigenvectors([[0, 2], [1, 0]])";
    for got in [
        approximate(text, 6),
        simplify_with(Precision::Approximate, text),
        simplify_with(Precision::Mixed, "eigenvectors([[0, 2.0], [1, 0]])"),
    ] {
        assert!(got.contains("1.41421"), "{got}");
        assert!(!got.contains("sqrt"), "{got}");
    }
}

/// Calls whose argument is no integer, with the text each has once its numbers are decimals.
const CALLS_OF_NON_INTEGERS: [(&str, &str); 6] = [
    ("gcd(sin(10), 4)", "gcd(-0.5440211109, 4)"),
    ("2*gcd(sin(10), 4)", "2*gcd(-0.5440211109, 4)"),
    ("lcm(sqrt(2), 3)", "lcm(1.414213562, 3)"),
    ("mod(pi, 2)", "1.141592654"),
    ("comb(sqrt(2), 2)", "0.2928932188"),
    ("perm(sqrt(2), 2)", "0.5857864376"),
];

#[test]
fn a_call_of_non_integers_is_valued_or_kept_in_every_precision() {
    for (input, expected) in CALLS_OF_NON_INTEGERS {
        for precision in [Precision::Mixed, Precision::Approximate] {
            let response = run(
                EngineOp::Simplify {
                    expr: typed(input),
                    options: SimplifyOptions::default(),
                },
                settings(precision, 10),
            );
            assert_eq!(canonical_one(response), expected, "{input} {precision:?}");
        }
        let response = run(
            EngineOp::Approximate {
                expr: typed(input),
                digits: 10,
            },
            EvalSettings::default(),
        );
        assert_eq!(canonical_one(response), expected, "{input} approximate");
    }
}

#[test]
fn the_argument_of_a_kept_call_is_in_degrees_in_degree_mode() {
    let response = run(
        EngineOp::Simplify {
            expr: typed("gcd(sin(10), 4)"),
            options: SimplifyOptions::default(),
        },
        EvalSettings {
            angle_unit: AngleUnit::Degree,
            ..settings(Precision::Mixed, 10)
        },
    );
    assert_eq!(canonical_one(response), "gcd(0.1736481777, 4)");
}

#[test]
fn a_comb_or_perm_too_large_to_compute_is_kept_and_answers_promptly() {
    for text in [
        "comb(10^9, 5*10^8)",
        "comb(1/2, 10^9)",
        "comb(10^9*sin(pi/2), 5*10^8)",
        "perm(10^9, 5*10^8)",
        "perm(1/2, 10^9)",
    ] {
        let started = std::time::Instant::now();
        let response = run(
            EngineOp::Approximate {
                expr: typed(text),
                digits: 10,
            },
            EvalSettings::default(),
        );
        assert!(response.is_ok(), "{text}: {response:?}");
        assert!(started.elapsed().as_secs() < 10, "{text}");
    }
}
