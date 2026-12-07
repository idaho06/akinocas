//! Spike S7 checks with `egui_kittest` (implementation-plan P7.1): synthetic events, so they
//! prove the logic on egui 0.38 + egui_plot 0.39, not the look (the owner's screenshot does).

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Shape};
use egui_kittest::Harness;
use s7_egui_plot::Probe;

fn harness() -> Harness<'static, Probe> {
    Harness::builder()
        .with_size([800.0, 600.0])
        .with_max_steps(20)
        .build_ui_state(|ui, p: &mut Probe| p.show(ui), Probe::default())
}

fn shapes(h: &Harness<'_, Probe>) -> Vec<Shape> {
    fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(inner) => inner.iter().for_each(|s| flatten(s, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        flatten(&clipped.shape, &mut out);
    }
    out
}

fn close(a: [f64; 4], b: [f64; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
}

#[test]
fn the_drawn_bounds_are_ours() {
    let mut h = harness();
    h.run_steps(3);
    assert!(
        close(h.state().drawn, [-5.0, 5.0, -5.0, 5.0]),
        "{:?}",
        h.state().drawn
    );
    h.state_mut().view = [10.0, 12.0, 100.0, 150.0];
    h.run_steps(2);
    assert!(
        close(h.state().drawn, [10.0, 12.0, 100.0, 150.0]),
        "{:?}",
        h.state().drawn
    );
}

#[test]
fn the_curve_is_drawn_inside_the_frame() {
    let mut h = harness();
    h.run_steps(3);
    let frame = h.state().frame;
    let lines: Vec<Shape> = shapes(&h)
        .into_iter()
        .filter(|s| matches!(s, Shape::Path(p) if p.points.len() > 50))
        .collect();
    assert!(!lines.is_empty(), "no curve path");
    let inside = lines.iter().any(|s| match s {
        Shape::Path(p) => {
            p.points
                .iter()
                .filter(|q| frame.expand(1.0).contains(**q))
                .count()
                > 20
        }
        _ => false,
    });
    assert!(inside, "curve not in {frame:?}");
}

#[test]
fn its_own_drag_and_wheel_do_nothing_but_ours_work() {
    let mut h = harness();
    h.run_steps(3);
    let c = h.state().frame.center();
    // A wheel step: our handler zooms in by 2 around the cross (1, 1).
    h.event(Event::PointerMoved(c));
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run_steps(4);
    let v = h.state().view;
    assert!(
        (v[1] - v[0] - 5.0).abs() < 1e-9,
        "wheel: {v:?} {:?}",
        h.state().log
    );
    assert!(close(h.state().drawn, v), "egui_plot zoomed on its own");
}

#[test]
fn a_drag_pans_by_our_handler() {
    let mut h = harness();
    h.run_steps(3);
    let c = h.state().frame.center();
    h.event(Event::PointerMoved(c));
    h.event(Event::PointerButton {
        pos: c,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(1);
    for i in 1..=10 {
        h.event(Event::PointerMoved(c + egui::vec2(10.0 * i as f32, 0.0)));
        h.run_steps(1);
    }
    h.event(Event::PointerButton {
        pos: c + egui::vec2(100.0, 0.0),
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
    let v = h.state().view;
    // Dragging right moves the view left by 100 px worth of data.
    let per_px = 10.0 / f64::from(h.state().frame.width());
    assert!(
        v[0] < -5.0 && (v[0] - (-5.0 - 100.0 * per_px)).abs() < 0.2,
        "{v:?}"
    );
    assert!(
        close(h.state().drawn, v),
        "drawn {:?} view {v:?}",
        h.state().drawn
    );
}

#[test]
fn a_click_places_the_cross_where_clicked() {
    let mut h = harness();
    h.run_steps(3);
    let f = h.state().frame;
    let at = Pos2::new(f.left() + f.width() * 0.75, f.top() + f.height() * 0.25);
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
    let [x, y] = h.state().cross;
    assert!((x - 2.5).abs() < 0.05 && (y - 2.5).abs() < 0.05, "{x} {y}");
}

#[test]
fn keys_move_the_cross_and_zoom() {
    let mut h = harness();
    h.run_steps(3);
    for pressed in [true, false] {
        h.event(Event::Key {
            key: Key::ArrowRight,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
    h.event(Event::Text("+".into()));
    h.run_steps(3);
    let p = h.state();
    assert!((p.cross[0] - 1.1).abs() < 1e-9, "{:?}", p.cross);
    assert!((p.view[1] - p.view[0] - 5.0).abs() < 1e-9, "{:?}", p.view);
    assert!(close(p.drawn, p.view));
}

#[test]
fn grid_and_aspect_lock_switch() {
    let mut h = harness();
    h.run_steps(3);
    let with_grid = shapes(&h).len();
    h.state_mut().grid = false;
    h.run_steps(3);
    assert!(shapes(&h).len() < with_grid, "the grid did not go away");
    h.state_mut().lock_aspect = true;
    h.run_steps(3);
    let p = h.state();
    let per_px_x = (p.drawn[1] - p.drawn[0]) / f64::from(p.frame.width());
    let per_px_y = (p.drawn[3] - p.drawn[2]) / f64::from(p.frame.height());
    assert!(
        (per_px_x - per_px_y).abs() < 1e-6,
        "{per_px_x} {per_px_y} drawn {:?}",
        p.drawn
    );
}
