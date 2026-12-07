//! The preferences (implementation-plan P8.2a; ADR 0029 §9–§10; document-model.md §5): the
//! defaults for new sessions and for command options, the math font and size, the engine's time
//! limit and the plot's simplify-first flag, read from and written to `preferences.toml`.

use acas_session::{Session, SessionSettings};

/// The Approximate digits a preference may hold.
pub const DIGITS_RANGE: std::ops::RangeInclusive<i64> = 1..=100;
/// The math sizes a preference may hold, in points.
pub const MATH_SIZE_RANGE: std::ops::RangeInclusive<i64> = 10..=48;
/// The engine time limits a preference may hold, in seconds.
pub const TIME_LIMIT_RANGE: std::ops::RangeInclusive<i64> = 1..=3600;

/// The user's preferences. [`Default`] gives Derive's values and the app's own: the default
/// session settings, 6 digits, STIX Two Math at 22, 30 s, simplify-first off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    /// The settings of a new session (`[session_defaults]`); `assumptions` is always empty.
    pub session_defaults: SessionSettings,
    /// The Approximate form's default digits (`[command_defaults] approximate_digits`).
    pub approximate_digits: i64,
    /// The math font's name, one of the bundled MATH fonts (`[appearance] math_font`); the app
    /// checks the name.
    pub math_font: String,
    /// The math size in points at zoom step 0 (`[appearance] math_size`).
    pub math_size: i64,
    /// The engine's time limit in seconds (`[engine] time_limit_seconds`).
    pub time_limit_seconds: i64,
    /// Whether `P` simplifies with the engine before plotting (`[plot] simplify_first`; ADR
    /// 0028 §1).
    pub simplify_first: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            session_defaults: SessionSettings::default(),
            approximate_digits: 6,
            math_font: "STIX Two Math".to_string(),
            math_size: 22,
            time_limit_seconds: 30,
            simplify_first: false,
        }
    }
}

impl Preferences {
    /// Reads `preferences.toml`. Every key is optional: a missing key, table or file keeps its
    /// default. A key whose value is the wrong type, an unknown name or out of its range keeps
    /// its default and adds one issue naming the key (`preferences: math_size: …`); text that
    /// is not TOML gives all the defaults and one issue. Unknown keys are ignored.
    pub fn from_toml(text: &str) -> (Preferences, Vec<String>) {
        let _ = text;
        todo!("P8.2a")
    }

    /// Writes the preferences as `preferences.toml` text, every key in its table, in the order
    /// of document-model.md §5; [`Preferences::from_toml`] reads it back unchanged, with no
    /// issue.
    pub fn to_toml(&self) -> String {
        todo!("P8.2a")
    }

    /// The engine time limit in milliseconds.
    pub fn time_limit_ms(&self) -> u64 {
        todo!("P8.2a")
    }

    /// An empty session with the preferred settings, as New makes it.
    pub fn new_session(&self) -> Session {
        todo!("P8.2a")
    }
}
