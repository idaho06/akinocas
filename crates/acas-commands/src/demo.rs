//! The guided-demo catalog: versioned TOML sources embedded at compile time, decoded and
//! validated against the command registry.

use std::collections::BTreeMap;

use acas_expr::Expr;
use acas_session::ArgValue;

use crate::registry::Registry;
use crate::spec::CommandId;

/// The embedded demo sources, one per demo, in catalog order; each file is named after its
/// demo's id.
const SOURCES: &[&str] = &[];

/// The decoded, validated demo catalog.
#[derive(Debug)]
pub struct Catalog {
    demos: Vec<Demo>,
}

/// One guided demo.
#[derive(Clone, Debug)]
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
#[derive(Clone, Debug)]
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
        let _ = SOURCES;
        todo!()
    }

    /// The catalog decoded from `sources`, one demo per source, validated against `registry`.
    pub fn decode(sources: &[&str], registry: &Registry) -> Result<Self, String> {
        let _ = (sources, registry);
        todo!()
    }

    /// The demos, in catalog order.
    pub fn demos(&self) -> &[Demo] {
        &self.demos
    }
}
