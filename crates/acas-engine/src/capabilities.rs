//! What an engine can do. The forms offer only listed options (ADR 0019).

use crate::{Branch, FactorAmount, LogMode, TrigMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// An engine operation, without its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OpKind {
    /// Simplify.
    Simplify,
    /// Expand.
    Expand,
    /// Factor.
    Factor,
    /// Approximate.
    Approximate,
    /// Solve.
    Solve,
    /// Check.
    Check,
}

/// One thing an engine can do: an operation or one value of an option.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Capability {
    /// An operation.
    Op(OpKind),
    /// A Trigonometry choice of Simplify.
    Trig(TrigMode),
    /// A Logarithm choice of Simplify.
    Log(LogMode),
    /// A Branch choice.
    Branch(Branch),
    /// A Factor amount.
    Factor(FactorAmount),
}

/// The set of an engine's capabilities.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities(pub BTreeSet<Capability>);

impl Capabilities {
    /// Every capability there is (the fake engine's set).
    pub fn all() -> Self {
        Self(
            [
                Capability::Op(OpKind::Simplify),
                Capability::Op(OpKind::Expand),
                Capability::Op(OpKind::Factor),
                Capability::Op(OpKind::Approximate),
                Capability::Op(OpKind::Solve),
                Capability::Op(OpKind::Check),
                Capability::Trig(TrigMode::Auto),
                Capability::Trig(TrigMode::Collect),
                Capability::Trig(TrigMode::Expand),
                Capability::Log(LogMode::Auto),
                Capability::Log(LogMode::Collect),
                Capability::Log(LogMode::Expand),
                Capability::Branch(Branch::Principal),
                Capability::Branch(Branch::Real),
                Capability::Branch(Branch::Any),
                Capability::Factor(FactorAmount::Trivial),
                Capability::Factor(FactorAmount::Squarefree),
                Capability::Factor(FactorAmount::Rational),
                Capability::Factor(FactorAmount::Radical),
                Capability::Factor(FactorAmount::Complex),
            ]
            .into_iter()
            .collect(),
        )
    }

    /// Whether the set holds this capability.
    pub fn supports(&self, cap: &Capability) -> bool {
        self.0.contains(cap)
    }
}
