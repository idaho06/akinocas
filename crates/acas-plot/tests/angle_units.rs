//! The angle-unit constants `deg` and `rad` in the f64 evaluator: `deg` is π/180 in radian mode
//! and 1 in degree mode, `rad` is 1 in radian mode and 180/π in degree mode, so a trigonometric
//! argument written in either unit gives the same curve in both modes. Trees are built by hand.

use std::f64::consts::PI;

use acas_expr::build::{func, mul, sym};
use acas_expr::{Expr, Name};
use acas_plot::{Angle, compile};

fn value(expr: &Expr, args: &[f64], angle: Angle) -> f64 {
    compile(expr, &[Name::new("x")], angle)
        .unwrap_or_else(|e| panic!("{expr:?}: {e}"))
        .eval(args)
}

fn close(actual: f64, expected: f64) -> bool {
    actual == expected || (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0)
}

/// `sin(x * unit)`.
fn sin_of(unit: &str) -> Expr {
    func("sin", vec![mul(vec![sym("x"), sym(unit)])])
}

#[test]
fn the_constants_have_the_value_of_the_angle_mode() {
    for (unit, radian, degree) in [("deg", PI / 180.0, 1.0), ("rad", 1.0, 180.0 / PI)] {
        let v = value(&sym(unit), &[0.0], Angle::Radian);
        assert!(close(v, radian), "{unit} in radians: {v}");
        let v = value(&sym(unit), &[0.0], Angle::Degree);
        assert!(close(v, degree), "{unit} in degrees: {v}");
    }
}

#[test]
fn sin_of_x_degrees_is_one_curve_in_both_modes() {
    let expr = sin_of("deg");
    for angle in [Angle::Radian, Angle::Degree] {
        for (x, expected) in [(30.0, 0.5), (90.0, 1.0), (180.0, 0.0), (270.0, -1.0)] {
            let v = value(&expr, &[x], angle);
            assert!(
                (v - expected).abs() < 1e-12,
                "sin({x} deg) in {angle:?}: {v}"
            );
        }
    }
}

#[test]
fn sin_of_x_radians_is_one_curve_in_both_modes() {
    let expr = sin_of("rad");
    for angle in [Angle::Radian, Angle::Degree] {
        for (x, expected) in [(PI / 6.0, 0.5), (PI / 2.0, 1.0), (PI, 0.0)] {
            let v = value(&expr, &[x], angle);
            assert!(
                (v - expected).abs() < 1e-12,
                "sin({x} rad) in {angle:?}: {v}"
            );
        }
    }
}
