//! The author line (P2.8): the text field in the bottom panel, with the live preview of the
//! current text below it — typeset when it parses, the parse error with its hint when it does
//! not. Per-frame cost (P6.9): the preview is parsed and laid out once per edit, keyed by the
//! author text and the session's entry count.

use std::sync::Arc;

use acas_expr::parser::parse;
use acas_expr::{Expr, ParseError, print_canonical};
use acas_render::DisplayList;
use acas_session::Session;
use eframe::egui;

use crate::app::{AUTHOR_ID, FormulaPainter};
use crate::paint::PaintColors;

/// Draws the author line into `ui`: the single-line text field (full width, focused as
/// `egui::Id::unique(AUTHOR_ID)` in Author mode), and below it the preview of the current text
/// when it is not blank — from `preview`'s cache while the text and the session's entry count
/// are unchanged, re-parsed and re-laid out (through `painter`, so counted) when either changes.
pub(crate) fn show(
    author: &mut String,
    session: &Session,
    preview: &mut Option<Preview>,
    painter: &mut FormulaPainter<'_>,
    ui: &mut egui::Ui,
) {
    ui.add(
        egui::TextEdit::singleline(author)
            .id(egui::Id::unique(AUTHOR_ID))
            .desired_width(f32::INFINITY)
            .hint_text("Enter: append · Esc: cancel"),
    );
    if author.trim().is_empty() {
        return;
    }
    let entries = session.entries().len();
    let stale = match preview.as_ref() {
        Some(cached) => cached.text != *author || cached.entries != entries,
        None => true,
    };
    if stale {
        *preview = Some(Preview::build(author.as_str(), entries, session, painter));
    }
    let Some(cached) = preview.as_ref() else {
        return;
    };
    match (&cached.parsed, &cached.list) {
        (Ok(_), Some(list)) => {
            painter.paint_list_inline(ui, list, PaintColors::from_visuals(ui.visuals()));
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

/// The author preview's cached state (P6.9): the last preview, keyed by the author text and the
/// session's entry count (the `#n` references resolve against it), so an unchanged text is
/// neither re-parsed nor re-laid out.
pub(crate) struct Preview {
    /// The author text this preview was computed from.
    text: String,
    /// The session's entry count when this preview was computed.
    entries: usize,
    /// The parse of `text`: the expression, or the error to show — kept, so an unchanged invalid
    /// text is not re-parsed.
    parsed: Result<Expr, ParseError>,
    /// The laid-out preview, laid out once per key through the painter's cache; `None` = the
    /// layout failed (shown as canonical text).
    list: Option<Arc<DisplayList>>,
}

impl Preview {
    /// Parses `author` in `session`'s context and lays the result out through `painter` (counted
    /// in [`crate::app::AkinoApp::layouts`]).
    fn build(
        author: &str,
        entries: usize,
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
            entries,
            parsed,
            list,
        }
    }
}

/// Parses the author line's text `author` in the session's context: its settings, the names its
/// definitions introduce and its entries (`#n` references).
pub(crate) fn parse_author(author: &str, session: &Session) -> Result<Expr, ParseError> {
    parse(author, &session.parse_context())
}
