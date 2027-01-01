//! The menu bar's data: one table, `MENUS`, holds every menu in bar order with each item's
//! command, so the registry's menu paths (`menu_path`) and the bar itself
//! ([`Registry::menus`]) read the same source. Items whose command is not available yet are
//! greyed through the command's `available` flag. The Session submenus list each setting's
//! values, Edit ▸ Copy as lists the clipboard formats' commands, Help ▸ Demos lists the
//! catalog's demos and each area of the Library menu lists its topics; a submenu parent with no
//! command of its own (Copy as, Demos, the areas) carries an empty command id. The label of
//! Copy entry names the preferred format. `menu.open` and `menu.close` enter and leave Menu mode, back to where the bar
//! was opened from.
//!
//! The table's labels are English; [`Registry::menus`] returns them in the registry's
//! language, the English label when the catalog has no message. `menu_path` keeps the
//! English path.

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_i18n::slug;
use acas_session::{AngleUnit, Domain, SessionSettings};

use crate::action::Action;
use crate::form;
use crate::prefs::CopyFormat;
use crate::registry::Registry;
use crate::spec::{CommandId, message_id};

/// One value a Session submenu offers: its label and the setting picking it sets.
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
    /// The same setting with its other value — each setting has exactly two values:
    /// what the `session.*` commands cycle to.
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
    /// from the submenu's first value, the value from `settings`. `None` for any other command,
    /// including the Demos submenu's.
    pub(crate) fn of_command(id: &str, settings: &SessionSettings) -> Option<Setting> {
        items()
            .find(|&(_, _, command, _)| command == id)
            .and_then(|(_, _, _, values)| values.first())
            .and_then(|(_, value)| match value {
                MenuValue::Setting(setting) => Some(setting.current(settings)),
                MenuValue::Command(_) | MenuValue::Demo(_) | MenuValue::Library(_) => None,
            })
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

/// One value a submenu offers: a Session setting, a command to run, a demo to start or a
/// library topic to load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuValue {
    /// A Session setting value; picking it applies the setting.
    Setting(Setting),
    /// A command's id; picking it runs the command.
    Command(&'static str),
    /// A demo's id; picking it starts that demo.
    Demo(&'static str),
    /// A library topic's id; picking it loads that topic.
    Library(&'static str),
}

impl MenuValue {
    /// The action picking this value dispatches.
    pub fn action(&self) -> Action {
        match self {
            MenuValue::Setting(setting) => Action::SetSetting(*setting),
            MenuValue::Command(id) => Action::Run(CommandId::new(*id)),
            MenuValue::Demo(id) => Action::DemoStart((*id).to_string()),
            MenuValue::Library(id) => Action::LibraryLoad((*id).to_string()),
        }
    }
}

/// One menu of the menu bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    /// The menu's title, shown in the bar: `File`.
    pub title: String,
    /// The menu's mnemonic: the first ASCII letter of its lowercased title that no earlier
    /// menu title took — `f` for `File`, so `Alt+f` opens the menu, `l` for `Álgebra` once
    /// `Archivo` took `a`.
    pub mnemonic: char,
    /// The items, in bar order.
    pub items: Vec<MenuItem>,
}

/// One item of a [`Menu`]: its command, with the label the menu shows (its `…` when it opens a
/// form or a submenu) and, for a submenu, the values it lists. A pure submenu parent — Edit ▸
/// Copy as, Help ▸ Demos, a Library area — has no command of its own and carries an empty
/// command id.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    /// The label shown in the menu: `Save as…`.
    pub label: String,
    /// The item's mnemonic (a capital): the letter of its command's
    /// first default key's last chord when the label has it (`L` for `Solve…`), else the
    /// first letter of the label no earlier item of the menu took. Unique within the menu and
    /// contained in the label, case-insensitively.
    pub mnemonic: char,
    /// The item's command; empty for a pure submenu parent.
    pub command: CommandId,
    /// The values a submenu lists, in order; empty for every other item.
    pub values: Vec<(String, MenuValue)>,
}

/// One row of [`MENUS`]: `(label, command id, values)`.
type ItemRow = (
    &'static str,
    &'static str,
    &'static [(&'static str, MenuValue)],
);

