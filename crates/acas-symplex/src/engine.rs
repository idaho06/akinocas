//! The symplex engine.

use acas_i18n::Text;
use std::borrow::Cow;
use std::collections::BTreeSet;

use acas_engine::{
    AngleUnit, Branch, CancelToken, Capabilities, Engine, EngineError, EngineOp, EngineOutput,
    EngineRequest, EngineResponse, Env, EvalSettings, Precision, SimplifyOptions,
};
use acas_expr::build::sym;
use acas_expr::names::{constant_meaning, reserved_bound_variable, reserved_variable_message};
use acas_expr::{Expr, Head, Name, print_canonical};

use crate::bound_names::BoundNames;
use crate::context::{
    in_radians, interval_bound_in_radians, radian_settings, rescaled_variables, resolve_units,
    result_to_degrees, to_degrees, to_radians,
};
use crate::ops::lists::{EvalMode, Remarks};
use crate::present::present;
use crate::{ConvertError, ops};

/// The symplex computer algebra engine.
///
/// Each request runs in a fresh symplex context. Our AST is converted with [`crate::to_tree`],
/// computed, converted back with [`crate::from_tree`] and shown with [`crate::present`].
#[derive(Debug, Default)]
pub struct SymplexEngine;

impl SymplexEngine {
    /// A new engine.
    pub fn new() -> Self {
        Self
    }
}

impl Engine for SymplexEngine {
    /// The symplex boundary of a request: definitions expand and units resolve here, in every
    /// expression of the operation, so no operation sees them. A ranged binder's variable runs
    /// over the limits its node gives it, so a declared range of its name is dropped here too:
    /// the variable is renamed to a fresh name declared with the narrowed domain, and the
    /// results are renamed back (see `bound_names`). In degree mode the angles
    /// convert once here too: every expression goes to radians (see `in_radians`), the
    /// operation runs with radian settings (see `radian_settings`) so no inner pass
    /// converts anything, and each result comes back in degrees (see `to_degrees`) —
    /// Approximate excepted, which keeps its own path (it converts each subterm it values to
    /// radians itself, see `to_radians`, and simplifies first what has no direct value or holds
    /// a matrix function of a square matrix, see `approximate_simplified`). A
    /// variable that occurs only inside angle arguments goes in as its radians self
    /// `t = x*pi/180` (see `rescaled_variables`), so the engine sees multiples of an angle,
    /// and its results convert back (see `result_to_degrees`). After a successful operation
    /// the results are expanded again and the session's precision applied to them. The cancel
    /// token is not used yet (the worker enforces the time limit). Conversion errors map to
    /// `Unsupported` (the engine cannot hold the input) and `Internal` (a malformed tree).
    fn run(&mut self, req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        let mut op = expand_op(&req.op, &req.env)?;
        // A reserved constant as a binder's variable (`sum(i, i, 1, 3)` in a saved file or a GUI
        // form) is refused here, for every operation and anywhere in the tree.
        for expr in op.exprs_mut() {
            if let Some(name) = reserved_bound_variable(expr) {
                return Err(EngineError::Unsupported(reserved_variable(name)));
            }
        }
        // A ranged binder's variable runs over the limits its node gives it, so a declared
        // range of its name says nothing about it: the variable is renamed to a fresh name
        // declared with the narrowed domain, and the results are renamed back.
        let mut bound_names = BoundNames::new(&op, &req.settings, &req.env);
        let settings = bound_names.rename_op(&mut op, &req.settings);
        let mut output = run_operation(op, &req.env, &settings)?;
        bound_names.restore(&mut output);
        Ok(output)
    }

    /// The union of all operation modules' capabilities.
    fn capabilities(&self) -> Capabilities {
        let all = [
            ops::simplify::capabilities(),
            ops::expand::capabilities(),
            ops::factor::capabilities(),
            ops::approximate::capabilities(),
            ops::solve::capabilities(),
            ops::solve_general::capabilities(),
            ops::check::capabilities(),
        ];
        Capabilities(all.into_iter().flatten().collect())
    }
}

