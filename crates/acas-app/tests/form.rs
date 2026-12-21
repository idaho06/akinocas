//! The form panel:
//! a math command's form is a bottom panel above the author line, one text field per text
//! argument and a row of options for a choice. It takes the keyboard in Form mode: `Tab` and
//! `Shift+Tab` move, a letter picks a choice and moves on, typed text goes into the focused
//! field (replacing its default), `Enter` runs from any field, `Ctrl+Enter` runs and
//! simplifies, `Esc` closes it. `F3`/`F4` insert the highlighted entry at the caret of the
//! focused field or of the author line.
//!
//! These tests run the real symplex engine, in process.

mod common;
use common::*;

use acas_commands::Mode;
use acas_engine::{EngineOp, FactorAmount};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, substitute};
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// The operations the engine was asked for.
fn ops(h: &App) -> Vec<EngineOp> {
    h.state().requests().iter().map(|r| r.op.clone()).collect()
}

fn entries(h: &App) -> usize {
    h.state().session().entries().len()
}

/// The last entry's expression.
fn last(h: &App) -> Expr {
    h.state()
        .session()
        .entries()
        .last()
        .and_then(|e| e.expr().cloned())
        .expect("a last expression")
}

/// The open form's field texts.
fn field_texts(h: &App) -> Vec<String> {
    h.state()
        .form()
        .expect("a form is open")
        .fields
        .iter()
        .map(|f| f.text.clone())
        .collect()
}

fn focus(h: &App) -> usize {
    h.state().form().expect("a form is open").focus
}

/// Types `keys` as letters, one key each (`"cd"` = `C D`).
fn letters(h: &mut App, keys: &str) {
    for c in keys.chars() {
        letter(h, c);
    }
}

// ---------------------------------------------------------------- the panel

#[test]
fn a_math_command_opens_its_form_as_a_panel() {
    let mut h = app();
    author(&mut h, "x^2");
    letter(&mut h, 's');
    assert_eq!(h.state().mode(), Mode::Form);
    for label in [
        "Simplify",
        "Expression",
        "Trigonometry",
        "Logarithm",
        "Branch",
        "Principal",
    ] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
}

#[test]
fn esc_closes_the_panel() {
    let mut h = app();
    author(&mut h, "x^2");
    letter(&mut h, 's');
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
    assert!(h.state().form().is_none());
    assert!(h.query_by_label("Trigonometry").is_none());
    assert_eq!(entries(&h), 1);
}

#[test]
fn every_form_completes_with_enter_alone() {
    // Every field has a default, so `X Enter` always runs.
    let cases: &[(&str, &str)] = &[
        ("x^2 - 4 = 0", "s"),
        ("x^2 - 4 = 0", "e"),
        ("x^2 - 4", "f"),
        ("x^2 - 4", "x"),
        ("x^2 - 4 = 0", "l"),
        ("4 = 4", "k"),
        ("x^2", "u"),
        ("x^2", "cd"),
        ("x^2", "ci"),
        ("x^2", "cl"),
        ("x^2", "ct"),
        ("x^2", "cs"),
        ("x^2", "cp"),
        ("[[1,2],[3,4]]", "md"),
        ("[[1,2],[3,4]]", "mi"),
        ("[[1,2],[3,4]]", "mt"),
        ("[[1,2],[3,4]]", "me"),
        ("[[1,2],[3,4]]", "mr"),
    ];
    for (entry, keys) in cases {
        let mut h = app();
        author(&mut h, entry);
        letters(&mut h, keys);
        assert_eq!(h.state().mode(), Mode::Form, "{keys} on {entry}");
        press(&mut h, Key::Enter);
        assert_eq!(h.state().mode(), Mode::Home, "{keys} on {entry}");
        assert!(
            entries(&h) >= 2,
            "{keys} on {entry}: {}",
            h.state().status_text()
        );
    }
}

// ---------------------------------------------------------------- typing into fields

#[test]
fn typing_replaces_the_focused_field_s_default() {
    let mut h = app();
    author(&mut h, "2^(1/2)");
    letter(&mut h, 'x');
    type_text(&mut h, "10");
    assert_eq!(field_texts(&h)[1], "10");
    press(&mut h, Key::Enter);
    assert!(matches!(
        ops(&h).as_slice(),
        [EngineOp::Approximate { digits: 10, .. }]
    ));
}

#[test]
fn tab_and_shift_tab_move_between_fields() {
    let mut h = app();
    author(&mut h, "x^3");
    letters(&mut h, "cd");
    assert_eq!(focus(&h), 1);
    press(&mut h, Key::Tab);
    assert_eq!(focus(&h), 2);
    type_text(&mut h, "2");
    press_mods(&mut h, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focus(&h), 1);
    press(&mut h, Key::Enter);
    let expected = typed("diff(x^3, x, 2)");
    assert_eq!(last(&h), expected);
}

