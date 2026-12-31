//! The session: settings and entries in display order.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;

use acas_expr::parser::{EntryLookup, ParseContext};
use acas_expr::{Bound, Expr, Name};

use crate::definitions::Definitions;
use crate::entry::{Body, Entry, EntryId};
use crate::error::EditError;
use crate::plot::{Curve, PanePlace, PlotView};
use crate::provenance::{ArgValue, Provenance};
use crate::settings::SessionSettings;
use crate::undo::UndoStack;

/// The document a session edits: its settings, its entries in display order and its plot's
/// curves. This is what two sessions compare, what an undo step keeps and what a file holds.
/// The entries are shared behind [`Arc`], so a copy is cheap.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Document {
    pub(crate) settings: SessionSettings,
    pub(crate) entries: Vec<Arc<Entry>>,
    pub(crate) curves: Vec<Curve>,
}

/// The open document with its derived state: the definitions it makes, the id counter, an
/// undo history of at most [`crate::UNDO_LIMIT`] steps, the plot's view and the pane's
/// place, and the revision and replacement counters. Two sessions are equal when their
/// documents are; the history, the id counter, the view, the pane and the counters are not
/// compared.
#[derive(Clone, Debug)]
pub struct Session {
    doc: Document,
    /// The definitions the entries make, rebuilt on every change.
    definitions: Definitions,
    /// The last id issued (0 = none); ids are never reused, not even after an undo.
    last_id: u64,
    history: UndoStack,
    /// The plot's view; saved but not undone.
    plot_view: PlotView,
    /// Where the plot pane is shown; saved but not undone.
    pane: PanePlace,
    /// Where the pane was last shown, Beside at first; saved but not undone. Never
    /// Hidden, so show/hide can reopen the pane where it was.
    last_pane: PanePlace,
    /// How many changes have been recorded; see [`Session::revision`].
    revision: u64,
    /// How many entries changes have been recorded; see [`Session::entries_revision`].
    entries_revision: u64,
    /// How many whole-session replacements have been recorded; see [`Session::replacements`].
    replacements: u64,
}

impl Default for Session {
    /// The derived default would read `last_pane` as `PanePlace::default()` — Hidden — but the
    /// remembered place is never hidden, so it starts Beside.
    fn default() -> Self {
        Self {
            doc: Document::default(),
            definitions: Definitions::default(),
            last_id: 0,
            history: UndoStack::default(),
            plot_view: PlotView::default(),
            pane: PanePlace::default(),
            last_pane: PanePlace::Beside,
            revision: 0,
            entries_revision: 0,
            replacements: 0,
        }
    }
}

impl PartialEq for Session {
    fn eq(&self, other: &Self) -> bool {
        self.doc == other.doc
    }
}

impl Eq for Session {}

impl Session {
    /// An empty session with the default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty session with these settings and an empty history, as New makes it: the
    /// settings are not an undo step.
    pub fn with_settings(settings: SessionSettings) -> Self {
        Self::from_document(
            Document {
                settings,
                ..Document::default()
            },
            0,
        )
    }

    /// A session holding `doc` with an empty history, as loading a file builds it;
    /// `last_id` is the highest id in use. The plot's view and pane start at their defaults;
    /// the loader sets them from the file afterwards.
    pub(crate) fn from_document(doc: Document, last_id: u64) -> Self {
        let definitions = Definitions::from_entries(doc.entries.iter().map(Arc::as_ref));
        Self {
            doc,
            definitions,
            last_id,
            history: UndoStack::default(),
            plot_view: PlotView::default(),
            pane: PanePlace::default(),
            last_pane: PanePlace::Beside,
            revision: 0,
            entries_revision: 0,
            replacements: 0,
        }
    }

    /// The session's settings.
    pub fn settings(&self) -> &SessionSettings {
        &self.doc.settings
    }

    /// Replaces the session's settings; the entries are not touched.
    pub fn set_settings(&mut self, settings: SessionSettings) {
        self.change(|doc| doc.settings = settings);
    }

    /// Appends an expression entry at the end and returns its new id.
    pub fn append(&mut self, expr: Expr, input: Option<String>, provenance: Provenance) -> EntryId {
        self.insert(self.doc.entries.len(), Body::Expr(expr), input, provenance)
    }

