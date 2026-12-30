//! The guided demos: versioned TOML sources embedded at compile time, decoded and validated
//! against the command registry, and the playback that runs a demo's steps against the session.
//!
//! One source decodes to one demo, and the source file is named after the demo's id; ids are
//! unique across the catalog. A source carries `format = 1`, a non-empty id, title and
//! description, and at least one step. A step whose input starts with a `"` (after leading
//! whitespace) is a comment step: its input is a comment, exactly as the author line takes
//! it, and it takes no action, arguments or expected result. Any other step's input parses in
//! the default parse context (a step that demonstrates an error may hold an input that does
//! not parse), its action is `append` or a math command of the registry, and its explicit
//! arguments decode against that command's spec — the command's defaults fill the rest at
//! playback.
//!
//! Playback runs each step in turn: a comment step appends its input as a comment, as the
//! author line takes it, and starts no job; any other step appends its input as an authored
//! entry and runs its action on it — an engine command's job marks the step Running until its
//! answer arrives, a building command finishes synchronously. The panel's controls are Next,
//! All and Stop, drawn as a choice row with underlined mnemonics: one is selected (Next at the
//! start), Tab and Shift+Tab move the selection, Enter and Space activate the selected control,
//! and N, A, S select and activate their control directly, as Esc does for Stop. Next advances
//! one step, All loops through the synchronous steps until a job starts, a step fails — which
//! pauses All — or the demo finishes, and Stop keeps the entries already created.

use acas_i18n::Lang;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use acas_expr::parser::{Input, ParseContext, parse_input};
use acas_expr::{Expr, ParseErrorKind, parse_canonical};
use acas_session::{ArgValue, EntryId, Session, comment_line};
use serde::Deserialize;

use crate::args::default_args;
use crate::effect::{Effect, JobId, run_engine_job};
use crate::files;
use crate::localize;
use crate::registry::Registry;
use crate::run::{self, SIMPLIFY_ID};
use crate::spec::{ArgKind, CommandId, CommandKind, CommandSpec, Mode};
use crate::state::AppState;
use crate::update::{
    append_authored, apply_command, enter_mode, leave_mode, not_available, refusal_message,
    refuse_if_busy,
};

/// The embedded demo sources, one per demo, in catalog order; each file is named after its
/// demo's id.
const SOURCES: &[&str] = &[
    include_str!("../demos/algebra.toml"),
    include_str!("../demos/arithmetic.toml"),
    include_str!("../demos/calculus.toml"),
    include_str!("../demos/comments.toml"),
    include_str!("../demos/functions.toml"),
    include_str!("../demos/matrix.toml"),
    include_str!("../demos/trigonometry.toml"),
];

/// The only source format the decoder accepts.
const FORMAT: i64 = 1;

/// The decoded, validated demo catalog.
#[derive(Clone, Debug)]
pub struct Catalog {
    demos: Vec<Demo>,
}

/// One guided demo.
#[derive(Clone, Debug, PartialEq)]
pub struct Demo {
    /// The stable id, also the source file's name.
    pub id: String,
    /// The title the Help ▸ Demos submenu shows.
    pub title: String,
    /// The one-line description of the demo's topic.
    pub description: String,
    /// The steps, in playback order.
    pub steps: Vec<Step>,
}

impl Demo {
    /// The demo in `lang`: its title, description, explanations and comments, found by their
    /// English. What a step computes stays.
    #[must_use]
    pub fn localized(&self, lang: Lang) -> Demo {
        let mut demo = self.clone();
        if lang == Lang::En {
            return demo;
        }
        let translate = |english: &mut String| {
            *english = acas_i18n::text_or(lang, &acas_i18n::prose_id("demo", english), english);
        };
        demo.title = acas_i18n::text_or(lang, &format!("menu-demo-{}", demo.id), &demo.title);
        translate(&mut demo.description);
        for step in &mut demo.steps {
            translate(&mut step.explanation);
            if step.action == StepAction::Comment {
                translate(&mut step.input);
            }
        }
        demo
    }
}

