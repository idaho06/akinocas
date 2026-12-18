//! Parse errors.

use crate::lexer::{LexError, LexErrorKind};
use std::ops::Range;

/// A parse error: what went wrong and where (a byte range of the input).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub struct ParseError {
    /// What went wrong.
    pub kind: ParseErrorKind,
    /// Byte range of the offending input; an empty range at the end for unexpected end.
    pub span: Range<usize>,
    /// A suggestion for fixing a common mistake, if there is one.
    pub hint: Option<Hint>,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            // The message names the function and stands on its own, so it is printed
            // without the span.
            ParseErrorKind::NotImplemented { .. } => write!(f, "{}", self.kind),
            _ => write!(
                f,
                "{} at bytes {}..{}",
                self.kind, self.span.start, self.span.end
            ),
        }
    }
}

/// A suggestion attached to a parse error. Data, not text, so the app can translate it;
/// `Display` gives the English wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    /// "write `{0}` or `{1}`": two readings of an ambiguous function argument, e.g. `sin(2x)` and
    /// `sin(2)·x` for `sin 2x`. Both are valid input.
    WriteEither(String, String),
    /// "write `{0}`": the one intended reading, e.g. `sin(-x)` for `sin -x`.
    Write(String),
    /// "a definition must be the whole input: name := value".
    DefinitionAlone,
    /// "the entries are #first to #last".
    EntryRange {
        /// The lowest entry number.
        first: usize,
        /// The highest entry number.
        last: usize,
    },
    /// "there are no entries yet".
    NoEntries,
    /// "`{name}` is {meaning}": a reserved constant, e.g. `i` as the variable of a binder
    /// (`sum(i, i, 1, 3)`), where it is refused. `meaning` comes from
    /// [`crate::names::constant_meaning`]: "`i` is the imaginary unit".
    ReservedConstant {
        /// The reserved constant's name.
        name: String,
        /// What the constant means.
        meaning: &'static str,
    },
}

impl std::fmt::Display for Hint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WriteEither(a, b) => write!(f, "write {a} or {b}"),
            Self::Write(a) => write!(f, "write {a}"),
            Self::DefinitionAlone => {
                write!(f, "a definition must be the whole input: name := value")
            }
            Self::EntryRange { first, last } => write!(f, "the entries are #{first} to #{last}"),
            Self::NoEntries => write!(f, "there are no entries yet"),
            Self::ReservedConstant { name, meaning } => write!(f, "`{name}` is {meaning}"),
        }
    }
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
    /// `sin x^2`, `sin -x`. Span: from the function name to the token that makes it
    /// ambiguous.
    #[error("ambiguous function argument: use parentheses")]
    AmbiguousArgument,
    /// A built-in function name with no argument after it: `sin`, `sin + 1`. Span: the name.
    #[error("function needs an argument")]
    MissingArgument,
    /// `:=` inside parentheses, or a second `:=`: `(a := 3)`, `a := b := c`. Span: that
    /// `:=`.
    #[error("`:=` is only allowed once, at the top level")]
    DefineNotTopLevel,
    /// A declaration that is not `name :∈ Real`, `Integer` or `Complex`, optionally followed
    /// by an interval of exact bounds such as `(0, inf)`, `[0, inf)`, `(-inf, 0)`, `(-inf, 0]`
    /// or `(1, inf)` (Complex takes none), or one that is not the whole input. Span: the
    /// whole declaration, or the `:∈` when it is not at the top level.
    #[error(
        "a declaration is name :∈ Real, Integer or Complex, optionally with an interval such as (0, inf), [0, inf), (-inf, 0), (-inf, 0] or (1, inf)"
    )]
    BadDeclaration,
    /// The left side of `:=` is not a name or a name applied to parameter names: `a + 1 := 3`,
    /// `f(2) := 1`. Span: the left side (the `:=` itself when the left side is empty).
    #[error("the left side of `:=` must be a name or f(x, …)")]
    BadDefinitionTarget,
    /// The same parameter name twice: `f(x, x) := 1`. Span: the second occurrence.
    #[error("parameter names must be different")]
    DuplicateParameter,
    /// A built-in function or reserved constant (`pi`, `e`, `i`, `inf`) defined, used as a
    /// parameter or declared: `sin := 3`, `f(pi) := 1`, `pi :∈ Real`; or a reserved constant as
    /// the variable of a binder: `sum(i, i, 1, 3)`, `diff(x, e)`. Span: that name — the
    /// variable's argument for a binder.
    #[error("this name is reserved")]
    ReservedName,
    /// A matrix whose rows differ in length, or a bracket list mixing rows and plain items:
    /// `[[1, 2], [3]]`, `[[1, 2], 3]`. Span: the whole outer bracket.
    #[error("matrix rows must all be vectors of the same length")]
    BadMatrix,
    /// `#n` refers to an entry that does not exist. Span: the `#n`.
    #[error("there is no entry #{0}")]
    UnknownEntry(usize),
    /// A relation where it cannot be used: inside a vector, a function with several arguments,
    /// another relation, `!`, or a power or function of an inequality. Span: the relation
    /// operand at fault, as typed.
    #[error("a relation cannot be used here")]
    RelationOperand,
    /// An inequality (or `≠`) multiplied or divided by something that is not a non-zero number,
    /// so the direction is unknown: `k·(x < 4)`. Span: the factor or divisor whose sign is
    /// unknown or zero, the first one.
    #[error("sign of the factor unknown: multiply or divide only by a non-zero number")]
    UnknownSign,
    /// Two relations that cannot be added: `=` with `<`, `<` with `>`, `≠` with `≠`. Span:
    /// the first relation term that cannot be combined with the first relation, as typed.
    #[error("these relations cannot be combined")]
    MixedRelations,
    /// The input nests deeper than [`crate::parser::MAX_DEPTH`] levels: `(`, `[`, a
    /// function's parentheses, a sign, the operand of `^`, each `!` and each `/` of a
    /// quotient chain add a level. Span: the token that adds the level past the limit.
    #[error("the input is nested too deeply")]
    TooDeep,
    /// The parse would build more than [`crate::parser::MAX_NODES`] expression nodes: a `#n`
    /// reference copies the entry's whole tree, so chained references grow exponentially.
    /// Span: the `#n` (or the operand) whose construction crosses the cap.
    #[error("the expression is too large to build")]
    ExpressionTooLarge,
    /// The fourth argument of `lim` is not `left` or `right`: `lim(f, x, 0, up)`. Span: the
    /// whole call.
    #[error("the direction of a limit must be left or right")]
    BadLimitDirection,
    /// A function called with a number of arguments it does not accept. Span: the whole call.
    #[error("{name} cannot take {found} argument(s)")]
    ArgumentCount {
        /// The function name.
        name: String,
        /// How many arguments were given.
        found: usize,
    },
    /// An argument of `piecewise` in a condition position (the 2nd, 4th, … argument) that
    /// is not a relation: `piecewise(1, x, 2)`. Span: the offending argument.
    #[error("the conditions of piecewise must be relations")]
    ConditionNotRelation,
    /// A function name AkinoCAS reserves but does not implement, used in any
    /// position: `curl(2)`, `trace(m)`, `curl := 1`. Span: that name.
    #[error("`{name}` is not implemented in AkinoCAS")]
    NotImplemented {
        /// The function name.
        name: String,
    },
}

impl From<LexError> for ParseError {
    fn from(e: LexError) -> Self {
        Self {
            kind: ParseErrorKind::Lex(e.kind),
            span: e.span,
            hint: None,
        }
    }
}
