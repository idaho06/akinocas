//! The menu bar's data (implementation-plan P6.4 loop a; ADR 0027 §4, §9, §12; interaction.md
//! §4): one table, [`MENUS`], holds every menu in §4's order with each item's command, so the
//! registry's menu paths ([`menu_path`]) and the bar itself ([`Registry::menus`]) read the same
//! source. Items whose command belongs to a later phase are greyed through the command's
//! `available` flag (ADR 0027 §4). The Session submenus list each setting's values; `menu.open`
//! and `menu.close` enter and leave Menu mode, back to where the bar was opened from (ADR 0027
//! §9).

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_session::{AngleUnit, Domain, SessionSettings};

use crate::form;
use crate::registry::Registry;
use crate::spec::CommandId;

/// One value a Session submenu offers (interaction.md §4; ADR 0027 §4): its label and the
/// setting picking it sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// The parser's input mode: Character / Word.
    InputMode(InputMode),
    /// Implicit multiplication's precedence: Normal / Tight.
    Multiplication(ImplicitMul),
    /// The session's domain: Real / Complex.
    Domain(Domain),
    /// The angle unit: Radians / Degrees.
    Angles(AngleUnit),
}

impl Setting {
    /// The same setting with its other value — each setting has exactly two values
    /// (implementation-plan P6.4; ADR 0027 §4; interaction.md §4): what the `session.*`
    /// commands cycle to.
    pub(crate) fn other(self) -> Setting {
        match self {
            Setting::InputMode(InputMode::Character) => Setting::InputMode(InputMode::Word),
            Setting::InputMode(InputMode::Word) => Setting::InputMode(InputMode::Character),
            Setting::Multiplication(ImplicitMul::Normal) => {
                Setting::Multiplication(ImplicitMul::Tight)
            }
            Setting::Multiplication(ImplicitMul::Tight) => {
                Setting::Multiplication(ImplicitMul::Normal)
            }
            Setting::Domain(Domain::Real) => Setting::Domain(Domain::Complex),
            Setting::Domain(Domain::Complex) => Setting::Domain(Domain::Real),
            Setting::Angles(AngleUnit::Radian) => Setting::Angles(AngleUnit::Degree),
            Setting::Angles(AngleUnit::Degree) => Setting::Angles(AngleUnit::Radian),
        }
    }

    /// The setting the command `id` acts on, at its current value in `settings`, when the
    /// command has a Session submenu in [`MENUS`] (`session.input_mode`, …): the variant comes
    /// from the submenu's first value, the value from `settings`. `None` for any other command.
    pub(crate) fn of_command(id: &str, settings: &SessionSettings) -> Option<Setting> {
        items()
            .find(|&(_, _, command, _)| command == id)
            .and_then(|(_, _, _, values)| values.first())
            .map(|(_, setting)| setting.current(settings))
    }

    /// The same setting at its current value in `settings` — the same variant carrying the
    /// settings field's value.
    pub(crate) fn current(self, settings: &SessionSettings) -> Setting {
        match self {
            Setting::InputMode(_) => Setting::InputMode(settings.input_mode),
            Setting::Multiplication(_) => Setting::Multiplication(settings.implicit_mul),
            Setting::Domain(_) => Setting::Domain(settings.domain),
            Setting::Angles(_) => Setting::Angles(settings.angle_unit),
        }
    }

    /// Applies this value to `settings`; the caller replaces the session's settings only when
    /// the value differs from [`Setting::current`].
    pub(crate) fn apply(self, settings: &mut SessionSettings) {
        match self {
            Setting::InputMode(value) => settings.input_mode = value,
            Setting::Multiplication(value) => settings.implicit_mul = value,
            Setting::Domain(value) => settings.domain = value,
            Setting::Angles(value) => settings.angle_unit = value,
        }
    }
}

/// One menu of the menu bar (interaction.md §4).
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    /// The menu's title, shown in the bar: `File`.
    pub title: String,
    /// The menu's mnemonic (P6.4 loop c1): its title's first letter, lowercased — `f` for
    /// `File`, so `Alt+f` opens the menu (ADR 0027 §9).
    pub mnemonic: char,
    /// The items, in §4's order.
    pub items: Vec<MenuItem>,
}

/// One item of a [`Menu`]: its command, with the label the menu shows (its `…` when it opens a
/// form or a submenu) and, for a Session setting's submenu, the values it lists.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    /// The label shown in the menu: `Save as…`.
    pub label: String,
    /// The item's mnemonic (P6.4 loop c1; Derive's capitals): the letter of its command's
    /// first default key's last chord when the label has it (`L` for `Solve…`), else the
    /// first letter of the label no earlier item of the menu took. Unique within the menu and
    /// contained in the label, case-insensitively.
    pub mnemonic: char,
    /// The item's command.
    pub command: CommandId,
    /// The values a Session submenu lists, in order; empty for every other item.
    pub values: Vec<(String, Setting)>,
}

