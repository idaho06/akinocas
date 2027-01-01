//! The command registry.

use std::collections::{BTreeMap, BTreeSet};

use acas_commands::{
    Applicability, ArgKind, ChoiceOption, CommandKind, CommandSpec, Mode, Registry,
    preferred_variable,
};
use acas_engine::{Branch, Capabilities, Capability, FactorAmount, LogMode, TrigMode};
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name};

use CommandKind::{App, Build, Rewrite};
use Mode::{Author, Demo, Form, Help, Home, Menu, Palette, Plot, Select};

fn registry() -> Registry {
    Registry::builtin()
}

fn spec(id: &str) -> CommandSpec {
    registry()
        .get(id)
        .unwrap_or_else(|| panic!("no command {id}"))
        .clone()
}

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

// ---------------------------------------------------------------- the command table

/// `(id, kind, default keys, modes)`: `L`, `X` and `K` are keys, the Author-mode keys are
/// commands, and Plot-mode commands are included.
const TABLE: &[(&str, CommandKind, &[&str], &[Mode])] = &[
    // `A` works in Select too, so a selected part can be carried into the author line.
    ("author.start", App, &["A"], &[Home, Select]),
    ("author.accept", App, &["Enter"], &[Author]),
    ("author.cancel", App, &["Esc"], &[Author]),
    // Esc cancels a running job (in Select, `select.exit` does while busy).
    ("job.cancel", App, &["Esc"], &[Home]),
    ("author.accept_simplify", App, &["Ctrl+Enter"], &[Author]),
    (
        "author.insert_entry",
        App,
        &["F3"],
        &[Home, Select, Author, Form],
    ),
    (
        "author.insert_entry_paren",
        App,
        &["F4"],
        &[Home, Select, Author, Form],
    ),
    // The form keys are commands.
    ("form.next", App, &["Tab"], &[Form]),
    ("form.prev", App, &["Shift+Tab"], &[Form]),
    ("form.submit", App, &["Enter"], &[Form]),
    ("form.submit_simplify", App, &["Ctrl+Enter"], &[Form]),
    ("form.cancel", App, &["Esc"], &[Form]),
    ("algebra.simplify", Rewrite, &["S"], &[Home, Select]),
    ("algebra.expand", Rewrite, &["E"], &[Home, Select]),
    ("algebra.factor", Rewrite, &["F"], &[Home, Select]),
    ("algebra.solve", Build, &["L"], &[Home, Select]),
    ("algebra.solve_general", Build, &["G"], &[Home, Select]),
    ("algebra.substitute", Rewrite, &["U"], &[Home, Select]),
    ("algebra.approximate", Rewrite, &["X"], &[Home, Select]),
    ("algebra.check", Build, &["K"], &[Home, Select]),
    ("calculus.diff", Build, &["C D"], &[Home, Select]),
    ("calculus.integrate", Build, &["C I"], &[Home, Select]),
    ("calculus.limit", Build, &["C L"], &[Home, Select]),
    ("calculus.taylor", Build, &["C T"], &[Home, Select]),
    ("calculus.sum", Build, &["C S"], &[Home, Select]),
    ("calculus.product", Build, &["C P"], &[Home, Select]),
    ("matrix.det", Build, &["M D"], &[Home, Select]),
    ("matrix.inverse", Build, &["M I"], &[Home, Select]),
    ("matrix.transpose", Build, &["M T"], &[Home, Select]),
    ("matrix.eigen", Build, &["M E"], &[Home, Select]),
    ("matrix.eigenvectors", Build, &["M V"], &[Home, Select]),
    ("matrix.rref", Build, &["M R"], &[Home, Select]),
    ("matrix.rank", Build, &["M K"], &[Home, Select]),
    ("matrix.nullspace", Build, &["M N"], &[Home, Select]),
    ("matrix.adjugate", Build, &["M A"], &[Home, Select]),
    // P also plots from Plot mode, as in the plot window.
    ("plot.add", App, &["P"], &[Home, Select, Plot]),
    ("entry.reevaluate", App, &["R"], &[Home]),
    ("entry.delete", App, &["Delete"], &[Home]),
    ("entry.edit", App, &["F2"], &[Home]),
    ("entry.move_up", App, &["Alt+Up"], &[Home]),
    ("entry.move_down", App, &["Alt+Down"], &[Home]),
    ("entry.copy", App, &["Ctrl+C"], &[Home, Select]),
    ("entry.copy_latex", App, &[], &[Home, Select]),
    ("nav.prev", App, &["Up"], &[Home]),
    ("nav.next", App, &["Down"], &[Home]),
    ("nav.first", App, &["Home"], &[Home]),
    ("nav.last", App, &["End"], &[Home]),
    // ← from the entry starts the selection too.
    ("select.start", App, &["Right", "Left"], &[Home]),
    ("entry.activate", App, &["Enter"], &[Home]),
    ("link.next", App, &["Tab"], &[Home]),
    ("link.prev", App, &["Shift+Tab"], &[Home]),
    ("select.prev", App, &["Left"], &[Select]),
    ("select.next", App, &["Right"], &[Select]),
    ("select.parent", App, &["Up"], &[Select]),
    ("select.child", App, &["Down"], &[Select]),
    ("select.first", App, &["Home"], &[Select]),
    ("select.last", App, &["End"], &[Select]),
    ("select.whole", App, &["Space"], &[Select]),
    ("select.exit", App, &["Esc"], &[Select]),
    ("session.new", App, &["Ctrl+N"], &[Home, Select, Plot]),
    ("session.open", App, &["Ctrl+O"], &[Home, Select, Plot]),
    ("session.save", App, &["Ctrl+S"], &[Home, Select, Plot]),
    ("edit.undo", App, &["Ctrl+Z"], &[Home, Select, Plot]),
    ("edit.redo", App, &["Ctrl+Y"], &[Home, Select, Plot]),
    ("palette.open", App, &["Ctrl+P"], &[Home, Select, Plot]),
    ("menu.open", App, &["F10"], &[Home, Select, Demo]),
    // F1 also works in Plot; `?` too, as there it is unbound.
    ("help.context", App, &["F1"], &[Home, Select, Author, Plot]),
    ("help.keys", App, &["?"], &[Home, Select, Plot]),
    // The menu items' commands. Menu-only commands have no default key (P).
    ("session.open_recent", App, &[], &[Home, Select, Plot]),
    ("session.save_as", App, &[], &[Home, Select, Plot]),
    ("export.latex", App, &[], &[Home, Select, Plot]),
    ("export.plot", App, &[], &[Home, Select, Plot]),
    ("export.view", App, &[], &[Home, Select, Plot]),
    ("app.preferences", App, &[], &[Home, Select, Plot]),
    ("app.reset_preferences", App, &[], &[Home, Select, Plot]),
    ("app.quit", App, &["Ctrl+Q"], &[Home, Select, Plot]),
    ("entry.copy_text", App, &[], &[Home, Select]),
    ("entry.copy_mathml", App, &[], &[Home, Select]),
    ("entry.copy_starmath", App, &[], &[Home, Select]),
    ("session.copy_text", App, &[], &[Home, Select, Plot]),
    ("plot.copy_image", App, &[], &[Home, Select, Plot]),
    // F6 toggles the pane; the location switch has no key.
    ("view.plot_pane", App, &["F6"], &[Home, Select, Plot]),
    ("view.plot_pane_location", App, &[], &[Home, Select, Plot]),
    ("view.zoom_in", App, &[], &[Home, Select, Plot]),
    ("view.zoom_out", App, &[], &[Home, Select, Plot]),
    ("view.theme", App, &[], &[Home, Select, Plot]),
    ("plot.options", App, &["O"], &[Home, Select, Plot]),
    ("plot.clear", App, &[], &[Home, Select, Plot]),
    ("session.input_mode", App, &[], &[Home, Select]),
    ("session.multiplication", App, &[], &[Home, Select]),
    ("session.domain", App, &[], &[Home, Select]),
    ("session.angles", App, &[], &[Home, Select]),
    ("session.precision", App, &[], &[Home, Select]),
    ("session.radix", App, &[], &[Home, Select]),
    ("declare.variable", App, &["D V"], &[Home, Select]),
    ("declare.function", App, &["D F"], &[Home, Select]),
    ("declare.vector", App, &["D R"], &[Home, Select]),
    ("declare.matrix", App, &["D M"], &[Home, Select]),
    ("help.syntax", App, &[], &[Home, Select, Plot]),
    ("help.functions", App, &[], &[Home, Select, Plot]),
    ("help.library", App, &[], &[Home, Select, Plot]),
    ("help.about", App, &[], &[Home, Select]),
    // The demo playback commands: Help ▸ Demos starts a demo (a submenu value, not a
    // command); the playback owns the Demo mode's keys. The panel is a choice row: Tab moves
    // the selection, Enter activates the selected control, and N, A, S (Esc) select and
    // activate their control directly.
    ("demo.enter", App, &["Enter", "Space"], &[Demo]),
    ("demo.next", App, &["N"], &[Demo]),
    ("demo.all", App, &["A"], &[Demo]),
    ("demo.escape", App, &["Esc", "S"], &[Demo]),
    ("demo.focus_next", App, &["Tab"], &[Demo]),
    ("demo.focus_prev", App, &["Shift+Tab"], &[Demo]),
    // Esc in the menu bar closes it.
    ("menu.close", App, &["Esc"], &[Menu]),
    ("palette.next", App, &["Down"], &[Palette]),
    ("palette.prev", App, &["Up"], &[Palette]),
    ("palette.run", App, &["Enter"], &[Palette]),
    ("palette.close", App, &["Esc"], &[Palette]),
    // The help pane: Esc or F1 closes it, the arrows and PgUp/PgDn
    // scroll it.
    ("help.close", App, &["Esc", "F1"], &[Help]),
    ("help.line_up", App, &["Up"], &[Help]),
    ("help.line_down", App, &["Down"], &[Help]),
    ("help.page_up", App, &["PageUp"], &[Help]),
    ("help.page_down", App, &["PageDown"], &[Help]),
    // Plot mode.
    ("plot.exit", App, &["Esc"], &[Plot]),
    ("plot.cross_left", App, &["Left"], &[Plot]),
    ("plot.cross_right", App, &["Right"], &[Plot]),
    ("plot.cross_up", App, &["Up"], &[Plot]),
    ("plot.cross_down", App, &["Down"], &[Plot]),
    ("plot.cross_left_far", App, &["Shift+Left"], &[Plot]),
    ("plot.cross_right_far", App, &["Shift+Right"], &[Plot]),
    ("plot.cross_up_far", App, &["Shift+Up"], &[Plot]),
    ("plot.cross_down_far", App, &["Shift+Down"], &[Plot]),
    ("plot.zoom_in", App, &["F9", "+"], &[Plot]),
    ("plot.zoom_out", App, &["F10", "-"], &[Plot]),
    ("plot.zoom_in_y", App, &["F7"], &[Plot]),
    ("plot.zoom_out_y", App, &["F8"], &[Plot]),
    ("plot.zoom_in_x", App, &["Shift+F7"], &[Plot]),
    ("plot.zoom_out_x", App, &["Shift+F8"], &[Plot]),
    ("plot.center", App, &["C"], &[Plot]),
    ("plot.reset", App, &["R"], &[Plot]),
    ("plot.trace", App, &["F3", "T"], &[Plot]),
    ("plot.next_curve", App, &["Tab"], &[Plot]),
    ("plot.delete_curve", App, &["Delete"], &[Plot]),
];

