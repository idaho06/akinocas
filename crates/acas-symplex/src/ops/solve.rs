//! Solve: one entry per solution.

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::build::{add, eq, int, mul, neg, sym, vector};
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

/// Solves `expr`: a vector is a system of equations, an equality of two vectors is zipped into
/// one system element by element (see [`vector_equation`]), anything else a single equation.
/// See [`solve_equation`] and [`solve_system`].
pub(crate) fn run(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    match expr {
        Expr::Node(Head::Vector, _) => solve_system(expr, vars, settings),
        Expr::Node(head, children) if *head == Head::Eq => match children.as_slice() {
            [lhs, rhs] if is_vector(lhs) || is_vector(rhs) => {
                solve_system(&vector_equation(lhs, rhs)?, vars, settings)
            }
            _ => solve_equation(expr, vars, settings),
        },
        _ => solve_equation(expr, vars, settings),
    }
}

/// True when `expr` is a vector.
fn is_vector(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Vector, _))
}

/// The system of a vector equality `lhs = rhs`: the sides zipped element by element into
/// `[l1 = r1, l2 = r2, …]`, solved as one system. Both sides must be vectors of equal length —
/// a vector against a scalar has no element-wise pairing.
fn vector_equation(lhs: &Expr, rhs: &Expr) -> Result<Expr, EngineError> {
    let (Expr::Node(Head::Vector, l), Expr::Node(Head::Vector, r)) = (lhs, rhs) else {
        return Err(EngineError::Unsupported(
            "cannot solve a vector equation against a scalar".into(),
        ));
    };
    if l.len() != r.len() {
        return Err(EngineError::Unsupported(format!(
            "vector equation sides have different lengths ({} vs {})",
            l.len(),
            r.len()
        )));
    }
    let items = l
        .iter()
        .zip(r)
        .map(|(li, ri)| eq(li.clone(), ri.clone()))
        .collect();
    Ok(vector(items))
}

