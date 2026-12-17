//! The status line: the mode, the session's
//! parse-relevant settings, and the message or the highlighted entry's origin — plus whether
//! that text is an error or a warning. The status message ([`Message`]) lives here too.

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_session::{AngleUnit, Domain, MAX_DIGITS, MIN_DIGITS, Precision, SessionSettings};

use crate::registry::Registry;
use crate::state::AppState;

/// A status-line message, set through [`AppState::error`], [`AppState::info`] and
/// [`AppState::warn`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The message's text.
    pub text: String,
    /// The message's kind: an error, a warning or an info.
    pub kind: MessageKind,
}

/// The kind of a status-line [`Message`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageKind {
    /// Not an error: an engine note (`No solutions found`, Check's reason), `Nothing to undo` /
    /// `Nothing to redo`.
    Info,
    /// Not an error: an answer that holds under an assumption the user should know (an engine
    /// warning).
    Warning,
    /// An error: a refusal (`no entry highlighted`, the busy refusal), an engine failure
    /// (`aborted`, `engine not available: …`, `the engine gave no result`), a `Reevaluate: …`
    /// error, `the part is gone`.
    Error,
}

impl Message {
    /// The status message an engine answer carries — its `warning` as a warning, else its
    /// `note` as an info; a warning wins over a note of the same answer.
    pub fn of_answer(note: Option<String>, warning: Option<String>) -> Option<Message> {
        warning
            .map(|text| Message {
                kind: MessageKind::Warning,
                text,
            })
            .or_else(|| {
                note.map(|text| Message {
                    kind: MessageKind::Info,
                    text,
                })
            })
    }
}

impl AppState {
    /// The status line's contents: the mode upper case, the parse-relevant settings, and
    /// [`AppState::status_text`], an error only when the message's kind is [`MessageKind::Error`]
    /// and a warning only when it is [`MessageKind::Warning`].
    pub fn status_line(&self, registry: &Registry) -> StatusLine {
        StatusLine {
            mode: self.mode.name().into(),
            settings: settings_text(
                self.session.settings(),
                self.prefs
                    .approximate_digits
                    .clamp(i64::from(MIN_DIGITS), i64::from(MAX_DIGITS)) as u32,
            ),
            text: self.status_text(registry),
            error: self
                .message
                .as_ref()
                .is_some_and(|message| message.kind == MessageKind::Error),
            warning: self
                .message
                .as_ref()
                .is_some_and(|message| message.kind == MessageKind::Warning),
        }
    }
}

/// The status line's settings part: the session's parse-relevant settings (see
/// [`StatusLine::settings`]), with the precision and the bases appended when they are not the
/// defaults: `mixed 12` / `approx 6` for a non-exact precision — its `digits`, else
/// `default_digits`, the surface's own — and `base 16` / `base 10→2` for a base pair that is not
/// 10/10 (input→output when they differ).
fn settings_text(settings: &SessionSettings, default_digits: u32) -> String {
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
    let mut parts: Vec<String> = vec![
        input_mode.into(),
        implicit_mul.into(),
        domain.into(),
        angle_unit.into(),
    ];
    // Digits alone, in Exact, are not shown: nothing is approximated by them.
    if let Some(word) = match settings.precision {
        Precision::Exact => None,
        Precision::Mixed => Some("mixed"),
        Precision::Approximate => Some("approx"),
    } {
        parts.push(format!(
            "{} {}",
            word,
            settings.digits.unwrap_or(default_digits)
        ));
    }
    // The decimal pair shows nothing.
    const DECIMAL: u32 = 10;
    if settings.radix_in == settings.radix_out {
        if settings.radix_in != DECIMAL {
            parts.push(format!("base {}", settings.radix_in));
        }
    } else {
        parts.push(format!("base {}→{}", settings.radix_in, settings.radix_out));
    }
    parts.join(" · ")
}

/// What the status line shows, apart from the app's own time part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusLine {
    /// The mode, upper case (see [`crate::Mode::name`]): `HOME`, `AUTHOR`, `SELECT`, `PLOT`,
    /// `FORM`, `MENU`, `PALETTE`, `HELP`.
    pub mode: String,
    /// The parse-relevant settings: `char · normal · real · rad`, plus ` · mixed 12` /
    /// ` · approx 6` when the precision is not Exact and ` · base 16` / ` · base 10→2` when
    /// the bases are not 10/10.
    pub settings: String,
    /// The message, or else the highlighted entry's origin (see [`AppState::status_text`]).
    pub text: String,
    /// Whether `text` is an error (a refusal, an engine error, a cancelled job).
    pub error: bool,
    /// Whether `text` is a warning (an engine warning: an answer that holds under an assumption
    /// the user should know); `error` stays false for it.
    pub warning: bool,
}
