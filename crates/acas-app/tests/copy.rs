//! Copy: the window system turns `Ctrl+C` into egui's `Copy` event, which runs the command
//! bound to `Ctrl+C` outside text fields and copies the selected text inside one.

mod common;

use common::*;

use acas_commands::Mode;
use eframe::egui::{Event, Key, Modifiers, OutputCommand};

/// Sends `Copy` and returns the texts put on the clipboard by the frame that handles it.
fn copy(h: &mut App) -> Vec<String> {
    h.event(Event::Copy);
    h.step();
    h.output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn copy_in_home_copies_the_highlighted_entry() {
    let mut h = app();
    author(&mut h, "x^2");
    assert_eq!(copy(&mut h), ["x^{2}"]);
}

#[test]
fn copy_in_the_author_line_copies_its_selected_text() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "a+b");
    press_mods(&mut h, Key::A, Modifiers::COMMAND);
    assert_eq!(h.state().mode(), Mode::Author);
    assert_eq!(copy(&mut h), ["a+b"]);
}

/// The texts put on the clipboard by the frame that handles a press of `key`.
fn copied_on_press(h: &mut App, key: Key) -> Vec<String> {
    h.key_down(key);
    h.step();
    h.output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_copy_as_format_is_picked_from_the_submenu() {
    // Alt+E, O focuses Copy as, → opens its submenu, M picks MathML.
    let mut h = app();
    author(&mut h, "x^2");
    alt_letter(&mut h, 'e');
    letter(&mut h, 'o');
    press(&mut h, Key::ArrowRight);
    let copied = copied_on_press(&mut h, Key::M);
    assert_eq!(copied.len(), 1, "{copied:?}");
    assert!(copied[0].starts_with("<math"), "{copied:?}");
}
