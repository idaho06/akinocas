//! Provenance: how an entry was produced (document-model.md §1; ADR 0019; ADR 0021 §1).

use std::collections::BTreeMap;

use acas_expr::{Expr, Path};

use crate::entry::EntryId;
use crate::settings::SessionSettings;

/// One command option's value (ADR 0019): transformation choices are command options, not
/// session settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgValue {
    /// An integer option.
    Int(i64),
    /// A text option.
    Text(String),
    /// An expression option.
    Expr(Expr),
}

/// How an entry was produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Provenance {
    /// Typed on the author line.
    Authored,
    /// The result of a command.
    Command {
        /// The command id, for example `"algebra.simplify"`.
        command: String,
        /// The entries the command read.
        inputs: Vec<EntryId>,
        /// The selected subexpression of the input, if the command ran on a part.
        selection: Option<Path>,
        /// The command's options (ADR 0019).
        args: BTreeMap<String, ArgValue>,
        /// The settings in effect when the command ran.
        settings: SessionSettings,
    },
}
