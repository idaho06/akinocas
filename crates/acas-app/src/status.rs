//! The status line (P2.9; implementation-plan P6.3; interaction.md §1; derive-reference §1
//! and check 22): the bottom-most panel, below the author line, in three parts — the mode and
//! the settings on the left, the message or the highlighted entry's origin in the middle (in
//! the error colour when it is an error), and the engine job's time right-aligned on the right.

use acas_commands::StatusLine;
use eframe::egui;

/// Draws the status line into `ui`: one row with three labels — `"{mode} · {settings}"` on the
/// left, `line.text` in the middle (in [`egui::Visuals::error_fg_color`] when `line.error`,
/// else the normal text colour), and `time` on the right, right-aligned, if there is one.
pub(crate) fn show(line: &StatusLine, time: Option<&str>, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        part(ui, &format!("{} · {}", line.mode, line.settings), None);
        let color = line.error.then(|| ui.visuals().error_fg_color);
        part(ui, &line.text, color);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(time) = time {
                part(ui, time, None);
            }
        });
    });
}

/// Draws `text` as a label in `ui`, coloured with `color` if given.
fn part(ui: &mut egui::Ui, text: &str, color: Option<egui::Color32>) {
    let rich = egui::RichText::new(text);
    ui.label(match color {
        Some(color) => rich.color(color),
        None => rich,
    });
}
