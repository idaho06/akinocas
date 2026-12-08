//! Solve (implementation-plan P4.15; ADR 0024: one entry per solution; systems P4.15b, ADR 0025;
//! derive-reference §2a, §2b check 4, §7, §2b check 12).

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::build::{eq, sym, vector};
use acas_expr::{Expr, Head, Name};
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;
use symplex::polysys::solve_system_ex;

use crate::context::{declare_except, from_ex, math, new_context, single_var, target_vars, to_ex};
use crate::present;

use super::poly_roots;

/// What this operation adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Solve)]
}

/// Solves `expr`: a vector is a system of equations (P4.15b), anything else a single equation.
/// See [`solve_equation`] and [`solve_system`].
pub(crate) fn run(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    match expr {
        Expr::Node(Head::Vector, _) => solve_system(expr, vars, settings),
        _ => solve_equation(expr, vars, settings),
    }
}

/// Solves one equation for the unknown — the one targeted variable (see [`unknown_of`]). An
/// `Eq` relation `l = r` is solved as `l - r = 0`, a non-relation expression as `e = 0`. The
/// unknown is declared complex in either domain (derive-reference §2b check 4), so its
/// complex roots are found in the real domain too. Inequalities and `≠` are refused. Every
/// root gives one `unknown = root` result, in symplex's order; no solution gives an empty
/// result with a note. When symplex refuses the equation (`ComputationFailed` — a cubic or
/// quartic with symbolic coefficients, ADR 0032), the polynomial is factored and each factor
/// solved (see [`poly_roots::symbolic_poly_roots`]); when that gives not all the roots, the
/// original error stands. When symplex succeeds with an incomplete answer — fewer distinct
/// roots than the polynomial's distinct irreducible factors add up to in degree — it is
/// distrusted and redone the same way (see [`poly_roots::complete_roots`]; ADR 0033 Decision
/// 2); when that finds no roots, symplex's own answer stands.
fn solve_equation(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    let unknown = unknown_of(expr, vars)?;
    // The sides are decided before the context is created (error precedence): an inequality
    // is refused even when declaring the unknown would fail.
    let equation = equation(expr)?;
    let ctx = new_context();
    declare_except(&ctx, expr, settings, &[unknown])?;
    let equation = equation.to_ex(&ctx, settings)?;
    let var = ctx.symbol(unknown);
    let roots = or_no_solution(|| match equation.solve(&var) {
        Err(e @ SymplexError::ComputationFailed { .. }) => {
            poly_roots::symbolic_poly_roots(&equation, &var).ok_or(e)
        }
        Ok(roots) => Ok(poly_roots::complete_roots(&equation, &var, &roots).unwrap_or(roots)),
        Err(e) => Err(e),
    })?;
    if roots.is_empty() {
        return no_solutions();
    }
    let results = roots
        .iter()
        .map(|root| solution_entry(unknown, root))
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(EngineOutput {
        results,
        note: None,
    })
}

/// Solves a system — a vector of equations (P4.15b, ADR 0025; derive-reference §2b check 12).
/// Each element is one equation: an `Eq` relation `l = r` becomes `l - r`, a non-relation
/// expression `e` becomes `e = 0`, any other relation is refused. The unknowns are the names of
/// `vars` in order when it is not empty, else all free variables of the vector (alphabetical);
/// they are declared complex in either domain, like a single equation's unknown. Every solution
/// gives one result `vector([v1 = value1, v2 = value2, …])` in the unknowns' order; no solution
/// gives an empty result with a note.
fn solve_system(system: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    let Expr::Node(Head::Vector, items) = system else {
        return Err(EngineError::Internal(
            "a system of equations is a vector".into(),
        ));
    };
    // The unknowns: the given `vars` in their order when there are any, else the free
    // variables of the vector, alphabetical (see [`target_vars`]).
    let unknowns: Vec<&str> = if vars.is_empty() {
        target_vars(system, vars).into_iter().collect()
    } else {
        vars.iter().map(Name::as_str).collect()
    };
    let ctx = new_context();
    declare_except(&ctx, system, settings, &unknowns)?;
    let mut equations = Vec::with_capacity(items.len());
    for item in items {
        equations.push(equation(item)?.to_ex(&ctx, settings)?);
    }
    let var_exs: Vec<_> = unknowns.iter().map(|&name| ctx.symbol(name)).collect();
    let solutions = or_no_solution(|| solve_system_ex(&equations, &var_exs))?;
    if solutions.is_empty() {
        return no_solutions();
    }
    let results = solutions
        .iter()
        .map(|solution| {
            let entries = pair_solution(&unknowns, solution)?
                .into_iter()
                .map(|(name, value)| solution_entry(name, value))
                .collect::<Result<Vec<_>, EngineError>>()?;
            Ok(vector(entries))
        })
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(EngineOutput {
        results,
        note: None,
    })
}