#[test]
fn the_registry_holds_exactly_the_command_table() {
    let ids: BTreeSet<String> = registry()
        .iter()
        .map(|c| c.id.as_str().to_string())
        .collect();
    let expected: BTreeSet<String> = TABLE.iter().map(|(id, ..)| id.to_string()).collect();
    assert_eq!(ids, expected);
}

#[test]
fn ids_are_unique() {
    let ids: Vec<&str> = TABLE.iter().map(|(id, ..)| *id).collect();
    let registry = registry();
    let all: Vec<&str> = registry.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(all.len(), ids.len(), "duplicate ids: {all:?}");
}

#[test]
fn every_command_has_its_kind_keys_and_modes() {
    for (id, kind, keys, modes) in TABLE {
        let c = spec(id);
        assert_eq!(c.kind, *kind, "{id} kind");
        assert_eq!(c.default_keys, *keys, "{id} keys");
        assert_eq!(c.modes, *modes, "{id} modes");
    }
}

#[test]
fn every_command_has_a_name_and_a_description() {
    for c in registry().iter() {
        assert!(!c.name.is_empty(), "{:?}", c.id);
        assert!(!c.description.is_empty(), "{:?}", c.id);
    }
}

// ---------------------------------------------------------------- keys

/// Every default key sequence, split into its chords, per mode.
fn sequences_by_mode() -> BTreeMap<Mode, Vec<(Vec<String>, String)>> {
    let mut map: BTreeMap<Mode, Vec<(Vec<String>, String)>> = BTreeMap::new();
    for c in registry().iter() {
        for mode in &c.modes {
            for keys in &c.default_keys {
                let chords = keys.split(' ').map(str::to_string).collect();
                map.entry(*mode)
                    .or_default()
                    .push((chords, c.id.as_str().to_string()));
            }
        }
    }
    map
}

