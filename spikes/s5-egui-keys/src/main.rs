//! Spike S5 window: `just spike s5-egui-keys`.

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 800.0])
            .with_title("S5 — egui keyboard probe"),
        ..Default::default()
    };
    eframe::run_native(
        "s5-egui-keys",
        options,
        Box::new(|_cc| Ok(Box::new(s5_egui_keys::Probe::default()))),
    )
}