/// The rest of the request boundary, under the settings the operation runs with: the units
/// resolve, the degree-mode boundary converts every expression to radians and each result
/// back, the plan's list, operand and integer passes run, the operation itself runs, the
/// conditions of the piecewise calls in its results are tidied (see [`ops::tidy_conditions`])
/// before any warning reads them, the notes and warnings the command walks collect —
/// including the structured parameter warnings of the solve calls they evaluated, formatted
/// like a top-level solve's own — join the output's note and warning, the special-values
/// warnings of the matrix calls in the expression as asked join the output's warning (Check
/// excepted), the warnings for an argument of the wrong kind left in a result join it too
/// (Check and the solve operations excepted), and a successful output is expanded with `env`'s
/// definitions again and precision-applied.
fn run_operation(op: EngineOp, env: &Env, session: &EvalSettings) -> EngineResponse {
    let mut op = resolve_units_op(op, session);
    let plan = OpPlan::of(&op, session);
    let radian = (session.angle_unit == AngleUnit::Degree && plan.degree_boundary)
        .then(|| radian_settings(session));
    // The rescaled variables are decided once per request, over all of the operation's
    // expressions, before any conversion rewrites them.
    let rescaled = if radian.is_some() {
        rescaled_variables(&op_exprs(&op), session)
    } else {
        BTreeSet::new()
    };
    if radian.is_some() {
        for expr in op.exprs_mut() {
            *expr = in_radians(expr, &rescaled);
        }
        scale_interval(&mut op, &rescaled);
    }
    let settings = radian.as_ref().unwrap_or(session);
    // The refusal runs before the lists and operand passes: evaluating them replaces a
    // call such as `rank` by its value for general parameters, which hides an unknown
    // inside the call.
    if let Some(vars) = solve_vars(&op) {
        ops::solve::refuse_unknown_inside_generic_call(op.expr(), vars)?;
    }
    // Read before evaluation too: a Check of such a relation has no verdict.
    let generic_call = match &op {
        EngineOp::Check(expr) => ops::solve::parameter_of_a_generic_call(expr)
            .map(|(parameter, call)| (parameter.to_owned(), call.to_owned())),
        _ => None,
    };
    // Kept for what speaks of the relation as asked: an undecided Check echoes it, an
    // unknown of Solve occurs in it even when evaluating it cancels the unknown, and the
    // special-values analysis reads the matrix calls in it. The clone sits before the list
    // pass, which can expand a generator around a call and so hide it; every operation that
    // reads `asked` runs no list pass, so the position changes nothing for them.
    let asked = op.expr().clone();
    // The notes and warnings the command walks collect: the expression form has no channel
    // of its own, so the engine hands them to the output below.
    let mut remarks = Remarks::default();
    let op = evaluate_lists(op, &plan, settings, &mut remarks)?;
    let mut warnings = Vec::new();
    let op = evaluate_operands(op, &plan, settings, &mut warnings)?;
    let op = evaluate_integers(op, &plan, settings);
    let op = rewrite_bessel(op, &plan);
    refuse_absent_unknown(&asked, &op, &plan)?;
    // What a Solve leaves for its parameter warnings, filled by the operation itself.
    let mut findings = ops::solve::SolveFindings::default();
    let mut output = match &op {
        EngineOp::Simplify { expr, options } => evaluate_deferred(
            ops::simplify::run(expr, options, settings)?,
            settings,
            &mut remarks,
        ),
        EngineOp::Expand { expr, vars } => ops::expand::run(expr, vars, settings),
        EngineOp::Factor { expr, amount, vars } => ops::factor::run(expr, *amount, vars, settings),
        EngineOp::Approximate { expr, digits } => {
            // Some calls on a list are valued only by the matrix pass, which the
            // simplification below runs with no readability limit; the direct walk leaves them
            // as typed, so such an expression is simplified first.
            if ops::matrix::holds_matrix_pass_call(expr) {
                approximate_simplified(expr, *digits, settings, &mut remarks)
            } else {
                match ops::approximate::run(expr, *digits, settings) {
                    Err(
                        error @ (EngineError::Unsupported(_)
                        | EngineError::Math(_)
                        | EngineError::TooLarge(_)),
                    ) => approximate_simplified(expr, *digits, settings, &mut remarks)
                        .map_err(|_| error),
                    output => output,
                }
            }
        }
        EngineOp::Solve { expr, vars } => {
            ops::solve::run_with_analysis(expr, &asked, vars, settings, &mut findings)
        }
        EngineOp::SolveGeneral {
            expr,
            var,
            interval,
        } => ops::solve_general::run(
            expr,
            var.as_ref(),
            interval.as_ref(),
            settings,
            &mut findings,
        ),
        EngineOp::Check(expr) => {
            let verdict = match &generic_call {
                Some((parameter, call)) => ops::check::Verdict::Undecided(text!(
                    "msg-engine-undecided-general",
                    "could not decide: the value of {call} is the one for general {parameter}",
                    call,
                    parameter
                )),
                None => ops::check::decide(expr, settings)?,
            };
            // The relation as asked, its integer calls evaluated: what an undecided Check
            // echoes, and what a located verdict echoes with its note.
            let echo =
                || ops::integers::evaluate(&asked, settings).unwrap_or_else(|| asked.clone());
            let (result, note) = match verdict {
                ops::check::Verdict::True => (sym("true"), None),
                ops::check::Verdict::False => (sym("false"), None),
                ops::check::Verdict::TrueWhere(values) => (
                    sym("true"),
                    Some(format_check_holds_where(values, &rescaled, radian.as_ref())),
                ),
                ops::check::Verdict::TrueOn { name, pieces } => (
                    echo(),
                    Some(format_true_on(&name, &pieces, &rescaled, radian.as_ref())),
                ),
                ops::check::Verdict::Undecided(note) => (echo(), Some(note)),
            };
            Ok(EngineOutput {
                results: vec![result],
                note,
                warning: None,
            })
        }
    }?;
    // The conditions of the piecewise calls symplex returned are tidied here, before any
    // warning reads the results: an unpaired final `nan` drops out, so the undefined warning
    // stays silent for an answer that means it (see [`ops::tidy_conditions`]).
    for result in &mut output.results {
        *result = ops::tidy_conditions::tidy_answer(result, &asked, settings);
    }
    // The notes the command walks collected: a solve or optimization call's answer carries
    // one, and the expression form has no channel of its own.
    if let Some(collected) = ops::simplify::joined_warnings(&remarks.notes) {
        output.note = Text::join(output.note.take().into_iter().chain([collected]), "; ");
    }
    // The warnings the command walks collected join the operation's own.
    warnings.append(&mut remarks.warnings);
    // The structured parameter warnings of the solve calls the walk evaluated, formatted like
    // a top-level solve's own below, each silent over the condition cap when its solve had
    // results.
    for collected in remarks.solve_warnings.drain(..) {
        warnings.extend(format_special_warning(
            collected.warning,
            &rescaled,
            radian.as_ref(),
            collected.had_results,
        ));
    }
    // The matrix calls whose answer is the one for general parameter values name the values to
    // check. Check is left out: it already says it cannot decide such a call.
    if !matches!(&op, EngineOp::Check(_)) {
        for warning in ops::special_values::warnings(&asked, settings) {
            warnings.extend(format_special_warning(
                warning,
                &rescaled,
                radian.as_ref(),
                false,
            ));
        }
    }
    // The warnings for an answer a reader may not expect: a result unbounded or undefined
    // though the expression as asked is neither, a principal root where a real one exists,
    // and an argument of the wrong kind left in a result. Approximate and Check count as
    // Branch Principal.
    let (special_values, real_roots) = match &op {
        EngineOp::Simplify { options, .. } => (true, options.branch == Branch::Principal),
        EngineOp::Expand { .. } | EngineOp::Factor { .. } => (true, false),
        EngineOp::Approximate { .. } => (true, true),
        EngineOp::Check(_) => (false, true),
        _ => (false, false),
    };
    if special_values {
        warnings.extend(ops::student_warnings::special_value_warnings(
            &asked,
            &output.results,
        ));
    }
    if real_roots {
        warnings.extend(ops::student_warnings::real_root_warnings(&asked, settings));
    }
    if special_values {
        warnings.extend(ops::student_warnings::wrong_kind_warnings(
            &output.results,
            settings,
        ));
    }
    // The operation's own warning joins after the collected ones. Solve hands over the system
    // it built, so the analysis of its parameters does not build it again (see
    // [`ops::special_values::solve_warning`]); its warning joins after the operation's own, so
    // a periodic equation's own warning reads first. An answered system stays silent where its
    // condition is too long to print.
    warnings.extend(output.warning.take());
    let mut holds_where = std::mem::take(&mut remarks.holds_where);
    holds_where.append(&mut findings.holds_where);
    warnings.extend(format_holds_where(holds_where, &rescaled, radian.as_ref()));
    if let Some(analysis) = findings.system.as_ref()
        && let Some(warning) =
            ops::special_values::solve_warning(analysis, &output.results, settings)
    {
        warnings.extend(format_special_warning(
            warning,
            &rescaled,
            radian.as_ref(),
            !output.results.is_empty(),
        ));
    }
    // A Check says where it holds in its note, which its integrals' warnings may only repeat.
    if let Some(note) = &output.note {
        warnings.retain(|warning| warning.as_str() != note.as_str());
    }
    if !warnings.is_empty() {
        output.warning = ops::simplify::joined_warnings(&warnings);
    }
    if let Some(radian) = &radian
        && !is_arbitrary_constant_answer(&output.results)
    {
        for result in &mut output.results {
            *result = result_to_degrees(result, &rescaled, radian);
        }
    }
    let output = expand_results(output, env, session)?;
    // Check and the Approximate command (which approximates to its own digits) keep their
    // results as they are.
    if plan.precision_pass {
        ops::approximate::apply_precision(output, session)
    } else {
        Ok(output)
    }
}

