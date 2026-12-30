//! The session settings the engine needs, as acas-engine's own types. `acas-session` does not
//! depend on this crate, so the caller converts.

use crate::EngineError;
use acas_expr::{Expr, Name, exact_number, is_valid_name, parse_canonical};
use acas_i18n::Text;
use num_rational::BigRational;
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

/// The precision of results (same variants as `acas_session::Precision`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Precision {
    /// Results stay exact.
    #[default]
    Exact,
    /// Exact rationals stay exact; every other non-integer number is a decimal.
    Mixed,
    /// Every non-integer number is a decimal with `precision_digits` significant digits.
    Approximate,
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
    /// `x real`, `x complex`, `x integer`, and `x > c`, `x >= c`, `x < c`, `x <= c` for an
    /// exact number `c` other than 0 — a zero bound reads as the sign domain. Anything else
    /// is `EngineError::Unsupported`.
    pub fn parse(text: &str) -> Result<Assumption, EngineError> {
        fn refused(text: &str) -> EngineError {
            EngineError::Unsupported(
                Text::new(
                    "msg-engine-assumption",
                    format!("cannot read assumption `{text}`"),
                )
                .arg("text", text),
            )
        }

        let input = text.trim();
        // `@` stays in the name so an arbitrary constant (`@1`) or an integer parameter
        // (`@n1`) reads as one name; `is_valid_name` decides whether the name is acceptable.
        let name_end = input
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '@'))
            .unwrap_or(input.len());
        let (name, tail) = input.split_at(name_end);
        if !is_valid_name(name) {
            return Err(refused(text));
        }
        let tail = tail.trim_start();
        // A comparison's right side is an exact number: zero gives the sign domain, any other
        // value gives Above or Below with the bound as parsed.
        let comparison = [
            (">=", true, true),
            ("<=", true, false),
            (">", false, true),
            ("<", false, false),
        ]
        .into_iter()
        .find_map(|(op, closed, above)| {
            tail.strip_prefix(op).map(|rhs| (rhs.trim(), closed, above))
        });
        let domain = match comparison {
            Some((rhs, closed, above)) => {
                let bound = parse_canonical(rhs).map_err(|_| refused(text))?;
                let value = exact_number(&bound).ok_or_else(|| refused(text))?;
                if value == BigRational::ZERO {
                    match (above, closed) {
                        (true, false) => VarDomain::Positive,
                        (true, true) => VarDomain::NonNegative,
                        (false, false) => VarDomain::Negative,
                        (false, true) => VarDomain::NonPositive,
                    }
                } else if above {
                    VarDomain::Above { bound, closed }
                } else {
                    VarDomain::Below { bound, closed }
                }
            }
            None => match tail {
                "real" => VarDomain::Real,
                "complex" => VarDomain::Complex,
                "integer" => VarDomain::Integer,
                _ => return Err(refused(text)),
            },
        };
        Ok(Assumption {
            var: Name::new(name),
            domain,
        })
    }
}

/// The settings every engine request carries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalSettings {
    /// The variables' domain.
    pub domain: Domain,
    /// The unit of trigonometric arguments.
    pub angle_unit: AngleUnit,
    /// The precision of results.
    #[serde(default)]
    pub precision: Precision,
    /// The significant digits of an approximate result.
    #[serde(default = "default_precision_digits")]
    pub precision_digits: u32,
    /// Per-variable declarations.
    pub assumptions: Vec<Assumption>,
}

impl Default for EvalSettings {
    fn default() -> Self {
        Self {
            domain: Domain::default(),
            angle_unit: AngleUnit::default(),
            precision: Precision::default(),
            precision_digits: default_precision_digits(),
            assumptions: Vec::new(),
        }
    }
}

/// The `precision_digits` a request without the field reads as: 6.
fn default_precision_digits() -> u32 {
    6
}