/// Pairs each unknown with its value in one solution, in order (implementation-plan P9.7
/// code-review follow-up: `solve.rs` zipped without a length check). symplex returns one
/// value per unknown; a mismatch is an engine inconsistency, so it is an internal error
/// rather than a silent truncation.
fn pair_solution<'a>(
    unknowns: &[&'a str],
    solution: &'a [Ex],
) -> Result<Vec<(&'a str, &'a Ex)>, EngineError> {
    if solution.len() != unknowns.len() {
        return Err(EngineError::Internal(format!(
            "solve: {} values for {} unknowns",
            solution.len(),
            unknowns.len()
        )));
    }
    Ok(unknowns
        .iter()
        .zip(solution)
        .map(|(&name, value)| (name, value))
        .collect())
}

/// The variable to solve for: the one name of `vars`, else the expression's only free
/// variable when `vars` is empty; anything else (several names, or none free) needs a choice.
fn unknown_of<'a>(expr: &'a Expr, vars: &'a [Name]) -> Result<&'a str, EngineError> {
    let choice = match vars {
        [name] => Some(name.as_str()),
        [] => single_var(&target_vars(expr, vars)),
        _ => None,
    };
    choice.ok_or_else(|| EngineError::Unsupported("choose a variable".into()))
}

/// One equation, as decided from its sides: an `Eq` relation `l = r` is solved as `l - r`, a
/// non-relation expression as `e = 0`. An inequality or `≠` is refused.
enum Equation<'a> {
    /// `l - r`.
    Sides(&'a Expr, &'a Expr),
    /// The expression itself, as `e = 0`.
    Whole(&'a Expr),
}

/// Decides one equation's sides (see [`Equation`]). An inequality or `≠` is refused.
fn equation(item: &Expr) -> Result<Equation<'_>, EngineError> {
    match item {
        Expr::Node(head, children) if *head == Head::Eq => match children.as_slice() {
            [lhs, rhs] => Ok(Equation::Sides(lhs, rhs)),
            _ => Ok(Equation::Whole(item)),
        },
        Expr::Node(head, _) if head.is_relation() => Err(EngineError::Unsupported(
            "solving inequalities is not available yet".into(),
        )),
        _ => Ok(Equation::Whole(item)),
    }
}

impl Equation<'_> {
    /// The equation as a symplex value in `ctx`: `l - r`, or the expression itself.
    fn to_ex(&self, ctx: &Context, settings: &EvalSettings) -> Result<Ex, EngineError> {
        match self {
            Equation::Sides(lhs, rhs) => {
                Ok(to_ex(ctx, lhs, settings)? - to_ex(ctx, rhs, settings)?)
            }
            Equation::Whole(item) => to_ex(ctx, item, settings),
        }
    }
}

/// One solution entry `name = value`, presented.
fn solution_entry(name: &str, value: &Ex) -> Result<Expr, EngineError> {
    Ok(eq(sym(name), present(from_ex(value)?)))
}

/// Runs a symplex solve, mapping `NoSolution` to an empty list; any other error is a math
/// error.
fn or_no_solution<T>(
    solve: impl FnOnce() -> Result<Vec<T>, SymplexError>,
) -> Result<Vec<T>, EngineError> {
    match solve() {
        Ok(values) => Ok(values),
        Err(SymplexError::NoSolution { .. }) => Ok(Vec::new()),
        Err(e) => Err(math(e)),
    }
}

/// The empty result with the "No solutions found" note.
fn no_solutions() -> EngineResponse {
    Ok(EngineOutput {
        results: Vec::new(),
        note: Some("No solutions found".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_equal_lengths_in_order() {
        let ctx = new_context();
        let unknowns = ["x", "y"];
        let solution = [ctx.int(1), ctx.int(2)];
        let pairs = pair_solution(&unknowns, &solution).unwrap();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0].0, "x");
        assert_eq!(pairs[0].1, &ctx.int(1));
        assert_eq!(pairs[1].0, "y");
        assert_eq!(pairs[1].1, &ctx.int(2));
    }

    #[test]
    fn rejects_a_shorter_solution() {
        let ctx = new_context();
        let unknowns = ["x", "y", "z"];
        let solution = [ctx.int(1), ctx.int(2)];
        let err = pair_solution(&unknowns, &solution).unwrap_err();
        assert_eq!(
            err,
            EngineError::Internal("solve: 2 values for 3 unknowns".into())
        );
    }

    #[test]
    fn rejects_a_longer_solution() {
        let ctx = new_context();
        let unknowns = ["x", "y"];
        let solution = [ctx.int(1), ctx.int(2), ctx.int(3)];
        let err = pair_solution(&unknowns, &solution).unwrap_err();
        assert_eq!(
            err,
            EngineError::Internal("solve: 3 values for 2 unknowns".into())
        );
    }
}
