//! The preferences form (implementation-plan P8.2c; ADR 0029 §9–§10): File ▸ Preferences…
//! (`app.preferences`) opens an App form with the current preferences; its submit sets
//! [`crate::AppState::prefs`] and asks the app to save and apply them.
//!
//! The fields, in order (name — label — kind):
//! - `input_mode` — `Input mode` — Character (c) / Word (w);
//! - `implicit_mul` — `Multiplication` — Normal (n) / Tight (t);
//! - `domain` — `Domain` — Real (r) / Complex (c);
//! - `angle_unit` — `Angles` — Radian (r) / Degree (d);
//! - `math_font` — `Math font` — one option per [`crate::prefs::MATH_FONTS`], letters `1`, `2`, …;
//! - `simplify_first` — `Simplify before plotting` — No (n) / Yes (y);
//! - `approximate_digits` — `Digits` — an integer in [`crate::prefs::DIGITS_RANGE`];
//! - `math_size` — `Math size` — an integer in [`crate::prefs::MATH_SIZE_RANGE`];
//! - `time_limit_seconds` — `Time limit (s)` — an integer in
//!   [`crate::prefs::TIME_LIMIT_RANGE`].
//!
//! Each field starts at the current preference. On submit an integer field that is not a
//! whole number in its range gets the error `a whole number from <min> to <max>` and the form
//! stays open; otherwise the preferences are replaced, the form closes, `Preferences saved` is
//! said and [`crate::Effect::SavePreferences`] is returned. The session itself does not change
//! (ADR 0019 §4): the session defaults apply to the next New.

use crate::effect::Effect;
use crate::form::FormState;
use crate::spec::CommandSpec;
use crate::state::AppState;

/// `app.preferences`: opens the preferences form.
pub(crate) fn open(state: &mut AppState) {
    let _ = state;
    todo!("P8.2c")
}

/// `form.submit` of the preferences form.
pub(crate) fn submit(state: &mut AppState, spec: &CommandSpec, form: FormState) -> Vec<Effect> {
    let _ = (state, spec, form);
    todo!("P8.2c")
}
