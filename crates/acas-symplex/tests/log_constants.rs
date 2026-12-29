//! Logarithms of constants: Simplify writes the logarithms of positive constants of a sum as one
//! logarithm per cofactor, so equal values cancel whatever powers, quotients or `abs` they are
//! typed with. Logarithms with nothing to combine, and logarithms of variables, keep their form.
//! The values Solve answers are written the same way.

mod common;
use common::*;

use acas_engine::{EngineOp, LogMode, SimplifyOptions};
use acas_expr::{Name, print_canonical};

/// The integral of a student session, whose value is `ln(3)/20`.
const INTEGRAL: &str = "int((sin(x) + cos(x))/(9 + 16*sin(2x)), x, 0, pi/4)";

fn simplified_with(text: &str, log: LogMode) -> String {
    let output = run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions {
            log,
            ..SimplifyOptions::default()
        },
    })
    .unwrap_or_else(|error| panic!("{text}: {error:?}"));
    print_canonical(&output.results[0])
}

fn simplified(text: &str) -> String {
    simplified_with(text, LogMode::Auto)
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
fn a_definite_integral_gives_one_logarithm() {
    for log in [LogMode::Auto, LogMode::Expand, LogMode::Collect] {
        assert_eq!(
            simplified_with(INTEGRAL, log),
            canonical("ln(3)/20"),
            "{log:?}"
        );
    }
}

#[test]
fn powers_of_one_number_combine() {
    assert_simplified(&[
        ("ln(9)/20 - ln(3)/20", "ln(3)/20"),
        ("ln(9)/2", "ln(3)"),
        ("ln(9)*x/20 - ln(3)*x/10", "0"),
        ("ln(3)*x/20 - ln(9)*x/40", "0"),
        ("sqrt(2)*(ln(9) - ln(3))/4", "sqrt(2)*ln(3)/4"),
    ]);
}

#[test]
fn surd_arguments_combine_exactly() {
    assert_simplified(&[
        ("ln(3 + sqrt(8)) - 2 ln(1 + sqrt(2))", "0"),
        ("ln(2 + 2 sqrt(2)) - ln(1 + sqrt(2))", "ln(2)"),
        ("ln(sqrt(2) + 1) - ln(sqrt(2) - 1)", "ln(2 sqrt(2) + 3)"),
        (
            "ln(abs(20 - 10 sqrt(2))) - ln(20/9 - 10 sqrt(2)/9)",
            "ln(9)",
        ),
    ]);
}

#[test]
fn a_combined_argument_is_reduced_again() {
    assert_simplified(&[("ln(2 + sqrt(2)) - ln(1 + sqrt(2))", "ln(2)/2")]);
}

#[test]
fn a_surd_that_is_a_power_of_another_joins_it() {
    assert_simplified(&[(
        "ln(3 - 2 sqrt(2))/12 + ln(17 - 12 sqrt(2))/24",
        "ln(3 - 2 sqrt(2))/6",
    )]);
}

#[test]
fn logarithms_merge_only_into_a_shorter_form() {
    assert_simplified(&[
        ("ln(2)/2 + ln(3)/2", "ln(6)/2"),
        ("ln(2)/20 + ln(3)/21", "ln(2)/20 + ln(3)/21"),
    ]);
}

#[test]
fn a_large_argument_keeps_its_form() {
    let large = |text: &str| assert_eq!(simplified(text), simplified_with(text, LogMode::Collect));
    large("ln(10^100)");
    assert!(simplified("ln(10^100)").starts_with("ln(1"));
    assert!(simplified("ln(2^2000 + 1)").starts_with("ln("));
}

#[test]
fn a_logarithm_with_nothing_to_combine_keeps_its_form() {
    for input in [
        "ln(9)",
        "ln(8)",
        "ln(12)",
        "ln(1/2)",
        "ln(6)",
        "ln(20 - 10 sqrt(2))",
        "ln(4x) - ln(x)",
    ] {
        assert_eq!(simplified(input), canonical(input), "{input}");
    }
}

#[test]
fn a_negative_argument_keeps_its_complex_value() {
    assert_eq!(simplified("ln(-8)"), "ln(8) + pi*i");
}

#[test]
fn abs_of_a_real_constant_is_resolved() {
    assert_simplified(&[
        ("abs(1 - sqrt(2))", "sqrt(2) - 1"),
        ("abs(sqrt(3 + 2 sqrt(2)) - 1 - sqrt(2))", "0"),
    ]);
}

#[test]
fn expand_splits_into_prime_logarithms() {
    assert_eq!(
        simplified_with("ln(12)", LogMode::Expand),
        canonical("2 ln(2) + ln(3)")
    );
}

#[test]
fn simplifying_twice_gives_the_same_text() {
    for input in [
        INTEGRAL,
        "ln(2 + sqrt(2)) - ln(1 + sqrt(2))",
        "ln(2)/20 + ln(3)/21",
        "abs(1 - sqrt(2)) + 1",
        "2*abs(1 - sqrt(2))",
        "x*(ln(3 + sqrt(8)) - 2 ln(1 + sqrt(2)))",
        "cos(ln(3 + sqrt(8)) - 2 ln(1 + sqrt(2)))",
        "abs(ln(1/2))",
        "ln(2)/2 + ln(3)/3",
        "ln(sqrt(2) + 1) - ln(sqrt(2) - 1) + x",
        "ln(1 + sqrt(2))/7 + ln(5)/20",
        "x*ln(2 sqrt(2)) + ln(pi)/2",
    ] {
        let once = simplified(input);
        assert_eq!(simplified(&once), once, "{input}");
    }
}

fn solved(text: &str, vars: &[&str]) -> Vec<String> {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vars.iter().map(|var| Name::new(*var)).collect(),
    };
    let (results, _, _) = answer(op, Default::default());
    results
}

#[test]
fn a_solution_is_written_with_reduced_logarithms() {
    assert_eq!(solved("e^(2x) = 9", &["x"]), [canonical("x = ln(3)")]);
    assert_eq!(solved("e^(20x) = 3", &["x"]), [canonical("x = ln(3)/20")]);
}

#[test]
fn a_solution_of_a_system_is_written_with_reduced_logarithms() {
    assert_eq!(
        solved("[20x = ln(9), y = 2x - ln(3)]", &["x", "y"]),
        [canonical("[x = ln(3)/10, y = -(ln(81)/5)]")]
    );
}

#[test]
fn an_inequality_bound_is_written_with_reduced_logarithms() {
    assert_eq!(solved("e^(2x) > 9", &["x"]), [canonical("x > ln(3)")]);
}

#[test]
fn a_solution_reads_the_logarithm_of_an_abs() {
    for (input, expected) in [
        ("e^x = abs(1 - sqrt(2))", "x = ln(sqrt(2) - 1)"),
        ("e^x > abs(1 - sqrt(2))", "x > ln(sqrt(2) - 1)"),
        (
            "e^(2x) = (3 - 2 sqrt(2))*abs(1 - sqrt(2))^2",
            "x = ln(3 - 2 sqrt(2))",
        ),
    ] {
        assert_eq!(solved(input, &["x"]), [canonical(expected)], "{input}");
    }
}
