//! Solve cubics and quartics with symbolic coefficients (implementation-plan P9.10; ADR 0032;
//! derive-reference §2i). symplex refuses them; the adapter factors the polynomial and solves
//! each factor of degree 3 or 4 with symplex's parametric Cardano and Ferrari. The roots are
//! long, so they are checked numerically: with numbers substituted, each root is put back into
//! the equation and the residual must approximate to 0.

mod common;
use common::*;

use acas_engine::{Domain, EngineOp, EngineOutput, EvalSettings};
use acas_expr::build::sym;
use acas_expr::{Expr, Head, Name, print_canonical, substitute};

fn real() -> EvalSettings {
    EvalSettings::default()
}

fn complex() -> EvalSettings {
    EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    }
}

/// The roots of `equation` solved for `x`: the right-hand sides of the `x = root` results.
/// Panics with the response when the solve fails.
fn roots(settings: EvalSettings, equation: &str) -> Vec<Expr> {
    let response = run(
        EngineOp::Solve {
            expr: typed(equation),
            vars: vec![Name::new("x")],
        },
        settings,
    );
    let Ok(EngineOutput { results, .. }) = response else {
        panic!("{equation}: {response:?}");
    };
    results
        .iter()
        .map(|result| match result {
            Expr::Node(Head::Eq, sides) if sides.len() == 2 && sides[0] == sym("x") => {
                sides[1].clone()
            }
            other => panic!("{equation}: not `x = root`: {}", print_canonical(other)),
        })
        .collect()
}

/// `expr` approximated to 8 digits, as canonical text.
fn approx(settings: EvalSettings, expr: Expr) -> String {
    match run(EngineOp::Approximate { expr, digits: 8 }, settings) {
        Ok(EngineOutput { results, .. }) => results.iter().map(print_canonical).collect(),
        Err(e) => format!("error: {e}"),
    }
}

/// Checks every root of `equation` (in `x`, parameters `names`) at each row of `values`: the
/// residual `lhs - rhs` with the parameters and the root substituted approximates to 0, and the
/// approximated roots are distinct. Returns the failures, one line each.
fn residual_failures(
    settings: EvalSettings,
    equation: &str,
    names: &[&str],
    values: &[&[&str]],
    expected_count: usize,
) -> Vec<String> {
    let roots = roots(settings.clone(), equation);
    let mut failures = Vec::new();
    if roots.len() != expected_count {
        failures.push(format!(
            "{equation}: {} roots, expected {expected_count}",
            roots.len()
        ));
    }
    let Expr::Node(Head::Eq, sides) = typed(equation) else {
        panic!("{equation}: not an equation");
    };
    let residual = Expr::Node(
        Head::Add,
        vec![
            sides[0].clone(),
            Expr::Node(Head::Neg, vec![sides[1].clone()]),
        ],
    );
    for row in values {
        let params: Vec<(Expr, Expr)> = names
            .iter()
            .zip(row.iter())
            .map(|(name, value)| (sym(name), typed(value)))
            .collect();
        let mut seen = Vec::new();
        for root in &roots {
            let root_at = substitute(root, &params);
            let mut pairs = params.clone();
            pairs.push((sym("x"), root_at.clone()));
            let value = approx(settings.clone(), root_at);
            let res = approx(settings.clone(), substitute(&residual, &pairs));
            if res != "0" {
                failures.push(format!("{equation} at {row:?}: root {value} leaves {res}"));
            }
            seen.push(value);
        }
        let mut distinct = seen.clone();
        distinct.sort();
        distinct.dedup();
        if distinct.len() != seen.len() {
            failures.push(format!("{equation} at {row:?}: repeated roots {seen:?}"));
        }
    }
    failures
}

