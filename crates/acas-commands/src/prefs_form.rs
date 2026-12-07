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

use std::ops::RangeInclusive;

use crate::effect::Effect;
use crate::form::{self, FieldKind, FormField, FormState};
use crate::prefs::{
    ANGLE_UNITS, DIGITS_RANGE, DOMAINS, IMPLICIT_MULS, INPUT_MODES, MATH_FONTS, MATH_SIZE_RANGE,
    Preferences, TIME_LIMIT_RANGE,
};
use crate::registry::{choice, opt};
use crate::spec::{ArgKind, ChoiceOption, CommandId, CommandSpec};
use crate::state::AppState;

/// `app.preferences`: opens the preferences form (see the module docs) — one field per
/// preference, in order, each showing the current value: a choice's label, an integer as
/// decimal text.
pub(crate) fn open(state: &mut AppState) {
    let prefs = &state.prefs;
    let defaults = &prefs.session_defaults;
    let fields = vec![
        table_field(
            "input_mode",
            "Input mode",
            INPUT_MODES,
            ['c', 'w'],
            defaults.input_mode,
        ),
        table_field(
            "implicit_mul",
            "Multiplication",
            IMPLICIT_MULS,
            ['n', 't'],
            defaults.implicit_mul,
        ),
        table_field("domain", "Domain", DOMAINS, ['r', 'c'], defaults.domain),
        table_field(
            "angle_unit",
            "Angles",
            ANGLE_UNITS,
            ['r', 'd'],
            defaults.angle_unit,
        ),
        font_field(&prefs.math_font),
        yes_no_field(
            "simplify_first",
            "Simplify before plotting",
            prefs.simplify_first,
        ),
        int_field(
            "approximate_digits",
            "Digits",
            prefs.approximate_digits,
            DIGITS_RANGE,
        ),
        int_field("math_size", "Math size", prefs.math_size, MATH_SIZE_RANGE),
        int_field(
            "time_limit_seconds",
            "Time limit (s)",
            prefs.time_limit_seconds,
            TIME_LIMIT_RANGE,
        ),
    ];
    form::open_fields(state, CommandId::new("app.preferences"), fields);
}

/// `form.submit` of the preferences form (see the module docs): the three integer fields are
/// parsed — each one whose trimmed text is not a whole number in its range gets the error
/// `a whole number from <min> to <max>`, and with any invalid one the submit is refused
/// ([`form::refuse_submit`]: the form stays open with the errors on its fields, the preferences
/// unchanged). Otherwise the preferences are replaced by the form's values — the choices by
/// their labels — with `session_defaults.assumptions` kept as it was, the form closes,
/// `Preferences saved` is said and [`Effect::SavePreferences`] is returned for the app to save
/// and apply them. The session itself does not change (ADR 0019 §4): the session defaults apply
/// to the next New.
pub(crate) fn submit(state: &mut AppState, spec: &CommandSpec, mut form: FormState) -> Vec<Effect> {
    let digits = int_value(&mut form, "approximate_digits");
    let math_size = int_value(&mut form, "math_size");
    let time_limit = int_value(&mut form, "time_limit_seconds");
    let (Some(digits), Some(math_size), Some(time_limit)) = (digits, math_size, time_limit) else {
        return form::refuse_submit(state, spec, form);
    };
    let mut prefs = state.prefs.clone();
    let defaults = &mut prefs.session_defaults;
    apply_choice(&mut defaults.input_mode, &INPUT_MODES, &form, "input_mode");
    apply_choice(
        &mut defaults.implicit_mul,
        &IMPLICIT_MULS,
        &form,
        "implicit_mul",
    );
    apply_choice(&mut defaults.domain, &DOMAINS, &form, "domain");
    apply_choice(&mut defaults.angle_unit, &ANGLE_UNITS, &form, "angle_unit");
    prefs.approximate_digits = digits;
    prefs.math_font = field_text(&form, "math_font");
    prefs.math_size = math_size;
    prefs.time_limit_seconds = time_limit;
    prefs.simplify_first = field_text(&form, "simplify_first") == "Yes";
    state.prefs = prefs.clone();
    form::close(state);
    state.info("Preferences saved");
    vec![Effect::SavePreferences(prefs)]
}

// ---------------------------------------------------------------- the fields

/// One choice field of the form: `name`/`label`, the given `options`, showing `default` (one of
/// their labels).
fn choice_field(name: &str, label: &str, options: Vec<ChoiceOption>, default: &str) -> FormField {
    form::field(
        name,
        label,
        FieldKind::Arg(choice(options, default)),
        default,
    )
}

