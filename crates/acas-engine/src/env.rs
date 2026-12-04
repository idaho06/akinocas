//! The definitions an engine request carries (derive-reference §6).

use crate::EngineError;
use acas_expr::{Expr, Head, Name};
use serde::{Deserialize, Serialize};

/// One definition: `target := value`, where the target is a name or a call `f(x, y)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvDef {
    /// The defined name or call.
    pub target: Expr,
    /// The value.
    pub value: Expr,
}

/// The definitions in force, at most one per name (the session already applies "later wins").
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Env {
    /// The definitions.
    pub defs: Vec<EnvDef>,
}

impl Env {
    /// The most nested expansions [`Env::expand`] follows before it gives up.
    pub const MAX_DEPTH: usize = 64;

    /// `expr` with every definition expanded (derive-reference §6; S1 §5; implementation-plan
    /// P4.7). The result is not simplified.
    ///
    /// - A defined variable is replaced by its value, again and again until no defined name is
    ///   left: with `a := b + 1` and `b := 2`, `a·b` becomes `(2 + 1)·2`.
    /// - A call `f(args)` whose arity matches a definition `f(params) := body` becomes `body`
    ///   with the parameters replaced by the arguments simultaneously
    ///   ([`acas_expr::substitute`]), and is then expanded further. A call with another arity,
    ///   or of an undefined function, stays as it is (its arguments are expanded).
    /// - Bound variables follow [`acas_expr::substitute`]: inside the body of `Diff`,
    ///   `Integral`, `Limit`, `Sum`, `Product` or `Taylor`, the bound variable is not expanded
    ///   even when it is defined; bounds, points and orders are.
    /// - A name met again while its own expansion is in progress (`a := a + 1`, or `a := b`,
    ///   `b := a`), or more than [`Env::MAX_DEPTH`] nested expansions, is
    ///   `EngineError::Math("recursive definition of <name>")`.
    pub fn expand(&self, expr: &Expr) -> Result<Expr, EngineError> {
        let mut stack = Vec::new();
        self.walk(expr, &mut stack, &[])
    }

    /// The value defined for the variable `name`, if any.
    fn variable(&self, name: &Name) -> Option<&Expr> {
        self.defs.iter().find_map(|def| match &def.target {
            Expr::Sym(n) if n == name => Some(&def.value),
            _ => None,
        })
    }

    /// The parameters and body of the definition of a call to `name` with `arity` arguments,
    /// when every parameter is a symbol; `None` for any other target or arity.
    fn function(&self, name: &Name, arity: usize) -> Option<(&[Expr], &Expr)> {
        self.defs.iter().find_map(|def| match &def.target {
            Expr::Node(Head::Call(f), params)
                if f == name
                    && params.len() == arity
                    && params.iter().all(|p| matches!(p, Expr::Sym(_))) =>
            {
                Some((params.as_slice(), &def.value))
            }
            _ => None,
        })
    }

    /// The recursive walk behind [`Env::expand`]: `stack` holds the names whose expansion is in
    /// progress, `shadowed` the bound variables of the enclosing binders.
    fn walk(
        &self,
        expr: &Expr,
        stack: &mut Vec<Name>,
        shadowed: &[Name],
    ) -> Result<Expr, EngineError> {
        match expr {
            Expr::Sym(name) => {
                if shadowed.contains(name) {
                    return Ok(expr.clone());
                }
                match self.variable(name) {
                    Some(value) => {
                        enter(stack, name)?;
                        let expanded = self.walk(value, stack, &[])?;
                        stack.pop();
                        Ok(expanded)
                    }
                    None => Ok(expr.clone()),
                }
            }
            Expr::Node(head, children) => {
                if let Some(bound) = binder_variable(head, children) {
                    // A binder: its body (child 0) does not expand the bound variable; the
                    // bound variable itself (child 1) and a limit's direction (child 3) are
                    // kept; the other children are outside the binding.
                    let mut inner = shadowed.to_vec();
                    inner.push(bound.clone());
                    let mut walked = Vec::with_capacity(children.len());
                    for (i, child) in children.iter().enumerate() {
                        let next = match i {
                            0 => self.walk(child, stack, &inner)?,
                            1 => child.clone(),
                            3 if matches!(head, Head::Limit) => child.clone(),
                            _ => self.walk(child, stack, shadowed)?,
                        };
                        walked.push(next);
                    }
                    Ok(Expr::Node(head.clone(), walked))
                } else if let Head::Call(name) = head {
                    // A call: the arguments expand first; a matching definition then replaces
                    // the parameters by the walked arguments simultaneously.
                    let mut args = Vec::with_capacity(children.len());
                    for child in children {
                        args.push(self.walk(child, stack, shadowed)?);
                    }
                    match self.function(name, children.len()) {
                        Some((params, value)) => {
                            enter(stack, name)?;
                            let pairs: Vec<(Expr, Expr)> =
                                params.iter().cloned().zip(args).collect();
                            let body = acas_expr::substitute(value, &pairs);
                            let expanded = self.walk(&body, stack, &[])?;
                            stack.pop();
                            Ok(expanded)
                        }
                        None => Ok(Expr::Node(head.clone(), args)),
                    }
                } else {
                    let mut walked = Vec::with_capacity(children.len());
                    for child in children {
                        walked.push(self.walk(child, stack, shadowed)?);
                    }
                    Ok(Expr::Node(head.clone(), walked))
                }
            }
            leaf => Ok(leaf.clone()),
        }
    }
}

/// Marks `name` as being expanded, refusing a cycle or more than [`Env::MAX_DEPTH`] nested
/// expansions.
fn enter(stack: &mut Vec<Name>, name: &Name) -> Result<(), EngineError> {
    if stack.contains(name) || stack.len() >= Env::MAX_DEPTH {
        return Err(EngineError::Math(format!(
            "recursive definition of {}",
            name.as_str()
        )));
    }
    stack.push(name.clone());
    Ok(())
}

/// The bound variable of a binder node (`Diff`, `Integral`, `Limit`, `Sum`, `Product`,
/// `Taylor`) with at least two children and a `Sym` in child 1.
fn binder_variable<'a>(head: &Head, children: &'a [Expr]) -> Option<&'a Name> {
    let is_binder = matches!(
        head,
        Head::Diff | Head::Integral | Head::Limit | Head::Sum | Head::Product | Head::Taylor
    );
    match (is_binder, children.get(1)) {
        (true, Some(Expr::Sym(name))) => Some(name),
        _ => None,
    }
}
