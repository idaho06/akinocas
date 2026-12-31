//! A command's argument form: every math command opens one instead of running at once — the first
//! field is the expression (`#n`, another `#k`, or a typed expression), then one field per
//! argument with its default. `Tab`/`Shift+Tab` move the focus (wrapping around), a choice
//! field's shown option letter ([`shown_option`]) picks it and moves on — on the last field
//! the letter submits the form at once, `Esc` closes the form back to the mode it was opened
//! from, and `Enter` submits it (see [`submit`](fn@crate::update)). A `Bindings` argument
//! (Substitute) is expanded when the form opens into one field per free variable of the target,
//! or one `value` field for a selected part. This module holds the form's state
//! and its pure rules; the opening and submitting live with the other commands in
//! [`crate::update()`].

use std::collections::BTreeMap;
use std::path::PathBuf;

use acas_expr::build::sym;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Path, free_variables, print_canonical};
use acas_i18n::{Lang, slug};
use acas_session::{ArgValue, EntryId};

use crate::args::default_args;
use crate::effect::Effect;
use crate::localize;
use crate::select;
use crate::spec::{ArgKind, ChoiceOption, CommandId, CommandSpec, Mode};
use crate::state::AppState;
use crate::update::{enter_mode, highlighted_expr_ref, leave_mode};

/// A read file that is not opened until the question about its unreadable parts is answered.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UnreadFile {
    pub(crate) path: PathBuf,
    /// The file's text, loaded again with the answer's policy.
    pub(crate) text: String,
    /// The session's revision when the question was asked.
    pub(crate) revision: u64,
}

/// The open form: the command it runs, the lines it shows and its fields; `focus` is an index
/// into `fields`.
#[derive(Clone, Debug, PartialEq)]
pub struct FormState {
    /// The command the form runs on submit.
    pub command: CommandId,
    /// Lines shown above the fields: what a form's question is about; empty for most forms.
    pub notes: Vec<String>,
    /// The fields, in order: the expression first, then one per argument.
    pub fields: Vec<FormField>,
    /// The focused field's index into `fields`.
    pub focus: usize,
    /// What the question about unreadable parts keeps of the read file; `None` for every
    /// other form. It is held here so that it goes when the form goes.
    pub(crate) unreadable: Option<UnreadFile>,
}

/// One field of a [`FormState`]: its name (the expression field's is `expression`, an
/// argument field's is the argument's provenance key), its label, kind, the text being edited
/// and the error a submit set on it, if any.
#[derive(Clone, Debug, PartialEq)]
pub struct FormField {
    /// The field's name: `expression`, or the argument's name (`var`, `digits`, …).
    pub name: String,
    /// The label in English; what is shown next to the field is [`shown_label`] of it.
    pub label: String,
    /// The kind of field.
    pub kind: FieldKind,
    /// The text being edited.
    pub text: String,
    /// The error the last submit set on this field, cleared by the next edit.
    pub error: Option<String>,
    /// Whether the field takes edits and the focus; a disabled field is shown greyed, keeps
    /// its text and is skipped by `form.next` / `form.prev`.
    pub enabled: bool,
}

/// The kind of a [`FormField`]: the expression the command runs on, or one argument carrying
/// the argument's [`ArgKind`].
#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    /// The first field: the expression the command runs on — `#n` of the highlighted entry,
    /// another `#k`, or a typed expression.
    Target,
    /// An argument field.
    Arg(ArgKind),
}

/// What a submitted form's expression field (field 0) resolves to: the command's target,
/// with what the results record.
#[derive(Clone, Debug)]
pub(crate) enum FormTarget {
    /// Left as it is — blank, or `#n` of the highlighted entry: the highlighted entry `source`
    /// with its whole expression `expr` (`None` for a comment, or nothing highlighted) and the
    /// selected part `selection` of it the command runs on in Select mode, recorded with the
    /// results; `None` for the whole entry.
    Highlighted {
        /// The highlighted entry, if any.
        source: Option<EntryId>,
        /// The highlighted entry's whole expression, when it has one.
        expr: Option<Expr>,
        /// The selected part of the entry the command runs on, recorded with the results.
        selection: Option<Path>,
    },
    /// `#k`: the whole entry at position `k` — never primed; `expr` is `None` for a comment.
    Entry {
        /// The entry at position `k`.
        source: EntryId,
        /// The entry's expression, when it has one.
        expr: Option<Expr>,
    },
    /// A typed expression: no entry of its own, recorded as the argument `target` so
    /// `entry.reevaluate` can replay it.
    Typed(Expr),
}

