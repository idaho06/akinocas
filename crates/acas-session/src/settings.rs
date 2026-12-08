//! Session settings (document-model.md §3). Preferences hold the defaults for new sessions; the
//! session file holds the session's own values. Transformation choices (digits, factor level, …)
//! are command options, not settings (ADR 0019).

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
    /// Radians, the default as in Derive 3.14 (ADR 0021 §11).
    #[default]
    Radian,
    /// Degrees.
    Degree,
}

/// The settings of one session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionSettings {
    /// Character or word mode for names.
    pub input_mode: InputMode,
    /// Precedence of implicit multiplication.
    pub implicit_mul: ImplicitMul,
    /// The variables' domain.
    pub domain: Domain,
    /// The unit of trigonometric arguments.
    pub angle_unit: AngleUnit,
    /// Per-variable assumptions as typed, for example `x > 0` or `n integer`. The engine
    /// parses them, and [`Session::assumptions`](crate::Session::assumptions) lists these
    /// first, followed by each declaration entry's.
    pub assumptions: Vec<String>,
}