fn assert_roots(
    settings: EvalSettings,
    equation: &str,
    names: &[&str],
    values: &[&[&str]],
    expected_count: usize,
) {
    let failures = residual_failures(settings, equation, names, values, expected_count);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

const GENERAL_CUBIC: &str = "a*x^3 + b*x^2 + c*x + d = 0";
const ABCD: &[&str] = &["a", "b", "c", "d"];

#[test]
fn the_general_cubic_has_three_roots_in_the_real_domain() {
    // derive-reference §2i check 55: the rows with b^2 - 3ac > 0 and one real root
    // (1, 0, -3, ±3), (-1, 0, 3, 3), (2, 1, -5, 4), (1, -6, 11, -13/2) are the ones Derive's
    // formula gets wrong under our branch conventions.
    assert_roots(
        real(),
        GENERAL_CUBIC,
        ABCD,
        &[
            &["1", "0", "-3", "1"],
            &["1", "0", "-3", "3"],
            &["1", "0", "-3", "-3"],
            &["-1", "0", "3", "3"],
            &["2", "1", "-5", "4"],
            &["1", "0", "1", "1"],
            &["-2", "0", "7", "3"],
            &["1", "-6", "11", "-13/2"],
            &["3", "-1", "4", "-2"],
        ],
        3,
    );
}

#[test]
fn the_general_cubic_has_three_roots_in_the_complex_domain() {
    assert_roots(
        complex(),
        GENERAL_CUBIC,
        ABCD,
        &[&["1 + i", "2", "-i", "3"], &["2", "i", "1", "1 - i"]],
        3,
    );
}

#[test]
fn a_depressed_cubic_with_parameters_has_three_roots() {
    assert_roots(
        real(),
        "x^3 + p*x + q = 0",
        &["p", "q"],
        &[&["-3", "1"], &["-3", "3"], &["1", "1"], &["2", "-5"]],
        3,
    );
}

#[test]
fn a_cubic_with_a_constant_outside_the_number_fields_has_three_roots() {
    // pi is not in Q(sqrt(p)..., i): symplex refused it (ADR 0032, Context).
    assert_roots(real(), "x^3 + x + pi = 0", &[], &[&[]], 3);
    assert_roots(real(), "x^3 - 3*x + ln(2) = 0", &[], &[&[]], 3);
}

#[test]
fn a_quartic_with_parameters_has_four_roots() {
    assert_roots(
        real(),
        "x^4 + p*x + q = 0",
        &["p", "q"],
        &[&["1", "1"], &["2", "-3"], &["-1", "5"]],
        4,
    );
}

#[test]
fn the_general_quartic_has_four_roots() {
    assert_roots(
        real(),
        "a*x^4 + b*x^3 + c*x^2 + d*x + f = 0",
        &["a", "b", "c", "d", "f"],
        &[
            &["1", "0", "0", "1", "1"],
            &["1", "2", "-3", "1", "5"],
            &["-2", "1", "0", "-4", "3"],
        ],
        4,
    );
}

#[test]
fn a_product_is_solved_factor_by_factor() {
    // symplex refused the whole product, losing even x = a (ADR 0032, Context).
    let all = roots(real(), "(x - a)*(x^3 + x + a) = 0");
    assert!(
        all.contains(&sym("a")),
        "x = a is missing: {:?}",
        all.iter().map(print_canonical).collect::<Vec<_>>()
    );
    assert_roots(
        real(),
        "(x - a)*(x^3 + x + a) = 0",
        &["a"],
        &[&["1"], &["-2"], &["1/2"]],
        4,
    );
}

/// The canonical texts of the Solve results for `equation` (panics on an Err response).
fn result_texts(equation: &str) -> Vec<String> {
    let response = run(
        EngineOp::Solve {
            expr: typed(equation),
            vars: vec![Name::new("x")],
        },
        real(),
    );
    let Ok(EngineOutput { results, .. }) = response else {
        panic!("{equation}: {response:?}");
    };
    results.iter().map(print_canonical).collect()
}

/// `text` parsed and printed canonically, so comparison is in normal form on both sides.
fn canonical(text: &str) -> String {
    print_canonical(&typed(text))
}

// --- P9.11d: the echo (ADR 0033 Decision 1; derive-reference §2i checks 58–60) ---
// When every strategy fails, Solve returns the equation rearranged as one entry annotated
// Solve(#n), not an error: a polynomial in the unknown as (terms with the unknown) = −(the
// other terms), descending powers; anything else as left − right = 0.

#[test]
fn a_quintic_with_parameters_is_echoed() {
    // Degree 5 has no general formula (Abel–Ruffini); Derive echoes it (check 58).
    assert_eq!(
        result_texts("x^5 + p*x + q = 0"),
        vec![canonical("x^5 + p*x = -q")]
    );
}

#[test]
fn a_product_with_an_unsolvable_factor_is_echoed_not_partial() {
    // x = a alone would be a partial answer; the echo is the whole rearranged product.
    assert_eq!(
        result_texts("(x - a)*(x^5 + p*x + q) = 0"),
        vec![canonical("x^6 - a*x^5 + p*x^2 + (q - a*p)*x = a*q")]
    );
}

#[test]
fn a_numeric_cubic_keeps_its_closed_form() {
    // symplex solves it already; the fallback must not change it.
    let got: Vec<String> = roots(real(), "x^3 - 6*x^2 + 11*x - 6 = 0")
        .iter()
        .map(print_canonical)
        .collect();
    assert_eq!(got, ["3", "2", "1"]);
}

// --- P9.11b: xᵏ substitution (ADR 0033 Decision 3; derive-reference §2i check 59) ---
// A factor whose exponents with non-zero coefficients have a gcd k > 1 is solved for y = xᵏ;
// each root r of the reduced polynomial gives the k roots r^(1/k)·ωʲ, ω = e^(2πi/k).

#[test]
fn x6_plus_p_x2_plus_q_has_six_roots() {
    // y = x^2: y^3 + p*y + q. The rows avoid repeated or zero roots of the cubic, so the six
    // roots ±sqrt(r) are distinct.
    assert_roots(
        real(),
        "x^6 + p*x^2 + q = 0",
        &["p", "q"],
        &[&["-7", "6"], &["0", "1"], &["1", "-1"]],
        6,
    );
}

// --- P9.11c: complete answers (ADR 0033 Decision 2; derive-reference §2i check 59) ---
// When symplex SUCCEEDS with fewer distinct roots than the sum of the degrees of the
// polynomial's distinct irreducible factors, the answer is distrusted and redone with
// symbolic_poly_roots.

#[test]
fn x6_plus_p_x3_plus_q_has_six_roots() {
    // symplex reports success with only 2 of the 6 roots; Derive gives 6 (check 59).
    assert_roots(
        real(),
        "x^6 + p*x^3 + q = 0",
        &["p", "q"],
        &[&["-3", "2"], &["0", "1"], &["1", "1"]],
        6,
    );
}

#[test]
fn x8_plus_p_x4_plus_q_has_eight_roots() {
    // symplex succeeds with 4 of the 8 roots (a quadratic in x^4).
    assert_roots(
        real(),
        "x^8 + p*x^4 + q = 0",
        &["p", "q"],
        &[&["-5", "4"], &["0", "1"]],
        8,
    );
}

#[test]
fn a_numeric_quintic_keeps_its_rootof_roots() {
    // ADR 0033 Decision 1: Derive echoes x^5-x-1=0 as x^5-x=1; AkinoCAS keeps symplex's
    // RootOf roots instead. The root-count rule must not fire: the coefficients are numeric.
    let roots = roots(real(), "x^5 - x - 1 = 0");
    assert!(!roots.is_empty(), "no roots");
    for root in &roots {
        let text = print_canonical(root);
        assert!(text.contains("RootOf"), "not a RootOf root: {text}");
    }
}

#[test]
fn a_biquadratic_stays_with_symplex() {
    // x^4 + p*x^2 + q is solved by symplex itself (check 59's `x^4+p*x^2+q` is unchanged);
    // the xᵏ path must not alter it.
    assert_roots(
        real(),
        "x^4 + p*x^2 + q = 0",
        &["p", "q"],
        &[&["-5", "4"], &["-2", "-3"]],
        4,
    );
}

#[test]
fn x10_plus_p_x2_plus_q_is_echoed() {
    // In y = x^2 it is a quintic: no general formula (Abel–Ruffini). Derive echoes it as
    // x^10+p*x^2=-q (check 59).
    assert_eq!(
        result_texts("x^10 + p*x^2 + q = 0"),
        vec![canonical("x^10 + p*x^2 = -q")]
    );
}

#[test]
fn a_transcendental_equation_is_echoed_as_left_minus_right() {
    // x = cos(x): not a polynomial in x, so the echo is left − right = 0 (check 58).
    assert_eq!(
        result_texts("x = cos(x)"),
        vec![canonical("cos(x) - x = 0")]
    );
    // A bare expression is solved as e = 0 and echoed the same way.
    assert_eq!(
        result_texts("sin(x)^3 + a*sin(x) + 1 = 0"),
        vec![canonical("sin(x)^3 + a*sin(x) + 1 = 0")]
    );
}

#[test]
fn a_successful_symplex_answer_is_not_echoed() {
    // exp(x) + x = 0: symplex succeeds (a LambertW root); Derive echoes it, we keep the root
    // (ADR 0033: only failures echo).
    let texts = result_texts("exp(x) + x = 0");
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains("Lambert"), "{}", texts[0]);
}