#[test]
fn default_key_sequences_are_unique_per_mode() {
    for (mode, seqs) in sequences_by_mode() {
        let mut seen = BTreeMap::new();
        for (chords, id) in seqs {
            if let Some(other) = seen.insert(chords.clone(), id.clone()) {
                panic!("{mode:?}: {chords:?} is both {other} and {id}");
            }
        }
    }
}

#[test]
fn no_default_sequence_is_a_prefix_of_another_in_the_same_mode() {
    // `S` is Simplify and `C S` is Sum: a prefix gives each letter a fresh namespace, so `C`
    // alone must not be a command.
    for (mode, seqs) in sequences_by_mode() {
        for (a, id_a) in &seqs {
            for (b, id_b) in &seqs {
                if a.len() < b.len() && b.starts_with(a) {
                    panic!("{mode:?}: {id_a} {a:?} is a prefix of {id_b} {b:?}");
                }
            }
        }
    }
}

// ---------------------------------------------------------------- names and menus

#[test]
fn display_names_are_the_status_line_names() {
    let r = registry();
    for (id, name) in [
        ("algebra.simplify", "Simplify"),
        ("algebra.expand", "Expand"),
        ("algebra.factor", "Factor"),
        ("algebra.solve", "Solve"),
        ("algebra.solve_general", "General solve"),
        ("algebra.substitute", "Substitute"),
        ("algebra.approximate", "Approximate"),
        ("algebra.check", "Check"),
        ("calculus.diff", "Differentiate"),
        ("calculus.integrate", "Integrate"),
        ("calculus.limit", "Limit"),
        ("calculus.taylor", "Taylor"),
        ("calculus.sum", "Sum"),
        ("calculus.product", "Product"),
        ("matrix.det", "Determinant"),
        ("matrix.inverse", "Inverse"),
        ("matrix.transpose", "Transpose"),
        ("matrix.eigen", "Eigenvalues"),
        ("matrix.eigenvectors", "Eigenvectors"),
        ("matrix.rref", "Row reduce"),
        ("matrix.rank", "Rank"),
        ("matrix.nullspace", "Null space"),
        ("matrix.adjugate", "Adjugate"),
    ] {
        assert_eq!(r.display_name(id), name, "{id}");
        assert_eq!(spec(id).name, name, "{id}");
    }
}

