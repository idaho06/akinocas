//! Copy: the window system turns `Ctrl+C` into egui's `Copy` event, which runs the command
//! bound to `Ctrl+C` outside text fields and copies the selected text inside one.

mod common;

use common::*;

use acas_commands::Mode;
use eframe::egui::{Event, Key, Modifiers, OutputCommand};

/// The texts the last frame put on the clipboard.
fn copied(h: &App) -> Vec<String> {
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

/// Sends `Copy` and returns the texts put on the clipboard by the frame that handles it.
fn copy(h: &mut App) -> Vec<String> {
    h.event(Event::Copy);
    h.step();
    copied(h)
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

#[test]
fn a_copy_as_format_is_picked_from_the_submenu() {
    // Alt+E, O focuses Copy as, → opens its submenu, M picks MathML.
    let mut h = app();
    author(&mut h, "x^2");
    alt_letter(&mut h, 'e');
    letter(&mut h, 'o');
    press(&mut h, Key::ArrowRight);
    // The pick's frame, before any other, holds the clipboard text.
    h.key_down(Key::M);
    h.step();
    let copied = copied(&h);
    assert_eq!(copied.len(), 1, "{copied:?}");
    assert!(copied[0].starts_with("<math"), "{copied:?}");
}

#[test]
fn copy_in_a_form_field_copies_its_selected_text() {
    let mut h = app();
    author(&mut h, "x^2-1");
    letter(&mut h, 's');
    assert_eq!(h.state().mode(), Mode::Form);
    // Back to the expression field, whose text is then selected.
    press_mods(&mut h, Key::Tab, Modifiers::SHIFT);
    let text = h.state().form().expect("the form is open").fields[0]
        .text
        .clone();
    assert_eq!(copy(&mut h), [text]);
}

#[test]
fn copy_in_the_palette_copies_the_query_s_selected_text() {
    let mut h = app();
    press_mods(&mut h, Key::P, Modifiers::COMMAND);
    type_text(&mut h, "the");
    press_mods(&mut h, Key::A, Modifiers::COMMAND);
    assert_eq!(h.state().mode(), Mode::Palette);
    assert_eq!(copy(&mut h), ["the"]);
}
