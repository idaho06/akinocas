//! The menu bar's data: the registry gives the menus in bar order, each item with its command;
//! commands not available yet are greyed — one flag that `update()`, the
//! menus and the palette all read; the Session submenus list each setting's values; `menu.open`
//! and `menu.close` enter and leave Menu mode, back to where it was opened from.

use acas_commands::{
    Action, AppState, Catalog, CommandId, CopyFormat, Effect, Lang, Library, MenuValue, Mode,
    Registry, Setting, update,
};
use acas_expr::Path;
use acas_expr::parser::{ImplicitMul, InputMode, parse};
use acas_session::{AngleUnit, Domain, Provenance};

fn registry() -> Registry {
    Registry::builtin()
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::Run(CommandId::new(id)))
}

fn with_entry(text: &str) -> AppState {
    let mut state = AppState::new();
    let expr = parse(text, &state.session.parse_context()).expect("parses");
    let id = state
        .session
        .append(expr, Some(text.to_string()), Provenance::Authored);
    state.highlight = Some(id);
    state
}

// ---------------------------------------------------------------- the menus

/// The expected menus, item by item: (menu, [(label, command)]). Algebra gains Check; the
/// Matrix item reads `Eigenvalues` (its form has no field).
const MENUS: &[(&str, &[(&str, &str)])] = &[
    (
        "File",
        &[
            ("New", "session.new"),
            ("Open…", "session.open"),
            ("Open recent", "session.open_recent"),
            ("Save", "session.save"),
            ("Save as…", "session.save_as"),
            ("Export LaTeX…", "export.latex"),
            ("Export plot as SVG/PNG…", "export.plot"),
            ("Export view as PNG…", "export.view"),
            ("Preferences…", "app.preferences"),
            ("Reset preferences", "app.reset_preferences"),
            ("Quit", "app.quit"),
        ],
    ),
    (
        "Edit",
        &[
            ("Undo", "edit.undo"),
            ("Redo", "edit.redo"),
            ("Copy entry as LaTeX", "entry.copy"),
            ("Copy as", ""),
            ("Copy session as text", "session.copy_text"),
            ("Copy plot as image", "plot.copy_image"),
            ("Edit comment", "entry.edit"),
            ("Delete entry", "entry.delete"),
            ("Move entry up", "entry.move_up"),
            ("Move entry down", "entry.move_down"),
            ("Insert entry into author line", "author.insert_entry"),
            // The menu offers the way into the author line too.
            ("Author expression", "author.start"),
        ],
    ),
    (
        "View",
        &[
            ("Show/hide plot pane", "view.plot_pane"),
            ("Plot pane location", "view.plot_pane_location"),
            ("Zoom math in", "view.zoom_in"),
            ("Zoom math out", "view.zoom_out"),
            ("Theme", "view.theme"),
        ],
    ),
    (
        "Algebra",
        &[
            ("Simplify", "algebra.simplify"),
            ("Expand", "algebra.expand"),
            ("Factor", "algebra.factor"),
            ("Solve…", "algebra.solve"),
            ("General solve…", "algebra.solve_general"),
            ("Substitute…", "algebra.substitute"),
            ("Approximate…", "algebra.approximate"),
            ("Check", "algebra.check"),
        ],
    ),
    (
        "Calculus",
        &[
            ("Differentiate…", "calculus.diff"),
            ("Integrate…", "calculus.integrate"),
            ("Limit…", "calculus.limit"),
            ("Taylor…", "calculus.taylor"),
            ("Sum…", "calculus.sum"),
            ("Product…", "calculus.product"),
        ],
    ),
    (
        "Matrix",
        &[
            ("Determinant", "matrix.det"),
            ("Inverse", "matrix.inverse"),
            ("Transpose", "matrix.transpose"),
            ("Eigenvalues", "matrix.eigen"),
            ("Eigenvectors", "matrix.eigenvectors"),
            ("Row reduce", "matrix.rref"),
            ("Rank", "matrix.rank"),
            ("Null space", "matrix.nullspace"),
            ("Adjugate", "matrix.adjugate"),
        ],
    ),
    (
        "Declare",
        &[
            ("Variable…", "declare.variable"),
            ("Function…", "declare.function"),
            ("Vector…", "declare.vector"),
            ("Matrix…", "declare.matrix"),
        ],
    ),
    (
        "Plot",
        &[
            ("Plot selection", "plot.add"),
            ("Plot options…", "plot.options"),
            ("Clear plot", "plot.clear"),
        ],
    ),
    (
        "Session",
        &[
            ("Input mode", "session.input_mode"),
            ("Implicit multiplication", "session.multiplication"),
            ("Domain", "session.domain"),
            ("Angles", "session.angles"),
            ("Precision…", "session.precision"),
            ("Radix…", "session.radix"),
        ],
    ),
    (
        "Library",
        &[
            ("Geometry", ""),
            ("Calculus", ""),
            ("Differential equations", ""),
            ("Vectors", ""),
            ("Statistics", ""),
            ("Physics", ""),
            ("Numbers and finance", ""),
        ],
    ),
    (
        "Help",
        &[
            ("Demos", ""),
            ("Key reference", "help.keys"),
            ("Input syntax", "help.syntax"),
            ("Functions", "help.functions"),
            ("Library", "help.library"),
            ("About", "help.about"),
        ],
    ),
];

