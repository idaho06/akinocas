//! The Declare menu's forms: Declare ▸ Variable… / Function… / Vector… / Matrix…
//! (`declare.variable`, `declare.function`, `declare.vector`, `declare.matrix`) each open an App
//! form — one command per action on the `D` prefix, as the Calculus menu does (`D V`, `D F`,
//! `D R`, `D M`).
//!
//! - Variable keeps Derive's prompts, in order: `name` — an expression field, starting as the
//!   highlighted entry's preferred variable (blank when nothing is highlighted); `domain` —
//!   Value (v) / Integer (i) / Real (r) / Complex (c); `interval` — All (a) / Positive (p) /
//!   Negative (n) / Nonpositive (s) / Nonnegative (g); `value` — an expression field, blank;
//!   only for the Value domain. The domain and interval start at the name's current
//!   declaration — the latest `Declare` entry for that name, `Real` / `All` when there is
//!   none — and are set again whenever the `name` field is edited.
//! - Function: `name` — `params` — `body`. Submit appends `f(x, y) := body`, which registers the
//!   name as a function of that arity, so `f(…)` parses as a call afterwards.
//! - Vector and Matrix ask the dimensions first (`size`, or `rows` and `cols`), then open a
//!   second form with one field per component (`v[1]`…) or cell (`A[1,2]`…), pre-filled `0`;
//!   submit appends `v := [a, b, …]` / `A := [[…], …]`.
//!
//! On every form the name must parse to one `Expr::Sym` that is not a reserved constant (`pi`,
//! `e`, `i`, `inf`) — a function's name also not a built-in function — else the `name` field
//! gets the error `a variable name` / `a function name`. The parameters must be distinct
//! variable names, the body an expression, and each component or cell an expression; a bad
//! field gets the error and the submit is refused, the form staying open
//! ([`form::refuse_submit`]). A submitted definition is appended with `Provenance::Authored` and
//! its canonical text as input — one undo step — highlighted, and the form closes back to the
//! mode it came from (a dimensions form opens the components form instead, keeping the mode).

use acas_expr::build::{call, declare, define, matrix, sym, vector};
use acas_expr::names::{
    CONSTANTS, DECLARATION_DOMAINS, DECLARATION_INTERVALS, capitalize_first, is_builtin_function,
};
use acas_expr::parser::parse;
use acas_expr::{Expr, print_canonical};
use acas_session::Provenance;

use crate::defaults::preferred_variable;
use crate::effect::Effect;
use crate::form::{self, FieldKind, FormField, FormState};
use crate::registry::opt;
use crate::spec::{ArgKind, ChoiceOption, CommandId, CommandSpec};
use crate::state::AppState;
use crate::update::highlighted_expr_ref;

/// The id of Declare ▸ Variable….
pub(crate) const VARIABLE_ID: &str = "declare.variable";
/// The id of Declare ▸ Function….
pub(crate) const FUNCTION_ID: &str = "declare.function";
/// The id of Declare ▸ Vector….
pub(crate) const VECTOR_ID: &str = "declare.vector";
/// The id of Declare ▸ Matrix….
pub(crate) const MATRIX_ID: &str = "declare.matrix";

/// Whether `id` is one of the Declare menu's commands.
fn is_declare(id: &str) -> bool {
    matches!(id, VARIABLE_ID | FUNCTION_ID | VECTOR_ID | MATRIX_ID)
}

/// Opens the Declare form of the command `id` — Variable, Function, Vector or Matrix (see the
/// module docs); any other id opens the variable form.
pub(crate) fn open(state: &mut AppState, id: &str) {
    match id {
        FUNCTION_ID => open_function(state),
        VECTOR_ID => open_size(state, Grid::Vector),
        MATRIX_ID => open_size(state, Grid::Matrix),
        _ => open_variable(state),
    }
}