    /// Appends one authored entry per body, with no input text, as ONE undo step, and returns
    /// their new ids in order. An empty list changes nothing.
    pub fn append_all(&mut self, bodies: Vec<Body>) -> Vec<EntryId> {
        if bodies.is_empty() {
            return Vec::new();
        }
        let entries: Vec<Arc<Entry>> = bodies
            .into_iter()
            .map(|body| self.new_entry(body, None, Provenance::Authored))
            .collect();
        let ids = entries.iter().map(|entry| entry.id).collect();
        self.change(|doc| doc.entries.extend(entries));
        ids
    }

    /// Appends a comment at the end and returns its new id, with no input and authored
    /// provenance.
    pub fn append_comment(&mut self, text: String) -> EntryId {
        let end = self.doc.entries.len();
        self.insert(end, Body::Comment(text), None, Provenance::Authored)
    }

    /// Inserts an expression entry at position `n` (`1..=len+1`; `len+1` appends): it becomes
    /// `#n` and the entries from `#n` on shift down. Returns its new id.
    pub fn insert_at(
        &mut self,
        n: usize,
        expr: Expr,
        input: Option<String>,
        provenance: Provenance,
    ) -> Result<EntryId, EditError> {
        let index = self.insertion_index(n)?;
        Ok(self.insert(index, Body::Expr(expr), input, provenance))
    }

    /// Inserts a comment at position `n`, like [`Session::insert_at`].
    pub fn insert_comment_at(&mut self, n: usize, text: String) -> Result<EntryId, EditError> {
        let index = self.insertion_index(n)?;
        Ok(self.insert(index, Body::Comment(text), None, Provenance::Authored))
    }

    /// Removes the entry with this id and returns it; the entries below shift up.
    pub fn delete(&mut self, id: EntryId) -> Result<Arc<Entry>, EditError> {
        let index = self.require(id)?;
        let removed = Arc::clone(&self.doc.entries[index]);
        self.change(|doc| {
            doc.entries.remove(index);
        });
        Ok(removed)
    }

    /// Moves the entry with this id to position `n` (`1..=len`); the others keep their order.
    pub fn move_to(&mut self, id: EntryId, n: usize) -> Result<(), EditError> {
        let from = self.require(id)?;
        if n == 0 || n > self.doc.entries.len() {
            return Err(EditError::NoSuchPosition(n));
        }
        let to = n - 1;
        self.change(|doc| {
            if from < to {
                doc.entries[from..=to].rotate_left(1);
            } else {
                doc.entries[to..=from].rotate_right(1);
            }
        });
        Ok(())
    }

    /// Replaces a comment's text, keeping its id, input, provenance and position. Expressions
    /// are snapshots and cannot be edited.
    pub fn edit_comment(&mut self, id: EntryId, text: String) -> Result<(), EditError> {
        let index = self.require(id)?;
        let old = &self.doc.entries[index];
        if !matches!(old.body, Body::Comment(_)) {
            return Err(EditError::NotAComment(id));
        }
        let edited = Arc::new(Entry {
            id,
            body: Body::Comment(text),
            input: old.input.clone(),
            provenance: old.provenance.clone(),
        });
        self.change(|doc| doc.entries[index] = edited);
        Ok(())
    }

    /// Replaces the whole document with `other`'s, as loading a file does, and clears the
    /// undo history: nothing from before the replacement can be undone. The id counter
    /// becomes the higher of the two, so ids stay unique. `other`'s history is discarded;
    /// its plot's view and pane come along.
    pub fn replace_all(&mut self, other: Session) {
        self.history = UndoStack::default();
        self.doc = other.doc;
        self.definitions = other.definitions;
        self.last_id = self.last_id.max(other.last_id);
        self.plot_view = other.plot_view;
        self.pane = other.pane;
        self.last_pane = other.last_pane;
        self.revision += 1;
        self.entries_revision += 1;
        self.replacements += 1;
    }

