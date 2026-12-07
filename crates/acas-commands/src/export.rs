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

use acas_session::Session;

use crate::effect::Effect;
use crate::state::AppState;

/// The session as a LaTeX document (see the module docs).
pub fn latex_document(session: &Session) -> String {
    let _ = session;
    todo!("P8.3")
}

/// `export.latex`: asks for the file to write (see the module docs).
pub(crate) fn run(state: &mut AppState) -> Vec<Effect> {
    let _ = state;
    todo!("P8.3")
}