/// One step: an input, the action run on it, and the explanation shown with its result.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The input text, kept as authored.
    pub input: String,
    /// What runs on the input.
    pub action: StepAction,
    /// The explicit arguments; the command's defaults fill the rest.
    pub args: BTreeMap<String, ArgValue>,
    /// The explanation shown in manual mode.
    pub explanation: String,
    /// The expected result as a parsed expression, when the step declares one.
    pub expected: Option<Expr>,
    /// Whether the step demonstrates an error.
    pub expected_error: bool,
}

/// What a step runs on its input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepAction {
    /// Only append the input as an authored entry.
    Append,
    /// Run this command on the appended entry.
    Command(CommandId),
    /// Append the input as a comment, exactly as the author line takes it.
    Comment,
}

impl Catalog {
    /// The embedded catalog, decoded once and validated against the built-in registry; each
    /// call returns an owned clone.
    pub fn embedded() -> Result<Self, String> {
        match embedded_cached() {
            Ok(catalog) => Ok(catalog.clone()),
            Err(error) => Err(error.clone()),
        }
    }

    /// The catalog decoded from `sources`, one demo per source, validated against `registry`.
    pub fn decode(sources: &[&str], registry: &Registry) -> Result<Self, String> {
        let mut demos: Vec<Demo> = Vec::with_capacity(sources.len());
        for (index, source) in sources.iter().enumerate() {
            let demo = decode_demo(source, index + 1, &demos, registry)?;
            demos.push(demo);
        }
        Ok(Self { demos })
    }

    /// The demos, in catalog order.
    pub fn demos(&self) -> &[Demo] {
        &self.demos
    }
}

/// The embedded catalog, decoded once; the sources are compile-time constants, so the result
/// is stable for the life of the process.
fn embedded_cached() -> Result<&'static Catalog, String> {
    static CACHED: OnceLock<Result<Catalog, String>> = OnceLock::new();
    match CACHED.get_or_init(|| Catalog::decode(SOURCES, &Registry::builtin())) {
        Ok(catalog) => Ok(catalog),
        Err(error) => Err(error.clone()),
    }
}

// ---------------------------------------------------------------- decoding

/// One demo source as authored: a single `[demo]` table. The fields a demo cannot lack are
/// required, so a missing one fails the TOML decode itself; `steps` defaults to empty so the
/// validation reports it as a demo without steps.
#[derive(Deserialize)]
struct Source {
    demo: DemoTable,
}

/// The `[demo]` table: the metadata and the steps, as authored.
#[derive(Deserialize)]
struct DemoTable {
    format: i64,
    id: String,
    title: String,
    description: String,
    #[serde(default)]
    steps: Vec<StepTable>,
}

/// One `[[demo.steps]]` table, as authored.
#[derive(Deserialize)]
struct StepTable {
    input: String,
    #[serde(default)]
    action: Option<String>,
    explanation: String,
    #[serde(default)]
    expected: Option<String>,
    #[serde(default)]
    expected_error: bool,
    #[serde(default)]
    args: BTreeMap<String, toml::Value>,
}

/// One source decoded and validated into a demo. `position` is the source's 1-based place in
/// the catalog — an empty id is cited by position, having no name — and `existing` holds the
/// demos decoded before it, whose ids the new demo's id must not repeat.
fn decode_demo(
    source: &str,
    position: usize,
    existing: &[Demo],
    registry: &Registry,
) -> Result<Demo, String> {
    let DemoTable {
        format,
        id,
        title,
        description,
        steps,
    } = toml::from_str::<Source>(source)
        .map_err(|error| format!("invalid demo source: {error}"))?
        .demo;
    if format != FORMAT {
        return Err(format!("demo \"{id}\": unsupported format {format}"));
    }
    if id.is_empty() {
        return Err(format!("demo #{position}: empty id"));
    }
    if existing.iter().any(|other| other.id == id) {
        return Err(format!("duplicate demo id \"{id}\""));
    }
    if title.is_empty() {
        return Err(format!("demo \"{id}\": empty title"));
    }
    if description.is_empty() {
        return Err(format!("demo \"{id}\": empty description"));
    }
    if steps.is_empty() {
        return Err(format!("demo \"{id}\": no steps"));
    }
    let steps = steps
        .into_iter()
        .enumerate()
        .map(|(index, step)| decode_step(&id, index + 1, step, registry))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Demo {
        id,
        title,
        description,
        steps,
    })
}