    /// Undoes the last change. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.undo(self.doc.clone()) else {
            return false;
        };
        self.restore(previous);
        true
    }

    /// Redoes the last undone change. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.history.redo(self.doc.clone()) else {
            return false;
        };
        self.restore(next);
        true
    }

    /// The revision: a counter that goes up on every recorded change — an edit, a settings
    /// change, `replace_all`, an undo or a redo that changed something, a changed plot view or
    /// pane place — and never on a read or a refused edit. The app compares it with the
    /// revision it last saved or opened to know whether the session is dirty.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The entries revision: a counter that goes up on every entries change — an append, a
    /// delete, an edit, an undo, a redo or a replace-all — while [`Session::revision`] also
    /// moves on a plot view, pane or settings change. The MCP server watches this counter
    /// to notify `acas://entries` subscribers.
    pub fn entries_revision(&self) -> u64 {
        self.entries_revision
    }

    /// The replacement count: how many whole-session replacements ([`Session::replace_all`])
    /// have been recorded. Entry ids are only unique within one replacement — a loaded file
    /// numbers its entries from 1 — so a cache keyed by entry id starts over when this count
    /// moves. An append, an undo, a redo, a delete or an edit does not move it.
    pub fn replacements(&self) -> u64 {
        self.replacements
    }

    /// Whether there is a change to undo.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Whether there is an undone change to redo.
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Every edit goes through here, after it has been validated (a refused edit records
    /// nothing): the document before it becomes an undo step, the edit is applied and the
    /// definitions are rebuilt (the later definition of a name wins).
    fn change(&mut self, edit: impl FnOnce(&mut Document)) {
        self.history.record(self.doc.clone());
        edit(&mut self.doc);
        self.rebuild_definitions();
        self.revision += 1;
        self.entries_revision += 1;
    }

    /// Inserts a new entry at `index` (0-based, already checked) with the next id.
    fn insert(
        &mut self,
        index: usize,
        body: Body,
        input: Option<String>,
        provenance: Provenance,
    ) -> EntryId {
        let entry = self.new_entry(body, input, provenance);
        let id = entry.id;
        self.change(|doc| doc.entries.insert(index, entry));
        id
    }

    /// An entry with the next id, not yet in the document.
    fn new_entry(
        &mut self,
        body: Body,
        input: Option<String>,
        provenance: Provenance,
    ) -> Arc<Entry> {
        self.last_id += 1;
        Arc::new(Entry {
            id: EntryId(self.last_id),
            body,
            input,
            provenance,
        })
    }

    /// The 0-based index for inserting at position `n` (`1..=len+1`).
    fn insertion_index(&self, n: usize) -> Result<usize, EditError> {
        if n == 0 || n > self.doc.entries.len() + 1 {
            return Err(EditError::NoSuchPosition(n));
        }
        Ok(n - 1)
    }

    /// The index of the entry with this id, or [`EditError::NoSuchEntry`].
    fn require(&self, id: EntryId) -> Result<usize, EditError> {
        self.index_of(id).ok_or(EditError::NoSuchEntry(id))
    }

    /// Restores an earlier or later document from the history and counts it as a change: the
    /// revisions go up one. The id counter is untouched, so no id is ever reissued.
    fn restore(&mut self, doc: Document) {
        self.doc = doc;
        self.rebuild_definitions();
        self.revision += 1;
        self.entries_revision += 1;
    }

    /// Rebuilds the definitions environment from the entries in display order.
    fn rebuild_definitions(&mut self) {
        self.definitions = Definitions::from_entries(self.doc.entries.iter().map(Arc::as_ref));
    }

    /// The definitions environment: every definition entry, the later one winning. A command
    /// run on an entry reads [`Session::definitions_for`].
    pub fn definitions(&self) -> &Definitions {
        &self.definitions
    }

    /// The definitions a command on `entry` acts with: the definition entries strictly above
    /// it, the nearest one of a name winning — the entry's own definition does not count.
    /// `None`, or an id that is not in the session, borrows the whole session's
    /// [`Session::definitions`]: what acts with no source entry reads them all.
    pub fn definitions_for(&self, entry: Option<EntryId>) -> Cow<'_, Definitions> {
        let above = self.entries_above(entry);
        // All the entries borrow the cached environment; a strict prefix is built from them.
        if above.len() == self.doc.entries.len() {
            Cow::Borrowed(&self.definitions)
        } else {
            Cow::Owned(Definitions::from_entries(above.iter().map(Arc::as_ref)))
        }
    }

    /// The per-variable assumptions a command on `entry` acts with, in the session settings'
    /// spelling (`x > 0`, `n integer`): those of each name's latest declaration entry strictly
    /// above `entry` (see [`Session::declaration_of`]), in the order of those entries, after the
    /// settings' own `assumptions` of the other names, unchanged. The entry's own declaration
    /// does not count. `None` or an id not in the session reads all the entries, as
    /// [`Session::definitions_for`] does. Each declaration spells its domain first —
    /// `n integer`, `z complex`, and `x real` for Real with All — and then, when its interval is
    /// not All, the interval's bounds: the sign words give `x > 0`, `x < 0`, `x >= 0`, `x <= 0`,
    /// and a range gives one assumption per finite end, the lower end first — `b > 1`,
    /// `b >= 1/2`, `b < 5`, `b <= -2` — with the exact value in lowest terms.
    pub fn assumptions_for(&self, entry: Option<EntryId>) -> Vec<String> {
        // The latest declaration of each name above the entry: the first declaration seen for
        // a name walking backwards is its latest; reversing restores display order.
        let mut seen: HashSet<&str> = HashSet::new();
        let mut latest: Vec<(&Expr, &str, &str, &str)> = Vec::new();
        for (expr, name, domain, interval) in Self::declarations_rev(self.entries_above(entry)) {
            if seen.insert(name.as_str()) {
                latest.push((expr, name.as_str(), domain, interval));
            }
        }
        latest.reverse();
        // Bounds of two sources can contradict each other, so a declared name takes none of
        // the settings' own.
        let mut assumptions = self.doc.settings.assumptions.clone();
        assumptions.retain(|text| !seen.contains(assumed_name(text)));
        for (expr, name, domain, interval) in latest {
            match domain {
                "integer" => assumptions.push(format!("{name} integer")),
                "complex" => assumptions.push(format!("{name} complex")),
                "real" if interval == "all" => assumptions.push(format!("{name} real")),
                _ => {}
            }
            // When the interval is not All, its bounds: the sign words read as their bounds,
            // and a range spells one assumption per finite end, the lower end first.
            if let Some(range) = expr.declaration_interval() {
                for (end, lower) in [(&range.lower, true), (&range.upper, false)] {
                    if let Some(text) = end_assumption(name, end, lower) {
                        assumptions.push(text);
                    }
                }
            }
        }
        assumptions
    }

    /// The per-variable assumptions the engine gets for the whole session:
    /// [`Session::assumptions_for`] with `None`.
    pub fn assumptions(&self) -> Vec<String> {
        self.assumptions_for(None)
    }

    /// The latest declaration of `name` among the entries, if any: the first declaration of
    /// `name` walking the entries backwards — a later declaration of the name wins, and a
    /// deleted entry does not exist, so an earlier declaration of the name counts again. The
    /// `(domain, interval)` as stored, lowercase.
    pub fn declaration_of(&self, name: &str) -> Option<(&str, &str)> {
        self.declaration_expr(name)
            .and_then(|expr| expr.declaration())
            .map(|(_, domain, interval)| (domain, interval))
    }

    /// The latest declaration entry's expression of `name`, if any — the declaration
    /// [`Session::declaration_of`] finds.
    pub fn declaration_expr(&self, name: &str) -> Option<&Expr> {
        Self::declarations_rev(&self.doc.entries)
            .find(|(_, declared, _, _)| declared.as_str() == name)
            .map(|(expr, _, _, _)| expr)
    }

    /// The declaration entries among `entries`, latest first: walking them backwards, the
    /// first declaration of a name is its latest. Each item is the entry's expression with its `(name, domain, interval)` declaration parts.
    fn declarations_rev<'a>(
        entries: &'a [Arc<Entry>],
    ) -> impl Iterator<Item = (&'a Expr, &'a Name, &'a str, &'a str)> + 'a {
        entries.iter().rev().filter_map(|entry| {
            let expr = entry.expr()?;
            let (name, domain, interval) = expr.declaration()?;
            Some((expr, name, domain, interval))
        })
    }

    /// All entries in display order (`#1` first).
    pub fn entries(&self) -> &[Arc<Entry>] {
        &self.doc.entries
    }

    /// The entry with this id, if it exists.
    pub fn get(&self, id: EntryId) -> Option<&Entry> {
        self.doc.entries.get(self.index_of(id)?).map(Arc::as_ref)
    }

    /// The entry shown as `#n` (1-based position), if it exists.
    pub fn by_position(&self, n: usize) -> Option<&Entry> {
        self.doc.entries.get(n.checked_sub(1)?).map(Arc::as_ref)
    }

    /// The 1-based position (`n` of `#n`) of the entry with this id, if it exists.
    pub fn position_of(&self, id: EntryId) -> Option<usize> {
        self.index_of(id).map(|i| i + 1)
    }

    /// The index of the entry with this id in `entries`, if it exists.
    fn index_of(&self, id: EntryId) -> Option<usize> {
        self.doc.entries.iter().position(|e| e.id == id)
    }

    /// The entries strictly above `entry` in display order: all of them for `None` and an id
    /// not in the session.
    fn entries_above(&self, entry: Option<EntryId>) -> &[Arc<Entry>] {
        match entry.and_then(|id| self.index_of(id)) {
            Some(index) => &self.doc.entries[..index],
            None => &self.doc.entries,
        }
    }

    /// The context to parse author-line input in: the settings' modes and input radix, the
    /// names the definitions introduce and the entries for `#n`, all borrowed from the
    /// session.
    pub fn parse_context(&self) -> ParseContext<'_> {
        ParseContext {
            input_mode: self.doc.settings.input_mode,
            implicit_mul: self.doc.settings.implicit_mul,
            radix_in: self.doc.settings.radix_in,
            user_names: self.definitions.user_names(),
            entries: self,
        }
    }

    /// The status-line origin text of the entry with this id, or `None` if the id is not in
    /// the session. `name` maps a command id to its display name. An authored entry (a typed
    /// expression or a comment) reads `typed`; a command reads its name followed by its
    /// inputs' current positions, `#n` joined by `", "` — `#?` for an input not in the
    /// session, and the first input primed when the command ran on a selection, for example
    /// `Simplify(#2')`. A command with no input entries ran on an expression typed into its
    /// form and reads `Name(typed)`, for example `Simplify(typed)`.
    /// When the command was run and then simplified, the `then` argument holds the outer
    /// command's id as text and the origin wraps the command's text in the outer command's
    /// name, for example `Simplify(Differentiate(#1))`; any
    /// other `then` value is ignored.
    pub fn origin_text(&self, id: EntryId, name: impl Fn(&str) -> String) -> Option<String> {
        self.origin_text_in(id, "typed", name)
    }

    /// [`Session::origin_text`] with `typed` as the word for what no command made, for an
    /// interface in another language.
    pub fn origin_text_in(
        &self,
        id: EntryId,
        typed: &str,
        name: impl Fn(&str) -> String,
    ) -> Option<String> {
        let entry = self.get(id)?;
        match &entry.provenance {
            Provenance::Authored => Some(typed.to_string()),
            Provenance::Command {
                command,
                inputs,
                selection,
                args,
                ..
            } => {
                let command_name = name(command);
                let inner = if inputs.is_empty() {
                    format!("{command_name}({typed})")
                } else {
                    let primed = selection.is_some();
                    let inputs = inputs
                        .iter()
                        .enumerate()
                        .map(|(i, input)| self.input_text(*input, primed && i == 0))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{command_name}({inputs})")
                };
                match args.get("then") {
                    Some(ArgValue::Text(outer)) => Some(format!("{}({inner})", name(outer))),
                    _ => Some(inner),
                }
            }
        }
    }

    /// One entry's position label in the status line: `#n` for the entry at position `n`, or
    /// `#?` when the id is not in the session (unprimed; [`Session::input_text`] adds
    /// the `'` of a selection).
    pub fn position_label(&self, id: EntryId) -> String {
        match self.position_of(id) {
            Some(n) => format!("#{n}"),
            None => "#?".to_string(),
        }
    }

    /// One entry's label in the status line: its current position (see
    /// [`Session::position_label`]) — `#n` for the entry at position `n`, `#?` when the id is
    /// not in the session — primed with `'` when `primed` (a command ran on a selected
    /// part of it). Used by [`Session::origin_text`] and by the commands crate's error
    /// messages (`Simplify(#2')`).
    pub fn input_text(&self, id: EntryId, primed: bool) -> String {
        let mut text = self.position_label(id);
        if primed {
            text.push('\'');
        }
        text
    }
}

