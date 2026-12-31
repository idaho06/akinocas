//! The innermost-first evaluation order. [`run_ordered`] walks a request's expression in
//! post-order and sends one request per node that is not a leaf, with the children's results
//! already in place. Invariants: every node request carries only the time left of the job's
//! limit, a node's single result replaces the node, a binder node is sent as one request with
//! only its outside children (bounds, point, order) reduced first, an argument of a call that
//! depends on a name the called function binds is left for the call, a `piecewise` condition
//! with an undefined side stays as typed, and a failure after the
//! tree has changed returns the partially evaluated tree with a partial-result note —
//! `Cancelled` always propagates as an error.

use acas_i18n::Text;
use std::time::Instant;

use acas_expr::ast::BinderRole;
use acas_expr::names::is_piecewise_function;
use acas_expr::{Expr, Head, Name, free_variable_names};

use crate::env::Lookup;
use crate::{
    AngleUnit, CancelToken, Engine, EngineError, EngineOp, EngineOutput, EngineRequest,
    EngineResponse, EvalOrder,
};

/// The warning for an answer that holds `zoo` though the expression as asked does not.
pub const UNBOUNDED_WARNING: &str = "`±∞` (`zoo`) is unbounded with no sign, as in 1/0";

/// The warning for an answer that holds `nan` though the expression as asked does not.
pub const UNDEFINED_WARNING: &str = "`?` (`nan`) is undefined, as in 0/0";

/// The special constants and the warning an answer holding one calls for, when the
/// expression as asked holds neither: the constant, the warning's message and its English.
pub const SPECIAL_VALUE_WARNINGS: [(&str, &str, &str); 2] = [
    ("zoo", "msg-engine-unbounded", UNBOUNDED_WARNING),
    ("nan", "msg-engine-undefined", UNDEFINED_WARNING),
];

/// Runs `req` on `engine` in the order the request asks for. [`EvalOrder::Whole`] sends the
/// request unchanged. [`EvalOrder::InnermostFirst`] applies to Simplify and Expand on a
/// non-leaf expression whose root is not a definition: the expression is walked in post-order,
/// each node that is not a leaf is sent as its own request (children already replaced by their
/// results, `time_limit_ms` cut to the time left of one deadline), and the root's own response
/// is returned once it succeeds with exactly one result. A binder node goes as one request
/// with its body and bound variable; only its outside children are reduced first, because a
/// standalone body request has the definitions but not the binder. For the same reason a call
/// to a defined function that binds a parameter goes with each argument that depends on the
/// name passed for it as it is. When a node fails after at least one result changed the tree,
/// the partially evaluated tree is returned with a `…; partial result` note; with no progress
/// the error itself is returned.
pub fn run_ordered(
    engine: &mut impl Engine,
    req: &EngineRequest,
    cancel: &CancelToken,
) -> EngineResponse {
    if sends_whole(req) {
        return engine.run(req, cancel);
    }
    let original = req.op.expr().clone();
    let mut tree = original.clone();
    let mut walker = Walker {
        engine,
        req,
        lookup: Lookup::new(&req.env),
        start: Instant::now(),
        expand_with: expand_vars(req),
        cancel,
        warnings: Vec::new(),
    };
    let walked = walker.walk(&mut tree);
    match walked {
        Ok(response) => walker.merge_warnings(response),
        Err(failure) => {
            if matches!(&failure, WalkError::Error(EngineError::Cancelled)) {
                return Err(EngineError::Cancelled);
            }
            if tree == original {
                return Err(failure.into_error());
            }
            let reason = failure.reason();
            walker.merge_warnings(Ok(EngineOutput {
                results: vec![tree],
                note: Text::join(
                    [reason, Text::new("msg-engine-partial", "partial result")],
                    "; ",
                ),
                warning: None,
            }))
        }
    }
}

