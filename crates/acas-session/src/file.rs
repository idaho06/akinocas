//! The session file `*.acas` (document-model.md §4; ADR 0009; ADR 0023): the session saved as
//! JSON text, format version 1. Expressions are stored as canonical text, so save → load →
//! save gives the same file (ADR 0023). Reading is forward-tolerant: unknown fields are
//! ignored, and [`migrate`] is the hook where future format versions add their steps.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_expr::{Path, parse_canonical, print_canonical};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::entry::{Body, Entry, EntryId, EntryKind};
use crate::provenance::{ArgValue, Provenance};
use crate::session::Session;
use crate::settings::{AngleUnit, Domain, SessionSettings};

/// The `format` field's value: this file is an AkinoCAS session.
const FORMAT: &str = "akinocas-session";

/// The session file format this AkinoCAS writes and reads (document-model.md §4). Version 1 is
/// the first; [`migrate`] carries older files forward.
pub const FORMAT_VERSION: u32 = 1;

/// Why a session file could not be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    /// The text is not the session file's JSON shape: not JSON at all, not an object, a
    /// missing or ill-typed field, or an expression whose canonical text does not parse (the
    /// message says what, and for an expression which entry).
    #[error("{0}")]
    Invalid(String),
    /// The `format` field is not `"akinocas-session"`; holds the value found.
    #[error("not an AkinoCAS session file: format {0:?}, expected {FORMAT:?}")]
    WrongFormat(String),
    /// The file's format version is newer than this AkinoCAS reads.
    #[error(
        "this session file is format version {found}, newer than this AkinoCAS reads ({supported}); update AkinoCAS"
    )]
    NewerVersion {
        /// The version the file carries.
        found: u32,
        /// The newest version this AkinoCAS reads.
        supported: u32,
    },
    /// The file's format version is 0 or another older version this AkinoCAS does not know.
    #[error(
        "unknown session file format version {0} (this AkinoCAS reads version {FORMAT_VERSION})"
    )]
    UnknownVersion(u32),
    /// Two entries carry the same id.
    #[error("duplicate entry id {0:?}")]
    DuplicateId(EntryId),
}

/// The migration chain: carries a session file's JSON from format version `from` to
/// [`FORMAT_VERSION`]. The current version needs no step and is returned unchanged; a newer
/// version is refused (the file may use fields this AkinoCAS does not understand); version 0
/// and unknown older versions are refused too. Future format versions add their steps here.
pub fn migrate(value: Value, from: u32) -> Result<Value, FileError> {
    match from {
        FORMAT_VERSION => Ok(value),
        newer if newer > FORMAT_VERSION => Err(FileError::NewerVersion {
            found: newer,
            supported: FORMAT_VERSION,
        }),
        older => Err(FileError::UnknownVersion(older)),
    }
}

impl Session {
    /// Saves the session as pretty-printed JSON text (the `*.acas` file, format version 1):
    /// the header, the settings and the entries in display order, expressions as canonical
    /// text (document-model.md §4; ADR 0009).
    pub fn to_json(&self) -> String {
        let file = FileV1 {
            format: FORMAT,
            format_version: FORMAT_VERSION,
            app_version: env!("CARGO_PKG_VERSION"),
            settings: SettingsV1::from_settings(self.settings()),
            entries: self
                .entries()
                .iter()
                .map(|entry| EntryV1::from_entry(entry))
                .collect(),
        };
        // Serializing these plain mirror types to a Value cannot fail (no custom serializers,
        // no non-string map keys), and neither can pretty-printing a Value; the fallbacks only
        // keep the no-panic rule should that ever change.
        let value = serde_json::to_value(&file).unwrap_or(Value::Null);
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "null".to_string())
    }

    /// Loads a session from `*.acas` JSON text: parses it, checks the `format` field, reads
    /// `format_version` and runs [`migrate`], then rebuilds the session — the file's settings
    /// and entries in order, the definitions rebuilt, an empty history, and `last_id` the
    /// largest id among all entry ids and provenance input ids, so new ids never collide.
    /// Unknown fields are ignored (forward tolerance).
    pub fn from_json(text: &str) -> Result<Session, FileError> {
        let value: Value = serde_json::from_str(text)
            .map_err(|err| FileError::Invalid(format!("not JSON: {err}")))?;
        let Some(object) = value.as_object() else {
            return Err(FileError::Invalid(
                "the session file is not a JSON object".to_string(),
            ));
        };
        let format = match object.get("format") {
            Some(Value::String(format)) => format.clone(),
            Some(other) => other.to_string(),
            None => "<missing>".to_string(),
        };
        if format != FORMAT {
            return Err(FileError::WrongFormat(format));
        }
        let version = object
            .get("format_version")
            .and_then(Value::as_u64)
            .and_then(|version| u32::try_from(version).ok())
            .ok_or_else(|| {
                FileError::Invalid("format_version is missing or not a whole number".to_string())
            })?;
        let value = migrate(value, version)?;
        let body: FileBodyV1 = serde_json::from_value(value)
            .map_err(|err| FileError::Invalid(format!("wrong session file shape: {err}")))?;
        body.into_session()
    }
}

