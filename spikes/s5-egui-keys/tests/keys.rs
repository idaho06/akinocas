//! Spike S5 automated checks (K2–K4, K6, K7, K8 logic) with `egui_kittest`.
//!
//! These inject synthetic events, so they prove the keyboard layer's logic on egui 0.38, not the
//! behaviour of Wayland, Windows or the Spanish layout (that is the owner's live check).
//! Each real key press is simulated as `Key down`, `Text`, `Key up`, the order egui-winit sends.

use eframe::egui::{Event, Id, Key, Modifiers};
use egui_kittest::Harness;
use s5_egui_keys::{AUTHOR_ID, FORM_EXPR_ID, FORM_VAR_ID, Mode, Probe};

fn harness() -> Harness<'static, Probe> {
    Harness::builder()
        .with_size([1400.0, 800.0])
        .with_step_dt(0.05)
        .with_max_steps(40)
        .build_ui_state(|ui, p: &mut Probe| p.show(ui), Probe::default())
}

fn key_event(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    }
}

/// One key press with optional text, then a few frames.
fn press_with(h: &mut Harness<'_, Probe>, key: Key, mods: Modifiers, text: Option<&str>) {
    h.event(key_event(key, true, mods));
    if let Some(t) = text {
        h.event(Event::Text(t.into()));
    }
    h.event(key_event(key, false, mods));
    h.run_steps(3);
}

fn press(h: &mut Harness<'_, Probe>, key: Key) {
    press_with(h, key, Modifiers::NONE, None);
}

/// A letter key as typed: Key + Text.
fn letter(h: &mut Harness<'_, Probe>, c: char) {
    let key = Key::from_name(&c.to_ascii_uppercase().to_string()).expect("letter key");
    press_with(h, key, Modifiers::NONE, Some(&c.to_string()));
}

fn type_text(h: &mut Harness<'_, Probe>, s: &str) {
    for c in s.chars() {
        h.event(Event::Text(c.to_string()));
    }
    h.run_steps(2);
}

fn focused(h: &Harness<'_, Probe>) -> Option<Id> {
    h.ctx.memory(|m| m.focused())
}

fn cmds(h: &Harness<'_, Probe>) -> Vec<String> {
    h.state().commands.clone()
}

// --- K3: Home mode ------------------------------------------------------------------------------

#[test]
fn k3_home_letters_run_commands_and_never_reach_the_author_line() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 's');
    letter(&mut h, 'e');
    assert_eq!(cmds(&h), ["algebra.simplify", "algebra.expand"]);
    assert_eq!(h.state().mode, Mode::Home);
    assert_eq!(h.state().author, "");
    assert_eq!(focused(&h), None);
}

#[test]
fn k3_alt_letter_is_not_a_home_letter() {
    // egui's `consume_key(NONE, S)` would also match Alt+S; our exact matcher must not.
    let mut h = harness();
    h.run_steps(2);
    press_with(&mut h, Key::S, Modifiers::ALT, None);
    assert!(!cmds(&h).iter().any(|c| c == "algebra.simplify"));
}

#[test]
fn k3_question_mark_is_matched_by_its_text() {
    // On a Spanish keyboard `?` is Shift+' ; the logical key may not be Key::Questionmark.
    let mut h = harness();
    h.run_steps(2);
    press_with(&mut h, Key::Quote, Modifiers::SHIFT, Some("?"));
    assert_eq!(cmds(&h), ["help.keys"]);
}

#[test]
fn k3_arrows_move_the_highlight() {
    let mut h = harness();
    h.run_steps(2);
    press(&mut h, Key::ArrowUp);
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.state().highlight, 0);
    press(&mut h, Key::End);
    assert_eq!(h.state().highlight, 2);
}

// --- K4: Author line ----------------------------------------------------------------------------

#[test]
fn k4_a_focuses_the_author_line_without_typing_a() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'a');
    assert_eq!(h.state().mode, Mode::Author);
    assert_eq!(focused(&h), Some(Id::unique(AUTHOR_ID)));
    assert_eq!(h.state().author, "");
}

#[test]
fn k4_a_text_arriving_one_frame_later_is_still_swallowed() {
    let mut h = harness();
    h.run_steps(2);
    h.event(key_event(Key::A, true, Modifiers::NONE));
    h.run_steps(1);
    h.event(Event::Text("a".into()));
    h.event(key_event(Key::A, false, Modifiers::NONE));
    h.run_steps(2);
    assert_eq!(h.state().author, "");
}

#[test]
fn k4_typing_then_enter_adds_an_entry_and_returns_home() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'a');
    type_text(&mut h, "x^2-1");
    assert_eq!(h.state().author, "x^2-1");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode, Mode::Home);
    assert_eq!(h.state().entries.last().map(String::as_str), Some("x^2-1"));
    assert_eq!(cmds(&h), ["author.start", "author.accept"]);
    assert_ne!(focused(&h), Some(Id::unique(AUTHOR_ID)));
}