/// One row of [`MENUS`]: `(label, command id, values)`.
type ItemRow = (
    &'static str,
    &'static str,
    &'static [(&'static str, Setting)],
);

/// One item of [`MENUS`] with its menu's title: `(title, label, command id, values)`.
type FlatItem = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, Setting)],
);

/// Every item of [`MENUS`] as a [`FlatItem`], in table order.
fn items() -> impl Iterator<Item = FlatItem> {
    MENUS.iter().flat_map(|(title, items)| {
        items
            .iter()
            .map(move |(label, command, values)| (*title, *label, *command, *values))
    })
}

/// The menu bar, in interaction.md §4's order (ADR 0027 §4; implementation-plan P6.4 loop a):
/// each menu with its items. Algebra gains Check and the Matrix item reads `Eigenvalues` (P:
/// §4 left Check out, and `Eigen` would name a form field the command does not have). An item
/// whose command belongs to a later phase is greyed through the command's `available` flag
/// (ADR 0027 §4).
#[rustfmt::skip]
const MENUS: &[(&str, &[ItemRow])] = &[
    // File (interaction.md §4): persistence, exports, preferences and Quit — Phase 8, with
    // P6.4's new App ids.
    ("File", &[
        ("New", "session.new", &[]),
        ("Open…", "session.open", &[]),
        ("Open recent", "session.open_recent", &[]),
        ("Save", "session.save", &[]),
        ("Save as…", "session.save_as", &[]),
        ("Export LaTeX…", "export.latex", &[]),
        ("Export plot as SVG/PNG…", "export.plot", &[]),
        ("Preferences…", "app.preferences", &[]),
        ("Reset preferences", "app.reset_preferences", &[]),
        ("Quit", "app.quit", &[]),
    ]),
    // Edit (interaction.md §4).
    ("Edit", &[
        ("Undo", "edit.undo", &[]),
        ("Redo", "edit.redo", &[]),
        ("Copy as LaTeX", "entry.copy_latex", &[]),
        ("Copy as text", "entry.copy_text", &[]),
        ("Copy as MathML", "entry.copy_mathml", &[]),
        ("Copy session as text", "session.copy_text", &[]),
        ("Copy plot as image", "plot.copy_image", &[]),
        ("Delete entry", "entry.delete", &[]),
        ("Insert entry into author line", "author.insert_entry", &[]),
        ("Author expression", "author.start", &[]),
    ]),
    // View (interaction.md §4): the plot pane is Phase 7, the theme Phase 9. ADR 0037: the
    // pane toggles on F6 and the location switches separately.
    ("View", &[
        ("Show/hide plot pane", "view.plot_pane", &[]),
        ("Plot pane location", "view.plot_pane_location", &[]),
        ("Zoom math in", "view.zoom_in", &[]),
        ("Zoom math out", "view.zoom_out", &[]),
        ("Theme", "view.theme", &[]),
    ]),
    // Algebra (interaction.md §4, plus Check).
    ("Algebra", &[
        ("Simplify", "algebra.simplify", &[]),
        ("Expand", "algebra.expand", &[]),
        ("Factor", "algebra.factor", &[]),
        ("Solve…", "algebra.solve", &[]),
        ("Substitute…", "algebra.substitute", &[]),
        ("Approximate…", "algebra.approximate", &[]),
        ("Check", "algebra.check", &[]),
    ]),
    // Calculus (interaction.md §4).
    ("Calculus", &[
        ("Differentiate…", "calculus.diff", &[]),
        ("Integrate…", "calculus.integrate", &[]),
        ("Limit…", "calculus.limit", &[]),
        ("Taylor…", "calculus.taylor", &[]),
        ("Sum…", "calculus.sum", &[]),
        ("Product…", "calculus.product", &[]),
    ]),
    // Matrix (interaction.md §4; the Eigen item reads `Eigenvalues`).
    ("Matrix", &[
        ("Determinant", "matrix.det", &[]),
        ("Inverse", "matrix.inverse", &[]),
        ("Transpose", "matrix.transpose", &[]),
        ("Eigenvalues", "matrix.eigen", &[]),
        ("Row reduce", "matrix.rref", &[]),
    ]),
    // Plot (interaction.md §4): Phase 7.
    ("Plot", &[
        ("Plot selection", "plot.add", &[]),
        ("Plot options…", "plot.options", &[]),
        ("Clear plot", "plot.clear", &[]),
    ]),
    // Session (interaction.md §4; ADR 0027 §4): the four settings' submenus list their values
    // (Character/Word, Normal/Tight, Real/Complex, Radians/Degrees); Declare variable stays
    // greyed until P8.2 (ADR 0027 §17).
    ("Session", &[
        ("Input mode", "session.input_mode", &[
            ("Character", Setting::InputMode(InputMode::Character)),
            ("Word", Setting::InputMode(InputMode::Word)),
        ]),
        ("Implicit multiplication", "session.multiplication", &[
            ("Normal", Setting::Multiplication(ImplicitMul::Normal)),
            ("Tight", Setting::Multiplication(ImplicitMul::Tight)),
        ]),
        ("Domain", "session.domain", &[
            ("Real", Setting::Domain(Domain::Real)),
            ("Complex", Setting::Domain(Domain::Complex)),
        ]),
        ("Angles", "session.angles", &[
            ("Radians", Setting::Angles(AngleUnit::Radian)),
            ("Degrees", Setting::Angles(AngleUnit::Degree)),
        ]),
        ("Declare variable…", "session.declare", &[]),
    ]),
    // Help (interaction.md §4): the help pages are Phase 9.
    ("Help", &[
        ("Key reference", "help.keys", &[]),
        ("Input syntax", "help.syntax", &[]),
        ("About", "help.about", &[]),
    ]),
];

