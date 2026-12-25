//! The session file `*.acas`: the session saved as JSON text, format version 1. Expressions
//! are stored as canonical text, so save → load → save gives the same file. Reading is
//! forward-tolerant: unknown fields are ignored, and [`migrate`] is the hook where future
//! format versions add their steps.
//!
//! An entry's text, the expressions in how an entry was made and a curve of the plot can each
//! be unreadable on their own, and [`Unreadable`] says what becomes of them. Every other fault
//! is about the file as a whole and always refuses it.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_expr::radix::RADIX_TEN;
use acas_expr::{Expr, Path, parse_canonical, print_canonical};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::comment::plain_comment;
use crate::entry::{Body, Entry, EntryId, EntryKind};
use crate::plot::{Curve, MAX_DISCRETE, MIN_DISCRETE, PanePlace, PlotView};
use crate::provenance::{ArgValue, Provenance};
use crate::session::{Document, Session};
use crate::settings::{
    AngleUnit, Domain, MAX_DIGITS, MAX_RADIX, MIN_DIGITS, MIN_RADIX, Precision, SessionSettings,
};

/// The `format` field's value: this file is an AkinoCAS session.
const FORMAT: &str = "akinocas-session";

/// The session file format this AkinoCAS writes and reads. Version 1 is the first;
/// [`migrate`] carries older files forward.
pub const FORMAT_VERSION: u32 = 1;

/// The largest entry id a session file may hold: 2^53, the largest integer every JSON reader
/// keeps exactly. The id counter then cannot overflow.
pub const MAX_ENTRY_ID: u64 = 1 << 53;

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
    /// The `plots` field is not the plot's shape, or a curve's expression does not parse (the
    /// message says what).
    #[error("unreadable plot: {0}")]
    Plot(String),
    /// The file could not be read or written; holds the I/O error's message (a string, so
    /// `FileError` stays `Clone + Eq`).
    #[error("{0}")]
    Io(String),
    /// The session could not be turned into JSON text; holds the serializer's message.
    #[error("cannot write the session: {0}")]
    Serialize(String),
}

/// What loading a session file does with a part of it that cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// The file is refused with the part's [`FileError`].
    Refuse,
    /// An entry's text becomes a comment in the entry's place, with its id, so nothing is lost
    /// and no position moves. Origins and curves are treated as under [`Unreadable::Ignore`].
    KeepAsComment,
    /// An unreadable entry is left out, an entry with an unreadable origin stays as if it were
    /// typed, and an unreadable curve is left out.
    Ignore,
}

impl Unreadable {
    /// Lists `fault` in `problems` so that loading goes on, or, under [`Unreadable::Refuse`],
    /// fails with the fault's error.
    fn record(
        self,
        problems: &mut Vec<LoadProblem>,
        part: LoadPart,
        position: usize,
        fault: Fault,
    ) -> Result<(), FileError> {
        if self == Self::Refuse {
            return Err(fault.error);
        }
        problems.push(LoadProblem {
            part,
            position,
            text: fault.text,
            reason: fault.reason,
        });
        Ok(())
    }
}

/// The kind of thing in a session file that can be unreadable on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadPart {
    /// An entry's own text.
    Entry,
    /// How an entry was made: an expression among its command's arguments.
    Origin,
    /// A curve of the plot.
    Curve,
}

/// A part of a session file that could not be read, and was left out or replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadProblem {
    /// What could not be read.
    pub part: LoadPart,
    /// The 1-based position in the file: of the entry, or for a curve among the curves.
    pub position: usize,
    /// The text at fault, or the curve's expression when the fault is not in a text.
    pub text: String,
    /// Why it could not be read.
    pub reason: String,
}

/// What is wrong with a part: the [`LoadProblem`]'s text and reason, and the error that
/// refuses the file.
struct Fault {
    text: String,
    reason: String,
    error: FileError,
}

