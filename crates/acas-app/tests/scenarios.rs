//! *Exploring Derive* scenarios: the book's
//! recipes that v1 can do, typed key by key into the whole app with the real symplex engine —
//! guess and check, storing a value with a trailing `=`, simplifying or factoring only a part,
//! a non-default option letter, solving two ways, integrating with Ctrl+Enter, substituting in
//! slow motion, and editing an old entry instead of retyping it. No `VECTOR`, no Build and no
//! plots: they are not in v1.

mod common;
use common::*;

use acas_commands::Mode;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, print_canonical};
use eframe::egui::{Key, Modifiers};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn entries(h: &App) -> usize {
    h.state().session().entries().len()
}

/// The canonical text of entry `n` (1-based).
fn entry(h: &App, n: usize) -> String {
    let expr = h.state().session().entries()[n - 1]
        .expr()
        .cloned()
        .expect("an expression");
    print_canonical(&expr)
}

/// The canonical text of the last entry.
fn last(h: &App) -> String {
    entry(h, entries(h))
}

/// The canonical text of `text` as typed.
fn canon(text: &str) -> String {
    print_canonical(&typed(text))
}

/// Types `keys` as letters, one key each (`"ci"` = `C I`).
fn letters(h: &mut App, keys: &str) {
    for c in keys.chars() {
        letter(h, c);
    }
}

#[test]
fn guess_and_check() {
    // `38*42 = 1596`, then Check: Derive answers `true`.
    let mut h = app();
    author(&mut h, "38*42 = 1596");
    letter(&mut h, 'k');
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 2);
    assert_eq!(last(&h), "true");
    assert_eq!(h.state().status_text(), "Check(#1)");
}

#[test]
fn a_trailing_equals_stores_the_value() {
    let mut h = app();
    author(&mut h, "38*42 =");
    assert_eq!(entries(&h), 1);
    assert_eq!(last(&h), canon("38*42 = 1596"));
}

#[test]
fn simplify_only_a_part() {
    // `2+3+(x^2-1)/(x-1)`: select the fraction, Simplify — `2+3` stays as it was.
    let mut h = app();
    author(&mut h, "2+3+(x^2-1)/(x-1)");
    press(&mut h, Key::ArrowRight); // 2
    press(&mut h, Key::ArrowRight); // 3
    press(&mut h, Key::ArrowRight); // the fraction
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 2);
    assert_eq!(
        last(&h),
        "2 + 3 + (x + 1)",
        "the part stays nested (derive-reference §2a)"
    );
    assert_eq!(h.state().status_text(), "Simplify(#1')");
}

#[test]
fn expand_then_factor_a_part() {
    // Expand `(a+b)^2` inside `(a+b)^2 + (c+d)^2` leaves the expanded part nested; Factor
    // on that nested sum gives the entry back. (A typed `(a^2+2a b+b^2) + (c+d)^2` is one
    // flat sum, as Derive's whole-entry Factor shows, so the part must come from a command.)
    let mut h = app();
    author(&mut h, "(a+b)^2 + (c+d)^2");
    press(&mut h, Key::ArrowRight);
    letter(&mut h, 'e');
    press(&mut h, Key::Enter);
    assert_eq!(last(&h), "(a^2 + 2*a*b + b^2) + (c + d)^2");
    assert_eq!(h.state().status_text(), "Expand(#1')");
    press(&mut h, Key::ArrowRight);
    letter(&mut h, 'f');
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 3);
    assert_eq!(last(&h), canon("(a+b)^2 + (c+d)^2"));
    assert_eq!(h.state().status_text(), "Factor(#2')");
}

#[test]
fn a_non_default_option_letter() {
    // Factor Trivial: `F T Enter` takes out the common factor only.
    let mut h = app();
    author(&mut h, "7x+21z-35y");
    letters(&mut h, "ft");
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 2);
    assert_eq!(last(&h), "7*(x - 5*y + 3*z)");
}

#[test]
fn solve_a_quadratic() {
    // `L Enter`: one entry per solution.
    let mut h = app();
    author(&mut h, "x^2-5x+6=0");
    letter(&mut h, 'l');
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 3);
    let mut solutions = [entry(&h, 2), entry(&h, 3)];
    solutions.sort();
    let mut expected = [canon("x=2"), canon("x=3")];
    expected.sort();
    assert_eq!(solutions, expected);
}

#[test]
fn solve_an_inequality_gives_one_entry_per_piece() {
    // Chapter 12: `L Enter` on `x^2>4` is two half lines.
    let mut h = app();
    author(&mut h, "x^2>4");
    letter(&mut h, 'l');
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 3);
    assert_eq!(entry(&h, 2), canon("x < -2"));
    assert_eq!(entry(&h, 3), canon("x > 2"));
}

#[test]
fn solve_a_bounded_inequality_is_a_chained_entry_that_simplifies() {
    let mut h = app();
    author(&mut h, "abs(x)<3");
    letter(&mut h, 'l');
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 2);
    assert_eq!(last(&h), canon("-3 < x < 3"));
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 3);
    assert_eq!(last(&h), canon("-3 < x < 3"));
}

#[test]
fn solve_a_quadratic_by_factoring() {
    let mut h = app();
    author(&mut h, "x^2-5x+6=0");
    letter(&mut h, 'f');
    press(&mut h, Key::Enter);
    let factored = last(&h);
    assert!(
        factored == canon("(x-2)(x-3)=0") || factored == canon("(x-3)(x-2)=0"),
        "{factored}"
    );
}

#[test]
fn integrate_with_ctrl_enter() {
    // One entry, already simplified.
    let mut h = app();
    author(&mut h, "x^2");
    letters(&mut h, "ci");
    press_mods(&mut h, Key::Enter, Modifiers::CTRL);
    assert_eq!(entries(&h), 2);
    assert_eq!(last(&h), canon("x^3/3"));
    assert_eq!(h.state().status_text(), "Simplify(Integrate(#1))");
}

#[test]
fn substitute_in_slow_motion() {
    // Substitute leaves the result unsimplified; a Simplify then finishes it.
    let mut h = app();
    author(&mut h, "x^2+2x");
    letter(&mut h, 'u');
    type_text(&mut h, "3");
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 2);
    assert_ne!(last(&h), canon("15"), "not simplified yet");
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 3);
    assert_eq!(last(&h), canon("15"));
}

#[test]
fn edit_an_entry_instead_of_retyping_it() {
    // F3 brings the entry into the author line; change one number and accept.
    let mut h = app();
    author(&mut h, "38*42");
    letter(&mut h, 'a');
    press(&mut h, Key::F3);
    assert_eq!(h.state().author_text(), "38*42");
    press(&mut h, Key::Backspace);
    type_text(&mut h, "3");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(entries(&h), 2);
    assert_eq!(last(&h), canon("38*43"));
}
