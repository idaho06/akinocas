//! Point sets: constant pairs compile to dots, sampled as one polyline of exactly those points,
//! in order, whatever the view; every other curve kind is a line.

use acas_expr::parser::{ParseContext, parse};
use acas_plot::{Angle, CurveStyle, PlotError, View, classify, compile_curve};

const VIEW: View = View {
    x: (-10.0, 10.0),
    y: (-10.0, 10.0),
};

fn compiled(text: &str, angle: Angle) -> Result<acas_plot::CompiledCurve, PlotError> {
    let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    compile_curve(
        &classify(&expr).unwrap_or_else(|e| panic!("{text}: {e}")),
        angle,
    )
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * b.abs().max(1.0)
}

#[test]
fn a_point_set_samples_to_one_polyline_of_its_points_in_order() {
    let curve = compiled("[[2, 3], [-1, 1], [0, pi]]", Angle::Radian).expect("compiles");
    assert_eq!(curve.style(), CurveStyle::Dots);
    let lines = curve.sample((-3.0, 3.0), &VIEW, (600, 400));
    assert_eq!(lines.len(), 1);
    let points = &lines[0];
    assert_eq!(points.len(), 3);
    assert_eq!(points[0], [2.0, 3.0]);
    assert_eq!(points[1], [-1.0, 1.0]);
    assert!(close(points[2][1], std::f64::consts::PI));
}

#[test]
fn a_single_point_is_one_dot() {
    let curve = compiled("[2, 3]", Angle::Radian).expect("compiles");
    assert_eq!(curve.style(), CurveStyle::Dots);
    assert_eq!(
        curve.sample((0.0, 1.0), &VIEW, (600, 400)),
        [vec![[2.0, 3.0]]]
    );
}

#[test]
fn points_outside_the_view_are_kept() {
    // The renderers clip; the sampler does not drop data.
    let curve = compiled("[[100, 100], [0, 0]]", Angle::Radian).expect("compiles");
    assert_eq!(curve.sample((0.0, 1.0), &VIEW, (600, 400))[0].len(), 2);
}

#[test]
fn the_angle_unit_applies_to_the_coordinates() {
    let curve = compiled("[[cos(90 deg), sin(90 deg)], [1, 0]]", Angle::Radian).expect("compiles");
    let points = &curve.sample((0.0, 1.0), &VIEW, (600, 400))[0];
    assert!(points[0][0].abs() < 1e-12 && close(points[0][1], 1.0));
    let degree = compiled("[[cos(90), sin(90)], [1, 0]]", Angle::Degree).expect("compiles");
    let points = &degree.sample((0.0, 1.0), &VIEW, (600, 400))[0];
    assert!(points[0][0].abs() < 1e-12 && close(points[0][1], 1.0));
}

#[test]
fn a_pair_that_is_not_finite_is_refused() {
    assert_eq!(
        compiled("[[1, 2], [zoo, 3]]", Angle::Radian)
            .err()
            .map(|e| e.to_string()),
        Some("cannot plot zoo".to_string())
    );
}

#[test]
fn lines_have_the_line_style() {
    for text in ["x^2", "[cos(t), sin(t)]", "x^2 + y^2 = 1"] {
        assert_eq!(
            compiled(text, Angle::Radian).expect("compiles").style(),
            CurveStyle::Line,
            "{text}"
        );
    }
}