#[test]
fn a_choice_letter_picks_and_moves_on() {
    // `F T Enter` is Factor Trivial.
    let mut h = app();
    author(&mut h, "7x+21z-35y");
    letters(&mut h, "ft");
    assert_eq!(field_texts(&h)[1], "Trivial");
    assert_eq!(focus(&h), 2);
    press(&mut h, Key::Enter);
    assert!(matches!(
        ops(&h).as_slice(),
        [EngineOp::Factor {
            amount: FactorAmount::Trivial,
            ..
        }]
    ));
}

#[test]
fn f_r_enter_is_factor_rational() {
    let mut h = app();
    author(&mut h, "x^2-1");
    letters(&mut h, "fr");
    press(&mut h, Key::Enter);
    assert!(matches!(
        ops(&h).as_slice(),
        [EngineOp::Factor {
            amount: FactorAmount::Rational,
            ..
        }]
    ));
}

#[test]
fn a_typed_expression_in_the_expression_field() {
    // Only the result is appended, `Simplify(typed)`.
    let mut h = app();
    author(&mut h, "a");
    letter(&mut h, 's');
    press_mods(&mut h, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focus(&h), 0, "Shift+Tab goes back to the expression");
    type_text(&mut h, "x+x");
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 2);
    assert_eq!(h.state().status_text(), "Simplify(typed)");
}

// ---------------------------------------------------------------- Ctrl+Enter

#[test]
fn ctrl_enter_integrates_and_simplifies_in_one_entry() {
    // One entry, `Simp(Int(#1,x))`.
    let mut h = app();
    author(&mut h, "x^2");
    letters(&mut h, "ci");
    press_mods(&mut h, Key::Enter, Modifiers::CTRL);
    assert_eq!(entries(&h), 2);
    assert_eq!(last(&h), typed("x^3/3"));
    assert_eq!(h.state().status_text(), "Simplify(Integrate(#1))");
}

// ---------------------------------------------------------------- F3 and F4

#[test]
fn f3_and_f4_insert_the_entry_into_the_author_line() {
    let mut h = app();
    author(&mut h, "x^2");
    letter(&mut h, 'a');
    type_text(&mut h, "2*");
    press(&mut h, Key::F3);
    assert_eq!(h.state().author_text(), "2*x^2");
    type_text(&mut h, "+");
    press(&mut h, Key::F4);
    assert_eq!(h.state().author_text(), "2*x^2+(x^2)");
}

#[test]
fn f3_inserts_the_entry_into_the_focused_field() {
    let mut h = app();
    author(&mut h, "x^2");
    letters(&mut h, "ci");
    press(&mut h, Key::Tab);
    assert_eq!(focus(&h), 2, "the lower limit");
    press(&mut h, Key::F3);
    assert_eq!(field_texts(&h)[2], "x^2");
    assert_eq!(h.state().mode(), Mode::Form);
}

// ---------------------------------------------------------------- Substitute