/// One item of [`MENUS`] with its menu's title: `(title, label, command id, values)`.
type FlatItem = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, MenuValue)],
);

/// Every item of [`MENUS`] as a [`FlatItem`], in table order.
fn items() -> impl Iterator<Item = FlatItem> {
    MENUS.iter().flat_map(|(title, items)| {
        items
            .iter()
            .map(move |(label, command, values)| (*title, *label, *command, *values))
    })
}

/// The menu bar, in bar order: each menu with its items. Algebra gains Check, and the Matrix
/// item reads `Eigenvalues` (`Eigen` would name a form field the command does not have). An
/// item whose command is not available yet is greyed through the command's `available`
/// flag.
#[rustfmt::skip]
const MENUS: &[(&str, &[ItemRow])] = &[
    // File: persistence, exports, preferences and Quit.
    ("File", &[
        ("New", "session.new", &[]),
        ("Open…", "session.open", &[]),
        ("Open recent", "session.open_recent", &[]),
        ("Save", "session.save", &[]),
        ("Save as…", "session.save_as", &[]),
        ("Export LaTeX…", "export.latex", &[]),
        ("Export plot as SVG/PNG…", "export.plot", &[]),
        ("Export view as PNG…", "export.view", &[]),
        ("Preferences…", "app.preferences", &[]),
        ("Reset preferences", "app.reset_preferences", &[]),
        ("Quit", "app.quit", &[]),
    ]),
    // Edit.
    ("Edit", &[
        ("Undo", "edit.undo", &[]),
        ("Redo", "edit.redo", &[]),
        ("Copy entry", "entry.copy", &[]),
        ("Copy as", "", &[
            ("LaTeX", MenuValue::Command("entry.copy_latex")),
            ("Text", MenuValue::Command("entry.copy_text")),
            ("MathML", MenuValue::Command("entry.copy_mathml")),
            ("LibreOffice formula", MenuValue::Command("entry.copy_starmath")),
        ]),
        ("Copy session as text", "session.copy_text", &[]),
        ("Copy plot as image", "plot.copy_image", &[]),
        ("Edit comment", "entry.edit", &[]),
        ("Delete entry", "entry.delete", &[]),
        ("Move entry up", "entry.move_up", &[]),
        ("Move entry down", "entry.move_down", &[]),
        ("Insert entry into author line", "author.insert_entry", &[]),
        ("Author expression", "author.start", &[]),
    ]),
    // View: the pane toggles on F6 and the location switches separately.
    ("View", &[
        ("Show/hide plot pane", "view.plot_pane", &[]),
        ("Plot pane location", "view.plot_pane_location", &[]),
        ("Zoom math in", "view.zoom_in", &[]),
        ("Zoom math out", "view.zoom_out", &[]),
        ("Theme", "view.theme", &[]),
    ]),
    // Algebra.
    ("Algebra", &[
        ("Simplify", "algebra.simplify", &[]),
        ("Expand", "algebra.expand", &[]),
        ("Factor", "algebra.factor", &[]),
        ("Solve…", "algebra.solve", &[]),
        ("General solve…", "algebra.solve_general", &[]),
        ("Substitute…", "algebra.substitute", &[]),
        ("Approximate…", "algebra.approximate", &[]),
        ("Check", "algebra.check", &[]),
    ]),
    // Calculus.
    ("Calculus", &[
        ("Differentiate…", "calculus.diff", &[]),
        ("Integrate…", "calculus.integrate", &[]),
        ("Limit…", "calculus.limit", &[]),
        ("Taylor…", "calculus.taylor", &[]),
        ("Sum…", "calculus.sum", &[]),
        ("Product…", "calculus.product", &[]),
    ]),
    // Matrix.
    ("Matrix", &[
        ("Determinant", "matrix.det", &[]),
        ("Inverse", "matrix.inverse", &[]),
        ("Transpose", "matrix.transpose", &[]),
        ("Eigenvalues", "matrix.eigen", &[]),
        ("Eigenvectors", "matrix.eigenvectors", &[]),
        ("Row reduce", "matrix.rref", &[]),
        ("Rank", "matrix.rank", &[]),
        ("Null space", "matrix.nullspace", &[]),
        ("Adjugate", "matrix.adjugate", &[]),
    ]),
    // Declare: the four declare forms, on the D prefix
    // (V variable, F function, R row vector, M matrix).
    ("Declare", &[
        ("Variable…", "declare.variable", &[]),
        ("Function…", "declare.function", &[]),
        ("Vector…", "declare.vector", &[]),
        ("Matrix…", "declare.matrix", &[]),
    ]),
    // Plot.
    ("Plot", &[
        ("Plot selection", "plot.add", &[]),
        ("Plot options…", "plot.options", &[]),
        ("Clear plot", "plot.clear", &[]),
    ]),
    // Session: the four settings' submenus list their values
    // (Character/Word, Normal/Tight, Real/Complex, Radians/Degrees); Precision… and Radix…
    // open forms instead.
    ("Session", &[
        ("Input mode", "session.input_mode", &[
            ("Character", MenuValue::Setting(Setting::InputMode(InputMode::Character))),
            ("Word", MenuValue::Setting(Setting::InputMode(InputMode::Word))),
        ]),
        ("Implicit multiplication", "session.multiplication", &[
            ("Normal", MenuValue::Setting(Setting::Multiplication(ImplicitMul::Normal))),
            ("Tight", MenuValue::Setting(Setting::Multiplication(ImplicitMul::Tight))),
        ]),
        ("Domain", "session.domain", &[
            ("Real", MenuValue::Setting(Setting::Domain(Domain::Real))),
            ("Complex", MenuValue::Setting(Setting::Domain(Domain::Complex))),
        ]),
        ("Angles", "session.angles", &[
            ("Radians", MenuValue::Setting(Setting::Angles(AngleUnit::Radian))),
            ("Degrees", MenuValue::Setting(Setting::Angles(AngleUnit::Degree))),
        ]),
        ("Precision…", "session.precision", &[]),
        ("Radix…", "session.radix", &[]),
    ]),
    // Library: one submenu of topics per area; a test keeps these rows equal to the embedded
    // catalog's areas, titles and ids.
    ("Library", &[
        ("Geometry", "", &[
            ("Points and lines", MenuValue::Library("lines")),
            ("Triangles", MenuValue::Library("triangles")),
            ("Circles and conics", MenuValue::Library("conics")),
            ("Areas and volumes", MenuValue::Library("solids")),
            ("Polar and parametric curves", MenuValue::Library("curves")),
        ]),
        ("Calculus", "", &[
            ("Tangents and curvature", MenuValue::Library("tangents")),
            ("Applications of the integral", MenuValue::Library("integrals")),
            ("Numerical methods", MenuValue::Library("numerical")),
            ("Series and transforms", MenuValue::Library("transforms")),
        ]),
        ("Differential equations", "", &[
            ("First-order equations", MenuValue::Library("ode_first")),
            ("Second-order equations", MenuValue::Library("ode_second")),
            ("Numerical solutions", MenuValue::Library("ode_numeric")),
        ]),
        ("Vectors", "", &[
            ("Vectors and rotations", MenuValue::Library("vectors")),
            ("Vector calculus", MenuValue::Library("vector_calculus")),
        ]),
        ("Statistics", "", &[
            ("Descriptive statistics", MenuValue::Library("descriptive")),
            ("Regression", MenuValue::Library("regression")),
            ("Discrete distributions", MenuValue::Library("discrete")),
            ("Continuous distributions", MenuValue::Library("continuous")),
        ]),
        ("Physics", "", &[
            ("Physical constants", MenuValue::Library("constants")),
            ("Mechanics", MenuValue::Library("mechanics")),
            ("Oscillations and waves", MenuValue::Library("waves")),
            ("Optics", MenuValue::Library("optics")),
            ("Electricity and circuits", MenuValue::Library("electricity")),
            ("Heat and gases", MenuValue::Library("thermal")),
            ("Relativity and quantum physics", MenuValue::Library("modern")),
            ("Units", MenuValue::Library("units")),
        ]),
        ("Numbers and finance", "", &[
            ("Finance", MenuValue::Library("finance")),
            ("Number sequences", MenuValue::Library("sequences")),
            ("Orthogonal polynomials", MenuValue::Library("polynomials")),
            ("Special functions", MenuValue::Library("special")),
            ("Complex numbers", MenuValue::Library("complex")),
        ]),
    ]),
    // Help: the demos submenu and the help pages. The Demos parent has no command of its
    // own — it only opens the submenu; a test keeps these rows equal to the embedded
    // catalog's ids and titles.
    ("Help", &[
        ("Demos", "", &[
            ("Algebra", MenuValue::Demo("algebra")),
            ("Arithmetic", MenuValue::Demo("arithmetic")),
            ("Calculus", MenuValue::Demo("calculus")),
            ("Comments", MenuValue::Demo("comments")),
            ("Functions", MenuValue::Demo("functions")),
            ("Matrix", MenuValue::Demo("matrix")),
            ("Trigonometry", MenuValue::Demo("trigonometry")),
        ]),
        ("Key reference", "help.keys", &[]),
        ("Input syntax", "help.syntax", &[]),
        ("Functions", "help.functions", &[]),
        ("Library", "help.library", &[]),
        ("About", "help.about", &[]),
    ]),
];

