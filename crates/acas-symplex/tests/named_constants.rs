//! The constants `eulergamma` and `catalanconstant`: the results that hold them come back
//! under those names, and they approximate to any number of digits.

mod common;
use common::*;

use acas_engine::{EngineOp, SimplifyOptions};
use acas_expr::{Name, print_canonical};

fn simplified(text: &str) -> String {
    let output = run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
    .unwrap_or_else(|error| panic!("{text}: {error:?}"));
    print_canonical(&output.results[0])
}

#[test]
fn results_with_eulers_constant_answer() {
    for (input, expected) in [
        ("eulergamma", "eulergamma"),
        ("eulergamma - EulerGamma", "0"),
        ("Digamma(1)", "-eulergamma"),
        ("lim(Zeta(x) - 1/(x - 1), x, 1)", "eulergamma"),
        ("int(e^(-x)*ln(x), x, 0, inf)", "-eulergamma"),
    ] {
        assert_eq!(
            simplified(input),
            print_canonical(&typed(expected)),
            "{input}"
        );
    }
}

#[test]
fn a_series_that_passes_through_the_constant_answers() {
    simplified("sum(1/((3k+1)(3k+2)(3k+3)), k, 0, inf)");
}

#[test]
fn it_approximates_to_the_digits_asked() {
    let response = run_default(EngineOp::Approximate {
        expr: typed("eulergamma"),
        digits: 50,
    });
    assert_eq!(
        canonical_one(response),
        "0.57721566490153286060651209008240243104215933593992"
    );
}

#[test]
fn results_with_catalans_constant_answer() {
    let sum = "sum((-1)^k/(2k + 1)^2, k, 0, inf)";
    for (input, expected) in [
        (sum.to_owned(), "catalanconstant"),
        (format!("2x + 3x + {sum}"), "5x + catalanconstant"),
    ] {
        assert_eq!(
            simplified(&input),
            print_canonical(&typed(expected)),
            "{input}"
        );
    }
    let solve = run_default(EngineOp::Solve {
        expr: typed(&format!("x = {sum}")),
        vars: vec![Name::new("x")],
    });
    assert_eq!(canonical_one(solve), "x = catalanconstant");
    let approximate = run_default(EngineOp::Approximate {
        expr: typed("Catalan"),
        digits: 40,
    });
    assert_eq!(
        canonical_one(approximate),
        "0.9159655941772190150546035149323841107741"
    );
}
