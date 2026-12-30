//! The command form's panel: a math command's form is a bottom panel declared after the author panel,
//! so it sits just above the author line — not a popup or a modal, and the entries stay
//! visible above it. The first row names the command, then come the form's lines, if it has
//! any, and one row per field:
//! a text edit for the expression and every non-choice argument, a row of options for a
//! choice with the current one marked, and an error label under a field a submit
//! rejected. Field labels and choice options show in the state's language
//! ([`shown_label`](acas_commands::form::shown_label),
//! [`shown_option`](acas_commands::form::shown_option)) — the form's own text stays English —
//! and a click on an option sends its shown letter. In Form mode the focused text field holds
//! the egui keyboard focus, so typed text
//! goes into it and replaces its default; a choice field has no widget, and its option
//! letters come through the key adapter as `Action::FormEdit` (see
//! [`crate::app::AkinoApp::keyboard`]). `F3`/`F4` insert at the caret through
//! [`insert_at_caret`].

use acas_commands::form::{shown_label, shown_option};
use acas_commands::{Action, AppState, ArgKind, CommandId, FieldKind, Mode, Registry};
use eframe::egui;
use egui::text::{CCursor, CCursorRange};

/// The width of a form field's text edit, in points.
const FIELD_WIDTH: f32 = 240.0;

/// The egui id of the text edit of the form field `index`: stable per index, so the widget's
/// state (its caret) survives frames.
pub(crate) fn field_id(index: usize) -> egui::Id {
    egui::Id::unique(("form-field", index))
}

/// Whether `kind` is a choice field: a row of options, not a text edit — its
/// letters are typed, not clicked only, so the key adapter dispatches them as `FormEdit`.
pub(crate) fn is_choice(kind: &FieldKind) -> bool {
    matches!(kind, FieldKind::Arg(ArgKind::Choice { .. }))
}

/// The form panel's per-frame state: the last (command, focused index) seen, so a
/// field that just became focused gets its whole text selected once — typing then replaces
/// the default.
pub(crate) struct Form {
    /// The last (command, focused field) seen; `None` while no form is open.
    last: Option<(CommandId, usize)>,
}

impl Form {
    /// A form panel with nothing seen yet.
    pub(crate) fn new() -> Self {
        Self { last: None }
    }

    /// Draws the open form of `state` into `ui`, when there is one: the command's display name
    /// first, the form's lines, then one row per field — a text edit for the expression (field 0) and every
    /// non-choice argument (greyed and read-only while the field is disabled), one `selectable_label` per option of a choice with the current
    /// one marked — and the field's error under its row in the error colour. Labels and options
    /// show in the state's language ([`shown_label`], [`shown_option`]); the field's own text
    /// stays English. Returns the
    /// actions the widgets collected — a text edit's `FormEdit(index, text)` when it changed,
    /// a clicked option's `FormEdit(index, letter)` with the shown letter — for the caller to
    /// dispatch after drawing, so the state is not mutated while it is drawn.
    pub(crate) fn show(
        &mut self,
        state: &AppState,
        registry: &Registry,
        ui: &mut egui::Ui,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let Some(form) = &state.form else {
            self.last = None;
            return actions;
        };
        let lang = state.lang();
        ui.label(registry.display_name(form.command.as_str()));
        for note in &form.notes {
            ui.label(note);
        }
        for (index, field) in form.fields.iter().enumerate() {
            ui.horizontal(|ui| {
                // The focused field's label is marked: a choice row has no caret, so without
                // it nothing shows which field takes the keys.
                let label = egui::RichText::new(shown_label(lang, field));
                let label = if field.enabled { label } else { label.weak() };
                let label_id = if index == form.focus {
                    let color = ui.visuals().selection.stroke.color;
                    ui.label(label.strong().color(color)).id
                } else {
                    ui.label(label).id
                };
                match &field.kind {
                    FieldKind::Arg(ArgKind::Choice { options, .. }) => {
                        for option in options {
                            let (shown, letter) = shown_option(lang, field, option);
                            // The current option is the one whose English label the field
                            // holds; the shown label and letter are only what is drawn.
                            let current = option.label == field.text;
                            // The option's letter is underlined, as a menu item's.
                            let text = crate::menu::mnemonic_job(&shown, letter, ui);
                            if ui.selectable_label(current, text).clicked() {
                                actions.push(Action::FormEdit(index, letter.to_string()));
                            }
                        }
                    }
                    FieldKind::Target | FieldKind::Arg(_) => {
                        let mut text = field.text.clone();
                        // The field is named by its label for screen readers.
                        let response = ui
                            .add_enabled(
                                field.enabled,
                                egui::TextEdit::singleline(&mut text)
                                    .id(field_id(index))
                                    .desired_width(FIELD_WIDTH),
                            )
                            .labelled_by(label_id);
                        if response.changed() {
                            actions.push(Action::FormEdit(index, text));
                        }
                        // A click makes the field the form's focused one, or the form takes
                        // the keys back for the old one.
                        if response.clicked() && index != form.focus {
                            actions.push(Action::FormFocus(index));
                        }
                    }
                }
            });
            if let Some(error) = &field.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        }
        actions
    }

