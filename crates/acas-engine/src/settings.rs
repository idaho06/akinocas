//! The session settings the engine needs, as acas-engine's own types. `acas-session` does not
//! depend on this crate, so the caller converts.

use crate::EngineError;
use acas_expr::Name;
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
        let mut chars = input.chars();
        let Some(first) = chars.next() else {
            return Err(refused(text));
        };
        if !first.is_alphabetic() {
            return Err(refused(text));
        }
        let mut end = first.len_utf8();
        for c in chars {
            if !c.is_alphanumeric() && c != '_' {
                break;
            }
            end += c.len_utf8();
        }
        let name = &input[..end];
        let tail = input[end..].trim_start();
        for (op, domain) in [
            (">=", VarDomain::NonNegative),
            ("<=", VarDomain::NonPositive),
            (">", VarDomain::Positive),
            ("<", VarDomain::Negative),
        ] {
            if let Some(rhs) = tail.strip_prefix(op)
                && rhs.trim() == "0"
            {
                return Ok(Assumption {
                    var: Name::new(name),
                    domain,
                });
            }
        }
        let domain = match tail {
            "real" => VarDomain::Real,
            "complex" => VarDomain::Complex,
            "integer" => VarDomain::Integer,
            _ => return Err(refused(text)),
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