/// The whole file as written (the header plus the body): the serde mirror of the format, kept
/// private so the public types carry no serde derives.
#[derive(Serialize)]
struct FileV1 {
    format: &'static str,
    format_version: u32,
    app_version: &'static str,
    settings: SettingsV1,
    entries: Vec<EntryV1>,
}

/// The file's body as read: everything below the header. The header itself is checked on the
/// [`Value`] before [`migrate`], so reading does not need it here.
#[derive(Deserialize)]
struct FileBodyV1 {
    settings: SettingsV1,
    entries: Vec<EntryV1>,
}

impl FileBodyV1 {
    /// Rebuilds the session: the entries in file order (duplicate ids refused), the
    /// definitions rebuilt and an empty history, with `last_id` the largest id named anywhere.
    fn into_session(self) -> Result<Session, FileError> {
        let settings = SessionSettings::from(self.settings);
        let mut entries: Vec<Arc<Entry>> = Vec::with_capacity(self.entries.len());
        let mut seen: HashSet<u64> = HashSet::new();
        for entry in self.entries {
            if !seen.insert(entry.id) {
                return Err(FileError::DuplicateId(EntryId(entry.id)));
            }
            entries.push(Arc::new(entry.into_entry()?));
        }
        let last_id = entries
            .iter()
            .map(|entry| entry_max_id(entry))
            .max()
            .unwrap_or(0);
        Ok(Session::from_parts(settings, entries, last_id))
    }
}

/// One entry as written and read: `kind` is written for humans and read but not trusted — the
/// body comes from the text (`kind == "comment"` makes a comment, anything else parses as a
/// canonical expression).
#[derive(Serialize, Deserialize)]
struct EntryV1 {
    id: u64,
    #[serde(default)]
    kind: String,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    input: Option<String>,
    provenance: ProvenanceV1,
}

impl EntryV1 {
    fn from_entry(entry: &Entry) -> Self {
        Self {
            id: entry.id.0,
            kind: kind_str(entry.kind()).to_string(),
            text: match &entry.body {
                Body::Expr(expr) => print_canonical(expr),
                Body::Comment(text) => text.clone(),
            },
            input: entry.input.clone(),
            provenance: ProvenanceV1::from_provenance(&entry.provenance),
        }
    }

    fn into_entry(self) -> Result<Entry, FileError> {
        let id = EntryId(self.id);
        let body = if self.kind == "comment" {
            Body::Comment(self.text)
        } else {
            let expr = parse_canonical(&self.text).map_err(|err| {
                FileError::Invalid(format!(
                    "entry #{}: the text {:?} is not a canonical expression: {err}",
                    self.id, self.text
                ))
            })?;
            Body::Expr(expr)
        };
        let provenance = self.provenance.into_provenance(id)?;
        Ok(Entry {
            id,
            body,
            input: self.input,
            provenance,
        })
    }
}

/// An entry's kind as the file spells it.
fn kind_str(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Expression => "expression",
        EntryKind::Equation => "equation",
        EntryKind::Definition => "definition",
        EntryKind::Comment => "comment",
    }
}

/// The largest id an entry names: its own, or the largest of its command's input ids (an input
/// may name an entry that was deleted; its id must not be issued again).
fn entry_max_id(entry: &Entry) -> u64 {
    let inputs_max = match &entry.provenance {
        Provenance::Command { inputs, .. } => inputs.iter().map(|id| id.0).max().unwrap_or(0),
        Provenance::Authored => 0,
    };
    entry.id.0.max(inputs_max)
}

/// Provenance as the file spells it, tagged by `type`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ProvenanceV1 {
    Authored,
    Command {
        command: String,
        inputs: Vec<u64>,
        selection: Option<Vec<usize>>,
        args: BTreeMap<String, ArgV1>,
        settings: SettingsV1,
    },
}

impl ProvenanceV1 {
    fn from_provenance(provenance: &Provenance) -> Self {
        match provenance {
            Provenance::Authored => Self::Authored,
            Provenance::Command {
                command,
                inputs,
                selection,
                args,
                settings,
            } => Self::Command {
                command: command.clone(),
                inputs: inputs.iter().map(|id| id.0).collect(),
                selection: selection.as_ref().map(|path| path.0.clone()),
                args: args
                    .iter()
                    .map(|(name, arg)| (name.clone(), ArgV1::from_arg(arg)))
                    .collect(),
                settings: SettingsV1::from_settings(settings),
            },
        }
    }