/// The migration chain: carries a session file's JSON from format version `from` to
/// [`FORMAT_VERSION`]. The current version needs no step and is returned unchanged; a newer
/// version is refused (the file may use fields this AkinoCAS does not understand); version 0
/// and unknown older versions are refused too. Each older version is migrated by its step
/// in this chain.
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
    /// the header, the settings, the entries in display order and the plot, expressions as
    /// canonical text. The `plots` field is written only when the plot is not the default. A
    /// serializer failure is [`FileError::Serialize`], so a save never writes a placeholder over
    /// a good file.
    pub fn to_json(&self) -> Result<String, FileError> {
        let file = FileV1 {
            format: FORMAT,
            format_version: FORMAT_VERSION,
            app_version: env!("CARGO_PKG_VERSION"),
            settings: self.settings().clone(),
            entries: self
                .entries()
                .iter()
                .map(|entry| EntryV1::from_entry(entry))
                .collect(),
            plots: plot_file(self),
        };
        // Written from the structs, not a `Value`, so the keys keep their declaration order
        // (a `Value` sorts them).
        serde_json::to_string_pretty(&file).map_err(|err| FileError::Serialize(err.to_string()))
    }

    /// Loads a session from `*.acas` JSON text: parses it, checks the `format` field, reads
    /// `format_version` and runs [`migrate`], then rebuilds the session — the file's settings,
    /// entries and plot in order, the definitions rebuilt, an empty history, and `last_id` the
    /// largest id among all entry ids, provenance input ids and curve source ids, so new ids
    /// never collide. Unknown fields are ignored (forward tolerance). A part that cannot be
    /// read refuses the file.
    pub fn from_json(text: &str) -> Result<Session, FileError> {
        Self::from_json_with(text, Unreadable::Refuse).map(|(session, _)| session)
    }

    /// [`Session::from_json`] with a `policy` for the parts that cannot be read. The list holds
    /// one problem for each, the entries first and then the curves, and is empty under
    /// [`Unreadable::Refuse`]. The ids of parts left out count for `last_id` and for the id
    /// rules like any other.
    pub fn from_json_with(
        text: &str,
        policy: Unreadable,
    ) -> Result<(Session, Vec<LoadProblem>), FileError> {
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
        body.into_session(policy)
    }
}

/// The whole file as written (the header plus the body): the serde mirror of the format, kept
/// private so the public types carry no serde derives. The `plots` field comes after the
/// entries and is left out when the plot is the default.
#[derive(Serialize)]
struct FileV1 {
    format: &'static str,
    format_version: u32,
    app_version: &'static str,
    #[serde(with = "SessionSettingsDef")]
    settings: SessionSettings,
    entries: Vec<EntryV1>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plots: Option<Vec<PlotV1>>,
}

/// The file's body as read: everything below the header. The header itself is checked on the
/// [`Value`] before [`migrate`], so reading does not need it here. The `plots` field is read as
/// raw JSON, so a plot of the wrong shape is refused as [`FileError::Plot`] later, not as
/// [`FileError::Invalid`], and unknown fields inside it are ignored.
#[derive(Deserialize)]
struct FileBodyV1 {
    #[serde(with = "SessionSettingsDef")]
    settings: SessionSettings,
    entries: Vec<EntryV1>,
    #[serde(default)]
    plots: Option<Value>,
}

