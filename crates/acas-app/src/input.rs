//! The egui → `acas-keys` event adapter (ADR 0017 consequences): turns egui's events into
//! [`KeyEvent`]s for the [`KeyMachine`](acas_keys::KeyMachine). Every other event is not a key
//! event (`None`) and goes on to the widgets untouched.

use acas_keys::{Key, KeyEvent, Mods};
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
/// (Cmd on Mac, where egui reports it as `command`/`mac_cmd`).
fn mods(modifiers: &egui::Modifiers) -> Mods {
    Mods {
        shift: modifiers.shift,
        ctrl: modifiers.ctrl || modifiers.command || modifiers.mac_cmd,
        alt: modifiers.alt,
    }
}

/// egui's `key` as the machine's [`Key`]: letters, digits and F1–F24 by their `name()` (the
/// letter keys name themselves `"A"`..`"Z"`, the digit keys `"0"`..`"9"`, the function keys
/// `"F1"`..`"F35"`), the navigation and editing keys by their own variant, the modifier keys
/// other than left Alt as [`Key::Modifier`], everything else as [`Key::Other`].
fn to_key(key: egui::Key) -> Key {
    let name = key.name();
    if let Some(c) = single_char(name) {
        if c.is_ascii_uppercase() {
            return Key::Letter(c);
        }
        if c.is_ascii_digit() {
            return Key::Digit(c as u8 - b'0');
        }
    }
    if let Some(n) = f_key_number(name) {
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

/// The only character of a one-character `name`, if `name` has exactly one.
fn single_char(name: &str) -> Option<char> {
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

/// The number of an `"F1"`..`"F24"` `name`, if `name` is one (the function keys name themselves
/// `"F1"`..`"F35"`).
fn f_key_number(name: &str) -> Option<u8> {
    let n: u8 = name.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&n).then_some(n)
}
