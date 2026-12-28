//! The renaming that keeps a declaration off a ranged binder's variable.
//!
//! A ranged binder — a definite integral, a sum, a product, a limit, a list generator other
//! than `solve` — runs its variable over the limits the node gives it, so a declared range of
//! the variable's name says nothing about the values the variable takes. The request boundary
//! renames such a variable to a fresh name, runs the operation under settings that declare
//! the fresh name with the narrowed domain, and renames the results back:
//!
//! - a binder's variable is renamed only when the request declares its name and the narrowed
//!   declaration — the domain kept, the range dropped — differs from the declared one;
//! - one fresh name (`x_1`, `x_2`, …) serves each (name, narrowed domain) pair, the first
//!   that occurs nowhere in the operation, the settings or the environment, so a rename
//!   captures no name;
//! - the inner settings carry one extra assumption per fresh name, the original entries
//!   staying for the free occurrences of the original name;
//! - inside a binder's body a nested binder of the same name keeps its own scope, while a
//!   nested `Diff`, indefinite `Integral` or `Taylor` of the same name renames through,
//!   bound-variable child included, because its value is again a function of the enclosing
//!   variable.

use std::borrow::Cow;
use std::collections::HashSet;

use acas_engine::{Assumption, EngineOp, EngineOutput, Env, EvalSettings, VarDomain};
use acas_expr::ast::BinderRole;
use acas_expr::names::{ROOT_OF, is_list_generator, is_solve_function};
use acas_expr::{Expr, Head, Name};

use crate::engine::op_exprs;

/// The renaming of one request's ranged binders: the fresh name of each renamed (name,
/// narrowed domain) pair, and the names a fresh name avoids.
pub(crate) struct BoundNames {
    /// The (original name, narrowed domain, fresh name) of each pair handed out, in the order
    /// handed out.
    fresh: Vec<(Name, VarDomain, Name)>,
    /// Every name a fresh name must not collide with: the operation's, the settings' and the
    /// environment's, plus the names already handed out.
    taken: HashSet<Name>,
}

impl BoundNames {
    /// The renaming state for one request, with `taken` holding every name of the operation's
    /// expressions and variable lists, of the settings' assumptions and of the environment's
    /// definitions.
    pub(crate) fn new(op: &EngineOp, settings: &EvalSettings, env: &Env) -> Self {
        let mut taken = HashSet::new();
        for expr in op_exprs(op) {
            collect_names(expr, &mut taken);
        }
        for assumption in &settings.assumptions {
            taken.insert(assumption.var.clone());
        }
        for def in &env.defs {
            collect_names(&def.target, &mut taken);
            collect_names(&def.value, &mut taken);
        }
        match op {
            EngineOp::Expand { vars, .. }
            | EngineOp::Factor { vars, .. }
            | EngineOp::Solve { vars, .. } => taken.extend(vars.iter().cloned()),
            EngineOp::SolveGeneral { var, .. } => taken.extend(var.iter().cloned()),
            _ => {}
        }
        Self {
            fresh: Vec::new(),
            taken,
        }
    }

    /// Renames the ranged binders' variables in every expression of `op` and returns the
    /// settings the operation runs under: the request's own, borrowed, when no name was
    /// renamed, else a clone carrying one extra assumption per fresh name — the original
    /// entries stay, for the free occurrences of the original name.
    pub(crate) fn rename_op<'a>(
        &mut self,
        op: &mut EngineOp,
        settings: &'a EvalSettings,
    ) -> Cow<'a, EvalSettings> {
        for expr in op.exprs_mut() {
            *expr = self.rename_binders(expr, settings);
        }
        if self.fresh.is_empty() {
            return Cow::Borrowed(settings);
        }
        let mut inner = settings.clone();
        for (_, narrowed, fresh) in &self.fresh {
            inner.assumptions.push(Assumption {
                var: fresh.clone(),
                domain: narrowed.clone(),
            });
        }
        Cow::Owned(inner)
    }

    /// Replaces every fresh symbol of the output's results by its original name, everywhere
    /// in the tree, so an unevaluated binder reads as typed. Does nothing when no name was
    /// handed out.
    pub(crate) fn restore(&self, output: &mut EngineOutput) {
        if self.fresh.is_empty() {
            return;
        }
        for result in &mut output.results {
            *result = result.map_bottom_up(|node| match node {
                Expr::Sym(name) => match self.original_of(&name) {
                    Some(original) => Expr::Sym(original.clone()),
                    None => Expr::Sym(name),
                },
                other => other,
            });
        }
    }

    /// `expr` with every ranged binder's declared variable renamed: at a binder whose variable
    /// the request declares and whose narrowed declaration differs, the bound variable
    /// (child 1) and its bound occurrences in the body (child 0) take the fresh name, and
    /// every child is walked on, so nested binders are renamed too; the other children stay
    /// outside the binding and keep the original name.
    fn rename_binders(&mut self, expr: &Expr, settings: &EvalSettings) -> Expr {
        let Expr::Node(head, children) = expr else {
            return expr.clone();
        };
        if is_ranged_binder(expr)
            && let Some(variable) = expr.bound_variable()
            && let Some(narrowed) = narrowed_domain(variable, *head == Head::Integral, settings)
        {
            let fresh = self.fresh_name(variable, &narrowed);
            let renamed: Vec<Expr> = children
                .iter()
                .enumerate()
                .map(|(i, child)| match i {
                    0 => rename_bound(child, variable, &fresh),
                    1 => Expr::Sym(fresh.clone()),
                    _ => child.clone(),
                })
                .collect();
            return Expr::Node(
                head.clone(),
                renamed
                    .iter()
                    .map(|child| self.rename_binders(child, settings))
                    .collect(),
            );
        }
        Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| self.rename_binders(child, settings))
                .collect(),
        )
    }

    /// The fresh name of the (`original`, `narrowed`) pair — `x_1`, `x_2`, …, the first that
    /// `taken` does not hold — handed out once and reused for every binder with that pair.
    fn fresh_name(&mut self, original: &Name, narrowed: &VarDomain) -> Name {
        if let Some((_, _, fresh)) = self
            .fresh
            .iter()
            .find(|(name, domain, _)| name == original && domain == narrowed)
        {
            return fresh.clone();
        }
        let mut suffix = 1_usize;
        let fresh = loop {
            let candidate = Name::new(format!("{}_{suffix}", original.as_str()));
            if !self.taken.contains(&candidate) {
                break candidate;
            }
            suffix += 1;
        };
        self.taken.insert(fresh.clone());
        self.fresh
            .push((original.clone(), narrowed.clone(), fresh.clone()));
        fresh
    }

    /// The original name of a fresh `name`, if this request handed it out.
    fn original_of(&self, name: &Name) -> Option<&Name> {
        self.fresh
            .iter()
            .find(|(_, _, fresh)| fresh == name)
            .map(|(original, _, _)| original)
    }
}

