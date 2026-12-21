//! What an engine can do. The forms offer only listed options.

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
    /// Solve one equation for every solution, as families in an integer parameter.
    SolveGeneral,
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
        let ops = [
            OpKind::Simplify,
            OpKind::Expand,
            OpKind::Factor,
            OpKind::Approximate,
            OpKind::Solve,
            OpKind::SolveGeneral,
            OpKind::Check,
        ];
        let trig_modes = [TrigMode::Auto, TrigMode::Collect, TrigMode::Expand];
        let log_modes = [LogMode::Auto, LogMode::Collect, LogMode::Expand];
        let branches = [Branch::Principal, Branch::Real, Branch::Any];
        let factor_amounts = [
            FactorAmount::Trivial,
            FactorAmount::Squarefree,
            FactorAmount::Rational,
            FactorAmount::Radical,
            FactorAmount::Complex,
        ];
        Self(
            ops.into_iter()
                .map(Capability::Op)
                .chain(trig_modes.into_iter().map(Capability::Trig))
                .chain(log_modes.into_iter().map(Capability::Log))
                .chain(branches.into_iter().map(Capability::Branch))
                .chain(factor_amounts.into_iter().map(Capability::Factor))
                .collect(),
        )
    }

    /// Whether the set holds this capability.
    pub fn supports(&self, cap: &Capability) -> bool {
        self.0.contains(cap)
    }
}
