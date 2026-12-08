//! The Declare variable form (implementation-plan P9.8c; ADR 0031 §7; derive-reference checks
//! 44–47): Session ▸ Declare variable… (`session.declare`) opens an App form with Derive's
//! prompts, in order (name — label — kind):
//! - `name` — `Variable` — an expression field, starting as the highlighted entry's preferred
//!   variable (blank when nothing is highlighted);
//! - `domain` — `Domain` — Value (v) / Integer (i) / Real (r) / Complex (c);
//! - `interval` — `Interval` — All (a) / Positive (p) / Negative (n) / Nonpositive (s) /
//!   Nonnegative (g);
//! - `value` — `Value` — an expression field, blank; only for the Value domain.
//!
//! Nonscalar and Interval with bounds are not offered (ADR 0031 §7). The domain and interval
//! start at the name's current declaration — the latest `Declare` entry for that name, `Real`
//! / `All` when there is none (check 46) — and are set again whenever the `name` field is
//! edited. On submit the name must parse to one `Expr::Sym` that is not a reserved constant
//! (`pi`, `e`, `i`, `inf`), else the `name` field gets the error `a variable name`. With the
//! Value domain the `value` field must parse to an expression (else its error `an expression`)
//! and the definition `name := value` is appended (check 44); Complex takes no interval (else
//! the `interval` field's error `Complex takes no interval`), otherwise the declaration
//! `declare(name, domain, interval)` is appended. Either way the entry is appended with
//! `Provenance::Authored` and its canonical text as input — one undo step — highlighted, and
//! the form closes back to the mode it came from.

use acas_expr::build::{declare, define, sym};
use acas_expr::names::{CONSTANTS, DECLARATION_DOMAINS, DECLARATION_INTERVALS, capitalize_first};
use acas_expr::parser::parse;
use acas_expr::{Expr, print_canonical};
use acas_session::Provenance;

use crate::defaults::preferred_variable;
use crate::effect::Effect;
use crate::form::{self, FormState};
use crate::registry::opt;
use crate::spec::{ChoiceOption, CommandId, CommandSpec};
use crate::state::AppState;
use crate::update::highlighted_expr_ref;

/// The id of Session ▸ Declare variable….
const DECLARE_ID: &str = "session.declare";

/// `session.declare`: opens the Declare variable form (see the module docs) — the `name` field
/// starts as the highlighted entry's preferred variable (blank when nothing is highlighted),
/// the `domain` and `interval` choices show that name's current declaration.
pub(crate) fn open(state: &mut AppState) {
    let name = highlighted_expr_ref(state)
        .and_then(preferred_variable)
        .map_or_else(String::new, |name| name.as_str().to_string());
    let (domain, interval) = current_declaration(state, &name);
    let fields = vec![
        form::expr_field("name", "Variable", name),
        form::choice_field("domain", "Domain", domain_options(), &domain),
        form::choice_field("interval", "Interval", interval_options(), &interval),
        form::expr_field("value", "Value", ""),
    ];
    form::open_fields(state, CommandId::new(DECLARE_ID), fields);
}

/// `Action::FormEdit` on the `name` field of the open Declare form (derive-reference check 46):
/// the `domain` and `interval` fields are set again from the edited name's current declaration
/// (`Real` / `All` when it has none). A no-op when the open form is not the Declare form or the
/// edited field `index` is not `name`.
pub(crate) fn edit_name(state: &mut AppState, index: usize) {
    let Some(form) = state.form.as_ref() else {
        return;
    };
    if form.command.as_str() != DECLARE_ID
        || form
            .fields
            .get(index)
            .is_none_or(|field| field.name != "name")
    {
        return;
    }
    let name = form.fields[index].text.clone();
    let (domain, interval) = current_declaration(state, &name);
    let Some(form) = state.form.as_mut() else {
        return;
    };
    set_choice(form, "domain", &domain);
    set_choice(form, "interval", &interval);
}

