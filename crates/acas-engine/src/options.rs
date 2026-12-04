//! Command options (ADR 0019 as amended by ADR 0024 §7). They belong to one command, not to the
//! session.

use serde::{Deserialize, Serialize};

/// Simplify's Trigonometry choice, as in Derive.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum TrigMode {
    /// Leave the choice to the engine.
    #[default]
    Auto,
    /// Combine products and powers into sums of angles.
    Collect,
    /// Expand functions of sums and multiples of angles.
    Expand,
}

/// Simplify's Logarithm choice, as in Derive.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum LogMode {
    /// Leave the choice to the engine.
    #[default]
    Auto,
    /// Combine sums of logarithms into one.
    Collect,
    /// Split logarithms of products and powers.
    Expand,
}

/// Which branch of multi-valued functions to use, as Derive's Branch setting.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Branch {
    /// The principal value: `(-8)^(1/3)` is `1 + √3·i`.
    #[default]
    Principal,
    /// The real value where there is one: `(-8)^(1/3)` is `-2`.
    Real,
    /// Any branch (not offered until derive-reference §2b, check 4).
    Any,
}

/// How far Factor goes, as Derive's amounts.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum FactorAmount {
    /// Pull out common factors only.
    Trivial,
    /// Square-free factorization.
    Squarefree,
    /// Over the rationals.
    #[default]
    Rational,
    /// Over the square roots found in the roots (ADR 0024 §2).
    Radical,
    /// As Radical, with `i` as well.
    Complex,
}

/// Simplify's options. The default is Auto, Auto, Principal (ADR 0024 §7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SimplifyOptions {
    /// Trigonometry.
    pub trig: TrigMode,
    /// Logarithms.
    pub log: LogMode,
    /// Branch.
    pub branch: Branch,
}
