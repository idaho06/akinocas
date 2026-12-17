//! The explicit sampler. Checked as properties of
//! the polylines, never as float snapshots.

use acas_expr::Name;
use acas_expr::parser::{ParseContext, parse};
use acas_plot::{Angle, Compiled, Polyline, View, compile, sample_explicit};

const PX: (u32, u32) = (800, 600);

fn square(r: f64) -> View {
    View {
        x: (-r, r),
        y: (-r, r),
    }
}

fn compiled(text: &str) -> Compiled {
    let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    compile(&expr, &[Name::new("x")], Angle::Radian).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn sample(text: &str, view: View) -> Vec<Polyline> {
    sample_explicit(&compiled(text), &view, PX)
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

/// Every point is finite and exactly on the curve, and x increases along each polyline.
#[track_caller]
fn assert_on_curve(text: &str, lines: &[Polyline]) {
    let f = compiled(text);
    for p in points(lines) {
        assert!(p[0].is_finite() && p[1].is_finite(), "{text}: {p:?}");
        assert_eq!(p[1], f.eval(&[p[0]]), "{text} at x = {}", p[0]);
    }
    for (a, b) in segments(lines) {
        assert!(a[0] < b[0], "{text}: {a:?} then {b:?}");
    }
    assert!(
        lines.iter().all(|l| l.len() >= 2),
        "{text}: a polyline of one point"
    );
}

/// No segment crosses `x = pole`.
#[track_caller]
fn assert_cut_at(text: &str, lines: &[Polyline], pole: f64) {
    for (a, b) in segments(lines) {
        assert!(
            !(a[0] < pole && pole < b[0]),
            "{text}: {a:?}–{b:?} crosses {pole}"
        );
    }
}

/// Where both ends are visible, a segment is at most 8 px long: smooth on screen.
#[track_caller]
fn assert_smooth(text: &str, lines: &[Polyline], v: &View) {
    let sx = f64::from(PX.0) / (v.x.1 - v.x.0);
    let sy = f64::from(PX.1) / (v.y.1 - v.y.0);
    for (a, b) in segments(lines) {
        if in_view(a, v) && in_view(b, v) {
            let len = ((b[0] - a[0]) * sx).hypot((b[1] - a[1]) * sy);
            assert!(len <= 8.0, "{text}: {a:?}–{b:?} is {len:.1} px");
        }
    }
}

#[test]
fn a_parabola_is_one_smooth_polyline_across_the_view() {
    let v = square(5.0);
    let lines = sample("x^2", v);
    assert_on_curve("x^2", &lines);
    assert_eq!(lines.len(), 1);
    let xs: Vec<f64> = points(&lines).map(|p| p[0]).collect();
    assert_eq!(xs.first(), Some(&-5.0));
    assert_eq!(xs.last(), Some(&5.0));
    assert_smooth("x^2", &lines, &v);
}

#[test]
fn a_constant_is_one_horizontal_line() {
    let lines = sample("3", square(5.0));
    assert_on_curve("3", &lines);
    assert_eq!(lines.len(), 1);
    assert!(points(&lines).all(|p| p[1] == 3.0));
}

#[test]
fn a_steep_curve_stays_smooth() {
    let v = square(2.0);
    let lines = sample("sin(10x)", v);
    assert_on_curve("sin(10x)", &lines);
    assert_eq!(lines.len(), 1);
    assert_smooth("sin(10x)", &lines, &v);
}

#[test]
fn a_pole_cuts_the_curve_without_a_vertical_line() {
    let lines = sample("1/x", square(5.0));
    assert_on_curve("1/x", &lines);
    assert_eq!(lines.len(), 2);
    assert_cut_at("1/x", &lines, 0.0);
    // Each branch runs off the screen next to the pole, rather than stopping short.
    assert!(points(&lines).any(|p| p[1] > 5.0));
    assert!(points(&lines).any(|p| p[1] < -5.0));
}

#[test]
fn every_pole_of_tan_cuts_the_curve() {
    let lines = sample("tan(x)", square(5.0));
    assert_on_curve("tan(x)", &lines);
    let half_pi = std::f64::consts::FRAC_PI_2;
    for pole in [-3.0 * half_pi, -half_pi, half_pi, 3.0 * half_pi] {
        assert_cut_at("tan(x)", &lines, pole);
    }
    assert_eq!(lines.len(), 5);
}

#[test]
fn one_over_sin_has_no_vertical_lines() {
    // The poles at multiples of π are skipped.
    let lines = sample("1/sin(x)", square(10.0));
    assert_on_curve("1/sin(x)", &lines);
    let pi = std::f64::consts::PI;
    for pole in [-3.0 * pi, -2.0 * pi, -pi, 0.0, pi, 2.0 * pi, 3.0 * pi] {
        assert_cut_at("1/sin(x)", &lines, pole);
    }
    assert_eq!(lines.len(), 8);
}

#[test]
fn two_poles_in_one_seed_interval_are_both_cut() {
    // The seed intervals are 0.025 wide here, and both poles fall inside [0.3, 0.325].
    // Between them `1/(x - a) + 1/(x - b)` runs through the whole view, so a pole that is
    // not cut shows as a near-vertical segment.
    for (a, b) in [(0.304, 0.319), (0.301, 0.322), (0.3013, 0.3027)] {
        let text = format!("1/(x - {a}) + 1/(x - {b})");
        let lines = sample(&text, square(5.0));
        assert_on_curve(&text, &lines);
        assert_cut_at(&text, &lines, a);
        assert_cut_at(&text, &lines, b);
    }
}

#[test]
fn a_domain_gap_is_left_empty() {
    let lines = sample("sqrt(x)", square(5.0));
    assert_on_curve("sqrt(x)", &lines);
    assert_eq!(lines.len(), 1);
    assert!(points(&lines).all(|p| p[0] >= 0.0));
    // It starts within a pixel of 0.
    let first = lines[0][0][0];
    assert!(first <= 10.0 / f64::from(PX.0), "starts at {first}");
}

#[test]
fn a_gap_in_the_middle_splits_the_curve() {
    let lines = sample("sqrt(x^2 - 1)", square(5.0));
    assert_on_curve("sqrt(x^2 - 1)", &lines);
    assert_eq!(lines.len(), 2);
    assert!(points(&lines).all(|p| p[0].abs() >= 1.0));
}

#[test]
fn a_logarithmic_pole_cuts_the_curve() {
    let lines = sample("ln(abs(x))", square(5.0));
    assert_on_curve("ln(abs(x))", &lines);
    assert_eq!(lines.len(), 2);
    assert_cut_at("ln(abs(x))", &lines, 0.0);
}

#[test]
fn wild_oscillation_stays_within_the_budget() {
    let lines = sample("sin(1/x)", square(1.0));
    assert_on_curve("sin(1/x)", &lines);
    let n = points(&lines).count();
    assert!(n <= 20 * PX.0 as usize, "{n} points");
}

#[test]
fn nothing_defined_gives_nothing() {
    assert!(sample("sqrt(-1 - x^2)", square(5.0)).is_empty());
}

#[test]
fn an_offset_view_samples_its_own_range() {
    let v = View {
        x: (10.0, 12.0),
        y: (100.0, 150.0),
    };
    let lines = sample("x^2", v);
    assert_on_curve("x^2", &lines);
    let xs: Vec<f64> = points(&lines).map(|p| p[0]).collect();
    assert_eq!(xs.first(), Some(&10.0));
    assert_eq!(xs.last(), Some(&12.0));
    assert_smooth("x^2", &lines, &v);
}

// ---- jumps ----

#[test]
fn a_jump_between_two_cases_cuts_the_curve_without_a_vertical_line() {
    let text = "piecewise(x^2, x < 0, x + 1)";
    let lines = sample(text, square(3.0));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_on_curve(text, &lines);
    assert_cut_at(text, &lines, 0.0);
    let left = lines[0].last().expect("a left end");
    let right = lines[1].first().expect("a right start");
    assert!(left[0] < 0.0 && left[0] > -1e-3, "{left:?}");
    assert!(left[1].abs() < 1e-5, "{left:?}");
    assert!(right[0] >= 0.0 && right[0] < 1e-3, "{right:?}");
    assert!((right[1] - 1.0).abs() < 1e-3, "{right:?}");
}

#[test]
fn a_jump_under_a_pixel_stays_joined() {
    let text = "piecewise(x, x < 0, x + 0.001)";
    let lines = sample(text, square(3.0));
    assert_eq!(lines.len(), 1, "{lines:?}");
}

#[test]
fn the_steps_of_floor_have_no_vertical_bars() {
    let view = View {
        x: (-3.0, 3.0),
        y: (-4.0, 4.0),
    };
    let lines = sample("floor(x)", view);
    assert_eq!(lines.len(), 6, "{lines:?}");
    for (a, b) in segments(&lines) {
        assert_eq!(a[1], b[1], "{a:?}–{b:?} is not horizontal");
    }
}

#[test]
fn a_curve_with_jumps_stays_within_the_budget_and_increases() {
    let text = "piecewise(x + 1, x < -2, x + 2, x < 0, x - 1, x < 2, x + 3)";
    let lines = sample(text, square(5.0));
    assert!(lines.len() >= 4, "{lines:?}");
    assert!(lines.iter().all(|line| line.len() >= 2));
    assert_on_curve(text, &lines);
    assert!(points(&lines).count() <= 20 * PX.0 as usize);
}