#[test]
fn the_menus_are_interaction_section_4_in_order() {
    let menus = registry().menus();
    let titles: Vec<&str> = menus.iter().map(|m| m.title.as_str()).collect();
    let expected: Vec<&str> = MENUS.iter().map(|(title, _)| *title).collect();
    assert_eq!(titles, expected);
    for (menu, (title, items)) in menus.iter().zip(MENUS) {
        let got: Vec<(&str, &str)> = menu
            .items
            .iter()
            .map(|i| (i.label.as_str(), i.command.as_str()))
            .collect();
        assert_eq!(got, *items, "{title}");
    }
}

#[test]
fn every_menu_item_s_command_is_registered() {
    let registry = registry();
    for menu in registry.menus() {
        for item in &menu.items {
            // A pure submenu parent — Help ▸ Demos, a Library area — has no command of its own.
            if item.command.as_str().is_empty() {
                assert!(!item.values.is_empty(), "{}", item.label);
                for (_, value) in &item.values {
                    if let MenuValue::Command(id) = value {
                        assert!(registry.get(id).is_some(), "{id}");
                    }
                }
                continue;
            }
            assert!(
                registry.get(item.command.as_str()).is_some(),
                "{}",
                item.command
            );
        }
    }
}

#[test]
fn a_command_s_menu_path_is_its_menu_and_label() {
    let registry = registry();
    for menu in registry.menus() {
        for item in &menu.items {
            // Copy entry's label also names the preferred format.
            if item.command.as_str().is_empty() || item.command.as_str() == "entry.copy" {
                continue;
            }
            let spec = registry.get(item.command.as_str()).expect("registered");
            assert_eq!(
                spec.menu.as_deref(),
                Some(format!("{}/{}", menu.title, item.label).as_str()),
                "{}",
                item.command
            );
        }
    }
}

#[test]
fn the_session_submenus_list_each_setting_s_values() {
    let menus = registry().menus();
    let session = menus
        .iter()
        .find(|m| m.title == "Session")
        .expect("Session");
    let values = |command: &str| -> Vec<(String, Setting)> {
        session
            .items
            .iter()
            .find(|i| i.command.as_str() == command)
            .expect("an item")
            .values
            .iter()
            .map(|(label, value)| {
                let MenuValue::Setting(setting) = value else {
                    panic!("a setting value");
                };
                (label.clone(), *setting)
            })
            .collect()
    };
    assert_eq!(
        values("session.input_mode"),
        [
            (
                "Character".to_string(),
                Setting::InputMode(InputMode::Character)
            ),
            ("Word".to_string(), Setting::InputMode(InputMode::Word)),
        ]
    );
    assert_eq!(
        values("session.multiplication"),
        [
            (
                "Normal".to_string(),
                Setting::Multiplication(ImplicitMul::Normal)
            ),
            (
                "Tight".to_string(),
                Setting::Multiplication(ImplicitMul::Tight)
            ),
        ]
    );
    assert_eq!(
        values("session.domain"),
        [
            ("Real".to_string(), Setting::Domain(Domain::Real)),
            ("Complex".to_string(), Setting::Domain(Domain::Complex)),
        ]
    );
    assert_eq!(
        values("session.angles"),
        [
            ("Radians".to_string(), Setting::Angles(AngleUnit::Radian)),
            ("Degrees".to_string(), Setting::Angles(AngleUnit::Degree)),
        ]
    );
    // The Declare menu's items list no values.
    let declare = menus
        .iter()
        .find(|m| m.title == "Declare")
        .expect("Declare");
    assert!(declare.items.iter().all(|item| item.values.is_empty()));
}

