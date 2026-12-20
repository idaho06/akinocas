//! The author line: the text field in the bottom panel, with the live preview of the
//! current text below it — typeset when it parses, the parse error with its hint when it does
//! not. Error display: a failed accept underlines the error span in the error colour
//! (see [`ErrorMark`]). Per-frame cost: the preview is parsed and laid out once per edit,
//! keyed by the author text, the session's entries revision and settings and the math size.
//!
//! The field's hint ([`hint`]: `Enter: append · Esc: cancel`, or `Enter: replace · Esc: cancel`
//! while the line edits a comment) is set only while the mode is
//! Author, and a click on the field is reported to the caller (see [`Output`]), which
//! enters Author mode from it.

use std::ops::Range;
use std::sync::Arc;

use acas_commands::CommandId;
use acas_expr::parser::{Input, parse_input};
use acas_expr::{Expr, ParseError, print_canonical};
use acas_render::DisplayList;
use acas_session::{Session, SessionSettings};
use eframe::egui;
use egui::text::{ByteIndex, CCursor, CharIndex};
use egui::text_selection::text_cursor_state::char_index_from_byte_index;

use crate::app::{FormulaPainter, author_id};
use crate::paint::PaintColors;

/// The stroke width of the error underline, in points.
const UNDERLINE_WIDTH: f32 = 1.5;

/// The author line's hint text: `Enter: replace · Esc: cancel` while the line edits a comment,
/// `Enter: append · Esc: cancel` otherwise.
pub(crate) fn hint(editing: bool) -> &'static str {
    if editing {
        "Enter: replace · Esc: cancel"
    } else {
        "Enter: append · Esc: cancel"
    }
}

/// What the author line's field reported this frame: the edited
/// text, when the field changed it, and whether the field was clicked — the caller dispatches
/// the edit as `Action::AuthorEdit` and enters Author mode from the click (see
/// `AkinoApp::show`).
pub(crate) struct Output {
    /// The edited text, when the field changed it.
    pub(crate) edit: Option<String>,
    /// The field was clicked (or gained focus by a click) this frame.
    pub(crate) clicked: bool,
}

/// Draws the author line into `ui`: the single-line text field (full width, focused as
/// [`author_id`] in Author mode), the error underline under it when `mark` is
/// set, and below it the preview of the current text when it is not blank — from
/// `preview`'s cache while the text, the session's entries revision and settings and the
/// math size are unchanged, re-parsed and re-laid out (through `painter`, so counted) when
/// any changes.
///
/// The text field edits a copy of `author`: the edited text and the click are returned in the
/// [`Output`], for the caller to dispatch as `Action::AuthorEdit` after the panels and to
/// enter Author mode from, so the author line changes only through `update()`, as the
/// palette's query does. `hint` is the field's hint text in Author mode ([`hint`] picks it),
/// `None` outside — the hint shows only in Author mode.
pub(crate) fn show(
    author: &str,
    session: &Session,
    hint: Option<&'static str>,
    preview: &mut Option<Preview>,
    mark: &mut Option<ErrorMark>,
    painter: &mut FormulaPainter<'_>,
    ui: &mut egui::Ui,
) -> Output {
    let mut text = author.to_string();
    let mut field = egui::TextEdit::singleline(&mut text)
        .id(author_id())
        .desired_width(f32::INFINITY);
    if let Some(hint) = hint {
        field = field.hint_text(hint);
    }
    let output = field.show(ui);
    if hint.is_none() {
        // Outside Author mode the hint is not painted, but the field keeps an
        // accessible name in the accessibility tree (in Author mode the hint is what names
        // it, as its placeholder).
        ui.ctx().accesskit_node_builder(author_id(), |builder| {
            builder.set_label("Author line");
        });
    }
    // The underline lasts only while the text is still the failed accept's — any edit of
    // the line drops it (the text edit above has already applied this frame's edits).
    *mark = mark.take().filter(|m| m.text == text);
    if let Some(mark) = mark.as_ref() {
        underline_span(ui, &output, &mark.span);
    }
    if !text.trim().is_empty() {
        let entries_revision = session.entries_revision();
        if preview.as_ref().is_none_or(|cached| {
            cached.text != text
                || cached.entries_revision != entries_revision
                || cached.settings != *session.settings()
                || cached.size != painter.size_bits()
        }) {
            *preview = Some(Preview::build(
                &text,
                entries_revision,
                session.settings().clone(),
                session,
                painter,
            ));
        }
        if let Some(cached) = preview.as_ref() {
            match (&cached.parsed, &cached.list) {
                (Ok(_), Some(list)) => {
                    let fm = painter.formula_box(list, ui.ctx().pixels_per_point());
                    painter.paint_list_inline(
                        ui,
                        list,
                        fm,
                        PaintColors::from_visuals(ui.visuals()),
                    );
                }
                (Ok(expr), None) => {
                    ui.label(print_canonical(expr));
                }
                (Err(err), _) => {
                    ui.label(err.kind.to_string());
                    if let Some(hint) = &err.hint {
                        ui.label(hint.to_string());
                    }
                }
            }
        }
    }
    Output {
        edit: output.response.changed().then_some(text),
        clicked: output.response.clicked(),
    }
}

