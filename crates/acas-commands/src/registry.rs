//! The built-in commands.

use acas_engine::{Branch, Capabilities, Capability, FactorAmount, LogMode, TrigMode};
use acas_expr::Expr;
use acas_expr::build::{int, sym};
use acas_i18n::Lang;

use crate::menu::menu_path;
use crate::spec::{
    Applicability::{
        self, Always, NeedsComment, NeedsEntry, NeedsExpression, NeedsFormula, NeedsRelation,
    },
    ArgKind, ArgSpec, ChoiceOption, CommandId,
    CommandKind::{self, App, Build, Rewrite},
    CommandSpec,
    Mode::{self, Author, Demo, Form, Help, Home, Menu, Palette, Plot, Select},
    message_id,
};

/// Every command the app knows, in a fixed order.
#[derive(Clone, Debug, PartialEq)]
pub struct Registry {
    commands: Vec<CommandSpec>,
    /// The language the commands' titles and summaries and the menus are in.
    lang: Lang,
}

impl Registry {
    /// The built-in commands, in English.
    pub fn builtin() -> Self {
        Self {
            commands: specs(),
            lang: Lang::En,
        }
    }

    /// The language the registry's titles, summaries and menus are in.
    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// This registry with its language set to `lang` (see [`Self::set_lang`]).
    pub fn localized(mut self, lang: Lang) -> Self {
        self.set_lang(lang);
        self
    }

    /// Sets the registry's language, reading every command's title and summary from the
    /// catalog of `lang` — the message `cmd-<id>` with `.` written `-`, its `description`
    /// attribute. A message the catalog does not have leaves `None`, so the English text
    /// shows.
    pub fn set_lang(&mut self, lang: Lang) {
        for spec in &mut self.commands {
            let id = message_id("cmd-", spec.id.as_str());
            spec.title = acas_i18n::text(lang, &id);
            spec.summary = acas_i18n::attribute(lang, &id, "description");
        }
        self.lang = lang;
    }

    /// The command with this id.
    pub fn get(&self, id: &str) -> Option<&CommandSpec> {
        self.commands.iter().find(|c| c.id.as_str() == id)
    }

    /// Every command, in registry order.
    pub fn iter(&self) -> impl Iterator<Item = &CommandSpec> {
        self.commands.iter()
    }

    /// The display name of `id` in the registry's language (the command's
    /// [`CommandSpec::title`]), or `id` itself when the registry does not know it.
    pub fn display_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.pick(id, |c| c.title())
    }

    /// The English name of `id`, or `id` itself when the registry does not know it — the
    /// name [`update()`](crate::update())'s messages use, in every language.
    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.pick(id, |c| c.name.as_str())
    }

    /// The text `f` picks from the command `id`, or `id` itself when the registry does not
    /// know it.
    fn pick<'a>(&'a self, id: &'a str, f: impl FnOnce(&'a CommandSpec) -> &'a str) -> &'a str {
        self.get(id).map_or(id, f)
    }

    /// Whether the command `id` can run now: `false`
    /// for an unavailable command (`UNAVAILABLE_COMMANDS`) and for an unknown id.
    pub fn is_available(&self, id: &str) -> bool {
        self.get(id).is_some_and(|c| c.available)
    }

    /// Whether a menu shows the command `id` enabled in `mode`: it is available
    /// ([`Registry::is_available`]) and can run in `mode` ([`CommandSpec::runs_in`]).
    pub fn is_enabled(&self, id: &str, mode: Mode) -> bool {
        self.get(id)
            .is_some_and(|spec| spec.available && spec.runs_in(mode))
    }

    /// This registry with the commands `ids` not available (`UNAVAILABLE_COMMANDS`): greyed in the
    /// menus and the palette, and refused with `<Name>: not available yet`.
    pub fn with_unavailable(mut self, ids: &[&str]) -> Self {
        for spec in &mut self.commands {
            if ids.contains(&spec.id.as_str()) {
                spec.available = false;
            }
        }
        self
    }

    /// The registry with every choice option the engine does not support left out.
    /// A default that is left out falls back to the first option still offered — or to the
    /// empty string when no option is left. The language is kept.
    pub fn restricted_to(&self, caps: &Capabilities) -> Self {
        Self {
            commands: self.commands.iter().map(|c| restrict(c, caps)).collect(),
            lang: self.lang,
        }
    }
}

