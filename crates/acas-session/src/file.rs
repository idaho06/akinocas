//! The session file `*.acas` (document-model.md §4; ADR 0009; ADR 0023): the session saved as
//! JSON text, format version 1. Expressions are stored as canonical text, so save → load →
//! save gives the same file (ADR 0023). Reading is forward-tolerant: unknown fields are
//! ignored, and [`migrate`] is the hook where future format versions add their steps.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_expr::{Expr, Path, parse_canonical, print_canonical};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::entry::{Body, Entry, EntryId, EntryKind};
use crate::plot::{Curve, PanePlace, PlotView};
use crate::provenance::{ArgValue, Provenance};
use crate::session::{Document, Session};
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
    /// The `plots` field is not the plot's shape, or a curve's expression does not parse (the
    /// message says what).
    #[error("unreadable plot: {0}")]
    Plot(String),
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
    /// the header, the settings, the entries in display order and the plot, expressions as
    /// canonical text (document-model.md §4; ADR 0009). The `plots` field is written only when
    /// the plot is not the default (ADR 0028 §9).
    pub fn to_json(&self) -> String {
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
        // Written from the structs, not a `Value`, so the keys keep the order of
        // document-model §4 (a `Value` sorts them). Serializing these plain mirror types cannot
        // fail (no custom serializers, no non-string map keys); the fallback only keeps the
        // no-panic rule should that ever change.
        serde_json::to_string_pretty(&file).unwrap_or_else(|_| "null".to_string())
    }

    /// Loads a session from `*.acas` JSON text: parses it, checks the `format` field, reads
    /// `format_version` and runs [`migrate`], then rebuilds the session — the file's settings,
    /// entries and plot in order, the definitions rebuilt, an empty history, and `last_id` the
    /// largest id among all entry ids, provenance input ids and curve source ids, so new ids
    /// never collide. Unknown fields are ignored (forward tolerance).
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
/// private so the public types carry no serde derives. The `plots` field comes after the
/// entries and is left out when the plot is the default (ADR 0028 §9).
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
    /// the largest id named anywhere (entries, provenance inputs, curve sources).
    fn into_session(self) -> Result<Session, FileError> {
        let mut entries: Vec<Arc<Entry>> = Vec::with_capacity(self.entries.len());
        let mut seen: HashSet<u64> = HashSet::new();
        for entry in self.entries {
            if !seen.insert(entry.id) {
                return Err(FileError::DuplicateId(EntryId(entry.id)));
            }
            entries.push(Arc::new(entry.into_entry()?));
        }
        let (curves, view, pane) = parse_plots(self.plots)?;
        let entry_max = entries
            .iter()
            .map(|entry| entry_max_id(entry))
            .max()
            .unwrap_or(0);
        let curve_max = curves
            .iter()
            .filter_map(|curve| curve.source.map(|id| id.0))
            .max()
            .unwrap_or(0);
        let doc = Document {
            settings: self.settings,
            entries,
            curves,
        };
        let mut session = Session::from_document(doc, entry_max.max(curve_max));
        session.set_plot_view(view);
        session.set_pane(pane);
        Ok(session)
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
            Body::Expr(parse_entry_expr(id, "entry text", &self.text)?)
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

/// Parses canonical expression text belonging to entry `id`; text that does not parse is
/// refused as [`FileError::Invalid`], saying which entry and what text.
fn parse_entry_expr(id: EntryId, what: &str, text: &str) -> Result<Expr, FileError> {
    parse_canonical(text).map_err(|err| {
        FileError::Invalid(format!(
            "entry #{}: the {what} {text:?} does not parse as a canonical expression: {err}",
            id.0
        ))
    })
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

/// The `plots` field as written: one plot in v1 (ADR 0028 §8), an array so later versions can
/// hold more. Written only when the plot is not the default, so old files stay unchanged
/// (ADR 0028 §9).
#[derive(Serialize)]
struct PlotV1 {
    curves: Vec<CurveV1>,
    view: ViewV1,
    pane: &'static str,
}

/// The `plots` field as written from the session: one array with the session's single plot,
/// or `None` when the plot is the default (no curves, the default view, no pane shown), so
/// the file has no `plots` field at all.
fn plot_file(session: &Session) -> Option<Vec<PlotV1>> {
    let curves = session.curves();
    let view = session.plot_view();
    let pane = session.pane();
    if curves.is_empty() && *view == PlotView::default() && pane == PanePlace::Hidden {
        return None;
    }
    Some(vec![PlotV1 {
        curves: curves.iter().map(CurveV1::from_curve).collect(),
        view: ViewV1 {
            x: view.x,
            y: view.y,
            lock_aspect: view.lock_aspect,
            grid: view.grid,
        },
        pane: pane_str(pane),
    }])
}

/// One curve as written: the expression in canonical text, the source entry id and the
/// parametric range, each left out when absent.
#[derive(Serialize)]
struct CurveV1 {
    expr: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    range: Option<(String, String)>,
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
        }
    }
}

/// The plot's view as written.
#[derive(Serialize)]
struct ViewV1 {
    x: (f64, f64),
    y: (f64, f64),
    lock_aspect: bool,
    grid: bool,
}

/// Where the pane is shown, as the file spells it.
fn pane_str(pane: PanePlace) -> &'static str {
    match pane {
        PanePlace::Beside => "beside",
        PanePlace::Under => "under",
        PanePlace::Hidden => "hidden",
    }
}