/// The most characters a printed condition may hold before the warning falls back to the
/// wording without values.
const CONDITION_CAP: usize = 60;

/// `expr` in the session's angle unit: converted back (see [`result_to_degrees`]) when the
/// degree-mode boundary ran the operation in radians, borrowed as it is otherwise.
fn in_session_unit<'a>(
    expr: &'a Expr,
    rescaled: &BTreeSet<String>,
    radian: Option<&EvalSettings>,
) -> Cow<'a, Expr> {
    match radian {
        Some(radian) => Cow::Owned(result_to_degrees(expr, rescaled, radian)),
        None => Cow::Borrowed(expr),
    }
}

/// The printed conditions of a holds-where note: each of `values` once, in the session's angle
/// unit, as `value /= 0`, joined by ", ".
fn holds_where_conditions(
    values: Vec<Expr>,
    rescaled: &BTreeSet<String>,
    radian: Option<&EvalSettings>,
) -> String {
    let mut printed: Vec<String> = Vec::new();
    for value in values {
        let condition = format!(
            "{} /= 0",
            print_canonical(&ops::special_values::unsigned(present(
                in_session_unit(&value, rescaled, radian).into_owned()
            )))
        );
        if !printed.contains(&condition) {
            printed.push(condition);
        }
    }
    printed.join(", ")
}