    fn into_provenance(self, id: EntryId) -> Result<Provenance, FileError> {
        match self {
            Self::Authored => Ok(Provenance::Authored),
            Self::Command {
                command,
                inputs,
                selection,
                args,
                settings,
            } => {
                let inputs = inputs.into_iter().map(EntryId).collect();
                let selection = selection.map(Path);
                let args = args
                    .into_iter()
                    .map(|(name, arg)| arg.into_arg(id).map(|arg| (name, arg)))
                    .collect::<Result<BTreeMap<_, _>, _>>()?;
                Ok(Provenance::Command {
                    command,
                    inputs,
                    selection,
                    args,
                    settings: SessionSettings::from(settings),
                })
            }
        }
    }
}

/// One command option's value as the file spells it: an integer is a JSON number, text a JSON
/// string, an expression an object with its canonical text.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum ArgV1 {
    Int(i64),
    Text(String),
    Expr { expr: String },
}

impl ArgV1 {
    fn from_arg(arg: &ArgValue) -> Self {
        match arg {
            ArgValue::Int(value) => Self::Int(*value),
            ArgValue::Text(text) => Self::Text(text.clone()),
            ArgValue::Expr(expr) => Self::Expr {
                expr: print_canonical(expr),
            },
        }
    }

    fn into_arg(self, id: EntryId) -> Result<ArgValue, FileError> {
        match self {
            Self::Int(value) => Ok(ArgValue::Int(value)),
            Self::Text(text) => Ok(ArgValue::Text(text)),
            Self::Expr { expr } => parse_canonical(&expr).map(ArgValue::Expr).map_err(|err| {
                FileError::Invalid(format!(
                    "entry #{}: the argument expression {expr:?} does not parse: {err}",
                    id.0
                ))
            }),
        }
    }
}

/// The settings as the file spells them.
#[derive(Serialize, Deserialize)]
struct SettingsV1 {
    input_mode: InputModeV1,
    implicit_mul: ImplicitMulV1,
    domain: DomainV1,
    angle_unit: AngleUnitV1,
    assumptions: Vec<String>,
}

impl SettingsV1 {
    fn from_settings(settings: &SessionSettings) -> Self {
        Self {
            input_mode: InputModeV1::from(settings.input_mode),
            implicit_mul: ImplicitMulV1::from(settings.implicit_mul),
            domain: DomainV1::from(settings.domain),
            angle_unit: AngleUnitV1::from(settings.angle_unit),
            assumptions: settings.assumptions.clone(),
        }
    }
}

impl From<SettingsV1> for SessionSettings {
    fn from(settings: SettingsV1) -> Self {
        Self {
            input_mode: InputMode::from(settings.input_mode),
            implicit_mul: ImplicitMul::from(settings.implicit_mul),
            domain: Domain::from(settings.domain),
            angle_unit: AngleUnit::from(settings.angle_unit),
            assumptions: settings.assumptions,
        }
    }
}

/// Character or word mode, as the file spells it.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum InputModeV1 {
    Character,
    Word,
}

impl From<InputMode> for InputModeV1 {
    fn from(mode: InputMode) -> Self {
        match mode {
            InputMode::Character => Self::Character,
            InputMode::Word => Self::Word,
        }
    }
}

impl From<InputModeV1> for InputMode {
    fn from(mode: InputModeV1) -> Self {
        match mode {
            InputModeV1::Character => Self::Character,
            InputModeV1::Word => Self::Word,
        }
    }
}

/// Implicit multiplication precedence, as the file spells it.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ImplicitMulV1 {
    Normal,
    Tight,
}

impl From<ImplicitMul> for ImplicitMulV1 {
    fn from(mul: ImplicitMul) -> Self {
        match mul {
            ImplicitMul::Normal => Self::Normal,
            ImplicitMul::Tight => Self::Tight,
        }
    }
}

impl From<ImplicitMulV1> for ImplicitMul {
    fn from(mul: ImplicitMulV1) -> Self {
        match mul {
            ImplicitMulV1::Normal => Self::Normal,
            ImplicitMulV1::Tight => Self::Tight,
        }
    }
}

/// The variables' domain, as the file spells it.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DomainV1 {
    Real,
    Complex,
}

impl From<Domain> for DomainV1 {
    fn from(domain: Domain) -> Self {
        match domain {
            Domain::Real => Self::Real,
            Domain::Complex => Self::Complex,
        }
    }
}

impl From<DomainV1> for Domain {
    fn from(domain: DomainV1) -> Self {
        match domain {
            DomainV1::Real => Self::Real,
            DomainV1::Complex => Self::Complex,
        }
    }
}

/// The unit of trigonometric arguments, as the file spells it.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AngleUnitV1 {
    Radian,
    Degree,
}

impl From<AngleUnit> for AngleUnitV1 {
    fn from(unit: AngleUnit) -> Self {
        match unit {
            AngleUnit::Radian => Self::Radian,
            AngleUnit::Degree => Self::Degree,
        }
    }
}

impl From<AngleUnitV1> for AngleUnit {
    fn from(unit: AngleUnitV1) -> Self {
        match unit {
            AngleUnitV1::Radian => Self::Radian,
            AngleUnitV1::Degree => Self::Degree,
        }
    }
}
