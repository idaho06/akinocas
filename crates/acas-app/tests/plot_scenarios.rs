//! *Exploring Derive* plot scenarios: the book's plotting recipes that v1 can do, key by key in
//! the whole app with the real symplex engine — the mathematical microscope, a curve with poles
//! and no false vertical lines, a round circle with the aspect lock, a parametric curve, trace,
//! and a plot that survives a save.

mod common;
use common::*;

use acas_commands::Mode;
use acas_session::{PanePlace, Session};
use eframe::egui::{Key, Pos2, Rect, Shape};

/// The app with `text` authored and plotted with `P`.
fn plot(text: &str) -> App {
    let mut h = app();
    author(&mut h, text);
    letter(&mut h, 'p');
    h.run_steps(3);
    h
}

fn rect(h: &App) -> Rect {
    h.state().plot_rect().expect("the plot pane is shown")
}

/// The points of every path drawn inside the plot's frame, one Vec per path.
fn curve_points(h: &App) -> Vec<Vec<Pos2>> {
    let frame = rect(h).expand(1.0);
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Path(p) => {
                let inside: Vec<Pos2> = p
                    .points
                    .into_iter()
                    .filter(|q| frame.contains(*q))
                    .collect();
                (inside.len() > 5).then_some(inside)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_mathematical_microscope() {
    // Zoom in at a point of x^2 until the curve looks straight, then read its slope with trace.
    let mut h = plot("x^2");
    letter(&mut h, 'c'); // centre on the cross at (1, 1)
    for _ in 0..6 {
        press(&mut h, Key::F9);
    }
    let v = *h.state().session().plot_view();
    assert!((v.x.1 - v.x.0 - 10.0 / 64.0).abs() < 1e-9, "{v:?}");
    assert!(
        v.x.0 < 1.0 && 1.0 < v.x.1 && v.y.0 < 1.0 && 1.0 < v.y.1,
        "{v:?}"
    );
    assert!(!curve_points(&h).is_empty(), "the curve is drawn");
    // Trace and step: the slope over a few pixels is about 2.
    letter(&mut h, 't');
    let [x0, y0] = h.state().plot_state().cross;
    for _ in 0..5 {
        press(&mut h, Key::ArrowRight);
    }
    let [x1, y1] = h.state().plot_state().cross;
    let slope = (y1 - y0) / (x1 - x0);
    assert!((slope - 2.0).abs() < 0.01, "slope {slope}");
}

#[test]
fn one_over_sin_has_no_false_vertical_lines() {
    let mut h = plot("1/sin(x)");
    press(&mut h, Key::F10); // −10..10: several poles
    let frame = rect(&h);
    let paths = curve_points(&h);
    assert!(paths.len() >= 4, "{} pieces", paths.len());
    for path in &paths {
        for w in path.windows(2) {
            let (a, b) = (w[0], w[1]);
            let vertical = (b.y - a.y).abs() > 0.9 * frame.height() && (b.x - a.x).abs() < 3.0;
            assert!(!vertical, "a vertical line from {a:?} to {b:?}");
        }
    }
}

#[test]
fn a_circle_looks_round_with_the_aspect_lock() {
    // "Change Ticks until the circle looks round" — the aspect lock does that.
    let mut h = plot("x^2 + y^2 = 1");
    letter(&mut h, 'o');
    assert_eq!(h.state().mode(), Mode::Form);
    // Aspect lock is the fifth field: Tab to it, `y` picks Yes, Enter.
    for _ in 0..4 {
        press(&mut h, Key::Tab);
    }
    letter(&mut h, 'y');
    press(&mut h, Key::Enter);
    assert!(h.state().session().plot_view().lock_aspect);
    h.run_steps(3);
    let points: Vec<Pos2> = curve_points(&h).into_iter().flatten().collect();
    assert!(!points.is_empty(), "no circle drawn");
    let bounds = Rect::from_points(&points);
    let ratio = bounds.width() / bounds.height();
    assert!((ratio - 1.0).abs() < 0.05, "{bounds:?}");
}

#[test]
fn a_parametric_unit_circle() {
    // [cos t, sin t] with the default parameter range −π..π.
    let mut h = plot("[cos(t), sin(t)]");
    assert_eq!(h.state().mode(), Mode::Form);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Plot);
    assert!(!curve_points(&h).is_empty());
}

#[test]
fn trace_reads_points_off_the_curve() {
    let mut h = plot("x^3");
    letter(&mut h, 't');
    assert!(
        h.state()
            .status_text()
            .starts_with("Tracing #1  Cross x: 1 y: 1"),
        "{}",
        h.state().status_text()
    );
    press(&mut h, Key::ArrowLeft);
    let [x, y] = h.state().plot_state().cross;
    assert!((y - x * x * x).abs() < 1e-12);
}

#[test]
fn the_plot_survives_a_save() {
    let mut h = plot("x^2");
    press(&mut h, Key::F9);
    let saved = h.state().session().to_json().expect("serializes");
    let loaded = Session::from_json(&saved).expect("loads");
    assert_eq!(loaded.curves(), h.state().session().curves());
    assert_eq!(loaded.plot_view(), h.state().session().plot_view());
    assert_eq!(loaded.pane(), PanePlace::Beside);
    assert_eq!(loaded.last_pane(), PanePlace::Beside);
}

/// The number of dots drawn inside the plot's frame: filled circles of radius 3, which tells
/// them from the larger circles of the legend's swatch.
fn dots(h: &App) -> usize {
    let frame = rect(h).expand(1.0);
    shapes(h)
        .into_iter()
        .filter(|s| matches!(s, Shape::Circle(c) if (c.radius - 3.0).abs() < 1e-3 && frame.contains(c.center)))
        .count()
}

#[test]
fn a_point_set_is_drawn_as_dots_and_not_as_a_line() {
    let h = plot("[[2, 3], [-1, 1], [0, -2]]");
    assert_eq!(h.state().mode(), Mode::Plot);
    assert_eq!(dots(&h), 3);
    assert!(curve_points(&h).is_empty(), "no line joins the points");
}

#[test]
fn the_unit_circle_as_thirteen_dots() {
    // Plot [cos(x deg), sin(x deg)] from 0 to 360, Discrete with 13 points.
    let mut h = plot("[cos(x deg), sin(x deg)]");
    assert_eq!(h.state().mode(), Mode::Form);
    type_text(&mut h, "0");
    press(&mut h, Key::Tab);
    type_text(&mut h, "360");
    press(&mut h, Key::Tab);
    type_text(&mut h, "13");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Plot);
    assert_eq!(dots(&h), 13);
}

#[test]
fn a_family_of_parabolas_is_thirteen_lines() {
    let h = plot("vector(x^2 - b*x + 1, b, -3, 3, 0.5)");
    assert_eq!(h.state().mode(), Mode::Plot);
    assert_eq!(curve_points(&h).len(), 13);
}