/// The "holds only where {conditions}" text of the joined printed conditions.
fn holds_where_text(conditions: String) -> Text {
    text!(
        "msg-engine-holds-where",
        "holds only where {conditions}",
        conditions
    )
}

/// The warning naming where an answer holds: each of `values` once, in the session's angle
/// unit, must not vanish. `None` when there is none.
pub(crate) fn format_holds_where(
    values: Vec<Expr>,
    rescaled: &BTreeSet<String>,
    radian: Option<&EvalSettings>,
) -> Option<Text> {
    let conditions = holds_where_conditions(values, rescaled, radian);
    (!conditions.is_empty()).then(|| holds_where_text(conditions))
}

/// The note of a Check that holds only where its sides are defined: the values that must not
/// vanish, worded as in [`holds_where_text`], or the definedness wording when the joined
/// conditions pass [`CONDITION_CAP`]. A `TrueWhere` verdict is never empty, so the note always
/// stands.
fn format_check_holds_where(
    values: Vec<Expr>,
    rescaled: &BTreeSet<String>,
    radian: Option<&EvalSettings>,
) -> Text {
    let conditions = holds_where_conditions(values, rescaled, radian);
    if conditions.len() > CONDITION_CAP {
        text!(
            "msg-engine-holds-where-defined",
            "holds only where both sides are defined"
        )
    } else {
        holds_where_text(conditions)
    }
}

/// The note of a Check order that holds exactly where one variable lies in the given pieces:
/// "depends on {name}: true where {condition}", the pieces printed canonically, joined by
/// " or ", each in the session's angle unit. Past [`CONDITION_CAP`] the plain "depends on
/// {name}" note stands.
fn format_true_on(
    name: &str,
    pieces: &[Expr],
    rescaled: &BTreeSet<String>,
    radian: Option<&EvalSettings>,
) -> Text {
    let printed: Vec<String> = pieces
        .iter()
        .map(|piece| print_canonical(&in_session_unit(piece, rescaled, radian)))
        .collect();
    let condition = printed.join(" or ");
    if condition.len() > CONDITION_CAP {
        return ops::check::depends_on(name);
    }
    text!(
        "msg-engine-depends-true-where",
        "depends on {name}: true where {condition}",
        name,
        condition
    )
}

