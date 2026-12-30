//! The Declare menu's forms: Declare ▸ Variable… / Function… / Vector… / Matrix…
//! (`declare.variable`, `declare.function`, `declare.vector`, `declare.matrix`) each open an App
//! form — one command per action on the `D` prefix, as the Calculus menu does (`D V`, `D F`,
//! `D R`, `D M`).
//!
//! - Variable prompts, in order: `name` — an expression field, starting as the
//!   highlighted entry's preferred variable (blank when nothing is highlighted); `domain` —
//!   Value (v) / Integer (i) / Real (r) / Complex (c); `interval` — All (a) / Positive (p) /
//!   Negative (n) / Nonpositive (s) / Nonnegative (g) / Range (r); `bounds` — an ordinary text
//!   field, `(0, inf)` by default, read only for the Range interval; `value` — an expression
//!   field, blank; only for the Value domain. The domain, interval and bounds start at the
//!   name's current declaration — the latest `Declare` entry for that name, `Real` / `All` /
//!   `(0, inf)` when there is none — and are set again whenever the `name` field is edited.
//!   With Range, submit reads the Bounds field as the interval of the typed declaration
//!   `name :∈ Domain bounds` (`b :∈ Real (1, inf)`), so the form accepts what a typed
//!   declaration accepts; a bad bound is the `bounds` field's error `an interval like (1, inf)`.
//!   `bounds` is enabled only for a Real or Integer domain with the Range interval, `value` only
//!   for the Value domain (see [`sync_variable_fields`]); a disabled field keeps its text and
//!   is skipped by the focus keys.
//! - Function: `name` — `params` — `body`. Submit appends `f(x, y) := body`, which registers the
//!   name as a function of that arity, so `f(…)` parses as a call afterwards.
//! - Vector and Matrix ask the dimensions first (`size`, or `rows` and `cols`), then open a
//!   second form with one field per component (`v[1]`…) or cell (`A[1,2]`…), pre-filled `0`;
//!   submit appends `v := [a, b, …]` / `A := [[…], …]`. A components form's cell fields are
//!   named `e:<row>` / `e:<row>:<col>` (0-based, [`CELL_PREFIX`]) — only that form's fields
//!   carry the prefix, which is how the two forms are told apart.
//!
//! On every form the name must parse to one `Expr::Sym` that is not a reserved constant (`pi`,
//! `e`, `i`, `inf`) — a function's name also not a built-in function — else the `name` field
//! gets the error `a variable name` / `a function name`. The parameters must be distinct
//! variable names, the body an expression, and each component or cell an expression; a bad
//! field gets the error and the submit is refused, the form staying open
//! ([`form::refuse_submit`]). A submitted definition is appended with `Provenance::Authored` and
//! its canonical text as input — one undo step — highlighted, and the form closes back to the
//! mode it came from (a dimensions form opens the components form instead, keeping the mode).

use crate::localize;
use acas_expr::build::{call, declare, define, list, matrix, sym};
use acas_expr::names::{
    CONSTANTS, DECLARATION_DOMAINS, DECLARATION_INTERVALS, DECLARATION_RANGE, capitalize_first,
    is_builtin_function,
};
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::relation::is_relation_or_chain;
use acas_expr::{Expr, print_canonical};
use acas_i18n::Lang;

use crate::defaults::preferred_variable;
use crate::effect::Effect;
use crate::form::{self, FormField, FormState};
use crate::registry::opt;
use crate::spec::{ChoiceOption, CommandId, CommandSpec};
use crate::state::AppState;
use crate::update::{append_authored, highlighted_expr_ref};

/// The id of Declare ▸ Variable….
pub(crate) const VARIABLE_ID: &str = "declare.variable";
/// The id of Declare ▸ Function….
pub(crate) const FUNCTION_ID: &str = "declare.function";
/// The id of Declare ▸ Vector….
pub(crate) const VECTOR_ID: &str = "declare.vector";
/// The id of Declare ▸ Matrix….
pub(crate) const MATRIX_ID: &str = "declare.matrix";

/// The vector form's Size field: `(default, min, max)`. The max keeps the components form
/// within a normal window's height (the form panel sizes to its content and clips what exceeds
/// the window).
const SIZE_FIELD: (i64, i64, i64) = (2, 1, 16);
/// The matrix form's Rows and Cols fields: `(default, min, max)`. The max keeps the cells
/// form within a normal window's height (see [`SIZE_FIELD`]).
const DIM_FIELD: (i64, i64, i64) = (2, 1, 4);
/// The components form's cell fields' name prefix: `e:<row>` for a vector, `e:<row>:<col>`
/// for a matrix (0-based). Only the components form's fields carry it.
const CELL_PREFIX: &str = "e:";

