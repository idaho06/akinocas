//! The floating popup panel shared by the command palette (implementation-plan P6.5 loop c;
//! ADR 0027 §9, §16) and the which-key popup (P6.6; ADR 0027 §19): an [`egui::Area`] in the
//! foreground order, anchored over the window, holding its contents in a
//! [`egui::Frame::popup`] frame of the current theme's style.

use eframe::egui;

/// Shows `add_contents` in a floating popup: an [`egui::Area`] of `id` in the foreground order,
/// anchored at `anchor` with `offset` over the window (interactable unless `interactable` is
/// false), framed with [`egui::Frame::popup`] of the current theme's style — the command
/// palette's and the which-key popup's panel.
pub(crate) fn show<R>(
    id: egui::Id,
    anchor: egui::Align2,
    offset: egui::Vec2,
    interactable: bool,
    ctx: &egui::Context,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .interactable(interactable)
        .anchor(anchor, offset)
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style_of(ctx.theme()))
                .show(ui, add_contents)
                .inner
        })
}
