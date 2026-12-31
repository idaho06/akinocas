//! The author line: the text field in the bottom panel, with the live preview of the
//! current text below it. A comment line (see [`comment_line`]) previews as its formatted
//! markup — the text runs in their faces and sizes, the links as the entries' current
//! position labels —, an empty comment as nothing, and a link to a missing entry as the
//! error with its hint; any other line previews typeset when it parses, the parse error
//! with its hint when it does not, and a parsed line's [`diagnose`] warnings and product
//! warning under the preview in the warning colour. A call of a function a library topic
//! defines and the session does not have shows the library hint in the warning colour too,
//! and a call of several arguments whose name is no function shows its definition offer —
//! under the preview when the line parses, under the parse error when it does not. Error
//! display: a
//! failed accept underlines the error span in the error colour (see [`ErrorMark`]).
//! Per-frame cost: the text is classified, parsed and diagnosed once per edit, keyed by the
//! author text, the session's entries revision and settings and the math size; a comment's
//! layout job is built from the cached markup each frame, since its wrap width and colours
//! come from the ui.
//!
//! The field's hint ([`hint`]: `Enter: append · Esc: cancel`, or `Enter: replace · Esc: cancel`
//! while the line edits a comment, in the interface language) is set only while the mode is
//! Author, and a click on the field is reported to the caller (see [`Output`]), which
//! enters Author mode from it.

use std::ops::Range;
use std::sync::Arc;

use acas_commands::CommandId;
use acas_commands::localize;
use acas_expr::parser::{Input, parse_input};
use acas_expr::{Expr, ParseError, diagnose, print_canonical};
use acas_i18n::Lang;
use acas_render::DisplayList;
use acas_session::{CommentDoc, Session, SessionSettings, comment_line, parse_comment};
use eframe::egui;
use egui::text::{ByteIndex, CCursor, CharIndex};
use egui::text_selection::text_cursor_state::char_index_from_byte_index;

use crate::app::{FormulaPainter, author_id};
use crate::comment_layout::{CommentColors, comment_layout};
use crate::paint::PaintColors;

/// The stroke width of the error underline, in points.
const UNDERLINE_WIDTH: f32 = 1.5;

/// The author line's hint text in `lang`: `Enter: replace · Esc: cancel` while the line edits
/// a comment, `Enter: append · Esc: cancel` otherwise — the `app-author-replace` and
/// `app-author-append` messages, with the English text as the fallback.
pub(crate) fn hint(lang: Lang, editing: bool) -> String {
    if editing {
        acas_i18n::text_or(lang, "app-author-replace", "Enter: replace · Esc: cancel")
    } else {
        acas_i18n::text_or(lang, "app-author-append", "Enter: append · Esc: cancel")
    }
}

/// The author line's fixed texts in the interface language: the field's hint and its
/// accessible name.
pub(crate) struct Texts {
    /// The language of the preview's errors and warnings.
    lang: Lang,
    /// The field's hint text in Author mode, `None` outside — the hint shows only there.
    hint: Option<String>,
    /// The field's accessible name, set in every mode.
    label: String,
}

