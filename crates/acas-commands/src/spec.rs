//! A command described as data (ADR 0006): owned and serializable, so scripts can register
//! commands later (ADR 0026 §6).

use acas_engine::Capability;
use acas_expr::Expr;
use serde::{Deserialize, Serialize};

/// A command's stable id, such as `calculus.diff`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CommandId(pub String);

impl CommandId {
    /// The id from its text.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CommandId {
    /// The id as text: `calculus.diff`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a command makes (ADR 0021 §1, ADR 0026 §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CommandKind {
    /// A copy of the whole entry with only the selected part replaced (Simplify, Expand, …).
    Rewrite,
    /// A new entry from the selected part alone (Solve, the calculus and matrix commands).
    Build,
    /// No entry: navigation, editing, files, menus.
    App,
}

/// An interaction mode (interaction.md §2). The app state owns the current one (ADR 0026 §5);
/// a command lists the modes its keys work in.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Mode {
    /// The base mode: one-shot commands on the highlighted entry.
    #[default]
    Home,
    /// Typing on the author line.
    Author,
    /// Moving a selection inside an entry.
    Select,
    /// The plot pane.
    Plot,
    /// A command's form.
    Form,
    /// The menu bar.
    Menu,
    /// The command palette (implementation-plan P6.5 loop b; ADR 0027 §9, §12, §16).
    Palette,
    /// The help pane (implementation-plan P9.1; ADR 0031 §4–§5): `F1`, `?` or Help ▸ Input
    /// syntax open it, `Esc` or `F1` closes it, back to the mode it was opened from.
    Help,
}

impl Mode {
    /// Every mode, in the order the key pages list them: Home, Select, Author, Plot, Form,
    /// Menu, Palette, Help.
    pub const ALL: [Mode; 8] = [
        Mode::Home,
        Mode::Select,
        Mode::Author,
        Mode::Plot,
        Mode::Form,
        Mode::Menu,
        Mode::Palette,
        Mode::Help,
    ];

    /// The mode's upper-case name: `HOME`, `AUTHOR`, `SELECT`, `PLOT`, `FORM`, `MENU`,
    /// `PALETTE`, `HELP` — the status line's mode ([`crate::StatusLine`]), the mode gating's
    /// refusal message in [`crate::update`] (`<Name>: not in <MODE> mode`, ADR 0030 §1) and
    /// the help pages' titles and headings.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Home => "HOME",
            Mode::Author => "AUTHOR",
            Mode::Select => "SELECT",
            Mode::Plot => "PLOT",
            Mode::Form => "FORM",
            Mode::Menu => "MENU",
            Mode::Palette => "PALETTE",
            Mode::Help => "HELP",
        }
    }

    /// Whether the mode is an overlay on the algebra window — a form, the menu bar or the
    /// palette — whose text field or list takes the keys and clicks the base modes keep.
    pub fn is_overlay(self) -> bool {
        matches!(self, Mode::Form | Mode::Menu | Mode::Palette)
    }
}

/// What a command applies to; the app refuses it with a status message otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Applicability {
    /// Always.
    Always,
    /// A highlighted entry of any kind, a comment included.
    NeedsEntry,
    /// A highlighted entry that holds an expression (not a comment).
    NeedsExpression,
    /// A highlighted expression that is a relation (`=`, `<`, …).
    NeedsRelation,
}

/// One value of a choice field: its label, the letter that picks it in the form (Derive's
/// capital, derive-reference §1) and the engine capability it needs, if any (ADR 0019: an
/// unsupported option is not offered).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceOption {
    /// The label, also the value recorded in provenance (ADR 0026 §9): `Rational`.
    pub label: String,
    /// The letter that picks it: `r`.
    pub letter: char,
    /// The capability the engine must list for this option to be offered.
    pub needs: Option<Capability>,
}

/// The kind of an argument field, with its default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ArgKind {
    /// One of several options; `default` is one of their labels.
    Choice {
        /// The options, in the form's order.
        options: Vec<ChoiceOption>,
        /// The default option's label.
        default: String,
    },
    /// An integer in `min..=max`.
    Int {
        /// The default value.
        default: i64,
        /// The smallest value.
        min: i64,
        /// The largest value.
        max: i64,
    },
    /// One variable; the default is [`crate::preferred_variable`] of the target.
    Var,
    /// A list of variables; the default (empty) means all (Expand, Factor) or the only one
    /// (Solve).
    Vars,
    /// An expression; `None` means blank (an indefinite integral's bounds).
    Expr {
        /// The default value, or blank.
        default: Option<Expr>,
    },
    /// The values to substitute: one field per free variable of the target, or one for a
    /// selected part — built when the form opens (ADR 0027 §10).
    Bindings,
}

/// One argument of a command: a field of its form.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArgSpec {
    /// The name used in provenance: `amount`.
    pub name: String,
    /// The form's label: `Amount`.
    pub label: String,
    /// The kind of field and its default.
    pub kind: ArgKind,
}

/// A command (ADR 0006): every view of the registry (keys, menus, palette, which-key, help)
/// reads this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommandSpec {
    /// The stable id.
    pub id: CommandId,
    /// The display name, also the status line's provenance name: `Simplify`.
    pub name: String,
    /// One line for the palette and help.
    pub description: String,
    /// Rewrite, Build or App.
    pub kind: CommandKind,
    /// The modes the command's keys work in.
    pub modes: Vec<Mode>,
    /// The default key sequences, each chords separated by spaces: `"C D"`, `"Ctrl+S"`.
    pub default_keys: Vec<String>,
    /// The menu path, `Algebra/Simplify`, if the command has a menu item (interaction.md §4).
    pub menu: Option<String>,
    /// Whether the command can run now: a command of a later phase is greyed in the menus and
    /// says "not available yet" when run (implementation-plan P6.4; ADR 0027 §4). Defaults to
    /// `true`, so data written before the flag existed reads as it was.
    #[serde(default = "default_available")]
    pub available: bool,
    /// The form's fields, in order.
    pub args: Vec<ArgSpec>,
    /// What the command applies to.
    pub applies_to: Applicability,
}

impl CommandSpec {
    /// Whether the command can run in `mode` (ADR 0030 §1): its registered modes include
    /// `mode`, or `mode` is Select and they include Home — a Home command run from Select
    /// leaves Select first, as any command does (interaction.md §2).
    pub fn runs_in(&self, mode: Mode) -> bool {
        self.modes.contains(&mode) || (mode == Mode::Select && self.modes.contains(&Mode::Home))
    }
}

/// The serde default of [`CommandSpec::available`]: available.
fn default_available() -> bool {
    true
}
