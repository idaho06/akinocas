//! The built-in commands (interaction.md §3, ADR 0021, ADR 0026).

use acas_engine::{Branch, Capabilities, Capability, FactorAmount, LogMode, TrigMode};
use acas_expr::Expr;
use acas_expr::build::{int, sym};

use crate::spec::{
    Applicability, ArgKind, ArgSpec, ChoiceOption, CommandId, CommandKind, CommandSpec, Mode,
};

/// Every command the app knows, in a fixed order.
#[derive(Clone, Debug, PartialEq)]
pub struct Registry {
    commands: Vec<CommandSpec>,
}

impl Registry {
    /// The built-in commands.
    pub fn builtin() -> Self {
        let commands = author_commands()
            .into_iter()
            .chain(algebra_commands())
            .chain(calculus_commands())
            .chain(matrix_commands())
            .chain(app_commands())
            .collect();
        Self { commands }
    }

    /// The command with this id.
    pub fn get(&self, id: &str) -> Option<&CommandSpec> {
        self.commands.iter().find(|c| c.id.as_str() == id)
    }

    /// Every command, in registry order.
    pub fn iter(&self) -> impl Iterator<Item = &CommandSpec> {
        self.commands.iter()
    }

    /// The display name of `id` (the status line's provenance name), or `id` itself when the
    /// registry does not know it.
    pub fn display_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.get(id).map_or(id, |c| c.name.as_str())
    }

    /// The registry with every choice option the engine does not support left out (ADR 0019).
    /// A default that is left out falls back to the first option still offered.
    pub fn restricted_to(&self, caps: &Capabilities) -> Self {
        Self {
            commands: self.commands.iter().map(|c| restrict(c, caps)).collect(),
        }
    }
}

/// `spec` with every choice option `caps` does not support left out; a default that is left
/// out falls back to the first option still offered.
fn restrict(spec: &CommandSpec, caps: &Capabilities) -> CommandSpec {
    let mut spec = spec.clone();
    for arg in &mut spec.args {
        let ArgKind::Choice { options, default } = &mut arg.kind else {
            continue;
        };
        options.retain(|o| o.needs.as_ref().is_none_or(|c| caps.supports(c)));
        if !options.iter().any(|o| o.label.as_str() == default.as_str())
            && let Some(first) = options.first()
        {
            *default = first.label.clone();
        }
    }
    spec
}

// ---------------------------------------------------------------- constructors

/// A command with no arguments; a Rewrite or Build command also gets its menu item.
fn cmd(
    id: &str,
    name: &str,
    description: &str,
    kind: CommandKind,
    keys: &[&str],
    modes: &[Mode],
    applies_to: Applicability,
) -> CommandSpec {
    let group = match id.split('.').next() {
        Some("algebra") => Some("Algebra"),
        Some("calculus") => Some("Calculus"),
        Some("matrix") => Some("Matrix"),
        _ => None,
    };
    let menu = if kind == CommandKind::App {
        None
    } else {
        group.map(|g| format!("{g}/{name}"))
    };
    CommandSpec {
        id: CommandId::new(id),
        name: name.to_string(),
        description: description.to_string(),
        kind,
        modes: modes.to_vec(),
        default_keys: keys.iter().map(|k| k.to_string()).collect(),
        menu,
        args: Vec::new(),
        applies_to,
    }
}

/// A command with form fields.
fn with_args(mut command: CommandSpec, args: Vec<ArgSpec>) -> CommandSpec {
    command.args = args;
    command
}

/// One argument field of a form.
fn arg(name: &str, label: &str, kind: ArgKind) -> ArgSpec {
    ArgSpec {
        name: name.to_string(),
        label: label.to_string(),
        kind,
    }
}

/// A choice field; `default` is one of the options' labels.
fn choice(options: Vec<ChoiceOption>, default: &str) -> ArgKind {
    ArgKind::Choice {
        options,
        default: default.to_string(),
    }
}