impl FileBodyV1 {
    /// Rebuilds the session: the entries in file order (duplicate ids refused), the plot's
    /// curves, view and pane, the definitions rebuilt and an empty history, with `last_id`
    /// the largest id named anywhere (entries, provenance inputs, curve sources). An id above
    /// [`MAX_ENTRY_ID`] is [`FileError::Invalid`]. `policy` decides what becomes of the parts
    /// that cannot be read, which are listed beside the session.
    fn into_session(self, policy: Unreadable) -> Result<(Session, Vec<LoadProblem>), FileError> {
        let mut problems = Vec::new();
        let mut entries: Vec<Arc<Entry>> = Vec::with_capacity(self.entries.len());
        let mut seen: HashSet<u64> = HashSet::new();
        let mut max_id = 0;
        for (position, entry) in (1..).zip(self.entries) {
            if !seen.insert(entry.id) {
                return Err(FileError::DuplicateId(EntryId(entry.id)));
            }
            // Taken from the file, so that a dropped part still holds its ids.
            max_id = max_id.max(entry.max_id());
            if let Some(entry) = entry.into_entry(position, policy, &mut problems)? {
                entries.push(Arc::new(entry));
            }
        }
        let plot = parse_plots(self.plots)?;
        let mut curves = Vec::with_capacity(plot.curves.len());
        for (position, curve) in (1..).zip(plot.curves) {
            max_id = max_id.max(curve.source.unwrap_or(0));
            match curve.into_curve() {
                Ok(curve) => curves.push(curve),
                Err(fault) => policy.record(&mut problems, LoadPart::Curve, position, fault)?,
            }
        }
        if max_id > MAX_ENTRY_ID {
            return Err(FileError::Invalid(format!(
                "entry id {max_id} is above {MAX_ENTRY_ID}"
            )));
        }
        let doc = Document {
            settings: self.settings,
            entries,
            curves,
        };
        let mut session = Session::from_document(doc, max_id);
        session.set_plot_view(plot.view);
        // The remembered place first: a visible `pane` then overrides it through `set_pane`.
        session.set_last_pane(plot.last_pane);
        session.set_pane(plot.pane);
        Ok((session, problems))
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

    /// The largest id the entry names: its own, or the largest of its command's input ids (an
    /// input may name an entry that was deleted; its id must not be issued again).
    fn max_id(&self) -> u64 {
        let inputs_max = match &self.provenance {
            ProvenanceV1::Command { inputs, .. } => inputs.iter().copied().max().unwrap_or(0),
            ProvenanceV1::Authored => 0,
        };
        self.id.max(inputs_max)
    }

    /// The entry as the session holds it, at `position` in the file; `None` when its text
    /// cannot be read and `policy` leaves it out. What cannot be read is added to `problems`,
    /// one problem for an entry at most: an unreadable text hides the origin's faults.
    fn into_entry(
        self,
        position: usize,
        policy: Unreadable,
        problems: &mut Vec<LoadProblem>,
    ) -> Result<Option<Entry>, FileError> {
        let id = EntryId(self.id);
        let body = if self.kind == "comment" {
            Body::Comment(self.text)
        } else {
            match parse_entry_expr(id, "entry text", &self.text) {
                Ok(expr) => Body::Expr(expr),
                Err(fault) => {
                    let comment = format!("Unreadable ({}): {}", fault.reason, fault.text);
                    policy.record(problems, LoadPart::Entry, position, fault)?;
                    return Ok((policy == Unreadable::KeepAsComment).then(|| Entry {
                        id,
                        body: Body::Comment(plain_comment(&comment)),
                        input: None,
                        provenance: Provenance::Authored,
                    }));
                }
            }
        };
        let provenance = match self.provenance.into_provenance(id) {
            Ok(provenance) => provenance,
            Err(fault) => {
                policy.record(problems, LoadPart::Origin, position, fault)?;
                Provenance::Authored
            }
        };
        Ok(Some(Entry {
            id,
            body,
            input: self.input,
            provenance,
        }))
    }
}

/// Parses canonical expression text belonging to entry `id`; text that does not parse refuses
/// the file as [`FileError::Invalid`], saying which entry and what text.
fn parse_entry_expr(id: EntryId, what: &str, text: &str) -> Result<Expr, Fault> {
    parse_canonical_expr(
        &format!("entry #{}: the {what}", id.0),
        text,
        FileError::Invalid,
    )
}

/// An entry's kind as the file spells it.
fn kind_str(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Expression => "expression",
        EntryKind::Equation => "equation",
        EntryKind::Definition => "definition",
        EntryKind::Comment => "comment",
        EntryKind::Declaration => "declaration",
    }
}

