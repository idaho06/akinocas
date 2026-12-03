//! LaTeX export (rendering.md §3a, rules T1–T11): math-mode LaTeX for "copy as LaTeX" and `.tex`
//! export.

use crate::Expr;

/// Prints `expr` as math-mode LaTeX (rendering.md §3a). Needs no package beyond `amsmath`.
pub fn print_latex(_expr: &Expr) -> String {
    todo!()
}
