//! The command palette's panel (implementation-plan P6.5 loop c; ADR 0027 §9, §16;
//! interaction.md §2): while a palette is open (`AppState::palette`), a floating
//! [`egui::Area`] anchored top-centre just below the menu bar holds a single-line query
//! field and one row per match of the query — every match, in a vertical scroll area whose
//! height fits [`MAX_ROWS`] rows, with the chosen row scrolled into view (implementation-plan
//! P9.7, the owner's P6.4 live check). While a palette is open, the query field holds the egui
//! keyboard focus ([`focus`]) — every unbound key and text goes to it, never to a command; the
//! palette's own keys (↓/↑/Enter/Esc) are key-map commands and run through the key machine
//! (ADR 0027 §9, §12). A changed query dispatches `Action::PaletteEdit`; a clicked row
//! dispatches `palette.close` then the command, so it runs from the mode the palette was
//! opened from (ADR 0027 §9). The actions are collected while drawing and returned for the
//! caller to dispatch after, so the state is not mutated while it is drawn (as the form
//! panel's are, P6.2c).

use acas_commands::{Action, AppState, CommandId, CommandSpec, Registry};
use acas_keys::KeyMap;
use eframe::egui;

/// The egui id of the palette's query field, stable so the widget's state (its caret)
/// survives frames.
fn query_id() -> egui::Id {
    egui::Id::unique("palette-query")
}

/// The width of the palette's query field, in points (implementation-plan P6.5 loop c).
const QUERY_WIDTH: f32 = 360.0;

/// How many rows the palette's scroll area fits (implementation-plan P9.7, the owner's P6.4
/// live check): every match is drawn, and the area's height is this many rows.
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
/// just under the menu bar: the query field first, then one row per match of the query — every
/// match, inside a vertical scroll area whose height fits [`MAX_ROWS`] rows — the command's
/// name as a selectable label, the chosen row marked and scrolled into view when the selection
/// changed (`scrolled_to` remembers the row last scrolled to, so a mouse-wheel scroll of the
/// list is not fought every frame), greyed through [`egui::Ui::add_enabled`] when the command
/// is not available yet (ADR 0027 §4) — a chosen row that is not available is outlined, not
/// filled, so its greyed text stays readable — then its key text and its menu path (`/` shown
/// as ` ▸ `) as weak labels on the same line. Returns the actions the widgets collected — a
/// changed query's `Action::PaletteEdit`, a clicked row's `palette.close` then
/// `Action::Run(id)` — for the caller to dispatch after drawing (P6.2c). Nothing is drawn, and
/// no action is returned, when no palette is open.
pub(crate) fn show(
    state: &AppState,
    registry: &Registry,
    keymap: &KeyMap,
    scrolled_to: &mut Option<usize>,
    ctx: &egui::Context,
    menu_height: f32,
) -> Vec<Action> {
    let Some(palette) = &state.palette else {
        *scrolled_to = None;
        return Vec::new();
    };
    let mut actions = Vec::new();
    let mut query = palette.query.clone();
    let matches = registry.palette_matches(&palette.query, state.return_mode);
    crate::popup::show(
        egui::Id::unique("command-palette"),
        egui::Align2::CENTER_TOP,
        egui::vec2(0.0, menu_height + 4.0),
        true,
        ctx,
        |ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut query)
                    .id(query_id())
                    .desired_width(QUERY_WIDTH),
            );
            if response.changed() {
                actions.push(Action::PaletteEdit(query.clone()));
            }
            // P9.7: every match in a vertical scroll area whose height fits MAX_ROWS rows (a
            // row is a button plus the item spacing, so one row pitch is the button's height —
            // at least the interact height, but the body text's when that is taller — the
            // button's vertical padding twice, and the item spacing).
            let spacing = ui.spacing();
            let row_height = spacing
                .interact_size
                .y
                .max(ui.text_style_height(&egui::TextStyle::Body))
                + 2.0 * spacing.button_padding.y
                + spacing.item_spacing.y;
            egui::ScrollArea::vertical()
                .max_height(MAX_ROWS as f32 * row_height)
                .show(ui, |ui| {
                    for (row, spec) in matches.iter().enumerate() {
                        let selected = row == palette.selected;
                        let row_response = ui
                            .horizontal(|ui| {
                                let response =
                                    ui.add_enabled(spec.available, row_button(ui, spec, selected));
                                if response.clicked() {
                                    // Close first, so the command runs from the mode the
                                    // palette was opened from (ADR 0027 §9), as a menu item's
                                    // does (P6.4).
                                    actions.push(Action::Run(CommandId::new("palette.close")));
                                    actions.push(Action::Run(spec.id.clone()));
                                }
                                // The command's active key next to its name
                                // (interaction.md §4); the palette commands' keys are those of
                                // Home.
                                if let Some(text) =
                                    crate::menu::shortcut_text(keymap, spec.id.as_str())
                                {
                                    ui.weak(text);
                                }
                                if let Some(menu) = &spec.menu {
                                    ui.weak(menu.replace('/', PATH_SEPARATOR));
                                }
                            })
                            .response;
                        // P9.7: keep the chosen row visible — but only when the selection
                        // changed, so a mouse-wheel scroll of the list is not undone every
                        // frame.
                        if selected && *scrolled_to != Some(row) {
                            row_response.scroll_to_me(None);
                            *scrolled_to = Some(row);
                        }
                    }
                });
        },
    );
    actions
}

/// One palette row's button (implementation-plan P9.7, the owner's P6.4 live check): the
/// command's name as a selectable label, the chosen row marked. A row whose command is not
/// available is drawn greyed — its text weak — and a chosen one is outlined in the selection
/// colour instead of filled with it, so the selection fill does not hide the greyed text.
fn row_button<'a>(ui: &egui::Ui, spec: &CommandSpec, selected: bool) -> egui::Button<'a> {
    let name = if spec.available {
        egui::RichText::new(&spec.name)
    } else {
        egui::RichText::new(&spec.name).weak()
    };
    let button = egui::Button::selectable(selected, name);
    if selected && !spec.available {
        button
            .fill(egui::Color32::TRANSPARENT)
            .stroke(ui.visuals().selection.stroke)
    } else {
        button
    }
}
