//! The author line (P2.8): the text field in the bottom panel, with the live preview of the
//! current text below it — typeset when it parses, the parse error with its hint when it does
//! not.

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, ParseError};
use acas_session::Session;
use eframe::egui;

use crate::app::{AUTHOR_ID, FormulaPainter};

/// Draws the author line into `ui`: the single-line text field (full width, focused as
/// `egui::Id::unique(AUTHOR_ID)` in Author mode), and below it the preview of the current text
/// when it is not blank.
pub(crate) fn show(
    author: &mut String,
    session: &Session,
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
    match parse_author(author, session) {
        Ok(expr) => painter.paint_expr(ui, &expr),
        Err(err) => {
            ui.label(err.kind.to_string());
            if let Some(hint) = err.hint {
                ui.label(hint.to_string());
            }
        }
    }
}

/// Parses the author line's text `author` against the session's entries (`#n` references).
pub(crate) fn parse_author(author: &str, session: &Session) -> Result<Expr, ParseError> {
    let context = ParseContext {
        entries: session.parse_entries(),
        ..Default::default()
    };
    parse(author, &context)
}