/// The text of one special-values warning: the call, its parameters, and what to check. Values
/// and conditions convert back to the session's angle unit (see [`result_to_degrees`]) when the
/// degree-mode boundary ran the operation in radians, and print canonically. A condition past
/// [`CONDITION_CAP`] is not printed: the wording without values is used instead, or, with
/// `silent_over_cap`, there is no warning.
fn format_special_warning(
    warning: ops::special_values::CallWarning,
    rescaled: &BTreeSet<String>,
    radian: Option<&EvalSettings>,
    silent_over_cap: bool,
) -> Option<Text> {
    let call = warning.call.clone();
    let parameters = warning.parameters.join(", ");
    let general = text!(
        "msg-engine-general",
        "{call} holds for general {parameters}; special values can differ",
        call,
        parameters
    );
    match warning.kind {
        ops::special_values::Kind::Values(values) => {
            // Values come only from the one-parameter path, so there is one parameter name.
            let name = &warning.parameters[0];
            let checks = values
                .iter()
                .map(|value| {
                    format!(
                        "{name} = {}",
                        print_canonical(&present(
                            in_session_unit(value, rescaled, radian).into_owned()
                        ))
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            Some(text!(
                "msg-engine-general-check",
                "{call} holds for general {parameters}; check {checks} separately",
                call,
                parameters,
                checks
            ))
        }
        ops::special_values::Kind::Condition(conditions) => {
            let printed = conditions
                .iter()
                .map(|condition| {
                    format!(
                        "{} = 0",
                        print_canonical(&present(
                            in_session_unit(condition, rescaled, radian).into_owned()
                        ))
                    )
                })
                .map(Text::plain)
                .reduce(|first, second| {
                    Text::new("msg-or", format!("{first} or {second}"))
                        .arg("first", first)
                        .arg("second", second)
                })
                .unwrap_or_else(|| Text::plain(""));
            if printed.len() > CONDITION_CAP {
                (!silent_over_cap).then_some(general)
            } else {
                let english = format!(
                    "{call} holds for general {parameters}; it can differ only where {printed}"
                );
                Some(
                    Text::new("msg-engine-general-where", english)
                        .arg("call", call)
                        .arg("parameters", parameters)
                        .arg("conditions", printed),
                )
            }
        }
        ops::special_values::Kind::General => Some(general),
    }
}

impl From<ConvertError> for EngineError {
    /// Maps a conversion error to an engine error: `Unsupported` stays `Unsupported` (the engine
    /// cannot hold the input), a malformed tree is `Internal` (a bug in our conversion).
    fn from(error: ConvertError) -> Self {
        match error {
            ConvertError::Unsupported(message) => EngineError::Unsupported(message),
            ConvertError::Malformed(message) => EngineError::Internal(message),
        }
    }
}

/// How `evaluate_operands` treats an operation's expressions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OperandPass {
    /// The operation evaluates them in its own walk; this pass does nothing.
    None,
    /// Matrix arithmetic alone.
    Matrix,
    /// The `vector` and `iterate` generators first, then the calculus, whose warnings go to the caller's.
    Full,
}

/// The per-operation rules of the engine's passes, decided once per request in one `match`
/// on the operation that lists every variant, so a new operation cannot silently miss a pass.
#[derive(Clone, Copy, Debug)]
struct OpPlan {
    /// The mode `evaluate_lists` runs with; `None` leaves the expression's command forms as
    /// they are.
    list_mode: Option<EvalMode>,
    /// How `evaluate_operands` treats the operation's expressions.
    operand_pass: OperandPass,
    /// Whether `evaluate_integers` replaces the `mod`/`gcd`/`lcm`/`comb`/`perm` calls.
    integer_pass: bool,
    /// Whether [`rewrite_bessel`] gives the `BesselJ` calls their elementary forms, and what
    /// it does with positive half orders. Simplify rewrites inside its own pipeline, and
    /// Approximate keeps the calls, whose values the engine computes without the cancellation
    /// of the elementary form near zero.
    bessel_pass: Option<ops::bessel::PositiveHalfOrders>,
    /// Whether `refuse_absent_unknown` checks that the unknown occurs in the relation.
    absent_unknown_check: bool,
    /// Whether the degree-mode boundary applies: the operation runs in radian settings with
    /// rescaled variables, and its results convert back to degrees.
    degree_boundary: bool,
    /// Whether the precision pass applies to a successful operation's results.
    precision_pass: bool,
}

impl OpPlan {
    /// The rules of `op` under `settings`. The precision and digits the list mode reads are
    /// the same in the session and the radian settings, so either decides them.
    fn of(op: &EngineOp, settings: &EvalSettings) -> Self {
        match op {
            EngineOp::Simplify { .. } => Self {
                list_mode: Some(match settings.precision {
                    Precision::Approximate => {
                        EvalMode::DeferFactorApprox(settings.precision_digits)
                    }
                    Precision::Exact | Precision::Mixed => EvalMode::DeferFactor,
                }),
                operand_pass: OperandPass::None,
                integer_pass: false,
                bessel_pass: None,
                absent_unknown_check: false,
                degree_boundary: true,
                precision_pass: true,
            },
            EngineOp::Expand { .. } | EngineOp::Factor { .. } => Self {
                list_mode: Some(EvalMode::Exact),
                operand_pass: OperandPass::Matrix,
                integer_pass: true,
                bessel_pass: Some(ops::bessel::PositiveHalfOrders::Elementary),
                absent_unknown_check: false,
                degree_boundary: true,
                precision_pass: true,
            },
            EngineOp::Approximate { digits, .. } => Self {
                list_mode: Some(EvalMode::Approx(*digits)),
                operand_pass: OperandPass::None,
                integer_pass: true,
                bessel_pass: None,
                absent_unknown_check: false,
                degree_boundary: false,
                precision_pass: false,
            },
            EngineOp::Solve { .. } | EngineOp::SolveGeneral { .. } => Self {
                list_mode: None,
                operand_pass: OperandPass::Full,
                integer_pass: true,
                bessel_pass: Some(ops::bessel::PositiveHalfOrders::Kept),
                absent_unknown_check: true,
                degree_boundary: true,
                precision_pass: true,
            },
            EngineOp::Check(_) => Self {
                list_mode: None,
                operand_pass: OperandPass::Full,
                integer_pass: true,
                bessel_pass: Some(ops::bessel::PositiveHalfOrders::Elementary),
                absent_unknown_check: false,
                degree_boundary: true,
                precision_pass: false,
            },
        }
    }
}

/// The operation with every evaluable command form in its expression replaced by its value,
/// when the plan gives a list mode; an operation with no list mode keeps its expression as
/// expanded. In degree mode only Approximate reaches here with the session's settings — the
/// other operations are already in radians (see [`Engine::run`]) — and only an expression
/// holding a command form takes the angle bracket around the evaluation (see
/// [`with_angle_bracket`]), so any other expression keeps the user's notation. The notes and
/// warnings of the command calls the walk evaluates are collected in `remarks`.
fn evaluate_lists(
    mut op: EngineOp,
    plan: &OpPlan,
    settings: &EvalSettings,
    remarks: &mut Remarks,
) -> Result<EngineOp, EngineError> {
    if let Some(mode) = plan.list_mode {
        let expr = if ops::lists::contains_command(op.expr()) {
            with_angle_bracket(op.expr(), settings, |expr, settings| {
                ops::lists::evaluate(expr, settings, mode, remarks)
            })?
        } else {
            ops::lists::evaluate(op.expr(), settings, mode, remarks)?
        };
        *op.expr_mut() = expr;
    }
    Ok(op)
}

/// One inner pass on `expr` under the session's angle unit: in degree mode the expression
/// goes to radians (see [`to_radians`], with no variable rescaled — the expression is already
/// in the user's degrees), `f` runs it with radian settings (see [`radian_settings`]), and
/// the value comes back in degrees (see [`to_degrees`]); in radian mode `f` runs on `expr`
/// with the session settings unchanged.
fn with_angle_bracket(
    expr: &Expr,
    settings: &EvalSettings,
    f: impl FnOnce(&Expr, &EvalSettings) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    if settings.angle_unit == AngleUnit::Degree {
        let radian = radian_settings(settings);
        let radians = to_radians(expr, settings);
        Ok(to_degrees(&f(&radians, &radian)?, &radian))
    } else {
        f(expr, settings)
    }
}

/// Simplify's second phase: the command calls the first phase kept (a `factor` call outside
/// every command argument, see [`EvalMode::DeferFactor`]) are evaluated in every result, a
/// relation result included; a form that cannot evaluate stays as it is. The value is final
/// and is not simplified again, so a factored form survives the Simplify. The notes and
/// warnings of the command calls the walk evaluates are collected in `remarks`.
fn evaluate_deferred(
    mut output: EngineOutput,
    settings: &EvalSettings,
    remarks: &mut Remarks,
) -> Result<EngineOutput, EngineError> {
    for result in &mut output.results {
        let evaluated = ops::lists::evaluate(result, settings, EvalMode::Exact, remarks)?;
        *result = evaluated;
    }
    Ok(output)
}

/// Approximate for an expression that has no direct value, such as a dot product, an integral
/// of a derivative, a matrix function of a square matrix or a function of a number applied to a
/// list: it is simplified as a Simplify
/// request is, angle bracket included (see [`with_angle_bracket`]), the command calls the
/// simplification kept are evaluated (Simplify's second phase, see [`evaluate_deferred`]), and
/// that result is approximated. The simplification runs the matrix pass with no readability
/// limit (see [`ops::simplify::simplify_exact_matrices`]), so a matrix function's exact result
/// stands whatever its length and the approximation values it element by element. The
/// simplification's warning joins the ones the command walks collected in `remarks`.
fn approximate_simplified(
    expr: &Expr,
    digits: u32,
    settings: &EvalSettings,
    remarks: &mut Remarks,
) -> EngineResponse {
    let mut warning = None;
    let simplified = with_angle_bracket(expr, settings, |expr, settings| {
        let (result, simplified_warning) =
            ops::simplify::simplify_exact_matrices(expr, &SimplifyOptions::default(), settings)?;
        warning = simplified_warning;
        ops::lists::evaluate(&result, settings, EvalMode::Exact, remarks)
    })?;
    let result = ops::approximate::approximate(&simplified, digits, settings)?;
    remarks.warnings.extend(warning);
    Ok(EngineOutput {
        results: vec![result],
        note: None,
        warning: None,
    })
}

/// The unknowns a solve operation names; `None` for any other operation.
fn solve_vars(op: &EngineOp) -> Option<&[Name]> {
    match op {
        EngineOp::Solve { vars, .. } => Some(vars.as_slice()),
        EngineOp::SolveGeneral { var, .. } => Some(var.as_slice()),
        _ => None,
    }
}

/// Refuses the operation whose unknown `asked` does not hold, when the plan checks for it (see
/// [`ops::solve::refuse_absent_unknown`]).
fn refuse_absent_unknown(asked: &Expr, op: &EngineOp, plan: &OpPlan) -> Result<(), EngineError> {
    if !plan.absent_unknown_check {
        return Ok(());
    }
    let Some(vars) = solve_vars(op) else {
        return Ok(());
    };
    ops::solve::refuse_absent_unknown(asked, op.expr(), vars)
}

/// The unknowns of a solving operation: the ones it names, or else every free variable of its
/// expression, among which it chooses. None for any other operation.
fn unknown_names(op: &EngineOp) -> Vec<Name> {
    let named = match op {
        EngineOp::Solve { vars, .. } => vars.clone(),
        EngineOp::SolveGeneral { var, .. } => var.iter().cloned().collect(),
        _ => return Vec::new(),
    };
    if named.is_empty() {
        acas_expr::free_variables(op.expr()).into_iter().collect()
    } else {
        named
    }
}

/// The operation with the lists, matrices and integrals of its expressions evaluated (see
/// [`ops::evaluate_operands`]), as the plan's operand pass decides: the matrix arithmetic
/// alone, or the `vector` lists first and then the calculus. Their warnings go to `warnings`.
fn evaluate_operands(
    mut op: EngineOp,
    plan: &OpPlan,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Result<EngineOp, EngineError> {
    let unknowns = unknown_names(&op);
    match plan.operand_pass {
        OperandPass::None => {}
        OperandPass::Matrix => {
            for expr in op.exprs_mut() {
                *expr = ops::evaluate_operands(expr, &unknowns, settings, false, warnings)?;
            }
        }
        OperandPass::Full => {
            for expr in op.exprs_mut() {
                let listed = ops::lists::evaluate_generators(expr, settings, warnings)?;
                *expr = ops::evaluate_operands(&listed, &unknowns, settings, true, warnings)?;
            }
        }
    }
    Ok(op)
}

/// The operation with every evaluable `mod`/`gcd`/`lcm`/`comb`/`perm` call in its expressions
/// replaced by its value (see `ops::integers`), when the plan runs the integer pass. An
/// expression with no evaluable call is left as it is.
fn evaluate_integers(mut op: EngineOp, plan: &OpPlan, settings: &EvalSettings) -> EngineOp {
    if plan.integer_pass {
        for expr in op.exprs_mut() {
            if let Some(evaluated) = ops::integers::evaluate(expr, settings) {
                *expr = evaluated;
            }
        }
    }
    op
}

/// The operation with its `BesselJ` calls rewritten (see `ops::bessel`), when the plan asks
/// for it. It runs behind the degree-mode boundary, where the sines and cosines it writes read
/// radians.
fn rewrite_bessel(mut op: EngineOp, plan: &OpPlan) -> EngineOp {
    if let Some(positive_half_orders) = plan.bessel_pass {
        for expr in op.exprs_mut() {
            if let Cow::Owned(rewritten) = ops::bessel::rewrite(expr, positive_half_orders) {
                *expr = rewritten;
            }
        }
    }
    op
}

/// The operation with its expressions expanded with `env`'s definitions ([`Env::expand`]).
fn expand_op(op: &EngineOp, env: &Env) -> Result<EngineOp, EngineError> {
    let mut op = op.clone();
    for expr in op.exprs_mut() {
        *expr = expand_expr(env, expr)?;
    }
    Ok(op)
}

/// `expr` expanded with `env`'s definitions; a definition at the top is not a command target.
fn expand_expr(env: &Env, expr: &Expr) -> Result<Expr, EngineError> {
    if matches!(expr, Expr::Node(Head::Define, _)) {
        return Err(EngineError::Unsupported(text!(
            "msg-engine-definition-target",
            "a definition is not a command target"
        )));
    }
    env.expand(expr)
}

/// The operation with every `deg`/`rad` leaf of its expressions replaced by its value for the
/// session angle unit (see [`resolve_units`]): the engine boundary where the units resolve, so
/// no unit leaf reaches an operation.
fn resolve_units_op(mut op: EngineOp, settings: &EvalSettings) -> EngineOp {
    for expr in op.exprs_mut() {
        *expr = resolve_units(expr, settings).into_owned();
    }
    op
}

/// Whether the answer is the one arbitrary constant of an identity (`x = @1`): it stands for
/// every value in either angle unit, so scaling it would only obscure it. A constant that
/// other results mention too does scale, to keep them consistent with each other.
fn is_arbitrary_constant_answer(results: &[Expr]) -> bool {
    matches!(results, [Expr::Node(Head::Eq, sides)]
        if matches!(&sides[..], [_, Expr::Sym(name)] if is_arbitrary_constant(name.as_str())))
}

/// Whether `name` is an arbitrary constant (`@1`), not an integer parameter (`@n1`), whose
/// multiples name other values.
fn is_arbitrary_constant(name: &str) -> bool {
    name.strip_prefix('@')
        .is_some_and(|number| number.parse::<u32>().is_ok())
}

/// Every expression of the operation, shared: the one it works on and, for SolveGeneral with
/// an interval, both limits — the shared mirror of [`EngineOp::exprs_mut`].
pub(crate) fn op_exprs(op: &EngineOp) -> Vec<&Expr> {
    match op {
        EngineOp::SolveGeneral {
            expr,
            interval: Some((lower, upper)),
            ..
        } => vec![expr, lower, upper],
        _ => vec![op.expr()],
    }
}

/// The SolveGeneral interval's bounds scaled by `pi/180` (see
/// [`interval_bound_in_radians`]) when the unknown is rescaled: the engine works in the
/// unknown's radians, so the window in degrees converts with them. Any other operation, and
/// an unknown that is not rescaled, keeps its bounds as they are.
fn scale_interval(op: &mut EngineOp, rescaled: &BTreeSet<String>) {
    let EngineOp::SolveGeneral {
        expr,
        var,
        interval: Some((lower, upper)),
    } = op
    else {
        return;
    };
    let vars: Vec<Name> = var.clone().into_iter().collect();
    if ops::solve::unknown_of(expr, &vars).is_ok_and(|name| rescaled.contains(name)) {
        *lower = interval_bound_in_radians(lower);
        *upper = interval_bound_in_radians(upper);
    }
}

/// The second pass: after a successful operation, expands `env`'s definitions in each
/// result again, resolves the `deg`/`rad` leaves a definition's value can bring back (see
/// [`resolve_units`]), and simplifies a result that changed with the default options — in
/// degree mode through the angle bracket (see [`with_angle_bracket`]), so the simplification
/// runs in radians and the value comes back in degrees. With `x := 3`, `Integral(x, x)` is
/// computed as `x^2/2`, which expands to `3^2/2` and simplifies to `9/2`. A result that did
/// not change is kept as it is, and a changed result keeps its expanded form when the
/// simplification does not give exactly one result. The note and the warning are kept as
/// they were. With no definitions, `output` is returned unchanged.
fn expand_results(mut output: EngineOutput, env: &Env, settings: &EvalSettings) -> EngineResponse {
    if env.defs.is_empty() {
        return Ok(output);
    }
    let mut expanded = Vec::with_capacity(output.results.len());
    for result in std::mem::take(&mut output.results) {
        let def_expanded = env.expand(&result)?;
        let again = resolve_units(&def_expanded, settings);
        let result = if *again == result {
            again.into_owned()
        } else {
            let simplified = with_angle_bracket(&again, settings, |expr, settings| {
                ops::lists::simplify_one(expr, settings, &mut Vec::new())
            });
            simplified.unwrap_or_else(|_| again.into_owned())
        };
        expanded.push(result);
    }
    output.results = expanded;
    Ok(output)
}

/// [`reserved_variable_message`] as a text, its constant named in the reader's language.
fn reserved_variable(name: &Name) -> Text {
    let meaning = constant_meaning(name.as_str());
    let meaning = Text::new(&acas_i18n::prose_id("constant", meaning), meaning);
    Text::new(
        "msg-engine-reserved-variable",
        reserved_variable_message(name),
    )
    .arg("name", name.as_str())
    .arg("meaning", meaning)
}