/// `form.submit` of the Declare form (see the module docs): the name must parse to one
/// `Expr::Sym` that is not a reserved constant, else the `name` field gets the error
/// `a variable name` and the submit is refused ([`form::refuse_submit`]: the form stays open
/// with the error on the field). With the Value domain the `value` field must parse to an
/// expression (else its error `an expression`) and the definition `name := value` is appended;
/// Complex with an interval other than All gets the `interval` field's error
/// `Complex takes no interval`; otherwise the declaration is appended. The entry is appended
/// with `Provenance::Authored` and its canonical text as input — one undo step — highlighted,
/// and the form closes back to the mode it came from.
pub(crate) fn submit(state: &mut AppState, spec: &CommandSpec, mut form: FormState) -> Vec<Effect> {
    let ctx = state.session.parse_context();
    let name_text = form::field_text(&form, "name");
    let name = match parse_name(state, &name_text) {
        Ok(Expr::Sym(name)) if !CONSTANTS.contains(&name.as_str()) => name.as_str().to_string(),
        _ => {
            set_error(&mut form, "name", "a variable name");
            return form::refuse_submit(state, spec, form);
        }
    };
    let domain = form::field_text(&form, "domain");
    let expr = if domain == "Value" {
        match parse(&form::field_text(&form, "value"), &ctx) {
            Ok(value) => define(sym(&name), value),
            Err(_) => {
                set_error(&mut form, "value", "an expression");
                return form::refuse_submit(state, spec, form);
            }
        }
    } else {
        let interval = form::field_text(&form, "interval");
        if domain == "Complex" && interval != "All" {
            set_error(&mut form, "interval", "Complex takes no interval");
            return form::refuse_submit(state, spec, form);
        }
        declare(
            &name,
            word_of(&domain, DECLARATION_DOMAINS, "real"),
            word_of(&interval, DECLARATION_INTERVALS, "all"),
        )
    };
    let id = state.session.append(
        expr.clone(),
        Some(print_canonical(&expr)),
        Provenance::Authored,
    );
    state.highlight = Some(id);
    form::close(state);
    Vec::new()
}

/// The name field's text parsed as a name: in word mode, as the left side of `:=` is (N7), so
/// `rate` is one name in character mode too.
fn parse_name(state: &AppState, text: &str) -> Result<Expr, acas_expr::ParseError> {
    let ctx = acas_expr::parser::ParseContext {
        input_mode: acas_expr::parser::InputMode::Word,
        ..state.session.parse_context()
    };
    parse(text.trim(), &ctx)
}

// ---------------------------------------------------------------- the fields

/// The Domain choice's options, in the form's order: Value, Integer, Real, Complex (check 44:
/// Real first among the domains).
fn domain_options() -> Vec<ChoiceOption> {
    vec![
        opt("Value", 'v', None),
        opt("Integer", 'i', None),
        opt("Real", 'r', None),
        opt("Complex", 'c', None),
    ]
}

/// The Interval choice's options, in the form's order: All, Positive, Negative, Nonpositive,
/// Nonnegative (check 44: All first, with Derive's letters — nonpoSitive `s`, nonneGative `g`).
/// Each label is its stored word capitalized (`All` is `all`).
fn interval_options() -> Vec<ChoiceOption> {
    vec![
        opt("All", 'a', None),
        opt("Positive", 'p', None),
        opt("Negative", 'n', None),
        opt("Nonpositive", 's', None),
        opt("Nonnegative", 'g', None),
    ]
}

/// The stored declaration word of a choice `label`: the known `words` entry whose capitalized
/// form is the label (`Real` → `real`), or `fallback` for any other label.
fn word_of(label: &str, words: &[&'static str], fallback: &'static str) -> &'static str {
    words
        .iter()
        .find(|word| capitalize_first(word) == label)
        .copied()
        .unwrap_or(fallback)
}

/// The choice label of a stored declaration `word`: the word capitalized (`real` → `Real`), or
/// `fallback` for a word that is not one of `words`.
fn label_of(word: &str, words: &[&str], fallback: &str) -> String {
    if words.contains(&word) {
        capitalize_first(word)
    } else {
        fallback.to_string()
    }
}

// ---------------------------------------------------------------- the current declaration

/// The domain and interval labels of `name`'s current declaration (derive-reference check 46):
/// the latest `Declare` entry for that name in the session, `("Real", "All")` when there is
/// none — or when `name` does not parse to a variable.
fn current_declaration(state: &AppState, name: &str) -> (String, String) {
    let declared = match parse_name(state, name) {
        Ok(Expr::Sym(name)) => state.session.declaration_of(name.as_str()),
        _ => None,
    };
    match declared {
        Some((domain, interval)) => (
            label_of(domain, DECLARATION_DOMAINS, "Real"),
            label_of(interval, DECLARATION_INTERVALS, "All"),
        ),
        None => ("Real".to_string(), "All".to_string()),
    }
}

// ---------------------------------------------------------------- setting the fields back

/// Sets the choice field `name`'s text to `label` and clears its error.
fn set_choice(form: &mut FormState, name: &str, label: &str) {
    if let Some(field) = form.fields.iter_mut().find(|f| f.name == name) {
        field.text = label.to_string();
        field.error = None;
    }
}

/// Sets the field `name`'s error to `message`.
fn set_error(form: &mut FormState, name: &str, message: &str) {
    if let Some(field) = form.fields.iter_mut().find(|f| f.name == name) {
        field.error = Some(message.to_string());
    }
}