/// Whether the request goes to the engine as one piece: the whole order, angles in degrees, an
/// operation that does not compose, a leaf expression, or a definition at the root. In degree
/// mode the engine chooses, from everything in one request, which variables it rescales to
/// radians, so parts sent one by one can come out in another form than the whole.
fn sends_whole(req: &EngineRequest) -> bool {
    if req.order == EvalOrder::Whole || req.settings.angle_unit == AngleUnit::Degree {
        return true;
    }
    if !matches!(req.op, EngineOp::Simplify { .. } | EngineOp::Expand { .. }) {
        return true;
    }
    match req.op.expr() {
        Expr::Node(Head::Define, _) => true,
        Expr::Node(_, _) => false,
        _ => true,
    }
}

/// The variables every node request of an Expand carries: when `vars` is empty and the root has
/// exactly one free variable, that variable, so a subtree is never expanded with respect to a
/// different variable than the whole expression.
fn expand_vars(req: &EngineRequest) -> Option<Vec<Name>> {
    if let EngineOp::Expand { expr, vars } = &req.op
        && vars.is_empty()
    {
        let free = free_variable_names(expr);
        if free.len() == 1
            && let Some(only) = free.into_iter().next()
        {
            return Some(vec![only.clone()]);
        }
    }
    None
}

/// The pieces every node request shares: the engine to send to, the request each node request
/// is cloned from, the deadline every sub-request's time limit is cut to, the variables an
/// Expand fills in, the cancellation token, and the warnings every sub-response carried.
struct Walker<'a, E: Engine> {
    engine: &'a mut E,
    req: &'a EngineRequest,
    lookup: Lookup<'a>,
    start: Instant,
    expand_with: Option<Vec<Name>>,
    cancel: &'a CancelToken,
    warnings: Vec<Text>,
}

impl<E: Engine> Walker<'_, E> {
    /// Walks `root` in post-order, reducing its children and then sending the root itself;
    /// returns the root's own response when it succeeds with exactly one result.
    fn walk(&mut self, root: &mut Expr) -> Result<EngineResponse, WalkError> {
        self.reduce_children(root)?;
        let response = self.send(root.clone());
        single(&response)?;
        Ok(response)
    }

    /// Replaces `node` by the engine's result for it, after reducing its children. A leaf is
    /// left alone and never sent. A warning the sub-response carried is collected so the final
    /// output keeps it.
    fn reduce(&mut self, node: &mut Expr) -> Result<(), WalkError> {
        self.reduce_children(node)?;
        if matches!(node, Expr::Node(..)) {
            let response = self.send(node.clone());
            if let Ok(EngineOutput {
                warning: Some(warning),
                ..
            }) = &response
            {
                self.warnings.push(warning.clone());
            }
            *node = single(&response)?;
        }
        Ok(())
    }

    /// Reduces the children of `node` that lie outside any binding: every child of a
    /// non-binder, and a binder's [`BinderRole::Outside`] children. A binder's body, bound
    /// variable and limit direction stay untouched, and so does a call's argument that depends
    /// on a name the call binds.
    fn reduce_children(&mut self, node: &mut Expr) -> Result<(), WalkError> {
        let roles: Vec<Option<BinderRole>> = match node {
            Expr::Node(_, children) => (0..children.len()).map(|i| node.binder_role(i)).collect(),
            _ => Vec::new(),
        };
        let bound = self.lookup.passed_variables(node);
        let piecewise = matches!(node, Expr::Node(Head::Fn(name), _)
            if is_piecewise_function(name.as_str()));
        if let Expr::Node(_, children) = node {
            for (i, child) in children.iter_mut().enumerate() {
                let kept = !bound.is_empty() && self.req.env.holds_any(&self.lookup, child, &bound);
                if !kept && matches!(roles[i], None | Some(BinderRole::Outside)) {
                    // The conditions of a `piecewise` call are its odd-indexed arguments.
                    let condition = (piecewise && i % 2 == 1).then(|| child.clone());
                    let warnings_before = self.warnings.len();
                    self.reduce(child)?;
                    if let Some(typed) = condition
                        && has_undefined_side(child)
                    {
                        // The condition stays as typed: the sub-requests' warnings are about
                        // values that were discarded, so they are dropped too.
                        *child = typed;
                        self.warnings.truncate(warnings_before);
                    }
                }
            }
        }
        Ok(())
    }

    /// Sends one node as a request cloned from the walker's request, with only the time that is
    /// left.
    fn send(&mut self, node: Expr) -> EngineResponse {
        let mut sub = self.req.clone();
        *sub.op.expr_mut() = node;
        if let Some(vars) = self.expand_with.as_deref()
            && let EngineOp::Expand { vars: slot, .. } = &mut sub.op
        {
            *slot = vars.to_vec();
        }
        sub.time_limit_ms = remaining_ms(self.req.time_limit_ms, self.start);
        self.engine.run(&sub, self.cancel)
    }

    /// Attaches the collected sub-response warnings to an `Ok` output, combined with any
    /// warning the output already carries, each distinct warning once. An `Err` passes
    /// through unchanged.
    /// A node's unbounded or undefined value counts only while an answer holds it: an unused
    /// `piecewise` branch is evaluated on its own too.
    fn merge_warnings(&self, response: EngineResponse) -> EngineResponse {
        if self.warnings.is_empty() {
            return response;
        }
        match response {
            Ok(mut output) => {
                let mut all = self.warnings.clone();
                for (name, _, special) in SPECIAL_VALUE_WARNINGS {
                    let held = output.results.iter().any(|result| {
                        result.any(|node| matches!(node, Expr::Sym(n) if n.as_str() == name))
                    });
                    if !held {
                        all.retain(|warning| *warning != special);
                    }
                }
                if let Some(warning) = output.warning.take() {
                    all.push(warning);
                }
                let mut seen = std::collections::BTreeSet::new();
                let all = all
                    .into_iter()
                    .filter(|warning| seen.insert(warning.to_string()));
                output.warning = Text::join(all, "; ");
                Ok(output)
            }
            Err(error) => Err(error),
        }
    }
}

