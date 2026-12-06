//! The status line (implementation-plan P6.3; interaction.md §1): what it shows — the mode, the
//! session's parse-relevant settings, and the message or the highlighted entry's origin — and
//! whether that text is an error. The status message itself (`Message`) lives here as well: every
//! place that sets one states its kind.

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_session::{AngleUnit, Domain, SessionSettings};

use crate::registry::Registry;
use crate::spec::Mode;
use crate::state::AppState;

/// A status-line message: its text and its kind. Set through [`AppState::error`] and
/// [`AppState::info`], which state the kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The message's text.
    pub text: String,
    /// The message's kind: an error or an info.
    pub kind: MessageKind,
}

/// The kind of a status-line [`Message`]: whether the status line shows it as an error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageKind {
    /// Not an error: an engine note (`No solutions found`, Check's reason), `Nothing to undo` /
    /// `Nothing to redo`.
    Info,
    /// An error: a refusal (`no entry highlighted`, the busy refusal), an engine failure
    /// (`aborted`, `engine not available: …`, `the engine gave no result`), a `Reevaluate: …`
    /// error, `the part is gone`.
    Error,
}

impl AppState {
    /// The status line's contents (P6.3): the mode upper case, the session's parse-relevant
    /// settings, and [`AppState::status_text`] with whether it is an error — an error only when
    /// the message's kind is [`MessageKind::Error`]; an origin (no message) is no error.
    pub fn status_line(&self, registry: &Registry) -> StatusLine {
        StatusLine {
            mode: mode_name(self.mode),
            settings: settings_text(self.session.settings()),
            text: self.status_text(registry),
            error: self
                .message
                .as_ref()
                .is_some_and(|message| message.kind == MessageKind::Error),
        }
    }
}

/// The mode's upper-case name for the status line: `HOME`, `AUTHOR`, `SELECT`, `PLOT`, `FORM`,
/// `MENU`.
fn mode_name(mode: Mode) -> String {
    match mode {
        Mode::Home => "HOME",
        Mode::Author => "AUTHOR",
        Mode::Select => "SELECT",
        Mode::Plot => "PLOT",
        Mode::Form => "FORM",
        Mode::Menu => "MENU",
    }
    .to_string()
}

/// The settings part of the status line: the parse-relevant session settings as
/// `<char|word> · <normal|tight> · <real|complex> · <rad|deg>`, joined with ` · `.
fn settings_text(settings: &SessionSettings) -> String {
    let input_mode = match settings.input_mode {
        InputMode::Character => "char",
        InputMode::Word => "word",
    };
    let implicit_mul = match settings.implicit_mul {
        ImplicitMul::Normal => "normal",
        ImplicitMul::Tight => "tight",
    };
    let domain = match settings.domain {
        Domain::Real => "real",
        Domain::Complex => "complex",
    };
    let angle_unit = match settings.angle_unit {
        AngleUnit::Radian => "rad",
        AngleUnit::Degree => "deg",
    };
    [input_mode, implicit_mul, domain, angle_unit].join(" · ")
}

/// What the status line shows (P6.3; interaction.md §1), apart from the app's own time part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusLine {
    /// The mode, upper case: `HOME`, `AUTHOR`, `SELECT`, `PLOT`, `FORM`, `MENU`.
    pub mode: String,
    /// The parse-relevant settings: `char · normal · real · rad`.
    pub settings: String,
    /// The message, or else the highlighted entry's origin (see [`AppState::status_text`]).
    pub text: String,
    /// Whether `text` is an error (a refusal, an engine error, a cancelled job).
    pub error: bool,
}
