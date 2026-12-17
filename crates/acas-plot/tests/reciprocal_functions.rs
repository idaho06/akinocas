//! The reciprocal hyperbolic and inverse reciprocal functions plot: a real curve and a curve
//! through the complex evaluator give the value of the plain function of the reciprocal. Trees
//! are built by hand.

use std::f64::consts::PI;

use acas_expr::Name;
use acas_expr::build::{func, sym};
use acas_plot::{Angle, compile};

fn real(name: &str, at: f64) -> f64 {
    compile(
        &func(name, vec![sym("x")]),
        &[Name::new("x")],
        Angle::Radian,
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"))
    .eval(&[at])
}

fn real_part(name: &str, at: f64) -> f64 {
    let expr = func("re", vec![func(name, vec![sym("x")])]);
    compile(&expr, &[Name::new("x")], Angle::Radian)
        .unwrap_or_else(|e| panic!("re({name}): {e}"))
        .eval(&[at])
}

#[track_caller]
fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0),
        "{actual} ≠ {expected}"
    );
}

#[test]
fn the_real_evaluator_has_the_seven_functions() {
    assert_close(real("sech", 1.0), 1.0 / 1f64.cosh());
    assert_close(real("csch", 2.0), 1.0 / 2f64.sinh());
    assert_close(real("asec", 2.0), PI / 3.0);
    assert_close(real("acsc", 2.0), PI / 6.0);
    assert_close(real("acoth", 2.0), 0.5 * 3f64.ln());
    assert_close(real("asech", 0.5), 2f64.acosh());
    assert_close(real("acsch", 1.0), 1f64.asinh());
}

#[test]
fn outside_the_domain_the_value_is_not_a_number() {
    assert!(real("asec", 0.5).is_nan());
    assert!(real("acsc", 0.5).is_nan());
    assert!(real("asech", 2.0).is_nan());
    assert!(real("csch", 0.0).is_infinite() || real("csch", 0.0).is_nan());
}

#[test]
fn the_complex_evaluator_has_the_seven_functions() {
    assert_close(real_part("sech", 1.0), 1.0 / 1f64.cosh());
    assert_close(real_part("csch", 2.0), 1.0 / 2f64.sinh());
    assert_close(real_part("asec", 2.0), PI / 3.0);
    assert_close(real_part("acsc", 2.0), PI / 6.0);
    assert_close(real_part("acoth", 2.0), 0.5 * 3f64.ln());
    assert_close(real_part("asech", 0.5), 2f64.acosh());
    assert_close(real_part("acsch", 1.0), 1f64.asinh());
}
