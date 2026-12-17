//! `step` and `chi` plot as the unit step and the indicator of an open interval, with the
//! value one half at an end. Trees are built by hand.

use acas_expr::Name;
use acas_expr::build::{func, int, sym};
use acas_plot::{Angle, compile};

fn step(at: f64) -> f64 {
    compile(
        &func("step", vec![sym("x")]),
        &[Name::new("x")],
        Angle::Radian,
    )
    .expect("step plots")
    .eval(&[at])
}

fn chi(at: f64) -> f64 {
    compile(
        &func("chi", vec![int(1), sym("x"), int(3)]),
        &[Name::new("x")],
        Angle::Radian,
    )
    .expect("chi plots")
    .eval(&[at])
}

#[test]
fn step_is_zero_below_one_above_and_a_half_at_zero() {
    assert_eq!(step(-2.5), 0.0);
    assert_eq!(step(2.5), 1.0);
    assert_eq!(step(0.0), 0.5);
}

#[test]
fn chi_is_one_inside_zero_outside_and_a_half_at_an_end() {
    assert_eq!(chi(0.0), 0.0);
    assert_eq!(chi(2.0), 1.0);
    assert_eq!(chi(4.0), 0.0);
    assert_eq!(chi(1.0), 0.5);
    assert_eq!(chi(3.0), 0.5);
}

#[test]
fn chi_with_variable_ends_plots_over_three_variables() {
    let compiled = compile(
        &func("chi", vec![sym("a"), sym("x"), sym("b")]),
        &[Name::new("a"), Name::new("x"), Name::new("b")],
        Angle::Radian,
    )
    .expect("chi plots");
    assert_eq!(compiled.eval(&[0.0, 1.0, 2.0]), 1.0);
    assert_eq!(compiled.eval(&[0.0, 3.0, 2.0]), 0.0);
}