/// The `plots` field as written and read: an array that holds one plot. Written only when the
/// plot is not the default, so files without a plot stay unchanged. On read, unknown fields are ignored and a missing `pane` reads as
/// hidden; the expression texts are parsed afterwards by [`CurveV1::into_curve`].
#[derive(Serialize, Deserialize)]
struct PlotV1 {
    curves: Vec<CurveV1>,
    #[serde(with = "PlotViewDef")]
    view: PlotView,
    #[serde(with = "PanePlaceDef", default)]
    pane: PanePlace,
    /// Where the pane was last shown: left out when Beside, and missing in files
    /// written before it existed, so both read as Beside through `default_last_pane`.
    #[serde(
        with = "PanePlaceDef",
        default = "default_last_pane",
        skip_serializing_if = "is_beside"
    )]
    last_pane: PanePlace,
}

/// The default of [`PlotV1::last_pane`]: Beside.
fn default_last_pane() -> PanePlace {
    PanePlace::Beside
}

/// Whether `place` is Beside, the default of [`PlotV1::last_pane`], which is left out of the
/// file.
fn is_beside(place: &PanePlace) -> bool {
    *place == PanePlace::Beside
}

/// The plot of a session file that has none: no curves, the default view, no pane shown and
/// Beside remembered.
impl Default for PlotV1 {
    fn default() -> Self {
        Self {
            curves: Vec::new(),
            view: PlotView::default(),
            pane: PanePlace::Hidden,
            last_pane: default_last_pane(),
        }
    }
}

/// The `plots` field as written from the session: one array with the session's single plot,
/// or `None` when the plot is the default (no curves, the default view, no pane shown and no
/// remembered place beyond Beside), so the file has no `plots` field at all.
fn plot_file(session: &Session) -> Option<Vec<PlotV1>> {
    let curves = session.curves();
    let view = session.plot_view();
    let pane = session.pane();
    let last_pane = session.last_pane();
    if curves.is_empty()
        && *view == PlotView::default()
        && pane == PanePlace::Hidden
        && last_pane == PanePlace::Beside
    {
        return None;
    }
    Some(vec![PlotV1 {
        curves: curves.iter().map(CurveV1::from_curve).collect(),
        view: *view,
        pane,
        last_pane,
    }])
}

/// One curve as written and read: the expression in canonical text (parsed on read), the
/// source entry id, the parametric range, the discrete point count and the domain relations in
/// canonical text, each left out when absent.
#[derive(Serialize, Deserialize)]
struct CurveV1 {
    expr: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    range: Option<(String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    discrete: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    domain: Vec<String>,
}

impl CurveV1 {
    fn from_curve(curve: &Curve) -> Self {
        Self {
            expr: print_canonical(&curve.expr),
            source: curve.source.map(|id| id.0),
            range: curve
                .range
                .as_ref()
                .map(|(min, max)| (print_canonical(min), print_canonical(max))),
            discrete: curve.discrete,
            domain: curve.domain.iter().map(print_canonical).collect(),
        }
    }

    /// The curve as the session holds it: the expression texts parsed as canonical
    /// expressions and the discrete count range-checked. A text that does not parse, or a count
    /// outside [`MIN_DISCRETE`]..=[`MAX_DISCRETE`], refuses the file as [`FileError::Plot`].
    fn into_curve(self) -> Result<Curve, Fault> {
        let range = self
            .range
            .map(|(min, max)| {
                Ok((
                    parse_plot_expr(&min, "a range's min")?,
                    parse_plot_expr(&max, "a range's max")?,
                ))
            })
            .transpose()?;
        let discrete = match self.discrete {
            Some(count) if (MIN_DISCRETE..=MAX_DISCRETE).contains(&count) => Some(count),
            Some(count) => {
                let reason =
                    format!("discrete count {count} is outside {MIN_DISCRETE}..={MAX_DISCRETE}");
                return Err(Fault {
                    text: self.expr,
                    error: FileError::Plot(format!("a curve's {reason}")),
                    reason,
                });
            }
            None => None,
        };
        let domain = self
            .domain
            .iter()
            .map(|text| parse_plot_expr(text, "a curve's domain"))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Curve {
            expr: parse_plot_expr(&self.expr, "a curve's expr")?,
            source: self.source.map(EntryId),
            range,
            discrete,
            domain,
        })
    }
}

