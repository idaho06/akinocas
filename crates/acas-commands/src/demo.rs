//! The guided-demo catalog: versioned TOML sources embedded at compile time, decoded and
//! validated against the command registry.
//!
//! One source decodes to one demo, and the source file is named after the demo's id; ids are
//! unique across the catalog. A source carries `format = 1`, a non-empty id, title and
//! description, and at least one step. Each step's input parses in the default parse context
//! (a step that demonstrates an error may hold an input that does not parse), its action is
//! `append` or a math command of the registry, and its explicit arguments decode against that
//! command's spec — the command's defaults fill the rest at playback.

use std::collections::BTreeMap;

use acas_expr::parser::{Input, ParseContext, parse_input};
use acas_expr::{Expr, parse_canonical};
use acas_session::ArgValue;
use serde::Deserialize;

use crate::effect::{Effect, JobId};
use crate::registry::Registry;
use crate::run::SIMPLIFY_ID;
use crate::spec::{ArgKind, CommandId, CommandKind, CommandSpec};
use crate::state::AppState;

/// The embedded demo sources, one per demo, in catalog order; each file is named after its
/// demo's id.
const SOURCES: &[&str] = &[include_str!("../demos/algebra.toml")];

/// The only source format the decoder accepts.
const FORMAT: i64 = 1;

/// The decoded, validated demo catalog.
#[derive(Debug)]
pub struct Catalog {
    demos: Vec<Demo>,
}

/// One guided demo.
#[derive(Clone, Debug, PartialEq)]
pub struct Demo {
    /// The stable id, also the source file's name.
    pub id: String,
    /// The title the chooser shows.
    pub title: String,
    /// The one-line description the chooser shows.
    pub description: String,
    /// The steps, in playback order.
    pub steps: Vec<Step>,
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
}

impl Catalog {
    /// The embedded catalog, decoded and validated against the built-in registry.
    pub fn embedded() -> Result<Self, String> {
        Self::decode(SOURCES, &Registry::builtin())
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
/// error message. The input parses in the default context — an input that does not parse is
/// accepted only when the step demonstrates an error, and a guess input never — and the action
/// resolves against the registry: `append`, a math command, or the Simplify command when the
/// field is absent.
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
    /// No demo is playing.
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
/// the step's action runs on it. Refused while a demo is already playing or an engine job runs.
pub fn start(state: &mut AppState, registry: &Registry, demo: Demo) -> Vec<Effect> {
    let _ = (state, registry, demo);
    todo!()
}

/// Advances to the following step, or finishes the demo on the last one. Refused while an
/// engine job runs; a no-op while no demo is playing.
pub fn next(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let _ = (state, registry);
    todo!()
}

/// Requests automatic advancement through the remaining steps: at once while waiting, on the
/// running job's completion while running. A no-op while no demo is playing.
pub fn all(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let _ = (state, registry);
    todo!()
}

/// Stops playback: the entries already created remain; a running job is cancelled. A no-op
/// while no demo is playing.
pub fn stop(state: &mut AppState) -> Vec<Effect> {
    let _ = state;
    todo!()
}

/// The engine job `job` answered, after the ordinary result or error handling ran. Advances
/// the playback only when `job` is the playing demo's current job; `success` says whether the
/// answer was a result.
pub(crate) fn engine_done(
    state: &mut AppState,
    registry: &Registry,
    job: JobId,
    success: bool,
) -> Vec<Effect> {
    let _ = (state, registry, job, success);
    Vec::new()
}