#[test]
fn only_the_settings_the_demos_and_the_library_have_values() {
    for menu in registry().menus() {
        for item in &menu.items {
            let setting = matches!(
                item.command.as_str(),
                "session.input_mode"
                    | "session.multiplication"
                    | "session.domain"
                    | "session.angles"
            );
            // The pure submenu parents — Help ▸ Demos and the Library's areas — carry the
            // empty command id.
            let parent = item.command.as_str().is_empty();
            let demos = parent && menu.title == "Help";
            let library = parent && menu.title == "Library";
            let copy_as = parent && menu.title == "Edit";
            if copy_as {
                assert!(
                    item.values
                        .iter()
                        .all(|(_, value)| matches!(value, MenuValue::Command(_))),
                    "{}",
                    item.label
                );
            }
            assert_eq!(!item.values.is_empty(), setting || parent, "{}", item.label);
            if library {
                assert!(
                    item.values
                        .iter()
                        .all(|(_, value)| matches!(value, MenuValue::Library(_))),
                    "{}",
                    item.label
                );
            }
            if setting {
                assert!(
                    item.values
                        .iter()
                        .all(|(_, value)| matches!(value, MenuValue::Setting(_))),
                    "{}",
                    item.label
                );
            }
            if demos {
                assert!(
                    item.values
                        .iter()
                        .all(|(_, value)| matches!(value, MenuValue::Demo(_))),
                    "{}",
                    item.label
                );
            }
        }
    }
}

#[test]
fn the_copy_as_submenu_lists_the_four_formats() {
    let registry = registry();
    let menus = registry.menus();
    let edit = menus.iter().find(|m| m.title == "Edit").expect("Edit");
    let item = edit
        .items
        .iter()
        .find(|i| i.label == "Copy as")
        .expect("Copy as");
    let listed: Vec<(&str, MenuValue)> = item
        .values
        .iter()
        .map(|(label, value)| (label.as_str(), *value))
        .collect();
    assert_eq!(
        listed,
        [
            ("LaTeX", MenuValue::Command("entry.copy_latex")),
            ("Text", MenuValue::Command("entry.copy_text")),
            ("MathML", MenuValue::Command("entry.copy_mathml")),
            (
                "LibreOffice formula",
                MenuValue::Command("entry.copy_starmath")
            ),
        ]
    );
    for (label, value) in listed {
        let MenuValue::Command(id) = value else {
            panic!("a command value");
        };
        assert_eq!(value.action(), Action::Run(CommandId::new(id)));
        let spec = registry.get(id).expect("registered");
        assert_eq!(
            spec.menu.as_deref(),
            Some(format!("Edit/Copy as/{label}").as_str())
        );
    }
}

#[test]
fn copy_entry_s_label_names_the_preferred_format() {
    let registry = registry();
    assert_eq!(
        registry.get("entry.copy").expect("registered").menu,
        Some("Edit/Copy entry".to_string())
    );
    let label = |registry: &Registry, format| {
        let menus = registry.menus_with(format);
        let item = menus
            .iter()
            .flat_map(|menu| &menu.items)
            .find(|item| item.command.as_str() == "entry.copy")
            .expect("Copy entry");
        (item.label.clone(), item.mnemonic)
    };
    let mut spanish = self::registry();
    spanish.set_lang(Lang::Es);
    for (format, english, translated) in [
        (CopyFormat::Latex, "LaTeX", "LaTeX"),
        (CopyFormat::MathMl, "MathML", "MathML"),
        (CopyFormat::Text, "text", "texto"),
        (
            CopyFormat::LibreOffice,
            "LibreOffice formula",
            "fórmula de LibreOffice",
        ),
    ] {
        assert_eq!(
            label(&registry, format),
            (format!("Copy entry as {english}"), 'c')
        );
        assert_eq!(
            label(&spanish, format).0,
            format!("Copiar entrada como {translated}")
        );
    }
}

#[test]
fn the_demos_submenu_lists_the_catalog() {
    let menus = registry().menus();
    let help = menus.iter().find(|m| m.title == "Help").expect("Help");
    let item = help
        .items
        .iter()
        .find(|i| i.label == "Demos")
        .expect("Demos");
    let listed: Vec<(&str, &str)> = item
        .values
        .iter()
        .map(|(label, value)| {
            let MenuValue::Demo(id) = value else {
                panic!("a demo value");
            };
            (label.as_str(), *id)
        })
        .collect();
    let catalog = Catalog::embedded().expect("the embedded catalog decodes");
    let expected: Vec<(&str, &str)> = catalog
        .demos()
        .iter()
        .map(|demo| (demo.title.as_str(), demo.id.as_str()))
        .collect();
    assert_eq!(
        listed, expected,
        "the submenu rows match the catalog's titles and ids"
    );
}

