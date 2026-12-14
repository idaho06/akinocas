//! The complex-part functions `re`, `im`, `conj` and `phase` are refused by the f64 evaluator:
//! a curve is real-valued, so the error names the function. Trees are built by hand.

use acas_expr::Name;
use acas_expr::build::{func, sym};
use acas_plot::{Angle, compile};

#[test]
fn each_complex_part_function_is_refused_by_name() {
    for name in ["re", "im", "conj", "phase"] {
        let expr = func(name, vec![sym("x")]);
        let error = compile(&expr, &[Name::new("x")], Angle::Radian)
            .err()
            .unwrap_or_else(|| panic!("{name} compiled"));
        assert_eq!(error.to_string(), format!("cannot plot {name}"), "{name}");
    }
}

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