#[test]
fn an_unknown_id_displays_as_itself() {
    assert_eq!(registry().display_name("no.such"), "no.such");
}

#[test]
fn get_finds_nothing_for_an_unknown_id() {
    assert!(registry().get("no.such").is_none());
}

#[test]
fn every_math_command_has_a_menu_item_under_its_group() {
    // Algebra, Calculus and Matrix menus; the item's label matches the menu's.
    for c in registry().iter().filter(|c| c.kind != App) {
        let id = c.id.as_str();
        let group = match id.split('.').next() {
            Some("algebra") => "Algebra/",
            Some("calculus") => "Calculus/",
            Some("matrix") => "Matrix/",
            other => panic!("{id}: unexpected group {other:?}"),
        };
        let menu = c.menu.as_deref().unwrap_or_else(|| panic!("{id}: no menu"));
        assert!(menu.starts_with(group), "{id}: {menu}");
    }
}

// ---------------------------------------------------------------- applicability

#[test]
fn commands_say_what_they_apply_to() {
    use Applicability::*;
    for (id, applies) in [
        ("algebra.simplify", NeedsExpression),
        ("algebra.solve", NeedsExpression),
        ("algebra.solve_general", NeedsExpression),
        ("algebra.check", NeedsRelation),
        ("calculus.diff", NeedsExpression),
        ("matrix.det", NeedsExpression),
        ("entry.delete", NeedsEntry),
        ("entry.edit", NeedsComment),
        ("entry.activate", NeedsEntry),
        ("link.next", NeedsComment),
        ("link.prev", NeedsComment),
        ("entry.copy", NeedsEntry),
        ("entry.copy_text", NeedsEntry),
        ("entry.copy_latex", NeedsEntry),
        ("entry.copy_mathml", NeedsFormula),
        ("entry.copy_starmath", NeedsFormula),
        ("entry.move_up", NeedsEntry),
        ("entry.move_down", NeedsEntry),
        ("entry.reevaluate", NeedsExpression),
        ("author.start", Always),
        ("nav.next", Always),
        ("edit.undo", Always),
    ] {
        assert_eq!(spec(id).applies_to, applies, "{id}");
    }
}