/// `Action::FormEdit` on a Declare form's `name` field: Variable re-reads the name's current
/// declaration into the `domain` and `interval` fields; a Vector/Matrix components form
/// renames its cells' labels. A no-op on any other form or field.
pub(crate) fn edit_name(state: &mut AppState, index: usize) {
    let Some(form) = state.form.as_ref() else {
        return;
    };
    let command = form.command.as_str().to_string();
    let is_name = form
        .fields
        .get(index)
        .is_some_and(|field| field.name == "name");
    let components = is_components_form(form);
    if !is_declare(&command) || !is_name {
        return;
    }
    match command.as_str() {
        VARIABLE_ID => edit_variable_name(state, index),
        VECTOR_ID | MATRIX_ID if components => edit_grid_name(state, index),
        _ => {}
    }
}

/// `form.submit` of a Declare form (see the module docs), dispatched on the form's command.
pub(crate) fn submit(state: &mut AppState, spec: &CommandSpec, form: FormState) -> Vec<Effect> {
    match spec.id.as_str() {
        FUNCTION_ID => submit_function(state, spec, form),
        VECTOR_ID => submit_size(state, spec, form, Grid::Vector),
        MATRIX_ID => submit_size(state, spec, form, Grid::Matrix),
        _ => submit_variable(state, spec, form),
    }
}

// ---------------------------------------------------------------- Variable

/// Declare ▸ Variable…: Derive's prompts — name, domain, interval, value (see the module docs).
fn open_variable(state: &mut AppState) {
    let name = preferred_name(state);
    let (domain, interval) = current_declaration(state, &name);
    let fields = vec![
        form::expr_field("name", "Variable", name),
        form::choice_field("domain", "Domain", domain_options(), &domain),
        form::choice_field("interval", "Interval", interval_options(), &interval),
        form::expr_field("value", "Value", ""),
    ];
    form::open_fields(state, CommandId::new(VARIABLE_ID), fields);
}

/// The Variable form's `name` edit: the `domain` and `interval` fields are set again from the
/// edited name's current declaration (`Real` / `All` when it has none).
fn edit_variable_name(state: &mut AppState, index: usize) {
    let Some(form) = state.form.as_ref() else {
        return;
    };
    let name = form.fields[index].text.clone();
    let (domain, interval) = current_declaration(state, &name);
    let Some(form) = state.form.as_mut() else {
        return;
    };
    set_choice(form, "domain", &domain);
    set_choice(form, "interval", &interval);
}

/// `form.submit` of the Variable form: the name must parse to one `Expr::Sym` that is not a
/// reserved constant, else the `name` field gets the error `a variable name` and the submit is
/// refused. With the Value domain the `value` field must parse to an expression (else its error
/// `an expression`) and the definition `name := value` is appended; Complex takes no interval
/// (else the `interval` field's error `Complex takes no interval`), otherwise the declaration
/// `declare(name, domain, interval)` is appended.
fn submit_variable(state: &mut AppState, spec: &CommandSpec, mut form: FormState) -> Vec<Effect> {
    let ctx = state.session.parse_context();
    let name_text = form::field_text(&form, "name");
    let name = match checked_name_text(state, &name_text, false) {
        Ok(name) => name,
        Err(()) => {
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
    append_entry(state, expr);
    form::close(state);
    Vec::new()
}

// ---------------------------------------------------------------- Function

/// Declare ▸ Function…: name — parameters — definition.
fn open_function(state: &mut AppState) {
    let fields = vec![
        form::expr_field("name", "Function", preferred_name(state)),
        form::expr_field("params", "Parameters", ""),
        form::expr_field("body", "Definition", ""),
    ];
    form::open_fields(state, CommandId::new(FUNCTION_ID), fields);
}

/// `form.submit` of the Function form: the name must be a function name (not a reserved
/// constant or a built-in function), the parameters distinct variable names (else the `params`
/// field's error) and the definition an expression (else the `body` field's error `an
/// expression`); the definition `f(x, y) := body` is appended as one undo step, highlighted, and
/// the form closes.
fn submit_function(state: &mut AppState, spec: &CommandSpec, mut form: FormState) -> Vec<Effect> {
    let Some(name) = checked_name(state, &mut form, "name", true, "a function name") else {
        return form::refuse_submit(state, spec, form);
    };
    let mut params: Vec<String> = Vec::new();
    for part in form::field_text(&form, "params").split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match checked_name_text(state, part, true) {
            Ok(param) if !params.contains(&param) => params.push(param),
            _ => {
                set_error(
                    &mut form,
                    "params",
                    "distinct variable names separated by commas",
                );
                return form::refuse_submit(state, spec, form);
            }
        }
    }
    if params.is_empty() {
        set_error(&mut form, "params", "at least one parameter");
        return form::refuse_submit(state, spec, form);
    }
    let ctx = state.session.parse_context();
    let body = match parse(&form::field_text(&form, "body"), &ctx) {
        Ok(body) => body,
        Err(_) => {
            set_error(&mut form, "body", "an expression");
            return form::refuse_submit(state, spec, form);
        }
    };
    let expr = define(
        call(&name, params.iter().map(|param| sym(param)).collect()),
        body,
    );
    append_entry(state, expr);
    form::close(state);
    Vec::new()
}

// ---------------------------------------------------------------- Vector and Matrix

/// A grid declaration: a vector (one dimension) or a matrix (rows × cols).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Grid {
    Vector,
    Matrix,
}

