//! Comments in the text outputs: Copy session as text, Copy as text, Copy as LaTeX, Copy as
//! MathML and the LaTeX export keep a comment's markup and show its links as current positions.

use acas_commands::export::{comment_latex, latex_document};
use acas_commands::{Action, AppState, CommandId, Effect, Registry, update};
use acas_expr::parser::parse;
use acas_session::{EntryId, Provenance, Session, parse_comment};

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

fn typed(session: &mut Session, text: &str) -> EntryId {
    let expr = parse(text, &session.parse_context()).expect("parses");
    session.append(expr, Some(text.to_string()), Provenance::Authored)
}

/// A state holding the expression `x` as #1 and the comment `stored` as #2, highlighted.
fn with_comment(stored: &str) -> AppState {
    let mut state = AppState::new();
    typed(&mut state.session, "x");
    let note = state.session.append_comment(stored.to_string());
    state.highlight = Some(note);
    state
}

fn latex_of(stored: &str, session: &Session) -> String {
    comment_latex(&parse_comment(stored), session)
}

// ---------------------------------------------------------------- the text outputs

#[test]
fn copy_session_shows_a_comment_with_its_links_as_current_positions() {
    let mut state = AppState::new();
    let first = typed(&mut state.session, "x^2");
    state
        .session
        .append_comment(format!("see **#{{{}}}**", first.0));
    state.session.move_to(first, 2).expect("moves");
    assert_eq!(
        run(&mut state, "session.copy_text"),
        [Effect::CopyText("see **#2**\nx^2".to_string())]
    );
}

#[test]
fn copy_as_text_copies_a_comment_as_typed() {
    let mut state = with_comment("note #{1} and *it*");
    assert_eq!(
        run(&mut state, "entry.copy_text"),
        [Effect::CopyText("note #1 and *it*".to_string())]
    );
}

#[test]
fn copy_as_latex_copies_a_comment_as_latex() {
    let mut state = with_comment("# **Big** #{1}");
    assert_eq!(
        run(&mut state, "entry.copy_latex"),
        [Effect::CopyText("{\\Large \\textbf{Big} \\#1}".to_string())]
    );
}

#[test]
fn copy_as_mathml_still_refuses_a_comment() {
    let mut state = with_comment("note");
    assert!(run(&mut state, "entry.copy_mathml").is_empty());
    assert_eq!(status(&state), "Copy as MathML: the entry is a comment");
}

#[test]
fn copy_as_libreoffice_formula_refuses_a_comment() {
    let mut state = with_comment("note");
    assert!(run(&mut state, "entry.copy_starmath").is_empty());
    assert_eq!(
        status(&state),
        "Copy as LibreOffice formula: the entry is a comment"
    );
}

#[test]
fn the_copies_still_need_a_highlighted_entry() {
    let mut state = AppState::new();
    assert!(run(&mut state, "entry.copy_text").is_empty());
    assert_eq!(status(&state), "Copy as text: no entry highlighted");
    assert!(run(&mut state, "entry.copy_latex").is_empty());
    assert_eq!(status(&state), "Copy as LaTeX: no entry highlighted");
}

// ---------------------------------------------------------------- the comment's LaTeX

#[test]
fn a_comment_is_written_as_latex() {
    let mut s = Session::new();
    typed(&mut s, "x");
    typed(&mut s, "y");
    for (stored, expected) in [
        ("", ""),
        ("plain", "plain"),
        (
            "a **b** *c* ***d***",
            "a \\textbf{b} \\emph{c} \\textbf{\\emph{d}}",
        ),
        (
            "50% of a_b & {c} $3 ~x^2",
            "50\\% of a\\_b \\& \\{c\\} \\$3 \\textasciitilde{}x\\textasciicircum{}2",
        ),
        (r"a \* b \\ c", "a * b \\textbackslash{} c"),
        ("# #1 literal", "{\\Large \\#1 literal}"),
        ("see #{1} and #{2}", "see \\#1 and \\#2"),
        ("see #{99}", "see \\#?"),
        ("# Title", "{\\Large Title}"),
        ("## Sub **x**", "{\\large Sub \\textbf{x}}"),
        ("->mid<-", "\\begin{center}mid\\end{center}"),
        ("# ->T<-", "\\begin{center}{\\Large T}\\end{center}"),
        (
            "## ->S #{1}<-",
            "\\begin{center}{\\large S \\#1}\\end{center}",
        ),
    ] {
        assert_eq!(latex_of(stored, &s), expected, "{stored:?}");
    }
}

#[test]
fn a_multiplication_sign_in_a_comment_is_not_emphasis_in_latex() {
    let s = Session::new();
    assert_eq!(latex_of("a 6*x + 11*y b", &s), "a 6*x + 11*y b");
    assert_eq!(
        latex_of("f(x) = 6*x and *this* matters", &s),
        "f(x) = 6*x and \\emph{this} matters"
    );
}

#[test]
fn a_link_to_a_deleted_entry_is_written_as_a_question_mark() {
    let mut s = Session::new();
    let first = typed(&mut s, "x");
    typed(&mut s, "y");
    s.delete(first).expect("deletes");
    assert_eq!(latex_of("#{1} and #{2}", &s), "\\#? and \\#1");
}

#[test]
fn the_export_writes_a_comment_with_its_markup() {
    let mut s = Session::new();
    typed(&mut s, "x");
    s.append_comment("# **Hi** #{1}".to_string());
    let doc = latex_document(&s);
    assert!(doc.contains("\n\n{\\Large \\textbf{Hi} \\#1}\n\n"), "{doc}");
    assert!(doc.contains("x \\tag*{\\#1}"), "{doc}");
}
