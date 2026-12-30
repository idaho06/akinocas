//! Export LaTeX: the whole session as a compilable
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
//! <a comment's paragraph>
//!
//! \end{document}
//! ```
//!
//! - every entry in display order, each block followed by one blank line; an expression entry
//!   (equations and definitions included) is an `equation*` tagged with its position `\#n`, a
//!   comment a paragraph of its markup as LaTeX (see [`comment_latex`]);
//! - positions count comments, as `#n` does.
//!
//! The command (`export.latex`): refused with `Export LaTeX: the session is empty` when there
//! is no entry; else `ChooseFile(ExportLatex)`, suggesting the session's file with the
//! extension `.tex` (none when the session has no file). The chosen path gets `.tex` when it has
//! no extension and is written with `WriteFile { purpose: ExportLatex }`. `FileWritten` says
//! `Exported <name>` and changes neither the file, the dirty flag nor the recent list;
//! `FileFailed` says `Export LaTeX: <message>`.
//!
//! The dialog is asked for through `crate::files::choose`, so only one file dialog is open at
//! a time: a second request while one is open is refused with
//! `A file dialog is already open`.

use std::fmt::Write as _;
use std::path::PathBuf;

use acas_expr::print_latex_in;
use acas_session::{
    Body, CommentAlign, CommentDoc, CommentSize, CommentSpan, PanePlace, Session, parse_comment,
};

use crate::display::display_style;
use crate::effect::Effect;
use crate::files::{self, FilePurpose, with_default_extension};
use crate::state::AppState;

/// The session as a LaTeX document (see the module docs), every expression written in the
/// session's output base (see [`display_style`]).
pub fn latex_document(session: &Session) -> String {
    let style = display_style(session.settings(), 6);
    let mut document =
        String::from("\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n\n");
    for (index, entry) in session.entries().iter().enumerate() {
        let position = index + 1;
        // Writing into a `String` cannot fail.
        let _ = match &entry.body {
            Body::Expr(expr) => write!(
                document,
                "\\begin{{equation*}}\n{} \\tag*{{\\#{position}}}\n\\end{{equation*}}\n\n",
                print_latex_in(expr, &style)
            ),
            Body::Comment(text) => {
                write!(document, "{}\n\n", stored_comment_latex(text, session))
            }
        };
    }
    document.push_str("\\end{document}\n");
    document
}

/// `export.latex`: asks for the file to write (see the module docs).
pub(crate) fn run(state: &mut AppState) -> Vec<Effect> {
    let empty = state.session.entries().is_empty();
    let refusal = state.tr("msg-session-empty", "the session is empty");
    choose_export(state, FilePurpose::ExportLatex, empty, &refusal)
}

/// Asks for the file of the export `purpose`, suggesting the session's file with the purpose's
/// extension — or, when `empty`, refuses with `<label>: <refusal>`. The dialog goes through
/// [`files::choose`], so only one file dialog is open at a time.
fn choose_export(
    state: &mut AppState,
    purpose: FilePurpose,
    empty: bool,
    refusal: &str,
) -> Vec<Effect> {
    if empty {
        let label = purpose.label_in(state.lang());
        state.error(format!("{label}: {refusal}"));
        return Vec::new();
    }
    files::choose(state, purpose)
}

/// Escapes a string for LaTeX, character by character: `\ # $ % & _ { } ~ ^` become
/// `\textbackslash{}`, `\#`, `\$`, `\%`, `\&`, `\_`, `\{`, `\}`, `\textasciitilde{}`,
/// `\textasciicircum{}`.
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

