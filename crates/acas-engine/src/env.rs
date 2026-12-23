//! The definitions an engine request carries.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use crate::EngineError;
use acas_expr::ast::BinderRole;
use acas_expr::{Expr, Head, Name, free_variable_names};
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

    /// The most nodes [`Env::expand`] visits before it gives up. Diamond definitions (each one
    /// twice the previous) grow the expanded tree exponentially; without a work cap the
    /// expansion would exhaust memory before any result exists to cap.
    pub const MAX_EXPAND_STEPS: usize = 1_000_000;

    /// `expr` with every definition expanded. The result is not simplified.
    ///
    /// - A defined variable is replaced by its value, again and again until no defined name is
    ///   left: with `a := b + 1` and `b := 2`, `a·b` becomes `(2 + 1)·2`.
    /// - A call `f(args)` whose arity matches a definition `f(params) := body` becomes `body`
    ///   with the parameters replaced by the arguments simultaneously in the whole body, also
    ///   as the variable of a binder ([`acas_expr::substitute_text`]): with
    ///   `g(x) := diff(x^3, x)`, `g(2)` expands to `diff(2^3, 2)` and `g(y)` to `diff(y^3, y)`.
    ///   Free names of the body are still captured by an enclosing binder of the call. The result
    ///   is then expanded further. A call with another arity, or of an undefined function,
    ///   stays as it is (its arguments are expanded).
    /// - An argument's free name is not captured by the index of a `sum`, `prod` or `vector` in
    ///   the body, unless that index is a parameter: the index is renamed first, to the old name
    ///   followed by `_1`, `_2`, …, the first that the call does not use. With
    ///   `h(p) := vector(r + p, r, 3)`, `h(r)` becomes `vector(r_1 + r, r_1, 3)`. Every other
    ///   binder captures the name.
    /// - A parameter that the body uses as a bound variable, itself or through another defined
    ///   function, keeps the name passed for it unexpanded in all of that call's arguments:
    ///   with `x := 3` and `slope(u, t) := diff(u, t)`, `slope(x^2, x)` becomes `diff(x^2, x)`.
    ///   Once the arguments are in the body, the name stays inside a binder and expands
    ///   outside it.
    /// - Bound variables stay symbolic through definitions: inside the body of `Diff`,
    ///   `Integral`, `Limit`, `Sum`, `Product` or `Taylor`, the bound variable is not expanded
    ///   even when it is defined — also when
    ///   it is reached through a defined value (`x := 3`, `a := x`, so `Integral(a, x)`
    ///   becomes `Integral(x, x)`) or through a function body (`f(t) := t^2 + x`, so
    ///   `Integral(f(2), x)` becomes `Integral(2^2 + x, x)`): a free name in a function body
    ///   is captured by an enclosing binder (dynamic scope). Bounds, points and
    ///   orders are outside the binding and expand normally.
    /// - A name met again while its own expansion is in progress (`a := a + 1`, or `a := b`,
    ///   `b := a`), or more than [`Env::MAX_DEPTH`] nested expansions, is
    ///   `EngineError::Math("recursive definition of <name>")`.
    /// - More than [`Env::MAX_EXPAND_STEPS`] nodes visited is `EngineError::TooLarge`.
    pub fn expand(&self, expr: &Expr) -> Result<Expr, EngineError> {
        let lookup = Lookup::new(self);
        let mut stack = Vec::new();
        let mut steps = 0;
        self.walk(expr, &lookup, &mut stack, &[], &mut steps)
    }

    /// Whether `expr`, expanded with the variables `names` kept, holds one of them free: it
    /// then means something else expanded on its own than inside a binder of that name. An
    /// expression that does not expand counts as holding one.
    pub(crate) fn holds_any(&self, lookup: &Lookup<'_>, expr: &Expr, names: &[Name]) -> bool {
        self.walk(expr, lookup, &mut Vec::new(), names, &mut 0)
            .map_or(true, |expanded| {
                free_variable_names(&expanded)
                    .into_iter()
                    .any(|name| names.contains(name))
            })
    }

    /// The recursive walk behind [`Env::expand`]: `lookup` holds the indexed definitions,
    /// `stack` the names whose expansion is in progress, `shadowed` the bound variables of the
    /// enclosing binders, and `steps` the node-visit budget. A defined value and a substituted
    /// function body are walked with the current `shadowed` list, so a bound variable stays
    /// symbolic through both.
    fn walk(
        &self,
        expr: &Expr,
        lookup: &Lookup<'_>,
        stack: &mut Vec<Name>,
        shadowed: &[Name],
        steps: &mut usize,
    ) -> Result<Expr, EngineError> {
        *steps += 1;
        if *steps > Self::MAX_EXPAND_STEPS {
            return Err(EngineError::TooLarge(format!(
                "expansion visited more than {} nodes",
                Self::MAX_EXPAND_STEPS
            )));
        }
        match expr {
            Expr::Sym(name) => {
                if shadowed.contains(name) {
                    return Ok(expr.clone());
                }
                match lookup.variable(name) {
                    Some(value) => {
                        enter(stack, name)?;
                        let expanded = self.walk(value, lookup, stack, shadowed, steps)?;
                        stack.pop();
                        Ok(expanded)
                    }
                    None => Ok(expr.clone()),
                }
            }
            Expr::Node(head, children) => {
                let bound = expr.bound_variables();
                if !bound.is_empty() {
                    // A binder: its body (child 0) does not expand the bound variables; the
                    // bound variables themselves (child 1) and a limit's direction (child 3)
                    // are kept; the other children are outside the binding.
                    let mut inner = shadowed.to_vec();
                    inner.extend(bound.iter().map(|name| (*name).clone()));
                    let walked = children
                        .iter()
                        .enumerate()
                        .map(|(i, child)| match expr.binder_role(i) {
                            Some(BinderRole::Body) => {
                                self.walk(child, lookup, stack, &inner, steps)
                            }
                            Some(BinderRole::BoundVariable | BinderRole::Direction) => {
                                Ok(child.clone())
                            }
                            Some(BinderRole::Outside) | None => {
                                self.walk(child, lookup, stack, shadowed, steps)
                            }
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    Ok(Expr::Node(head.clone(), walked))
                } else {
                    // Every child expands the same way. A call whose arity matches a
                    // definition then replaces the parameters by the walked arguments
                    // simultaneously, everywhere in the body, the variable of a binder
                    // included.
                    let passed = lookup.passed_variables(expr);
                    let kept;
                    let inner = if passed.is_empty() {
                        shadowed
                    } else {
                        kept = [shadowed, &passed].concat();
                        &kept
                    };
                    let mut walked = Vec::with_capacity(children.len());
                    for child in children {
                        walked.push(self.walk(child, lookup, stack, inner, steps)?);
                    }
                    if let Head::Call(name) = head
                        && let Some((params, value)) = lookup.function(name, children.len())
                    {
                        enter(stack, name)?;
                        let value = free_the_arguments(value, params, &walked);
                        let pairs: Vec<(Expr, Expr)> = params.iter().cloned().zip(walked).collect();
                        let body = acas_expr::substitute_text(&value, &pairs);
                        let expanded = self.walk(&body, lookup, stack, shadowed, steps)?;
                        stack.pop();
                        Ok(expanded)
                    } else {
                        Ok(Expr::Node(head.clone(), walked))
                    }
                }
            }
            leaf => Ok(leaf.clone()),
        }
    }
}

/// The definitions of an [`Env`] indexed by name, built once per [`Env::expand`] so the walk
/// does not scan `defs` at every leaf. The first definition of a name wins, exactly as a linear
/// scan of `defs` finds it.
pub(crate) struct Lookup<'a> {
    /// The value defined for each variable name.
    variables: HashMap<&'a Name, &'a Expr>,
    /// Each call definition whose parameters are all symbols, by name and arity: its parameters
    /// and body.
    functions: HashMap<(&'a Name, usize), (&'a [Expr], &'a Expr)>,
    /// The positions of the parameters each of those functions binds in its body.
    bound: HashMap<(&'a Name, usize), Vec<usize>>,
}

impl<'a> Lookup<'a> {
    /// Indexes `env`'s definitions.
    pub(crate) fn new(env: &'a Env) -> Self {
        let mut variables = HashMap::new();
        let mut functions = HashMap::new();
        for def in &env.defs {
            match &def.target {
                Expr::Sym(name) => {
                    variables.entry(name).or_insert(&def.value);
                }
                Expr::Node(Head::Call(name), params)
                    if params.iter().all(|p| matches!(p, Expr::Sym(_))) =>
                {
                    functions
                        .entry((name, params.len()))
                        .or_insert((params.as_slice(), &def.value));
                }
                _ => {}
            }
        }
        let mut lookup = Self {
            variables,
            functions,
            bound: HashMap::new(),
        };
        lookup.find_bound_parameters();
        lookup
    }

    /// Fills [`Lookup::bound`]. A parameter is bound when the body has a binder on it or passes
    /// it to a function at a bound position, so the positions grow until nothing changes, which
    /// also ends for functions that call themselves or each other.
    fn find_bound_parameters(&mut self) {
        loop {
            let mut found = Vec::new();
            for (&function, &(params, body)) in &self.functions {
                for (position, param) in params.iter().enumerate() {
                    let known = self.bound.get(&function);
                    if let Expr::Sym(name) = param
                        && !known.is_some_and(|positions| positions.contains(&position))
                        && self.binds(body, name)
                    {
                        found.push((function, position));
                    }
                }
            }
            if found.is_empty() {
                return;
            }
            for (function, position) in found {
                self.bound.entry(function).or_default().push(position);
            }
        }
    }

    /// Whether `expr` binds `name` somewhere, itself or through a call.
    fn binds(&self, expr: &Expr, name: &Name) -> bool {
        let Expr::Node(_, children) = expr else {
            return false;
        };
        expr.bound_variables().contains(&name)
            || self.passed_variables(expr).contains(name)
            || children.iter().any(|child| self.binds(child, name))
    }

    /// The names `expr`, a call, passes for parameters its function binds: a name, or each name
    /// of a vector of them. Empty for any other expression.
    pub(crate) fn passed_variables(&self, expr: &Expr) -> Vec<Name> {
        let Expr::Node(Head::Call(function), args) = expr else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for &position in self
            .bound
            .get(&(function, args.len()))
            .into_iter()
            .flatten()
        {
            let items = match &args[position] {
                Expr::Node(Head::Vector, items) => items.as_slice(),
                arg => std::slice::from_ref(arg),
            };
            names.extend(items.iter().filter_map(|item| match item {
                Expr::Sym(name) => Some(name.clone()),
                _ => None,
            }));
        }
        names
    }

    /// The value defined for the variable `name`, if any.
    fn variable(&self, name: &Name) -> Option<&'a Expr> {
        self.variables.get(name).copied()
    }

    /// The parameters and body of the definition of a call to `name` with `arity` arguments,
    /// when every parameter is a symbol; `None` for any other target or arity.
    fn function(&self, name: &Name, arity: usize) -> Option<(&'a [Expr], &'a Expr)> {
        self.functions.get(&(name, arity)).copied()
    }
}

/// `body` with each generator index that would capture a free name of `args` renamed, the
/// indices named by `params` excepted: those take the argument itself.
fn free_the_arguments<'a>(body: &'a Expr, params: &[Expr], args: &[Expr]) -> Cow<'a, Expr> {
    // Most bodies have no generator, and the arguments, which can be large, then need no walk.
    if !has_generator(body) {
        return Cow::Borrowed(body);
    }
    let mut captured: BTreeSet<&Name> = args.iter().flat_map(free_variable_names).collect();
    for param in params {
        if let Expr::Sym(name) = param {
            captured.remove(name);
        }
    }
    if !has_captured_index(body, &captured) {
        return Cow::Borrowed(body);
    }
    let mut taken = BTreeSet::new();
    for expr in params.iter().chain(args).chain([body]) {
        collect_names(expr, &mut taken);
    }
    let mut renamed = body.clone();
    rename_indices(&mut renamed, &captured, &mut taken);
    Cow::Owned(renamed)
}