/// One step decoded and validated; `demo_id` and the 1-based `number` cite the step in every
/// error message. An input that starts with a `"` (after leading whitespace) is a comment
/// step: it takes no action, arguments or expected result, and a link `#n` in its input
/// resolves at playback, against the session at that time. Any other input parses in the
/// default context — an input that does not parse is accepted only when the step demonstrates
/// an error, and a guess input never — and the action resolves against the registry: `append`,
/// a math command, or the Simplify command when the field is absent.
fn decode_step(
    demo_id: &str,
    number: usize,
    raw: StepTable,
    registry: &Registry,
) -> Result<Step, String> {
    let prefix = format!("demo \"{demo_id}\" step {number}");
    if raw.input.is_empty() {
        return Err(format!("{prefix}: empty input"));
    }
    if raw.explanation.is_empty() {
        return Err(format!("{prefix}: empty explanation"));
    }
    // A step whose input the author line takes as a comment is a comment step: it takes no
    // action, arguments or expectation. The classification runs against an empty session: a
    // link `#n` finds no entry here and resolves at playback, against the session at that
    // time, so a missing entry is accepted.
    if let Some(classified) = comment_line(&raw.input, &Session::new()) {
        if raw.action.is_some() {
            return Err(format!("{prefix}: a comment step takes no action"));
        }
        if !raw.args.is_empty() {
            return Err(format!("{prefix}: a comment step takes no arguments"));
        }
        if raw.expected.is_some() {
            return Err(format!("{prefix}: a comment step has no expected result"));
        }
        if raw.expected_error {
            return Err(format!(
                "{prefix}: a comment step cannot be an expected error"
            ));
        }
        match classified {
            Ok(stored) if stored.is_empty() => {
                return Err(format!("{prefix}: empty comment"));
            }
            Ok(_) => {}
            Err(error) if matches!(error.kind, ParseErrorKind::UnknownEntry(_)) => {}
            Err(error) => {
                return Err(format!("{prefix}: input does not parse: {error}"));
            }
        }
        return Ok(Step {
            input: raw.input,
            action: StepAction::Comment,
            args: BTreeMap::new(),
            explanation: raw.explanation,
            expected: None,
            expected_error: false,
        });
    }
    match parse_input(&raw.input, &ParseContext::default()) {
        Ok(Input::Expr(_)) => {}
        Ok(Input::Guess(_)) => {
            return Err(format!("{prefix}: input must be an expression"));
        }
        Err(error) => {
            if !raw.expected_error {
                return Err(format!("{prefix}: input does not parse: {error}"));
            }
        }
    }
    let requested = raw.action.as_deref();
    let (action, spec) = if requested == Some("append") {
        (StepAction::Append, None)
    } else {
        let id = requested.unwrap_or(SIMPLIFY_ID);
        let Some(spec) = registry.get(id) else {
            return Err(format!("{prefix}: unknown command \"{id}\""));
        };
        if spec.kind == CommandKind::App {
            return Err(format!("{prefix}: \"{id}\" is not a math command"));
        }
        (StepAction::Command(CommandId::new(id)), Some(spec))
    };
    let args = decode_args(&prefix, spec, &raw.args)?;
    if raw.expected.is_some() && raw.expected_error {
        return Err(format!(
            "{prefix}: expected and expected_error are both set"
        ));
    }
    let expected = raw
        .expected
        .as_deref()
        .map(parse_canonical)
        .transpose()
        .map_err(|error| format!("{prefix}: expected result does not parse: {error}"))?;
    Ok(Step {
        input: raw.input,
        action,
        args,
        explanation: raw.explanation,
        expected,
        expected_error: raw.expected_error,
    })
}

/// The step's explicit arguments, each decoded as its argument's kind demands against the
/// resolved command's `spec`. An input-only step has no spec and takes no arguments; the
/// command's defaults fill the arguments the step leaves out at playback.
fn decode_args(
    prefix: &str,
    spec: Option<&CommandSpec>,
    raw: &BTreeMap<String, toml::Value>,
) -> Result<BTreeMap<String, ArgValue>, String> {
    if raw.is_empty() {
        return Ok(BTreeMap::new());
    }
    let Some(spec) = spec else {
        return Err(format!("{prefix}: an input-only step takes no arguments"));
    };
    let mut args = BTreeMap::new();
    for (name, value) in raw {
        let Some(arg) = spec.args.iter().find(|arg| arg.name == name.as_str()) else {
            return Err(format!("{prefix}: unknown argument \"{name}\""));
        };
        args.insert(name.clone(), decode_arg(prefix, name, value, &arg.kind)?);
    }
    Ok(args)
}

