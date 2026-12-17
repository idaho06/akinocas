//! The radix form: Session ▸ Radix… (`session.radix`) opens an App form with the session's input
//! and output base; its submit sets them and says the new bases on the status line.
//!
//! The fields, in order (name — label — kind):
//! - `radix_in` — `Input base` — an integer text field in `MIN_RADIX..=MAX_RADIX`, starting at
//!   the session's `radix_in`;
//! - `radix_out` — `Output base` — an integer text field in `MIN_RADIX..=MAX_RADIX`, starting at
//!   the session's `radix_out`.
//!
//! On submit each field must be a whole number from 2 to 36 in ASCII digits, else that field
//! gets the error `a whole number from 2 to 36` and the form stays open
//! ([`form::refuse_submit`]). Otherwise the session's `radix_in` and `radix_out` are replaced
//! with one [`Session::set_settings`](acas_session::Session::set_settings) call — one undo
//! step, made only when a base differs — the form closes back to the mode it was opened from
//! and the status line says `Radix: in <in>, out <out>`. `form.cancel` closes the form and
//! changes nothing.

use acas_session::{MAX_RADIX, MIN_RADIX};

use crate::effect::Effect;
use crate::form::{self, FieldKind, FormState};
use crate::spec::{ArgKind, CommandId, CommandSpec};
use crate::state::AppState;

/// `session.radix`: opens the radix form (see the module docs) — the Input base and Output base
/// fields at the session's two bases.
pub(crate) fn open(state: &mut AppState) {
    let settings = state.session.settings();
    let base = |name: &str, label: &str, value: u32| {
        form::field(
            name,
            label,
            FieldKind::Arg(ArgKind::Int {
                default: i64::from(value),
                min: i64::from(MIN_RADIX),
                max: i64::from(MAX_RADIX),
            }),
            value.to_string(),
        )
    };
    form::open_fields(
        state,
        CommandId::new("session.radix"),
        vec![
            base("radix_in", "Input base", settings.radix_in),
            base("radix_out", "Output base", settings.radix_out),
        ],
    );
}

/// `form.submit` of the radix form (see the module docs): each base field is read — a whole
/// number in `MIN_RADIX..=MAX_RADIX` or its error, the submit refused — and the session's two
/// bases are set with one `set_settings` call when a base differs. The form closes and the status
/// line says the new bases.
pub(crate) fn submit(state: &mut AppState, spec: &CommandSpec, mut form: FormState) -> Vec<Effect> {
    let radix_in = base_value(&mut form, "radix_in");
    let radix_out = base_value(&mut form, "radix_out");
    let (Some(radix_in), Some(radix_out)) = (radix_in, radix_out) else {
        return form::refuse_submit(state, spec, form);
    };
    let mut settings = state.session.settings().clone();
    let changed = settings.radix_in != radix_in || settings.radix_out != radix_out;
    settings.radix_in = radix_in;
    settings.radix_out = radix_out;
    if changed {
        state.session.set_settings(settings);
    }
    form::close(state);
    state.info(format!("Radix: in {radix_in}, out {radix_out}"));
    Vec::new()
}

/// The field `name`'s base: `Some(radix)` for a whole number in `MIN_RADIX..=MAX_RADIX`, or
/// `None` with the field's error set (see [`form::parse_whole`]).
fn base_value(form: &mut FormState, name: &str) -> Option<u32> {
    let text = form::field_text(form, name);
    match form::parse_whole(&text, i64::from(MIN_RADIX), i64::from(MAX_RADIX)) {
        Ok(value) => u32::try_from(value).ok(),
        Err(message) => {
            set_error(form, name, &message);
            None
        }
    }
}

/// Sets the field `name`'s error to `message`.
fn set_error(form: &mut FormState, name: &str, message: &str) {
    if let Some(field) = form.fields.iter_mut().find(|f| f.name == name) {
        field.error = Some(message.to_string());
    }
}
