//! The typeset output style: the [`NumberStyle`] a session's LaTeX, MathML and window
//! formulas write numbers in.

use acas_expr::NumberStyle;
use acas_session::SessionSettings;

/// The [`NumberStyle`] of a session's typeset forms: the session's output radix and its
/// `digits`, or `default_digits` when the session does not say — the surface's own default
/// (the Approximate form's digits in the app, 6 in an exported document).
pub fn display_style(settings: &SessionSettings, default_digits: u32) -> NumberStyle {
    NumberStyle::new(
        settings.radix_out,
        settings.digits.unwrap_or(default_digits),
    )
}
