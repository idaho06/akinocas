//! The parametric sampler, checked as properties.

use std::f64::consts::{FRAC_PI_2, PI};

use acas_expr::Name;
use acas_expr::parser::{ParseContext, parse};
use acas_plot::{Angle, Compiled, Polyline, View, compile, sample_parametric};

const PX: (u32, u32) = (800, 600);

fn square(r: f64) -> View {
    View {
        x: (-r, r),
        y: (-r, r),
    }
}

fn compiled(text: &str, param: &str) -> Compiled {
    let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    compile(&expr, &[Name::new(param)], Angle::Radian).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn sample(x: &str, y: &str, param: &str, range: (f64, f64), view: View) -> Vec<Polyline> {
    sample_parametric(&compiled(x, param), &compiled(y, param), range, &view, PX)
}

fn points(lines: &[Polyline]) -> impl Iterator<Item = &[f64; 2]> {
    lines.iter().flatten()
}

fn segments(lines: &[Polyline]) -> impl Iterator<Item = (&[f64; 2], &[f64; 2])> {
    lines
        .iter()
        .flat_map(|l| l.windows(2).map(|w| (&w[0], &w[1])))
}

fn in_view(p: &[f64; 2], v: &View) -> bool {
    (v.x.0..=v.x.1).contains(&p[0]) && (v.y.0..=v.y.1).contains(&p[1])
}

#[track_caller]
fn assert_sane(lines: &[Polyline]) {
    assert!(
        lines.iter().all(|l| l.len() >= 2),
        "a polyline of one point"
    );
    for p in points(lines) {
        assert!(p[0].is_finite() && p[1].is_finite(), "{p:?}");
    }
}

#[track_caller]
fn assert_smooth(lines: &[Polyline], v: &View) {
    let sx = f64::from(PX.0) / (v.x.1 - v.x.0);
    let sy = f64::from(PX.1) / (v.y.1 - v.y.0);
    for (a, b) in segments(lines) {
        if in_view(a, v) && in_view(b, v) {
            let len = ((b[0] - a[0]) * sx).hypot((b[1] - a[1]) * sy);
            assert!(len <= 8.0, "{a:?}–{b:?} is {len:.1} px");
        }
    }
}

#[test]
fn the_unit_circle_is_one_smooth_closed_polyline() {
    let v = square(2.0);
    let lines = sample("cos(t)", "sin(t)", "t", (-PI, PI), v);
    assert_sane(&lines);
    assert_eq!(lines.len(), 1);
    for p in points(&lines) {
        assert!((p[0].hypot(p[1]) - 1.0).abs() < 1e-12, "{p:?}");
    }
    let line = &lines[0];
    let (first, last) = (line[0], line[line.len() - 1]);
    assert!(
        (first[0] - last[0]).hypot(first[1] - last[1]) < 1e-9,
        "{first:?} {last:?}"
    );
    assert!(
        (first[0] + 1.0).abs() < 1e-12,
        "starts at t = -pi: {first:?}"
    );
    assert_smooth(&lines, &v);
}

#[test]
fn the_range_is_the_parameter_s_not_the_view_s() {
    // [x, sin x] on −π/2..π/2 draws only that part, even in a wider view.
    let lines = sample("x", "sin(x)", "x", (-FRAC_PI_2, FRAC_PI_2), square(5.0));
    assert_sane(&lines);
    assert_eq!(lines.len(), 1);
    let xs: Vec<f64> = points(&lines).map(|p| p[0]).collect();
    assert_eq!(xs.first(), Some(&-FRAC_PI_2));
    assert_eq!(xs.last(), Some(&FRAC_PI_2));
}

#[test]
fn a_pole_in_y_cuts_the_curve() {
    let lines = sample("t", "1/t", "t", (-3.0, 3.0), square(5.0));
    assert_sane(&lines);
    assert_eq!(lines.len(), 2);
    for (a, b) in segments(&lines) {
        assert!(!(a[0] < 0.0 && 0.0 < b[0]), "{a:?}–{b:?} crosses the pole");
    }
}

#[test]
fn a_pole_in_x_cuts_the_curve_too() {
    let lines = sample("1/t", "t", "t", (-3.0, 3.0), square(5.0));
    assert_sane(&lines);
    assert_eq!(lines.len(), 2);
    for (a, b) in segments(&lines) {
        assert!(!(a[1] < 0.0 && 0.0 < b[1]), "{a:?}–{b:?} crosses the pole");
    }
}

#[test]
fn a_domain_gap_is_left_empty() {
    let lines = sample("sqrt(t)", "t", "t", (-1.0, 1.0), square(2.0));
    assert_sane(&lines);
    assert_eq!(lines.len(), 1);
    assert!(points(&lines).all(|p| p[1] >= 0.0));
    let first = lines[0][0];
    assert!(first[1] <= 0.01, "starts at {first:?}");
}

#[test]
fn a_lissajous_figure_stays_smooth_within_the_budget() {
    let v = square(1.5);
    let lines = sample("sin(3t)", "cos(5t)", "t", (0.0, 2.0 * PI), v);
    assert_sane(&lines);
    assert_eq!(lines.len(), 1);
    assert_smooth(&lines, &v);
    assert!(points(&lines).count() <= 20 * PX.0 as usize);
}

#[test]
fn a_wild_curve_stays_within_the_budget() {
    let lines = sample("t", "sin(1/t)", "t", (-1.0, 1.0), square(1.0));
    assert_sane(&lines);
    assert!(points(&lines).count() <= 20 * PX.0 as usize);
}

#[test]
fn a_jump_in_a_coordinate_cuts_the_curve() {
    let lines = sample(
        "t",
        "piecewise(t, t < 0, t + 2)",
        "t",
        (-3.0, 3.0),
        square(5.0),
    );
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_sane(&lines);
    for (a, b) in segments(&lines) {
        assert!(!(a[0] < 0.0 && 0.0 < b[0]), "{a:?}–{b:?} crosses t = 0");
    }
}
