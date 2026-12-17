//! The precision form: Session ▸ Precision… (`session.precision`) opens an App form with the
//! session's precision mode and digits; its submit sets them and says the new values on the
//! status line.
//!
//! The fields, in order (name — label — kind):
//! - `precision` — `Precision` — Exact (e) / Mixed (m) / Approximate (a), starting at the
//!   session's mode;
//! - `digits` — `Digits (blank = default)` — an integer text field in
//!   `MIN_DIGITS..=MAX_DIGITS`, blank when the session's `digits` is `None`, else the number.
//!
//! On submit a blank `digits` field means `None` (the surface's own default applies); any other
//! text must be a whole number from 1 to 100 in ASCII digits, else the field gets the error
//! `a whole number from 1 to 100` and the form stays open ([`form::refuse_submit`]). Otherwise the
//! session's `precision` and `digits` are replaced with one
//! [`Session::set_settings`](acas_session::Session::set_settings) call — one undo step, made
//! only when a value differs — the form closes back to the mode it was opened from and the status
//! line says `Precision: <Mode>, <n> digits`, or `Precision: <Mode>, default digits` for a blank
//! field. `form.cancel` closes the form and changes nothing.

use acas_session::{MAX_DIGITS, MIN_DIGITS, Precision};

use crate::effect::Effect;
use crate::form::{self, FieldKind, FormState};
use crate::registry::opt;
use crate::spec::{ArgKind, CommandId, CommandSpec};
use crate::state::AppState;

/// The precision choices, in the form's order: the label shown, the stored value and the option's
/// letter.
const PRECISIONS: [(&str, Precision, char); 3] = [
    ("Exact", Precision::Exact, 'e'),
    ("Mixed", Precision::Mixed, 'm'),
    ("Approximate", Precision::Approximate, 'a'),
];

/// `session.precision`: opens the precision form (see the module docs) — the Precision choice
/// at the session's mode and the Digits field at the session's digits, blank when it is `None`.
pub(crate) fn open(state: &mut AppState) {
    let settings = state.session.settings();
    let options = PRECISIONS
        .iter()
        .map(|(label, _, letter)| opt(label, *letter, None))
        .collect();
    let current = PRECISIONS
        .iter()
        .find(|(_, value, _)| *value == settings.precision)
        .map_or("Exact", |(label, _, _)| label);
    let digits = form::field(
        "digits",
        "Digits (blank = default)",
        FieldKind::Arg(ArgKind::Int {
            default: default_digits(state),
            min: i64::from(MIN_DIGITS),
            max: i64::from(MAX_DIGITS),
        }),
        settings.digits.map_or_else(String::new, |n| n.to_string()),
    );
    form::open_fields(
        state,
        CommandId::new("session.precision"),
        vec![
            form::choice_field("precision", "Precision", options, current),
            digits,
        ],
    );
}

/// `form.submit` of the precision form (see the module docs): the `digits` field is read —
/// blank is `None`, else a whole number in the digits range or its error, the submit refused —
/// and the session's `precision` and `digits` are set with one `set_settings` call when a value
/// differs. The form closes and the status line says the new values.
pub(crate) fn submit(state: &mut AppState, spec: &CommandSpec, mut form: FormState) -> Vec<Effect> {
    let precision = PRECISIONS
        .iter()
        .find(|(label, _, _)| *label == form::field_text(&form, "precision"))
        .map_or(state.session.settings().precision, |(_, value, _)| *value);
    let Some(digits) = digits_value(&mut form) else {
        return form::refuse_submit(state, spec, form);
    };
    let mut settings = state.session.settings().clone();
    let changed = settings.precision != precision || settings.digits != digits;
    settings.precision = precision;
    settings.digits = digits;
    if changed {
        state.session.set_settings(settings);
    }
    let label = PRECISIONS
        .iter()
        .find(|(_, value, _)| *value == precision)
        .map_or("Exact", |(label, _, _)| *label);
    let digits_text = match digits {
        Some(n) => format!("{n} digits"),
        None => "default digits".to_string(),
    };
    form::close(state);
    state.info(format!("Precision: {label}, {digits_text}"));
    Vec::new()
}

/// The `digits` field's value: `Some(None)` when its text is blank (the default), else
/// `Some(Some(n))` for a whole number in `MIN_DIGITS..=MAX_DIGITS` — or `None` with the field's
/// error set (see [`form::parse_whole`]).
fn digits_value(form: &mut FormState) -> Option<Option<u32>> {
    let text = form::field_text(form, "digits");
    if text.is_empty() {
        return Some(None);
    }
    match form::parse_whole(&text, i64::from(MIN_DIGITS), i64::from(MAX_DIGITS)) {
        Ok(value) => Some(u32::try_from(value).ok()),
        Err(message) => {
            set_error(form, "digits", &message);
            None
        }
    }
}

/// The digits a blank `digits` field stands for: the window preference clamped to the session's
/// digits range.
fn default_digits(state: &AppState) -> i64 {
    state
        .prefs
        .approximate_digits
        .clamp(i64::from(MIN_DIGITS), i64::from(MAX_DIGITS))
}

/// Sets the field `name`'s error to `message`.
fn set_error(form: &mut FormState, name: &str, message: &str) {
    if let Some(field) = form.fields.iter_mut().find(|f| f.name == name) {
        field.error = Some(message.to_string());
    }
}
