//! The which-key popup (implementation-plan P6.6; interaction.md §6, Proposed; ADR 0027 §19):
//! while a prefix chord (e.g. `C`) is pending, a small floating area just above the status line
//! lists its continuations from the key map — `D Differentiate`, `I Integrate`, … — once the
//! prefix has been pending for [`WHICH_KEY_DELAY`]. It never takes the keyboard focus (labels
//! only, no buttons or text edits), and it closes by itself when the prefix ends: the state is
//! recomputed from the key machine's pending prefix every frame, so the next key or `Esc` clears
//! it.

use std::time::Duration;

use acas_commands::{Mode, Registry};
use acas_keys::{KeyChord, KeyMap, Lookup};
use eframe::egui;

/// How long a prefix must stay pending before the popup shows, in egui time (seconds):
/// 300 ms (interaction.md §6, Proposed), so fast typists never see it flash.
pub(crate) const WHICH_KEY_DELAY: f64 = 0.3;

/// The which-key popup's state (P6.6; interaction.md §6; ADR 0027 §19): when the current pending
/// prefix started.
pub(crate) struct WhichKey {
    /// The pending prefix and the egui time (seconds) at which it started; `None` while no
    /// prefix is pending.
    since: Option<(Vec<KeyChord>, f64)>,
}

impl WhichKey {
    /// A popup with nothing pending.
    pub(crate) fn new() -> Self {
        Self { since: None }
    }

    /// Recomputes the state from the key machine's pending prefix at egui time `now`: no
    /// pending prefix clears it; a new or changed prefix starts it now; an unchanged prefix
    /// keeps its start time (P6.6).
    pub(crate) fn update(&mut self, pending: &[KeyChord], now: f64) {
        if pending.is_empty() {
            self.since = None;
        } else if self
            .since
            .as_ref()
            .is_none_or(|(prefix, _)| prefix.as_slice() != pending)
        {
            self.since = Some((pending.to_vec(), now));
        }
    }

    /// Draws the popup into `ctx` when the pending prefix has been pending for at least
    /// [`WHICH_KEY_DELAY`]: an area anchored at the bottom-left, just above the status line of
    /// height `status_height` (ADR 0027 §19), with one label per continuation of `prefix` in
    /// `mode`, in key-map order — `{chord} {name}`, or `{chord} …` for a longer prefix. While
    /// the delay has not passed yet, asks for a repaint after the remaining time, so the popup
    /// appears without any input (P6.6). The area is not interactable and holds labels only, so
    /// it never takes the keyboard focus.
    pub(crate) fn show(
        &self,
        ctx: &egui::Context,
        keymap: &KeyMap,
        registry: &Registry,
        mode: Mode,
        status_height: f32,
    ) {
        let Some((prefix, since)) = &self.since else {
            return;
        };
        let now = ctx.time();
        let waited = now - since;
        if waited < WHICH_KEY_DELAY {
            // The delay has not passed yet: ask for the frame at which it has (P6.6).
            ctx.request_repaint_after(Duration::from_secs_f64(WHICH_KEY_DELAY - waited));
            return;
        }
        let rows = keymap.continuations(mode, prefix);
        egui::Area::new(egui::Id::unique("which-key"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .anchor(
                egui::Align2::LEFT_BOTTOM,
                egui::vec2(8.0, -(status_height + 4.0)),
            )
            .show(ctx, |ui| {
                egui::Frame::popup(&ctx.style_of(ctx.theme())).show(ui, |ui| {
                    // One line per row, whatever width the new area starts with (the owner's
                    // live check: `D Differentiate` wrapped onto two lines).
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    for (chord, lookup) in &rows {
                        let name = match lookup {
                            Lookup::Command(id) => registry.display_name(id.as_str()),
                            Lookup::Prefix => "…",
                            Lookup::None => continue,
                        };
                        ui.label(format!("{chord} {name}"));
                    }
                });
            });
    }
}
