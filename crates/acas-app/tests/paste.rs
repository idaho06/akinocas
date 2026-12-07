//! Paste (implementation-plan P8.5; ADR 0029 §4): text pasted into the author line or a form's
//! text field. One line is taken as it is; text over several lines becomes one line, each line
//! break character (`\n`, `\r`) a space — egui's single-line text edit does this itself, and a
//! double space from `\r\n` is harmless to the parser.

mod common;

use common::*;

use acas_commands::Mode;
use eframe::egui::{Event, Key};

fn paste(h: &mut App, text: &str) {
    h.event(Event::Paste(text.to_string()));
    h.run_steps(3);
}

#[test]
fn one_line_is_pasted_into_the_author_line_as_it_is() {
    let mut h = app();
    letter(&mut h, 'a');
    assert_eq!(h.state().mode(), Mode::Author);
    paste(&mut h, "x^2 + 2*x");
    assert_eq!(h.state().author_text(), "x^2 + 2*x");
}

#[test]
fn several_lines_are_joined_with_spaces_in_the_author_line() {
    let mut h = app();
    letter(&mut h, 'a');
    paste(&mut h, "x^2 +\n2*x\n+ 1");
    assert_eq!(h.state().author_text(), "x^2 + 2*x + 1");
    press(&mut h, Key::Enter);
    assert_eq!(
        h.state().session().entries().len(),
        1,
        "the joined line parses"
    );
}

#[test]
fn a_pasted_line_can_be_accepted() {
    let mut h = app();
    letter(&mut h, 'a');
    paste(&mut h, "a+b");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().session().entries().len(), 1);
}

#[test]
fn a_paste_goes_into_the_focused_form_field() {
    let mut h = app();
    author(&mut h, "x^2-1");
    letter(&mut h, 's');
    assert_eq!(h.state().mode(), Mode::Form);
    // Back to the expression field: its text is selected, so the paste replaces it.
    press_mods(&mut h, Key::Tab, eframe::egui::Modifiers::SHIFT);
    assert_eq!(h.state().form().unwrap().focus, 0);
    paste(&mut h, "x^2 -\n4");
    let form = h.state().form().expect("the form is open");
    assert_eq!(form.fields[0].text, "x^2 - 4");
}