/// The Bounds field's initial text: the example range `(0, inf)`, which stores as `positive`.
const EXAMPLE_BOUNDS: &str = "(0, inf)";

/// The Declare kind of a command id.
#[derive(Clone, Copy)]
enum Kind {
    Variable,
    Function,
    Grid(Grid),
}

/// The Declare kind of the command `id`: `None` for any other command.
fn kind_of(id: &str) -> Option<Kind> {
    Some(match id {
        VARIABLE_ID => Kind::Variable,
        FUNCTION_ID => Kind::Function,
        VECTOR_ID => Kind::Grid(Grid::Vector),
        MATRIX_ID => Kind::Grid(Grid::Matrix),
        _ => return None,
    })
}

/// A grid declaration: a vector (one dimension) or a matrix (rows × cols).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Grid {
    Vector,
    Matrix,
}

impl Grid {
    /// The command id of this grid's declare form.
    fn id(self) -> &'static str {
        match self {
            Grid::Vector => VECTOR_ID,
            Grid::Matrix => MATRIX_ID,
        }
    }

    /// The name field's label of this grid's forms.
    fn label(self) -> &'static str {
        match self {
            Grid::Vector => "Vector",
            Grid::Matrix => "Matrix",
        }
    }

    /// The `(default, min, max)` of this grid's dimension fields.
    fn dim_range(self) -> (i64, i64, i64) {
        match self {
            Grid::Vector => SIZE_FIELD,
            Grid::Matrix => DIM_FIELD,
        }
    }
}

