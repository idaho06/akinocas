//! The which-key popup (implementation-plan P6.6; interaction.md §6; ADR 0027 §19): after a
//! prefix key has been pending for 300 ms, a small floating area above the status line lists its
//! continuations from the key map (`D Differentiate`, `I Integrate`, …). It never takes the
//! focus and closes on the next key or `Esc`.
//!
//! The harness advances egui's clock by 0.25 s a frame, so one frame after the press is too
//! soon and two are enough.

mod common;
use common::*;

use acas_commands::Mode;
use eframe::egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;

/// The calculus continuations of `C`, as the popup's rows read.
const CALCULUS: &[&str] = &[
    "D Differentiate",
    "I Integrate",
    "L Limit",
    "T Taylor",
    "S Sum",
    "P Product",
];

/// Presses a letter as typed (key down, text, key up) and runs exactly `frames` frames.
fn letter_frames(h: &mut App, c: char, frames: usize) {
    let key = Key::from_name(&c.to_ascii_uppercase().to_string()).expect("letter key");
    for event in [
        Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        Event::Text(c.to_string()),
        Event::Key {
            key,
            physical_key: Some(key),
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
    ] {
        h.event(event);
    }
    h.step();
    for _ in 1..frames {
        h.step();
    }
}

fn shows(h: &App, label: &str) -> bool {
    h.query_by_label(label).is_some()
}

#[test]
fn a_pending_prefix_lists_its_continuations() {
    let mut h = app();
    author(&mut h, "x^2");
    letter_frames(&mut h, 'c', 3);
    for row in CALCULUS {
        assert!(shows(&h, row), "{row}");
    }
}

#[test]
fn the_matrix_prefix_lists_the_matrix_commands() {
    let mut h = app();
    author(&mut h, "[[1,2],[3,4]]");
    letter_frames(&mut h, 'm', 3);
    for row in [
        "D Determinant",
        "I Inverse",
        "T Transpose",
        "E Eigenvalues",
        "R Row reduce",
    ] {
        assert!(shows(&h, row), "{row}");
    }
}

#[test]
fn the_popup_waits_before_showing() {
    // 300 ms (P): fast typists never see it flash.
    let mut h = app();
    author(&mut h, "x^2");
    letter_frames(&mut h, 'c', 1);
    assert!(!shows(&h, "D Differentiate"), "too soon");
    h.step();
    h.step();
    assert!(shows(&h, "D Differentiate"));
}

#[test]
fn the_next_key_closes_it_and_runs_the_command() {
    let mut h = app();
    author(&mut h, "x^2");
    letter_frames(&mut h, 'c', 3);
    letter(&mut h, 'd');
    assert!(!shows(&h, "D Differentiate"));
    assert_eq!(h.state().mode(), Mode::Form, "the popup took no key");
}

#[test]
fn esc_closes_it() {
    let mut h = app();
    author(&mut h, "x^2");
    letter_frames(&mut h, 'c', 3);
    press(&mut h, Key::Escape);
    assert!(!shows(&h, "D Differentiate"));
    assert_eq!(h.state().mode(), Mode::Home);
    h.run_steps(3);
    assert!(!shows(&h, "D Differentiate"), "it stays closed");
}

#[test]
fn there_is_no_popup_without_a_prefix() {
    let mut h = app();
    author(&mut h, "x^2");
    h.run_steps(4);
    for row in CALCULUS {
        assert!(!shows(&h, row), "{row}");
    }
}

#[test]
fn the_popup_never_takes_the_focus() {
    let mut h = app();
    author(&mut h, "x^2");
    letter_frames(&mut h, 'c', 3);
    assert!(shows(&h, "D Differentiate"));
    assert_eq!(h.ctx.memory(|m| m.focused()), None);
}

#[test]
fn every_row_is_one_line() {
    // The owner's P6.6 live check: `D Differentiate` wrapped onto two lines.
    let mut h = app();
    author(&mut h, "x^2");
    letter_frames(&mut h, 'c', 3);
    let height = |label: &str| h.get_by_label(label).rect().height();
    let line = height("S Sum");
    for row in CALCULUS {
        assert_eq!(height(row), line, "{row}");
    }
}

#[test]
fn a_mode_change_outside_the_key_machine_drops_a_pending_prefix() {
    // ADR 0030 (implementation-plan R11a): `C` is pending when a click opens the menu bar;
    // back in Home, `D` must not complete the stale `C D` (Differentiate).
    let mut h = app();
    author(&mut h, "x^2");
    letter(&mut h, 'c');
    h.get_by_label("Algebra").click();
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Menu);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
    letter(&mut h, 'd');
    assert_ne!(
        h.state().form().map(|f| f.command.as_str().to_string()),
        Some("calculus.diff".to_string()),
        "the stale prefix completed"
    );
}