/// One choice option.
fn opt(label: &str, letter: char, needs: Option<Capability>) -> ChoiceOption {
    ChoiceOption {
        label: label.to_string(),
        letter,
        needs,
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

/// Simplify's Trigonometry options: Auto, Collect, Expand (ADR 0019).
fn trig_options() -> Vec<ChoiceOption> {
    vec![
        opt("Auto", 'a', Some(Capability::Trig(TrigMode::Auto))),
        opt("Collect", 'c', Some(Capability::Trig(TrigMode::Collect))),
        opt("Expand", 'e', Some(Capability::Trig(TrigMode::Expand))),
    ]
}

/// Simplify's Logarithm options: Auto, Collect, Expand (ADR 0019).
fn log_options() -> Vec<ChoiceOption> {
    vec![
        opt("Auto", 'a', Some(Capability::Log(LogMode::Auto))),
        opt("Collect", 'c', Some(Capability::Log(LogMode::Collect))),
        opt("Expand", 'e', Some(Capability::Log(LogMode::Expand))),
    ]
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

/// Factor's amounts, as in Derive (ADR 0019, ADR 0024 §2).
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

// ---------------------------------------------------------------- the command groups

/// The author-mode commands (ADR 0026 §10: Author-mode keys are commands).
fn author_commands() -> Vec<CommandSpec> {
    use Applicability::{Always, NeedsExpression};
    use CommandKind::App;
    use Mode::{Author, Form, Home};

    vec![
        cmd(
            "author.start",
            "Author",
            "Start typing a new entry.",
            App,
            &["A"],
            &[Home],
            Always,
        ),
        cmd(
            "author.accept",
            "Accept",
            "Insert the author line as a new entry.",
            App,
            &["Enter"],
            &[Author],
            Always,
        ),
        cmd(
            "author.cancel",
            "Cancel",
            "Leave the author line without inserting.",
            App,
            &["Esc"],
            &[Author],
            Always,
        ),
        cmd(
            "author.accept_simplify",
            "Accept and simplify",
            "Insert the author line as a new, simplified entry.",
            App,
            &["Ctrl+Enter"],
            &[Author],
            Always,
        ),
        cmd(
            "author.insert_entry",
            "Insert entry",
            "Insert the highlighted entry into the author line.",
            App,
            &["F3"],
            &[Author, Form],
            NeedsExpression,
        ),
        cmd(
            "author.insert_entry_paren",
            "Insert entry in parentheses",
            "Insert the highlighted entry, in parentheses, into the author line.",
            App,
            &["F4"],
            &[Author, Form],
            NeedsExpression,
        ),
    ]
}

/// The Algebra menu's commands (interaction.md §4).
fn algebra_commands() -> Vec<CommandSpec> {
    use Applicability::{NeedsExpression, NeedsRelation};
    use CommandKind::{Build, Rewrite};
    use Mode::{Home, Select};

    let modes = &[Home, Select];
    vec![
        with_args(
            cmd(
                "algebra.simplify",
                "Simplify",
                "Simplify the selected part.",
                Rewrite,
                &["S"],
                modes,
                NeedsExpression,
            ),
            vec![
                arg("trig", "Trigonometry", choice(trig_options(), "Auto")),
                arg("log", "Logarithm", choice(log_options(), "Auto")),
                arg("branch", "Branch", choice(branch_options(), "Principal")),
            ],
        ),
        with_args(
            cmd(
                "algebra.expand",
                "Expand",
                "Expand the selected part.",
                Rewrite,
                &["E"],
                modes,
                NeedsExpression,
            ),
            vec![vars_arg()],
        ),
        with_args(
            cmd(
                "algebra.factor",
                "Factor",
                "Factor the selected part.",
                Rewrite,
                &["F"],
                modes,
                NeedsExpression,
            ),
            vec![
                arg(
                    "amount",
                    "Amount",
                    choice(factor_amount_options(), "Rational"),
                ),
                vars_arg(),
            ],
        ),
        with_args(
            cmd(
                "algebra.solve",
                "Solve",
                "Solve the selected relation for a variable.",
                Build,
                &["L"],
                modes,
                NeedsExpression,
            ),
            vec![vars_arg()],
        ),
        cmd(
            "algebra.substitute",
            "Substitute",
            "Substitute a value for a variable in the selected part.",
            Rewrite,
            &["U"],
            modes,
            NeedsExpression,
        ),
        with_args(
            cmd(
                "algebra.approximate",
                "Approximate",
                "Evaluate the selected part numerically.",
                Rewrite,
                &["X"],
                modes,
                NeedsExpression,
            ),
            vec![int_arg("digits", "Digits", 6, 1, 100)],
        ),
        cmd(
            "algebra.check",
            "Check",
            "Check whether the selected relation holds.",
            Build,
            &["K"],
            modes,
            NeedsRelation,
        ),
    ]
}

/// The Calculus menu's commands (interaction.md §4).
fn calculus_commands() -> Vec<CommandSpec> {
    use Applicability::NeedsExpression;
    use CommandKind::Build;
    use Mode::{Home, Select};

    let modes = &[Home, Select];
    let bounds_1_n = || {
        vec![
            var_arg(),
            expr_arg("lower", "Lower limit", Some(int(1))),
            expr_arg("upper", "Upper limit", Some(sym("n"))),
        ]
    };
    vec![
        with_args(
            cmd(
                "calculus.diff",
                "Differentiate",
                "Differentiate the selected part.",
                Build,
                &["C D"],
                modes,
                NeedsExpression,
            ),
            vec![var_arg(), int_arg("order", "Order", 1, 1, 100)],
        ),
        with_args(
            cmd(
                "calculus.integrate",
                "Integrate",
                "Integrate the selected part.",
                Build,
                &["C I"],
                modes,
                NeedsExpression,
            ),
            vec![
                var_arg(),
                expr_arg("lower", "Lower limit", None),
                expr_arg("upper", "Upper limit", None),
            ],
        ),
        with_args(
            cmd(
                "calculus.limit",
                "Limit",
                "Take the limit of the selected part.",
                Build,
                &["C L"],
                modes,
                NeedsExpression,
            ),
            vec![
                var_arg(),
                expr_arg("point", "Point", Some(int(0))),
                arg(
                    "direction",
                    "Direction",
                    choice(direction_options(), "Both"),
                ),
            ],
        ),
        with_args(
            cmd(
                "calculus.taylor",
                "Taylor",
                "The Taylor polynomial of the selected part.",
                Build,
                &["C T"],
                modes,
                NeedsExpression,
            ),
            vec![
                var_arg(),
                expr_arg("point", "Point", Some(int(0))),
                int_arg("degree", "Degree", 5, 0, 100),
            ],
        ),
        with_args(
            cmd(
                "calculus.sum",
                "Sum",
                "Sum the selected part over a variable.",
                Build,
                &["C S"],
                modes,
                NeedsExpression,
            ),
            bounds_1_n(),
        ),
        with_args(
            cmd(
                "calculus.product",
                "Product",
                "Multiply the selected part over a variable.",
                Build,
                &["C P"],
                modes,
                NeedsExpression,
            ),
            bounds_1_n(),
        ),
    ]
}

/// The Matrix menu's commands (interaction.md §4).
fn matrix_commands() -> Vec<CommandSpec> {
    use Applicability::NeedsExpression;
    use CommandKind::Build;
    use Mode::{Home, Select};

    let modes = &[Home, Select];
    vec![
        cmd(
            "matrix.det",
            "Determinant",
            "The determinant of the selected matrix.",
            Build,
            &["M D"],
            modes,
            NeedsExpression,
        ),
        cmd(
            "matrix.inverse",
            "Inverse",
            "The inverse of the selected matrix.",
            Build,
            &["M I"],
            modes,
            NeedsExpression,
        ),
        cmd(
            "matrix.transpose",
            "Transpose",
            "The transpose of the selected matrix.",
            Build,
            &["M T"],
            modes,
            NeedsExpression,
        ),
        cmd(
            "matrix.eigen",
            "Eigenvalues",
            "The eigenvalues of the selected matrix.",
            Build,
            &["M E"],
            modes,
            NeedsExpression,
        ),
        cmd(
            "matrix.rref",
            "Row reduce",
            "The row-reduced form of the selected matrix.",
            Build,
            &["M R"],
            modes,
            NeedsExpression,
        ),
    ]
}

/// The remaining App commands: plot, entries, navigation, selection, session, editing, help.
fn app_commands() -> Vec<CommandSpec> {
    use Applicability::{Always, NeedsEntry, NeedsExpression};
    use CommandKind::App;
    use Mode::{Author, Home, Select};

    let home = &[Home];
    let home_select = &[Home, Select];
    let select = &[Select];
    vec![
        cmd(
            "plot.add",
            "Add to plot",
            "Plot the selected expression.",
            App,
            &["P"],
            home_select,
            NeedsExpression,
        ),
        cmd(
            "entry.reevaluate",
            "Reevaluate",
            "Reevaluate the highlighted entry.",
            App,
            &["R"],
            home,
            NeedsExpression,
        ),
        cmd(
            "entry.delete",
            "Delete entry",
            "Delete the highlighted entry.",
            App,
            &["Delete"],
            home,
            NeedsEntry,
        ),
        cmd(
            "entry.copy_latex",
            "Copy as LaTeX",
            "Copy the selected part as LaTeX.",
            App,
            &["Ctrl+C"],
            home_select,
            NeedsExpression,
        ),
        cmd(
            "nav.prev",
            "Previous entry",
            "Highlight the previous entry.",
            App,
            &["Up"],
            home,
            Always,
        ),
        cmd(
            "nav.next",
            "Next entry",
            "Highlight the next entry.",
            App,
            &["Down"],
            home,
            Always,
        ),
        cmd(
            "nav.first",
            "First entry",
            "Highlight the first entry.",
            App,
            &["Home"],
            home,
            Always,
        ),
        cmd(
            "nav.last",
            "Last entry",
            "Highlight the last entry.",
            App,
            &["End"],
            home,
            Always,
        ),
        cmd(
            "select.start",
            "Select part",
            "Start selecting inside the highlighted entry.",
            App,
            &["Enter", "Right"],
            home,
            NeedsExpression,
        ),
        cmd(
            "select.prev",
            "Previous part",
            "Move the selection to the previous part.",
            App,
            &["Left"],
            select,
            Always,
        ),
        cmd(
            "select.next",
            "Next part",
            "Move the selection to the next part.",
            App,
            &["Right"],
            select,
            Always,
        ),
        cmd(
            "select.parent",
            "Parent part",
            "Move the selection to the parent part.",
            App,
            &["Up"],
            select,
            Always,
        ),
        cmd(
            "select.child",
            "Child part",
            "Move the selection to a child part.",
            App,
            &["Down"],
            select,
            Always,
        ),
        cmd(
            "select.first",
            "First part",
            "Move the selection to the first part.",
            App,
            &["Home"],
            select,
            Always,
        ),
        cmd(
            "select.last",
            "Last part",
            "Move the selection to the last part.",
            App,
            &["End"],
            select,
            Always,
        ),
        cmd(
            "select.whole",
            "Whole entry",
            "Select the whole entry.",
            App,
            &["Space"],
            select,
            Always,
        ),
        cmd(
            "select.exit",
            "Exit selection",
            "Leave selection mode.",
            App,
            &["Esc"],
            select,
            Always,
        ),
        cmd(
            "session.new",
            "New session",
            "Start a new session.",
            App,
            &["Ctrl+N"],
            home_select,
            Always,
        ),
        cmd(
            "session.open",
            "Open session",
            "Open a saved session.",
            App,
            &["Ctrl+O"],
            home_select,
            Always,
        ),
        cmd(
            "session.save",
            "Save session",
            "Save the session.",
            App,
            &["Ctrl+S"],
            home_select,
            Always,
        ),
        cmd(
            "edit.undo",
            "Undo",
            "Undo the last change.",
            App,
            &["Ctrl+Z"],
            home_select,
            Always,
        ),
        cmd(
            "edit.redo",
            "Redo",
            "Redo the last undone change.",
            App,
            &["Ctrl+Y"],
            home_select,
            Always,
        ),
        cmd(
            "palette.open",
            "Command palette",
            "Open the command palette.",
            App,
            &["Ctrl+P"],
            home_select,
            Always,
        ),
        cmd(
            "menu.open",
            "Menu bar",
            "Open the menu bar.",
            App,
            &["F10"],
            home_select,
            Always,
        ),
        cmd(
            "help.context",
            "Context help",
            "Help for the current mode.",
            App,
            &["F1"],
            &[Home, Select, Author],
            Always,
        ),
        cmd(
            "help.keys",
            "Key bindings",
            "List the key bindings.",
            App,
            &["?"],
            home_select,
            Always,
        ),
    ]
}