#[test]
fn k4_ctrl_enter_is_told_apart_from_enter() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'a');
    type_text(&mut h, "38*42");
    press_with(&mut h, Key::Enter, Modifiers::CTRL, None);
    assert_eq!(cmds(&h), ["author.start", "author.accept_simplify"]);
}

#[test]
fn k4_esc_cancels_and_keys_work_again_in_home() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'a');
    type_text(&mut h, "zz");
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode, Mode::Home);
    letter(&mut h, 's');
    assert_eq!(
        cmds(&h),
        ["author.start", "author.cancel", "algebra.simplify"]
    );
    assert_eq!(h.state().entries.len(), 3);
}

#[test]
fn k4_tab_keeps_the_focus_in_the_author_line() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'a');
    press(&mut h, Key::Tab);
    assert_eq!(h.state().mode, Mode::Author);
    assert_eq!(focused(&h), Some(Id::unique(AUTHOR_ID)));
}

#[test]
fn k4_letters_in_the_author_line_are_text_not_commands() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'a');
    letter(&mut h, 's');
    letter(&mut h, 'e');
    assert_eq!(h.state().author, "se");
    assert_eq!(cmds(&h), ["author.start"]);
}

#[test]
fn k4_f3_and_f4_insert_the_highlighted_entry_at_the_cursor() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'a');
    type_text(&mut h, "1+");
    press(&mut h, Key::F4);
    assert_eq!(h.state().author, "1+(2*x*sin(x) + x^2*cos(x))");
}

// --- K6: which-key ------------------------------------------------------------------------------

#[test]
fn k6_prefix_c_shows_which_key_after_the_delay_then_runs_the_command() {
    let mut h = harness();
    h.run_steps(2);
    h.event(key_event(Key::C, true, Modifiers::NONE));
    h.event(Event::Text("c".into()));
    h.run_steps(1);
    assert_eq!(h.state().mode, Mode::Prefix);
    assert!(
        !h.state().which_key_visible,
        "must not flash for fast typists"
    );
    h.run_steps(8); // 0.4 s at 0.05 s per step
    assert!(h.state().which_key_visible);
    letter(&mut h, 'd');
    assert_eq!(cmds(&h), ["calculus.diff"]);
    assert_eq!(h.state().mode, Mode::Home);
    assert!(!h.state().which_key_visible);
}

#[test]
fn k6_prefix_namespaces_letters_and_esc_cancels() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'c');
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode, Mode::Home);
    letter(&mut h, 'c');
    letter(&mut h, 's'); // C S is unbound in the spike: must not run Simplify
    assert!(cmds(&h).is_empty());
}

// --- K7: form -----------------------------------------------------------------------------------

#[test]
fn k7_form_opens_focused_without_typing_f() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'f');
    assert_eq!(h.state().mode, Mode::Form);
    assert_eq!(focused(&h), Some(Id::unique(FORM_EXPR_ID)));
    assert_eq!(h.state().form.as_ref().map(|f| f.expr.as_str()), Some("#3"));
}

#[test]
fn k7_enter_alone_runs_with_defaults() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'f');
    press(&mut h, Key::Enter);
    assert_eq!(
        cmds(&h),
        ["algebra.factor", "algebra.factor(#3, Rational, x)"]
    );
    assert_eq!(h.state().mode, Mode::Home);
}

#[test]
fn k7_tab_selection_letter_and_ctrl_enter() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'f');
    press(&mut h, Key::Tab);
    assert_eq!(h.state().form.as_ref().map(|f| f.field), Some(1));
    assert_eq!(focused(&h), None);
    letter(&mut h, 'd'); // raDical, then the next field
    let f = h.state().form.as_ref().expect("form open");
    assert_eq!((f.amount, f.field), (3, 2));
    assert_eq!(focused(&h), Some(Id::unique(FORM_VAR_ID)));
    assert_eq!(f.var, "x", "the letter must not reach the variable field");
    press_with(&mut h, Key::Tab, Modifiers::SHIFT, None);
    assert_eq!(h.state().form.as_ref().map(|f| f.field), Some(1));
    press_with(&mut h, Key::Enter, Modifiers::CTRL, None);
    assert_eq!(
        cmds(&h),
        ["algebra.factor", "algebra.factor(#3, raDical, x)+simplify"]
    );
}