/// One argument value decoded as `kind` demands: a choice as its label's text, an integer in
/// range as an `Int`, a variable field as text, an expression as the parsed `Expr`. A
/// `Bindings` argument has no demo value — the form builds its fields when it opens.
fn decode_arg(
    prefix: &str,
    name: &str,
    value: &toml::Value,
    kind: &ArgKind,
) -> Result<ArgValue, String> {
    let argument = format!("{prefix}: argument \"{name}\"");
    match kind {
        ArgKind::Choice { options, .. } => {
            let labels: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();
            match value {
                toml::Value::String(text) if labels.contains(&text.as_str()) => {
                    Ok(ArgValue::Text(text.clone()))
                }
                _ => Err(format!("{argument}: expected one of {}", labels.join(", "))),
            }
        }
        ArgKind::Int { min, max, .. } => match value {
            toml::Value::Integer(number) if (*min..=*max).contains(number) => {
                Ok(ArgValue::Int(*number))
            }
            _ => Err(format!("{argument}: expected an integer in {min}..={max}")),
        },
        ArgKind::Var | ArgKind::Vars => match value {
            toml::Value::String(text) => Ok(ArgValue::Text(text.clone())),
            _ => Err(format!("{argument}: expected a variable name")),
        },
        ArgKind::Expr { .. } => {
            let parsed = match value {
                toml::Value::String(text) => match parse_input(text, &ParseContext::default()) {
                    Ok(Input::Expr(expr)) => Some(expr),
                    _ => None,
                },
                _ => None,
            };
            parsed
                .map(ArgValue::Expr)
                .ok_or_else(|| format!("{argument}: expected an expression"))
        }
        ArgKind::Bindings => Err(format!("{argument}: not supported in demos")),
    }
}

// ---------------------------------------------------------------- playback

/// The demo playback state, independent of the mode and of [`AppState::busy`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DemoStatus {
    /// No demo is active.
    #[default]
    Inactive,
    /// A demo is playing.
    Playing(DemoPlayback),
}

/// The playback of one demo.
#[derive(Clone, Debug, PartialEq)]
pub struct DemoPlayback {
    /// The demo being played.
    pub demo: Demo,
    /// The current step's index.
    pub step: usize,
    /// Whether the current step's action is still running or its outcome is displayed.
    pub phase: DemoPhase,
    /// Whether automatic advancement (All) was requested.
    pub all: bool,
    /// The engine job the current step started, while one runs.
    pub job: Option<JobId>,
    /// The panel control the keys act on — Next at the start, moved by Tab.
    pub focus: DemoControl,
}

/// One control of the playback panel, in panel order; the playback's `focus` selects one, and
/// Enter activates the selected one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoControl {
    /// Advance one step, or finish on the last.
    Next,
    /// Run the remaining steps automatically.
    All,
    /// Stop the playback.
    Stop,
}

impl DemoControl {
    /// The next control in panel order, wrapping around; `forward` is false for the previous
    /// one.
    fn cycle(self, forward: bool) -> DemoControl {
        match (self, forward) {
            (DemoControl::Next, true) => DemoControl::All,
            (DemoControl::All, true) => DemoControl::Stop,
            (DemoControl::Stop, true) => DemoControl::Next,
            (DemoControl::Next, false) => DemoControl::Stop,
            (DemoControl::All, false) => DemoControl::Next,
            (DemoControl::Stop, false) => DemoControl::All,
        }
    }
}

/// Whether a step's action is still running or its outcome is displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoPhase {
    /// The step's engine job is running.
    Running,
    /// The step's outcome — result, explanation or error — is displayed.
    Waiting,
}

/// Starts playing `demo` from its first step: the input is appended as an authored entry and
/// the step's action runs on it. Refused while an engine job runs — the busy message — and
/// while a demo is already playing, in that order.
pub fn start(state: &mut AppState, registry: &Registry, demo: Demo) -> Vec<Effect> {
    if refuse_start(state) {
        return Vec::new();
    }
    begin(state, registry, demo)
}

