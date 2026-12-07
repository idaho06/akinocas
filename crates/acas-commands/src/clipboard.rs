//! The clipboard commands of P8.5 (ADR 0029 §4; interaction.md §4, Edit menu): Copy as MathML,
//! Copy session as text and Copy plot as image. Copy as text and Copy as LaTeX are older
//! (P6.4, `update.rs`).
//!
//! - `entry.copy_mathml`: routed in `update.rs` through `copy_entry`, as Copy as text, with the
//!   MathML printer and no highlight.
//! - `session.copy_text`: [`crate::Effect::CopyText`] of every entry, one line each in display
//!   order joined by `\n` with no trailing newline: an expression's canonical text, a comment's
//!   own text (P). An empty session says `Copy session: the session is empty` instead.
//! - `plot.copy_image`: [`crate::Effect::CopyPlotImage`]; refused with
//!   `Copy plot: nothing to copy` when the plot has no curve, and with
//!   `Copy plot: show the plot pane first` while the pane is hidden.

use acas_expr::print_canonical;
use acas_session::{Body, PanePlace};

use crate::effect::Effect;
use crate::state::AppState;

/// `session.copy_text`.
pub(crate) fn copy_session(state: &mut AppState) -> Vec<Effect> {
    if state.session.entries().is_empty() {
        state.error("Copy session: the session is empty");
        return Vec::new();
    }
    let lines: Vec<String> = state
        .session
        .entries()
        .iter()
        .map(|entry| match &entry.body {
            Body::Expr(expr) => print_canonical(expr),
            Body::Comment(text) => text.clone(),
        })
        .collect();
    vec![Effect::CopyText(lines.join("\n"))]
}

/// `plot.copy_image`.
pub(crate) fn copy_plot(state: &mut AppState) -> Vec<Effect> {
    if state.session.curves().is_empty() {
        state.error("Copy plot: nothing to copy");
        return Vec::new();
    }
    if state.session.pane() == PanePlace::Hidden {
        state.error("Copy plot: show the plot pane first");
        return Vec::new();
    }
    vec![Effect::CopyPlotImage]
}
