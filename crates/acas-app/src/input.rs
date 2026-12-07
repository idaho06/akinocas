//! The egui → `acas-keys` event adapter (ADR 0017 consequences): turns egui's events into
//! [`KeyEvent`]s for the [`KeyMachine`](acas_keys::KeyMachine). Every other event is not a key
//! event (`None`) and goes on to the widgets untouched.

use acas_keys::{Key, KeyEvent, Mods, f_key};
use eframe::egui;

/// `event` as a [`KeyEvent`]: a key press or release, or the text a key produced. `None` for
/// every other event, which the caller passes on untouched.
pub(crate) fn key_event(event: &egui::Event) -> Option<KeyEvent> {
    match event {
        egui::Event::Key {
            key,
            pressed,
            repeat,
            modifiers,
            ..
        } => {
            let mods = mods(modifiers);
            let key = to_key(*key);
            Some(if *pressed {
                KeyEvent::Press {
                    key,
                    mods,
                    repeat: *repeat,
                }
            } else {
                KeyEvent::Release { key, mods }
            })
        }
        egui::Event::Text(text) => Some(KeyEvent::Text(text.clone())),
        _ => None,
    }
}

/// egui's `modifiers` as the key machine's [`Mods`]: Ctrl includes the platform command key
/// (Cmd on Mac, where egui reports it as `command`/`mac_cmd`). The menu layer classifies
/// modifiers through this too (see [`crate::menu`]).
pub(crate) fn mods(modifiers: &egui::Modifiers) -> Mods {
    Mods {
        shift: modifiers.shift,
        ctrl: modifiers.ctrl || modifiers.command || modifiers.mac_cmd,
        alt: modifiers.alt,
    }
}

/// egui's `key` as the machine's [`Key`]: letters and digits by their `name()` (the letter keys
/// name themselves `"A"`..`"Z"`, the digit keys `"0"`..`"9"`), F1–F24 by [`f_key`] on their
/// `name()` (the function keys name themselves `"F1"`..`"F35"`), the navigation and editing keys
/// by their own variant, the modifier keys other than left Alt as [`Key::Modifier`], everything
/// else as [`Key::Other`].
fn to_key(key: egui::Key) -> Key {
    let name = key.name();
    if name.len() == 1 {
        match name.as_bytes()[0] {
            c @ b'A'..=b'Z' => return Key::Letter(c as char),
            c @ b'0'..=b'9' => return Key::Digit(c - b'0'),
            _ => {}
        }
    }
    if let Some(n) = f_key(name) {
        return Key::F(n);
    }
    match key {
        egui::Key::ArrowUp => Key::Up,
        egui::Key::ArrowDown => Key::Down,
        egui::Key::ArrowLeft => Key::Left,
        egui::Key::ArrowRight => Key::Right,
        egui::Key::Home => Key::Home,
        egui::Key::End => Key::End,
        egui::Key::PageUp => Key::PageUp,
        egui::Key::PageDown => Key::PageDown,
        egui::Key::Enter => Key::Enter,
        egui::Key::Escape => Key::Escape,
        egui::Key::Tab => Key::Tab,
        egui::Key::Space => Key::Space,
        egui::Key::Backspace => Key::Backspace,
        egui::Key::Delete => Key::Delete,
        egui::Key::Insert => Key::Insert,
        egui::Key::AltLeft => Key::AltLeft,
        egui::Key::ShiftLeft
        | egui::Key::ShiftRight
        | egui::Key::ControlLeft
        | egui::Key::ControlRight
        | egui::Key::AltRight
        | egui::Key::SuperLeft
        | egui::Key::SuperRight => Key::Modifier,
        _ => Key::Other,
    }
}

/// The letter of a letter key (`Key::A` → `a`), lowercased; `None` for every other key.
pub(crate) fn letter_of(key: egui::Key) -> Option<char> {
    match to_key(key) {
        Key::Letter(c) => Some(c.to_ascii_lowercase()),
        _ => None,
    }
}

/// Whether `key` is a modifier key (Shift, Ctrl, Alt or Super, either side) — never a key of
/// its own.
pub(crate) fn is_modifier_key(key: egui::Key) -> bool {
    matches!(to_key(key), Key::Modifier | Key::AltLeft)
}

/// Whether a press of `key` can produce an `Event::Text`: letters, digits, space and
/// punctuation (arriving as [`Key::Other`]) do; F-keys, the navigation and editing keys and the
/// modifiers do not (ADR 0017 §5: a key that ran a command swallows only its own text).
pub(crate) fn produces_text(key: Key) -> bool {
    matches!(
        key,
        Key::Letter(_) | Key::Digit(_) | Key::Space | Key::Other
    )
}