/// Starts the demo with `id` from the embedded catalog — a pick in the Help ▸ Demos submenu:
/// enters the Demo mode and runs the first step. Refused while an engine job runs — the busy
/// message — and while a demo is already playing, in that order; an unknown id or a catalog
/// that does not decode sets its error. A demo that starts closes the question about an
/// unreadable file; a refused one leaves it open.
pub fn start_by_id(state: &mut AppState, registry: &Registry, id: &str) -> Vec<Effect> {
    if refuse_start(state) {
        return Vec::new();
    }
    let demo = match embedded_cached() {
        Ok(catalog) => catalog.demos().iter().find(|demo| demo.id == id).cloned(),
        Err(error) => {
            state.error(error);
            return Vec::new();
        }
    };
    let Some(demo) = demo else {
        state.error(state.trf(
            "msg-unknown-demo",
            &[("id", id)],
            &format!("unknown demo {id}"),
        ));
        return Vec::new();
    };
    // A demo builds on the open session, which an answer to the question would replace.
    files::drop_question(state);
    enter_mode(state, Mode::Demo);
    begin(state, registry, demo)
}

/// Whether a start is refused: while an engine job runs — the busy message — and while a demo
/// is already playing, in that order.
fn refuse_start(state: &mut AppState) -> bool {
    if refuse_if_busy(state) {
        return true;
    }
    if matches!(state.demo, DemoStatus::Playing(_)) {
        state.error(state.tr("msg-demo-playing", "a demo is already playing"));
        true
    } else {
        false
    }
}

/// Installs the initial playback and runs its first step; the caller has handled the refusals
/// and the mode.
fn begin(state: &mut AppState, registry: &Registry, demo: Demo) -> Vec<Effect> {
    let demo = demo.localized(state.lang());
    state.demo = DemoStatus::Playing(DemoPlayback {
        demo,
        step: 0,
        phase: DemoPhase::Waiting,
        all: false,
        job: None,
        focus: DemoControl::Next,
    });
    run_current_step(state, registry)
}

/// Advances to the following step, or finishes the demo on the last one. Refused while an
/// engine job runs; a no-op while no demo is playing.
pub fn next(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    if !matches!(state.demo, DemoStatus::Playing(_)) {
        return Vec::new();
    }
    if refuse_if_busy(state) {
        return Vec::new();
    }
    advance(state, registry, false)
}

/// Requests automatic advancement through the remaining steps: at once while waiting, on the
/// running job's completion while running. A step that fails pauses All. A no-op while no demo
/// is playing.
pub fn all(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let DemoStatus::Playing(playback) = &mut state.demo else {
        return Vec::new();
    };
    if playback.phase == DemoPhase::Running {
        playback.all = true;
        return Vec::new();
    }
    if refuse_if_busy(state) {
        return Vec::new();
    }
    if let DemoStatus::Playing(playback) = &mut state.demo {
        playback.all = true;
    }
    advance(state, registry, true)
}

/// Stops playback: the entries already created remain; a running job is cancelled; the Demo
/// mode is left (`leave_demo_mode`). A no-op while no demo is playing.
pub fn stop(state: &mut AppState) -> Vec<Effect> {
    let DemoStatus::Playing(playback) = &state.demo else {
        return Vec::new();
    };
    let running = playback.phase == DemoPhase::Running;
    state.demo = DemoStatus::Inactive;
    state.info(state.tr("msg-demo-stopped", "Demo stopped"));
    leave_demo_mode(state);
    if running {
        run::cancel(state)
    } else {
        Vec::new()
    }
}

/// Activates the selected panel control: Next advances one step (or finishes on the last),
/// All runs the remaining steps, Stop stops the playback. A no-op while no demo is playing.
pub fn enter(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let DemoStatus::Playing(playback) = &state.demo else {
        return Vec::new();
    };
    let focus = playback.focus;
    activate(state, registry, focus)
}

/// Selects the panel control `control` and activates it — a click on it, or its direct
/// shortcut (N, A, S). A no-op while no demo is playing.
pub fn activate(state: &mut AppState, registry: &Registry, control: DemoControl) -> Vec<Effect> {
    if let DemoStatus::Playing(playback) = &mut state.demo {
        playback.focus = control;
    } else {
        return Vec::new();
    }
    match control {
        DemoControl::Next => next(state, registry),
        DemoControl::All => all(state, registry),
        DemoControl::Stop => stop(state),
    }
}

