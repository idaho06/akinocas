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
            default: i64::from(state.prefs.default_digits()),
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
    let digits = if form::field_text(&form, "digits").is_empty() {
        Some(None)
    } else {
        form::whole_field(
            state.lang(),
            &mut form,
            "digits",
            i64::from(MIN_DIGITS),
            i64::from(MAX_DIGITS),
        )
        .map(Some)
    };
    let Some(digits) = digits else {
        return form::refuse_submit(state, spec, form);
    };
    let mut settings = state.session.settings().clone();
    settings.precision = precision;
    settings.digits = digits;
    state.commit_settings(settings);
    let label = PRECISIONS
        .iter()
        .find(|(_, value, _)| *value == precision)
        .map_or("Exact", |(label, _, _)| *label);
    let shown = state.tr(&format!("choice-{}", label.to_lowercase()), label);
    let digits_text = match digits {
        Some(n) => acas_i18n::format_count_or(
            state.lang(),
            "msg-digits",
            usize::try_from(n).unwrap_or(usize::MAX),
            &[],
            &format!("{n} digits"),
        ),
        None => state.tr("msg-default-digits", "default digits"),
    };
    form::close(state);
    state.info(state.trf(
        "msg-precision",
        &[("precision", &shown), ("digits", &digits_text)],
        &format!("Precision: {label}, {digits_text}"),
    ));
    Vec::new()
}
