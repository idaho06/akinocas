//! A command's argument form (implementation-plan P6.2b loop 1; ADR 0027 §5–§9, §11, §13;
//! interaction.md §5): every math command opens one instead of running at once — the first
//! field is the expression (`#n`), then one field per argument with its default. `Tab`/
//! `Shift+Tab` move the focus (wrapping around), a choice field's option letter picks it and
//! moves on, `Esc` closes the form back to the mode it was opened from, and `Enter` submits it
//! (see [`submit`](crate::update)). This module holds the form's state and its pure rules;
//! the opening and submitting live with the other commands in [`crate::update`].

use std::collections::BTreeMap;

use acas_expr::build::sym;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, print_canonical};
use acas_session::ArgValue;

use crate::args::default_args;
use crate::select;
use crate::spec::{ArgKind, CommandId, CommandSpec, Mode};
use crate::state::AppState;
use crate::update::highlighted_expr;

/// The open form (ADR 0027 §5, §9): the command it runs and its fields; `focus` is an index
/// into `fields`.
#[derive(Clone, Debug, PartialEq)]
pub struct FormState {
    /// The command the form runs on submit.
    pub command: CommandId,
    /// The fields, in order: the expression first, then one per argument.
    pub fields: Vec<FormField>,
    /// The focused field's index into `fields`.
    pub focus: usize,
}

/// One field of a [`FormState`]: its name (the expression field's is `expression`, an
/// argument field's is the argument's provenance key), its label, kind, the text being edited
/// and the error a submit set on it, if any.
#[derive(Clone, Debug, PartialEq)]
pub struct FormField {
    /// The field's name: `expression`, or the argument's name (`var`, `digits`, …).
    pub name: String,
    /// The label shown next to the field.
    pub label: String,
    /// The kind of field.
    pub kind: FieldKind,
    /// The text being edited.
    pub text: String,
    /// The error the last submit set on this field, cleared by the next edit.
    pub error: Option<String>,
}

/// The kind of a [`FormField`]: the expression the command runs on, or one argument carrying
/// the argument's [`ArgKind`].
#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    /// The first field: the expression the command runs on, pre-filled with `#n`.
    Target,
    /// An argument field.
    Arg(ArgKind),
}