/// Moves the panel's selection to the next control, wrapping around; `forward` is false for
/// the previous one — Tab and Shift+Tab. A no-op while no demo is playing.
pub fn move_focus(state: &mut AppState, forward: bool) {
    if let DemoStatus::Playing(playback) = &mut state.demo {
        playback.focus = playback.focus.cycle(forward);
    }
}

/// Leaves the Demo mode when the demo ends: back to the mode the demo was started from.
/// When an overlay (the menu, a form) is open over the demo, the mode is the overlay's and
/// its return mode becomes Home, so closing the overlay does not return to a dead Demo mode.
/// A playback that never entered the Demo mode — tests start demos directly — is left alone.
fn leave_demo_mode(state: &mut AppState) {
    if state.mode == Mode::Demo {
        leave_mode(state);
    } else if state.return_mode == Mode::Demo {
        state.return_mode = Mode::Home;
    }
}

/// The engine job `job` answered, after the ordinary result or error handling ran. Advances
/// the playback only when `job` is the playing demo's current job; `success` says whether the
/// answer was a result. A failure pauses All and keeps the ordinary path's message; a success
/// advances when All was requested and waits for the user otherwise.
pub(crate) fn engine_done(
    state: &mut AppState,
    registry: &Registry,
    job: JobId,
    success: bool,
) -> Vec<Effect> {
    let all = {
        let DemoStatus::Playing(playback) = &state.demo else {
            return Vec::new();
        };
        if playback.job != Some(job) {
            return Vec::new();
        }
        playback.all
    };
    if !success {
        step_failed(state);
        return Vec::new();
    }
    step_succeeded(state);
    if all {
        advance(state, registry, true)
    } else {
        Vec::new()
    }
}

/// Runs a comment step: appends its input as a comment, exactly as the author line takes it
/// ([`comment_line`]) — a typed position `#n` is stored as the link `#{id}` of the entry at
/// that position, resolved against the session at playback, so a link to a missing entry
/// fails the step and appends nothing. A comment starts no job. The catalog accepts only
/// comments in a comment step, so a line that is not one fails as a defense.
fn run_comment_step(state: &mut AppState, input: &str) {
    match comment_line(input, &state.session) {
        Some(Ok(stored)) => {
            let id = state.session.append_comment(stored);
            state.highlight = Some(id);
            step_succeeded(state);
        }
        Some(Err(error)) => {
            state.error(localize::parse_error(state.lang(), &error));
            step_failed(state);
        }
        None => {
            state.error(state.tr("msg-demo-not-comment", "not a comment"));
            step_failed(state);
        }
    }
}

/// The expression a step's `input` parses to in the session's parse context; a failure sets
/// the error, fails the step and gives `None`.
fn step_expression(state: &mut AppState, input: &str) -> Option<Expr> {
    match parse_input(input, &state.session.parse_context()) {
        Ok(Input::Expr(expr)) => Some(expr),
        Ok(Input::Guess(_)) => {
            // The catalog rejects guesses; the check stays as a defense.
            state.error(state.tr("msg-demo-not-expression", "input must be an expression"));
            step_failed(state);
            None
        }
        Err(error) => {
            state.error(localize::parse_error(state.lang(), &error));
            step_failed(state);
            None
        }
    }
}

/// Appends a step's `expr` with `input` as typed; a refusal fails the step and gives `None`.
fn append_step(state: &mut AppState, expr: Expr, input: String) -> Option<EntryId> {
    append_authored(state, expr, Some(input))
        .map_err(|error| {
            state.error(localize::parse_kind(state.lang(), &error));
            step_failed(state);
        })
        .ok()
}

