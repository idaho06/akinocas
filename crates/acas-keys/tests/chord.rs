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