/// Declare ▸ Vector…/Matrix… first form: name — size, or name — rows — cols.
fn open_size(state: &mut AppState, grid: Grid) {
    let (label, id) = match grid {
        Grid::Vector => ("Vector", VECTOR_ID),
        Grid::Matrix => ("Matrix", MATRIX_ID),
    };
    let mut fields = vec![form::expr_field("name", label, preferred_name(state))];
    match grid {
        Grid::Vector => fields.push(int_field("size", "Size", 2, 1, 100)),
        Grid::Matrix => {
            fields.push(int_field("rows", "Rows", 2, 1, 10));
            fields.push(int_field("cols", "Cols", 2, 1, 10));
        }
    }
    form::open_fields(state, CommandId::new(id), fields);
}

/// `form.submit` of a Vector/Matrix form: the dimensions form (name — size / rows — cols) opens
/// the components form; the components form appends the definition.
fn submit_size(
    state: &mut AppState,
    spec: &CommandSpec,
    mut form: FormState,
    grid: Grid,
) -> Vec<Effect> {
    if is_components_form(&form) {
        return submit_components(state, spec, form, grid);
    }
    let Some(name) = checked_name(state, &mut form, "name", false, "a variable name") else {
        return form::refuse_submit(state, spec, form);
    };
    let rows = match grid {
        Grid::Vector => match checked_int(&mut form, "size") {
            Some(size) => usize::try_from(size).unwrap_or(usize::MAX),
            None => return form::refuse_submit(state, spec, form),
        },
        Grid::Matrix => match checked_int(&mut form, "rows") {
            Some(rows) => usize::try_from(rows).unwrap_or(usize::MAX),
            None => return form::refuse_submit(state, spec, form),
        },
    };
    let cols = match grid {
        Grid::Vector => None,
        Grid::Matrix => match checked_int(&mut form, "cols") {
            Some(cols) => Some(usize::try_from(cols).unwrap_or(usize::MAX)),
            None => return form::refuse_submit(state, spec, form),
        },
    };
    form::open_fields(
        state,
        spec.id.clone(),
        components_fields(grid, &name, rows, cols),
    );
    Vec::new()
}