/// Solves one equation for the unknown — the one targeted variable (see [`unknown_of`]). An
/// `Eq` relation `l = r` is solved as `l - r = 0`, a non-relation expression as `e = 0`. The
/// unknown is declared complex in either domain, so its complex roots are found in the real
/// domain too. Inequalities and `≠` are refused. Every root gives one `unknown = root`
/// result, in symplex's order; no solution gives an empty result with a note. When symplex
/// refuses the equation (`ComputationFailed` — a cubic or quartic with symbolic
/// coefficients), the polynomial is factored and each factor solved (see
/// [`poly_roots::symbolic_poly_roots`]); when that gives not all the roots, the original
/// error stands. When symplex succeeds with an incomplete answer — fewer distinct roots
/// than the polynomial's distinct irreducible factors add up to in degree — it is distrusted
/// and redone the same way (see [`poly_roots::complete_roots`]); when that finds no roots,
/// symplex's own answer stands. When symplex refuses the equation and
/// [`poly_roots::symbolic_poly_roots`] finds no roots either — no formula gives them (degree
/// above 4 once reduced, Abel–Ruffini) or the equation is not a polynomial — the equation
/// itself is echoed as one result entry instead of an error (see [`echo_entry`]).
fn solve_equation(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    let unknown = unknown_of(expr, vars)?;
    // The sides are decided before the context is created (error precedence): an inequality
    // is refused even when declaring the unknown would fail.
    let equation_ast = equation(expr)?;
    let ctx = new_context();
    declare_except(&ctx, expr, settings, &[unknown])?;
    let equation_ex = equation_ast.to_ex(&ctx, settings)?;
    let var = ctx.symbol(unknown);
    // Set when symplex refuses the equation and our own polynomial roots find none either:
    // the echo is returned instead of the error (see [`echo_entry`]).
    let mut echo_on_failure = false;
    let roots = match or_no_solution(|| match equation_ex.solve(&var) {
        Err(e @ SymplexError::ComputationFailed { .. }) => {
            match poly_roots::symbolic_poly_roots(&equation_ex, &var) {
                Some(roots) => Ok(roots),
                None => {
                    echo_on_failure = true;
                    Err(e)
                }
            }
        }
        Ok(roots) => Ok(poly_roots::complete_roots(&equation_ex, &var, &roots).unwrap_or(roots)),
        Err(e) => Err(e),
    }) {
        Ok(roots) => roots,
        Err(EngineError::Math(_)) if echo_on_failure => {
            let entry = echo_entry(&equation_ast, &equation_ex, &var)?;
            return Ok(EngineOutput {
                results: vec![entry],
                note: None,
            });
        }
        Err(e) => return Err(e),
    };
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

/// Solves a system — a vector of equations.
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

/// Pairs each unknown with its value in one solution, in order. symplex returns one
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

/// The echo of an unsolvable equation: the equation rearranged as one result entry, not an
/// error. A polynomial in the unknown echoes as (terms with the unknown) = −(the other
/// terms), in the unknown's descending powers (see [`polynomial_echo`]); anything else as
/// `left − right = 0` — `x = cos(x)` as `cos(x) - x = 0`, with a bare unknown on the left
/// moved to the right as in Derive — and a bare expression as `e = 0`.
fn echo_entry(equation_ast: &Equation, equation_ex: &Ex, var: &Ex) -> Result<Expr, EngineError> {
    if let Some(echo) = polynomial_echo(equation_ex, var)? {
        return Ok(echo);
    }
    match equation_ast {
        Equation::Sides(l, r) => {
            let (l, r) = (*l, *r);
            let diff = if *r == int(0) {
                // A zero right side drops out: `e = 0` echoes as `e = 0`.
                l.clone()
            } else if matches!(l, Expr::Sym(_)) {
                // A bare unknown on the left moves to the right: `x = COS(x)` echoes
                // `COS(x) - x = 0`.
                add(vec![r.clone(), neg(l.clone())])
            } else {
                add(vec![l.clone(), neg(r.clone())])
            };
            Ok(eq(present(diff), int(0)))
        }
        Equation::Whole(e) => Ok(eq(present((*e).clone()), int(0))),
    }
}

/// The polynomial echo of `equation_ex = 0` in `var` (see [`echo_entry`]): `Some` of the entry
/// "(terms with `var`) = −(the constant term)", the terms in `var`'s descending powers, when
/// `equation_ex` is a polynomial in `var` of degree at least 1; `None` when it is not. The
/// coefficients come from [`Ex::coeffs`], so `x^5 + p*x + q = 0` echoes as `x^5 + p*x = -q` and
/// `(x - a)*(x^5 + p*x + q) = 0` as `x^6 - a*x^5 + p*x^2 + (q - a*p)*x = a*q`.
fn polynomial_echo(equation_ex: &Ex, var: &Ex) -> Result<Option<Expr>, EngineError> {
    let Some(n) = equation_ex.degree(var) else {
        return Ok(None);
    };
    if n == 0 {
        return Ok(None);
    }
    let Some(coeffs) = equation_ex.coeffs(var) else {
        return Ok(None);
    };
    let ctx = var.context();
    let mut terms: Vec<Expr> = Vec::new();
    // Descending powers of the unknown; a zero coefficient (or one past the vector) drops out.
    for e in (1..=n).rev() {
        let Some(coeff) = coeffs.get(e) else {
            continue;
        };
        if coeff.is_zero_structural() {
            continue;
        }
        let power = present(from_ex(&var.pow(&ctx.int(e as i64)))?);
        let coeff = present(from_ex(coeff)?);
        let term = match coeff {
            // A coefficient of −1 negates the bare power, any other negated coefficient
            // negates the product.
            Expr::Node(Head::Neg, inner) => match inner.as_slice() {
                [only] if *only == int(1) => neg(power),
                [only] => neg(present(mul(vec![only.clone(), power]))),
                _ => mul(vec![Expr::Node(Head::Neg, inner), power]),
            },
            // A coefficient of one is the bare power.
            ref one if *one == int(1) => power,
            other => mul(vec![other, power]),
        };
        terms.push(term);
    }
    if terms.is_empty() {
        return Ok(None);
    }
    let zero = ctx.int(0);
    let constant = coeffs.first().unwrap_or(&zero);
    let right = present(from_ex(&(-constant.clone()))?);
    Ok(Some(eq(add(terms), right)))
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
    use acas_expr::{parse_canonical, print_canonical};

    #[test]
    fn vector_equation_zips_equal_length_sides_in_order() {
        let lhs = vector(vec![sym("x"), sym("y")]);
        let rhs = vector(vec![int(1), int(2)]);
        let system = vector_equation(&lhs, &rhs).unwrap();
        assert_eq!(
            system,
            vector(vec![eq(sym("x"), int(1)), eq(sym("y"), int(2))])
        );
    }

    #[test]
    fn vector_equation_refuses_different_lengths() {
        let lhs = vector(vec![sym("x"), sym("y")]);
        let rhs = vector(vec![int(1)]);
        let err = vector_equation(&lhs, &rhs).unwrap_err();
        assert_eq!(
            err,
            EngineError::Unsupported(
                "vector equation sides have different lengths (2 vs 1)".into()
            )
        );
    }

    #[test]
    fn vector_equation_refuses_a_scalar_side() {
        let lhs = vector(vec![sym("x"), sym("y")]);
        for rhs in [&int(0), &sym("z")] {
            let err = vector_equation(&lhs, rhs).unwrap_err();
            assert_eq!(
                err,
                EngineError::Unsupported("cannot solve a vector equation against a scalar".into())
            );
        }
        let err = vector_equation(&int(0), &lhs).unwrap_err();
        assert_eq!(
            err,
            EngineError::Unsupported("cannot solve a vector equation against a scalar".into())
        );
    }

    #[test]
    fn run_solves_a_vector_equality_element_wise() {
        let expr = parse_canonical("[x^2 - 1, y - 2] = [0, 0]").unwrap();
        let vars = [Name::new("x"), Name::new("y")];
        let output = run(&expr, &vars, &EvalSettings::default()).unwrap();
        let texts: Vec<String> = output.results.iter().map(print_canonical).collect();
        assert_eq!(texts, ["[x = 1, y = 2]", "[x = -1, y = 2]"]);
    }

    #[test]
    fn run_refuses_a_vector_inequality() {
        let expr = parse_canonical("[x, y] /= [0, 0]").unwrap();
        let vars = [Name::new("x")];
        let err = run(&expr, &vars, &EvalSettings::default()).unwrap_err();
        assert_eq!(
            err,
            EngineError::Unsupported("solving inequalities is not available yet".into())
        );
    }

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