/// Whether a side of the reduced condition is `nan`. Such a condition is sent as typed: the
/// engine selects no case for it, and the reply shows what the user wrote.
fn has_undefined_side(condition: &Expr) -> bool {
    matches!(condition, Expr::Node(_, sides)
        if sides.iter().any(|side| matches!(side, Expr::Sym(name) if name.as_str() == "nan")))
}

/// The one result a node response must hold, or why it cannot replace the node.
fn single(response: &EngineResponse) -> Result<Expr, WalkError> {
    match response {
        Ok(EngineOutput { results, .. }) => match results.as_slice() {
            [one] => Ok(one.clone()),
            many => Err(WalkError::Count(many.len())),
        },
        Err(error) => Err(WalkError::Error(error.clone())),
    }
}

/// The milliseconds left of a `limit_ms` deadline started at `start`, saturating at 0.
fn remaining_ms(limit_ms: u64, start: Instant) -> u64 {
    let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    limit_ms.saturating_sub(elapsed_ms)
}

/// Why a node's response cannot replace it.
enum WalkError {
    /// The engine answered with an error.
    Error(EngineError),
    /// The engine answered Ok with a number of results other than one.
    Count(usize),
}

impl WalkError {
    /// The error to return when the walk made no progress.
    fn into_error(self) -> EngineError {
        match self {
            WalkError::Error(error) => error,
            WalkError::Count(count) => EngineError::Internal(format!(
                "the engine gave {count} results for a sub-expression"
            )),
        }
    }

    /// The reason a partial-result note names.
    fn reason(&self) -> Text {
        match self {
            WalkError::Error(EngineError::Timeout) => {
                Text::new("msg-engine-time-limit", "time limit reached")
            }
            WalkError::Error(error) => error.text(),
            WalkError::Count(count) => Text::new(
                "msg-engine-count",
                format!("the engine gave {count} results for a sub-expression"),
            )
            .count(*count),
        }
    }
}