/// Whether `head` is a generator, whose index is renamed rather than left to capture.
fn is_generator(head: &Head) -> bool {
    match head {
        Head::Sum | Head::Product => true,
        Head::Fn(name) => name.as_str() == "vector",
        _ => false,
    }
}

/// Whether `expr` holds a generator at any depth.
fn has_generator(expr: &Expr) -> bool {
    match expr {
        Expr::Node(head, children) => is_generator(head) || children.iter().any(has_generator),
        _ => false,
    }
}

/// Whether a generator in `expr`, at any depth, has its index in `captured`.
fn has_captured_index(expr: &Expr, captured: &BTreeSet<&Name>) -> bool {
    let Expr::Node(head, children) = expr else {
        return false;
    };
    let captures = is_generator(head)
        && matches!(children.get(1), Some(Expr::Sym(index)) if captured.contains(index));
    captures
        || children
            .iter()
            .any(|child| has_captured_index(child, captured))
}

/// Adds every name in `expr`, bound or free, to `names`.
fn collect_names(expr: &Expr, names: &mut BTreeSet<Name>) {
    match expr {
        Expr::Sym(name) => {
            names.insert(name.clone());
        }
        Expr::Node(_, children) => {
            for child in children {
                collect_names(child, names);
            }
        }
        _ => {}
    }
}