/// `spec` with every choice option `caps` does not support left out; a default that is left
/// out falls back to the first option still offered — or to the empty string when no option is
/// left, so no stale default remains.
fn restrict(spec: &CommandSpec, caps: &Capabilities) -> CommandSpec {
    let mut spec = spec.clone();
    for arg in &mut spec.args {
        let ArgKind::Choice { options, default } = &mut arg.kind else {
            continue;
        };
        options.retain(|o| o.needs.as_ref().is_none_or(|c| caps.supports(c)));
        if !options.iter().any(|o| o.label.as_str() == default.as_str()) {
            *default = options
                .first()
                .map_or_else(String::new, |first| first.label.clone());
        }
    }
    spec
}

// ---------------------------------------------------------------- the command table

/// Keys that work in Home only.
const HOME: &[Mode] = &[Home];
/// Keys that work in Home and Select.
const HOME_SELECT: &[Mode] = &[Home, Select];
/// Keys that work in Select only.
const SELECT: &[Mode] = &[Select];
/// Keys that work in the author line.
const AUTHOR: &[Mode] = &[Author];
/// Keys that work in Home, Select, the author line and a command's form: Edit ▸ Insert entry
/// starts the author line from Home or Select too.
const HOME_SELECT_AUTHOR_FORM: &[Mode] = &[Home, Select, Author, Form];
/// Keys that work in a command's form.
const FORM: &[Mode] = &[Form];
/// Keys that work in the menu bar.
const MENU: &[Mode] = &[Menu];
/// Keys that work in the command palette.
const PALETTE: &[Mode] = &[Palette];
/// Keys that work in the plot pane.
const PLOT: &[Mode] = &[Plot];
/// Keys that work in Home, Select and the plot pane (`P` and `O` work from the plot
/// window too).
const HOME_SELECT_PLOT: &[Mode] = &[Home, Select, Plot];
/// Keys that work in Home, Select, the author line and the plot pane (F1 works in Plot too,
/// as in the plot window).
const HOME_SELECT_AUTHOR_PLOT: &[Mode] = &[Home, Select, Author, Plot];
/// Keys that work in the help pane.
const HELP: &[Mode] = &[Help];
/// Keys that work in the demo playback.
const DEMO: &[Mode] = &[Demo];

/// The registered commands that are not available: none. The tests grey a command with
/// [`Registry::with_unavailable`], and [`Registry::restricted_to`] keeps the flag.
const UNAVAILABLE_COMMANDS: &[&str] = &[];

/// One row of [`COMMANDS`]: `(id, name, description, kind, default keys, modes, applies to,
/// form fields)`.
type Row = (
    &'static str,
    &'static str,
    &'static str,
    CommandKind,
    &'static [&'static str],
    &'static [Mode],
    Applicability,
    fn() -> Vec<ArgSpec>,
);

