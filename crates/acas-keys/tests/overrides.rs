//! Key map overrides from TOML (implementation-plan P5.5; document-model §6; ADR 0026 §1).

use acas_commands::{CommandId, Mode, Registry};
use acas_keys::{ChordError, KeyMap, KeySeq, KeymapIssue, Lookup};

fn merge(toml: &str) -> (KeyMap, Vec<KeymapIssue>) {
    KeyMap::merge(&Registry::builtin(), toml)
}

fn lookup(map: &KeyMap, mode: Mode, keys: &str) -> Lookup {
    map.lookup(mode, &KeySeq::parse(keys).expect("parses").0)
}

fn command(id: &str) -> Lookup {
    Lookup::Command(CommandId::new(id))
}

fn id(s: &str) -> CommandId {
    CommandId::new(s)
}

#[test]
fn no_overrides_give_the_defaults() {
    let (map, issues) = merge("");
    assert_eq!(map, KeyMap::defaults(&Registry::builtin()));
    assert!(issues.is_empty());
}

#[test]
fn an_override_replaces_the_default_keys_in_every_mode_of_the_command() {
    let (map, issues) = merge(r#""algebra.simplify" = "Y""#);
    assert!(issues.is_empty(), "{issues:?}");
    for mode in [Mode::Home, Mode::Select] {
        assert_eq!(lookup(&map, mode, "Y"), command("algebra.simplify"));
        assert_eq!(lookup(&map, mode, "S"), Lookup::None);
    }
}

#[test]
fn an_override_may_be_a_sequence() {
    let (map, issues) = merge(r#""calculus.diff" = "C X""#);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(lookup(&map, Mode::Home, "C X"), command("calculus.diff"));
    assert_eq!(lookup(&map, Mode::Home, "C D"), Lookup::None);
    assert_eq!(lookup(&map, Mode::Home, "C"), Lookup::Prefix);
}

#[test]
fn an_empty_string_unbinds() {
    let (map, issues) = merge(r#""algebra.check" = """#);
    assert!(issues.is_empty(), "{issues:?}");
    assert!(!map.binds(Mode::Home, "algebra.check"));
    assert_eq!(lookup(&map, Mode::Home, "K"), Lookup::None);
}

#[test]
fn a_list_gives_several_sequences() {
    let (map, issues) = merge(r#""nav.next" = ["Down", "J"]"#);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(lookup(&map, Mode::Home, "Down"), command("nav.next"));
    assert_eq!(lookup(&map, Mode::Home, "J"), command("nav.next"));
}

#[test]
fn an_unknown_command_is_reported_and_the_rest_is_merged() {
    let (map, issues) = merge("\"no.such\" = \"Q\"\n\"algebra.simplify\" = \"Y\"");
    assert_eq!(issues, [KeymapIssue::UnknownCommand("no.such".into())]);
    assert_eq!(lookup(&map, Mode::Home, "Y"), command("algebra.simplify"));
}

#[test]
fn a_bad_chord_keeps_the_defaults() {
    let (map, issues) = merge(r#""algebra.simplify" = "Hyper+S""#);
    assert_eq!(
        issues,
        [KeymapIssue::BadChord {
            command: "algebra.simplify".into(),
            keys: "Hyper+S".into(),
            error: ChordError::UnknownModifier("Hyper".into()),
        }]
    );
    assert_eq!(lookup(&map, Mode::Home, "S"), command("algebra.simplify"));
}

#[test]
fn a_value_of_the_wrong_type_keeps_the_defaults() {
    let (map, issues) = merge(r#""algebra.simplify" = 3"#);
    assert_eq!(issues, [KeymapIssue::BadValue("algebra.simplify".into())]);
    assert_eq!(lookup(&map, Mode::Home, "S"), command("algebra.simplify"));
}

#[test]
fn text_that_is_not_toml_gives_the_defaults() {
    let (map, issues) = merge("this is = = not toml");
    assert_eq!(map, KeyMap::defaults(&Registry::builtin()));
    assert!(
        matches!(issues.as_slice(), [KeymapIssue::NotToml(_)]),
        "{issues:?}"
    );
}

#[test]
fn an_override_wins_over_a_default_in_each_mode() {
    let (map, issues) = merge(r#""algebra.expand" = "S""#);
    assert_eq!(
        issues,
        [Mode::Home, Mode::Select].map(|mode| KeymapIssue::Conflict {
            mode,
            keys: "S".into(),
            kept: id("algebra.expand"),
            dropped: id("algebra.simplify"),
        })
    );
    assert_eq!(lookup(&map, Mode::Home, "S"), command("algebra.expand"));
    assert!(!map.binds(Mode::Home, "algebra.simplify"));
    assert!(!map.binds(Mode::Select, "algebra.simplify"));
}

#[test]
fn a_conflict_is_only_in_the_modes_both_commands_share() {
    // nav.prev lives in Home only; K stays Check in Select.
    let (map, issues) = merge(r#""nav.prev" = "K""#);
    assert_eq!(
        issues,
        [KeymapIssue::Conflict {
            mode: Mode::Home,
            keys: "K".into(),
            kept: id("nav.prev"),
            dropped: id("algebra.check"),
        }]
    );
    assert_eq!(lookup(&map, Mode::Home, "K"), command("nav.prev"));
    assert_eq!(lookup(&map, Mode::Select, "K"), command("algebra.check"));
}

#[test]
fn of_two_overrides_the_first_id_wins() {
    let (map, issues) = merge("\"algebra.factor\" = \"Y\"\n\"algebra.expand\" = \"Y\"");
    assert!(issues.contains(&KeymapIssue::Conflict {
        mode: Mode::Home,
        keys: "Y".into(),
        kept: id("algebra.expand"),
        dropped: id("algebra.factor"),
    }));
    assert_eq!(lookup(&map, Mode::Home, "Y"), command("algebra.expand"));
}

#[test]
fn an_override_that_is_a_prefix_drops_the_longer_bindings() {
    let (map, issues) = merge(r#""algebra.expand" = "C""#);
    assert_eq!(lookup(&map, Mode::Home, "C"), command("algebra.expand"));
    assert_eq!(lookup(&map, Mode::Home, "C D"), Lookup::None);
    assert!(!map.binds(Mode::Home, "calculus.sum"));
    assert!(issues.contains(&KeymapIssue::PrefixConflict {
        mode: Mode::Home,
        keys: "C".into(),
        kept: id("algebra.expand"),
        dropped: id("calculus.diff"),
    }));
    // Six calculus commands in Home and Select each.
    assert_eq!(issues.len(), 12, "{issues:?}");
}

#[test]
fn an_override_under_a_bound_key_drops_that_key() {
    // `S D` under Simplify's `S`: the override wins, Simplify loses `S`.
    let (map, issues) = merge(r#""algebra.expand" = "S D""#);
    assert_eq!(lookup(&map, Mode::Home, "S D"), command("algebra.expand"));
    assert_eq!(lookup(&map, Mode::Home, "S"), Lookup::Prefix);
    assert!(issues.contains(&KeymapIssue::PrefixConflict {
        mode: Mode::Home,
        keys: "S D".into(),
        kept: id("algebra.expand"),
        dropped: id("algebra.simplify"),
    }));
}

#[test]
fn issues_read_as_messages() {
    assert_eq!(
        KeymapIssue::UnknownCommand("no.such".into()).to_string(),
        "unknown command `no.such`"
    );
}
