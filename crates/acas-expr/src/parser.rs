//! Parser: input text → expression tree in normal form (input-syntax.md §4–§7).
//!
//! P1.3 covers explicit operators only: numbers, names, parentheses and precedence levels 2–7 of
//! input-syntax.md §6. Implicit multiplication, function application, vectors, definitions and
//! entry references come in later steps.

use crate::ast::Expr;
use crate::error::ParseError;

/// How runs of letters are read (input-syntax.md N1, N2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    /// Every letter is a variable unless it starts a known name: `2xy` = 2·x·y.
    #[default]
    Character,
    /// A run of letters is one name: `2xy` = 2·{xy}.
    Word,
}

/// Precedence of implicit multiplication (input-syntax.md §6, levels 4 and 4b).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImplicitMul {
    /// Implicit multiplication binds like `*`: `1/2x` = (1/2)·x.
    #[default]
    Normal,
    /// Implicit multiplication binds tighter than `*` and `/`: `1/2x` = 1/(2x).
    Tight,
}

/// Settings that affect parsing. More fields (known names, entry lookup) come in later steps;
/// build it with `..Default::default()`.
#[derive(Clone, Debug, Default)]
pub struct ParseContext {
    /// Character or word mode.
    pub input_mode: InputMode,
    /// Precedence of implicit multiplication.
    pub implicit_mul: ImplicitMul,
}

/// Parses `input` into an expression tree in normal form.
pub fn parse(input: &str, ctx: &ParseContext) -> Result<Expr, ParseError> {
    let _ = (input, ctx);
    todo!("parse")
}
