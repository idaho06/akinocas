//! The status line (implementation-plan P6.3; interaction.md §1): the mode, the session's
//! parse-relevant settings, and the message or the highlighted entry's origin — plus whether
//! that text is an error. The status message ([`Message`]) lives here too.

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_session::{AngleUnit, Domain, SessionSettings};

use crate::registry::Registry;
use crate::spec::Mode;
use crate::state::AppState;

/// A status-line message, set through [`AppState::error`] and [`AppState::info`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The message's text.
    pub text: String,
    /// The message's kind: an error or an info.
    pub kind: MessageKind,
}

/// The kind of a status-line [`Message`].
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
    /// The status line's contents (P6.3): the mode upper case, the parse-relevant settings, and
    /// [`AppState::status_text`], an error only when the message's kind is [`MessageKind::Error`].
    pub fn status_line(&self, registry: &Registry) -> StatusLine {
        StatusLine {
            mode: mode_name(self.mode).into(),
            settings: settings_text(self.session.settings()),
            text: self.status_text(registry),
            error: self
                .message
                .as_ref()
                .is_some_and(|message| message.kind == MessageKind::Error),
        }
    }
}

/// The mode's upper-case name for the status line (see [`StatusLine::mode`]) and the mode
/// gating's refusal message in [`crate::update`] (`<Name>: not in <MODE> mode`, ADR 0030 §1).
pub(crate) fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Home => "HOME",
        Mode::Author => "AUTHOR",
        Mode::Select => "SELECT",
        Mode::Plot => "PLOT",
        Mode::Form => "FORM",
        Mode::Menu => "MENU",
        Mode::Palette => "PALETTE",
        Mode::Help => "HELP",
    }
}

/// The status line's settings part: the session's parse-relevant settings (see
/// [`StatusLine::settings`]).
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
    /// The mode, upper case: `HOME`, `AUTHOR`, `SELECT`, `PLOT`, `FORM`, `MENU`, `PALETTE`,
    /// `HELP`.
    pub mode: String,
    /// The parse-relevant settings: `char · normal · real · rad`.
    pub settings: String,
    /// The message, or else the highlighted entry's origin (see [`AppState::status_text`]).
    pub text: String,
    /// Whether `text` is an error (a refusal, an engine error, a cancelled job).
    pub error: bool,
}