/// The name an assumption text is about: `x` in `x > 0`, `n` in `n integer`.
fn assumed_name(text: &str) -> &str {
    let text = text.trim_start();
    let end = text.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '@'));
    &text[..end.unwrap_or(text.len())]
}

/// One finite end of a range declaration as an assumption: `b > 1` for an open lower end,
/// `b >= 1/2` for a closed one, `b < 5` and `b <= -2` for the upper end, the exact value in
/// lowest terms (`3`, `-3`, `1/2`, `-1/2`, `5/2`). `None` for an infinite end.
fn end_assumption(name: &str, end: &Bound, lower: bool) -> Option<String> {
    let value = end.value.as_ref()?;
    let op = match (lower, end.closed) {
        (true, false) => ">",
        (true, true) => ">=",
        (false, false) => "<",
        (false, true) => "<=",
    };
    // `BigRational`'s display is the exact value in lowest terms (`3`, `-3`, `1/2`, `5/2`).
    Some(format!("{name} {op} {value}"))
}

/// The plot: the curves are part of the document and undoable; the view and the pane's
/// place are saved but not undone.
impl Session {
    /// The plot's curves, in the order they were added.
    pub fn curves(&self) -> &[Curve] {
        &self.doc.curves
    }

    /// The 1-based position (`#n`) of the curve's source entry, if the curve has a source
    /// and that entry is still in the session; `None` for a curve from no entry or one whose
    /// source was deleted.
    pub fn curve_position(&self, curve: &Curve) -> Option<usize> {
        curve.source.and_then(|id| self.position_of(id))
    }