impl Texts {
    /// The texts in `lang`: the hint while `in_author_mode`, [`hint`] picking its wording from
    /// `editing`, and the `app-author-line` message as the accessible name.
    pub(crate) fn new(lang: Lang, in_author_mode: bool, editing: bool) -> Self {
        Self {
            lang,
            hint: in_author_mode.then(|| hint(lang, editing)),
            label: acas_i18n::text_or(lang, "app-author-line", "Author line"),
        }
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
/// set, and below it the preview of the current text when it is not blank — a comment line
/// as its formatted markup (nothing for an empty comment, the error for a missing link), any
/// other line typeset when it parses, the parse error with its hint when it does not, and a
/// parsed line's [`diagnose`] warnings under the preview in the warning colour. The library
/// hint of a call of a function a library topic defines shows in the warning colour too —
/// under the preview when the line parses, under the parse error when it does not. The
/// preview comes from `preview`'s cache while the text, the session's entries revision and
/// settings and the math size are unchanged, re-classified, re-parsed and re-diagnosed when
/// any changes: an expression is laid out through `painter` (so counted), a comment's job is
/// built each frame from the cached markup, as its wrap width and colours come from the ui.
///
/// The text field edits a copy of `author`: the edited text and the click are returned in the
/// [`Output`], for the caller to dispatch as `Action::AuthorEdit` after the panels and to
/// enter Author mode from, so the author line changes only through `update()`, as the
/// palette's query does. `texts` are the field's fixed texts in the interface language (see
/// [`Texts`]).
pub(crate) fn show(
    author: &str,
    session: &Session,
    texts: Texts,
    preview: &mut Option<Preview>,
    mark: &mut Option<ErrorMark>,
    painter: &mut FormulaPainter<'_>,
    ui: &mut egui::Ui,
) -> Output {
    let Texts { lang, hint, label } = texts;
    let mut text = author.to_string();
    let mut field = egui::TextEdit::singleline(&mut text)
        .id(author_id())
        .desired_width(f32::INFINITY);
    if let Some(hint) = hint {
        field = field.hint_text(hint);
    }
    let output = field.show(ui);
    // The field keeps an accessible name in the accessibility tree in every mode: outside
    // Author mode the hint is not painted, and in Author mode the name accompanies the
    // hint's placeholder.
    ui.ctx().accesskit_node_builder(author_id(), |builder| {
        builder.set_label(label);
    });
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
                || cached.lang != lang
                || cached.entries_revision != entries_revision
                || cached.settings != *session.settings()
                || cached.size != painter.size_bits()
        }) {
            *preview = Some(Preview::build(
                &text,
                lang,
                entries_revision,
                session.settings().clone(),
                session,
                painter,
            ));
        }
        if let Some(cached) = preview.as_ref() {
            match &cached.content {
                PreviewContent::Expr {
                    parsed,
                    list,
                    diagnostics,
                    hint,
                } => {
                    match (parsed, list) {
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
                            show_error(ui, lang, err);
                        }
                    }
                    // The warnings show under the preview only when the line parsed — a parse
                    // error shows its own message instead.
                    if parsed.is_ok() {
                        for diagnostic in diagnostics {
                            warn_label(ui, diagnostic);
                        }
                    }
                    // The call hint shows under the preview when the line parses and under
                    // the parse error when it does not.
                    if let Some(hint) = hint {
                        warn_label(ui, hint);
                    }
                }
                PreviewContent::Comment(doc) => {
                    let job = comment_layout(
                        doc,
                        session,
                        egui::TextStyle::Body.resolve(ui.style()).size,
                        CommentColors {
                            ink: ui.visuals().text_color(),
                            link: ui.visuals().hyperlink_color,
                            dim: ui.visuals().weak_text_color(),
                        },
                        ui.available_width(),
                    )
                    .job;
                    ui.label(job);
                }
                PreviewContent::EmptyComment => {}
                PreviewContent::CommentError(err) => show_error(ui, lang, err),
            }
        }
    }
    Output {
        edit: output.response.changed().then_some(text),
        clicked: output.response.clicked(),
    }
}

/// Shows a failed line's error as the preview: the error's message and its hint, if it has
/// one — what an expression that does not parse and a comment with a missing link preview as.
fn show_error(ui: &mut egui::Ui, lang: Lang, error: &ParseError) {
    ui.label(localize::parse_kind(lang, &error.kind));
    if let Some(hint) = &error.hint {
        ui.label(localize::hint(lang, hint));
    }
}

/// Shows a warning text under the preview in the warning colour.
fn warn_label(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(ui.visuals().warn_fg_color));
}

/// The author line's error mark: the text and the error span of the last accept
/// (`author.accept` / `author.accept_simplify`) that left the line in Author mode because it
/// did not parse or, for a comment, linked a missing entry. While the author text still
/// equals `text`, [`show`] underlines `span` in the error colour; any edit of the text drops
/// the mark.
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
/// session's entries revision and settings (what the classification, the parse and the
/// diagnosis depend on: `#n` references, names, input mode) and the math size, so an
/// unchanged text at the same size is neither re-classified, re-parsed nor re-diagnosed.
pub(crate) struct Preview {
    /// The author text this preview was computed from.
    text: String,
    /// The language its warnings are written in.
    lang: Lang,
    /// The session's entries revision when this preview was computed — it moves on every
    /// entries change, so an edit that keeps the entry count still re-parses.
    entries_revision: u64,
    /// The session's settings when this preview was computed — the parse reads the input
    /// mode and the implicit multiplication precedence from them.
    settings: SessionSettings,
    /// The math size this preview was laid out at, as bits (f32 is not `Eq`) — another zoom
    /// step re-lays the preview out.
    size: u32,
    /// What the text previews as, classified and parsed once per key.
    content: PreviewContent,
}