/// Serde remote mirror of [`PlotView`]: the file spells the view's fields in this order —
/// `x`, `y`, `lock_aspect`, `grid` — so the public type carries no serde derives.
#[derive(Serialize, Deserialize)]
#[serde(remote = "PlotView")]
struct PlotViewDef {
    x: (f64, f64),
    y: (f64, f64),
    lock_aspect: bool,
    grid: bool,
}

/// Serde remote mirror of [`PanePlace`]: the file spells the variants in lowercase. A missing
/// `pane` field reads as hidden through the field's `default` (the remote type's own
/// `Default`).
#[derive(Serialize, Deserialize)]
#[serde(remote = "PanePlace", rename_all = "lowercase")]
enum PanePlaceDef {
    Beside,
    Under,
    Hidden,
}

/// Reads the raw `plots` field: the default [`PlotV1`] when the field is missing or an empty
/// array, otherwise the first plot — unknown fields inside it are ignored. Anything of the
/// wrong shape is refused as [`FileError::Plot`].
fn parse_plots(plots: Option<Value>) -> Result<PlotV1, FileError> {
    let Some(plots) = plots else {
        return Ok(PlotV1::default());
    };
    let Some(array) = plots.as_array() else {
        return Err(FileError::Plot(
            "the plots field is not an array".to_string(),
        ));
    };
    let Some(first) = array.first() else {
        return Ok(PlotV1::default());
    };
    serde_json::from_value(first.clone()).map_err(|err| FileError::Plot(err.to_string()))
}

/// Parses one canonical expression text of the plot; text that does not parse refuses the file
/// as [`FileError::Plot`].
fn parse_plot_expr(text: &str, what: &str) -> Result<Expr, Fault> {
    parse_canonical_expr(what, text, FileError::Plot)
}

/// Parses canonical expression text; for text that does not parse, the fault's reason is the
/// parse error without its place, and its error is `error` applied to the message
/// `{what} {text:?} does not parse as a canonical expression: {err}`.
fn parse_canonical_expr(
    what: &str,
    text: &str,
    error: fn(String) -> FileError,
) -> Result<Expr, Fault> {
    parse_canonical(text).map_err(|err| Fault {
        text: text.to_string(),
        reason: err.kind.to_string(),
        error: error(format!(
            "{what} {text:?} does not parse as a canonical expression: {err}"
        )),
    })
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
        #[serde(with = "SessionSettingsDef")]
        settings: SessionSettings,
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
                settings: settings.clone(),
            },
        }
    }

    /// The provenance as the session holds it; the fault is that of the first argument, by
    /// name, whose expression does not parse.
    fn into_provenance(self, id: EntryId) -> Result<Provenance, Fault> {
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
                    settings,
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

    fn into_arg(self, id: EntryId) -> Result<ArgValue, Fault> {
        match self {
            Self::Int(value) => Ok(ArgValue::Int(value)),
            Self::Text(text) => Ok(ArgValue::Text(text)),
            Self::Expr { expr } => Ok(ArgValue::Expr(parse_entry_expr(
                id,
                "argument expression",
                &expr,
            )?)),
        }
    }
}