// ---------------------------------------------------------------- arguments

fn option(label: &str, letter: char, needs: Option<Capability>) -> ChoiceOption {
    ChoiceOption {
        label: label.to_string(),
        letter,
        needs,
    }
}

/// `(name, label, kind)` of every argument of `id`.
fn args(id: &str) -> Vec<(String, String, ArgKind)> {
    spec(id)
        .args
        .into_iter()
        .map(|a| (a.name, a.label, a.kind))
        .collect()
}

fn arg(name: &str, label: &str, kind: ArgKind) -> (String, String, ArgKind) {
    (name.to_string(), label.to_string(), kind)
}

fn expr_default(value: Option<Expr>) -> ArgKind {
    ArgKind::Expr { default: value }
}

#[test]
fn simplify_offers_trigonometry_logarithm_and_branch() {
    // Defaults Auto, Auto, Principal.
    let modes = |t: fn(u8) -> Capability| {
        vec![
            option("Auto", 'a', Some(t(0))),
            option("Collect", 'c', Some(t(1))),
            option("Expand", 'e', Some(t(2))),
        ]
    };
    let trig =
        |i| Capability::Trig([TrigMode::Auto, TrigMode::Collect, TrigMode::Expand][i as usize]);
    let log = |i| Capability::Log([LogMode::Auto, LogMode::Collect, LogMode::Expand][i as usize]);
    assert_eq!(
        args("algebra.simplify"),
        vec![
            arg(
                "trig",
                "Trigonometry",
                ArgKind::Choice {
                    options: modes(trig),
                    default: "Auto".into()
                }
            ),
            arg(
                "log",
                "Logarithm",
                ArgKind::Choice {
                    options: modes(log),
                    default: "Auto".into()
                }
            ),
            arg(
                "branch",
                "Branch",
                ArgKind::Choice {
                    options: vec![
                        option(
                            "Principal",
                            'p',
                            Some(Capability::Branch(Branch::Principal))
                        ),
                        option("Real", 'r', Some(Capability::Branch(Branch::Real))),
                        option("Any", 'a', Some(Capability::Branch(Branch::Any))),
                    ],
                    default: "Principal".into()
                }
            ),
        ]
    );
}

fn factor_options() -> Vec<ChoiceOption> {
    use FactorAmount::*;
    vec![
        option("Trivial", 't', Some(Capability::Factor(Trivial))),
        option("Squarefree", 's', Some(Capability::Factor(Squarefree))),
        option("Rational", 'r', Some(Capability::Factor(Rational))),
        option("raDical", 'd', Some(Capability::Factor(Radical))),
        option("Complex", 'c', Some(Capability::Factor(Complex))),
    ]
}