/// What the author text previews as — [`Preview`] caches it per key, so an unchanged text is
/// neither re-classified nor re-parsed: an expression line's parse and laid-out formula, or a
/// comment line's parsed markup.
enum PreviewContent {
    /// An expression line: the parse of the text, its laid-out formula, the warnings
    /// [`diagnose`] and the product warning have for it, and the hint of its unknown calls.
    Expr {
        /// The expression, or the error to show — kept, so an unchanged invalid text is not
        /// re-parsed.
        parsed: Result<Expr, ParseError>,
        /// The laid-out preview, laid out once per key through the painter's cache; `None` =
        /// the parse failed or the layout did (shown as canonical text).
        list: Option<Arc<DisplayList>>,
        /// The warnings about the text as their message texts, shown under the preview in the
        /// warning colour when the parse succeeded; empty for a parse error.
        diagnostics: Vec<String>,
        /// The hint of the text's unknown calls — the library hint and the definition offer —
        /// shown in the warning colour under the preview when the line parses and under the
        /// parse error when it does not; `None` when no call warns.
        hint: Option<String>,
    },
    /// A comment line: the parsed markup, laid out through [`comment_layout`] each frame — its
    /// wrap width and colours come from the ui, which the cache key does not cover.
    Comment(CommentDoc),
    /// An empty comment: nothing to preview.
    EmptyComment,
    /// A comment line with a link to a missing entry: the error, shown like a parse error — no
    /// raw text is previewed.
    CommentError(ParseError),
}

impl Preview {
    /// Classifies `author` in `session`'s context (see [`comment_line`]), parses it and
    /// diagnoses it once, cached under the key (`author`, `entries_revision`, `settings`,
    /// size): a comment line previews as its parsed markup — nothing when it is empty, the
    /// link error when a link points at a missing entry —, any other line as its expression
    /// parse, laid out through `painter` at its em size (counted in
    /// [`crate::app::AkinoApp::layouts`]), with its [`diagnose`] warnings and the product
    /// warning when it parses and its call hint either way.
    fn build(
        author: &str,
        lang: Lang,
        entries_revision: u64,
        settings: SessionSettings,
        session: &Session,
        painter: &mut FormulaPainter<'_>,
    ) -> Self {
        let content = match comment_line(author, session) {
            Some(Ok(stored)) if stored.is_empty() => PreviewContent::EmptyComment,
            Some(Ok(stored)) => PreviewContent::Comment(parse_comment(&stored)),
            Some(Err(error)) => PreviewContent::CommentError(error),
            None => {
                let parsed = parse_author(author, session);
                let list = match &parsed {
                    Ok(expr) => painter.layout_preview(expr),
                    Err(_) => None,
                };
                let ctx = session.parse_context();
                // The warnings are diagnosed only for a line that parses: a parse error shows
                // its own message instead. The hint about the unknown calls shows either way.
                let calls = acas_commands::library::call_warnings_in(lang, &ctx, author, None);
                let diagnostics: Vec<String> = match &parsed {
                    Ok(_) => diagnose(author, &ctx)
                        .iter()
                        .map(|d| localize::diagnostic(lang, &d.kind))
                        .chain(calls.product)
                        .collect(),
                    Err(_) => Vec::new(),
                };
                let hint = (!calls.hint.is_empty()).then(|| calls.hint.join("; "));
                PreviewContent::Expr {
                    parsed,
                    list,
                    diagnostics,
                    hint,
                }
            }
        };
        Self {
            text: author.to_string(),
            lang,
            entries_revision,
            settings,
            size: painter.size_bits(),
            content,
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
