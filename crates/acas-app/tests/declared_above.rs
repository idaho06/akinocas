//! Declarations hold below their entry, through the keys and the symplex engine: Alt+Down takes
//! an entry below a declaration, and the next command on it uses the declaration.

mod common;
use common::*;

use acas_expr::print_canonical;
use eframe::egui::{Key, Modifiers};

/// Simplify on the highlighted entry, with the form's defaults: the new last entry's text.
fn simplified(h: &mut App) -> String {
    letter(h, 's');
    press(h, Key::Enter);
    settle(h);
    let entries = h.state().session().entries();
    let last = entries.last().and_then(|entry| entry.expr());
    print_canonical(last.expect("an expression"))
}

/// Highlights the entry at `position` (1-based).
fn highlight(h: &mut App, position: usize) {
    while h.state().highlighted().expect("a highlight") > position {
        press(h, Key::ArrowUp);
    }
}

#[test]
fn alt_down_takes_an_entry_below_a_declaration() {
    let mut h = app();
    author(&mut h, "abs(x)");
    author(&mut h, "x :∈ Real (-inf, 0)");
    highlight(&mut h, 1);
    assert_eq!(simplified(&mut h), "abs(x)");
    highlight(&mut h, 1);
    press_mods(&mut h, Key::ArrowDown, Modifiers::ALT);
    assert_eq!(h.state().highlighted(), Some(2));
    assert_eq!(simplified(&mut h), "-x");
}

#[test]
fn a_definition_changes_only_what_is_below_it() {
    let mut h = app();
    author(&mut h, "f(t) := t^2");
    author(&mut h, "f(3)");
    author(&mut h, "f(t) := t^3");
    author(&mut h, "f(3)");
    assert_eq!(simplified(&mut h), "27");
    highlight(&mut h, 2);
    assert_eq!(simplified(&mut h), "9");
    highlight(&mut h, 2);
    press_mods(&mut h, Key::ArrowDown, Modifiers::ALT);
    assert_eq!(simplified(&mut h), "27");
}

#[test]
fn a_definition_reads_its_names_where_it_is_used() {
    let mut h = app();
    author(&mut h, "f(t) := a*t");
    author(&mut h, "f(2)");
    author(&mut h, "a := 3");
    author(&mut h, "f(2)");
    assert_eq!(simplified(&mut h), "6");
    highlight(&mut h, 2);
    assert_eq!(simplified(&mut h), "2*a");
}
