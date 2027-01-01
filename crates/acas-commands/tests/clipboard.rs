//! The clipboard commands: Copy entry, Copy as MathML, Copy session as text and Copy plot as image.

use acas_commands::{Action, AppState, CommandId, CopyFormat, Effect, Registry, update};
use acas_expr::parser::parse;
use acas_expr::print::mathml::MathTheme;
use acas_expr::{print_canonical, print_mathml};
use acas_session::{Curve, PanePlace, Provenance};

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

fn with_entries(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr = parse(text, &state.session.parse_context()).expect("parses");
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

// ---------------------------------------------------------------- copy as MathML

#[test]
fn copy_as_mathml_copies_the_entry_without_a_highlight() {
    let mut state = with_entries(&["x^2 + 1"]);
    let expr = state
        .session
        .by_position(1)
        .unwrap()
        .expr()
        .unwrap()
        .clone();
    let want = print_mathml(&expr, None, &MathTheme::default());
    assert!(want.starts_with("<math"));
    assert_eq!(
        run(&mut state, "entry.copy_mathml"),
        [Effect::CopyText(want)]
    );
}

#[test]
fn copy_as_mathml_copies_the_selected_part() {
    let mut state = with_entries(&["a+b^2"]);
    run(&mut state, "select.start");
    run(&mut state, "select.next");
    let part = parse("b^2", &state.session.parse_context()).unwrap();
    assert_eq!(
        run(&mut state, "entry.copy_mathml"),
        [Effect::CopyText(print_mathml(
            &part,
            None,
            &MathTheme::default()
        ))]
    );
}

#[test]
fn copy_as_mathml_needs_an_expression() {
    let mut state = AppState::new();
    assert!(run(&mut state, "entry.copy_mathml").is_empty());
}

// ---------------------------------------------------------------- copy as LibreOffice formula

#[test]
fn copy_as_libreoffice_formula_copies_the_entry() {
    let mut state = with_entries(&["x^2 + 1"]);
    assert_eq!(
        run(&mut state, "entry.copy_starmath"),
        [Effect::CopyText("x^{2} + 1".to_string())]
    );
}

#[test]
fn copy_as_libreoffice_formula_copies_the_selected_part() {
    let mut state = with_entries(&["a+b^2"]);
    run(&mut state, "select.start");
    run(&mut state, "select.next");
    assert_eq!(
        run(&mut state, "entry.copy_starmath"),
        [Effect::CopyText("b^{2}".to_string())]
    );
}

#[test]
fn copy_as_libreoffice_formula_needs_an_expression() {
    let mut state = AppState::new();
    assert!(run(&mut state, "entry.copy_starmath").is_empty());
}

#[test]
fn a_declaration_is_copied_as_a_libreoffice_formula() {
    let mut state = with_entries(&["p :∈ Real (0, ∞)"]);
    assert_eq!(
        run(&mut state, "entry.copy_starmath"),
        [Effect::CopyText(
            "p : in setR ~ left ( 0 , infinity right )".to_string()
        )]
    );
}

#[test]
fn a_declaration_is_copied_as_mathml() {
    let mut state = with_entries(&["p :∈ Real (0, ∞)"]);
    let expr = state
        .session
        .by_position(1)
        .unwrap()
        .expr()
        .unwrap()
        .clone();
    assert_eq!(
        run(&mut state, "entry.copy_mathml"),
        [Effect::CopyText(print_mathml(
            &expr,
            None,
            &MathTheme::default()
        ))]
    );
}

// ---------------------------------------------------------------- copy entry

/// What `entry.copy` puts on the clipboard for the last of `entries` with the preference
/// `format`.
fn copy_entry_as(format: CopyFormat, entries: &[&str]) -> Vec<Effect> {
    let mut state = with_entries(entries);
    state.prefs.copy_format = format;
    run(&mut state, "entry.copy")
}

#[test]
fn copy_entry_writes_the_preferred_format() {
    for (format, command) in [
        (CopyFormat::Latex, "entry.copy_latex"),
        (CopyFormat::MathMl, "entry.copy_mathml"),
        (CopyFormat::Text, "entry.copy_text"),
        (CopyFormat::LibreOffice, "entry.copy_starmath"),
    ] {
        for entry in ["x^2/2", "p :∈ Real (0, ∞)"] {
            let want = run(&mut with_entries(&[entry]), command);
            assert!(!want.is_empty(), "{command} {entry}");
            assert_eq!(copy_entry_as(format, &[entry]), want, "{format:?} {entry}");
        }
    }
}

#[test]
fn copy_entry_copies_the_selected_part() {
    let mut state = with_entries(&["a+b^2"]);
    state.prefs.copy_format = CopyFormat::LibreOffice;
    run(&mut state, "select.start");
    run(&mut state, "select.next");
    assert_eq!(
        run(&mut state, "entry.copy"),
        [Effect::CopyText("b^{2}".to_string())]
    );
}

#[test]
fn copy_entry_copies_a_comment_as_latex_or_else_as_typed() {
    let comment = |format| {
        let mut state = AppState::new();
        state.prefs.copy_format = format;
        state.highlight = Some(state.session.append_comment("# **Big** one".to_string()));
        state
    };
    for (format, command) in [
        (CopyFormat::Latex, "entry.copy_latex"),
        (CopyFormat::MathMl, "entry.copy_text"),
        (CopyFormat::Text, "entry.copy_text"),
        (CopyFormat::LibreOffice, "entry.copy_text"),
    ] {
        let want = run(&mut comment(format), command);
        assert!(!want.is_empty(), "{command}");
        assert_eq!(run(&mut comment(format), "entry.copy"), want, "{format:?}");
    }
}

#[test]
fn copy_entry_needs_an_entry() {
    let mut state = AppState::new();
    assert!(run(&mut state, "entry.copy").is_empty());
    assert_eq!(
        state.status_text(&Registry::builtin()),
        "Copy entry: no entry highlighted"
    );
}

// ---------------------------------------------------------------- copy session as text

#[test]
fn copy_session_copies_every_entry_one_per_line() {
    let mut state = with_entries(&["x^2 + 1", "f(x) := 2x"]);
    state.session.append_comment("a note".into());
    let lines: Vec<String> = state
        .session
        .entries()
        .iter()
        .map(|e| match e.expr() {
            Some(expr) => print_canonical(expr),
            None => "a note".to_string(),
        })
        .collect();
    assert_eq!(
        run(&mut state, "session.copy_text"),
        [Effect::CopyText(lines.join("\n"))]
    );
}

#[test]
fn copy_session_of_an_empty_session_says_so() {
    let mut state = AppState::new();
    assert!(run(&mut state, "session.copy_text").is_empty());
    assert_eq!(status(&state), "Copy session: the session is empty");
}

// ---------------------------------------------------------------- copy plot as image

fn plotted(pane: PanePlace) -> AppState {
    let mut state = AppState::new();
    let expr = parse("x^2", &state.session.parse_context()).unwrap();
    state.session.add_curve(Curve {
        expr,
        source: None,
        range: None,
        discrete: None,
        domain: Vec::new(),
    });
    state.session.set_pane(pane);
    state
}

#[test]
fn copy_plot_asks_the_app_for_the_panes_picture() {
    let mut state = plotted(PanePlace::Beside);
    assert_eq!(run(&mut state, "plot.copy_image"), [Effect::CopyPlotImage]);
}

#[test]
fn copy_plot_is_refused_without_curves_or_with_the_pane_hidden() {
    let mut state = AppState::new();
    assert!(run(&mut state, "plot.copy_image").is_empty());
    assert_eq!(status(&state), "Copy plot: nothing to copy");
    let mut state = plotted(PanePlace::Hidden);
    assert!(run(&mut state, "plot.copy_image").is_empty());
    assert_eq!(status(&state), "Copy plot: show the plot pane first");
}
