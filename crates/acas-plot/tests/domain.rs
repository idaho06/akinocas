//! A curve restricted to a domain: relations on its variables, outside which nothing is drawn.

use acas_expr::Expr;
use acas_expr::parser::{ParseContext, parse};
use acas_plot::{Angle, Polyline, View, classify, compile_curve, restrict};

const VIEW: View = View {
    x: (-5.0, 5.0),
    y: (-5.0, 5.0),
};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn sampled(text: &str, domain: &[&str]) -> Vec<Polyline> {
    let domain: Vec<Expr> = domain.iter().map(|text| typed(text)).collect();
    let kind = restrict(classify(&typed(text)).expect("a curve"), &domain);
    compile_curve(&kind, Angle::Radian)
        .expect("compiles")
        .sample((0.0, 4.0), &VIEW, (400, 400))
}

/// The smallest and largest value of coordinate `axis` over all the points.
fn extent(lines: &[Polyline], axis: usize) -> (f64, f64) {
    let values = lines.iter().flatten().map(|point| point[axis]);
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    })
}

#[track_caller]
fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} is not near {expected}"
    );
}

#[test]
fn an_explicit_curve_stops_at_the_end_of_its_domain() {
    let lines = sampled("x^3", &["x < 0"]);
    let (lo, hi) = extent(&lines, 0);
    assert_near(lo, -5.0, 1e-9);
    assert_near(hi, 0.0, 1e-6);
    assert!(hi <= 0.0);
    let (lo, hi) = extent(&sampled("sin(x)", &["x > 0", "x <= 3"]), 0);
    assert_near(lo, 0.0, 1e-6);
    assert_near(hi, 3.0, 1e-6);
}

#[test]
fn a_domain_out_of_view_draws_nothing() {
    assert!(sampled("x^2", &["x > 7"]).is_empty());
}

#[test]
fn a_constant_and_a_complex_part_are_cut_too() {
    assert_near(
        extent(&sampled("re((x + i)^2)", &["x < 1"]), 0).1,
        1.0,
        1e-6,
    );
    assert_near(extent(&sampled("abs(x + 2*i)", &["x > 1"]), 0).0, 1.0, 1e-6);
}

#[test]
fn a_parameter_is_cut_inside_its_range() {
    let lines = sampled("[t, 2*t]", &["t > 1", "t < 2"]);
    let (lo, hi) = extent(&lines, 0);
    assert_near(lo, 1.0, 1e-6);
    assert_near(hi, 2.0, 1e-6);
}

#[test]
fn an_implicit_curve_is_cut_on_both_axes() {
    let lines = sampled("x^2 + y^2 = 9", &["x > 0", "y < 0"]);
    assert!(!lines.is_empty());
    let (left, right) = extent(&lines, 0);
    let (bottom, top) = extent(&lines, 1);
    assert!(left >= 0.0 && top <= 0.0, "{left} {top}");
    assert_near(right, 3.0, 0.1);
    assert_near(bottom, -3.0, 0.1);
}

/// The points of `lines` that end a polyline, sorted by `x`.
fn ends(lines: &[Polyline]) -> Vec<[f64; 2]> {
    let mut ends: Vec<[f64; 2]> = lines
        .iter()
        .flat_map(|line| [line[0], line[line.len() - 1]])
        .collect();
    ends.sort_by(|p, q| p[0].total_cmp(&q[0]));
    ends
}

#[test]
fn an_implicit_curve_reaches_the_edge_it_crosses() {
    let ends = ends(&sampled("x^2 + y^2 = 9", &["x > 0", "y > 0"]));
    assert_eq!(ends.len(), 2, "{ends:?}");
    assert_near(ends[0][0], 0.0, 1e-3);
    assert_near(ends[0][1], 3.0, 1e-2);
    assert_near(ends[1][0], 3.0, 1e-2);
    assert_near(ends[1][1], 0.0, 1e-3);
}

/// The largest horizontal gap between neighbouring points of `lines`, in data units.
fn widest_gap(lines: &[Polyline]) -> f64 {
    let mut xs: Vec<f64> = lines.iter().flatten().map(|point| point[0]).collect();
    xs.sort_by(f64::total_cmp);
    xs.windows(2)
        .map(|pair| pair[1] - pair[0])
        .fold(0.0, f64::max)
}

#[test]
fn an_implicit_curve_has_no_hole_where_it_touches_the_edge() {
    for (text, domain) in [
        ("b = a^2", vec!["b > 0"]),
        ("b = a^2", vec!["b > 0", "b <= 2"]),
        ("x^2 + y^2 = 9", vec!["y > -1", "y < 3"]),
    ] {
        let lines = sampled(text, &domain);
        // A cell of the contouring grid is 0.1 wide in this view.
        assert!(widest_gap(&lines) < 0.1, "{text}: {}", widest_gap(&lines));
    }
}

#[test]
fn an_implicit_curve_outside_its_domain_draws_nothing() {
    assert!(sampled("x^2 + y^2 = 9", &["x > 4"]).is_empty());
}

#[test]
fn an_equation_solved_for_y_is_cut_by_the_range_of_y() {
    let lines = sampled("y = x^3", &["y >= 0", "x < 1"]);
    let (left, right) = extent(&lines, 0);
    assert_near(left, 0.0, 1e-6);
    assert_near(right, 1.0, 1e-6);
    assert!(extent(&lines, 1).0 >= 0.0);
}

#[test]
fn no_domain_changes_nothing() {
    assert_eq!(sampled("x^2", &[]), {
        let kind = classify(&typed("x^2")).expect("a curve");
        compile_curve(&kind, Angle::Radian)
            .expect("compiles")
            .sample((0.0, 4.0), &VIEW, (400, 400))
    });
}
