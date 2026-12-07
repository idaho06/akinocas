//! Spike S7 (implementation-plan P7.1; ADR 0028 §14): can `egui_plot` 0.39 draw a plot whose
//! view is owned by our state, with its own input turned off, so the keyboard layer and the
//! mouse both go through our commands?
//!
//! - the bounds are set every frame from [`Probe::view`];
//! - egui_plot's drag, zoom, scroll, boxed zoom and double-click reset are off;
//! - drag, wheel and click are read from the response and change [`Probe`] ourselves;
//! - a curve (`Line`) and a cross (`VLine` + `HLine`), grid on/off, the aspect lock.

use eframe::egui;
use egui_plot::{HLine, Line, Plot, PlotBounds, PlotPoints, VLine};

/// What the plot shows; everything the spike's "commands" change.
#[derive(Debug, Clone)]
pub struct Probe {
    /// `[x_min, x_max, y_min, y_max]`.
    pub view: [f64; 4],
    /// The cross in data coordinates.
    pub cross: [f64; 2],
    /// Whether the grid is drawn.
    pub grid: bool,
    /// Whether one unit is as long on both axes.
    pub lock_aspect: bool,
    /// The pane's size in points, as last drawn.
    pub pane: [f32; 2],
    /// What the mouse did, for the tests and the live check.
    pub log: Vec<String>,
    /// The bounds egui_plot actually drew last frame, `[x_min, x_max, y_min, y_max]`.
    pub drawn: [f64; 4],
    /// The plot's frame (the data area) in screen points, as last drawn.
    pub frame: egui::Rect,
}

impl Default for Probe {
    fn default() -> Self {
        Self {
            view: [-5.0, 5.0, -5.0, 5.0],
            cross: [1.0, 1.0],
            grid: true,
            lock_aspect: false,
            pane: [0.0, 0.0],
            log: Vec::new(),
            drawn: [0.0; 4],
            frame: egui::Rect::NOTHING,
        }
    }
}

/// The parabola, sampled across the view.
fn parabola(view: [f64; 4]) -> Vec<[f64; 2]> {
    let n = 200;
    (0..=n)
        .map(|i| {
            let x = view[0] + (view[1] - view[0]) * f64::from(i) / f64::from(n);
            [x, x * x]
        })
        .collect()
}

impl Probe {
    /// Zooms both axes by `factor` around the cross (Derive's F9/F10).
    pub fn zoom(&mut self, factor: f64) {
        let [cx, cy] = self.cross;
        let [x0, x1, y0, y1] = self.view;
        self.view = [
            cx + (x0 - cx) * factor,
            cx + (x1 - cx) * factor,
            cy + (y0 - cy) * factor,
            cy + (y1 - cy) * factor,
        ];
    }

    /// Draws the plot filling `ui`, with the keyboard handled here: arrows move the cross,
    /// `+`/`-` zoom, `G` toggles the grid, `L` the aspect lock.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.keys(ui);
        let mut plot = Plot::new("s7")
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .show_grid(self.grid)
            .legend(egui_plot::Legend::default());
        if self.lock_aspect {
            plot = plot.data_aspect(1.0);
        }
        let view = self.view;
        let cross = self.cross;
        let response = plot.show(ui, |plot_ui| {
            plot_ui.set_plot_bounds(PlotBounds::from_min_max(
                [view[0], view[2]],
                [view[1], view[3]],
            ));
            plot_ui.line(Line::new("x^2", PlotPoints::from(parabola(view))));
            plot_ui.vline(VLine::new("cross x", cross[0]));
            plot_ui.hline(HLine::new("cross y", cross[1]));
        });
        let rect = response.response.rect;
        self.pane = [rect.width(), rect.height()];
        let transform = response.transform;
        let b = transform.bounds();
        self.drawn = [b.min()[0], b.max()[0], b.min()[1], b.max()[1]];
        self.frame = *transform.frame();
        let r = &response.response;
        if r.dragged() {
            let d = r.drag_delta();
            if d != egui::Vec2::ZERO {
                let dv = transform.dvalue_dpos();
                let (dx, dy) = (-f64::from(d.x) * dv[0], -f64::from(d.y) * dv[1]);
                self.view = [view[0] + dx, view[1] + dx, view[2] + dy, view[3] + dy];
                self.log.push(format!("drag {dx:.3} {dy:.3}"));
            }
        }
        if r.clicked()
            && let Some(pos) = r.interact_pointer_pos()
        {
            let p = transform.value_from_position(pos);
            self.cross = [p.x, p.y];
            self.log.push(format!("click {:.3} {:.3}", p.x, p.y));
        }
        if r.hovered() {
            // The raw wheel events, not egui's smoothed delta (which spreads one notch over
            // several frames): one notch is one zoom step.
            let wheel: f32 = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                        _ => None,
                    })
                    .sum()
            });
            if wheel != 0.0 {
                self.zoom(if wheel > 0.0 { 0.5 } else { 2.0 });
                self.log.push(format!("wheel {wheel}"));
            }
        }
    }

    fn keys(&mut self, ui: &egui::Ui) {
        let step_x = (self.view[1] - self.view[0]) / 100.0;
        let step_y = (self.view[3] - self.view[2]) / 100.0;
        ui.input(|i| {
            for e in &i.events {
                match e {
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => match key {
                        egui::Key::ArrowLeft => self.cross[0] -= step_x,
                        egui::Key::ArrowRight => self.cross[0] += step_x,
                        egui::Key::ArrowUp => self.cross[1] += step_y,
                        egui::Key::ArrowDown => self.cross[1] -= step_y,
                        egui::Key::G => self.grid = !self.grid,
                        egui::Key::L => self.lock_aspect = !self.lock_aspect,
                        _ => {}
                    },
                    egui::Event::Text(t) if t == "+" => {}
                    _ => {}
                }
            }
        });
        let plus = ui.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(t) if t == "+"))
        });
        let minus = ui.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(t) if t == "-"))
        });
        if plus {
            self.zoom(0.5);
        }
        if minus {
            self.zoom(2.0);
        }
    }
}
