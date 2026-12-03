//! The presentation pass (implementation-plan P2.5; S1 §6): rewrites a converted symplex result
//! into the form a person would write. It changes the shape, never the value.

use acas_expr::Expr;

/// Rewrites a converted engine result for display, bottom-up:
///
/// 1. `exp(x)` → `e^x`;
/// 2. `x^(1/2)` → `sqrt(x)`;
/// 3. a negative leading coefficient becomes a negation: `(−c)·a·b` → `−(c·a·b)`, `(−1)·a` → `−a`;
/// 4. negative powers become a quotient: `a·b^(−k)` → `a / b^k`, `b^(−1)` → `1 / b`.
///
/// Sums with a negated term (`a + (−b)`) are already our subtraction form.
pub fn present(expr: Expr) -> Expr {
    let _ = expr;
    todo!()
}
