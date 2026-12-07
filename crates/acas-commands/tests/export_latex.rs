//! Export LaTeX (implementation-plan P8.3; ADR 0029 §2): the whole session as a compilable
//! document, written through the file effects.

use std::path::PathBuf;

use acas_commands::export::latex_document;
use acas_commands::{
    Action, AppState, CommandId, Effect, FilePurpose, FileRequest, Registry, update,
};
use acas_expr::parser::parse;
use acas_expr::print_latex;
use acas_session::{Provenance, Session};

fn typed(s: &mut Session, text: &str) {
    let expr = parse(text, &s.parse_context()).expect("parses");
    s.append(expr, Some(text.to_string()), Provenance::Authored);
}

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &Registry::builtin(), action)
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    act(state, Action::Run(CommandId::new(id)))
}

fn p(path: &str) -> PathBuf {
    PathBuf::from(path)
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

// ---------------------------------------------------------------- the document

#[test]
fn an_empty_session_is_a_bare_document() {
    assert_eq!(
        latex_document(&Session::new()),
        "\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n\n\\end{document}\n"
    );
}

#[test]
fn each_expression_is_a_tagged_display() {
    let mut s = Session::new();
    typed(&mut s, "x^2 + 1");
    typed(&mut s, "f(x) := x/2");
    let doc = latex_document(&s);
    let first = print_latex(s.by_position(1).unwrap().expr().unwrap());
    let second = print_latex(s.by_position(2).unwrap().expr().unwrap());
    let want = format!(
        "\\documentclass{{article}}\n\\usepackage{{amsmath}}\n\\begin{{document}}\n\n\
         \\begin{{equation*}}\n{first} \\tag*{{\\#1}}\n\\end{{equation*}}\n\n\
         \\begin{{equation*}}\n{second} \\tag*{{\\#2}}\n\\end{{equation*}}\n\n\
         \\end{{document}}\n"
    );
    assert_eq!(doc, want);
}

#[test]
fn comments_are_escaped_paragraphs_and_count_as_positions() {
    let mut s = Session::new();
    s.append_comment(r"50% of a_b & {c} costs $3 #1 ~x^2 \o/".into());
    typed(&mut s, "y");
    let doc = latex_document(&s);
    assert!(
        doc.contains(
            "\n\n50\\% of a\\_b \\& \\{c\\} costs \\$3 \\#1 \\textasciitilde{}x\\textasciicircum{}2 \\textbackslash{}o/\n\n"
        ),
        "{doc}"
    );
    assert!(doc.contains("y \\tag*{\\#2}"), "{doc}");
}

#[test]
fn the_document_has_unix_line_endings_only() {
    let mut s = Session::new();
    s.append_comment("line".into());
    typed(&mut s, "a = b");
    assert!(!latex_document(&s).contains('\r'));
}

// ---------------------------------------------------------------- the command

fn with_entry() -> AppState {
    let mut state = AppState::new();
    typed(&mut state.session, "x + 1");
    state
}

#[test]
fn export_latex_is_available_and_asks_for_a_tex_file() {
    assert!(Registry::builtin().is_available("export.latex"));
    let mut state = with_entry();
    assert_eq!(
        run(&mut state, "export.latex"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::ExportLatex,
            suggested: None
        })]
    );
}

#[test]
fn the_suggestion_is_the_sessions_file_as_tex() {
    let mut state = with_entry();
    state.file = Some(p("/w/a.acas"));
    assert_eq!(
        run(&mut state, "export.latex"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::ExportLatex,
            suggested: Some(p("/w/a.tex"))
        })]
    );
}

#[test]
fn an_empty_session_is_refused() {
    let mut state = AppState::new();
    assert!(run(&mut state, "export.latex").is_empty());
    assert_eq!(status(&state), "Export LaTeX: the session is empty");
}

#[test]
fn the_chosen_file_gets_the_document() {
    let mut state = with_entry();
    run(&mut state, "export.latex");
    let effects = act(
        &mut state,
        Action::FileChosen(FilePurpose::ExportLatex, Some(p("/w/out"))),
    );
    assert_eq!(
        effects,
        [Effect::WriteFile {
            path: p("/w/out.tex"),
            text: latex_document(&state.session),
            purpose: FilePurpose::ExportLatex
        }]
    );
}

#[test]
fn a_finished_export_says_so_and_changes_nothing_else() {
    let mut state = with_entry();
    let dirty = state.dirty();
    run(&mut state, "export.latex");
    act(
        &mut state,
        Action::FileChosen(FilePurpose::ExportLatex, Some(p("/w/out.tex"))),
    );
    let effects = act(
        &mut state,
        Action::FileWritten(FilePurpose::ExportLatex, p("/w/out.tex")),
    );
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(status(&state), "Exported out.tex");
    assert_eq!(state.file, None);
    assert_eq!(state.dirty(), dirty);
    assert!(state.recent.is_empty());
}

#[test]
fn a_failed_export_says_why() {
    let mut state = with_entry();
    act(
        &mut state,
        Action::FileFailed(FilePurpose::ExportLatex, p("/w/out.tex"), "denied".into()),
    );
    assert_eq!(status(&state), "Export LaTeX: denied");
}