    /// Adds a curve at the end of the plot; undoable.
    pub fn add_curve(&mut self, curve: Curve) {
        self.change(|doc| doc.curves.push(curve));
    }

    /// Adds `curves` at the end of the plot, in order, as one undoable change. An empty `curves`
    /// changes nothing and records no undo step.
    pub fn add_curves(&mut self, curves: Vec<Curve>) {
        if curves.is_empty() {
            return;
        }
        self.change(|doc| doc.curves.extend(curves));
    }

    /// Removes the curve at `index` (0-based) and returns it; undoable.
    pub fn remove_curve(&mut self, index: usize) -> Result<Curve, EditError> {
        if index >= self.doc.curves.len() {
            return Err(EditError::NoSuchCurve(index));
        }
        let removed = self.doc.curves[index].clone();
        self.change(|doc| {
            doc.curves.remove(index);
        });
        Ok(removed)
    }

    /// Removes every curve; undoable. With no curves it changes nothing and records no undo
    /// step.
    pub fn clear_curves(&mut self) {
        if self.doc.curves.is_empty() {
            return;
        }
        self.change(|doc| doc.curves.clear());
    }

    /// The plot's view.
    pub fn plot_view(&self) -> &PlotView {
        &self.plot_view
    }

    /// Replaces the plot's view; saved but not undone. Setting the view the plot already
    /// has changes nothing.
    pub fn set_plot_view(&mut self, view: PlotView) {
        if self.plot_view != view {
            self.plot_view = view;
            self.revision += 1;
        }
    }