impl Registry {
    /// The menu bar's data: every menu in interaction.md §4's order, each item with its
    /// command and, for the Session submenus, the values it offers (ADR 0027 §4;
    /// implementation-plan P6.4 loop a), and each menu and item with its mnemonic (P6.4 loop
    /// c1). The caller greys the items whose command is not available yet
    /// ([`Registry::is_available`]).
    pub fn menus(&self) -> Vec<Menu> {
        MENUS
            .iter()
            .map(|(title, items)| {
                // The mnemonic letters the items processed so far took in this menu.
                let mut used = Vec::new();
                Menu {
                    title: (*title).to_string(),
                    mnemonic: title.chars().next().map_or('_', |c| c.to_ascii_lowercase()),
                    items: items
                        .iter()
                        .map(|(label, command, values)| MenuItem {
                            label: (*label).to_string(),
                            mnemonic: self.item_mnemonic(label, command, &mut used),
                            command: CommandId::new(*command),
                            values: values
                                .iter()
                                .map(|(label, setting)| ((*label).to_string(), *setting))
                                .collect(),
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// The mnemonic of the item `(label, command)` in a menu whose items so far took the
    /// letters `used` (P6.4 loop c1): the letter of the item's command's first default key's
    /// last chord (`"C D"` → `d`) when the lowercased label contains it and it is still free
    /// (`S` for `Simplify`, `L` for `Solve…` — Derive's capitals), else the first letter of
    /// the lowercased label that is still free. The mnemonic is pushed onto `used`, so it is
    /// unique within the menu.
    fn item_mnemonic(&self, label: &str, command: &str, used: &mut Vec<char>) -> char {
        let lower = label.to_lowercase();
        let key = self
            .get(command)
            .and_then(|spec| spec.default_keys.first())
            .and_then(|keys| keys.split(' ').next_back())
            .and_then(single_letter);
        let mnemonic = match key {
            Some(c) if lower.contains(c) && !used.contains(&c) => c,
            _ => lower
                .chars()
                .find(|c| c.is_ascii_alphabetic() && !used.contains(c))
                .or(key)
                .unwrap_or('_'),
        };
        used.push(mnemonic);
        mnemonic
    }
}

/// The single ASCII letter of a chord, lowercased, when the chord is one plain letter (`"S"` →
/// `s`; `"Ctrl+S"`, `"F10"`, `"Esc"`, `"?"` are not — they carry a modifier or no letter).
fn single_letter(chord: &str) -> Option<char> {
    form::single_char(chord)
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_lowercase())
}

/// The menu path of the command `id` — `<menu title>/<item label>`, e.g. `Algebra/Simplify` —
/// when it has an item in [`MENUS`] (interaction.md §4; ADR 0027 §4), `None` otherwise (the
/// navigation, selection, form and author commands, `menu.open`, `palette.open`, the
/// palette's key commands).
pub(crate) fn menu_path(id: &str) -> Option<String> {
    items()
        .find(|&(_, _, command, _)| command == id)
        .map(|(title, label, _, _)| format!("{title}/{label}"))
}