impl FormTarget {
    /// The expression the command runs on — the selected part in Select mode — when the target
    /// has one (a comment, or nothing highlighted, has none).
    pub(crate) fn expr(&self) -> Option<&Expr> {
        match self {
            FormTarget::Highlighted {
                expr, selection, ..
            } => {
                let whole = expr.as_ref()?;
                Some(select::target_expr(whole, selection.as_ref()))
            }
            FormTarget::Entry { expr, .. } => expr.as_ref(),
            FormTarget::Typed(expr) => Some(expr),
        }
    }

    /// The whole expression of a run on a selected part: when the target is the highlighted
    /// entry running on a selected part, its whole expression — [`Self::expr`] is that part;
    /// `None` when the command runs on a whole expression already.
    pub(crate) fn whole_on_part(&self) -> Option<&Expr> {
        match self {
            FormTarget::Highlighted {
                expr: Some(whole),
                selection: Some(_),
                ..
            } => Some(whole),
            _ => None,
        }
    }

    /// The source entry the results record as their input: the highlighted entry or the `#k`
    /// entry, and `None` for a typed expression.
    pub(crate) fn source(&self) -> Option<EntryId> {
        match self {
            FormTarget::Highlighted { source, .. } => *source,
            FormTarget::Entry { source, .. } => Some(*source),
            FormTarget::Typed(_) => None,
        }
    }

    /// The selected part of the source the command ran on, to record with the results
    /// (`Some(path)`); `None` for the whole entry — a `#k` target is never primed — and for a
    /// typed expression.
    pub(crate) fn selection(&self) -> Option<&Path> {
        match self {
            FormTarget::Highlighted { selection, .. } => selection.as_ref(),
            FormTarget::Entry { .. } | FormTarget::Typed(_) => None,
        }
    }
}

/// Opens `spec`'s form: the mode becomes Form (see [`enter_mode`]) and, unless a
/// form is already open (it is replaced, keeping `return_mode`), `return_mode` becomes the
/// current mode; the selection is kept. The first field is the expression, pre-filled with
/// `#n` of the highlighted entry (empty when nothing is highlighted); each argument field holds
/// its default on the command's target — the highlighted entry's expression, or its selected
/// part (see [`select::command_target`]), or `x` when nothing is highlighted. An
/// [`ArgKind::Bindings`] argument is expanded instead.
/// The focus starts on the first argument field, or on the expression field when there is
/// none. No busy or applicability check happens here: both happen at submit.
pub(crate) fn open(state: &mut AppState, spec: &CommandSpec) {
    let (target, selection) = match highlighted_expr_ref(state) {
        Some(expr) => select::command_target(expr, state.selection.as_ref()),
        None => (sym("x"), None),
    };
    let mut defaults = default_args(spec, &target);
    // A preference sets a form's default over the registry's.
    for arg in &spec.args {
        if let Some(value) = state.prefs.arg_default(spec.id.as_str(), &arg.name) {
            defaults.insert(arg.name.clone(), value);
        }
    }
    // The session's own digits win over the preference as a `digits` argument's default.
    if spec.args.iter().any(|arg| arg.name == "digits")
        && let Some(digits) = state.session.settings().digits
    {
        defaults.insert("digits".to_owned(), ArgValue::Int(i64::from(digits)));
    }
    let mut fields = Vec::with_capacity(spec.args.len() + 1);
    fields.push(field(
        "expression",
        "Expression",
        FieldKind::Target,
        state
            .highlighted_position()
            .map_or_else(String::new, |n| format!("#{n}")),
    ));
    for arg in &spec.args {
        if let ArgKind::Bindings = arg.kind {
            fields.extend(binding_fields(&target, selection.as_ref()));
        } else {
            fields.push(field(
                &arg.name,
                &arg.label,
                FieldKind::Arg(arg.kind.clone()),
                default_text(&arg.name, &defaults),
            ));
        }
    }
    let focus = usize::from(fields.len() > 1);
    state.form = Some(FormState {
        command: spec.id.clone(),
        notes: Vec::new(),
        fields,
        focus,
        unreadable: None,
    });
    enter_mode(state, Mode::Form);
}

