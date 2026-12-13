//! The plot pane: `P` shows the pane Beside with the curve, the Plot-mode keys reach the key
//! machine (`F10` zooms instead of opening the menu bar), the mouse goes through our actions,
//! `F6` hides and shows the pane and the location command moves it Under and back, and a repaint
//! that changes nothing samples nothing.

mod common;
use common::*;

use acas_commands::Mode;
use eframe::egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Rect, Shape,
    TouchPhase, Vec2,
};

/// The app with `texts` authored, the last one plotted with `P`.
fn plotted(texts: &[&str]) -> App {
    let mut h = app();
    for text in texts {
        author(&mut h, text);
    }
    letter(&mut h, 'p');
    h.run_steps(3);
    h
}

fn rect(h: &App) -> Rect {
    h.state().plot_rect().expect("the plot pane is shown")
}

fn view(h: &App) -> ([f64; 2], [f64; 2]) {
    let v = h.state().session().plot_view();
    ([v.x.0, v.x.1], [v.y.0, v.y.1])
}

/// The paths of the last frame with more than `n` points inside the plot's frame.
fn curve_paths(h: &App, n: usize) -> usize {
    let frame = rect(h).expand(1.0);
    shapes(h)
        .iter()
        .filter(|s| match s {
            Shape::Path(p) => p.points.iter().filter(|q| frame.contains(**q)).count() > n,
            Shape::LineSegment { .. } => false,
            _ => false,
        })
        .count()
}

fn click(h: &mut App, at: Pos2) {
    h.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
}

/// Runs a command through the palette (Ctrl+P, its name, Enter).
fn palette(h: &mut App, query: &str) {
    press_mods(h, Key::P, Modifiers::CTRL);
    type_text(h, query);
    press(h, Key::Enter);
}

#[test]
fn no_pane_until_something_is_plotted() {
    let mut h = app();
    author(&mut h, "x^2");
    assert_eq!(h.state().plot_rect(), None);
}

#[test]
fn p_shows_the_pane_beside_with_the_curve() {
    let h = plotted(&["x^2"]);
    assert_eq!(h.state().mode(), Mode::Plot);
    let r = rect(&h);
    // Beside: the right part of the 900 × 600 window, most of its height.
    assert!(r.left() > 300.0, "{r:?}");
    assert!(r.height() > 300.0, "{r:?}");
    assert!(curve_paths(&h, 20) >= 1, "no curve drawn in {r:?}");
}

#[test]
fn the_pane_reports_its_size() {
    // The cross moves one pixel of the pane.
    let h = plotted(&["x^2"]);
    let r = rect(&h);
    let (w, hgt) = h.state().plot_state().pane;
    assert!(
        (f64::from(w) - f64::from(r.width())).abs() <= 1.0,
        "{w} vs {r:?}"
    );
    assert!(
        (f64::from(hgt) - f64::from(r.height())).abs() <= 1.0,
        "{hgt} vs {r:?}"
    );
}

#[test]
fn implicit_and_parametric_curves_are_drawn_too() {
    let h = plotted(&["x^2 + y^2 = 1"]);
    assert!(curve_paths(&h, 20) >= 1, "no circle");
    let mut h = plotted(&["[cos(t), sin(t)]"]);
    assert_eq!(h.state().mode(), Mode::Form, "the range form");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Plot);
    assert!(curve_paths(&h, 20) >= 1, "no parametric curve");
}

#[test]
fn f9_and_f10_zoom_in_plot_mode_instead_of_the_menu() {
    // F10 opens the menu bar in Home but zooms out in Plot mode.
    let mut h = plotted(&["x^2"]);
    press(&mut h, Key::F10);
    assert_eq!(h.state().mode(), Mode::Plot);
    assert_eq!(view(&h), ([-10.0, 10.0], [-10.0, 10.0]));
    press(&mut h, Key::F9);
    press(&mut h, Key::F9);
    assert_eq!(view(&h), ([-2.5, 2.5], [-2.5, 2.5]));
}

#[test]
fn plus_and_minus_zoom_too() {
    let mut h = plotted(&["x^2"]);
    press_with(&mut h, Key::Plus, Some("+"));
    assert_eq!(view(&h), ([-2.5, 2.5], [-2.5, 2.5]));
    press_with(&mut h, Key::Minus, Some("-"));
    assert_eq!(view(&h), ([-5.0, 5.0], [-5.0, 5.0]));
}

/// One wheel notch with the pointer resting at `at`, no button pressed.
fn wheel(h: &mut App, at: Pos2, y: f32) {
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: Vec2::new(0.0, y),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
}

fn span(h: &App) -> (f64, f64) {
    let ([x0, x1], [y0, y1]) = view(h);
    (x1 - x0, y1 - y0)
}

#[test]
fn the_wheel_over_the_pane_zooms_in_and_out_at_the_pointer() {
    let mut h = plotted(&["x^2"]);
    let at = rect(&h).center();
    let (w0, t0) = span(&h);
    wheel(&mut h, at, 1.0);
    let (w, t) = span(&h);
    assert!(
        (w - w0 / 2.0).abs() < 1e-6 && (t - t0 / 2.0).abs() < 1e-6,
        "{:?}",
        view(&h)
    );
    wheel(&mut h, at, -1.0);
    let (w, t) = span(&h);
    assert!(
        (w - w0).abs() < 1e-6 && (t - t0).abs() < 1e-6,
        "{:?}",
        view(&h)
    );
}