impl Registry {
    /// The menu bar's data: every menu in bar order, each item with its command and, for the
    /// submenus, the values they offer, and each menu and item with its mnemonic — all in the
    /// registry's language ([`Registry::lang`]), the English labels when the catalog has no
    /// message. The caller greys the items whose command is not available yet
    /// ([`Registry::is_available`]).
    pub fn menus(&self) -> Vec<Menu> {
        self.menus_with(CopyFormat::default())
    }

    /// [`Registry::menus`] with Copy entry's label naming `format`.
    pub fn menus_with(&self, format: CopyFormat) -> Vec<Menu> {
        // The mnemonic letters the menu titles processed took, in bar order.
        let mut taken = Vec::new();
        MENUS
            .iter()
            .map(|(title, items)| {
                let title = self.catalog_text(&format!("menu-title-{}", slug(title)), title);
                let mnemonic = title_mnemonic(&title, &mut taken);
                // The mnemonic letters the items processed took in this menu.
                let mut used = Vec::new();
                let items = items
                    .iter()
                    .map(|(label, command, values)| {
                        let label = if *command == "entry.copy" {
                            self.copy_entry_text(format)
                        } else {
                            self.item_text(label, command)
                        };
                        MenuItem {
                            mnemonic: self.item_mnemonic(&label, command, &mut used),
                            label,
                            command: CommandId::new(*command),
                            values: values
                                .iter()
                                .map(|(label, value)| (self.value_text(label, value), *value))
                                .collect(),
                        }
                    })
                    .collect();
                Menu {
                    title,
                    mnemonic,
                    items,
                }
            })
            .collect()
    }