/// The settings as the file spells them: a serde remote mirror of [`SessionSettings`], so the
/// public type carries no serde derives. The enum fields go through their own remote mirrors.
/// The precision, digits and radix fields are read with their defaults when a file written
/// before them existed does not carry them, and are written only when they differ from the
/// default, so a default session's settings block is unchanged.
#[derive(Serialize, Deserialize)]
#[serde(remote = "SessionSettings")]
struct SessionSettingsDef {
    #[serde(with = "InputModeDef")]
    input_mode: InputMode,
    #[serde(with = "ImplicitMulDef")]
    implicit_mul: ImplicitMul,
    #[serde(with = "DomainDef")]
    domain: Domain,
    #[serde(with = "AngleUnitDef")]
    angle_unit: AngleUnit,
    #[serde(with = "PrecisionDef", default, skip_serializing_if = "is_exact")]
    precision: Precision,
    #[serde(
        default,
        deserialize_with = "deserialize_digits",
        skip_serializing_if = "Option::is_none"
    )]
    digits: Option<u32>,
    #[serde(
        default = "default_radix",
        deserialize_with = "deserialize_radix",
        skip_serializing_if = "is_ten"
    )]
    radix_in: u32,
    #[serde(
        default = "default_radix",
        deserialize_with = "deserialize_radix",
        skip_serializing_if = "is_ten"
    )]
    radix_out: u32,
    assumptions: Vec<String>,
}

/// Serde remote mirror of [`Precision`]: the file spells the variants in snake_case.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Precision", rename_all = "snake_case")]
enum PrecisionDef {
    Exact,
    Mixed,
    Approximate,
}

/// The radix a file without a radix field reads as: base 10.
fn default_radix() -> u32 {
    RADIX_TEN
}

/// Whether `precision` is the default Exact, which the file leaves out.
fn is_exact(precision: &Precision) -> bool {
    *precision == Precision::Exact
}

/// Whether `radix` is the default base 10, which the file leaves out.
fn is_ten(radix: &u32) -> bool {
    *radix == RADIX_TEN
}

/// Reads `digits`: `None`, or a whole number within [`MIN_DIGITS`]..=[`MAX_DIGITS`]. Any other
/// value is a serde error, which [`Session::from_json`] reports as [`FileError::Invalid`].
fn deserialize_digits<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    match Option::<u32>::deserialize(deserializer)? {
        None => Ok(None),
        Some(digits) if (MIN_DIGITS..=MAX_DIGITS).contains(&digits) => Ok(Some(digits)),
        Some(digits) => Err(serde::de::Error::custom(format!(
            "digits {digits} is outside {MIN_DIGITS}..={MAX_DIGITS}"
        ))),
    }
}

/// Reads a radix (`radix_in` or `radix_out`): a whole number within
/// [`MIN_RADIX`]..=[`MAX_RADIX`]. Any other value is a serde error, which
/// [`Session::from_json`] reports as [`FileError::Invalid`].
fn deserialize_radix<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    let radix = u32::deserialize(deserializer)?;
    if (MIN_RADIX..=MAX_RADIX).contains(&radix) {
        Ok(radix)
    } else {
        Err(serde::de::Error::custom(format!(
            "a radix of {radix} is outside {MIN_RADIX}..={MAX_RADIX}"
        )))
    }
}

/// Serde remote mirror of [`InputMode`]: the file spells the variants in snake_case.
#[derive(Serialize, Deserialize)]
#[serde(remote = "InputMode", rename_all = "snake_case")]
enum InputModeDef {
    Character,
    Word,
}

/// Serde remote mirror of [`ImplicitMul`]: the file spells the variants in snake_case.
#[derive(Serialize, Deserialize)]
#[serde(remote = "ImplicitMul", rename_all = "snake_case")]
enum ImplicitMulDef {
    Normal,
    Tight,
}

/// Serde remote mirror of [`Domain`]: the file spells the variants in snake_case.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Domain", rename_all = "snake_case")]
enum DomainDef {
    Real,
    Complex,
}

/// Serde remote mirror of [`AngleUnit`]: the file spells the variants in snake_case.
#[derive(Serialize, Deserialize)]
#[serde(remote = "AngleUnit", rename_all = "snake_case")]
enum AngleUnitDef {
    Radian,
    Degree,
}