/// The author line's error mark: the text and the error span of the last accept
/// (`author.accept` / `author.accept_simplify`) that left the line in Author mode because it
/// did not parse. While the author text still equals `text`, [`show`] underlines `span` in the
/// error colour; any edit of the text drops the mark.
pub(crate) struct ErrorMark {
    /// The author text at the failed accept.
    pub(crate) text: String,
    /// The parse error's byte span in `text`, as char indices (what the galley's cursors take).
    pub(crate) span: Range<CharIndex>,
}

impl ErrorMark {
    /// The mark of a failed accept of `text` with the parse error's byte `span` (a token span
    /// always starts on a char boundary).
    pub(crate) fn new(text: String, span: Range<usize>) -> Self {
        let span = char_index_from_byte_index(&text, ByteIndex(span.start))
            ..char_index_from_byte_index(&text, ByteIndex(span.end));
        Self { text, span }
    }
}

/// Whether `id` is a command that accepts the author line (Enter / Ctrl+Enter in Author mode):
/// `author.accept` or `author.accept_simplify`.
pub(crate) fn is_accept_command(id: &CommandId) -> bool {
    matches!(id.as_str(), "author.accept" | "author.accept_simplify")
}

/// Draws the error underline: one horizontal line segment in the error colour under the
/// span's characters, just below the text — the positions come from the text edit's output
/// galley (`galley_pos` + `pos_from_cursor`). An empty span (an unexpected end of input) gets
/// a short underline, one space wide.
fn underline_span(
    ui: &mut egui::Ui,
    output: &egui::text_edit::TextEditOutput,
    span: &Range<CharIndex>,
) {
    let galley = &output.galley;
    let from = galley.pos_from_cursor(CCursor::new(span.start));
    let to = galley.pos_from_cursor(CCursor::new(span.end));
    let pos = output.galley_pos;
    let left = pos.x + from.min.x;
    let mut right = pos.x + to.max.x;
    if right <= left {
        // An empty span at the end of the line: underline one space wide.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let space = ui
            .painter()
            .layout_no_wrap(" ".to_owned(), font, egui::Color32::PLACEHOLDER)
            .size()
            .x;
        right = left + space;
    }
    let y = pos.y + from.max.y;
    ui.painter().line_segment(
        [egui::pos2(left, y), egui::pos2(right, y)],
        egui::Stroke::new(UNDERLINE_WIDTH, ui.visuals().error_fg_color),
    );
}

/// The author preview's cached state: the last preview, keyed by the author text, the
/// session's entries revision and settings (what the parse depends on: `#n` references,
/// names, input mode) and the math size, so an unchanged text at the same size is neither
/// re-parsed nor re-laid out.
pub(crate) struct Preview {
    /// The author text this preview was computed from.
    text: String,
    /// The session's entries revision when this preview was computed — it moves on every
    /// entries change, so an edit that keeps the entry count still re-parses.
    entries_revision: u64,
    /// The session's settings when this preview was computed — the parse reads the input
    /// mode and the implicit multiplication precedence from them.
    settings: SessionSettings,
    /// The math size this preview was laid out at, as bits (f32 is not `Eq`) — another zoom
    /// step re-lays the preview out.
    size: u32,
    /// The parse of `text`: the expression, or the error to show — kept, so an unchanged invalid
    /// text is not re-parsed.
    parsed: Result<Expr, ParseError>,
    /// The laid-out preview, laid out once per key through the painter's cache; `None` = the
    /// layout failed (shown as canonical text).
    list: Option<Arc<DisplayList>>,
}

impl Preview {
    /// Parses `author` in `session`'s context and lays the result out through `painter` at its
    /// em size (counted in [`crate::app::AkinoApp::layouts`]), cached under the key
    /// (`author`, `entries_revision`, `settings`, size).
    fn build(
        author: &str,
        entries_revision: u64,
        settings: SessionSettings,
        session: &Session,
        painter: &mut FormulaPainter<'_>,
    ) -> Self {
        let parsed = parse_author(author, session);
        let list = match &parsed {
            Ok(expr) => painter.layout_preview(expr),
            Err(_) => None,
        };
        Self {
            text: author.to_string(),
            entries_revision,
            settings,
            size: painter.size_bits(),
            parsed,
            list,
        }
    }
}

/// Parses the author line's text `author` in the session's context — its settings, the names its
/// definitions introduce and its entries (`#n` references) — like Enter does, so a trailing `=`
/// (the guess form) previews as the expression before it.
pub(crate) fn parse_author(author: &str, session: &Session) -> Result<Expr, ParseError> {
    parse_input(author, &session.parse_context()).map(|input| match input {
        Input::Expr(expr) | Input::Guess(expr) => expr,
    })
}
