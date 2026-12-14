//! Discrete parametric curves: `n` uniform parameters across the range, drawn as dots, in
//! increasing parameter order, whatever the view.

use acas_expr::parser::{ParseContext, parse};
use acas_plot::{Angle, CompiledCurve, CurveStyle, View, classify, compile_curve};
use std::f64::consts::PI;

const VIEW: View = View {
    x: (-10.0, 10.0),
    y: (-10.0, 10.0),
};

fn compiled(text: &str) -> CompiledCurve {
    let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    compile_curve(&classify(&expr).expect("classifies"), Angle::Radian).expect("compiles")
}

fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-12 && (a[1] - b[1]).abs() < 1e-12
}

#[test]
fn thirteen_points_of_the_unit_circle_step_by_a_twelfth_of_the_range() {
    let curve = compiled("[cos(t), sin(t)]").discrete(13);
    assert_eq!(curve.style(), CurveStyle::Dots);
    let lines = curve.sample((0.0, 2.0 * PI), &VIEW, (600, 400));
    assert_eq!(lines.len(), 1);
    let points = &lines[0];
    assert_eq!(points.len(), 13);
    assert!(close(points[0], [1.0, 0.0]));
    assert!(close(points[3], [0.0, 1.0]));
    assert!(close(points[6], [-1.0, 0.0]));
    assert!(close(points[12], [1.0, 0.0]));
}

#[test]
fn two_points_are_the_ends_of_the_range() {
    let lines = compiled("[t, t^2]")
        .discrete(2)
        .sample((1.0, 3.0), &VIEW, (600, 400));
    assert_eq!(lines, [vec![[1.0, 1.0], [3.0, 9.0]]]);
}

#[test]
fn a_point_where_a_coordinate_is_not_finite_is_skipped() {
    let lines = compiled("[1/t, t]")
        .discrete(5)
        .sample((-1.0, 1.0), &VIEW, (600, 400));
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].len(), 4, "t = 0 has no point: {:?}", lines[0]);
}

#[test]
fn points_outside_the_view_are_kept() {
    let lines = compiled("[100 t, t]")
        .discrete(3)
        .sample((0.0, 1.0), &VIEW, (600, 400));
    assert_eq!(lines[0].len(), 3);
}

#[test]
fn only_a_parametric_curve_can_be_discrete() {
    for text in ["x^2", "x^2 + y^2 = 1", "[[1, 2], [3, 4]]"] {
        let curve = compiled(text);
        let style = curve.style();
        assert_eq!(curve.discrete(7).style(), style, "{text}");
    }
}

#[test]
fn a_continuous_parametric_curve_stays_a_line() {
    assert_eq!(compiled("[cos(t), sin(t)]").style(), CurveStyle::Line);
}
