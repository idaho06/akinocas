//! The status line: the mode, the session's
//! parse-relevant settings, and the message or the highlighted entry's origin — plus whether
//! that text is an error or a warning. The status message ([`Message`]) lives here too.

use acas_expr::parser::{ImplicitMul, InputMode};
use acas_expr::radix::RADIX_TEN;
use acas_i18n::Lang;
use acas_session::{AngleUnit, Domain, Precision, SessionSettings};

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
    /// The status line's contents: the mode and the parse-relevant settings in the state's
    /// language ([`AppState::lang`]), and [`AppState::status_text`], an error only when the
    /// message's kind is [`MessageKind::Error`] and a warning only when it is
    /// [`MessageKind::Warning`].
    pub fn status_line(&self, registry: &Registry) -> StatusLine {
        let lang = self.lang();
        StatusLine {
            mode: self.mode.name_in(lang),
            settings: settings_text(self.session.settings(), self.prefs.default_digits(), lang),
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
/// [`StatusLine::settings`]) in `lang`, with the precision and the bases appended when they are
/// not the defaults: `mixed 12` / `approx 6` for a non-exact precision — its `digits`, else
/// `default_digits`, the surface's own — and `base 16` / `base 10→2` for a base pair that is not
/// 10/10 (input→output when they differ). The words follow `lang`, the numbers stay as they are.
fn settings_text(settings: &SessionSettings, default_digits: u32, lang: Lang) -> String {
    let input_mode = match settings.input_mode {
        InputMode::Character => status_word(lang, "char"),
        InputMode::Word => status_word(lang, "word"),
    };
    let implicit_mul = match settings.implicit_mul {
        ImplicitMul::Normal => status_word(lang, "normal"),
        ImplicitMul::Tight => status_word(lang, "tight"),
    };
    let domain = match settings.domain {
        Domain::Real => status_word(lang, "real"),
        Domain::Complex => status_word(lang, "complex"),
    };
    let angle_unit = match settings.angle_unit {
        AngleUnit::Radian => status_word(lang, "rad"),
        AngleUnit::Degree => status_word(lang, "deg"),
    };
    let mut parts: Vec<String> = vec![input_mode, implicit_mul, domain, angle_unit];
    // Digits alone, in Exact, are not shown: nothing is approximated by them.
    if let Some(word) = match settings.precision {
        Precision::Exact => None,
        Precision::Mixed => Some(status_word(lang, "mixed")),
        Precision::Approximate => Some(status_word(lang, "approx")),
    } {
        parts.push(format!(
            "{} {}",
            word,
            settings.digits.unwrap_or(default_digits)
        ));
    }
    // The decimal pair shows nothing.
    if settings.radix_in == settings.radix_out {
        if settings.radix_in != RADIX_TEN {
            parts.push(format!(
                "{} {}",
                status_word(lang, "base"),
                settings.radix_in
            ));
        }
    } else {
        parts.push(format!(
            "{} {}→{}",
            status_word(lang, "base"),
            settings.radix_in,
            settings.radix_out
        ));
    }
    parts.join(" · ")
}

/// A settings word in `lang`: the catalog's `status-<word>` message, else the English `word`.
fn status_word(lang: Lang, word: &str) -> String {
    acas_i18n::text_or(lang, &format!("status-{word}"), word)
}

/// What the status line shows, apart from the app's own time part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusLine {
    /// The mode's name in the state's language ([`AppState::lang`]), the English upper-case
    /// name (see [`crate::Mode::name`]) translated by the catalog: `HOME`, `AUTHOR`, `SELECT`,
    /// `PLOT`, `FORM`, `MENU`, `PALETTE`, `HELP`, `DEMO` in English, `INICIO`, `AUTOR`, … in
    /// Spanish.
    pub mode: String,
    /// The parse-relevant settings in the state's language, the words translated and the
    /// numbers as they are: `char · normal · real · rad`, plus ` · mixed 12` /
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