/// Opens a form whose fields are given explicitly, with no expression field — an App command's
/// form: like [`open`], the mode becomes Form
/// (see [`enter_mode`]) and, unless a form is already open (it is replaced, keeping
/// `return_mode`), `return_mode` becomes the current mode; the focus starts on the first field.
/// The selection is kept.
pub(crate) fn open_fields(state: &mut AppState, command: CommandId, fields: Vec<FormField>) {
    state.form = Some(FormState {
        command,
        notes: Vec::new(),
        fields,
        focus: 0,
        unreadable: None,
    });
    enter_mode(state, Mode::Form);
}

/// One field of a form: `name`, `label`, `kind` and the initial `text`, with no error.
pub(crate) fn field(
    name: &str,
    label: &str,
    kind: FieldKind,
    text: impl Into<String>,
) -> FormField {
    FormField {
        name: name.to_string(),
        label: label.to_string(),
        kind,
        text: text.into(),
        error: None,
        enabled: true,
    }
}

/// One expression argument field, blank by default: `name`, `label` and the initial `text`.
pub(crate) fn expr_field(name: &str, label: &str, text: impl Into<String>) -> FormField {
    field(
        name,
        label,
        FieldKind::Arg(ArgKind::Expr { default: None }),
        text,
    )
}

/// One integer argument field in `min..=max`, showing `default` as decimal text.
pub(crate) fn int_field(name: &str, label: &str, default: i64, min: i64, max: i64) -> FormField {
    field(
        name,
        label,
        FieldKind::Arg(ArgKind::Int { default, min, max }),
        default.to_string(),
    )
}

/// The error of a number field whose text is not a whole number in `min..=max`.
fn out_of_range(lang: Lang, min: i64, max: i64) -> String {
    let (low, high) = (min.to_string(), max.to_string());
    acas_i18n::format_or(
        lang,
        "msg-whole-number",
        &[("min", &low), ("max", &high)],
        &format!("a whole number from {min} to {max}"),
    )
}

/// The trimmed `text` parsed as a whole number in `min..=max`: `Ok(value)`, else the error
/// `a whole number from <min> to <max>`.
pub(crate) fn parse_int(lang: Lang, text: &str, min: i64, max: i64) -> Result<i64, String> {
    match text.trim().parse::<i64>() {
        Ok(value) if (min..=max).contains(&value) => Ok(value),
        _ => Err(out_of_range(lang, min, max)),
    }
}

/// The trimmed `text` parsed as a whole number in `min..=max` written in ASCII digits only — no
/// sign, no decimal point: `Ok(value)`, else the error `a whole number from <min> to <max>`.
/// Stricter than [`parse_int`], which accepts a sign: a count or a base a form asks for is
/// digits only.
pub(crate) fn parse_whole(lang: Lang, text: &str, min: i64, max: i64) -> Result<i64, String> {
    let trimmed = text.trim();
    if !trimmed.is_empty()
        && trimmed.bytes().all(|b| b.is_ascii_digit())
        && let Ok(value) = trimmed.parse::<i64>()
        && (min..=max).contains(&value)
    {
        Ok(value)
    } else {
        Err(out_of_range(lang, min, max))
    }
}

/// The fields an [`ArgKind::Bindings`] argument expands into when the form opens: when the
/// selection `selection` is a non-root path
/// inside the highlighted entry, `target` is the selected part and there is ONE `value` field
/// pre-filled with the part's canonical text; otherwise one field per free variable of
/// `target`, alphabetical, named `sub:<name>` and pre-filled with the name. No free variable
/// means no field.
fn binding_fields(target: &Expr, selection: Option<&Path>) -> Vec<FormField> {
    if selection.is_some() {
        vec![expr_field("value", "Value", print_canonical(target))]
    } else {
        free_variables(target)
            .into_iter()
            .map(|v| expr_field(&format!("sub:{}", v.as_str()), v.as_str(), v.as_str()))
            .collect()
    }
}