#[test]
fn the_library_menu_lists_the_catalog_by_area() {
    let menus = registry().menus();
    let menu = menus
        .iter()
        .find(|m| m.title == "Library")
        .expect("Library");
    let catalog = Library::embedded().expect("the embedded catalog decodes");
    let areas: Vec<&str> = menu.items.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(areas, catalog.areas());
    for item in &menu.items {
        let listed: Vec<(&str, &str)> = item
            .values
            .iter()
            .map(|(label, value)| {
                let MenuValue::Library(id) = value else {
                    panic!("a library value");
                };
                assert_eq!(value.action(), Action::LibraryLoad((*id).to_string()));
                (label.as_str(), *id)
            })
            .collect();
        let expected: Vec<(&str, &str)> = catalog
            .topics()
            .iter()
            .filter(|topic| topic.area == item.label)
            .map(|topic| (topic.title.as_str(), topic.id.as_str()))
            .collect();
        assert_eq!(listed, expected, "{}", item.label);
    }
}

// ---------------------------------------------------------------- availability

/// Commands greyed in the tests below via [`Registry::with_unavailable`]; the greying flag
/// itself stays in place for later features.
const LATER: &[&str] = &["algebra.check"];

fn later_registry() -> Registry {
    registry().with_unavailable(LATER)
}

#[test]
fn every_command_is_available_in_0_1_0() {
    assert!(registry().iter().all(|spec| spec.available));
}

#[test]
fn greyed_commands_are_not_available() {
    let registry = later_registry();
    for spec in registry.iter() {
        let id = spec.id.as_str();
        let later = LATER.contains(&id);
        assert_eq!(spec.available, !later, "{id}");
        assert_eq!(registry.is_available(id), !later, "{id}");
    }
}

#[test]
fn an_unknown_command_is_not_available() {
    assert!(!registry().is_available("no.such"));
}

#[test]
fn running_a_greyed_command_says_so() {
    let registry = later_registry();
    for id in LATER {
        let mut state = with_entry("x = 1");
        let name = registry.display_name(id).to_string();
        let effects = update(&mut state, &registry, Action::Run(CommandId::new(*id)));
        assert!(effects.is_empty(), "{id}");
        assert_eq!(
            state.status_text(&registry),
            format!("{name}: not available yet"),
            "{id}"
        );
    }
}

#[test]
fn restricting_every_option_away_leaves_no_stale_default() {
    // With no capabilities every option that needs one is left out; a choice left with no
    // option must not keep a default outside its options.
    let restricted = registry().restricted_to(&acas_engine::Capabilities::default());
    for spec in restricted.iter() {
        for arg in &spec.args {
            if let acas_commands::ArgKind::Choice { options, default } = &arg.kind {
                if options.is_empty() {
                    assert!(
                        default.is_empty(),
                        "{} {}: {default}",
                        spec.id.as_str(),
                        arg.name
                    );
                } else {
                    assert!(
                        options.iter().any(|o| o.label == *default),
                        "{} {}: {default}",
                        spec.id.as_str(),
                        arg.name
                    );
                }
            }
        }
    }
}

#[test]
fn restricting_the_registry_keeps_availability() {
    let caps = acas_engine::Capabilities::default();
    let restricted = later_registry().restricted_to(&caps);
    assert!(!restricted.is_available("algebra.check"));
    assert!(restricted.is_available("algebra.simplify"));
}

// ---------------------------------------------------------------- Menu mode

#[test]
fn menu_open_enters_menu_mode() {
    let mut state = with_entry("x");
    assert!(run(&mut state, "menu.open").is_empty());
    assert_eq!(state.mode, Mode::Menu);
    assert_eq!(state.return_mode, Mode::Home);
}