#[test]
fn the_arrows_move_the_cross_and_the_status_line_shows_it() {
    let mut h = plotted(&["x^2"]);
    assert_eq!(h.state().status_text(), "Cross x: 1 y: 1");
    press(&mut h, Key::ArrowRight);
    assert!(h.state().plot_state().cross[0] > 1.0);
    assert!(h.state().status_text().starts_with("Cross x: 1.0"));
}

#[test]
fn esc_goes_home_and_the_pane_stays() {
    let mut h = plotted(&["x^2"]);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
    assert!(h.state().plot_rect().is_some());
    // Back in Home, F10 opens the menu bar again.
    press(&mut h, Key::F10);
    assert_eq!(h.state().mode(), Mode::Menu);
}

#[test]
fn a_click_in_the_pane_places_the_cross_and_enters_plot_mode() {
    let mut h = plotted(&["x^2"]);
    press(&mut h, Key::Escape);
    let r = rect(&h);
    click(&mut h, r.center());
    assert_eq!(h.state().mode(), Mode::Plot);
    let [x, y] = h.state().plot_state().cross;
    assert!(x.abs() < 0.1 && y.abs() < 0.1, "{x} {y}");
}

#[test]
fn the_location_command_moves_the_pane_under_and_back() {
    // View ▸ Plot pane location switches Beside ↔ Under and never hides.
    let mut h = plotted(&["x^2"]);
    press(&mut h, Key::Escape);
    palette(&mut h, "plot pane location");
    let r = rect(&h);
    // Under: the lower part of the window, most of its width.
    assert!(r.top() > 200.0, "{r:?}");
    assert!(r.width() > 500.0, "{r:?}");
    palette(&mut h, "plot pane location");
    let r = rect(&h);
    // Beside again: the right part of the window.
    assert!(r.left() > 300.0, "{r:?}");
}

#[test]
fn f6_hides_the_pane_and_shows_it_where_it_was() {
    let mut h = plotted(&["x^2"]);
    press(&mut h, Key::Escape);
    palette(&mut h, "plot pane location"); // Beside -> Under
    assert!(h.state().plot_rect().is_some());
    press(&mut h, Key::F6);
    h.run_steps(2);
    assert_eq!(h.state().plot_rect(), None, "F6 hides the pane");
    assert_eq!(h.state().mode(), Mode::Home);
    press(&mut h, Key::F6);
    h.run_steps(2);
    let r = rect(&h);
    assert!(r.top() > 200.0, "shown again at Under: {r:?}");
}

#[test]
fn f6_in_plot_mode_hides_the_pane_and_goes_home() {
    let mut h = plotted(&["x^2"]);
    assert_eq!(h.state().mode(), Mode::Plot);
    press(&mut h, Key::F6);
    h.run_steps(2);
    assert_eq!(h.state().plot_rect(), None);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn a_repaint_samples_nothing_and_a_zoom_samples_again() {
    let mut h = plotted(&["x^2", "x^3"]);
    letter(&mut h, 'p');
    h.run_steps(3);
    let before = h.state().samples();
    assert!(before > 0, "the curves were sampled");
    h.run_steps(5);
    assert_eq!(h.state().samples(), before);
    press(&mut h, Key::ArrowRight);
    assert_eq!(
        h.state().samples(),
        before,
        "moving the cross samples nothing"
    );
    press(&mut h, Key::F9);
    assert!(h.state().samples() > before);
}

#[test]
fn with_the_aspect_lock_the_curve_fills_the_widened_axis() {
    // egui_plot widens one axis to keep the aspect: Under, the pane is wide, so x
    // is widened beyond the view's −5..5. The curve must be sampled across what is drawn, not
    // stop at ±5.
    let mut h = plotted(&["x/10"]);
    press(&mut h, Key::Escape);
    palette(&mut h, "plot pane location");
    letter(&mut h, 'o');
    for _ in 0..4 {
        press(&mut h, Key::Tab);
    }
    letter(&mut h, 'y');
    press(&mut h, Key::Enter);
    h.run_steps(4);
    let r = rect(&h);
    let xs: Vec<f32> = shapes(&h)
        .iter()
        .filter_map(|s| match s {
            Shape::Path(p) if p.points.len() > 20 => Some(p.points.clone()),
            _ => None,
        })
        .flatten()
        .filter(|q| r.expand(1.0).contains(*q))
        .map(|q| q.x)
        .collect();
    let (lo, hi) = xs
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
    assert!(
        lo < r.left() + 5.0 && hi > r.right() - 5.0,
        "{lo}..{hi} in {r:?}"
    );
}

/// The rectangles of the last frame stroked in the selection colour that enclose the plot's
/// frame: the active-pane border.
fn borders(h: &App) -> usize {
    let colour = h.ctx.global_style().visuals.selection.bg_fill;
    let frame = rect(h);
    shapes(h)
        .iter()
        .filter(|s| match s {
            Shape::Rect(r) => {
                r.stroke.width >= 1.0 && r.stroke.color == colour && r.rect.contains_rect(frame)
            }
            _ => false,
        })
        .count()
}

#[test]
fn a_border_shows_that_the_plot_has_the_keys() {
    let mut h = plotted(&["x^2"]);
    assert_eq!(borders(&h), 1, "no border in Plot mode");
    press(&mut h, Key::Escape);
    assert_eq!(borders(&h), 0, "a border in Home");
}
