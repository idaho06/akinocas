//! Presentation MathML for the screen (rendering.md §3, rules ML1–ML13): laid out by formulary
//! in `acas-render`, with the selected subexpression highlighted by `mathbackground`.

use crate::ast::{Expr, Path};

/// Colours of printed math (ML13). Kept free of any GUI type so this crate stays egui-free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MathTheme {
    /// Background of the selected subexpression, RGBA; printed as `#rrggbbaa`.
    pub highlight: [u8; 4],
}

impl Default for MathTheme {
    /// `#3a5f9f55`, the highlight of rendering.md §3.
    fn default() -> Self {
        Self {
            highlight: [0x3a, 0x5f, 0x9f, 0x55],
        }
    }
}

/// Prints `expr` as a whole `<math display="block">` document (ML1–ML12). The node at
/// `selection`, if it is in the tree, gets ` mathbackground="#rrggbbaa"` on its element (ML2);
/// nothing else depends on the selection.
pub fn print_mathml(expr: &Expr, selection: Option<&Path>, theme: &MathTheme) -> String {
    let _ = (expr, selection, theme);
    todo!("P1.11: MathML printer")
}