/// A comment ([`CommentDoc`]) as LaTeX, written by the LaTeX export and Copy as LaTeX: each
/// text span escaped (see `escape_comment`) and wrapped for its style, each link as the
/// entry's current position — a link stores the entry's id, so it follows the entry as
/// positions shift (`\#?` when the entry was deleted) — the spans concatenated into one
/// paragraph, wrapped for the size and alignment. A comment without spans gives an empty
/// string.
pub fn comment_latex(doc: &CommentDoc, session: &Session) -> String {
    if doc.spans.is_empty() {
        return String::new();
    }
    let mut paragraph = String::new();
    for span in &doc.spans {
        match span {
            CommentSpan::Text { text, bold, italic } => {
                let escaped = escape_comment(text);
                let styled = match (*bold, *italic) {
                    (true, true) => format!("\\textbf{{\\emph{{{escaped}}}}}"),
                    (true, false) => format!("\\textbf{{{escaped}}}"),
                    (false, true) => format!("\\emph{{{escaped}}}"),
                    (false, false) => escaped,
                };
                paragraph.push_str(&styled);
            }
            CommentSpan::Link(id) => {
                // The position label, `#n` or `#?`, with its `#` escaped.
                paragraph.push_str(&escape_comment(&session.position_label(*id)));
            }
        }
    }
    let paragraph = match doc.size {
        CommentSize::Normal => paragraph,
        CommentSize::Medium => format!("{{\\large {paragraph}}}"),
        CommentSize::Large => format!("{{\\Large {paragraph}}}"),
    };
    match doc.align {
        CommentAlign::Left => paragraph,
        CommentAlign::Center => format!("\\begin{{center}}{paragraph}\\end{{center}}"),
    }
}

/// A stored comment as LaTeX: [`comment_latex`] of its parsed markup ([`parse_comment`]).
pub(crate) fn stored_comment_latex(stored: &str, session: &Session) -> String {
    comment_latex(&parse_comment(stored), session)
}

/// The format of a plot export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlotFormat {
    /// A vector picture, written by `acas_plot::svg`.
    Svg,
    /// The plot pane's pixels, from a screenshot.
    Png,
}

/// `export.plot`: refused with
/// `Export plot: nothing to export` when the plot has no curve; else
/// `ChooseFile(ExportPlot)`, suggesting the session's file with the extension `.svg` (none when
/// the session has no file).
///
/// The chosen path ([`plot_chosen`]) picks the format by its extension, case-insensitively:
/// `.png` → [`PlotFormat::Png`], `.svg` → [`PlotFormat::Svg`], none → `.svg` is added; any
/// other extension is refused with `Export plot: use .svg or .png`. A PNG is the pane's
/// pixels, so it is refused with `Export plot: show the plot pane first` while the pane is
/// hidden. Then [`Effect::ExportPlot`] asks the app to write it; `FileWritten(ExportPlot)` says
/// `Exported <name>`, `FileFailed` says `Export plot: <message>`.
pub(crate) fn run_plot(state: &mut AppState) -> Vec<Effect> {
    let empty = state.session.curves().is_empty();
    let refusal = state.tr("msg-nothing-to-export", "nothing to export");
    choose_export(state, FilePurpose::ExportPlot, empty, &refusal)
}

/// `FileChosen(ExportPlot, path)` (see [`run_plot`]).
pub(crate) fn plot_chosen(state: &mut AppState, path: PathBuf) -> Vec<Effect> {
    let path = with_default_extension(path, FilePurpose::ExportPlot);
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase());
    let format = match extension.as_deref() {
        Some("png") => PlotFormat::Png,
        Some("svg") => PlotFormat::Svg,
        _ => {
            state.error(state.tr("msg-export-plot-format", "Export plot: use .svg or .png"));
            return Vec::new();
        }
    };
    if matches!(format, PlotFormat::Png) && state.session.pane() == PanePlace::Hidden {
        state.error(state.tr(
            "msg-export-plot-hidden",
            "Export plot: show the plot pane first",
        ));
        return Vec::new();
    }
    vec![Effect::ExportPlot { path, format }]
}

/// `export.view`: the window always has a view, so it is never refused —
/// `ChooseFile(ExportView)`, suggesting the session's file with the extension `.png` (none
/// when the session has no file).
///
/// The chosen path ([`view_chosen`]) must be a PNG, case-insensitively: none → `.png` is
/// added, any other extension is refused with `Export view: use .png`. Then
/// [`Effect::ExportView`] asks the app to write a screenshot of the whole window;
/// `FileWritten(ExportView)` says `Exported <name>`, `FileFailed` says `Export view: <message>`.
pub(crate) fn run_view(state: &mut AppState) -> Vec<Effect> {
    files::choose(state, FilePurpose::ExportView)
}

/// `FileChosen(ExportView, path)` (see [`run_view`]).
pub(crate) fn view_chosen(state: &mut AppState, path: PathBuf) -> Vec<Effect> {
    let path = with_default_extension(path, FilePurpose::ExportView);
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase());
    if extension.as_deref() != Some("png") {
        state.error(state.tr("msg-export-view-format", "Export view: use .png"));
        return Vec::new();
    }
    vec![Effect::ExportView { path }]
}