/// Renames, inner generators first, each index in `expr` that is in `captured` to a name outside
/// `taken`, which gains it.
fn rename_indices(expr: &mut Expr, captured: &BTreeSet<&Name>, taken: &mut BTreeSet<Name>) {
    let Expr::Node(head, children) = expr else {
        return;
    };
    for child in children.iter_mut() {
        rename_indices(child, captured, taken);
    }
    if !is_generator(head) {
        return;
    }
    // The bounds, from child 2 on, are outside the binding.
    let [body, Expr::Sym(index), ..] = children.as_mut_slice() else {
        return;
    };
    if !captured.contains(index) {
        return;
    }
    let mut suffix = 1_usize;
    let fresh = loop {
        let candidate = Name::new(format!("{}_{suffix}", index.as_str()));
        if !taken.contains(&candidate) {
            break candidate;
        }
        suffix += 1;
    };
    taken.insert(fresh.clone());
    rename_free(body, index, &fresh);
    *index = fresh;
}

/// Renames the free occurrences of `from` in `expr` to `to`: a binder of `from` inside keeps its
/// body and variable.
fn rename_free(expr: &mut Expr, from: &Name, to: &Name) {
    if matches!(expr, Expr::Sym(name) if name == from) {
        *expr = Expr::Sym(to.clone());
        return;
    }
    let binds = expr.bound_variables().contains(&from);
    let roles: Vec<Option<BinderRole>> = match expr {
        Expr::Node(_, children) => (0..children.len()).map(|i| expr.binder_role(i)).collect(),
        _ => return,
    };
    let Expr::Node(_, children) = expr else {
        return;
    };
    for (child, role) in children.iter_mut().zip(roles) {
        match role {
            Some(BinderRole::Direction) => {}
            Some(BinderRole::Body | BinderRole::BoundVariable) if binds => {}
            _ => rename_free(child, from, to),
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