/// Reads the raw `plots` field: the default plot (no curves, the default view, no pane) when
/// the field is missing or an empty array, otherwise the first plot's curves, view and pane
/// (one plot per session in v1, ADR 0028 §8). Anything of the wrong shape is refused as
/// [`FileError::Plot`]; unknown fields inside the plot are ignored.
fn parse_plots(plots: Option<Value>) -> Result<(Vec<Curve>, PlotView, PanePlace), FileError> {
    let default = || (Vec::new(), PlotView::default(), PanePlace::Hidden);
    let Some(plots) = plots else {
        return Ok(default());
    };
    let Some(array) = plots.as_array() else {
        return Err(FileError::Plot(
            "the plots field is not an array".to_string(),
        ));
    };
    let Some(first) = array.first() else {
        return Ok(default());
    };
    let Some(plot) = first.as_object() else {
        return Err(FileError::Plot("a plot is not an object".to_string()));
    };
    let curves = parse_curves(plot.get("curves"))?;
    let view = parse_view(plot.get("view"))?;
    let pane = parse_pane(plot.get("pane"))?;
    Ok((curves, view, pane))
}

/// Reads a plot's `curves` field: an array of curve objects.
fn parse_curves(value: Option<&Value>) -> Result<Vec<Curve>, FileError> {
    let Some(value) = value else {
        return Err(FileError::Plot("a plot has no curves field".to_string()));
    };
    let Some(array) = value.as_array() else {
        return Err(FileError::Plot(
            "the curves field is not an array".to_string(),
        ));
    };
    array.iter().map(parse_curve).collect()
}

/// Reads one curve object: its `expr` must parse as a canonical expression; `source` and
/// `range` are optional.
fn parse_curve(value: &Value) -> Result<Curve, FileError> {
    let Some(object) = value.as_object() else {
        return Err(FileError::Plot("a curve is not an object".to_string()));
    };
    let expr = parse_plot_expr(object.get("expr"), "a curve's expr")?;
    let source = match object.get("source") {
        None => None,
        Some(source) => Some(EntryId(source.as_u64().ok_or_else(|| {
            FileError::Plot("a curve's source is not a whole number".to_string())
        })?)),
    };
    let range = match object.get("range") {
        None => None,
        Some(range) => Some(parse_range(range)?),
    };
    Ok(Curve {
        expr,
        source,
        range,
    })
}

/// Reads a curve's `range`: an array of exactly two canonical expression texts.
fn parse_range(value: &Value) -> Result<(Expr, Expr), FileError> {
    let Some(array) = value.as_array() else {
        return Err(FileError::Plot(
            "a curve's range is not an array".to_string(),
        ));
    };
    if array.len() != 2 {
        return Err(FileError::Plot(
            "a curve's range is not a pair of bounds".to_string(),
        ));
    }
    let min = parse_plot_expr(array.first(), "a range's min")?;
    let max = parse_plot_expr(array.get(1), "a range's max")?;
    Ok((min, max))
}

/// Reads one canonical expression text of the plot; text that does not parse is refused as
/// [`FileError::Plot`].
fn parse_plot_expr(value: Option<&Value>, what: &str) -> Result<Expr, FileError> {
    let Some(Value::String(text)) = value else {
        return Err(FileError::Plot(format!("{what} is missing or not text")));
    };
    parse_canonical(text).map_err(|err| {
        FileError::Plot(format!(
            "{what} {text:?} does not parse as a canonical expression: {err}"
        ))
    })
}

/// Reads a plot's `view` field: an object with the two ranges and the two pane options.
fn parse_view(value: Option<&Value>) -> Result<PlotView, FileError> {
    let Some(object) = value.and_then(Value::as_object) else {
        return Err(FileError::Plot(
            "a plot's view is missing or not an object".to_string(),
        ));
    };
    Ok(PlotView {
        x: parse_span(object.get("x"), "the view's x")?,
        y: parse_span(object.get("y"), "the view's y")?,
        lock_aspect: parse_bool(object.get("lock_aspect"), "the view's lock_aspect")?,
        grid: parse_bool(object.get("grid"), "the view's grid")?,
    })
}

/// Reads one of the view's ranges: an array of exactly two numbers.
fn parse_span(value: Option<&Value>, what: &str) -> Result<(f64, f64), FileError> {
    let Some(array) = value.and_then(Value::as_array) else {
        return Err(FileError::Plot(format!(
            "{what} is missing or not an array"
        )));
    };
    if array.len() != 2 {
        return Err(FileError::Plot(format!("{what} is not a pair of bounds")));
    }
    let bound = |value: Option<&Value>| {
        value
            .and_then(Value::as_f64)
            .ok_or_else(|| FileError::Plot(format!("{what} has a bound that is not a number")))
    };
    Ok((bound(array.first())?, bound(array.get(1))?))
}

/// Reads one of the view's boolean options.
fn parse_bool(value: Option<&Value>, what: &str) -> Result<bool, FileError> {
    value
        .and_then(Value::as_bool)
        .ok_or_else(|| FileError::Plot(format!("{what} is missing or not a boolean")))
}

/// Reads a plot's `pane` field: one of the three spellings, or absent for a hidden pane.
fn parse_pane(value: Option<&Value>) -> Result<PanePlace, FileError> {
    match value {
        None => Ok(PanePlace::Hidden),
        Some(Value::String(pane)) => match pane.as_str() {
            "beside" => Ok(PanePlace::Beside),
            "under" => Ok(PanePlace::Under),
            "hidden" => Ok(PanePlace::Hidden),
            other => Err(FileError::Plot(format!("unknown pane place {other:?}"))),
        },
        Some(_) => Err(FileError::Plot("the pane field is not text".to_string())),
    }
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

    fn into_arg(self, id: EntryId) -> Result<ArgValue, FileError> {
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
    assumptions: Vec<String>,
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