/// The default text of the argument field `name`, from the command's default arguments
/// `defaults`: a choice's default label, an integer as decimal text, a variable (list) as its
/// text, an expression in canonical text — blank when it has no default (a blank `Expr`).
fn default_text(name: &str, defaults: &BTreeMap<String, ArgValue>) -> String {
    match defaults.get(name) {
        Some(ArgValue::Text(text)) => text.clone(),
        Some(ArgValue::Int(value)) => value.to_string(),
        Some(ArgValue::Expr(expr)) => print_canonical(expr),
        None => String::new(),
    }
}

/// `Action::FormFocus(index)`: the
/// clicked field `index` becomes the focused field. A no-op without a form, when `index` is
/// out of range or when the field is disabled.
pub(crate) fn focus_field(state: &mut AppState, index: usize) {
    if let Some(form) = state.form.as_mut()
        && form.fields.get(index).is_some_and(|field| field.enabled)
    {
        form.focus = index;
    }
}

/// `form.next`/`form.prev`: moves the focus to the next or previous enabled field, wrapping
/// around — past the last field back to the expression, before the first to the last. A no-op
/// without an open form.
pub(crate) fn move_focus(state: &mut AppState, forward: bool) {
    let Some(form) = state.form.as_mut() else {
        return;
    };
    let len = form.fields.len();
    if len == 0 {
        return;
    }
    let step = if forward { 1 } else { len - 1 };
    let mut next = form.focus;
    for _ in 0..len {
        next = (next + step) % len;
        if form.fields[next].enabled {
            form.focus = next;
            return;
        }
    }
}

/// Moves the focus on to the next enabled field when the focused one is disabled: a choice
/// picked on the field before a field it disables leaves the focus there. A no-op otherwise.
pub(crate) fn settle_focus(state: &mut AppState) {
    if state
        .form
        .as_ref()
        .and_then(|form| form.fields.get(form.focus))
        .is_some_and(|field| !field.enabled)
    {
        move_focus(state, true);
    }
}

/// `Action::FormStep(index, step)` (`←`/`→` in a choice field): the choice field `index`
/// takes the option `step` (−1 or +1) places from its current one, wrapping around; the focus
/// does not move. A no-op without a form, out of range, or on a field that is not a choice.
pub(crate) fn step_choice(state: &mut AppState, index: usize, step: i32) {
    let Some(field) = state
        .form
        .as_mut()
        .and_then(|form| form.fields.get_mut(index))
    else {
        return;
    };
    let FieldKind::Arg(ArgKind::Choice { options, .. }) = &field.kind else {
        return;
    };
    let Ok(len) = i32::try_from(options.len()) else {
        return;
    };
    if len == 0 {
        return;
    }
    let current = options
        .iter()
        .position(|o| o.label == field.text)
        .and_then(|i| i32::try_from(i).ok())
        .unwrap_or(0);
    if let Ok(next) = usize::try_from((current + step).rem_euclid(len)) {
        field.text = options[next].label.clone();
        field.error = None;
    }
}

/// Whether `form` has a field `name`, which tells apart the forms of one command.
pub(crate) fn has_field(form: &FormState, name: &str) -> bool {
    form.fields.iter().any(|f| f.name == name)
}

/// The trimmed text of the field `name` of `form`, or empty when it has none.
pub(crate) fn field_text(form: &FormState, name: &str) -> String {
    form.fields
        .iter()
        .find(|f| f.name == name)
        .map_or_else(String::new, |f| f.text.trim().to_string())
}

/// Sets the field `name`'s error to `message` (a no-op when the form has no such field).
pub(crate) fn set_error(form: &mut FormState, name: &str, message: &str) {
    if let Some(field) = form.fields.iter_mut().find(|f| f.name == name) {
        field.error = Some(message.to_string());
    }
}

/// The field `name`'s text parsed by [`parse_whole`] in `min..=max`, as a `u32`:
/// `Some(value)`, or `None` with the field's error set when the text is not a whole number
/// in the range.
pub(crate) fn whole_field(
    lang: Lang,
    form: &mut FormState,
    name: &str,
    min: i64,
    max: i64,
) -> Option<u32> {
    match parse_whole(lang, &field_text(form, name), min, max) {
        Ok(value) => u32::try_from(value).ok(),
        Err(message) => {
            set_error(form, name, &message);
            None
        }
    }
}

