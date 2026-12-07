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

use crate::effect::Effect;
use crate::state::AppState;

/// `entry.copy_mathml`.
pub(crate) fn copy_mathml(state: &AppState) -> Vec<Effect> {
    let _ = state;
    todo!("P8.5")
}

/// `session.copy_text`.
pub(crate) fn copy_session(state: &mut AppState) -> Vec<Effect> {
    let _ = state;
    todo!("P8.5")
}

/// `plot.copy_image`.
pub(crate) fn copy_plot(state: &mut AppState) -> Vec<Effect> {
    let _ = state;
    todo!("P8.5")
}