    /// The mnemonic of the item `(label, command)` in a menu whose items took the
    /// letters `used`: the letter of the item's command's first default key's
    /// last chord (`"C D"` → `d`) when the lowercased label contains it and it is still free
    /// (`S` for `Simplify`, `L` for `Solve…` — capitals), else the first letter of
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

    /// The catalog's text for the message `id` in the registry's language, else the English
    /// `english`.
    fn catalog_text(&self, id: &str, english: &str) -> String {
        acas_i18n::text_or(self.lang(), id, english)
    }

    /// The label of the menu item `(label, command)`: the message `menu-<command id>` with `.`
    /// written `-`, or `menu-area-<slug>` for a submenu parent without a command; the English
    /// `label` when the catalog has no message.
    fn item_text(&self, label: &str, command: &str) -> String {
        let id = if command.is_empty() {
            format!("menu-area-{}", slug(label))
        } else {
            message_id("menu-", command)
        };
        self.catalog_text(&id, label)
    }

    /// The label of Copy entry naming `format`: a whole message per format, since a language
    /// may not build it from the format's name.
    fn copy_entry_text(&self, format: CopyFormat) -> String {
        let (id, english) = match format {
            CopyFormat::Latex => ("menu-copy-entry-latex", "Copy entry as LaTeX"),
            CopyFormat::MathMl => ("menu-copy-entry-mathml", "Copy entry as MathML"),
            CopyFormat::Text => ("menu-copy-entry-text", "Copy entry as text"),
            CopyFormat::LibreOffice => (
                "menu-copy-entry-libreoffice",
                "Copy entry as LibreOffice formula",
            ),
        };
        self.catalog_text(id, english)
    }