#[test]
fn substitute_on_a_whole_entry_with_one_value_per_variable() {
    // `(2 + 4)^2 + 8`, unsimplified.
    let mut h = app();
    author(&mut h, "(a+b)^2 + c");
    letter(&mut h, 'u');
    for label in ["a", "b", "c"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    type_text(&mut h, "2");
    press(&mut h, Key::Tab);
    type_text(&mut h, "4");
    press(&mut h, Key::Tab);
    type_text(&mut h, "8");
    press(&mut h, Key::Enter);
    let pairs = [
        (typed("a"), typed("2")),
        (typed("b"), typed("4")),
        (typed("c"), typed("8")),
    ];
    assert_eq!(last(&h), substitute(&typed("(a+b)^2 + c"), &pairs));
    assert_eq!(h.state().status_text(), "Substitute(#1)");
}

#[test]
fn substitute_on_a_part_asks_one_value() {
    // `(a+b)^2 + c*(a+b)^2` → `2 + c*2`, `Sub(#1)`.
    let mut h = app();
    author(&mut h, "(a+b)^2 + c*(a+b)^2");
    press(&mut h, Key::ArrowRight);
    letter(&mut h, 'u');
    assert!(h.query_by_label("Value").is_some());
    type_text(&mut h, "2");
    press(&mut h, Key::Enter);
    let pairs = [(typed("(a+b)^2"), typed("2"))];
    assert_eq!(last(&h), substitute(&typed("(a+b)^2 + c*(a+b)^2"), &pairs));
    assert_eq!(h.state().status_text(), "Substitute(#1)");
    assert_eq!(h.state().mode(), Mode::Home);
}

// ---------------------------------------------------------------- arrows in a choice

/// `←`/`→` step through the options of the focused choice field, wrapping around, without
/// moving the focus.
#[test]
fn the_arrows_step_through_a_choice_and_wrap() {
    let mut h = app();
    author(&mut h, "x^2-1");
    letter(&mut h, 'f');
    assert_eq!(focus(&h), 1);
    assert_eq!(field_texts(&h)[1], "Rational");
    press(&mut h, Key::ArrowRight);
    assert_eq!(field_texts(&h)[1], "raDical");
    assert_eq!(focus(&h), 1, "an arrow does not move the focus");
    press(&mut h, Key::ArrowLeft);
    press(&mut h, Key::ArrowLeft);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(field_texts(&h)[1], "Trivial");
    press(&mut h, Key::ArrowLeft);
    assert_eq!(
        field_texts(&h)[1],
        "Complex",
        "left from the first wraps to the last"
    );
    press(&mut h, Key::ArrowRight);
    assert_eq!(
        field_texts(&h)[1],
        "Trivial",
        "right from the last wraps to the first"
    );
    press(&mut h, Key::Enter);
    assert!(matches!(
        ops(&h).as_slice(),
        [EngineOp::Factor {
            amount: FactorAmount::Trivial,
            ..
        }]
    ));
}

#[test]
fn the_arrows_leave_a_text_field_alone() {
    let mut h = app();
    author(&mut h, "x^2-1");
    letter(&mut h, 'f');
    press_mods(&mut h, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focus(&h), 0);
    let before = field_texts(&h);
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(field_texts(&h), before);
    assert_eq!(focus(&h), 0);
}

// ---------------------------------------------------------------- a click focuses

/// Clicking a form's text field lets it take the typed text, without Tab first.
#[test]
fn clicking_a_text_field_takes_the_typed_text() {
    let mut h = app();
    author(&mut h, "x^2-1");
    letter(&mut h, 'f');
    assert_eq!(focus(&h), 1);
    h.get(
        egui_kittest::kittest::By::new()
            .value("#1")
            .role(eframe::egui::accesskit::Role::TextInput),
    )
    .click();
    h.run_steps(3);
    assert_eq!(focus(&h), 0);
    type_text(&mut h, "x^2-4");
    assert_eq!(field_texts(&h)[0], "x^2-4");
}

// ---------------------------------------------------------------- the panel sizes to its form

/// The app in a small window.
fn small_app() -> App {
    egui_kittest::Harness::builder()
        .with_size([475.0, 260.0])
        .with_max_steps(60)
        .with_context_setup(acas_app::fonts::install_fonts)
        .build_ui_state(
            |ui, app: &mut acas_app::app::AkinoApp| app.show(ui),
            acas_app::app::AkinoApp::new().expect("app"),
        )
}

#[test]
fn the_form_panel_is_as_tall_as_its_form_in_a_small_window() {
    let mut h = small_app();
    letters(&mut h, "dv"); // Declare ▸ Variable…: a title and four field rows
    assert_eq!(h.state().mode(), Mode::Form);
    // The author line's top is the form panel's bottom edge.
    let author_top = h
        .query_all_by_role(eframe::egui::Role::TextInput)
        .next()
        .expect("the author line")
        .rect()
        .top();
    // The panel sizes to its content: the last field row is inside the panel, not clipped.
    let inputs: Vec<_> = h.query_all_by_role(eframe::egui::Role::TextInput).collect();
    let last_field = inputs.last().expect("the form's last field");
    assert!(
        last_field.rect().bottom() <= author_top,
        "{:?} is below the panel's bottom {author_top}",
        last_field.rect()
    );
    for label in ["Domain", "Interval"] {
        let row = h.query_all_by_label(label).next().expect(label);
        assert!(
            row.rect().bottom() <= author_top,
            "{label}: {:?} is below the panel's bottom {author_top}",
            row.rect()
        );
    }
}

// ---------------------------------------------------------------- lines above the fields

#[test]
fn the_question_about_a_file_lists_what_failed_above_the_answers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.acas");
    let mut session = acas_session::Session::new();
    session.append(
        acas_expr::build::sym("placeholder"),
        None,
        acas_session::Provenance::Authored,
    );
    let text = session
        .to_json()
        .expect("serializes")
        .replace("\"placeholder\"", "\"trace(v) := v^2\"");
    std::fs::write(&path, text).unwrap();
    let mut h = harness(
        acas_app::app::AkinoApp::new()
            .expect("app")
            .with_config(acas_app::config::ConfigDir::at(dir.path().join("config")))
            .with_open(path),
    );
    h.run_steps(3);
    let heading = h
        .get_by_label("Open s.acas: 1 entry could not be read")
        .rect();
    let line = h
        .get_by_label("#1  trace(v) := v^2  this name is reserved")
        .rect();
    let field = h.get_by_label("Unreadable entries").rect();
    assert!(heading.max.y <= line.min.y, "{heading:?} {line:?}");
    assert!(line.max.y <= field.min.y, "{line:?} {field:?}");
    for answer in ["Keep as comments", "Ignore", "Cancel"] {
        assert!(h.query_by_label(answer).is_some(), "{answer}");
    }
}