#[test]
fn menu_close_goes_back_home() {
    let mut state = with_entry("x");
    run(&mut state, "menu.open");
    run(&mut state, "menu.close");
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn a_menu_opened_from_select_returns_to_select_with_the_selection() {
    let mut state = with_entry("a+b");
    run(&mut state, "select.start");
    run(&mut state, "menu.open");
    assert_eq!(state.mode, Mode::Menu);
    run(&mut state, "menu.close");
    assert_eq!(state.mode, Mode::Select);
    assert_eq!(state.selection, Some(Path::root().child(0)));
}

#[test]
fn a_math_command_from_the_menu_opens_its_form_and_esc_goes_back_where_the_menu_was_opened() {
    // The app closes the menu, then runs the item's command: the form's return mode is the
    // mode the menu was opened from.
    let mut state = with_entry("a+b");
    run(&mut state, "select.start");
    run(&mut state, "menu.open");
    run(&mut state, "menu.close");
    run(&mut state, "algebra.factor");
    assert_eq!(state.mode, Mode::Form);
    run(&mut state, "form.cancel");
    assert_eq!(state.mode, Mode::Select);
}

// ------------------------------------------------------- nested overlay modes

/// A click on the menu bar (`Action::OpenMenu`, not gated by mode) while another overlay is
/// open: `F1` in Home, then the menu, `Esc`, `Esc`.
fn open_menu_by_click(state: &mut AppState) {
    let effects = update(state, &registry(), Action::OpenMenu);
    assert!(effects.is_empty(), "{effects:?}");
}

#[test]
fn a_menu_opened_from_help_returns_to_help_and_help_then_returns_home() {
    let mut state = with_entry("x");
    run(&mut state, "help.context");
    assert_eq!(state.mode, Mode::Help);
    assert_eq!(state.return_mode, Mode::Home);
    open_menu_by_click(&mut state);
    assert_eq!(state.mode, Mode::Menu);
    assert_eq!(state.return_mode, Mode::Help);
    run(&mut state, "menu.close");
    assert_eq!(state.mode, Mode::Help);
    assert_eq!(
        state.return_mode,
        Mode::Home,
        "the menu must not clobber Help's return"
    );
    run(&mut state, "help.close");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.help, None);
}

#[test]
fn a_menu_opened_from_the_palette_returns_to_the_palette() {
    let mut state = with_entry("x");
    run(&mut state, "palette.open");
    assert_eq!(state.mode, Mode::Palette);
    open_menu_by_click(&mut state);
    assert_eq!(state.mode, Mode::Menu);
    assert_eq!(state.return_mode, Mode::Palette);
    run(&mut state, "menu.close");
    assert_eq!(state.mode, Mode::Palette);
    assert_eq!(state.return_mode, Mode::Home);
    run(&mut state, "palette.close");
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn a_menu_opened_from_a_form_returns_to_the_form() {
    let mut state = with_entry("a+b");
    run(&mut state, "algebra.simplify");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(state.return_mode, Mode::Home);
    open_menu_by_click(&mut state);
    assert_eq!(state.mode, Mode::Menu);
    assert_eq!(state.return_mode, Mode::Form);
    run(&mut state, "menu.close");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(state.return_mode, Mode::Home);
    run(&mut state, "form.cancel");
    assert_eq!(state.mode, Mode::Home);
}

// ---------------------------------------------------------------- mnemonics

/// A menu's letter is its title's first; an item's is its command's own key letter when the
/// label has it (capitals: `soLve`, `sUbstitute`), else the label's first letter not
/// yet taken in that menu.
#[test]
fn menus_and_items_have_unique_mnemonics_from_their_labels() {
    let menus = registry().menus();
    let titles: Vec<char> = menus.iter().map(|m| m.mnemonic).collect();
    assert_eq!(
        titles,
        ['f', 'e', 'v', 'a', 'c', 'm', 'd', 'p', 's', 'l', 'h']
    );
    for menu in &menus {
        let mut seen = Vec::new();
        for item in &menu.items {
            assert!(
                item.label.to_lowercase().contains(item.mnemonic),
                "{}: {}",
                item.label,
                item.mnemonic
            );
            assert!(
                !seen.contains(&item.mnemonic),
                "{}: {}",
                menu.title,
                item.mnemonic
            );
            seen.push(item.mnemonic);
        }
    }
}

#[test]
fn item_mnemonics_follow_the_command_keys_then_the_label() {
    let menus = registry().menus();
    let letters = |title: &str| -> String {
        menus
            .iter()
            .find(|m| m.title == title)
            .expect("a menu")
            .items
            .iter()
            .map(|i| i.mnemonic)
            .collect()
    };
    assert_eq!(letters("Algebra"), "seflguxk");
    assert_eq!(letters("Calculus"), "diltsp");
    assert_eq!(letters("Matrix"), "ditevrkna");
    assert_eq!(letters("Declare"), "vfrm");
    assert_eq!(letters("Edit"), "urcopyedmvia");
    assert_eq!(letters("File"), "nopsaexrftq");
    // Plot pane location takes the free `p` after Show/hide's `s`.
    assert_eq!(letters("View"), "spzot");
    assert_eq!(letters("Session"), "imdapr");
    assert_eq!(letters("Help"), "dkifla");
}
