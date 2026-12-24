//! Declare ▸ Variable… in the whole app with the real symplex engine: declared
//! Positive, `|x|` simplifies to `x`; declared Negative, to `-x`; with every declaration
//! deleted it stays `abs(x)`.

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

/// Declare ▸ Variable… with the variable the form starts with (the highlighted entry's),
/// then the domain and interval letters, then Enter.
fn declare(h: &mut App, domain: char, interval: char) {
    alt_letter(h, 'd');
    letter(h, 'v');
    assert_eq!(h.state().mode(), Mode::Form);
    press(h, Key::Tab);
    letter(h, domain);
    letter(h, interval);
    press(h, Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Home);
}

/// Authors `abs(x)` below everything and simplifies it (`S Enter`), waiting for the engine.
fn simplify_abs_below(h: &mut App) {
    author(h, "abs(x)");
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
    simplify_abs_below(&mut h);
    assert_eq!(last(&h), "x");

    declare_again_negative(&mut h);
    simplify_abs_below(&mut h);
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
    simplify_abs_below(&mut h);
    assert_eq!(last(&h), "abs(x)");
}

#[test]
fn an_integer_positive_declaration_applies_to_a_multi_letter_name() {
    let mut h = app();
    // Declare ▸ Variable…: name `myvar`, domain Integer (i), interval Positive (p).
    alt_letter(&mut h, 'd');
    letter(&mut h, 'v');
    type_text(&mut h, "myvar");
    press(&mut h, Key::Tab);
    letter(&mut h, 'i');
    letter(&mut h, 'p');
    press(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!(last(&h), "myvar :∈ Integer (0, inf)");
    // The declared name parses as one name, so the assumptions reach the engine:
    // sin(pi·myvar) = 0 for an integer, sqrt(myvar²) = myvar for a positive one.
    author(&mut h, "sin(pi*myvar)");
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    settle(&mut h);
    assert_eq!(last(&h), "0");
    author(&mut h, "sqrt(myvar^2)");
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    settle(&mut h);
    assert_eq!(last(&h), "myvar");
}
