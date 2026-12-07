//! Export LaTeX (implementation-plan P8.3; ADR 0029 §2): the whole session as a compilable
//! LaTeX document, written through the file effects.
//!
//! The document ([`latex_document`]), with `\n` line endings only:
//!
//! ```text
//! \documentclass{article}
//! \usepackage{amsmath}
//! \begin{document}
//!
//! \begin{equation*}
//! <print_latex of entry #1> \tag*{\#1}
//! \end{equation*}
//!
//! <a comment's text, escaped>
//!
//! \end{document}
//! ```
//!
//! - every entry in display order, each block followed by one blank line; an expression entry
//!   (equations and definitions included) is an `equation*` tagged with its position `\#n`, a
//!   comment a paragraph of its text with `\ # $ % & _ { } ~ ^` escaped (`\textbackslash{}`,
//!   `\#`, `\$`, `\%`, `\&`, `\_`, `\{`, `\}`, `\textasciitilde{}`, `\textasciicircum{}`);
//! - positions count comments, as `#n` does.
//!
//! The command (`export.latex`): refused with `Export LaTeX: the session is empty` when there
//! is no entry; else `ChooseFile(ExportLatex)`, suggesting the session's file with the
//! extension `.tex` (none when the session has no file). The chosen path gets `.tex` when it has
//! no extension and is written with `WriteFile { purpose: ExportLatex }`. `FileWritten` says
//! `Exported <name>` and changes neither the file, the dirty flag nor the recent list;
//! `FileFailed` says `Export LaTeX: <message>`.

use acas_expr::print_latex;
use acas_session::{Body, Session};

use crate::effect::Effect;
use crate::files::{FilePurpose, FileRequest};
use crate::state::AppState;

/// The session as a LaTeX document (see the module docs).
pub fn latex_document(session: &Session) -> String {
    let mut document =
        String::from("\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n\n");
    for (index, entry) in session.entries().iter().enumerate() {
        let position = index + 1;
        match &entry.body {
            Body::Expr(expr) => {
                document.push_str("\\begin{equation*}\n");
                document.push_str(&print_latex(expr));
                document.push_str(&format!(" \\tag*{{\\#{position}}}\n\\end{{equation*}}\n\n"));
            }
            Body::Comment(text) => {
                document.push_str(&escape_comment(text));
                document.push_str("\n\n");
            }
        }
    }
    document.push_str("\\end{document}\n");
    document
}

/// `export.latex`: asks for the file to write (see the module docs).
pub(crate) fn run(state: &mut AppState) -> Vec<Effect> {
    if state.session.entries().is_empty() {
        state.error("Export LaTeX: the session is empty");
        return Vec::new();
    }
    vec![Effect::ChooseFile(FileRequest {
        purpose: FilePurpose::ExportLatex,
        suggested: state.file.as_ref().map(|file| file.with_extension("tex")),
    })]
}

/// Escapes a comment's text for LaTeX, character by character (see the module docs).
fn escape_comment(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => escaped.push_str("\\textbackslash{}"),
            '#' => escaped.push_str("\\#"),
            '$' => escaped.push_str("\\$"),
            '%' => escaped.push_str("\\%"),
            '&' => escaped.push_str("\\&"),
            '_' => escaped.push_str("\\_"),
            '{' => escaped.push_str("\\{"),
            '}' => escaped.push_str("\\}"),
            '~' => escaped.push_str("\\textasciitilde{}"),
            '^' => escaped.push_str("\\textasciicircum{}"),
            _ => escaped.push(c),
        }
    }
    escaped
}