/// Every built-in command, in registry order — one row per line, which is why rustfmt leaves
/// the table alone.
#[rustfmt::skip]
const COMMANDS: &[Row] = &[
    // Author-mode keys are commands. `A` works in Select too: the
    // selection is kept, so F3/F4 paste the selected part into the author line.
    ("author.start", "Author", "Start typing a new entry.", App, &["A"], HOME_SELECT, Always, no_args),
    ("author.accept", "Accept", "Insert the author line as a new entry.",
        App, &["Enter"], AUTHOR, Always, no_args),
    ("author.cancel", "Cancel", "Leave the author line without inserting.",
        App, &["Esc"], AUTHOR, Always, no_args),
    ("author.accept_simplify", "Accept and simplify",
        "Insert the author line as a new, simplified entry.",
        App, &["Ctrl+Enter"], AUTHOR, Always, no_args),
    // Edit ▸ Insert entry starts the author line from Home or Select too, so F3/F4 work
    // there as well as in the author line and a form.
    ("author.insert_entry", "Insert entry", "Insert the highlighted entry into the author line.",
        App, &["F3"], HOME_SELECT_AUTHOR_FORM, NeedsExpression, no_args),
    ("author.insert_entry_paren", "Insert entry in parentheses",
        "Insert the highlighted entry, in parentheses, into the author line.",
        App, &["F4"], HOME_SELECT_AUTHOR_FORM, NeedsExpression, no_args),
    // The form keys are commands (they work in Form mode only).
    ("form.next", "Next field", "Move to the next field of the form.",
        App, &["Tab"], FORM, Always, no_args),
    ("form.prev", "Previous field", "Move to the previous field of the form.",
        App, &["Shift+Tab"], FORM, Always, no_args),
    ("form.submit", "Run", "Run the command with the form's values.",
        App, &["Enter"], FORM, Always, no_args),
    ("form.submit_simplify", "Run and simplify",
        "Run the command with the form's values, then simplify the result.",
        App, &["Ctrl+Enter"], FORM, Always, no_args),
    ("form.cancel", "Cancel form", "Close the form without running the command.",
        App, &["Esc"], FORM, Always, no_args),
    // Esc cancels a running job (in Select, `select.exit` does while busy).
    ("job.cancel", "Cancel computation", "Stop the running computation.",
        App, &["Esc"], HOME, Always, no_args),
    // The Algebra menu.
    ("algebra.simplify", "Simplify", "Simplify the selected part.",
        Rewrite, &["S"], HOME_SELECT, NeedsExpression, simplify_args),
    ("algebra.expand", "Expand", "Expand the selected part.",
        Rewrite, &["E"], HOME_SELECT, NeedsExpression, variables_args),
    ("algebra.factor", "Factor", "Factor the selected part.",
        Rewrite, &["F"], HOME_SELECT, NeedsExpression, factor_args),
    ("algebra.solve", "Solve", "Solve the selected relation for a variable.",
        Build, &["L"], HOME_SELECT, NeedsExpression, variables_args),
    ("algebra.solve_general", "General solve", "Solve the selected relation for every solution.",
        Build, &["G"], HOME_SELECT, NeedsExpression, var_blank_bounds_args),
    ("algebra.substitute", "Substitute", "Substitute a value for a variable in the selected part.",
        Rewrite, &["U"], HOME_SELECT, NeedsExpression, subst_args),
    ("algebra.approximate", "Approximate", "Evaluate the selected part numerically.",
        Rewrite, &["X"], HOME_SELECT, NeedsExpression, digits_args),
    ("algebra.check", "Check", "Check whether the selected relation holds.",
        Build, &["K"], HOME_SELECT, NeedsRelation, no_args),
    // The Calculus menu.
    ("calculus.diff", "Differentiate", "Differentiate the selected part.",
        Build, &["C D"], HOME_SELECT, NeedsExpression, diff_args),
    ("calculus.integrate", "Integrate", "Integrate the selected part.",
        Build, &["C I"], HOME_SELECT, NeedsExpression, var_blank_bounds_args),
    ("calculus.limit", "Limit", "Take the limit of the selected part.",
        Build, &["C L"], HOME_SELECT, NeedsExpression, limit_args),
    ("calculus.taylor", "Taylor", "The Taylor polynomial of the selected part.",
        Build, &["C T"], HOME_SELECT, NeedsExpression, taylor_args),
    ("calculus.sum", "Sum", "Sum the selected part over a variable.",
        Build, &["C S"], HOME_SELECT, NeedsExpression, bounds_args),
    ("calculus.product", "Product", "Multiply the selected part over a variable.",
        Build, &["C P"], HOME_SELECT, NeedsExpression, bounds_args),
    // The Matrix menu.
    ("matrix.det", "Determinant", "The determinant of the selected matrix.",
        Build, &["M D"], HOME_SELECT, NeedsExpression, no_args),
    ("matrix.inverse", "Inverse", "The inverse of the selected matrix.",
        Build, &["M I"], HOME_SELECT, NeedsExpression, no_args),
    ("matrix.transpose", "Transpose", "The transpose of the selected matrix.",
        Build, &["M T"], HOME_SELECT, NeedsExpression, no_args),
    ("matrix.eigen", "Eigenvalues", "The eigenvalues of the selected matrix.",
        Build, &["M E"], HOME_SELECT, NeedsExpression, no_args),
    ("matrix.eigenvectors", "Eigenvectors",
        "The eigenvectors of the selected matrix, each paired with its eigenvalue.",
        Build, &["M V"], HOME_SELECT, NeedsExpression, no_args),
    ("matrix.rref", "Row reduce", "The row-reduced form of the selected matrix.",
        Build, &["M R"], HOME_SELECT, NeedsExpression, no_args),
    ("matrix.rank", "Rank", "The rank of the selected matrix.",
        Build, &["M K"], HOME_SELECT, NeedsExpression, no_args),
    ("matrix.nullspace", "Null space", "The null space of the selected matrix.",
        Build, &["M N"], HOME_SELECT, NeedsExpression, no_args),
    ("matrix.adjugate", "Adjugate",
        "The adjugate of the selected matrix, the transpose of its cofactor matrix.",
        Build, &["M A"], HOME_SELECT, NeedsExpression, no_args),
    // The remaining App commands: plot, entries, navigation, selection, session, editing, help.
    // P also plots from Plot mode, as in the plot window.
    ("plot.add", "Add to plot", "Plot the selected expression.",
        App, &["P"], HOME_SELECT_PLOT, NeedsExpression, no_args),
    ("entry.reevaluate", "Reevaluate", "Reevaluate the highlighted entry.",
        App, &["R"], HOME, NeedsExpression, no_args),
    ("entry.delete", "Delete entry", "Delete the highlighted entry.",
        App, &["Delete"], HOME, NeedsEntry, no_args),
    ("entry.edit", "Edit comment", "Edit the highlighted comment in the author line.",
        App, &["F2"], HOME, NeedsComment, no_args),
    ("entry.move_up", "Move entry up", "Move the highlighted entry up one place.",
        App, &["Alt+Up"], HOME, NeedsEntry, no_args),
    ("entry.move_down", "Move entry down", "Move the highlighted entry down one place.",
        App, &["Alt+Down"], HOME, NeedsEntry, no_args),
    ("entry.copy", "Copy entry", "Copy the selected part in the preferred format.",
        App, &["Ctrl+C"], HOME_SELECT, NeedsEntry, no_args),
    ("entry.copy_latex", "Copy as LaTeX", "Copy the selected part as LaTeX.",
        App, &[], HOME_SELECT, NeedsEntry, no_args),
    ("nav.prev", "Previous entry", "Highlight the previous entry.",
        App, &["Up"], HOME, Always, no_args),
    ("nav.next", "Next entry", "Highlight the next entry.", App, &["Down"], HOME, Always, no_args),
    ("nav.first", "First entry", "Highlight the first entry.",
        App, &["Home"], HOME, Always, no_args),
    ("nav.last", "Last entry", "Highlight the last entry.", App, &["End"], HOME, Always, no_args),
    ("select.start", "Select part", "Start selecting inside the highlighted entry.",
        App, &["Right", "Left"], HOME, NeedsExpression, no_args),
    ("entry.activate", "Open entry",
        "Select inside the highlighted expression, or follow the highlighted comment's link.",
        App, &["Enter"], HOME, NeedsEntry, no_args),
    ("link.next", "Next link", "Move the focus to the highlighted comment's next link.",
        App, &["Tab"], HOME, NeedsComment, no_args),
    ("link.prev", "Previous link", "Move the focus to the highlighted comment's previous link.",
        App, &["Shift+Tab"], HOME, NeedsComment, no_args),
    ("select.prev", "Previous part", "Move the selection to the previous part.",
        App, &["Left"], SELECT, Always, no_args),
    ("select.next", "Next part", "Move the selection to the next part.",
        App, &["Right"], SELECT, Always, no_args),
    ("select.parent", "Parent part", "Move the selection to the parent part.",
        App, &["Up"], SELECT, Always, no_args),
    ("select.child", "Child part", "Move the selection to a child part.",
        App, &["Down"], SELECT, Always, no_args),
    ("select.first", "First part", "Move the selection to the first part.",
        App, &["Home"], SELECT, Always, no_args),
    ("select.last", "Last part", "Move the selection to the last part.",
        App, &["End"], SELECT, Always, no_args),
    ("select.whole", "Whole entry", "Select the whole entry.",
        App, &["Space"], SELECT, Always, no_args),
    ("select.exit", "Exit selection", "Leave selection mode.",
        App, &["Esc"], SELECT, Always, no_args),
    ("session.new", "New session", "Start a new session.",
        App, &["Ctrl+N"], HOME_SELECT_PLOT, Always, no_args),
    ("session.open", "Open session", "Open a saved session.",
        App, &["Ctrl+O"], HOME_SELECT_PLOT, Always, no_args),
    ("session.save", "Save session", "Save the session.",
        App, &["Ctrl+S"], HOME_SELECT_PLOT, Always, no_args),
    // Undo, redo, the palette, quit and the File, View and copy items work in Plot mode too.
    ("edit.undo", "Undo", "Undo the last change.",
        App, &["Ctrl+Z"], HOME_SELECT_PLOT, Always, no_args),
    ("edit.redo", "Redo", "Redo the last undone change.",
        App, &["Ctrl+Y"], HOME_SELECT_PLOT, Always, no_args),
    ("palette.open", "Command palette", "Open the command palette.",
        App, &["Ctrl+P"], HOME_SELECT_PLOT, Always, no_args),
    ("menu.open", "Menu bar", "Open the menu bar.",
        App, &["F10"], &[Home, Select, Demo], Always, no_args),
    // F1 works in Plot too, as in the plot window.
    ("help.context", "Context help", "Help for the current mode.",
        App, &["F1"], HOME_SELECT_AUTHOR_PLOT, Always, no_args),
    ("help.keys", "Key bindings", "List the key bindings.",
        App, &["?"], HOME_SELECT_PLOT, Always, no_args),
    // The menu items' commands. Menu-only commands have no default key. The File, View and
    // copy items also work in Plot mode.
    ("session.open_recent", "Open recent", "Open a recently used session.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("session.save_as", "Save as", "Save the session under a new name.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("export.latex", "Export LaTeX", "Export the session as a LaTeX document.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("export.plot", "Export plot", "Export the plot as an SVG or PNG image.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("export.view", "Export view", "Export the window's view as a PNG image.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("app.preferences", "Preferences", "Open the preferences.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("app.reset_preferences", "Reset preferences", "Reset the preferences to their defaults.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("app.quit", "Quit", "Quit the application.",
        App, &["Ctrl+Q"], HOME_SELECT_PLOT, Always, no_args),
    ("entry.copy_text", "Copy as text", "Copy the selected part as plain text.",
        App, &[], HOME_SELECT, NeedsEntry, no_args),
    ("entry.copy_mathml", "Copy as MathML", "Copy the selected part as MathML.",
        App, &[], HOME_SELECT, NeedsFormula, no_args),
    ("entry.copy_starmath", "Copy as LibreOffice formula",
        "Copy the selected part as a LibreOffice formula.",
        App, &[], HOME_SELECT, NeedsFormula, no_args),
    ("session.copy_text", "Copy session as text", "Copy every entry as text, one per line.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("plot.copy_image", "Copy plot as image", "Copy the plot pane as an image.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    // F6 toggles the pane shown/hidden; the location switch has no key.
    ("view.plot_pane", "Show/hide plot pane", "Show or hide the plot pane.",
        App, &["F6"], HOME_SELECT_PLOT, Always, no_args),
    ("view.plot_pane_location", "Plot pane location", "Switch the plot pane between right and bottom.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("view.zoom_in", "Zoom in", "Make the math larger.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("view.zoom_out", "Zoom out", "Make the math smaller.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("view.theme", "Theme", "Switch the colour theme.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("plot.options", "Plot options", "Set the options of the plot.",
        App, &["O"], HOME_SELECT_PLOT, Always, no_args),
    ("plot.clear", "Clear plot", "Remove every curve from the plot.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    // Plot mode: Esc leaves it, back to the algebra
    // window; the pane and the curves stay.
    ("plot.exit", "Leave the plot", "Back to the algebra window.",
        App, &["Esc"], PLOT, Always, no_args),
    // The Plot-mode keys:
    // The plot keys with our aliases.
    ("plot.cross_left", "Cross left", "Move the cross one pixel left.",
        App, &["Left"], PLOT, Always, no_args),
    ("plot.cross_right", "Cross right", "Move the cross one pixel right.",
        App, &["Right"], PLOT, Always, no_args),
    ("plot.cross_up", "Cross up", "Move the cross one pixel up.",
        App, &["Up"], PLOT, Always, no_args),
    ("plot.cross_down", "Cross down", "Move the cross one pixel down.",
        App, &["Down"], PLOT, Always, no_args),
    ("plot.cross_left_far", "Cross left far", "Move the cross ten pixels left.",
        App, &["Shift+Left"], PLOT, Always, no_args),
    ("plot.cross_right_far", "Cross right far", "Move the cross ten pixels right.",
        App, &["Shift+Right"], PLOT, Always, no_args),
    ("plot.cross_up_far", "Cross up far", "Move the cross ten pixels up.",
        App, &["Shift+Up"], PLOT, Always, no_args),
    ("plot.cross_down_far", "Cross down far", "Move the cross ten pixels down.",
        App, &["Shift+Down"], PLOT, Always, no_args),
    ("plot.zoom_in", "Zoom in", "Halve both ranges around the view's centre.",
        App, &["F9", "+"], PLOT, Always, no_args),
    ("plot.zoom_out", "Zoom out", "Double both ranges around the view's centre.",
        App, &["F10", "-"], PLOT, Always, no_args),
    ("plot.zoom_in_y", "Zoom in vertically", "Halve the vertical range.",
        App, &["F7"], PLOT, Always, no_args),
    ("plot.zoom_out_y", "Zoom out vertically", "Double the vertical range.",
        App, &["F8"], PLOT, Always, no_args),
    ("plot.zoom_in_x", "Zoom in horizontally", "Halve the horizontal range.",
        App, &["Shift+F7"], PLOT, Always, no_args),
    ("plot.zoom_out_x", "Zoom out horizontally", "Double the horizontal range.",
        App, &["Shift+F8"], PLOT, Always, no_args),
    ("plot.center", "Centre", "Centre the view on the cross.",
        App, &["C"], PLOT, Always, no_args),
    ("plot.reset", "Reset view", "Reset the view to −5..5.",
        App, &["R"], PLOT, Always, no_args),
    ("plot.trace", "Trace", "Toggle tracing the current curve.",
        App, &["F3", "T"], PLOT, Always, no_args),
    ("plot.next_curve", "Next curve", "Make the next curve the current one.",
        App, &["Tab"], PLOT, Always, no_args),
    ("plot.delete_curve", "Delete curve", "Remove the current curve from the plot.",
        App, &["Delete"], PLOT, Always, no_args),
    ("session.input_mode", "Input mode", "Switch between character and word input.",
        App, &[], HOME_SELECT, Always, no_args),
    ("session.multiplication", "Implicit multiplication", "Set the precedence of implicit multiplication.",
        App, &[], HOME_SELECT, Always, no_args),
    ("session.domain", "Domain", "Switch between real and complex variables.",
        App, &[], HOME_SELECT, Always, no_args),
    ("session.angles", "Angles", "Switch between radians and degrees.",
        App, &[], HOME_SELECT, Always, no_args),
    ("session.precision", "Precision", "Set the precision of results and the digits of approximations.",
        App, &[], HOME_SELECT, Always, no_args),
    ("session.radix", "Radix", "Set the base numbers are typed in and written in.",
        App, &[], HOME_SELECT, Always, no_args),
    // The Declare menu, on the D prefix (V variable, F function, R vector, M matrix).
    ("declare.variable", "Declare variable", "Declare the properties of a variable.",
        App, &["D V"], HOME_SELECT, Always, no_args),
    ("declare.function", "Declare function", "Define a function f(x, y) := ….",
        App, &["D F"], HOME_SELECT, Always, no_args),
    ("declare.vector", "Declare vector", "Define a vector v := [a, b, …].",
        App, &["D R"], HOME_SELECT, Always, no_args),
    ("declare.matrix", "Declare matrix", "Define a matrix A := [[…], …].",
        App, &["D M"], HOME_SELECT, Always, no_args),
    ("help.syntax", "Input syntax", "Show the input syntax reference.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("help.functions", "Functions", "Show the built-in functions and constants.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("help.library", "Library", "Show the definitions of the Library menu by topic.",
        App, &[], HOME_SELECT_PLOT, Always, no_args),
    ("help.about", "About", "Show information about the application.",
        App, &[], HOME_SELECT, Always, no_args),
    // The demo playback commands: Help ▸ Demos starts a demo (a submenu value, not a
    // command); the playback owns the Demo mode's keys. The panel is a choice row: Tab moves
    // the selection, Enter activates the selected control, and N, A, S (Esc) select and
    // activate their control directly.
    ("demo.enter", "Activate", "Activate the selected control of the demo panel.",
        App, &["Enter", "Space"], DEMO, Always, no_args),
    ("demo.next", "Next", "Advance one step, or finish on the last.",
        App, &["N"], DEMO, Always, no_args),
    ("demo.all", "All", "Run the remaining steps automatically.",
        App, &["A"], DEMO, Always, no_args),
    ("demo.escape", "Stop", "Stop the demo.",
        App, &["Esc", "S"], DEMO, Always, no_args),
    ("demo.focus_next", "Next control", "Select the next control of the demo panel.",
        App, &["Tab"], DEMO, Always, no_args),
    ("demo.focus_prev", "Previous control", "Select the previous control of the demo panel.",
        App, &["Shift+Tab"], DEMO, Always, no_args),
    // Esc in the menu bar closes it.
    ("menu.close", "Close menu", "Close the menu bar.",
        App, &["Esc"], MENU, Always, no_args),
    // The palette's keys: in the
    // palette ↓/↑ move the chosen row, Enter runs it and Esc closes it.
    ("palette.next", "Next command", "Choose the next command in the palette.",
        App, &["Down"], PALETTE, Always, no_args),
    ("palette.prev", "Previous command", "Choose the previous command in the palette.",
        App, &["Up"], PALETTE, Always, no_args),
    ("palette.run", "Run command", "Run the chosen command.",
        App, &["Enter"], PALETTE, Always, no_args),
    ("palette.close", "Close palette", "Close the palette without running anything.",
        App, &["Esc"], PALETTE, Always, no_args),
    // The help pane's keys: Esc or F1 closes it,
    // the arrows and PgUp/PgDn scroll it.
    ("help.close", "Close help", "Close the help pane.",
        App, &["Esc", "F1"], HELP, Always, no_args),
    ("help.line_up", "Scroll up", "Scroll the help up one line.",
        App, &["Up"], HELP, Always, no_args),
    ("help.line_down", "Scroll down", "Scroll the help down one line.",
        App, &["Down"], HELP, Always, no_args),
    ("help.page_up", "Page up", "Scroll the help up one page.",
        App, &["PageUp"], HELP, Always, no_args),
    ("help.page_down", "Page down", "Scroll the help down one page.",
        App, &["PageDown"], HELP, Always, no_args),
];

/// One row of the command table as a spec: the menu path comes from the menu table, so a
/// command with a menu item reads `<menu title>/<item label>` and one without has none; the
/// availability comes from [`UNAVAILABLE_COMMANDS`]; the title and summary start unset, so
/// the English text shows until [`Registry::localized`] sets them.
fn spec((id, name, description, kind, keys, modes, applies_to, args): Row) -> CommandSpec {
    CommandSpec {
        id: CommandId::new(id),
        name: name.to_string(),
        description: description.to_string(),
        title: None,
        summary: None,
        kind,
        modes: modes.to_vec(),
        default_keys: keys.iter().map(|k| k.to_string()).collect(),
        menu: menu_path(id),
        available: !UNAVAILABLE_COMMANDS.contains(&id),
        args: args(),
        applies_to,
    }
}

/// Every command as a spec, in registry order.
fn specs() -> Vec<CommandSpec> {
    COMMANDS.iter().copied().map(spec).collect()
}

// ---------------------------------------------------------------- form fields

/// No form fields (most commands).
fn no_args() -> Vec<ArgSpec> {
    Vec::new()
}

/// One argument field of a form.
fn arg(name: &str, label: &str, kind: ArgKind) -> ArgSpec {
    ArgSpec {
        name: name.to_string(),
        label: label.to_string(),
        kind,
    }
}

/// An integer field in `min..=max`.
fn int_arg(name: &str, label: &str, default: i64, min: i64, max: i64) -> ArgSpec {
    arg(name, label, ArgKind::Int { default, min, max })
}

/// An expression field, blank when `default` is `None`.
fn expr_arg(name: &str, label: &str, default: Option<Expr>) -> ArgSpec {
    arg(name, label, ArgKind::Expr { default })
}

/// The `var`/`Variable` field.
fn var_arg() -> ArgSpec {
    arg("var", "Variable", ArgKind::Var)
}

/// The `vars`/`Variables` field.
fn vars_arg() -> ArgSpec {
    arg("vars", "Variables", ArgKind::Vars)
}

/// The `point`/`Point` field of Limit and Taylor, defaulting to 0.
fn point_arg() -> ArgSpec {
    expr_arg("point", "Point", Some(int(0)))
}

/// Simplify's fields: Trigonometry, Logarithm, Branch.
fn simplify_args() -> Vec<ArgSpec> {
    vec![
        arg("trig", "Trigonometry", choice(trig_options(), "Auto")),
        arg("log", "Logarithm", choice(log_options(), "Auto")),
        arg("branch", "Branch", choice(branch_options(), "Principal")),
    ]
}

/// Expand's and Solve's field: Variables.
fn variables_args() -> Vec<ArgSpec> {
    vec![vars_arg()]
}

/// Factor's fields: Amount, Variables.
fn factor_args() -> Vec<ArgSpec> {
    vec![
        arg(
            "amount",
            "Amount",
            choice(factor_amount_options(), "Rational"),
        ),
        vars_arg(),
    ]
}

/// Approximate's field: Digits.
fn digits_args() -> Vec<ArgSpec> {
    vec![int_arg("digits", "Digits", 6, 1, 100)]
}

/// Substitute's field: Values — one `ArgKind::Bindings` argument, which the form expands into
/// one field per free variable of the target, or one `value` field for a selected part.
fn subst_args() -> Vec<ArgSpec> {
    vec![arg("bindings", "Values", ArgKind::Bindings)]
}

/// Differentiate's fields: Variable, Order.
fn diff_args() -> Vec<ArgSpec> {
    vec![var_arg(), int_arg("order", "Order", 1, 1, 100)]
}

/// Integrate's and General solve's fields: Variable, blank Lower limit and Upper limit.
fn var_blank_bounds_args() -> Vec<ArgSpec> {
    vec![
        var_arg(),
        expr_arg("lower", "Lower limit", None),
        expr_arg("upper", "Upper limit", None),
    ]
}

/// Limit's fields: Variable, Point 0, Direction Both.
fn limit_args() -> Vec<ArgSpec> {
    vec![
        var_arg(),
        point_arg(),
        arg(
            "direction",
            "Direction",
            choice(direction_options(), "Both"),
        ),
    ]
}

/// Taylor's fields: Variable, Point 0, Degree 5.
fn taylor_args() -> Vec<ArgSpec> {
    vec![
        var_arg(),
        point_arg(),
        int_arg("degree", "Degree", 5, 0, 100),
    ]
}

/// Sum's and Product's fields: Variable, bounds `1..=n`.
fn bounds_args() -> Vec<ArgSpec> {
    vec![
        var_arg(),
        expr_arg("lower", "Lower limit", Some(int(1))),
        expr_arg("upper", "Upper limit", Some(sym("n"))),
    ]
}

// ---------------------------------------------------------------- choice options

/// A choice field; `default` is one of the options' labels.
pub(crate) fn choice(options: Vec<ChoiceOption>, default: &str) -> ArgKind {
    ArgKind::Choice {
        options,
        default: default.to_string(),
    }
}

/// One choice option.
pub(crate) fn opt(label: &str, letter: char, needs: Option<Capability>) -> ChoiceOption {
    ChoiceOption {
        label: label.to_string(),
        letter,
        needs,
    }
}

/// The Auto, Collect, Expand options of a Simplify choice, one capability per mode.
fn mode_options(auto: Capability, collect: Capability, expand: Capability) -> Vec<ChoiceOption> {
    vec![
        opt("Auto", 'a', Some(auto)),
        opt("Collect", 'c', Some(collect)),
        opt("Expand", 'e', Some(expand)),
    ]
}

/// Simplify's Trigonometry options.
fn trig_options() -> Vec<ChoiceOption> {
    mode_options(
        Capability::Trig(TrigMode::Auto),
        Capability::Trig(TrigMode::Collect),
        Capability::Trig(TrigMode::Expand),
    )
}

/// Simplify's Logarithm options.
fn log_options() -> Vec<ChoiceOption> {
    mode_options(
        Capability::Log(LogMode::Auto),
        Capability::Log(LogMode::Collect),
        Capability::Log(LogMode::Expand),
    )
}

/// The Branch options: Principal, Real, Any.
fn branch_options() -> Vec<ChoiceOption> {
    vec![
        opt(
            "Principal",
            'p',
            Some(Capability::Branch(Branch::Principal)),
        ),
        opt("Real", 'r', Some(Capability::Branch(Branch::Real))),
        opt("Any", 'a', Some(Capability::Branch(Branch::Any))),
    ]
}

/// Factor's amounts.
fn factor_amount_options() -> Vec<ChoiceOption> {
    vec![
        opt(
            "Trivial",
            't',
            Some(Capability::Factor(FactorAmount::Trivial)),
        ),
        opt(
            "Squarefree",
            's',
            Some(Capability::Factor(FactorAmount::Squarefree)),
        ),
        opt(
            "Rational",
            'r',
            Some(Capability::Factor(FactorAmount::Rational)),
        ),
        opt(
            "raDical",
            'd',
            Some(Capability::Factor(FactorAmount::Radical)),
        ),
        opt(
            "Complex",
            'c',
            Some(Capability::Factor(FactorAmount::Complex)),
        ),
    ]
}

/// The Limit direction options; they need no capability.
fn direction_options() -> Vec<ChoiceOption> {
    vec![
        opt("Both", 'b', None),
        opt("Left", 'l', None),
        opt("Right", 'r', None),
    ]
}
