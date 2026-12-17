//! Command options. They belong to one command, not to the
//! session.

use serde::{Deserialize, Serialize};

/// Simplify's Trigonometry choice.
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

/// Simplify's Logarithm choice.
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

/// Which branch of multi-valued functions to use.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Branch {
    /// The principal value: `(-8)^(1/3)` is `1 + √3·i`.
    #[default]
    Principal,
    /// The real value where there is one: `(-8)^(1/3)` is `-2`.
    Real,
    /// Any branch.
    Any,
}

/// How far Factor goes.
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
    /// Over the square roots found in the roots.
    Radical,
    /// As Radical, with `i` as well.
    Complex,
}

/// Simplify's options. The default is Auto, Auto, Principal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SimplifyOptions {
    /// Trigonometry.
    pub trig: TrigMode,
    /// Logarithms.
    pub log: LogMode,
    /// Branch.
    pub branch: Branch,
}

/// How an operation walks its expression: all at once, or from the innermost sub-expressions
/// outward.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum EvalOrder {
    /// The whole expression goes to the operation at once.
    #[default]
    Whole,
    /// Every sub-expression is reduced before its parent, the leaves first and the root last.
    /// With angles in degrees the expression goes whole, so no angle is converted twice.
    InnermostFirst,
}