/// A choice field `name`/`label` with `options`, showing `default` (one of their labels).
pub(crate) fn choice_field(
    name: &str,
    label: &str,
    options: Vec<crate::spec::ChoiceOption>,
    default: &str,
) -> FormField {
    field(
        name,
        label,
        FieldKind::Arg(crate::registry::choice(options, default)),
        default,
    )
}

/// A No (n) / Yes (y) choice field `name`/`label`, showing `on` (plot options, preferences).
pub(crate) fn yes_no_field(name: &str, label: &str, on: bool) -> FormField {
    let options = vec![
        crate::registry::opt("No", 'n', None),
        crate::registry::opt("Yes", 'y', None),
    ];
    choice_field(name, label, options, if on { "Yes" } else { "No" })
}

/// Whether a field's label is a user's own name rather than a text to translate: the Substitute
/// form's `sub:` fields and a components form's `e:` cells are labelled with the names the user
/// typed, which no catalog message can know.
fn user_named(field: &FormField) -> bool {
    field.name.starts_with("sub:") || field.name.starts_with("e:")
}

/// The label `field` shows in `lang`: the catalog's `label-<slug>` message for its English
/// label, else the label itself — English has no `label-` messages, so it shows unchanged.
pub fn shown_label(lang: Lang, field: &FormField) -> String {
    if user_named(field) {
        return field.label.clone();
    }
    acas_i18n::text_or(lang, &format!("label-{}", slug(&field.label)), &field.label)
}

/// The id of the message that says the choice `label`.
pub(crate) fn choice_id(label: &str) -> String {
    format!("choice-{}", slug(label))
}

/// The label and letter `option` shows in `lang` on `field`: the catalog's `choice-<slug>`
/// message for its English label and that message's `.key` attribute, else the option's own
/// label and letter. A message and its key translate together or not at all, so a shown letter
/// always belongs to its shown label.
pub fn shown_option(lang: Lang, field: &FormField, option: &ChoiceOption) -> (String, char) {
    if user_named(field) {
        return (option.label.clone(), option.letter);
    }
    let id = choice_id(&option.label);
    let key = acas_i18n::attribute(lang, &id, "key").and_then(|key| single_char(&key));
    match (acas_i18n::text(lang, &id), key) {
        (Some(label), Some(letter)) => (label, letter),
        _ => (option.label.clone(), option.letter),
    }
}

/// `Action::FormEdit(index, text)`: sets the text of the field `index` of the open form and
/// clears its error — a no-op without a form or when `index` is out of range. A choice field
/// is special: when `text` is exactly one character equal (case-insensitively) to an option's
/// shown letter ([`shown_option`]) in the state's language, the field takes that option's
/// English label and, when `index` is the focused field and not the last, the focus moves to
/// the next field; any other text changes nothing (the arrows step through the options with
/// [`step_choice`]). Returns `true` when the letter picked an option on the **last** field: the
/// pick then submits the form at once, which the caller does.
pub(crate) fn edit_field(state: &mut AppState, index: usize, text: String) -> bool {
    let lang = state.lang();
    let Some(form) = state.form.as_mut() else {
        return false;
    };
    let len = form.fields.len();
    if index >= len {
        return false;
    }
    let field = &mut form.fields[index];
    if !field.enabled {
        return false;
    }
    field.error = None;
    let last = index + 1 >= len;
    let mut picked = false;
    let advance = match &field.kind {
        FieldKind::Arg(ArgKind::Choice { options, .. }) => {
            match single_char(&text).and_then(|letter| {
                options
                    .iter()
                    .find(|o| shown_option(lang, field, o).1.eq_ignore_ascii_case(&letter))
            }) {
                Some(option) => {
                    field.text = option.label.clone();
                    picked = true;
                    !last
                }
                None => false,
            }
        }
        FieldKind::Arg(_) | FieldKind::Target => {
            field.text = text;
            false
        }
    };
    if advance && form.focus == index {
        form.focus = index + 1;
    }
    picked && last
}

/// The only character of `text`, when it is exactly one character long.
pub(crate) fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

