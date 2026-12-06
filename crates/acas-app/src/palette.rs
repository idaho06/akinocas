//! The command palette's panel (implementation-plan P6.5 loop c; ADR 0027 §9, §16;
//! interaction.md §2): while a palette is open (`AppState::palette`), a floating
//! [`egui::Area`] anchored top-centre just below the menu bar holds a single-line query
//! field and one row per match of the query (at most [`MAX_ROWS`]; see [`show`]). While a
//! palette is open, the query field holds the egui keyboard focus ([`focus`]) — every
//! unbound key and text goes to it, never to a command; the palette's own keys
//! (↓/↑/Enter/Esc) are key-map commands and run through the key machine (ADR 0027 §9,
//! §12). A changed query dispatches `Action::PaletteEdit`; a clicked row dispatches
//! `palette.close` then the command, so it runs from the mode the palette was opened from
//! (ADR 0027 §9). The actions are collected while drawing and returned for the caller to
//! dispatch after, so the state is not mutated while it is drawn (as the form panel's are,
//! P6.2c).

use acas_commands::{Action, AppState, CommandId, Mode, Registry};
use acas_keys::KeyMap;
use eframe::egui;

/// The egui id of the palette's query field, stable so the widget's state (its caret)
/// survives frames.
fn query_id() -> egui::Id {
    egui::Id::unique("palette-query")
}

/// The width of the palette's query field, in points (implementation-plan P6.5 loop c).
const QUERY_WIDTH: f32 = 360.0;

/// How many rows the palette shows at most (implementation-plan P6.5 loop c).
const MAX_ROWS: usize = 15;

/// How a menu path's `/` is shown in a row: `Calculus/Integrate…` reads `Calculus ▸ Integrate…`
/// (P).
const PATH_SEPARATOR: &str = " ▸ ";

/// The palette's keyboard focus (like the author line's and a form field's, S5 #7): while a
/// palette is open, its query field holds the egui focus; when the palette closes, the
/// focus is surrendered.
pub(crate) fn focus(state: &AppState, ctx: &egui::Context) {
    crate::form::hold_focus(ctx, query_id(), state.palette.is_some());
}

/// Draws the open palette into a floating area over `ctx`, when `state.palette` is `Some`,
/// anchored top-centre `menu_height` points below the top of the screen, so the panel sits
/// just under the menu bar: the query field first, then one row per match of the query (at
/// most [`MAX_ROWS`]) — the command's name as a selectable label, the chosen row marked,
/// greyed through [`egui::Ui::add_enabled`] when the command is not available yet
/// (ADR 0027 §4), then its key text and its menu path (`/` shown as ` ▸ `) as weak labels on
/// the same line. Returns the actions the widgets collected — a changed query's
/// `Action::PaletteEdit`, a clicked row's `palette.close` then `Action::Run(id)` — for the
/// caller to dispatch after drawing (P6.2c). Nothing is drawn, and no action is returned,
/// when no palette is open.
pub(crate) fn show(
    state: &AppState,
    registry: &Registry,
    keymap: &KeyMap,
    ctx: &egui::Context,
    menu_height: f32,
) -> Vec<Action> {
    let Some(palette) = &state.palette else {
        return Vec::new();
    };
    let mut actions = Vec::new();
    let mut query = palette.query.clone();
    let matches = registry.palette_matches(&palette.query);
    egui::Area::new(egui::Id::unique("command-palette"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, menu_height + 4.0))
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style_of(ctx.theme())).show(ui, |ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut query)
                        .id(query_id())
                        .desired_width(QUERY_WIDTH),
                );
                if response.changed() {
                    actions.push(Action::PaletteEdit(query.clone()));
                }
                for (row, spec) in matches.iter().take(MAX_ROWS).enumerate() {
                    ui.horizontal(|ui| {
                        let available = registry.is_available(spec.id.as_str());
                        let response = ui.add_enabled(
                            available,
                            egui::Button::selectable(row == palette.selected, &spec.name),
                        );
                        if response.clicked() {
                            // Close first, so the command runs from the mode the palette was
                            // opened from (ADR 0027 §9), as a menu item's does (P6.4).
                            actions.push(Action::Run(CommandId::new("palette.close")));
                            actions.push(Action::Run(spec.id.clone()));
                        }
                        // The command's active key next to its name (interaction.md §4); the
                        // palette commands' keys are those of Home.
                        if let Some(keys) = keymap.keys(Mode::Home, spec.id.as_str()) {
                            ui.weak(keys.to_string());
                        }
                        if let Some(menu) = &spec.menu {
                            ui.weak(menu.replace('/', PATH_SEPARATOR));
                        }
                    });
                }
            });
        });
    actions
}
