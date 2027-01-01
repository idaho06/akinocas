//! The preferences form: File ▸ Preferences…
//! (`app.preferences`) opens an App form with the current preferences; its submit sets
//! [`crate::AppState::prefs`] and asks the app to save and apply them.
//!
//! The fields, in order (name — label — kind):
//! - `input_mode` — `Input mode` — Character (c) / Word (w);
//! - `implicit_mul` — `Multiplication` — Normal (n) / Tight (t);
//! - `domain` — `Domain` — Real (r) / Complex (c);
//! - `angle_unit` — `Angles` — Radian (r) / Degree (d);
//! - `math_font` — `Math font` — one option per [`crate::prefs::MATH_FONTS`], letters `1`, `2`, …;
//! - `theme` — `Theme` — System (s) / Light (l) / Dark (d);
//! - `language` — `Language` — Auto (a) / English US (e) / Spanish ES (s);
//! - `simplify_first` — `Simplify before plotting` — No (n) / Yes (y);
//! - `evaluation_order` — `Evaluation order` — Whole (w) / Innermost first (i);
//! - `copy_format` — `Default copy entry format` — LaTeX (l) / MathML (m) / Text (t) /
//!   LibreOffice formula (o);
//! - `approximate_digits` — `Digits` — an integer in [`crate::prefs::DIGITS_RANGE`];
//! - `math_size` — `Math size` — an integer in [`crate::prefs::MATH_SIZE_RANGE`];
//! - `time_limit_seconds` — `Time limit (s)` — an integer in
//!   [`crate::prefs::TIME_LIMIT_RANGE`].
//!
//! Each field starts at the current preference. On submit an integer field that is not a
//! whole number in its range gets the error `a whole number from <min> to <max>` and the form
//! stays open; otherwise the preferences are replaced, the form closes, `Preferences saved` is
//! said and [`crate::Effect::SavePreferences`] is returned. The session itself does not change
//!: the session defaults apply to the next New.

use acas_i18n::Lang;
use std::ops::RangeInclusive;

use acas_expr::names::capitalize_first;