#[test]
fn factor_offers_five_amounts_and_variables() {
    // The amounts and letters, default Rational.
    assert_eq!(
        args("algebra.factor"),
        vec![
            arg(
                "amount",
                "Amount",
                ArgKind::Choice {
                    options: factor_options(),
                    default: "Rational".into()
                }
            ),
            arg("vars", "Variables", ArgKind::Vars),
        ]
    );
}

#[test]
fn expand_and_solve_ask_variables_only() {
    for id in ["algebra.expand", "algebra.solve"] {
        assert_eq!(
            args(id),
            vec![arg("vars", "Variables", ArgKind::Vars)],
            "{id}"
        );
    }
}

#[test]
fn general_solve_asks_a_variable_and_defaults_to_blank_limits() {
    assert_eq!(
        args("algebra.solve_general"),
        vec![
            arg("var", "Variable", ArgKind::Var),
            arg("lower", "Lower limit", expr_default(None)),
            arg("upper", "Upper limit", expr_default(None)),
        ]
    );
}

#[test]
fn approximate_asks_digits_default_6() {
    assert_eq!(
        args("algebra.approximate"),
        vec![arg(
            "digits",
            "Digits",
            ArgKind::Int {
                default: 6,
                min: 1,
                max: 100
            }
        )]
    );
}

#[test]
fn substitute_asks_bindings() {
    // Its fields depend on the target (one per variable, or one for a part); its form builds
    // them from this one argument.
    assert_eq!(
        args("algebra.substitute"),
        vec![arg("bindings", "Values", ArgKind::Bindings)]
    );
}

#[test]
fn check_and_matrix_commands_have_no_fixed_arguments() {
    for id in [
        "algebra.check",
        "matrix.det",
        "matrix.inverse",
        "matrix.transpose",
        "matrix.eigen",
        "matrix.eigenvectors",
        "matrix.rref",
        "matrix.rank",
        "matrix.nullspace",
        "matrix.adjugate",
    ] {
        assert!(args(id).is_empty(), "{id}");
    }
}

#[test]
fn differentiate_asks_variable_and_order_1() {
    assert_eq!(
        args("calculus.diff"),
        vec![
            arg("var", "Variable", ArgKind::Var),
            arg(
                "order",
                "Order",
                ArgKind::Int {
                    default: 1,
                    min: 1,
                    max: 100
                }
            ),
        ]
    );
}

#[test]
fn integrate_defaults_to_blank_bounds() {
    // An indefinite integral.
    assert_eq!(
        args("calculus.integrate"),
        vec![
            arg("var", "Variable", ArgKind::Var),
            arg("lower", "Lower limit", expr_default(None)),
            arg("upper", "Upper limit", expr_default(None)),
        ]
    );
}

#[test]
fn limit_defaults_to_point_0_from_both_sides() {
    assert_eq!(
        args("calculus.limit"),
        vec![
            arg("var", "Variable", ArgKind::Var),
            arg("point", "Point", expr_default(Some(int(0)))),
            arg(
                "direction",
                "Direction",
                ArgKind::Choice {
                    options: vec![
                        option("Both", 'b', None),
                        option("Left", 'l', None),
                        option("Right", 'r', None),
                    ],
                    default: "Both".into()
                }
            ),
        ]
    );
}

#[test]
fn taylor_defaults_to_point_0_degree_5() {
    assert_eq!(
        args("calculus.taylor"),
        vec![
            arg("var", "Variable", ArgKind::Var),
            arg("point", "Point", expr_default(Some(int(0)))),
            arg(
                "degree",
                "Degree",
                ArgKind::Int {
                    default: 5,
                    min: 0,
                    max: 100
                }
            ),
        ]
    );
}

#[test]
fn sum_and_product_default_to_1_through_n() {
    for id in ["calculus.sum", "calculus.product"] {
        assert_eq!(
            args(id),
            vec![
                arg("var", "Variable", ArgKind::Var),
                arg("lower", "Lower limit", expr_default(Some(int(1)))),
                arg("upper", "Upper limit", expr_default(Some(sym("n")))),
            ],
            "{id}"
        );
    }
}