/// Opens the Declare form of the command `id` — Variable, Function, Vector or Matrix (see the
/// module docs); any other id opens the variable form.
pub(crate) fn open(state: &mut AppState, id: &str) {
    match kind_of(id) {
        Some(Kind::Function) => open_function(state),
        Some(Kind::Grid(grid)) => open_size(state, grid),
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
    let Some(kind) = kind_of(form.command.as_str()) else {
        return;
    };
    if !form
        .fields
        .get(index)
        .is_some_and(|field| field.name == "name")
    {
        return;
    }
    match kind {
        Kind::Variable => edit_variable_name(state, index),
        Kind::Grid(grid) => {
            if state.form.as_ref().is_some_and(is_components_form) {
                edit_grid_name(state, index, grid);
            }
        }
        Kind::Function => {}
    }
}

/// `form.submit` of a Declare form (see the module docs), dispatched on the form's command.
pub(crate) fn submit(state: &mut AppState, spec: &CommandSpec, form: FormState) -> Vec<Effect> {
    match kind_of(spec.id.as_str()) {
        Some(Kind::Function) => submit_function(state, spec, form),
        Some(Kind::Grid(grid)) => submit_size(state, spec, form, grid),
        _ => submit_variable(state, spec, form),
    }
}

// ---------------------------------------------------------------- Variable

/// Declare ▸ Variable…: prompts — name, domain, interval, bounds, value (see the
/// module docs).
fn open_variable(state: &mut AppState) {
    let name = preferred_name(state);
    let (domain, interval, bounds) = current_declaration(state, &name);
    let fields = vec![
        form::expr_field("name", "Variable", name),
        form::choice_field("domain", "Domain", domain_options(), &domain),
        form::choice_field("interval", "Interval", interval_options(), &interval),
        form::expr_field("bounds", "Bounds", bounds),
        form::expr_field("value", "Value", ""),
    ];
    form::open_fields(state, CommandId::new(VARIABLE_ID), fields);
    sync_variable_fields(state);
}

/// Enables the Variable form's `bounds` field only for a Real or Integer domain with the
/// Range interval, and its `value` field only for the Value domain; a no-op on any other form.
/// Called whenever a choice or the name changes.
pub(crate) fn sync_variable_fields(state: &mut AppState) {
    let Some(form) = state.form.as_mut() else {
        return;
    };
    if form.command.as_str() != VARIABLE_ID {
        return;
    }
    let domain = form::field_text(form, "domain");
    let range = form::field_text(form, "interval") == "Range";
    for field in &mut form.fields {
        match field.name.as_str() {
            "bounds" => field.enabled = range && matches!(domain.as_str(), "Real" | "Integer"),
            "value" => field.enabled = domain == "Value",
            _ => {}
        }
    }
}

/// The Variable form's `name` edit: the `domain`, `interval` and `bounds` fields are set again
/// from the edited name's current declaration (`Real` / `All` / `(0, inf)` when it has none).
fn edit_variable_name(state: &mut AppState, index: usize) {
    let Some(form) = state.form.as_ref() else {
        return;
    };
    let name = form.fields[index].text.clone();
    let (domain, interval, bounds) = current_declaration(state, &name);
    let Some(form) = state.form.as_mut() else {
        return;
    };
    set_text(form, "domain", &domain);
    set_text(form, "interval", &interval);
    set_text(form, "bounds", &bounds);
}

/// `form.submit` of the Variable form: the name must parse to one `Expr::Sym` that is not a
/// reserved constant, else the `name` field gets the error `a variable name` and the submit is
/// refused. With the Value domain the `value` field must parse to an expression (else its error
/// `an expression`) and the definition `name := value` is appended; Complex takes no interval
/// (else the `interval` field's error `Complex takes no interval`); with the Range interval the
/// `bounds` field must give a declaration — `name :∈ Domain bounds` parsed as typed, else its
/// error `an interval like (1, inf)` — otherwise the declaration `declare(name, domain,
/// interval)` is appended.
fn submit_variable(state: &mut AppState, spec: &CommandSpec, mut form: FormState) -> Vec<Effect> {
    let ctx = state.session.parse_context();
    let Some(name) = checked_name(
        state,
        &mut form,
        "name",
        false,
        &state.tr("msg-variable-name", "a variable name"),
    ) else {
        return form::refuse_submit(state, spec, form);
    };
    let domain = form::field_text(&form, "domain");
    let expr = if domain == "Value" {
        match parse(&form::field_text(&form, "value"), &ctx) {
            Ok(value) => define(sym(&name), value),
            Err(_) => {
                set_error(
                    &mut form,
                    "value",
                    &state.tr("msg-an-expression", "an expression"),
                );
                return form::refuse_submit(state, spec, form);
            }
        }
    } else {
        let interval = form::field_text(&form, "interval");
        if domain == "Complex" && interval != "All" {
            set_error(
                &mut form,
                "interval",
                &state.tr("msg-complex-no-interval", "Complex takes no interval"),
            );
            return form::refuse_submit(state, spec, form);
        }
        if interval == "Range" {
            // The Bounds field gives the declaration as a typed one: `b :∈ Real (1, inf)`.
            let bounds = form::field_text(&form, "bounds");
            match parse_declaration(&name, &domain, &bounds, &ctx) {
                Some(expr) => expr,
                None => {
                    set_error(
                        &mut form,
                        "bounds",
                        &state.tr("msg-interval-example", "an interval like (1, inf)"),
                    );
                    return form::refuse_submit(state, spec, form);
                }
            }
        } else {
            // Not Range, so the interval is one of the five stored words.
            declare(
                &name,
                word_of(&domain, DECLARATION_DOMAINS, "real"),
                word_of(&interval, DECLARATION_INTERVALS, "all"),
            )
        }
    };
    append(state, expr);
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
    let Some(name) = checked_name(
        state,
        &mut form,
        "name",
        true,
        &state.tr("msg-function-name", "a function name"),
    ) else {
        return form::refuse_submit(state, spec, form);
    };
    let params_text = form::field_text(&form, "params");
    let Some(params) = form::parse_syms(&params_text, &word_ctx(state)) else {
        set_error(
            &mut form,
            "params",
            &state.tr("msg-variable-names", "variable names separated by commas"),
        );
        return form::refuse_submit(state, spec, form);
    };
    let mut sorted = params.clone();
    sorted.sort();
    sorted.dedup();
    if params.is_empty() {
        set_error(
            &mut form,
            "params",
            &state.tr("msg-one-parameter", "at least one parameter"),
        );
        return form::refuse_submit(state, spec, form);
    }
    if sorted.len() != params.len()
        || params
            .iter()
            .any(|param| CONSTANTS.contains(&param.as_str()) || is_builtin_function(param))
    {
        set_error(
            &mut form,
            "params",
            &state.tr(
                "msg-distinct-variables",
                "distinct variable names separated by commas",
            ),
        );
        return form::refuse_submit(state, spec, form);
    }
    let ctx = state.session.parse_context();
    let body = match parse(&form::field_text(&form, "body"), &ctx) {
        Ok(body) => body,
        Err(_) => {
            set_error(
                &mut form,
                "body",
                &state.tr("msg-an-expression", "an expression"),
            );
            return form::refuse_submit(state, spec, form);
        }
    };
    let expr = define(
        call(&name, params.iter().map(|param| sym(param)).collect()),
        body,
    );
    append(state, expr);
    form::close(state);
    Vec::new()
}

// ---------------------------------------------------------------- Vector and Matrix

/// Declare ▸ Vector…/Matrix… first form: name — size, or name — rows — cols.
fn open_size(state: &mut AppState, grid: Grid) {
    let (default, min, max) = grid.dim_range();
    let mut fields = vec![form::expr_field(
        "name",
        grid.label(),
        preferred_name(state),
    )];
    match grid {
        Grid::Vector => fields.push(form::int_field("size", "Size", default, min, max)),
        Grid::Matrix => {
            fields.push(form::int_field("rows", "Rows", default, min, max));
            fields.push(form::int_field("cols", "Cols", default, min, max));
        }
    }
    form::open_fields(state, CommandId::new(grid.id()), fields);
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
    let Some(name) = checked_name(
        state,
        &mut form,
        "name",
        false,
        &state.tr("msg-variable-name", "a variable name"),
    ) else {
        return form::refuse_submit(state, spec, form);
    };
    let (_, min, max) = grid.dim_range();
    let (rows_field, cols_field) = match grid {
        Grid::Vector => ("size", None),
        Grid::Matrix => ("rows", Some("cols")),
    };
    let Some(rows) = checked_int(state.lang(), &mut form, rows_field, min, max) else {
        return form::refuse_submit(state, spec, form);
    };
    let cols = match cols_field {
        Some(field) => match checked_int(state.lang(), &mut form, field, min, max) {
            Some(cols) => Some(cols),
            None => return form::refuse_submit(state, spec, form),
        },
        None => None,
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
/// appended as one undo step, highlighted, and the form closes. The cell fields come in
/// row-major order, so a matrix's rows are filled in column order without sorting.
fn submit_components(
    state: &mut AppState,
    spec: &CommandSpec,
    mut form: FormState,
    grid: Grid,
) -> Vec<Effect> {
    let Some(name) = checked_name(
        state,
        &mut form,
        "name",
        false,
        &state.tr("msg-variable-name", "a variable name"),
    ) else {
        return form::refuse_submit(state, spec, form);
    };
    let ctx = state.session.parse_context();
    let cells: Vec<(usize, usize, String)> = form
        .fields
        .iter()
        .enumerate()
        .filter_map(|(index, field)| {
            cell_coords(&field.name).map(|(row, _)| (index, row, field.text.clone()))
        })
        .collect();
    let mut items: Vec<Expr> = Vec::with_capacity(cells.len());
    let mut rows: Vec<Vec<Expr>> = Vec::new();
    for (index, row, text) in cells {
        match parse(text.trim(), &ctx) {
            Ok(expr) if matches!(grid, Grid::Matrix) && is_relation_or_chain(&expr) => {
                let field_name = form.fields[index].name.clone();
                set_error(
                    &mut form,
                    &field_name,
                    &state.tr(
                        "msg-expression-not-relation",
                        "an expression, not a relation",
                    ),
                );
                return form::refuse_submit(state, spec, form);
            }
            Ok(expr) => match grid {
                Grid::Vector => items.push(expr),
                Grid::Matrix => {
                    while rows.len() <= row {
                        rows.push(Vec::new());
                    }
                    rows[row].push(expr);
                }
            },
            Err(_) => {
                let field_name = form.fields[index].name.clone();
                set_error(
                    &mut form,
                    &field_name,
                    &state.tr("msg-an-expression", "an expression"),
                );
                return form::refuse_submit(state, spec, form);
            }
        }
    }
    let expr = match grid {
        Grid::Vector => define(sym(&name), list(items)),
        Grid::Matrix => define(sym(&name), matrix(rows)),
    };
    append(state, expr);
    form::close(state);
    Vec::new()
}

/// The components form's `name` edit: the cell fields' labels show the new name (`v[1]`,
/// `A[1,2]`).
fn edit_grid_name(state: &mut AppState, index: usize, grid: Grid) {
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

/// Whether `form` is a Vector/Matrix components form (its cells carry [`CELL_PREFIX`]) rather
/// than the dimensions form.
fn is_components_form(form: &FormState) -> bool {
    form.fields
        .iter()
        .any(|field| field.name.starts_with(CELL_PREFIX))
}

/// The components form's fields: the name, then one field per component (`e:<i>`) or cell
/// (`e:<r>:<c>`), labeled `v[i]` / `A[r,c]` (1-based) and pre-filled `0`.
fn components_fields(grid: Grid, name: &str, rows: usize, cols: Option<usize>) -> Vec<FormField> {
    let mut fields = vec![form::expr_field("name", grid.label(), name)];
    match grid {
        Grid::Vector => {
            for i in 0..rows {
                fields.push(form::expr_field(
                    &format!("{CELL_PREFIX}{i}"),
                    &cell_label(name, grid, i, 0),
                    "0",
                ));
            }
        }
        Grid::Matrix => {
            if let Some(cols) = cols {
                for r in 0..rows {
                    for c in 0..cols {
                        fields.push(form::expr_field(
                            &format!("{CELL_PREFIX}{r}:{c}"),
                            &cell_label(name, grid, r, c),
                            "0",
                        ));
                    }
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

/// The `(row, col)` a cell field's name carries — `e:<row>:<col>` for a matrix, `e:<row>` (col
/// 0) for a vector — or `None` for any other name. Only [`components_fields`] builds cell
/// names, so both parts parse.
fn cell_coords(name: &str) -> Option<(usize, usize)> {
    let rest = name.strip_prefix(CELL_PREFIX)?;
    let mut parts = rest.split(':');
    let row = parts.next()?.parse().ok()?;
    let col = match parts.next() {
        Some(part) => part.parse().ok()?,
        None => 0,
    };
    Some((row, col))
}

// ---------------------------------------------------------------- shared helpers

/// The highlighted entry's preferred variable as text, blank when nothing is highlighted.
fn preferred_name(state: &AppState) -> String {
    highlighted_expr_ref(state)
        .and_then(preferred_variable)
        .map_or_else(String::new, |name| name.as_str().to_string())
}

/// The integer field `name`'s value within `min..=max`, as `usize`; on a bad text its error is
/// set (see [`form::parse_int`]) and `None` is returned.
fn checked_int(lang: Lang, form: &mut FormState, name: &str, min: i64, max: i64) -> Option<usize> {
    match form::parse_int(lang, &form::field_text(form, name), min, max) {
        Ok(value) => usize::try_from(value).ok(),
        Err(message) => {
            set_error(form, name, &message);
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
    error: &str,
) -> Option<String> {
    match checked_name_text(state, &form::field_text(form, field), reject_builtin) {
        Ok(name) => Some(name),
        Err(_) => {
            set_error(form, field, error);
            None
        }
    }
}

/// Why a text is not a declarable name: it is not one name, it is a reserved constant, or — when
/// the caller rejects built-ins — it is a built-in function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NameError {
    /// The text does not parse to one `Expr::Sym`.
    NotAName,
    /// The name is one of [`CONSTANTS`] (`pi`, `e`, `i`, `inf`, …).
    Reserved(String),
    /// The name is a built-in function.
    Builtin(String),
}

/// The `text` as a declarable name: `Ok(name)` when it parses to one `Expr::Sym` that is not a
/// reserved constant — and, when `reject_builtin`, not a built-in function — else the
/// [`NameError`] saying why. A built-in function name does not parse to a `Sym` (it needs an
/// argument), so the text itself is checked for one first.
pub(crate) fn checked_name_text(
    state: &AppState,
    text: &str,
    reject_builtin: bool,
) -> Result<String, NameError> {
    let trimmed = text.trim();
    if reject_builtin && is_builtin_function(trimmed) {
        return Err(NameError::Builtin(trimmed.to_owned()));
    }
    match form::parse_sym(text, &word_ctx(state)) {
        Some(name) if CONSTANTS.contains(&name.as_str()) => Err(NameError::Reserved(name)),
        Some(name) => Ok(name),
        None => Err(NameError::NotAName),
    }
}

/// Appends `expr` as an authored entry with its canonical text as input — one undo step — and
/// highlights it.
fn append(state: &mut AppState, expr: Expr) {
    let input = print_canonical(&expr);
    if let Err(error) = append_authored(state, expr, Some(input)) {
        let error = localize::parse_kind(state.lang(), &error);
        state.error(state.trf(
            "msg-declare-failed",
            &[("error", &error)],
            &format!("Declare: {error}"),
        ));
    }
}

/// The parse context in word mode, as the left side of `:=` is parsed, so `rate` is one name in
/// character mode too.
fn word_ctx(state: &AppState) -> ParseContext<'_> {
    ParseContext {
        input_mode: InputMode::Word,
        ..state.session.parse_context()
    }
}

/// The name field's text parsed as a name, in word mode (see [`word_ctx`]).
pub(crate) fn parse_name(state: &AppState, text: &str) -> Result<Expr, acas_expr::ParseError> {
    parse(text.trim(), &word_ctx(state))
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
/// Nonnegative, Range (All first, with letters — nonpoSitive `s`, nonneGative `g`;
/// Range `r` reads the Bounds field). Each label is its stored word capitalized (`All` is
/// `all`, `Range` is [`DECLARATION_RANGE`]).
fn interval_options() -> Vec<ChoiceOption> {
    vec![
        opt("All", 'a', None),
        opt("Positive", 'p', None),
        opt("Negative", 'n', None),
        opt("Nonpositive", 's', None),
        opt("Nonnegative", 'g', None),
        opt("Range", 'r', None),
    ]
}

/// The stored interval words the Interval choice's labels map to and from: the five
/// [`DECLARATION_INTERVALS`] plus [`DECLARATION_RANGE`], which stores its two bounds as two
/// more children of the `Declare` node and so is not one of [`DECLARATION_INTERVALS`].
fn interval_words() -> Vec<&'static str> {
    DECLARATION_INTERVALS
        .iter()
        .copied()
        .chain([DECLARATION_RANGE])
        .collect()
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

/// The domain label, interval label and bounds text of `name`'s current declaration:
/// the latest `Declare` entry for that name in the session, `("Real", "All", "(0, inf)")`
/// when there is none — or when `name` does not parse to a variable. A Range declaration's
/// bounds are the interval part of its canonical text (`(1, inf)`, `[-1/2, 7)` — the text
/// after the leading `name :∈ Domain `); any other interval has the example bounds.
fn current_declaration(state: &AppState, name: &str) -> (String, String, String) {
    let expr = match parse_name(state, name) {
        Ok(Expr::Sym(name)) => state.session.declaration_expr(name.as_str()),
        _ => None,
    };
    let Some(expr) = expr else {
        return default_declaration();
    };
    let Some((_, domain, interval)) = expr.declaration() else {
        return default_declaration();
    };
    let bounds = if interval == DECLARATION_RANGE {
        range_bounds(expr, domain)
    } else {
        EXAMPLE_BOUNDS.to_string()
    };
    (
        label_of(domain, DECLARATION_DOMAINS, "Real"),
        label_of(interval, &interval_words(), "All"),
        bounds,
    )
}

/// The `("Real", "All", "(0, inf)")` the Variable form shows for a name with no declaration.
fn default_declaration() -> (String, String, String) {
    (
        "Real".to_string(),
        "All".to_string(),
        EXAMPLE_BOUNDS.to_string(),
    )
}

/// The interval part of a range declaration's canonical text: `(1, inf)`, `[-1/2, 7)` — the
/// text after the leading `name :∈ Domain `, with the separating space trimmed.
fn range_bounds(expr: &Expr, domain: &str) -> String {
    print_canonical(expr)
        .split_once(" :∈ ")
        .and_then(|(_, rest)| rest.strip_prefix(&capitalize_first(domain)))
        .map_or_else(
            || EXAMPLE_BOUNDS.to_string(),
            |interval| interval.trim().to_string(),
        )
}

/// The typed declaration `name :∈ domain interval` as an expression, parsed with `ctx`:
/// `Some(expr)` when the text parses as a declaration, `None` otherwise. An empty `interval`
/// is malformed too — the bare `name :∈ domain` would parse as All.
pub(crate) fn parse_declaration(
    name: &str,
    domain: &str,
    interval: &str,
    ctx: &ParseContext,
) -> Option<Expr> {
    if interval.trim().is_empty() {
        return None;
    }
    parse(&format!("{name} :∈ {domain} {interval}"), ctx)
        .ok()
        .filter(|expr| expr.declaration().is_some())
}

// ---------------------------------------------------------------- setting the fields back

/// Sets the field `name`'s text to `text` and clears its error.
fn set_text(form: &mut FormState, name: &str, text: &str) {
    if let Some(field) = form.fields.iter_mut().find(|f| f.name == name) {
        field.text = text.to_string();
        field.error = None;
    }
}

/// Sets the field `name`'s error to `message`.
fn set_error(form: &mut FormState, name: &str, message: &str) {
    if let Some(field) = form.fields.iter_mut().find(|f| f.name == name) {
        field.error = Some(message.to_string());
    }
}
