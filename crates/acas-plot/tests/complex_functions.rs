//! Curves that are real once the complex parts are simplified plot like real curves. Trees are
//! built by hand.

use acas_expr::Name;
use acas_expr::build::{func, sym};
use acas_plot::{Angle, compile};

#[test]
fn a_curve_that_is_real_once_the_parts_are_simplified_still_plots() {
    // `cos(x*pi/2)` is what `re(i^x)` simplifies to.
    let expr = func(
        "cos",
        vec![acas_expr::build::mul(vec![sym("x"), sym("pi")])],
    );
    let compiled = compile(&expr, &[Name::new("x")], Angle::Radian).expect("a real curve");
    assert!((compiled.eval(&[0.0]) - 1.0).abs() < 1e-12);
}