    /// Where the plot pane is shown.
    pub fn pane(&self) -> PanePlace {
        self.pane
    }

    /// Sets where the plot pane is shown; saved but not undone. Setting the place the pane
    /// is already in changes nothing. A visible place is also remembered as
    /// [`Session::last_pane`], so show/hide reopens the pane there; hiding keeps it.
    pub fn set_pane(&mut self, pane: PanePlace) {
        if pane != PanePlace::Hidden && pane != self.last_pane {
            self.last_pane = pane;
            self.revision += 1;
        }
        if self.pane != pane {
            self.pane = pane;
            self.revision += 1;
        }
    }

    /// Where the plot pane was last shown; Beside in a new session.
    pub fn last_pane(&self) -> PanePlace {
        self.last_pane
    }

    /// Sets where the pane was last shown; saved but not undone. `Hidden` reads as
    /// Beside — the remembered place is never hidden. The file loader uses this.
    pub fn set_last_pane(&mut self, place: PanePlace) {
        let place = match place {
            PanePlace::Hidden => PanePlace::Beside,
            other => other,
        };
        if self.last_pane != place {
            self.last_pane = place;
            self.revision += 1;
        }
    }
}

/// `#n` on the author line: the expression at position `n`. Comments count as positions but
/// have no value, so `#n` on a comment is an unknown entry.
impl EntryLookup for Session {
    fn entry(&self, n: usize) -> Option<&Expr> {
        self.by_position(n)?.expr()
    }

    fn entry_range(&self) -> Option<(usize, usize)> {
        let has_value = |e: &Arc<Entry>| e.expr().is_some();
        let first = self.doc.entries.iter().position(has_value)? + 1;
        let last = self.doc.entries.iter().rposition(has_value)? + 1;
        Some((first, last))
    }
}