/// `form.submit` of a Vector/Matrix components form: every cell must parse to an expression
/// (else its field's error `an expression`); the definition `v := […]` / `A := [[…]]` is
/// appended as one undo step, highlighted, and the form closes.
fn submit_components(
    state: &mut AppState,
    spec: &CommandSpec,
    mut form: FormState,
    grid: Grid,
) -> Vec<Effect> {
    let Some(name) = checked_name(state, &mut form, "name", false, "a variable name") else {
        return form::refuse_submit(state, spec, form);
    };
    let ctx = state.session.parse_context();
    let cells: Vec<(usize, usize, usize, String)> = form
        .fields
        .iter()
        .enumerate()
        .filter_map(|(index, field)| {
            cell_coords(&field.name).map(|(row, col)| (index, row, col, field.text.clone()))
        })
        .collect();
    let mut parsed: Vec<(usize, usize, Expr)> = Vec::with_capacity(cells.len());
    for (index, row, col, text) in cells {
        match parse(text.trim(), &ctx) {
            Ok(expr) => parsed.push((row, col, expr)),
            Err(_) => {
                let field_name = form.fields[index].name.clone();
                set_error(&mut form, &field_name, "an expression");
                return form::refuse_submit(state, spec, form);
            }
        }
    }
    let expr = match grid {
        Grid::Vector => define(
            sym(&name),
            vector(parsed.into_iter().map(|(_, _, expr)| expr).collect()),
        ),
        Grid::Matrix => {
            let rows_count = parsed.iter().map(|(row, _, _)| row + 1).max().unwrap_or(0);
            let mut rows: Vec<Vec<(usize, Expr)>> = vec![Vec::new(); rows_count];
            for (row, col, expr) in parsed {
                rows[row].push((col, expr));
            }
            let rows = rows
                .into_iter()
                .map(|mut row| {
                    row.sort_by_key(|(col, _)| *col);
                    row.into_iter().map(|(_, expr)| expr).collect()
                })
                .collect();
            define(sym(&name), matrix(rows))
        }
    };
    append_entry(state, expr);
    form::close(state);
    Vec::new()
}

/// The components form's `name` edit: the cell fields' labels show the new name (`v[1]`,
/// `A[1,2]`).
fn edit_grid_name(state: &mut AppState, index: usize) {
    let grid = match state.form.as_ref().map(|form| form.command.as_str()) {
        Some(VECTOR_ID) => Grid::Vector,
        Some(MATRIX_ID) => Grid::Matrix,
        _ => return,
    };
    let name = state
        .form
        .as_ref()
        .and_then(|form| form.fields.get(index))
        .map_or_else(String::new, |field| field.text.clone());
    let Some(form) = state.form.as_mut() else {
        return;
    };
    for field in form.fields.iter_mut() {
        if let Some((row, col)) = cell_coords(&field.name) {
            field.label = cell_label(&name, grid, row, col);
        }
    }
}

/// Whether `form` is a Vector/Matrix components form (its cells are `e:…` fields) rather than
/// the dimensions form.
fn is_components_form(form: &FormState) -> bool {
    form.fields.iter().any(|field| field.name.starts_with("e:"))
}

/// The components form's fields: the name, then one field per component (`e:i`) or cell
/// (`e:r:c`), labeled `v[i]` / `A[r,c]` (1-based) and pre-filled `0`.
fn components_fields(grid: Grid, name: &str, rows: usize, cols: Option<usize>) -> Vec<FormField> {
    let label = match grid {
        Grid::Vector => "Vector",
        Grid::Matrix => "Matrix",
    };
    let mut fields = vec![form::expr_field("name", label, name)];
    match grid {
        Grid::Vector => {
            for i in 0..rows {
                fields.push(form::expr_field(
                    &format!("e:{i}"),
                    &cell_label(name, grid, i, 0),
                    "0",
                ));
            }
        }
        Grid::Matrix => {
            for r in 0..rows {
                for c in 0..cols.unwrap_or(0) {
                    fields.push(form::expr_field(
                        &format!("e:{r}:{c}"),
                        &cell_label(name, grid, r, c),
                        "0",
                    ));
                }
            }
        }
    }
    fields
}

/// The label of the cell field `(row, col)` of a components form for `name`: `v[1]` for a
/// vector (col is 0), `A[1,2]` for a matrix, 1-based.
fn cell_label(name: &str, grid: Grid, row: usize, col: usize) -> String {
    match grid {
        Grid::Vector => format!("{name}[{}]", row + 1),
        Grid::Matrix => format!("{name}[{},{}]", row + 1, col + 1),
    }
}

