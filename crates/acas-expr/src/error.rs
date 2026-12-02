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
    /// A built-in function without parentheses whose argument is ambiguous: `sin 2x`,
    /// `sin x^2`, `sin -x` (F2, F2a). Span: from the function name to the token that makes it
    /// ambiguous.
    #[error("ambiguous function argument: use parentheses")]
    AmbiguousArgument,
    /// A built-in function name with no argument after it: `sin`, `sin + 1`. Span: the name.
    #[error("function needs an argument")]
    MissingArgument,
    /// A function called with a number of arguments it does not accept. Span: the whole call.
    #[error("{name} cannot take {found} argument(s)")]
    ArgumentCount {
        /// The function name.
        name: String,
        /// How many arguments were given.
        found: usize,
    },
}

impl From<LexError> for ParseError {
    fn from(e: LexError) -> Self {
        Self {
            kind: ParseErrorKind::Lex(e.kind),
            span: e.span,
        }
    }
}
