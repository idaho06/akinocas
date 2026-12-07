//! Spike S8 window: `just spike s8-files`.
//! `O` opens a save dialog on a thread (the frame counter must keep running),
//! `S` saves a PNG of the red panel to the temp dir, `C` copies that panel as an image.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use eframe::egui;
use s8_files::{config_dir, crop_png, save_dialog_on_thread};

#[derive(Default)]
struct State {
    frames: u64,
    dialog: Option<Receiver<Option<std::path::PathBuf>>>,
    log: Arc<Mutex<Vec<String>>>,
    panel: Option<egui::Rect>,
}

fn main() -> eframe::Result {
    let mut s = State::default();
    eframe::run_ui_native("S8 files", Default::default(), move |ui, _frame| {
        let ctx = ui.ctx().clone();
        s.frames += 1;
        ctx.request_repaint();
        if let Some(rx) = &s.dialog
            && let Ok(path) = rx.try_recv()
        {
            s.log.lock().unwrap().push(format!("dialog: {path:?}"));
            s.dialog = None;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::O)) && s.dialog.is_none() {
            s.dialog = Some(save_dialog_on_thread());
        }
        let ppp = ctx.pixels_per_point();
        let rect = s.panel.unwrap_or(egui::Rect::NOTHING);
        if ctx.input(|i| i.key_pressed(egui::Key::S)) {
            let log = Arc::clone(&s.log);
            ctx.request_screenshot(move |image| {
                let msg = match crop_png(&image, rect, ppp) {
                    Ok(bytes) => {
                        let path = std::env::temp_dir().join("s8-panel.png");
                        match std::fs::write(&path, bytes) {
                            Ok(()) => format!("saved {}", path.display()),
                            Err(e) => format!("write: {e}"),
                        }
                    }
                    Err(e) => format!("png: {e}"),
                };
                log.lock().unwrap().push(msg);
            });
        }
        if ctx.input(|i| i.key_pressed(egui::Key::C)) {
            let log = Arc::clone(&s.log);
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |image| {
                ctx2.copy_image(image.region(&rect, Some(ppp)));
                ctx2.request_repaint();
                log.lock().unwrap().push("copied the panel".into());
            });
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.label(format!("frames {}  dialog open: {}", s.frames, s.dialog.is_some()));
            ui.label(format!("config dir: {:?}", config_dir()));
            ui.label("O dialog · S save PNG · C copy image");
            let (rect, _) = ui.allocate_exact_size(egui::vec2(200.0, 120.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 0.0, egui::Color32::RED);
            ui.painter().circle_filled(rect.center(), 30.0, egui::Color32::YELLOW);
            s.panel = Some(rect);
            for line in s.log.lock().unwrap().iter().rev().take(8) {
                ui.label(line);
            }
        });
    })
}