/// `form.cancel` (Esc): closes the form without running the command and returns to the mode
/// the form was opened from; the selection is kept. A no-op
/// without an open form.
pub(crate) fn cancel(state: &mut AppState) {
    if state.form.is_some() {
        close(state);
    }
}

/// Closes the open form, if any, and returns to the mode it was opened from (`return_mode`;
/// see [`leave_mode`]).
pub(crate) fn close(state: &mut AppState) {
    state.form = None;
    leave_mode(state);
}

/// Puts `form` back as the open form, with `<name>: check the form` on the status line:
/// a refused submit that keeps the form open, so it can be tried again.
pub(crate) fn refuse_submit(
    state: &mut AppState,
    spec: &CommandSpec,
    form: FormState,
) -> Vec<Effect> {
    state.error(state.trf(
        "msg-check-form",
        &[("name", spec.title())],
        &format!("{}: check the form", spec.name),
    ));
    state.form = Some(form);
    Vec::new()
}

/// Converts the form's argument fields (all but the expression) into the command's arguments,
/// inserted into `args` keyed by field name, each through [`convert_field`]:
/// setting a field's `error` and returning `false` when a field is invalid (the arguments
/// collected stay in `args`). When the form has both a `lower` and an `upper` field, both
/// optional expressions, and exactly one of them is blank, the blank one takes the error
/// `give both bounds, or neither` and the function returns `false`.
pub(crate) fn collect_args(
    lang: Lang,
    form: &mut FormState,
    ctx: &ParseContext,
    args: &mut BTreeMap<String, ArgValue>,
) -> bool {
    let mut valid = true;
    for field in form.fields.iter_mut().skip(1) {
        match convert_field(lang, &field.kind, &field.text, ctx) {
            Ok(Some(value)) => {
                args.insert(field.name.clone(), value);
            }
            Ok(None) => {}
            Err(message) => {
                field.error = Some(message);
                valid = false;
            }
        }
    }
    let lower = form.fields.iter().position(|f| f.name == "lower");
    let upper = form.fields.iter().position(|f| f.name == "upper");
    if let (Some(lower), Some(upper)) = (lower, upper)
        && matches!(
            &form.fields[lower].kind,
            FieldKind::Arg(ArgKind::Expr { default: None })
        )
        && matches!(
            &form.fields[upper].kind,
            FieldKind::Arg(ArgKind::Expr { default: None })
        )
    {
        let lower_blank = form.fields[lower].text.trim().is_empty();
        let upper_blank = form.fields[upper].text.trim().is_empty();
        if lower_blank != upper_blank {
            let blank = if lower_blank { lower } else { upper };
            if form.fields[blank].error.is_none() {
                form.fields[blank].error = Some(acas_i18n::text_or(
                    lang,
                    "msg-both-bounds",
                    "give both bounds, or neither",
                ));
                valid = false;
            }
        }
    }
    valid
}

/// Resolves a submitted form's expression field (field 0, trimmed) against `state` and
/// returns the command's target — or `None`, with
/// field 0's `error` set, when the text is invalid. Blank, or exactly `#n` of the highlighted
/// entry, keeps the highlighted entry as it is — with its selected part as the target in Select
/// mode. `#k` is the whole entry at position `k`, never primed: `no entry #k` when there is
/// none. Anything else is parsed with `ctx` as an expression and inserted into `args` as the
/// argument `target`, so `entry.reevaluate` can replay it; a parse error's text is field 0's
/// error.
pub(crate) fn resolve_target(
    state: &AppState,
    form: &mut FormState,
    ctx: &ParseContext,
    args: &mut BTreeMap<String, ArgValue>,
) -> Option<FormTarget> {
    let text = form.fields.first()?.text.trim().to_string();
    let position = hash_position(&text);
    // Left as it is when blank, or when `#n` is the highlighted entry's own position.
    let left_as_is = match position {
        Some(n) => Some(n) == state.highlighted_position(),
        None => text.is_empty(),
    };
    if left_as_is {
        let (expr, selection) = match highlighted_expr_ref(state) {
            Some(expr) => (
                Some(expr.clone()),
                select::recorded_selection(expr, state.selection.as_ref()),
            ),
            None => (None, None),
        };
        Some(FormTarget::Highlighted {
            source: state.highlight,
            expr,
            selection,
        })
    } else if let Some(position) = position {
        match state.session.by_position(position) {
            Some(entry) => Some(FormTarget::Entry {
                source: entry.id,
                expr: entry.expr().cloned(),
            }),
            None => {
                form.fields[0].error = Some(state.trf(
                    "msg-no-entry",
                    &[("entry", &text)],
                    &format!("no entry {text}"),
                ));
                None
            }
        }
    } else {
        match parse(&text, ctx) {
            Ok(expr) => {
                args.insert("target".to_string(), ArgValue::Expr(expr.clone()));
                Some(FormTarget::Typed(expr))
            }
            Err(error) => {
                form.fields[0].error = Some(localize::parse_error(state.lang(), &error));
                None
            }
        }
    }
}

