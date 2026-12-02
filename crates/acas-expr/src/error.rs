//! Parse errors (input-syntax.md E1–E2).

use crate::lexer::{LexError, LexErrorKind};
use std::ops::Range;

/// A parse error: what went wrong and where (a byte range of the input).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{kind} at bytes {}..{}", span.start, span.end)]
pub struct ParseError {
    /// What went wrong.
    pub kind: ParseErrorKind,
    /// Byte range of the offending input; an empty range at the end for unexpected end.
    pub span: Range<usize>,
}

/// The kinds of parse error.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseErrorKind {
    /// The lexer rejected the input.
    #[error("{0}")]
    Lex(LexErrorKind),
    /// The input ended where an operand or `)` was expected (also: empty input).
    #[error("unexpected end of input")]
    UnexpectedEnd,
    /// A token that cannot appear here.
    #[error("unexpected token")]
    UnexpectedToken,
    /// Two relations in a row: `a < b < c`.
    #[error("relations cannot be chained")]
    ChainedRelation,
}

impl From<LexError> for ParseError {
    fn from(e: LexError) -> Self {
        Self {
            kind: ParseErrorKind::Lex(e.kind),
            span: e.span,
        }
    }
}