#[test]
fn every_choice_default_is_one_of_its_options() {
    for c in registry().iter() {
        for a in &c.args {
            if let ArgKind::Choice { options, default } = &a.kind {
                assert!(
                    options.iter().any(|o| &o.label == default),
                    "{:?} {}",
                    c.id,
                    a.name
                );
                let letters: BTreeSet<char> = options.iter().map(|o| o.letter).collect();
                assert_eq!(
                    letters.len(),
                    options.len(),
                    "{:?} {}: letters",
                    c.id,
                    a.name
                );
            }
        }
    }
}

// ---------------------------------------------------------------- capabilities

fn without(caps: &[Capability]) -> Capabilities {
    let mut all = Capabilities::all();
    for c in caps {
        all.0.remove(c);
    }
    all
}

fn choice(registry: &Registry, id: &str, name: &str) -> (Vec<String>, String) {
    let spec = registry
        .get(id)
        .unwrap_or_else(|| panic!("no command {id}"));
    let a = spec.args.iter().find(|a| a.name == name).expect("argument");
    match &a.kind {
        ArgKind::Choice { options, default } => (
            options.iter().map(|o| o.label.clone()).collect(),
            default.clone(),
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn with_every_capability_nothing_is_left_out() {
    assert_eq!(registry().restricted_to(&Capabilities::all()), registry());
}

#[test]
fn an_unsupported_option_is_not_offered() {
    // Radical and Complex are not offered if the engine cannot.
    let r = registry().restricted_to(&without(&[
        Capability::Factor(FactorAmount::Radical),
        Capability::Factor(FactorAmount::Complex),
    ]));
    assert_eq!(
        choice(&r, "algebra.factor", "amount"),
        (
            vec!["Trivial".into(), "Squarefree".into(), "Rational".into()],
            "Rational".into()
        )
    );
}

#[test]
fn an_unsupported_default_falls_back_to_the_first_option_offered() {
    let r = registry().restricted_to(&without(&[Capability::Branch(Branch::Principal)]));
    assert_eq!(
        choice(&r, "algebra.simplify", "branch"),
        (vec!["Real".into(), "Any".into()], "Real".into())
    );
}

#[test]
fn options_that_need_nothing_are_always_offered() {
    let r = registry().restricted_to(&Capabilities::default());
    assert_eq!(choice(&r, "calculus.limit", "direction").0.len(), 3);
}

// ---------------------------------------------------------------- serde

#[test]
fn every_command_round_trips_through_json() {
    // Commands are plain serializable data.
    for c in registry().iter() {
        let json = serde_json::to_string(c).expect("serialize");
        let back: CommandSpec = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(&back, c);
    }
}

// ---------------------------------------------------------------- default variable

fn preferred(text: &str) -> Option<String> {
    preferred_variable(&typed(text)).map(|n: Name| n.as_str().to_string())
}

#[test]
fn the_default_variable_prefers_x_then_y_then_z() {
    for (text, var) in [
        ("y^2*x^3", "x"),
        ("a*x", "x"),
        ("w*x", "x"),
        ("x*z", "x"),
        ("y*x", "x"),
        ("y*z", "y"),
        ("w*y", "y"),
        ("b*y", "y"),
        ("b*z", "z"),
        ("n*z", "z"),
        ("z*b^2", "z"),
    ] {
        assert_eq!(preferred(text).as_deref(), Some(var), "{text}");
    }
}

#[test]
fn without_x_y_or_z_the_default_variable_is_the_first_alphabetically() {
    for (text, var) in [
        ("a*b", "a"),
        ("b*c", "b"),
        ("a*t", "a"),
        ("t*u", "t"),
        ("k*n", "k"),
    ] {
        assert_eq!(preferred(text).as_deref(), Some(var), "{text}");
    }
}

#[test]
fn a_bound_variable_is_never_the_default() {
    assert_eq!(preferred("int(x, x) + b").as_deref(), Some("b"));
}

#[test]
fn constants_and_numbers_have_no_default_variable() {
    assert_eq!(preferred("2*pi + e"), None);
}
