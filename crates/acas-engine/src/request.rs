//! Requests and responses. Both serialize with serde; every [`Expr`] inside is stored as its
//! canonical text.

use crate::{Env, EvalOrder, EvalSettings, FactorAmount, SimplifyOptions};
use acas_expr::{Expr, Name};
use acas_i18n::{Lang, Text};
use serde::{Deserialize, Serialize};

/// One engine operation. Calculus and matrix expressions are
/// evaluated by Simplify, and Substitute is a tree substitution in `acas-expr`, so neither is
/// an operation here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineOp {
    /// Simplify an expression (a relation is simplified side by side).
    Simplify {
        /// The expression.
        expr: Expr,
        /// Trigonometry, Logarithm and Branch.
        options: SimplifyOptions,
    },
    /// Expand an expression.
    Expand {
        /// The expression.
        expr: Expr,
        /// The variables to expand with respect to; empty means all.
        vars: Vec<Name>,
    },
    /// Factor an expression.
    Factor {
        /// The expression.
        expr: Expr,
        /// How far to factor.
        amount: FactorAmount,
        /// The variables to factor with respect to; empty means all.
        vars: Vec<Name>,
    },
    /// Approximate an expression.
    Approximate {
        /// The expression.
        expr: Expr,
        /// Significant digits.
        digits: u32,
    },
    /// Solve an equation, an expression (as `= 0`) or a vector of equations. Every root is
    /// given; Branch does not apply.
    Solve {
        /// The equation or system.
        expr: Expr,
        /// The unknowns; empty means the only free variable.
        vars: Vec<Name>,
    },
    /// Solve one equation for every solution: a periodic equation answers its solution
    /// families in an integer parameter (`x = 2*pi*@n1 + pi/6`), any other equation what
    /// [`EngineOp::Solve`] answers. With an interval, the solutions in the closed window are
    /// listed ascending instead, one `unknown = value` result per solution.
    SolveGeneral {
        /// The equation; a non-relation expression is solved as `e = 0`.
        expr: Expr,
        /// The unknown; `None` means the only free variable.
        var: Option<Name>,
        /// The closed interval `[lower, upper]` to list the solutions in; `None` lists the
        /// families.
        interval: Option<(Expr, Expr)>,
    },
    /// Decide whether a relation holds.
    Check(Expr),
}

impl EngineOp {
    /// Every expression of the request: the one it works on and, for SolveGeneral with an
    /// interval, both limits.
    pub fn exprs_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            EngineOp::SolveGeneral {
                expr,
                interval: Some((lower, upper)),
                ..
            } => vec![expr, lower, upper],
            _ => vec![self.expr_mut()],
        }
    }

    /// The expression the operation works on (every variant holds exactly one).
    pub fn expr(&self) -> &Expr {
        match self {
            EngineOp::Simplify { expr, .. }
            | EngineOp::Expand { expr, .. }
            | EngineOp::Factor { expr, .. }
            | EngineOp::Approximate { expr, .. }
            | EngineOp::Solve { expr, .. }
            | EngineOp::SolveGeneral { expr, .. } => expr,
            EngineOp::Check(expr) => expr,
        }
    }

    /// The expression the operation works on, mutably.
    pub fn expr_mut(&mut self) -> &mut Expr {
        match self {
            EngineOp::Simplify { expr, .. }
            | EngineOp::Expand { expr, .. }
            | EngineOp::Factor { expr, .. }
            | EngineOp::Approximate { expr, .. }
            | EngineOp::Solve { expr, .. }
            | EngineOp::SolveGeneral { expr, .. } => expr,
            EngineOp::Check(expr) => expr,
        }
    }
}

/// A request to the engine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineRequest {
    /// What to do.
    pub op: EngineOp,
    /// The definitions in force.
    pub env: Env,
    /// The session settings the engine needs.
    pub settings: EvalSettings,
    /// The time limit in milliseconds. Only a process runner can enforce it.
    pub time_limit_ms: u64,
    /// How to walk the expression. Missing in older request text, it reads as
    /// [`EvalOrder::Whole`].
    #[serde(default)]
    pub order: EvalOrder,
}

/// Why the engine gave no result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum EngineError {
    /// The engine cannot handle this input or operation.
    #[error("unsupported: {0}")]
    Unsupported(Text),
    /// The time limit ran out.
    #[error("time limit exceeded")]
    Timeout,
    /// The user cancelled the job.
    #[error("cancelled")]
    Cancelled,
    /// A mathematical error, for example division by zero.
    #[error("math error: {0}")]
    Math(Text),
    /// A bug or a crash in the engine.
    #[error("internal engine error: {0}")]
    Internal(String),
    /// The result is over the size or nesting cap.
    #[error("result too large: {0}")]
    TooLarge(Text),
}

impl EngineError {
    /// The error as a text, for a note that names it.
    pub fn text(&self) -> Text {
        let english = self.to_string();
        let (id, detail) = match self {
            EngineError::Unsupported(detail) => ("msg-engine-unsupported", detail.clone()),
            EngineError::Math(detail) => ("msg-engine-math", detail.clone()),
            EngineError::TooLarge(detail) => ("msg-engine-too-large", detail.clone()),
            EngineError::Internal(detail) => ("msg-engine-internal", Text::plain(detail)),
            EngineError::Timeout => return Text::new("msg-engine-timeout", english),
            EngineError::Cancelled => return Text::new("msg-engine-cancelled", english),
        };
        Text::new(id, english).arg("detail", detail)
    }

    /// The error in `lang`; [`Display`](std::fmt::Display) is the English one.
    pub fn render(&self, lang: Lang) -> String {
        self.text().render(lang)
    }
}

/// The engine's results: one or more expressions (Solve gives one per solution, and none when
/// there is no solution), an optional status-line note, and an optional status-line warning.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineOutput {
    /// The results, in order.
    pub results: Vec<Expr>,
    /// Status-line text, such as Check's reason or Solve's "No solutions found".
    pub note: Option<Text>,
    /// A status-line warning shown in the warning colour, for a result that holds under an
    /// assumption the user should know. Missing in older output text, it reads as `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<Text>,
}

/// The engine's answer: results, or an error.
pub type EngineResponse = Result<EngineOutput, EngineError>;