/// Runs the current step. A comment step runs [`run_comment_step`]: it appends its input as a
/// comment and starts no job. Any other step parses its input with the session's parse
/// context, appends it as an authored entry and runs its action on the new entry —
/// `append` stops there, a command runs through [`apply_command`] with the command's defaults
/// overridden by the step's explicit arguments. A step that fails pauses All; its message is
/// set here or by the ordinary path, never overwritten. A failure before the append leaves no
/// entry, a failure after it leaves the input entry. An engine command whose job starts marks
/// the step Running with the job's id.
fn run_current_step(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    // The step's data is cloned out of the playback first, so the run can change the state.
    let (input, action, explicit) = match &state.demo {
        DemoStatus::Playing(playback) => {
            let step = &playback.demo.steps[playback.step];
            (step.input.clone(), step.action.clone(), step.args.clone())
        }
        // A step runs only in playback; inactivity runs nothing.
        DemoStatus::Inactive => return Vec::new(),
    };
    let id = match action {
        StepAction::Comment => {
            run_comment_step(state, &input);
            return Vec::new();
        }
        StepAction::Append => {
            if let Some(expr) = step_expression(state, &input)
                && append_step(state, expr, input).is_some()
            {
                step_succeeded(state);
            }
            return Vec::new();
        }
        StepAction::Command(id) => id,
    };
    let Some(expr) = step_expression(state, &input) else {
        return Vec::new();
    };
    let Some(spec) = registry.get(id.as_str()) else {
        // The catalog validates the id; the check stays as a defense.
        state.error(state.trf(
            "msg-unknown-command",
            &[("id", id.as_str())],
            &format!("unknown command {}", id.as_str()),
        ));
        step_failed(state);
        return Vec::new();
    };
    if let Some(refusal) = refusal_message(state.lang(), spec, true, Some(&expr)) {
        state.error(refusal);
        step_failed(state);
        return Vec::new();
    }
    // Before appending, so a retry never duplicates the input.
    if run::is_engine_command(id.as_str()) && refuse_if_busy(state) {
        step_failed(state);
        return Vec::new();
    }
    let Some(entry) = append_step(state, expr.clone(), input) else {
        return Vec::new();
    };
    let mut args = default_args(spec, &expr);
    args.extend(explicit);
    let Some(effects) = apply_command(state, spec, expr, Some(entry), None, args, None) else {
        not_available(state, spec.title());
        step_failed(state);
        return Vec::new();
    };
    let job = run_engine_job(&effects);
    match job {
        Some(job) => {
            if let DemoStatus::Playing(playback) = &mut state.demo {
                playback.phase = DemoPhase::Running;
                playback.job = Some(job);
            }
        }
        // An engine command whose job did not start failed synchronously — the ordinary path
        // set the message; a building command finished synchronously.
        None if run::is_engine_command(id.as_str()) => step_failed(state),
        None => step_succeeded(state),
    }
    effects
}

/// Advances the playback: finishes the demo when the current step is the last, otherwise runs
/// the next step. Manual advancement runs exactly one step; automatic advancement loops through
/// the synchronous steps until a job starts, a step fails — which pauses All — or the demo
/// finishes.
fn advance(state: &mut AppState, registry: &Registry, automatic: bool) -> Vec<Effect> {
    let mut effects = Vec::new();
    loop {
        let DemoStatus::Playing(playback) = &state.demo else {
            return effects;
        };
        if playback.step + 1 >= playback.demo.steps.len() {
            finish(state);
            break;
        }
        if let DemoStatus::Playing(playback) = &mut state.demo {
            playback.step += 1;
        }
        effects.extend(run_current_step(state, registry));
        let DemoStatus::Playing(playback) = &state.demo else {
            return effects;
        };
        if playback.phase == DemoPhase::Running || !automatic || !playback.all {
            break;
        }
    }
    effects
}

/// Finishes the demo: no demo is playing, the status line says so and the Demo mode is left
/// (`leave_demo_mode`); the entries remain.
fn finish(state: &mut AppState) {
    state.demo = DemoStatus::Inactive;
    state.info(state.tr("msg-demo-finished", "Demo finished"));
    leave_demo_mode(state);
}

/// The playback after a step failed: waiting again with no job, and All paused. The message is
/// the caller's — set before this runs or by the ordinary path.
fn step_failed(state: &mut AppState) {
    if let DemoStatus::Playing(playback) = &mut state.demo {
        playback.phase = DemoPhase::Waiting;
        playback.job = None;
        playback.all = false;
    }
}

/// The playback after a step ran: waiting again with no job; All stays as it is.
fn step_succeeded(state: &mut AppState) {
    if let DemoStatus::Playing(playback) = &mut state.demo {
        playback.phase = DemoPhase::Waiting;
        playback.job = None;
    }
}
