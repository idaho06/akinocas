//! A command described as data: owned and serializable, so scripts can register
//! commands later.

use acas_engine::Capability;
use acas_expr::Expr;
use acas_i18n::Lang;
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

/// The catalog message id of `key` under `prefix`: `prefix` followed by `key` with `.`
/// written `-` — `message_id("cmd-", "calculus.diff")` is `cmd-calculus-diff`.
pub(crate) fn message_id(prefix: &str, key: &str) -> String {
    format!("{prefix}{}", key.replace('.', "-"))
}

/// The message-id slug of an English label: lowercased, every run of non-alphanumeric
/// characters written as one `-`, none at the ends — `Time limit (s)` is `time-limit-s`,
/// `Numbers and finance` is `numbers-and-finance`. The catalog's `label-`, `choice-` and
/// `menu-` messages named after a label use it.
pub(crate) fn slug(label: &str) -> String {
    label
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// What a command makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CommandKind {
    /// A copy of the whole entry with only the selected part replaced (Simplify, Expand, …).
    Rewrite,
    /// A new entry from the selected part alone (Solve, the calculus and matrix commands).
    Build,
    /// No entry: navigation, editing, files, menus.
    App,
}

/// An interaction mode. The app state owns the current one;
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
    /// The command palette.
    Palette,
    /// The help pane: `F1`, `?` or Help ▸ Input
    /// syntax open it, `Esc` or `F1` closes it, back to the mode it was opened from.
    Help,
    /// The demo playback: Help ▸ Demos starts a demo, and its controls own the keys until the
    /// demo finishes or is stopped.
    Demo,
}

impl Mode {
    /// Every mode, in the order the key pages list them: Home, Select, Author, Plot, Form,
    /// Menu, Palette, Help, Demo.
    pub const ALL: [Mode; 9] = [
        Mode::Home,
        Mode::Select,
        Mode::Author,
        Mode::Plot,
        Mode::Form,
        Mode::Menu,
        Mode::Palette,
        Mode::Help,
        Mode::Demo,
    ];

    /// The mode's upper-case name: `HOME`, `AUTHOR`, `SELECT`, `PLOT`, `FORM`, `MENU`,
    /// `PALETTE`, `HELP`, `DEMO` — the status line's mode ([`crate::StatusLine`]), the mode
    /// gating's refusal message in [`crate::update()`] and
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
            Mode::Demo => "DEMO",
        }
    }

    /// The mode's name in `lang`: the catalog's `mode-<name>` message, named after the
    /// lower-cased English name (`mode-home`), else the English upper-case name — the status
    /// line's mode and the key help pages' titles and headings.
    pub fn name_in(self, lang: Lang) -> String {
        acas_i18n::text_or(
            lang,
            &format!("mode-{}", self.name().to_lowercase()),
            self.name(),
        )
    }

    /// Whether the mode is an overlay on the algebra window — a form, the menu bar, the
    /// palette or the demo controls — whose text field or list takes the keys and clicks the
    /// base modes keep.
    pub fn is_overlay(self) -> bool {
        matches!(self, Mode::Form | Mode::Menu | Mode::Palette | Mode::Demo)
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
    /// A highlighted entry that holds a comment.
    NeedsComment,
    /// A highlighted expression that is a relation (`=`, `<`, …).
    NeedsRelation,
}

/// One value of a choice field: its label, the letter that picks it in the form and the engine
/// capability it needs, if any: an unsupported option is not offered. Both stay English — a
/// form in another language shows the option and picks it by the shown label and letter
/// ([`shown_option`](crate::form::shown_option)).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceOption {
    /// The label, also the value recorded in provenance: `Rational`.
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
    /// selected part — built when the form opens.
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

/// A command: every view of the registry (keys, menus, palette, which-key, help)
/// reads this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommandSpec {
    /// The stable id.
    pub id: CommandId,
    /// The English display name, also the status line's provenance name and the name
    /// `update()`'s messages use: `Simplify`.
    pub name: String,
    /// The English one line for the palette and help.
    pub description: String,
    /// The display name in the registry's language; `None` means the English `name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The one line in the registry's language; `None` means the English `description`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Rewrite, Build or App.
    pub kind: CommandKind,
    /// The modes the command's keys work in.
    pub modes: Vec<Mode>,
    /// The default key sequences, each chords separated by spaces: `"C D"`, `"Ctrl+S"`.
    pub default_keys: Vec<String>,
    /// The menu path, `Algebra/Simplify`, if the command has a menu item.
    pub menu: Option<String>,
    /// Whether the command can run now: an unavailable command is greyed in the menus and
    /// says "not available yet" when run. Defaults to
    /// `true`, so data written before the flag existed reads as it was.
    #[serde(default = "default_available")]
    pub available: bool,
    /// The form's fields, in order.
    pub args: Vec<ArgSpec>,
    /// What the command applies to.
    pub applies_to: Applicability,
}

impl CommandSpec {
    /// The display name in the registry's language: the translation `title`, else the
    /// English `name`.
    pub fn title(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.name)
    }

    /// The one line in the registry's language: the translation `summary`, else the
    /// English `description`.
    pub fn summary(&self) -> &str {
        self.summary.as_deref().unwrap_or(&self.description)
    }

    /// Whether the command can run in `mode`: its registered modes include `mode`; or `mode`
    /// is Select or Demo and they include Home — a Home command run from Select leaves Select
    /// first, as any command does; the demo controls leave the Home commands available.
    pub fn runs_in(&self, mode: Mode) -> bool {
        self.modes.contains(&mode)
            || (matches!(mode, Mode::Select | Mode::Demo) && self.modes.contains(&Mode::Home))
    }
}

/// The serde default of [`CommandSpec::available`]: available.
fn default_available() -> bool {
    true
}
