//! The roots of a polynomial in one variable whose coefficients are symbolic (implementation-plan
//! P9.10; ADR 0032). symplex's `solve` takes symbolic coefficients only up to degree 2 and
//! refuses a cubic or quartic such as `x^3 + p*x + q`, `a*x^3 + b*x^2 + c*x + d` or `x^3 + x + pi`
//! with `ComputationFailed`. Here the polynomial is factored in the variable and each factor is
//! solved on its own: degree 1 and 2 by symplex's `solve`, degree 3 and 4 as the eigenvalues of
//! the factor's companion matrix — the public route to symplex's parametric Cardano and Ferrari.
//! One factor that stays unsolved gives no roots at all, not a partial list.

use symplex::expr::Ex;
use symplex::matrix::Matrix;
use symplex::tree::ExprTree;

/// The distinct roots of `poly = 0` in `var`, or `None` when they cannot all be given: `poly`
/// not a non-constant polynomial in `var`, a factor of degree above 4 (no general formula), or
/// any factor whose roots are not found. The factors are solved in `factor_list`'s order, and a
/// root whose tree equals one already collected is skipped, so a factor's repeated root appears
/// once.
pub(crate) fn symbolic_poly_roots(poly: &Ex, var: &Ex) -> Option<Vec<Ex>> {
    if matches!(poly.degree(var), None | Some(0)) {
        return None;
    }
    let (_content, factors) = poly.factor_list(var);
    let mut factors: Vec<Ex> = factors.into_iter().map(|(factor, _)| factor).collect();
    if factors.is_empty() {
        factors.push(poly.clone());
    }
    let mut roots: Vec<Ex> = Vec::new();
    let mut seen: Vec<ExprTree> = Vec::new();
    for factor in &factors {
        for root in factor_roots(factor, var)? {
            let tree = root.to_tree();
            if !seen.contains(&tree) {
                seen.push(tree);
                roots.push(root);
            }
        }
    }
    Some(roots)
}

/// The roots of one factor of a polynomial (see [`symbolic_poly_roots`]): degree 1 and 2 by
/// symplex's `solve`, degree 3 and 4 by the companion matrix's eigenvalues (see
/// [`companion_roots`]). Any other degree — or a failed solve — gives `None`, so the whole
/// polynomial gets no partial answer.
fn factor_roots(factor: &Ex, var: &Ex) -> Option<Vec<Ex>> {
    match factor.degree(var)? {
        0 => Some(Vec::new()),
        1 | 2 => factor.solve(var).ok(),
        3 | 4 => companion_roots(factor, var),
        _ => None,
    }
}

/// The roots of a degree-3 or degree-4 factor as the eigenvalues of its companion matrix
/// (implementation-plan P9.10; ADR 0032 Decision 1): symplex's parametric Cardano and Ferrari
/// are private, but `Matrix::eigenvals_with_multiplicity` reaches them for a matrix with symbolic
/// entries. With `c` the factor's ascending coefficients and `lead` its leading coefficient, the
/// monic coefficients are `m_i = -(c_i / lead)`; the n×n companion matrix has 1 on the
/// subdiagonal and `m_0 … m_{n-1}` down the last column — `[[0, 0, m0], [1, 0, m1], [0, 1, m2]]`
/// for n = 3. `None` when the matrix or its eigenvalues fail, or come back empty.
fn companion_roots(factor: &Ex, var: &Ex) -> Option<Vec<Ex>> {
    let n = factor.degree(var)?;
    let c = factor.coeffs(var)?;
    let ctx = factor.context();
    let zero = ctx.int(0);
    let one = ctx.int(1);
    let lead = c.get(n)?;
    // The monic coefficients m_i = -(c_i / lead); a coefficient past the vector reads as 0.
    let m: Vec<Ex> = (0..n)
        .map(|i| {
            let ci = c.get(i).cloned().unwrap_or_else(|| zero.clone());
            -(&ci / lead)
        })
        .collect();
    let mut rows: Vec<Vec<Ex>> = Vec::with_capacity(n);
    for (i, mi) in m.iter().enumerate() {
        let mut row = vec![zero.clone(); n];
        if i > 0 {
            row[i - 1] = one.clone();
        }
        row[n - 1] = mi.clone();
        rows.push(row);
    }
    let values: Vec<Ex> = Matrix::new(rows)
        .ok()?
        .eigenvals_with_multiplicity()
        .ok()?
        .into_iter()
        .map(|(value, _multiplicity)| value)
        .collect();
    if values.is_empty() {
        return None;
    }
    Some(values)
}