#[test]
fn k7_home_keys_are_dead_while_the_form_is_open_and_esc_cancels() {
    let mut h = harness();
    h.run_steps(2);
    letter(&mut h, 'f');
    letter(&mut h, 's'); // typed into the expression field, not Simplify
    assert_eq!(
        h.state().form.as_ref().map(|f| f.expr.as_str()),
        Some("#3s")
    );
    press(&mut h, Key::Escape);
    assert_eq!(cmds(&h), ["algebra.factor", "form.cancel"]);
    assert_eq!(h.state().mode, Mode::Home);
}

// --- K1/K2: menus -------------------------------------------------------------------------------

#[test]
fn k1_f10_opens_the_first_menu_and_f10_closes_it() {
    let mut h = harness();
    h.run_steps(2);
    press(&mut h, Key::F10);
    assert_eq!(h.state().mode, Mode::Menu);
    assert_eq!(h.state().open_menu_index(&h.ctx), Some(0));
    press(&mut h, Key::F10);
    assert_eq!(h.state().mode, Mode::Home);
    assert_eq!(h.state().open_menu_index(&h.ctx), None);
}

#[test]
fn k1_alt_alone_toggles_the_menu_bar() {
    let mut h = harness();
    h.run_steps(2);
    press_with(&mut h, Key::AltLeft, Modifiers::ALT, None);
    assert_eq!(h.state().open_menu_index(&h.ctx), Some(0));
    press_with(&mut h, Key::AltLeft, Modifiers::ALT, None);
    assert_eq!(h.state().mode, Mode::Home);
}

#[test]
fn k1_alt_letter_opens_that_menu_and_alt_is_not_alone_then() {
    let mut h = harness();
    h.run_steps(2);
    h.event(key_event(Key::AltLeft, true, Modifiers::ALT));
    h.event(key_event(Key::C, true, Modifiers::ALT));
    h.event(key_event(Key::C, false, Modifiers::ALT));
    h.event(key_event(Key::AltLeft, false, Modifiers::NONE));
    h.run_steps(3);
    assert_eq!(h.state().open_menu_index(&h.ctx), Some(2), "Calculus");
    assert_eq!(h.state().mode, Mode::Menu);
}

#[test]
fn k2_right_left_switch_menus_and_a_mnemonic_runs_the_item() {
    let mut h = harness();
    h.run_steps(2);
    press(&mut h, Key::F10);
    press(&mut h, Key::ArrowRight);
    assert_eq!(h.state().open_menu_index(&h.ctx), Some(1), "Algebra");
    press(&mut h, Key::ArrowLeft);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(h.state().open_menu_index(&h.ctx), Some(4), "wraps to Help");
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowRight);
    letter(&mut h, 'l'); // soLve
    assert_eq!(cmds(&h), ["algebra.solve"]);
    assert_eq!(h.state().mode, Mode::Home);
    assert_eq!(h.state().open_menu_index(&h.ctx), None);
}

#[test]
fn k2_built_in_arrows_and_enter_run_an_item() {
    let mut h = harness();
    h.run_steps(2);
    press(&mut h, Key::F10); // File, first item focused
    press(&mut h, Key::ArrowDown); // Open…
    press(&mut h, Key::ArrowDown); // Save
    press(&mut h, Key::Enter);
    assert_eq!(cmds(&h), ["session.save"]);
}

#[test]
fn k2_esc_closes_the_menu() {
    let mut h = harness();
    h.run_steps(2);
    press(&mut h, Key::F10);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().open_menu_index(&h.ctx), None);
    assert_eq!(h.state().mode, Mode::Home);
}

#[test]
fn k2_a_menu_item_that_opens_a_form_closes_the_menu() {
    // Live run 2026-12-03: Alt+A, F opened the form but left Algebra open behind it.
    let mut h = harness();
    h.run_steps(2);
    press_with(&mut h, Key::A, Modifiers::ALT, Some("a"));
    letter(&mut h, 'f');
    assert_eq!(h.state().mode, Mode::Form);
    assert_eq!(h.state().open_menu_index(&h.ctx), None);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode, Mode::Home);
    letter(&mut h, 'a');
    assert_eq!(h.state().mode, Mode::Author);
}

// --- K8: AltGr as Ctrl+Alt (Windows) ------------------------------------------------------------

#[test]
fn k8_ctrl_alt_chords_never_run_commands() {
    // Windows reports AltGr+7 (`|` on es) as Ctrl+Alt+7 plus Text "|".
    let mut h = harness();
    h.run_steps(2);
    let ctrl_alt = Modifiers {
        ctrl: true,
        alt: true,
        command: true,
        ..Modifiers::NONE
    };
    press_with(&mut h, Key::S, ctrl_alt, None);
    press_with(&mut h, Key::Num7, ctrl_alt, Some("|"));
    assert!(cmds(&h).is_empty());
    assert_eq!(h.state().open_menu_index(&h.ctx), None);
}
