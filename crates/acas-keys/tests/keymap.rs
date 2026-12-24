//! The default key map built from the registry.

use acas_commands::{CommandId, Mode, Registry};
use acas_keys::{KeyChord, KeyMap, KeySeq, Lookup, repeats};

fn map() -> KeyMap {
    KeyMap::defaults(&Registry::builtin())
}

fn chords(text: &str) -> Vec<KeyChord> {
    KeySeq::parse(text).expect("parses").0
}

fn command(id: &str) -> Lookup {
    Lookup::Command(CommandId::new(id))
}

#[test]
fn every_default_key_of_the_registry_parses() {
    for c in Registry::builtin().iter() {
        for keys in &c.default_keys {
            assert!(KeySeq::parse(keys).is_ok(), "{:?}: {keys}", c.id);
        }
    }
}

#[test]
fn home_keys_run_their_commands() {
    let map = map();
    for (keys, id) in [
        ("S", "algebra.simplify"),
        ("L", "algebra.solve"),
        ("G", "algebra.solve_general"),
        ("X", "algebra.approximate"),
        ("K", "algebra.check"),
        ("C D", "calculus.diff"),
        ("C S", "calculus.sum"),
        ("M E", "matrix.eigen"),
        ("M V", "matrix.eigenvectors"),
        ("M K", "matrix.rank"),
        ("M N", "matrix.nullspace"),
        ("M A", "matrix.adjugate"),
        ("Up", "nav.prev"),
        ("F2", "entry.edit"),
        ("Tab", "link.next"),
        ("Shift+Tab", "link.prev"),
        ("Right", "select.start"),
        ("Left", "select.start"),
        ("Alt+Up", "entry.move_up"),
        ("Alt+Down", "entry.move_down"),
        ("Ctrl+S", "session.save"),
        ("?", "help.keys"),
        // F6 toggles the plot pane from Home and from the plot.
        ("F6", "view.plot_pane"),
    ] {
        assert_eq!(map.lookup(Mode::Home, &chords(keys)), command(id), "{keys}");
    }
    assert_eq!(
        map.lookup(Mode::Plot, &chords("F6")),
        command("view.plot_pane")
    );
}

#[test]
fn a_prefix_is_a_prefix_and_an_unbound_key_is_nothing() {
    let map = map();
    assert_eq!(map.lookup(Mode::Home, &chords("C")), Lookup::Prefix);
    assert_eq!(map.lookup(Mode::Home, &chords("M")), Lookup::Prefix);
    assert_eq!(map.lookup(Mode::Home, &chords("Q")), Lookup::None);
    assert_eq!(map.lookup(Mode::Home, &chords("C X")), Lookup::None);
    assert_eq!(map.lookup(Mode::Home, &[]), Lookup::None);
}

#[test]
fn the_same_key_means_different_commands_in_different_modes() {
    let map = map();
    assert_eq!(map.lookup(Mode::Home, &chords("Up")), command("nav.prev"));
    assert_eq!(
        map.lookup(Mode::Select, &chords("Up")),
        command("select.parent")
    );
    assert_eq!(
        map.lookup(Mode::Author, &chords("Enter")),
        command("author.accept")
    );
    assert_eq!(
        map.lookup(Mode::Home, &chords("Enter")),
        command("entry.activate")
    );
    assert_eq!(map.lookup(Mode::Author, &chords("S")), Lookup::None);
}

#[test]
fn a_is_author_start_in_home_and_select_but_text_in_author() {
    // `A` enters Author mode from Select too (to carry a selected part into the author
    // line); in Author mode it is unbound, so it types.
    let map = map();
    assert_eq!(
        map.lookup(Mode::Home, &chords("A")),
        command("author.start")
    );
    assert_eq!(
        map.lookup(Mode::Select, &chords("A")),
        command("author.start")
    );
    assert_eq!(map.lookup(Mode::Author, &chords("A")), Lookup::None);
}

#[test]
fn binds_says_whether_a_mode_has_a_command() {
    let map = map();
    assert!(map.binds(Mode::Home, "menu.open"));
    assert!(!map.binds(Mode::Author, "menu.open"));
}

#[test]
fn continuations_are_the_which_key_rows_of_a_prefix() {
    let rows: Vec<(String, Lookup)> = map()
        .continuations(Mode::Home, &chords("C"))
        .into_iter()
        .map(|(chord, lookup)| (chord.to_string(), lookup))
        .collect();
    assert_eq!(
        rows,
        [
            ("D".to_string(), command("calculus.diff")),
            ("I".to_string(), command("calculus.integrate")),
            ("L".to_string(), command("calculus.limit")),
            ("T".to_string(), command("calculus.taylor")),
            ("S".to_string(), command("calculus.sum")),
            ("P".to_string(), command("calculus.product")),
        ]
    );
}

#[test]
fn continuations_of_nothing_list_a_prefix_once() {
    let rows = map().continuations(Mode::Home, &[]);
    let c: Vec<_> = rows
        .iter()
        .filter(|(chord, _)| chord.to_string() == "C")
        .collect();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].1, Lookup::Prefix);
}