/// The position `text` refers to when it is exactly `#` followed by decimal digits: `#n` is the
/// entry at position `n`. A number too big for `usize` saturates (no entry is ever at it).
fn hash_position(text: &str) -> Option<usize> {
    let digits = text.strip_prefix('#')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(digits.parse().unwrap_or(usize::MAX))
}

/// Converts one field of `kind` with the text `text` into its argument value: `Ok(Some(value))`
/// for a value, `Ok(None)` when the field carries none (the expression field, a blank optional
/// expression — left out), `Err(message)` when the text is invalid, with the error to set on
/// the field: a choice as its text, an integer as the trimmed text parsed within `min..=max`,
/// a variable as a name, a variable list as comma-separated names (empty parts skipped, empty
/// text an empty list), an expression parsed with `ctx` (a parse error's text as the error) —
/// a blank required expression (one with a default) is the error `a value is needed`.
fn convert_field(
    lang: Lang,
    kind: &FieldKind,
    text: &str,
    ctx: &ParseContext,
) -> Result<Option<ArgValue>, String> {
    match kind {
        FieldKind::Target => Ok(None),
        FieldKind::Arg(ArgKind::Choice { .. }) => Ok(Some(ArgValue::Text(text.to_string()))),
        FieldKind::Arg(ArgKind::Int { min, max, .. }) => {
            parse_int(lang, text, *min, *max).map(|value| Some(ArgValue::Int(value)))
        }
        FieldKind::Arg(ArgKind::Var) => parse_sym(text, ctx)
            .map(|name| Some(ArgValue::Text(name)))
            .ok_or_else(|| acas_i18n::text_or(lang, "msg-variable-name", "a variable name")),
        FieldKind::Arg(ArgKind::Vars) => parse_syms(text, ctx)
            .map(|names| Some(ArgValue::Text(names.join(","))))
            .ok_or_else(|| {
                acas_i18n::text_or(
                    lang,
                    "msg-variable-names",
                    "variable names separated by commas",
                )
            }),
        FieldKind::Arg(ArgKind::Expr { default }) => {
            let text = text.trim();
            if text.is_empty() {
                if default.is_some() {
                    Err(acas_i18n::text_or(
                        lang,
                        "msg-value-needed",
                        "a value is needed",
                    ))
                } else {
                    Ok(None)
                }
            } else {
                parse(text, ctx)
                    .map(|expr| Some(ArgValue::Expr(expr)))
                    .map_err(|error| localize::parse_error(lang, &error))
            }
        }
        // Never reached: a Bindings argument is expanded into its fields when the form opens
        //, so no field carries this kind.
        FieldKind::Arg(ArgKind::Bindings) => Ok(None),
    }
}

/// The trimmed `text` parsed as one variable name: `Some(name)` when it parses to
/// `Expr::Sym`, `None` otherwise (a parse error or another expression).
pub(crate) fn parse_sym(text: &str, ctx: &ParseContext) -> Option<String> {
    match parse(text.trim(), ctx) {
        Ok(Expr::Sym(name)) => Some(name.as_str().to_string()),
        _ => None,
    }
}

/// The `text` as a comma-separated list of variable names: each part trimmed, empty parts
/// skipped; `Some(names)` when every part is a variable name, `None` otherwise.
pub(crate) fn parse_syms(text: &str, ctx: &ParseContext) -> Option<Vec<String>> {
    let mut names = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        names.push(parse_sym(part, ctx)?);
    }
    Some(names)
}
