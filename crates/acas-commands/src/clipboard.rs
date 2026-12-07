//! The clipboard commands of P8.5 (ADR 0029 §4; interaction.md §4, Edit menu): Copy as MathML,
//! Copy session as text and Copy plot as image. Copy as text and Copy as LaTeX are older
//! (P6.4, `update.rs`).
//!
//! - `entry.copy_mathml`: [`crate::Effect::CopyText`] of the MathML of the selected part, or of
//!   the highlighted entry (as Copy as text picks it), printed with no highlight
//!   (`print_mathml(expr, None, &MathTheme::default())`); nothing without a highlighted
//!   expression.
//! - `session.copy_text`: [`crate::Effect::CopyText`] of every entry, one line each in display
//!   order joined by `\n` with no trailing newline: an expression's canonical text, a comment's
//!   own text (P). An empty session says `Copy session: the session is empty` instead.
//! - `plot.copy_image`: [`crate::Effect::CopyPlotImage`]; refused with
//!   `Copy plot: nothing to copy` when the plot has no curve, and with
//!   `Copy plot: show the plot pane first` while the pane is hidden.

use acas_expr::print::mathml::MathTheme;
use acas_expr::{print_canonical, print_mathml};
use acas_session::{Body, PanePlace};

use crate::effect::Effect;
use crate::select;
use crate::state::AppState;
use crate::update::highlighted_expr_ref;

/// `entry.copy_mathml`.
pub(crate) fn copy_mathml(state: &AppState) -> Vec<Effect> {
    let Some(expr) = highlighted_expr_ref(state) else {
        return Vec::new();
    };
    vec![Effect::CopyText(print_mathml(
        select::target_expr(expr, state.selection.as_ref()),
        None,
        &MathTheme::default(),
    ))]
}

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