    /// The form panel's keyboard focus (like the author line's): in Form mode, when the
    /// focused field is a text field, its text edit holds the egui focus — a request can be
    /// lost, so it is repeated every frame until it holds. When the focused field changes —
    /// another index, or a new form opens — its whole text is selected once, so typing
    /// replaces the default. When the focused field is a choice, no widget has focus: the
    /// old field's focus is surrendered. Outside Form mode nothing is focused
    /// here (the key adapter clears the focus move).
    pub(crate) fn focus(&mut self, state: &AppState, ctx: &egui::Context) {
        let Some(form) = &state.form else {
            self.last = None;
            return;
        };
        if state.mode != Mode::Form {
            return;
        }
        let Some(field) = form.fields.get(form.focus) else {
            return;
        };
        let previous = self.last.take();
        let current = (form.command.clone(), form.focus);
        let changed = previous.as_ref() != Some(&current);
        self.last = Some(current);
        if is_choice(&field.kind) {
            // A choice field has no text widget, so no widget holds the focus: surrender the
            // field that had it.
            if let Some((_, index)) = previous {
                hold_focus(ctx, field_id(index), false);
            }
        } else {
            let id = field_id(form.focus);
            if changed {
                select_all(ctx, id, &field.text);
            }
            request_focus_until_held(ctx, id);
        }
    }
}

/// Requests the egui keyboard focus for the widget `id` until it holds: a request can be lost,
/// so it is repeated every frame, with a repaint to get that frame — the author line's
/// focus and a form field's both work this way.
pub(crate) fn request_focus_until_held(ctx: &egui::Context, id: egui::Id) {
    if ctx.memory(|m| m.focused()) != Some(id) {
        ctx.memory_mut(|m| m.request_focus(id));
        ctx.request_repaint();
    }
}

/// Holds the egui keyboard focus for the widget `id` while `hold` is true — requested every
/// frame until it holds, as [`request_focus_until_held`] — and surrenders it otherwise. The
/// author line's, a form field's and the palette query's focus all work this way.
pub(crate) fn hold_focus(ctx: &egui::Context, id: egui::Id, hold: bool) {
    if hold {
        request_focus_until_held(ctx, id);
    } else if ctx.memory(|m| m.focused()) == Some(id) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
}

/// Sets the caret of the text widget `id` to `range`, stored back so the next frame draws it.
pub(crate) fn set_caret(ctx: &egui::Context, id: egui::Id, range: CCursorRange) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

/// The caret of the text widget `id`, when its stored state has one.
fn caret_range(ctx: &egui::Context, id: egui::Id) -> Option<CCursorRange> {
    egui::text_edit::TextEditState::load(ctx, id)?
        .cursor
        .char_range()
}

/// Selects the whole text of the text widget `id` (whose current text is `text`): a field that
/// just became focused is overwritten by typing.
fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    let len = text.chars().count();
    set_caret(
        ctx,
        id,
        CCursorRange::two(CCursor::new(0), CCursor::new(len)),
    );
}

/// Inserts `insert` at the caret of the text widget `id`, whose current text is `text`: the
/// selected range is replaced (the way a paste does), else the text goes in at the caret, and
/// the caret ends after the inserted text — the widget's state is stored back, so the next
/// frame draws it. With no caret state yet, the text goes in at the end. Returns the new text.
pub(crate) fn insert_at_caret(
    ctx: &egui::Context,
    id: egui::Id,
    text: &str,
    insert: &str,
) -> String {
    let end = text.chars().count();
    let (start, stop) = match caret_range(ctx, id) {
        Some(range) => {
            let sorted = range.as_sorted_char_range();
            (sorted.start.0, sorted.end.0)
        }
        None => (end, end),
    };
    let new_text = replace_chars(text, start, stop, insert);
    let caret = start + insert.chars().count();
    set_caret(ctx, id, CCursorRange::one(CCursor::new(caret)));
    new_text
}

/// Replaces the characters `start..stop` of `text` (character indices, not byte offsets) with
/// `insert`.
fn replace_chars(text: &str, start: usize, stop: usize, insert: &str) -> String {
    let byte = |char_index: usize| {
        text.char_indices()
            .nth(char_index)
            .map_or(text.len(), |(byte, _)| byte)
    };
    let mut out = String::with_capacity(text.len() + insert.len());
    out.push_str(&text[..byte(start)]);
    out.push_str(insert);
    out.push_str(&text[byte(stop)..]);
    out
}