#[test]
fn bind_adds_a_binding() {
    let mut map = KeyMap::default();
    map.bind(
        Mode::Home,
        KeySeq::parse("G G").expect("parses"),
        CommandId::new("nav.first"),
    );
    assert_eq!(map.lookup(Mode::Home, &chords("G G")), command("nav.first"));
    assert_eq!(map.lookup(Mode::Home, &chords("G")), Lookup::Prefix);
}

#[test]
fn only_navigation_repeats() {
    for id in [
        "nav.prev",
        "nav.next",
        "nav.first",
        "nav.last",
        "select.prev",
        "select.next",
        "select.parent",
        "select.child",
        "select.first",
        "select.last",
    ] {
        assert!(repeats(id), "{id}");
    }
    for id in [
        "algebra.simplify",
        "author.start",
        "select.start",
        "select.exit",
        "edit.undo",
    ] {
        assert!(!repeats(id), "{id}");
    }
}

#[test]
fn the_plot_cross_and_zoom_repeat() {
    // A held arrow keeps moving the cross, a held zoom key keeps zooming.
    for id in [
        "plot.cross_left",
        "plot.cross_right",
        "plot.cross_up",
        "plot.cross_down",
        "plot.cross_left_far",
        "plot.zoom_in",
        "plot.zoom_out",
        "plot.zoom_in_x",
        "plot.zoom_out_y",
    ] {
        assert!(repeats(id), "{id}");
    }
    for id in [
        "plot.add",
        "plot.trace",
        "plot.center",
        "plot.reset",
        "plot.delete_curve",
        "plot.exit",
    ] {
        assert!(!repeats(id), "{id}");
    }
}

#[test]
fn keys_of_a_command_are_its_first_binding_in_the_mode() {
    // The key a menu item shows next to its label.
    let map = map();
    let keys = |id: &str| map.keys(Mode::Home, id).map(|seq| seq.to_string());
    assert_eq!(keys("algebra.simplify").as_deref(), Some("S"));
    assert_eq!(keys("calculus.diff").as_deref(), Some("C D"));
    assert_eq!(keys("app.quit").as_deref(), Some("Ctrl+Q"));
    assert_eq!(keys("view.plot_pane").as_deref(), Some("F6"));
    assert_eq!(
        keys("session.open_recent"),
        None,
        "a menu-only command has no key"
    );
    assert_eq!(keys("form.submit"), None, "not bound in Home");
}

#[test]
fn keys_follow_a_rebinding() {
    // The menus show the active key, not the registry's default.
    let mut map = KeyMap::default();
    map.bind(
        Mode::Home,
        KeySeq::parse("Ctrl+K").expect("parses"),
        CommandId::new("algebra.simplify"),
    );
    assert_eq!(
        map.keys(Mode::Home, "algebra.simplify")
            .map(|s| s.to_string()),
        Some("Ctrl+K".to_string())
    );
}

#[test]
fn palette_keys_work_in_palette_mode() {
    // Ctrl+P opens it from Home and Select; in it the arrows move, Enter runs, Esc closes.
    let map = map();
    assert_eq!(
        map.lookup(Mode::Home, &chords("Ctrl+P")),
        command("palette.open")
    );
    assert_eq!(
        map.lookup(Mode::Select, &chords("Ctrl+P")),
        command("palette.open")
    );
    for (keys, id) in [
        ("Up", "palette.prev"),
        ("Down", "palette.next"),
        ("Enter", "palette.run"),
        ("Esc", "palette.close"),
    ] {
        assert_eq!(
            map.lookup(Mode::Palette, &chords(keys)),
            command(id),
            "{keys}"
        );
    }
    assert_eq!(map.lookup(Mode::Palette, &chords("S")), Lookup::None);
}

#[test]
fn the_demo_keys_run_their_commands_in_demo_mode_only() {
    let map = map();
    for (keys, id) in [
        ("Enter", "demo.enter"),
        ("Space", "demo.enter"),
        ("N", "demo.next"),
        ("A", "demo.all"),
        ("Esc", "demo.escape"),
        ("S", "demo.escape"),
        ("Tab", "demo.focus_next"),
        ("Shift+Tab", "demo.focus_prev"),
    ] {
        assert_eq!(map.lookup(Mode::Demo, &chords(keys)), command(id), "{keys}");
    }
    // The base modes keep their own meanings for the same keys.
    assert_eq!(
        map.lookup(Mode::Home, &chords("Enter")),
        command("entry.activate")
    );
    assert_eq!(
        map.lookup(Mode::Home, &chords("A")),
        command("author.start")
    );
    assert_eq!(
        map.lookup(Mode::Home, &chords("Esc")),
        command("job.cancel")
    );
    assert_eq!(map.lookup(Mode::Home, &chords("Up")), command("nav.prev"));
    assert_eq!(map.lookup(Mode::Home, &chords("Tab")), command("link.next"));
    assert_eq!(map.lookup(Mode::Home, &chords("N")), Lookup::None);
    assert_eq!(
        map.lookup(Mode::Home, &chords("S")),
        command("algebra.simplify")
    );
}
