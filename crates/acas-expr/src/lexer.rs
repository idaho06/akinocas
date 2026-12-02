//! Lexer: input text → tokens with byte spans (input-syntax.md L1–L5).
//!
//! Names are lexed as maximal runs (`xy2` is one name token); splitting them into single-letter
//! variables in character mode is the parser's job (N2, N4).

use crate::ast::Decimal;
use num_bigint::BigInt;
use std::ops::Range;

/// One token of the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// What the token is.
    pub kind: TokenKind,
    /// Byte range of the token in the input.
    pub span: Range<usize>,
    /// Whether whitespace comes directly before the token (needed for implicit multiplication
    /// and tight mode). Always `false` for the first token.
    pub space_before: bool,
}

/// The kinds of token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// An integer literal: `123`.
    Int(BigInt),
    /// A decimal or scientific literal, kept as typed: `1.5`, `.5`, `2e3`, `1.5e-3`.
    Decimal(Decimal),
    /// A name: a letter followed by letters, digits or `_` (Greek letters are letters).
    Name(String),
    /// An entry reference `#n`.
    EntryRef(usize),
    /// `+`
    Plus,
    /// `-` or `−`
    Minus,
    /// `*`, `·` or `×`
    Star,
    /// `/`
    Slash,
    /// `^`
    Caret,
    /// `!`
    Bang,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// `,`
    Comma,
    /// `=`
    Eq,
    /// `/=` or `≠`
    Ne,
    /// `<`
    Lt,
    /// `<=` or `≤`
    Le,
    /// `>`
    Gt,
    /// `>=` or `≥`
    Ge,
    /// `:=`
    Define,
}

/// A lexing error.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{kind} at bytes {}..{}", span.start, span.end)]
pub struct LexError {
    /// What went wrong.
    pub kind: LexErrorKind,
    /// Byte range of the offending text.
    pub span: Range<usize>,
}

/// The kinds of lexing error.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LexErrorKind {
    /// A character that cannot start any token.
    #[error("unexpected character {0:?}")]
    UnexpectedChar(char),
    /// A malformed number: a `.` without digits after it, or an exponent out of range.
    #[error("malformed number")]
    BadNumber,
    /// `#` not followed by digits.
    #[error("`#` must be followed by an entry number")]
    MissingEntryNumber,
}

/// Splits `input` into tokens.
pub fn lex(input: &str) -> Result<Vec<Token>, LexError> {
    let _ = input;
    todo!("lex")
}