use crate::effect::Effect;
use crate::form::{self, FieldKind, FormField, FormState};
use crate::prefs::{
    ANGLE_UNITS, CopyFormat, DIGITS_RANGE, DOMAINS, EVAL_ORDERS, IMPLICIT_MULS, INPUT_MODES,
    LanguagePref, MATH_FONTS, MATH_SIZE_RANGE, Preferences, THEMES, TIME_LIMIT_RANGE, name_of,
};
use crate::registry::opt;
use crate::spec::{ArgKind, CommandId, CommandSpec};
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
        table_field("theme", "Theme", THEMES, ['s', 'l', 'd'], prefs.theme),
        table_field(
            "language",
            "Language",
            LANGUAGE_LABELS,
            ['a', 'e', 's'],
            prefs.language,
        ),
        form::yes_no_field(
            "simplify_first",
            "Simplify before plotting",
            prefs.simplify_first,
        ),
        table_field(
            "evaluation_order",
            "Evaluation order",
            EVAL_ORDERS,
            ['w', 'i'],
            prefs.evaluation_order,
        ),
        table_field(
            "copy_format",
            "Default copy entry format",
            COPY_FORMAT_LABELS,
            ['l', 'm', 't', 'o'],
            prefs.copy_format,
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
/// and apply them. The session itself does not change: the session defaults apply
/// to the next New.
pub(crate) fn submit(state: &mut AppState, spec: &CommandSpec, mut form: FormState) -> Vec<Effect> {
    let lang = state.lang();
    let digits = int_value(lang, &mut form, "approximate_digits");
    let math_size = int_value(lang, &mut form, "math_size");
    let time_limit = int_value(lang, &mut form, "time_limit_seconds");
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
    prefs.math_font = form::field_text(&form, "math_font");
    apply_choice(&mut prefs.theme, &THEMES, &form, "theme");
    apply_choice(&mut prefs.language, &LANGUAGE_LABELS, &form, "language");
    prefs.math_size = math_size;
    prefs.time_limit_seconds = time_limit;
    apply_choice(
        &mut prefs.evaluation_order,
        &EVAL_ORDERS,
        &form,
        "evaluation_order",
    );
    prefs.simplify_first = form::field_text(&form, "simplify_first") == "Yes";
    apply_choice(
        &mut prefs.copy_format,
        &COPY_FORMAT_LABELS,
        &form,
        "copy_format",
    );
    state.prefs = prefs.clone();
    form::close(state);
    state.info(state.tr("msg-prefs-saved", "Preferences saved"));
    vec![Effect::SavePreferences(prefs)]
}

// ---------------------------------------------------------------- the fields

/// One choice field of the form for the preference table `table`'s (name, value) pairs, lettered
/// `letters` in order, showing `current`'s label: one option per pair, labelled with the
/// capitalized name (`character` → `Character`) and lettered `letters[i]`.
fn table_field<T: Copy + PartialEq, const N: usize>(
    name: &str,
    label: &str,
    table: [(&'static str, T); N],
    letters: [char; N],
    current: T,
) -> FormField {
    let current_label = table_label(&table, current);
    let options = table
        .iter()
        .zip(letters)
        .map(|((n, _), letter)| opt(&label_of(n), letter, None))
        .collect();
    form::choice_field(name, label, options, &current_label)
}

/// The `math_font` choice field: one option per [`MATH_FONTS`] entry, lettered `1`, `2`, …, in
/// order, showing `current`.
fn font_field(current: &str) -> FormField {
    let options = MATH_FONTS
        .iter()
        .zip('1'..)
        .map(|(font, letter)| opt(font, letter, None))
        .collect();
    form::choice_field("math_font", "Math font", options, current)
}

/// The `language` options as (label, value) pairs, in the form's order. The labels are
/// explicit — the preferences file's spellings (`en-US`) do not capitalize to them — and
/// already capitalized, without `_`, so the capitalization `table_field` and `apply_choice`
/// apply leaves them unchanged: both helpers serve this table as it is.
const LANGUAGE_LABELS: [(&str, LanguagePref); 3] = [
    ("Auto", LanguagePref::Auto),
    ("English US", LanguagePref::EnUs),
    ("Spanish ES", LanguagePref::EsEs),
];

/// The `copy_format` options as (label, value) pairs, in the form's order:
/// explicit, as [`LANGUAGE_LABELS`] are, since capitalizing `mathml` does not give `MathML`.
const COPY_FORMAT_LABELS: [(&str, CopyFormat); 4] = [
    ("LaTeX", CopyFormat::Latex),
    ("MathML", CopyFormat::MathMl),
    ("Text", CopyFormat::Text),
    ("LibreOffice formula", CopyFormat::LibreOffice),
];

/// One integer field of the form: `name`/`label`, the kind an [`ArgKind::Int`] in `range` with
/// `value` as its default, showing `value` as decimal text.
fn int_field(name: &str, label: &str, value: i64, range: RangeInclusive<i64>) -> FormField {
    form::int_field(name, label, value, *range.start(), *range.end())
}

// ---------------------------------------------------------------- reading the fields back

/// The integer the field `name` of `form` holds: its trimmed text parsed as `i64` and within its
/// kind's range — `Some(value)` — or `None` with the field's error set to
/// `a whole number from <min> to <max>`, when the field is missing or its text is not a whole
/// number in range.
fn int_value(lang: Lang, form: &mut FormState, name: &str) -> Option<i64> {
    let index = form.fields.iter().position(|f| f.name == name)?;
    let field = &mut form.fields[index];
    let FieldKind::Arg(ArgKind::Int { min, max, .. }) = &field.kind else {
        return None;
    };
    let (min, max) = (*min, *max);
    match form::parse_int(lang, &field.text, min, max) {
        Ok(value) => Some(value),
        Err(message) => {
            field.error = Some(message);
            None
        }
    }
}

/// The form label of a table name: capitalized, with each `_` shown as a space
/// (`innermost_first` → `Innermost first`).
fn label_of(name: &str) -> String {
    capitalize_first(&name.replace('_', " "))
}

/// The form label of `value` among `table`'s (name, value) pairs: its capitalized name.
fn table_label<T: Copy + PartialEq>(table: &[(&'static str, T)], value: T) -> String {
    label_of(name_of(table, value))
}

/// The value of the form label `label` among `table`'s (name, value) pairs, or `None` when no
/// name capitalizes to it.
fn table_value<T: Copy + PartialEq>(table: &[(&'static str, T)], label: &str) -> Option<T> {
    table
        .iter()
        .find(|(name, _)| label_of(name) == label)
        .map(|(_, value)| *value)
}

/// Sets `dest` to the `table` value the form field `name` holds, when it names one.
fn apply_choice<T: Copy + PartialEq>(
    dest: &mut T,
    table: &[(&'static str, T)],
    form: &FormState,
    name: &str,
) {
    if let Some(value) = table_value(table, &form::field_text(form, name)) {
        *dest = value;
    }
}

/// `app.reset_preferences`: opens a form
/// with one choice field `answer`, labelled `Reset to the defaults`, with `Reset` (r) and
/// `Cancel` (c), `Reset` by default.
pub(crate) fn open_reset(state: &mut AppState) {
    let answer = form::choice_field(
        "answer",
        "Reset to the defaults",
        vec![opt("Reset", 'r', None), opt("Cancel", 'c', None)],
        "Reset",
    );
    form::open_fields(state, CommandId::new("app.reset_preferences"), vec![answer]);
}

/// `form.submit` of the reset form: `Reset` sets the default preferences, closes the form, says
/// `Preferences reset` and returns [`Effect::SavePreferences`] of the defaults; `Cancel` closes
/// the form and changes nothing. The session itself does not change.
pub(crate) fn submit_reset(state: &mut AppState, form: &FormState) -> Vec<Effect> {
    let reset = form::field_text(form, "answer") == "Reset";
    form::close(state);
    if !reset {
        return Vec::new();
    }
    state.prefs = Preferences::default();
    state.info(state.tr("msg-prefs-reset", "Preferences reset"));
    vec![Effect::SavePreferences(Preferences::default())]
}
