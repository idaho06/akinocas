//! The session settings the engine needs, as acas-engine's own types. `acas-session` does not
//! depend on this crate, so the caller converts.

use crate::EngineError;
use acas_expr::{Expr, Name, is_valid_name};
use serde::{Deserialize, Serialize};

/// The variables' domain (same variants as `acas_session::Domain`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Domain {
    /// Variables are real.
    #[default]
    Real,
    /// Variables are complex.
    Complex,
}

/// The unit of trigonometric arguments (same variants as `acas_session::AngleUnit`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AngleUnit {
    /// Radians.
    #[default]
    Radian,
    /// Degrees.
    Degree,
}

/// What one variable is declared to be.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VarDomain {
    /// `x real`.
    Real,
    /// `x complex`.
    Complex,
    /// `x integer`.
    Integer,
    /// `x > 0`.
    Positive,
    /// `x < 0`.
    Negative,
    /// `x >= 0`.
    NonNegative,
    /// `x <= 0`.
    NonPositive,
    /// `x > c` (`x >= c` when `closed`) for an exact number `c` other than 0.
    Above {
        /// The exact number `c`.
        bound: Expr,
        /// Whether `x = c` is allowed.
        closed: bool,
    },
    /// `x < c` (`x <= c` when `closed`) for an exact number `c` other than 0.
    Below {
        /// The exact number `c`.
        bound: Expr,
        /// Whether `x = c` is allowed.
        closed: bool,
    },
}

/// A declaration of one variable, for example `x > 0`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Assumption {
    /// The variable.
    pub var: Name,
    /// What it is declared to be.
    pub domain: VarDomain,
}

impl Assumption {
    /// Reads a declaration as the session stores it: `x > 0`, `x >= 0`, `x < 0`, `x <= 0`,
    /// `x real`, `x complex` or `x integer`. Anything else is `EngineError::Unsupported`.
    pub fn parse(text: &str) -> Result<Assumption, EngineError> {
        fn refused(text: &str) -> EngineError {
            EngineError::Unsupported(format!("cannot read assumption `{text}`"))
        }

        let input = text.trim();
        let name_end = input
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(input.len());
        let (name, tail) = input.split_at(name_end);
        if !is_valid_name(name) {
            return Err(refused(text));
        }
        let tail = tail.trim_start();
        let domain = [
            (">=", VarDomain::NonNegative),
            ("<=", VarDomain::NonPositive),
            (">", VarDomain::Positive),
            ("<", VarDomain::Negative),
        ]
        .into_iter()
        .find(|(op, _)| tail.strip_prefix(op).is_some_and(|rhs| rhs.trim() == "0"))
        .map(|(_, domain)| domain)
        .or(match tail {
            "real" => Some(VarDomain::Real),
            "complex" => Some(VarDomain::Complex),
            "integer" => Some(VarDomain::Integer),
            _ => None,
        });
        let Some(domain) = domain else {
            return Err(refused(text));
        };
        Ok(Assumption {
            var: Name::new(name),
            domain,
        })
    }
}

/// The settings every engine request carries.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalSettings {
    /// The variables' domain.
    pub domain: Domain,
    /// The unit of trigonometric arguments.
    pub angle_unit: AngleUnit,
    /// Per-variable declarations.
    pub assumptions: Vec<Assumption>,
}