/// The `(row, col)` a components field's name carries — `e:r:c` for a matrix, `e:i` (col 0) for
/// a vector — or `None` for any other field.
fn cell_coords(name: &str) -> Option<(usize, usize)> {
    let rest = name.strip_prefix("e:")?;
    let mut parts = rest.split(':');
    let row = parts.next()?.parse().ok()?;
    let col = parts.next().map_or(0, |part| part.parse().unwrap_or(0));
    Some((row, col))
}

// ---------------------------------------------------------------- shared helpers

/// The highlighted entry's preferred variable as text, blank when nothing is highlighted.
fn preferred_name(state: &AppState) -> String {
    highlighted_expr_ref(state)
        .and_then(preferred_variable)
        .map_or_else(String::new, |name| name.as_str().to_string())
}

/// An integer field in `min..=max`, showing `default`.
fn int_field(name: &str, label: &str, default: i64, min: i64, max: i64) -> FormField {
    form::field(
        name,
        label,
        FieldKind::Arg(ArgKind::Int { default, min, max }),
        default.to_string(),
    )
}

/// The integer field `name`'s value, within its `min..=max`; on a bad text its error is set to
/// `a whole number from <min> to <max>` and `None` is returned.
fn checked_int(form: &mut FormState, name: &str) -> Option<i64> {
    let (min, max) = match form.fields.iter().find(|f| f.name == name).map(|f| &f.kind) {
        Some(FieldKind::Arg(ArgKind::Int { min, max, .. })) => (*min, *max),
        _ => (i64::MIN, i64::MAX),
    };
    match form::field_text(form, name).parse::<i64>() {
        Ok(value) if (min..=max).contains(&value) => Some(value),
        _ => {
            set_error(form, name, &format!("a whole number from {min} to {max}"));
            None
        }
    }
}

/// The Declare form field `name`'s text as a declarable name, with the field's error set to
/// `error` when it is not one.
fn checked_name(
    state: &AppState,
    form: &mut FormState,
    field: &str,
    reject_builtin: bool,
    error: &'static str,
) -> Option<String> {
    match checked_name_text(state, &form::field_text(form, field), reject_builtin) {
        Ok(name) => Some(name),
        Err(()) => {
            set_error(form, field, error);
            None
        }
    }
}

/// The `text` as a declarable name: `Ok(name)` when it parses to one `Expr::Sym` that is not a
/// reserved constant — and, when `reject_builtin`, not a built-in function — else `Err(())`.
pub(crate) fn checked_name_text(
    state: &AppState,
    text: &str,
    reject_builtin: bool,
) -> Result<String, ()> {
    match parse_name(state, text) {
        Ok(Expr::Sym(name))
            if !CONSTANTS.contains(&name.as_str())
                && !(reject_builtin && is_builtin_function(name.as_str())) =>
        {
            Ok(name.as_str().to_string())
        }
        _ => Err(()),
    }
}

/// Appends `expr` as an authored entry with its canonical text as input — one undo step — and
/// highlights it.
fn append_entry(state: &mut AppState, expr: Expr) {
    let id = state.session.append(
        expr.clone(),
        Some(print_canonical(&expr)),
        Provenance::Authored,
    );
    state.highlight = Some(id);
}

/// The name field's text parsed as a name: in word mode, as the left side of `:=` is, so
/// `rate` is one name in character mode too.
pub(crate) fn parse_name(state: &AppState, text: &str) -> Result<Expr, acas_expr::ParseError> {
    let ctx = acas_expr::parser::ParseContext {
        input_mode: acas_expr::parser::InputMode::Word,
        ..state.session.parse_context()
    };
    parse(text.trim(), &ctx)
}

// ---------------------------------------------------------------- the fields

/// The Domain choice's options, in the form's order: Value, Integer, Real, Complex.
fn domain_options() -> Vec<ChoiceOption> {
    vec![
        opt("Value", 'v', None),
        opt("Integer", 'i', None),
        opt("Real", 'r', None),
        opt("Complex", 'c', None),
    ]
}

/// The Interval choice's options, in the form's order: All, Positive, Negative, Nonpositive,
/// Nonnegative (All first, with Derive's letters — nonpoSitive `s`, nonneGative `g`).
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

/// The domain and interval labels of `name`'s current declaration:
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
