//! Session settings. Preferences hold the defaults for new sessions; the session file holds
//! the session's own values. Transformation choices (digits, factor level, …) are command
//! options, not settings.

use acas_expr::parser::{ImplicitMul, InputMode};

/// The variables' domain. Results may still be complex in the real domain, as in Derive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Domain {
    /// Variables are real.
    #[default]
    Real,
    /// Variables are complex.
    Complex,
}

/// The unit of trigonometric arguments.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AngleUnit {
    /// Radians, the default as in Derive 3.14.
    #[default]
    Radian,
    /// Degrees.
    Degree,
}

/// The precision of results.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Precision {
    /// Results stay exact, the default.
    #[default]
    Exact,
    /// Exact rationals stay exact; every other non-integer number is a decimal.
    Mixed,
    /// Every non-integer number is a decimal with `digits` significant digits.
    Approximate,
}

/// The smallest `digits` a session may hold.
pub const MIN_DIGITS: u32 = 1;
/// The largest `digits` a session may hold.
pub const MAX_DIGITS: u32 = 100;
/// The smallest radix a session may read or write numbers in.
pub const MIN_RADIX: u32 = 2;
/// The largest radix a session may read or write numbers in.
pub const MAX_RADIX: u32 = 36;

/// The radix of a session that does not say otherwise: 10.
const DEFAULT_RADIX: u32 = 10;

/// The settings of one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSettings {
    /// Character or word mode for names.
    pub input_mode: InputMode,
    /// Precedence of implicit multiplication.
    pub implicit_mul: ImplicitMul,
    /// The variables' domain.
    pub domain: Domain,
    /// The unit of trigonometric arguments.
    pub angle_unit: AngleUnit,
    /// The precision of results.
    pub precision: Precision,
    /// The significant digits of an approximate result; `None` = the surface's own default.
    pub digits: Option<u32>,
    /// The radix numbers are typed in.
    pub radix_in: u32,
    /// The radix results are written in.
    pub radix_out: u32,
    /// Per-variable assumptions as typed, for example `x > 0` or `n integer`. The engine
    /// parses them, and [`Session::assumptions`](crate::Session::assumptions) lists these
    /// first, followed by each declaration entry's.
    pub assumptions: Vec<String>,
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self {
            input_mode: InputMode::default(),
            implicit_mul: ImplicitMul::default(),
            domain: Domain::default(),
            angle_unit: AngleUnit::default(),
            precision: Precision::default(),
            digits: None,
            radix_in: DEFAULT_RADIX,
            radix_out: DEFAULT_RADIX,
            assumptions: Vec::new(),
        }
    }
}
