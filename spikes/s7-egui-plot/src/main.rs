//! Spike S7 window: `just spike s7-egui-plot`. Arrows move the cross, `+`/`-` zoom, `G` grid,
//! `L` aspect lock; drag pans, the wheel zooms, a click places the cross.

use eframe::egui;
use s7_egui_plot::Probe;

fn main() -> eframe::Result {
    let mut probe = Probe::default();
    eframe::run_ui_native("S7 egui_plot", Default::default(), move |ui, _frame| {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.label(format!(
                "view {:.2?}  cross {:.2?}  pane {:.0?}  last {:?}",
                probe.view,
                probe.cross,
                probe.pane,
                probe.log.last()
            ));
            probe.show(ui);
        });
    })
}