/// Opens `spec`'s form (ADR 0027 §5): the mode becomes Form and, unless a form is already open
/// (it is replaced, keeping `return_mode`), `return_mode` becomes the current mode; the
/// selection is kept. The first field is the expression, pre-filled with `#n` of the
/// highlighted entry (empty when nothing is highlighted); each argument field holds its
/// default on the command's target — the highlighted entry's expression, or its selected
/// part (see [`select::command_target`]), or `x` when nothing is highlighted. The focus
/// starts on the first argument field, or on the expression field when there is none. No
/// busy or applicability check happens here: both happen at submit (ADR 0027 §13).
pub(crate) fn open(state: &mut AppState, spec: &CommandSpec) {
    let target = highlighted_expr(state)
        .map(|expr| select::command_target(expr, state.selection.as_ref()).0)
        .unwrap_or_else(|| sym("x"));
    let defaults = default_args(spec, &target);
    let mut fields = Vec::with_capacity(spec.args.len() + 1);
    fields.push(FormField {
        name: "expression".to_string(),
        label: "Expression".to_string(),
        kind: FieldKind::Target,
        text: state
            .highlighted_position()
            .map_or_else(String::new, |n| format!("#{n}")),
        error: None,
    });
    for arg in &spec.args {
        fields.push(FormField {
            name: arg.name.clone(),
            label: arg.label.clone(),
            kind: FieldKind::Arg(arg.kind.clone()),
            text: default_text(&arg.name, &defaults),
            error: None,
        });
    }
    let focus = usize::from(fields.len() > 1);
    if state.form.is_none() {
        state.return_mode = state.mode;
    }
    state.form = Some(FormState {
        command: spec.id.clone(),
        fields,
        focus,
    });
    state.mode = Mode::Form;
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

/// `form.next`/`form.prev`: moves the focus one field forward or backward, wrapping around —
/// past the last field back to the expression, before the first to the last. A no-op without
/// an open form.
pub(crate) fn move_focus(state: &mut AppState, forward: bool) {
    let Some(form) = state.form.as_mut() else {
        return;
    };
    let len = form.fields.len();
    if len == 0 {
        return;
    }
    form.focus = if forward {
        (form.focus + 1) % len
    } else {
        (form.focus + len - 1) % len
    };
}

/// `Action::FormEdit(index, text)`: sets the text of the field `index` of the open form and
/// clears its error — a no-op without a form or when `index` is out of range. A choice field
/// is special: when `text` is exactly one character equal (case-insensitively) to an option's
/// letter, the field takes that option's label and, when `index` is the focused field and not
/// the last, the focus moves to the next field; any other text changes nothing.
pub(crate) fn edit_field(state: &mut AppState, index: usize, text: String) {
    let Some(form) = state.form.as_mut() else {
        return;
    };
    let len = form.fields.len();
    if index >= len {
        return;
    }
    let field = &mut form.fields[index];
    field.error = None;
    let choice = match &field.kind {
        FieldKind::Arg(ArgKind::Choice { options, .. }) => Some(options.clone()),
        FieldKind::Arg(_) | FieldKind::Target => None,
    };
    let advance = match choice {
        Some(options) => match single_char(&text).and_then(|letter| {
            options
                .iter()
                .find(|o| o.letter.eq_ignore_ascii_case(&letter))
        }) {
            Some(option) => {
                field.text = option.label.clone();
                index + 1 < len
            }
            None => false,
        },
        None => {
            field.text = text;
            false
        }
    };
    if advance && form.focus == index {
        form.focus = index + 1;
    }
}

/// The only character of `text`, when it is exactly one character long.
fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

/// `form.cancel` (Esc): closes the form without running the command and returns to the mode
/// the form was opened from (`return_mode`, ADR 0027 §9); the selection is kept. A no-op
/// without an open form.
pub(crate) fn cancel(state: &mut AppState) {
    if state.form.take().is_some() {
        state.mode = state.return_mode;
    }
}

/// Converts the form's argument fields (all but the expression) into the command's arguments,
/// keyed by field name (ADR 0026 §9), setting a field's `error` and returning `None` when a
/// field is invalid: a choice as its text, an integer as the trimmed text parsed within
/// `min..=max`, a variable as a name, a variable list as comma-separated names (empty parts
/// skipped, empty text an empty list), an expression parsed with `ctx` (a blank text left
/// out, a parse error's text as the error).
pub(crate) fn collect_args(
    form: &mut FormState,
    ctx: &ParseContext,
) -> Option<BTreeMap<String, ArgValue>> {
    let mut args = BTreeMap::new();
    let mut valid = true;
    for field in form.fields.iter_mut().skip(1) {
        let kind = field.kind.clone();
        let value = match &kind {
            FieldKind::Target => None,
            FieldKind::Arg(ArgKind::Choice { .. }) => Some(ArgValue::Text(field.text.clone())),
            FieldKind::Arg(ArgKind::Int { min, max, .. }) => {
                match field.text.trim().parse::<i64>() {
                    Ok(value) if (*min..=*max).contains(&value) => Some(ArgValue::Int(value)),
                    _ => {
                        field.error = Some(format!("a whole number from {min} to {max}"));
                        valid = false;
                        None
                    }
                }
            }
            FieldKind::Arg(ArgKind::Var) => match parse_sym(&field.text, ctx) {
                Some(name) => Some(ArgValue::Text(name)),
                None => {
                    field.error = Some("a variable name".to_string());
                    valid = false;
                    None
                }
            },
            FieldKind::Arg(ArgKind::Vars) => match parse_syms(&field.text, ctx) {
                Some(names) => Some(ArgValue::Text(names.join(","))),
                None => {
                    field.error = Some("variable names separated by commas".to_string());
                    valid = false;
                    None
                }
            },
            FieldKind::Arg(ArgKind::Expr { .. }) => {
                if field.text.trim().is_empty() {
                    None
                } else {
                    match parse(field.text.trim(), ctx) {
                        Ok(expr) => Some(ArgValue::Expr(expr)),
                        Err(error) => {
                            field.error = Some(error.to_string());
                            valid = false;
                            None
                        }
                    }
                }
            }
        };
        if let Some(value) = value {
            args.insert(field.name.clone(), value);
        }
    }
    valid.then_some(args)
}

/// The trimmed `text` parsed as one variable name: `Some(name)` when it parses to
/// `Expr::Sym`, `None` otherwise (a parse error or another expression).
fn parse_sym(text: &str, ctx: &ParseContext) -> Option<String> {
    match parse(text.trim(), ctx) {
        Ok(Expr::Sym(name)) => Some(name.as_str().to_string()),
        _ => None,
    }
}

/// The `text` as a comma-separated list of variable names: each part trimmed, empty parts
/// skipped; `Some(names)` when every part is a variable name, `None` otherwise.
fn parse_syms(text: &str, ctx: &ParseContext) -> Option<Vec<String>> {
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
