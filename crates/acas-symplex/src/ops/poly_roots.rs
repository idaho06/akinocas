//! The roots of a polynomial in one variable whose coefficients are symbolic (implementation-plan
//! P9.10; ADR 0032). symplex's `solve` takes symbolic coefficients only up to degree 2 and
//! refuses a cubic or quartic such as `x^3 + p*x + q`, `a*x^3 + b*x^2 + c*x + d` or `x^3 + x + pi`
//! with `ComputationFailed`. Here the polynomial is factored in the variable and each factor is
//! solved on its own: degree 1 and 2 by symplex's `solve`, degree 3 and 4 as the eigenvalues of
//! the factor's companion matrix — the public route to symplex's parametric Cardano and Ferrari.
//! A factor whose non-zero coefficients sit at exponents with a gcd k > 1 is a polynomial in
//! `var^k` and is solved by the substitution `y = var^k`, recursively (implementation-plan
//! P9.11b; ADR 0033 Decision 3): each root `r` of the reduced polynomial gives the k roots
//! `r^(1/k)·e^(2πi·j/k)`, so `x^6 + p*x^2 + q` gets all 6 roots while `x^10 + p*x^2 + q` stays
//! unsolved (a quintic in `y`). One factor that stays unsolved gives no roots at all, not a
//! partial list. symplex's own answer is distrusted when it comes back incomplete — fewer
//! distinct roots than the distinct irreducible factors add up to in degree — and redone here
//! (implementation-plan P9.11c; ADR 0033 Decision 2; see [`complete_roots`]).

use symplex::expr::Ex;
use symplex::matrix::Matrix;
use symplex::tree::ExprTree;

/// The distinct roots of `poly = 0` in `var`, or `None` when they cannot all be given: `poly`
/// not a non-constant polynomial in `var`, a factor whose roots no formula gives (degree above
/// 4 once it is reduced by the xᵏ substitution), or any factor whose roots are not found. The
/// factors are solved in `factor_list`'s order, and a root whose tree equals one already
/// collected is skipped, so a factor's repeated root appears once.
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

/// The roots to use when symplex's own `solve` succeeded with `symplex_roots` for `equation = 0`
/// in `var`: our [`symbolic_poly_roots`] answer when symplex's is incomplete, else `None` to
/// keep symplex's (implementation-plan P9.11c; ADR 0033 Decision 2). The answer is distrusted
/// only for a polynomial with symbolic coefficients — `equation` a non-constant polynomial in
/// `var` whose free symbols include one other than `var` itself, so a numeric polynomial such
/// as `x^5 - x - 1` keeps symplex's `RootOf` roots — and only when the sum of the degrees of
/// the distinct irreducible factors of `factor_list(var)` exceeds the number of distinct
/// `symplex_roots`: symplex then reported success with fewer roots than the polynomial has,
/// as for `x^6 + p*x^3 + q` (2 of 6). Factors and roots are told apart by `to_tree()`, and a
/// factor whose degree in `var` is not found adds nothing to the sum. When the rule fires but
/// [`symbolic_poly_roots`] finds no roots, `None` is returned as well, so the caller keeps
/// symplex's answer — never a worse one.
pub(crate) fn complete_roots(equation: &Ex, var: &Ex, symplex_roots: &[Ex]) -> Option<Vec<Ex>> {
    if matches!(equation.degree(var), None | Some(0)) {
        return None;
    }
    let var_tree = var.to_tree();
    let symbolic_coefficients = equation
        .free_symbols()
        .iter()
        .any(|symbol| symbol.to_tree() != var_tree);
    if !symbolic_coefficients {
        return None;
    }
    let (_content, factors) = equation.factor_list(var);
    let mut factor_degree_sum = 0;
    let mut seen_factors: Vec<ExprTree> = Vec::new();
    for (factor, _multiplicity) in &factors {
        let tree = factor.to_tree();
        if seen_factors.contains(&tree) {
            continue;
        }
        seen_factors.push(tree);
        if let Some(degree) = factor.degree(var) {
            factor_degree_sum += degree;
        }
    }
    let mut seen_roots: Vec<ExprTree> = Vec::new();
    for root in symplex_roots {
        let tree = root.to_tree();
        if !seen_roots.contains(&tree) {
            seen_roots.push(tree);
        }
    }
    if factor_degree_sum > seen_roots.len() {
        return symbolic_poly_roots(equation, var);
    }
    None
}

