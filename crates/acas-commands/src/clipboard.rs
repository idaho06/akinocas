//! The clipboard commands: Copy as MathML, Copy as LibreOffice formula, Copy session as text
//! and Copy plot as image.
//!
//! - `entry.copy_mathml`: routed through `copy_entry`, as Copy as text, with the
//!   MathML printer and no highlight.
//! - `entry.copy_starmath`: routed through `copy_entry` likewise, with the StarMath printer
//!   for LibreOffice Math and no comment form, so a comment is refused by the command's
//!   applicability.
//! - `session.copy_text`: [`crate::Effect::CopyText`] of every entry, one line each in display
//!   order joined by `\n` with no trailing newline: an expression's canonical text, a comment's
//!   text as typed ([`comment_typed`]), its links shown as the entries' current positions. An
//!   empty session says `Copy session: the session is empty` instead.
//! - `plot.copy_image`: [`crate::Effect::CopyPlotImage`]; refused with
//!   `Copy plot: nothing to copy` when the plot has no curve, and with
//!   `Copy plot: show the plot pane first` while the pane is hidden.

use acas_expr::print_canonical;
use acas_session::{Body, PanePlace, comment_typed};

use crate::effect::Effect;
use crate::state::AppState;

/// `session.copy_text`.
pub(crate) fn copy_session(state: &mut AppState) -> Vec<Effect> {
    if state.session.entries().is_empty() {
        state.error(state.tr(
            "msg-copy-session-empty",
            "Copy session: the session is empty",
        ));
        return Vec::new();
    }
    let lines: Vec<String> = state
        .session
        .entries()
        .iter()
        .map(|entry| match &entry.body {
            Body::Expr(expr) => print_canonical(expr),
            Body::Comment(text) => comment_typed(text, &state.session),
        })
        .collect();
    vec![Effect::CopyText(lines.join("\n"))]
}

/// `plot.copy_image`.
pub(crate) fn copy_plot(state: &mut AppState) -> Vec<Effect> {
    if state.session.curves().is_empty() {
        state.error(state.tr("msg-copy-plot-nothing", "Copy plot: nothing to copy"));
        return Vec::new();
    }
    if state.session.pane() == PanePlace::Hidden {
        state.error(state.tr(
            "msg-copy-plot-hidden",
            "Copy plot: show the plot pane first",
        ));
        return Vec::new();
    }
    vec![Effect::CopyPlotImage]
}
