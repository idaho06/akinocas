//! Spike S8 (implementation-plan P8.1b): the pieces Phase 8 needs from outside the workspace.
//!
//! - a native dialog (rfd) on its own thread, answering through a channel, so the frame loop
//!   keeps painting while it is open;
//! - a screenshot cropped to one panel's rect and encoded as PNG (`png`);
//! - `copy_image` (egui → egui-winit → arboard `image-data`);
//! - the config directory (`directories`).

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{ColorImage, Rect};

/// Opens a native save dialog on its own thread; the answer arrives on the receiver.
pub fn save_dialog_on_thread() -> Receiver<Option<PathBuf>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let path = rfd::FileDialog::new()
            .add_filter("AkinoCAS session", &["acas"])
            .set_file_name("untitled.acas")
            .save_file();
        let _ = tx.send(path);
    });
    rx
}

/// The part of `image` under `rect` (in points), as PNG bytes.
pub fn crop_png(image: &ColorImage, rect: Rect, pixels_per_point: f32) -> Result<Vec<u8>, String> {
    let part = image.region(&rect, Some(pixels_per_point));
    encode_png(&part)
}

/// `image` as PNG bytes (RGBA, 8 bits).
pub fn encode_png(image: &ColorImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width() as u32, image.height() as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let rgba: Vec<u8> = image
        .pixels()
        .iter()
        .flat_map(|c| c.to_srgba_unmultiplied())
        .collect();
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// The app's config directory, if the platform has one.
pub fn config_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "akinocas").map(|d| d.config_dir().to_path_buf())
}