/// The roots of one factor of a polynomial (see [`symbolic_poly_roots`]). When the exponents
/// whose coefficients are non-zero have a gcd k > 1, the factor is a polynomial in `var^k` and
/// is solved by the substitution `y = var^k` (see [`substituted_roots`]); otherwise degree 1
/// and 2 go to symplex's `solve`, degree 3 and 4 to the companion matrix's eigenvalues (see
/// [`companion_roots`]). Any other degree — or a failed solve — gives `None`, so the whole
/// polynomial gets no partial answer.
fn factor_roots(factor: &Ex, var: &Ex) -> Option<Vec<Ex>> {
    let c = factor.coeffs(var)?;
    let k = exponent_gcd(&c);
    if k > 1 {
        return substituted_roots(var, &c, k);
    }
    match factor.degree(var)? {
        0 => Some(Vec::new()),
        1 | 2 => factor.solve(var).ok(),
        n @ (3 | 4) => companion_roots(factor, var, n),
        _ => None,
    }
}

/// The gcd of the exponents `e` in `c` whose coefficient `c[e]` is not zero, at least 1: the
/// largest `k` with the polynomial in `var^k`. `gcd(0, e) = e`, so the constant exponent 0
/// never changes the gcd, and a factor with only a constant term (or no coefficients at all)
/// gets 1.
fn exponent_gcd(c: &[Ex]) -> usize {
    c.iter()
        .enumerate()
        .filter(|(_, coeff)| !coeff.is_zero_structural())
        .fold(0, |g, (e, _)| gcd(g, e))
        .max(1)
}

/// The gcd of `a` and `b`; `gcd(0, b) = b`.
fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The roots of a factor that is a polynomial in `var^k`, k > 1, by the substitution
/// `y = var^k` (implementation-plan P9.11b; ADR 0033 Decision 3): the reduced polynomial in a
/// fresh internal symbol `y` — a name with `$`, which no user can type, so it cannot collide
/// with a parameter — is built from the coefficients `c[0], c[k], c[2k], …` and solved
/// recursively through [`symbolic_poly_roots`], so it is re-factored and the formulas up to
/// degree 4 and the substitution itself apply again. Each root `r` of the reduced polynomial
/// then gives the k roots of `var^k = r`: `r^(1/k) · e^(2πi·j/k)` for `j = 0..k` (j = 0 gives
/// the factor 1 via `e^0`). `None` when the reduced polynomial's roots are not found — degree
/// above 4 in `y`, as `x^10 + p*x^2 + q` (Abel–Ruffini) — or come back empty.
fn substituted_roots(var: &Ex, c: &[Ex], k: usize) -> Option<Vec<Ex>> {
    let ctx = var.context();
    let y = ctx.symbol("$x^k_y");
    let mut reduced = ctx.int(0);
    for (e, coeff) in c.iter().enumerate() {
        if e % k == 0 && !coeff.is_zero_structural() {
            reduced += coeff * y.pow(&ctx.int((e / k) as i64));
        }
    }
    let reduced_roots = symbolic_poly_roots(&reduced, &y)?;
    if reduced_roots.is_empty() {
        return None;
    }
    let mut roots = Vec::with_capacity(reduced_roots.len() * k);
    for r in &reduced_roots {
        let base = r.pow(&ctx.rational(1, k as i64));
        for j in 0..k {
            let turn = ctx.pi() * ctx.int(2) * ctx.i_unit() * ctx.int(j as i64) / ctx.int(k as i64);
            roots.push(&base * &turn.exp());
        }
    }
    Some(roots)
}

/// The roots of a factor of degree `n` (3 or 4) as the eigenvalues of its companion matrix
/// (implementation-plan P9.10; ADR 0032 Decision 1): symplex's parametric Cardano and Ferrari
/// are private, but `Matrix::eigenvals_with_multiplicity` reaches them for a matrix with symbolic
/// entries. With `c` the factor's ascending coefficients and `lead` its leading coefficient, the
/// monic coefficients are `m_i = -(c_i / lead)`; the n×n companion matrix has 1 on the
/// subdiagonal and `m_0 … m_{n-1}` down the last column — `[[0, 0, m0], [1, 0, m1], [0, 1, m2]]`
/// for n = 3. `None` when the matrix or its eigenvalues fail, or come back empty.
fn companion_roots(factor: &Ex, var: &Ex, n: usize) -> Option<Vec<Ex>> {
    let c = factor.coeffs(var)?;
    let ctx = factor.context();
    let zero = ctx.int(0);
    let one = ctx.int(1);
    let lead = c.get(n)?;
    // Row i has 1 on the subdiagonal (column i - 1) and the monic coefficient
    // m_i = -(c_i / lead) in the last column; a coefficient past the vector reads as 0.
    let mut rows: Vec<Vec<Ex>> = Vec::with_capacity(n);
    for i in 0..n {
        let mut row = vec![zero.clone(); n];
        if i > 0 {
            row[i - 1] = one.clone();
        }
        row[n - 1] = -(c.get(i).unwrap_or(&zero) / lead);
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