/// Whether `expr` is a ranged binder — a definite `Integral`, a `Sum`, a `Product`, a `Limit`
/// or a list generator other than `solve` — whose variable runs over the limits the node
/// gives it, so a declared range of the variable's name says nothing about it. A `Diff`, an
/// indefinite `Integral`, a `Taylor` and a `solve` are not ranged: their variable keeps its
/// name and its declaration.
fn is_ranged_binder(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Integral, children) => children.len() == 4,
        Expr::Node(Head::Sum | Head::Product | Head::Limit, _) => true,
        Expr::Node(Head::Fn(name), _) => {
            is_list_generator(name.as_str()) && !is_solve_function(name.as_str())
        }
        _ => false,
    }
}

/// The narrowed declaration of `variable` at a binder — the domain its declared entries keep
/// when the range is dropped: `Complex` when any entry is complex, else `Integer` when any
/// entry is integer (`Real` at a definite integral, whose variable is continuous), else
/// `Real`. `None` when the request declares nothing for the name or every entry already is
/// the narrowed domain, so the binder keeps its variable and its declaration.
fn narrowed_domain(variable: &Name, definite: bool, settings: &EvalSettings) -> Option<VarDomain> {
    let entries: Vec<&VarDomain> = settings
        .assumptions
        .iter()
        .filter(|assumption| &assumption.var == variable)
        .map(|assumption| &assumption.domain)
        .collect();
    if entries.is_empty() {
        return None;
    }
    let narrowed = if entries.iter().any(|domain| **domain == VarDomain::Complex) {
        VarDomain::Complex
    } else if entries.iter().any(|domain| **domain == VarDomain::Integer) {
        if definite {
            VarDomain::Real
        } else {
            VarDomain::Integer
        }
    } else {
        VarDomain::Real
    };
    entries
        .iter()
        .any(|domain| **domain != narrowed)
        .then_some(narrowed)
}

/// `expr` with the occurrences of `from` that the enclosing binder binds renamed to `to`: a
/// symbol `from` becomes `to`. At a nested node that binds `from` itself, a ranged binder or
/// a `solve` keeps its body and its bound variable — an inner scope — and renames its other
/// children, while any other binder (a `Diff`, an indefinite `Integral`, a `Taylor`) renames
/// through, bound-variable child included, because its value is again a function of the
/// enclosing variable. A limit's direction word is never renamed.
fn rename_bound(expr: &Expr, from: &Name, to: &Name) -> Expr {
    match expr {
        Expr::Sym(name) if name == from => Expr::Sym(to.clone()),
        Expr::Node(head, children) => {
            let binds_from = expr.bound_variables().contains(&from);
            let inner_scope = binds_from
                && (is_ranged_binder(expr)
                    || matches!(head, Head::Fn(name) | Head::Call(name)
                        if is_solve_function(name.as_str()) || name.as_str() == ROOT_OF));
            Expr::Node(
                head.clone(),
                children
                    .iter()
                    .enumerate()
                    .map(|(i, child)| match expr.binder_role(i) {
                        // A limit's direction is a word, never a variable.
                        Some(BinderRole::Direction) => child.clone(),
                        // An inner scope keeps its body and its bound variable.
                        Some(BinderRole::Body | BinderRole::BoundVariable) if inner_scope => {
                            child.clone()
                        }
                        _ => rename_bound(child, from, to),
                    })
                    .collect(),
            )
        }
        _ => expr.clone(),
    }
}

/// Adds every name of `expr` — symbol leaves and function heads — to `taken`.
fn collect_names(expr: &Expr, taken: &mut HashSet<Name>) {
    match expr {
        Expr::Sym(name) => {
            taken.insert(name.clone());
        }
        Expr::Node(head, children) => {
            if let Head::Fn(name) | Head::Call(name) = head {
                taken.insert(name.clone());
            }
            for child in children {
                collect_names(child, taken);
            }
        }
        _ => {}
    }
}
