//! Chords and key sequences (implementation-plan P5.4; ADR 0017 items 3–4; S5 #1, #3, #4).

use acas_keys::{ChordClass, ChordError, Key, KeyChord, KeySeq, Mods, Trigger};

fn mods(shift: bool, ctrl: bool, alt: bool) -> Mods {
    Mods { shift, ctrl, alt }
}

fn chord(class: ChordClass, key: Key) -> KeyChord {
    KeyChord {
        class,
        trigger: Trigger::Key(key),
    }
}

#[test]
fn shift_alone_is_plain_and_classes_match_exactly() {
    assert_eq!(ChordClass::of(Mods::default()), ChordClass::Plain);
    assert_eq!(ChordClass::of(mods(true, false, false)), ChordClass::Plain);
    assert_eq!(ChordClass::of(mods(false, true, false)), ChordClass::Ctrl);
    assert_eq!(ChordClass::of(mods(true, true, false)), ChordClass::Ctrl);
    assert_eq!(ChordClass::of(mods(false, false, true)), ChordClass::Alt);
    assert_eq!(ChordClass::of(mods(true, false, true)), ChordClass::Alt);
    assert_eq!(ChordClass::of(mods(false, true, true)), ChordClass::CtrlAlt);
}

#[test]
fn chords_parse_from_their_written_form() {
    use ChordClass::*;
    for (text, expected) in [
        ("S", chord(Plain, Key::Letter('S'))),
        ("s", chord(Plain, Key::Letter('S'))),
        ("Ctrl+S", chord(Ctrl, Key::Letter('S'))),
        ("Alt+F", chord(Alt, Key::Letter('F'))),
        ("Shift+S", chord(Plain, Key::Letter('S'))),
        ("7", chord(Plain, Key::Digit(7))),
        ("F10", chord(Plain, Key::F(10))),
        ("Enter", chord(Plain, Key::Enter)),
        ("Ctrl+Enter", chord(Ctrl, Key::Enter)),
        ("Esc", chord(Plain, Key::Escape)),
        ("Tab", chord(Plain, Key::Tab)),
        ("Space", chord(Plain, Key::Space)),
        ("Delete", chord(Plain, Key::Delete)),
        ("Up", chord(Plain, Key::Up)),
        ("Down", chord(Plain, Key::Down)),
        ("Left", chord(Plain, Key::Left)),
        ("Right", chord(Plain, Key::Right)),
        ("Home", chord(Plain, Key::Home)),
        ("End", chord(Plain, Key::End)),
        ("PageDown", chord(Plain, Key::PageDown)),
    ] {
        assert_eq!(KeyChord::parse(text), Ok(expected), "{text}");
    }
}

#[test]
fn punctuation_is_matched_by_text() {
    assert_eq!(
        KeyChord::parse("?"),
        Ok(KeyChord {
            class: ChordClass::Plain,
            trigger: Trigger::Text("?".into())
        })
    );
}

#[test]
fn plus_is_matched_by_text() {
    // The plot zoom alias (interaction.md §3, ADR 0028 §10): `+` alone, and `+` written with a
    // Shift (the key that types it on many layouts), are the text `+`.
    let plus = KeyChord {
        class: ChordClass::Plain,
        trigger: Trigger::Text("+".into()),
    };
    assert_eq!(KeyChord::parse("+"), Ok(plus.clone()));
    assert_eq!(KeyChord::parse("Shift++"), Ok(plus.clone()));
    assert_eq!(plus.to_string(), "+");
    assert_eq!(KeySeq::parse("+"), Ok(KeySeq(vec![plus])));
}

#[test]
fn bad_chords_are_refused() {
    assert_eq!(KeyChord::parse(""), Err(ChordError::Empty));
    assert_eq!(KeyChord::parse("Ctrl+"), Err(ChordError::Empty));
    assert_eq!(
        KeyChord::parse("Hyper+S"),
        Err(ChordError::UnknownModifier("Hyper".into()))
    );
    assert_eq!(
        KeyChord::parse("Banana"),
        Err(ChordError::UnknownKey("Banana".into()))
    );
}

#[test]
fn chords_print_as_they_parse() {
    for text in [
        "S",
        "Ctrl+S",
        "Alt+F",
        "7",
        "F10",
        "Enter",
        "Ctrl+Enter",
        "Esc",
        "Space",
        "Delete",
        "Up",
        "Home",
        "?",
        "+",
        "-",
    ] {
        let chord = KeyChord::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(chord.to_string(), text);
    }
}

#[test]
fn sequences_are_chords_separated_by_spaces() {
    let seq = KeySeq::parse("C D").expect("parses");
    assert_eq!(
        seq.0,
        [
            chord(ChordClass::Plain, Key::Letter('C')),
            chord(ChordClass::Plain, Key::Letter('D'))
        ]
    );
    assert_eq!(seq.to_string(), "C D");
    assert_eq!(KeySeq::parse("Ctrl+S").expect("parses").0.len(), 1);
    assert_eq!(KeySeq::parse(""), Err(ChordError::Empty));
    assert!(KeySeq::parse("C Banana").is_err());
}

// ---------------------------------------------------------------- Shift on named keys (P6.2a)

#[test]
fn shift_is_its_own_class_on_named_keys() {
    // ADR 0027 §11: `Shift+Tab` (forms) and `Shift+F7` (plot) need Shift as a class; on letters,
    // digits and text Shift stays plain (it only changes the character).
    use ChordClass::*;
    let shift = mods(true, false, false);
    for key in [Key::Tab, Key::F(7), Key::Up, Key::Enter, Key::Home] {
        assert_eq!(ChordClass::of_key(shift, key), Shift, "{key:?}");
        assert_eq!(ChordClass::of_key(Mods::default(), key), Plain, "{key:?}");
    }
    for key in [Key::Letter('S'), Key::Digit(7)] {
        assert_eq!(ChordClass::of_key(shift, key), Plain, "{key:?}");
    }
    assert_eq!(ChordClass::of_key(mods(true, true, false), Key::Tab), Ctrl);
    assert_eq!(ChordClass::of_key(mods(true, false, true), Key::Tab), Alt);
}

#[test]
fn shift_chords_parse_and_print() {
    use ChordClass::*;
    for (text, expected) in [
        ("Shift+Tab", chord(Shift, Key::Tab)),
        ("Shift+F7", chord(Shift, Key::F(7))),
        ("Shift+Up", chord(Shift, Key::Up)),
        ("Shift+S", chord(Plain, Key::Letter('S'))),
        ("Shift+7", chord(Plain, Key::Digit(7))),
    ] {
        assert_eq!(KeyChord::parse(text), Ok(expected), "{text}");
    }
    for text in ["Shift+Tab", "Shift+F7"] {
        let chord = KeyChord::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(chord.to_string(), text);
    }
}