    /// The label of a submenu value: `menu-<command id>` with `.` written `-` for a command,
    /// `menu-library-<topic>` for a library topic,
    /// `menu-demo-<demo>` for a demo, `menu-value-<slug>` for a setting; the English `label`
    /// when the catalog has no message.
    fn value_text(&self, label: &str, value: &MenuValue) -> String {
        let id = match value {
            MenuValue::Command(command) => message_id("menu-", command),
            MenuValue::Library(topic) => format!("menu-library-{topic}"),
            MenuValue::Demo(demo) => format!("menu-demo-{demo}"),
            MenuValue::Setting(_) => format!("menu-value-{}", slug(label)),
        };
        self.catalog_text(&id, label)
    }
}

/// The mnemonic of a menu title: the first ASCII letter of its lowercased text that no
/// earlier menu title took (`taken`), so the bar's letters stay unique and typable whatever
/// the language — `Álgebra` takes `l`, `Ayuda` `y` once `Archivo` took `a`. The title's
/// first ASCII letter when all its letters are taken, `_` for a title without one. The
/// mnemonic is pushed onto `taken`.
fn title_mnemonic(title: &str, taken: &mut Vec<char>) -> char {
    let lower = title.to_lowercase();
    let mnemonic = lower
        .chars()
        .find(|c| c.is_ascii_alphabetic() && !taken.contains(c))
        .or_else(|| lower.chars().find(|c| c.is_ascii_alphabetic()))
        .unwrap_or('_');
    taken.push(mnemonic);
    mnemonic
}

/// The single ASCII letter of a chord, lowercased, when the chord is one plain letter (`"S"` →
/// `s`; `"Ctrl+S"`, `"F10"`, `"Esc"`, `"?"` are not — they carry a modifier or no letter).
fn single_letter(chord: &str) -> Option<char> {
    form::single_char(chord)
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_lowercase())
}

/// The menu path of the command `id` — `<menu title>/<item label>`, e.g. `Algebra/Simplify`,
/// or `<menu title>/<item label>/<value label>` for a submenu's command, e.g.
/// `Edit/Copy as/LaTeX` — when it is in [`MENUS`], `None` otherwise (the navigation, selection, form and
/// author commands, `menu.open`, `palette.open`, the palette's key commands).
pub(crate) fn menu_path(id: &str) -> Option<String> {
    items().find_map(|(title, label, command, values)| {
        if command == id {
            return Some(format!("{title}/{label}"));
        }
        values
            .iter()
            .find(|(_, value)| matches!(value, MenuValue::Command(command) if *command == id))
            .map(|(value, _)| format!("{title}/{label}/{value}"))
    })
}
