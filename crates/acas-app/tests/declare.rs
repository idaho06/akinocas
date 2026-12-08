//! Session ▸ Declare variable… in the whole app with the real symplex engine (implementation-plan
//! P9.8d; ADR 0031 §7; derive-reference checks 44–47): declared Positive, `|x|` simplifies to
//! `x`; declared Negative, to `-x`; with every declaration deleted it stays `abs(x)`.

mod common;
use common::*;

use acas_commands::Mode;
use acas_expr::print_canonical;
use eframe::egui::Key;

fn entries(h: &App) -> usize {
    h.state().session().entries().len()
}

/// The canonical text of the last entry.
fn last(h: &App) -> String {
    let expr = h.state().session().entries()[entries(h) - 1]
        .expr()
        .cloned()
        .expect("an expression");
    print_canonical(&expr)
}

/// Session ▸ Declare variable… with the variable the form starts with (the highlighted entry's),
/// then the domain and interval letters, then Enter.
fn declare(h: &mut App, domain: char, interval: char) {
    alt_letter(h, 's');
    letter(h, 'e');
    assert_eq!(h.state().mode(), Mode::Form);
    press(h, Key::Tab);
    letter(h, domain);
    letter(h, interval);
    press(h, Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Home);
}

/// Highlights `#1` and simplifies it (`S Enter`), waiting for the engine.
fn simplify_first(h: &mut App) {
    press(h, Key::Home);
    letter(h, 's');
    press(h, Key::Enter);
    settle(h);
}

#[test]
fn a_declaration_decides_how_abs_simplifies() {
    let mut h = app();
    author(&mut h, "abs(x)");
    declare(&mut h, 'r', 'p');
    assert_eq!(entries(&h), 2);
    assert_eq!(last(&h), "x :∈ Real (0, inf)");
    simplify_first(&mut h);
    assert_eq!(last(&h), "x");

    declare_again_negative(&mut h);
    simplify_first(&mut h);
    assert_eq!(last(&h), "-x");
}

/// Declares `x` Negative: the form starts from `#1`'s preferred variable.
fn declare_again_negative(h: &mut App) {
    press(h, Key::Home);
    declare(h, 'r', 'n');
    assert_eq!(last(h), "x :∈ Real (-inf, 0)");
}

#[test]
fn deleting_the_declaration_drops_it() {
    let mut h = app();
    author(&mut h, "abs(x)");
    declare(&mut h, 'r', 'p');
    // The declaration is highlighted after Enter: delete it.
    press(&mut h, Key::Delete);
    h.run_steps(3);
    assert_eq!(entries(&h), 1);
    simplify_first(&mut h);
    assert_eq!(last(&h), "abs(x)");
}