/// One choice field of the form for the preference table `table` (name, value) pairs, lettered
/// `letters` in order, showing `current`'s label: one option per pair, labelled with the
/// capitalized name (`character` → `Character`) and lettered `letters[i]`.
fn table_field<T: Copy + PartialEq>(
    name: &str,
    label: &str,
    table: [(&'static str, T); 2],
    letters: [char; 2],
    current: T,
) -> FormField {
    let current_label = table_label(&table, current);
    let options = table
        .iter()
        .zip(letters)
        .map(|((n, _), letter)| opt(&capitalized(n), letter, None))
        .collect();
    choice_field(name, label, options, &current_label)
}

/// The `math_font` choice field: one option per [`MATH_FONTS`] entry, lettered `1`, `2`, …, in
/// order, showing `current`.
fn font_field(current: &str) -> FormField {
    let options = MATH_FONTS
        .iter()
        .zip('1'..)
        .map(|(font, letter)| opt(font, letter, None))
        .collect();
    choice_field("math_font", "Math font", options, current)
}

/// The No/Yes choice field `name`/`label` (letters `n`/`y`), showing `on` as Yes/No.
fn yes_no_field(name: &str, label: &str, on: bool) -> FormField {
    let text = if on { "Yes" } else { "No" };
    choice_field(
        name,
        label,
        vec![opt("No", 'n', None), opt("Yes", 'y', None)],
        text,
    )
}

/// One integer field of the form: `name`/`label`, the kind an [`ArgKind::Int`] in `range` with
/// `value` as its default, showing `value` as decimal text.
fn int_field(name: &str, label: &str, value: i64, range: RangeInclusive<i64>) -> FormField {
    form::field(
        name,
        label,
        FieldKind::Arg(ArgKind::Int {
            default: value,
            min: *range.start(),
            max: *range.end(),
        }),
        value.to_string(),
    )
}

// ---------------------------------------------------------------- reading the fields back

/// The trimmed text of the field `name` of `form`, or empty when there is no such field.
fn field_text(form: &FormState, name: &str) -> String {
    form.fields
        .iter()
        .find(|f| f.name == name)
        .map_or_else(String::new, |f| f.text.trim().to_string())
}

/// The integer the field `name` of `form` holds: its trimmed text parsed as `i64` and within its
/// kind's range — `Some(value)` — or `None` with the field's error set to
/// `a whole number from <min> to <max>`, when the field is missing or its text is not a whole
/// number in range.
fn int_value(form: &mut FormState, name: &str) -> Option<i64> {
    let index = form.fields.iter().position(|f| f.name == name)?;
    let field = &mut form.fields[index];
    let FieldKind::Arg(ArgKind::Int { min, max, .. }) = &field.kind else {
        return None;
    };
    let (min, max) = (*min, *max);
    match field.text.trim().parse::<i64>() {
        Ok(value) if (min..=max).contains(&value) => Some(value),
        _ => {
            field.error = Some(format!("a whole number from {min} to {max}"));
            None
        }
    }
}

/// `name` with its first letter capitalized, as the form labels a preference's value:
/// `character` → `Character`.
fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The form label of `value` among `table`'s (name, value) pairs: its capitalized name.
fn table_label<T: Copy + PartialEq>(table: &[(&'static str, T)], value: T) -> String {
    table
        .iter()
        .find(|(_, v)| *v == value)
        .map_or_else(String::new, |(name, _)| capitalized(name))
}

/// The value of the form label `label` among `table`'s (name, value) pairs, or `None` when no
/// name capitalizes to it.
fn table_value<T: Copy + PartialEq>(table: &[(&'static str, T)], label: &str) -> Option<T> {
    table
        .iter()
        .find(|(name, _)| capitalized(name) == label)
        .map(|(_, value)| *value)
}

/// Sets `dest` to the `table` value the form field `name` holds, when it names one.
fn apply_choice<T: Copy + PartialEq>(
    dest: &mut T,
    table: &[(&'static str, T)],
    form: &FormState,
    name: &str,
) {
    if let Some(value) = table_value(table, &field_text(form, name)) {
        *dest = value;
    }
}

/// `app.reset_preferences` (File ▸ Reset preferences; implementation-plan P8.2d): opens a form
/// with one choice field `answer`, labelled `Reset to the defaults`, with `Reset` (r) and
/// `Cancel` (c), `Reset` by default.
pub(crate) fn open_reset(state: &mut AppState) {
    let answer = choice_field(
        "answer",
        "Reset to the defaults",
        vec![opt("Reset", 'r', None), opt("Cancel", 'c', None)],
        "Reset",
    );
    form::open_fields(state, CommandId::new("app.reset_preferences"), vec![answer]);
}

/// `form.submit` of the reset form: `Reset` sets the default preferences, closes the form, says
/// `Preferences reset` and returns [`Effect::SavePreferences`] of the defaults; `Cancel` closes
/// the form and changes nothing. The session itself does not change (ADR 0019 §4).
pub(crate) fn submit_reset(state: &mut AppState, form: &FormState) -> Vec<Effect> {
    let reset = field_text(form, "answer") == "Reset";
    form::close(state);
    if !reset {
        return Vec::new();
    }
    state.prefs = Preferences::default();
    state.info("Preferences reset");
    vec![Effect::SavePreferences(Preferences::default())]
}
