//! The definitions an engine request carries.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use crate::EngineError;
use acas_expr::ast::BinderRole;
use acas_expr::names::ROOT_OF;
use acas_expr::{Expr, Head, Name, build, free_variable_names, has_free_variable};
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
    ///   with the parameters replaced by the arguments simultaneously. An argument that is a
    ///   variable name, or a vector of them, is pasted as text in the whole body, the variable
    ///   of a binder included ([`acas_expr::substitute_text`]): with `g(x) := diff(x^3, x)`,
    ///   `g(y)` expands to `diff(y^3, y)`. The constants (`pi`, `e`, `i`, `inf`, …) are not
    ///   variable names. Free names of the body are still captured by an enclosing binder of the
    ///   call. The result is then expanded further. A call with another arity, or of an
    ///   undefined function, stays as it is (its arguments are expanded).
    /// - Any other argument is a value, and a value cannot be a binder's variable. When its
    ///   parameter is bound in the body — directly, or through another defined function whose
    ///   calls receiving the parameter are expanded first, so the binding becomes direct — at a
    ///   binder that keeps its variable (`sum`, `prod`, `vector`, `lim`, definite `int`,
    ///   `solve`, `iterate`, `iterates`), the binder's variable and body stay bound and the
    ///   value goes to the bounds, the limit points, the start values and every free occurrence
    ///   of the parameter: with `s(x) := x + sum(x^2, x, 1, x)`, `s(5)` expands to
    ///   `5 + sum(x^2, x, 1, 5)`.
    /// - At an open binder (`diff`, `taylor`, indefinite `int`), the outermost one on the
    ///   parameter becomes `iterate(node, p, arg, 1)` — the node evaluated at `p` = `arg` —
    ///   with `p` kept inside the node, the other parameters replaced as usual, the children
    ///   outside the binding (a Taylor point or degree, a derivative order) taking the argument,
    ///   and free occurrences of `p` elsewhere taking it too: with `g(x) := diff(x^3, x)`, `g(2)`
    ///   expands to `iterate(diff(x^3, x), x, 2, 1)`. Open binders nested inside another open
    ///   binder on `p` or inside the body of a kept binder on `p` are not wrapped.
    /// - A binder whose own body never mentions its variable is only a slot naming it and is
    ///   filled in as text: with `total(u, k) := sum(u, k, 1, 3)`, `total(x, 5)` expands to
    ///   `sum(x, 5, 1, 3)`, and with `slope(u, t) := diff(u, t)`, `slope(x^2, 3)` expands to
    ///   `diff(x^2, 3)`.
    /// - An argument's free name is not captured by the index of a `sum`, `prod` or `vector` in
    ///   the body: the index is renamed first, to the old name followed by `_1`, `_2`, …, the
    ///   first that the call does not use. With `h(p) := vector(r + p, r, 3)`, `h(r)` becomes
    ///   `vector(r_1 + r, r_1, 3)`. An index named by a parameter that takes its argument is
    ///   excepted.
    /// - A parameter given a value is renamed the same way when another argument uses its name,
    ///   whatever binds it: with `h(x, y) := diff(x*y, x)`, `h(3, x+1)` expands to
    ///   `iterate(diff(x_1*(x+1), x_1), x_1, 3, 1)`. A variable of the body's own, other than
    ///   the index of a `sum`, `prod` or `vector`, is the one the arguments are written in: with
    ///   `d(u) := diff(u, t)`, `d(t^2)` expands to `diff(t^2, t)`.
    /// - The names of a function reached through another call stay its own. While the inner
    ///   calls receiving a value are expanded, every parameter of the caller goes by a fresh
    ///   name in the body, so a free name of an inner body is not taken for the caller's
    ///   parameter, and an index of an inner body is renamed rather than left to capture an
    ///   argument's name. The fresh name then gets the parameter's original name back, or a
    ///   numbered one where that name is taken. With `p(t) := x*diff(t^2, t)` and `q(x) := p(x)`, `q(3)`
    ///   expands to `x*iterate(diff(x_1^2, x_1), x_1, 3, 1)`.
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
        charge(steps)?;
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
                    // simultaneously: a name argument as text everywhere, a value for a bound
                    // parameter only outside the binders that keep their variable.
                    let passed = lookup.passed_variables(expr);
                    let kept_names;
                    let inner = if passed.is_empty() {
                        shadowed
                    } else {
                        kept_names = [shadowed, &passed].concat();
                        &kept_names
                    };
                    let mut walked = Vec::with_capacity(children.len());
                    for child in children {
                        walked.push(self.walk(child, lookup, stack, inner, steps)?);
                    }
                    if let Head::Call(name) = head
                        && let Some((params, value)) = lookup.function(name, children.len())
                    {
                        enter(stack, name)?;
                        let bound_positions = lookup.bound_positions(name, children.len());
                        // The parameters that receive a value at a bound position: the calls of
                        // the body that receive them are expanded first, so a binding through a
                        // call becomes direct.
                        let values: BTreeSet<Name> = params
                            .iter()
                            .zip(&walked)
                            .enumerate()
                            .filter(|(i, _)| bound_positions.contains(i))
                            .filter_map(|(_, (param, arg))| match param {
                                Expr::Sym(name) if !is_name_argument(arg) => Some(name.clone()),
                                _ => None,
                            })
                            .collect();
                        // While the inner calls are expanded, every parameter goes by a fresh
                        // name in the body and the parameter list: pasted as text into an inner
                        // body, its own name would be taken for a free name of the inner
                        // function. The fresh names get the original names back as soon as the
                        // inner calls are expanded.
                        let (value, params, values) = if values.is_empty() {
                            (Cow::Borrowed(value), Cow::Borrowed(params), values)
                        } else {
                            let (body, params, values, give_back) = freshen(value, params, &values);
                            let expanded = expand_received(&body, &values, lookup, stack, steps)?;
                            let (body, params, values) = restore(
                                expanded, params, values, &give_back, &walked, children, name,
                            );
                            (Cow::Owned(body), Cow::Owned(params), values)
                        };
                        // The kept parameters: a value whose binder keeps its variable stays
                        // bound, and the value goes to the bounds and the free occurrences.
                        let kept: BTreeSet<Name> = values
                            .iter()
                            .filter(|name| has_binder(value.as_ref(), name, keeps_variable))
                            .cloned()
                            .collect();
                        // The opened parameters: a value at an open binder evaluates the binder
                        // at it, wrapped in an `iterate` node that keeps the variable bound.
                        let opened: BTreeSet<Name> = values
                            .iter()
                            .filter(|name| has_binder(value.as_ref(), name, is_open_binder))
                            .cloned()
                            .collect();
                        let body = free_the_arguments(value.as_ref(), &params, &walked, &kept);
                        let pairs: Vec<(Expr, Expr)> = params.iter().cloned().zip(walked).collect();
                        let substituted = subst_call(body.as_ref(), &pairs, &kept, &opened);
                        let expanded = self.walk(&substituted, lookup, stack, shadowed, steps)?;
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

    /// The positions of the parameters of a call to `name` with `arity` arguments that the body
    /// binds, directly or through another defined function.
    fn bound_positions(&self, name: &Name, arity: usize) -> Vec<usize> {
        self.bound.get(&(name, arity)).cloned().unwrap_or_default()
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

/// `body` with each generator index that would capture a free name of `args` renamed. The
/// indices named by a parameter that takes its argument are excepted, and so is a kept
/// parameter's index unless another argument uses its name: a kept index stays, so the other
/// argument's name must not fall into its binding.
fn free_the_arguments<'a>(
    body: &'a Expr,
    params: &[Expr],
    args: &[Expr],
    kept: &BTreeSet<Name>,
) -> Cow<'a, Expr> {
    // Most bodies have no generator, and the arguments, which can be large, then need no walk.
    if !has_generator(body) {
        return Cow::Borrowed(body);
    }
    let arg_free: Vec<BTreeSet<&Name>> = args.iter().map(free_variable_names).collect();
    let mut captured: BTreeSet<&Name> = arg_free.iter().flatten().copied().collect();
    for (i, param) in params.iter().enumerate() {
        let Expr::Sym(name) = param else {
            continue;
        };
        let excepted = if kept.contains(name) {
            !arg_free
                .iter()
                .enumerate()
                .any(|(j, free)| j != i && free.contains(name))
        } else {
            true
        };
        if excepted {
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

/// The body and parameters with every parameter renamed to a fresh name, the fresh names of the
/// value-receiving parameters, and the pairs giving each fresh name back its parameter's
/// original name.
type Freshened = (Expr, Vec<Expr>, BTreeSet<Name>, Vec<(Name, Name)>);

/// `body` and `params` with every parameter renamed to a fresh name, the fresh names of
/// `values`, and the pairs giving each fresh name back its parameter's original name. A fresh
/// name is one the parser cannot produce, so it occurs in no definition: neither in the body,
/// the arguments nor any function body an inner call can inline. A call gives its fresh names
/// back before another call is expanded, so the position in the parameter list tells them
/// apart.
fn freshen(body: &Expr, params: &[Expr], values: &BTreeSet<Name>) -> Freshened {
    let mut give_back: Vec<(Name, Name)> = Vec::new();
    for (position, param) in params.iter().enumerate() {
        let Expr::Sym(name) = param else {
            continue;
        };
        if give_back.iter().any(|(_, original)| original == name) {
            continue;
        }
        give_back.push((Name::new(format!("\u{0}{position}")), name.clone()));
    }
    let fresh_of = |name: &Name| {
        give_back
            .iter()
            .find(|(_, original)| original == name)
            .map(|(fresh, _)| fresh.clone())
    };
    let renames: Vec<(Expr, Expr)> = give_back
        .iter()
        .map(|(fresh, original)| (Expr::Sym(original.clone()), Expr::Sym(fresh.clone())))
        .collect();
    let body = acas_expr::substitute_text(body, &renames);
    let params = params
        .iter()
        .map(|param| match param {
            Expr::Sym(name) => Expr::Sym(fresh_of(name).expect("every parameter is renamed")),
            _ => param.clone(),
        })
        .collect();
    let values = values
        .iter()
        .map(|name| fresh_of(name).expect("a value-receiving parameter is renamed"))
        .collect();
    (body, params, values, give_back)
}

/// The expanded `body`, `params` and `values` with each fresh name given back its parameter's
/// original name: that name when it occurs nowhere in the body and, for a parameter given a
/// value, in no other argument, otherwise the first of `name_1`, `name_2`, … that neither the
/// call nor the body uses. The caller's parameters thus keep clear of the names of an inner
/// function, and a binder of theirs does not capture another argument's name.
fn restore(
    body: Expr,
    params: Vec<Expr>,
    values: BTreeSet<Name>,
    give_back: &[(Name, Name)],
    walked: &[Expr],
    children: &[Expr],
    call: &Name,
) -> (Expr, Vec<Expr>, BTreeSet<Name>) {
    let mut taken: BTreeSet<Name> = BTreeSet::new();
    collect_names(&body, &mut taken);
    for arg in walked.iter().chain(children.iter()) {
        collect_names(arg, &mut taken);
    }
    taken.insert(call.clone());
    let mut body = body;
    let mut params = params;
    let mut values = values;
    for (fresh, original) in give_back {
        // A parameter given a value is only a name inside its binder, so it also steps aside
        // for the same name in another argument, which the binder would capture.
        let position = params.iter().position(|p| *p == Expr::Sym(fresh.clone()));
        let captures = values.contains(fresh)
            && walked
                .iter()
                .enumerate()
                .any(|(j, arg)| Some(j) != position && free_variable_names(arg).contains(original));
        let target = if !captures && !mentions(&body, original) {
            original.clone()
        } else {
            let mut suffix = 1_usize;
            loop {
                let candidate = Name::new(format!("{}_{suffix}", original.as_str()));
                if !taken.contains(&candidate) {
                    break candidate;
                }
                suffix += 1;
            }
        };
        if mentions(&body, fresh) {
            body = acas_expr::substitute_text(
                &body,
                &[(Expr::Sym(fresh.clone()), Expr::Sym(target.clone()))],
            );
        }
        for param in &mut params {
            if *param == Expr::Sym(fresh.clone()) {
                *param = Expr::Sym(target.clone());
            }
        }
        values.remove(fresh);
        values.insert(target.clone());
        taken.insert(target);
    }
    (body, params, values)
}

/// Whether `arg` is a variable name, or a vector of them: it is pasted as text, also as a
/// binder's variable. The constants (`pi`, `e`, `i`, `inf`, …) are not variable names, so they
/// count as values, as does any other expression.
fn is_name_argument(arg: &Expr) -> bool {
    match arg {
        Expr::Sym(_) => has_free_variable(arg),
        Expr::Node(Head::Vector, items) => items
            .iter()
            .all(|item| matches!(item, Expr::Sym(_)) && has_free_variable(item)),
        _ => false,
    }
}

/// Whether a binder with `head` and `arity` children keeps its variable when a value is passed
/// for it: `sum`, `prod`, `vector`, `lim`, definite `int`, `solve`, `iterate` and `iterates`.
/// The open binders ([`is_open_binder`]) — `diff`, `taylor` and indefinite `int` — evaluate
/// their variable at the value instead.
fn keeps_variable(head: &Head, arity: usize) -> bool {
    match head {
        Head::Sum | Head::Product | Head::Limit => true,
        Head::Integral => arity == 4,
        Head::Diff | Head::Taylor => false,
        Head::Fn(name) => match name.as_str() {
            "sum" | "prod" | "lim" | "vector" | "solve" | "iterate" | "iterates" => true,
            "int" => arity == 4,
            ROOT_OF => true,
            _ => false,
        },
        Head::Call(name) => name.as_str() == ROOT_OF,
        _ => false,
    }
}

/// Whether a binder with `head` and `arity` children is open — `diff`, `taylor` and indefinite
/// `int` — evaluating its variable at a passed value instead of keeping it: the binder becomes
/// `iterate(node, p, arg, 1)`, the node evaluated at the variable `p` = `arg`.
fn is_open_binder(head: &Head, arity: usize) -> bool {
    match head {
        Head::Diff | Head::Taylor => true,
        Head::Integral => arity == 2,
        Head::Fn(name) => match name.as_str() {
            "diff" | "taylor" => true,
            "int" => arity == 2,
            _ => false,
        },
        _ => false,
    }
}

/// Whether `expr` holds `name` anywhere, bound or free.
fn mentions(expr: &Expr, name: &Name) -> bool {
    expr.any(|e| matches!(e, Expr::Sym(n) if n == name))
}

/// Whether `body` has a binder on `name` that `kind` classifies — [`keeps_variable`] for a kept
/// parameter, [`is_open_binder`] for an opened one: one that binds `name`, matches `kind` and
/// mentions `name` in its own body, at any depth. A binder whose body never mentions its
/// variable is only a slot naming it, filled in as text. [`subst_call`] filters `name` out of
/// the pairs inside an enclosing binder on it, so only the outermost open binder is wrapped.
fn has_binder(body: &Expr, name: &Name, kind: fn(&Head, usize) -> bool) -> bool {
    let Expr::Node(head, children) = body else {
        return false;
    };
    (kind(head, children.len())
        && body.bound_variables().contains(&name)
        && children.first().is_some_and(|inner| mentions(inner, name)))
        || children.iter().any(|child| has_binder(child, name, kind))
}

/// Expands, in `body`, every call that receives one of `names` at a position its function
/// binds, pasting the call's arguments as text, so a parameter bound through a call becomes
/// bound directly and the value substituted for it can keep the binder's variable. An index of
/// an inner body that would capture a free name of the pasted arguments is renamed first, as
/// at a call site ([`free_the_arguments`]). Defined variables are not expanded: they keep
/// expanding after the substitution, as ever. The recursion guard and the work cap are the
/// ones of [`Env::expand`].
fn expand_received(
    body: &Expr,
    names: &BTreeSet<Name>,
    lookup: &Lookup<'_>,
    stack: &mut Vec<Name>,
    steps: &mut usize,
) -> Result<Expr, EngineError> {
    charge(steps)?;
    let Expr::Node(head, children) = body else {
        return Ok(body.clone());
    };
    if let Head::Call(name) = head
        && let Some((params, value)) = lookup.function(name, children.len())
        && lookup
            .passed_variables(body)
            .iter()
            .any(|passed| names.contains(passed))
    {
        enter(stack, name)?;
        let value = free_the_arguments(value, params, children, &BTreeSet::new());
        let pairs: Vec<(Expr, Expr)> = params
            .iter()
            .cloned()
            .zip(children.iter().cloned())
            .collect();
        let received = acas_expr::substitute_text(value.as_ref(), &pairs);
        let expanded = expand_received(&received, names, lookup, stack, steps)?;
        stack.pop();
        return Ok(expanded);
    }
    let mut walked = Vec::with_capacity(children.len());
    for child in children {
        walked.push(expand_received(child, names, lookup, stack, steps)?);
    }
    Ok(Expr::Node(head.clone(), walked))
}

/// `expr` with each parameter replaced by its argument, all pairs at once. A kept parameter (a
/// value at a bound position) is protected at the binders that keep its variable: their variable
/// and body are not replaced, and the value goes to the children outside the binding and to the
/// free occurrences. An opened parameter is protected the same way at the outermost open binder
/// on it, which additionally becomes `iterate(node, p, arg, 1)` — the node evaluated at `p` =
/// `arg`; filtering `p` out of the pairs inside the body keeps nested binders on `p` from being
/// wrapped too. Every other parameter is pasted as text, the variable of a binder included, as
/// [`acas_expr::substitute_text`] does.
fn subst_call(
    expr: &Expr,
    pairs: &[(Expr, Expr)],
    kept: &BTreeSet<Name>,
    opened: &BTreeSet<Name>,
) -> Expr {
    if let Some((_, value)) = pairs.iter().find(|(pattern, _)| *pattern == *expr) {
        return value.clone();
    }
    let Expr::Node(head, children) = expr else {
        return expr.clone();
    };
    // The variables this node binds, shared by the checks below.
    let bound = expr.bound_variables();
    // The parameters this binder protects: bound here, kept for a value, on a binder that keeps
    // its variable, and mentioned in the binder's own body.
    let protected: BTreeSet<&Name> = bound
        .iter()
        .filter(|name| {
            kept.contains(**name)
                && keeps_variable(head, children.len())
                && children.first().is_some_and(|body| mentions(body, name))
        })
        .copied()
        .collect();
    // The parameter this open binder evaluates at the value: bound here, opened for a value,
    // on an open binder, mentioned in the binder's own body, and still among the pairs — inside
    // an enclosing binder on the same name it is already filtered out and nothing wraps.
    let wrapping: Option<(&Name, &Expr)> = bound
        .iter()
        .find(|name| {
            opened.contains(**name)
                && is_open_binder(head, children.len())
                && children.first().is_some_and(|body| mentions(body, name))
        })
        .and_then(|name| {
            pairs
                .iter()
                .find(|(pattern, _)| matches!(pattern, Expr::Sym(n) if n == *name))
                .map(|(_, value)| (*name, value))
        });
    // The parameters that stay inside this binder's body and variable: the protected ones, and
    // the wrapped one, which the `iterate` node binds.
    let mut held: BTreeSet<&Name> = protected;
    if let Some((name, _)) = wrapping {
        held.insert(name);
    }
    let children: Vec<Expr> = children
        .iter()
        .enumerate()
        .map(|(i, child)| {
            // A declaration's domain, interval word and range ends are words, never replaced.
            if *head == Head::Declare && i > 0 {
                return child.clone();
            }
            match expr.binder_role(i) {
                Some(BinderRole::Direction) => child.clone(),
                Some(BinderRole::Body | BinderRole::BoundVariable) if !held.is_empty() => {
                    let filtered: Vec<(Expr, Expr)> = pairs
                        .iter()
                        .filter(|(pattern, _)| {
                            !matches!(pattern, Expr::Sym(name) if held.contains(name))
                        })
                        .cloned()
                        .collect();
                    subst_call(child, &filtered, kept, opened)
                }
                _ => subst_call(child, pairs, kept, opened),
            }
        })
        .collect();
    let node = match head {
        // Substituting into a list, or a list into it, can make or unmake a matrix.
        Head::Vector | Head::Matrix => build::list(children),
        _ => Expr::Node(head.clone(), children),
    };
    match wrapping {
        // The open binder evaluated at the value: `iterate(node, p, arg, 1)`, a binder function
        // whose walk shadows `p`, so the result expands no further here.
        Some((name, value)) => build::func(
            "iterate",
            vec![node, Expr::Sym(name.clone()), value.clone(), build::int(1)],
        ),
        None => node,
    }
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

/// Charges one visited node to `steps`, refusing more than [`Env::MAX_EXPAND_STEPS`].
fn charge(steps: &mut usize) -> Result<(), EngineError> {
    *steps += 1;
    if *steps > Env::MAX_EXPAND_STEPS {
        return Err(EngineError::TooLarge(format!(
            "expansion visited more than {} nodes",
            Env::MAX_EXPAND_STEPS
        )));
    }
    Ok(())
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
