//! Lexer: input text → tokens with byte spans (input-syntax.md L1–L5).
//!
//! Names are lexed as maximal runs (`xy2` is one name token); splitting them into single-letter
//! variables in character mode is the parser's job (N2, N4).

use crate::ast::Decimal;
use num_bigint::BigInt;
use std::iter::Peekable;
use std::ops::Range;
use std::str::CharIndices;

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
    let mut lexer = Lexer::new(input);
    let mut tokens: Vec<Token> = Vec::new();
    // Whether whitespace directly precedes the next token.
    let mut space = false;
    while let Some((start, c)) = lexer.peek() {
        if c.is_whitespace() {
            lexer.bump();
            space = true;
            continue;
        }
        let kind = match c {
            '0'..='9' => lexer.number(start, c)?,
            '.' if lexer.peek_nth(1).is_some_and(|d| d.is_ascii_digit()) => {
                lexer.number(start, c)?
            }
            _ if c.is_alphabetic() => lexer.name(),
            '#' => lexer.entry_ref(start)?,
            _ => lexer.operator(start, c)?,
        };
        let space_before = space && !tokens.is_empty();
        tokens.push(Token {
            kind,
            span: start..lexer.pos(),
            space_before,
        });
        space = false;
    }
    Ok(tokens)
}

/// A cursor over the input: a peekable char iterator with byte indices, plus the byte offset just
/// past the last consumed char.
struct Lexer<'a> {
    /// The whole input, for slicing token text at char boundaries.
    input: &'a str,
    /// The chars not yet consumed, each with its byte index in `input`.
    chars: Peekable<CharIndices<'a>>,
    /// Byte offset just past the last consumed char.
    pos: usize,
}

impl<'a> Lexer<'a> {
    /// A cursor at the start of `input`.
    fn new(input: &'a str) -> Self {
        Self {
            input,
            chars: input.char_indices().peekable(),
            pos: 0,
        }
    }

    /// The next char with its byte index, without consuming it.
    fn peek(&mut self) -> Option<(usize, char)> {
        self.chars.peek().copied()
    }

    /// The next char, without consuming it.
    fn peek_char(&mut self) -> Option<char> {
        self.peek().map(|(_, c)| c)
    }

    /// The `n`-th char ahead of the cursor (`0` = next), without consuming anything.
    fn peek_nth(&mut self, n: usize) -> Option<char> {
        self.chars.clone().nth(n).map(|(_, c)| c)
    }

    /// Consumes the next char, returning it with its byte index.
    fn bump(&mut self) -> Option<(usize, char)> {
        let next = self.chars.next();
        if let Some((i, c)) = next {
            self.pos = i + c.len_utf8();
        }
        next
    }

    /// Consumes the next char iff it is `c`.
    fn eat(&mut self, c: char) -> bool {
        if self.peek_char() == Some(c) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Byte offset just past the last consumed char.
    fn pos(&self) -> usize {
        self.pos
    }

    /// The input text between two byte offsets (always char boundaries here).
    fn text(&self, start: usize, end: usize) -> &str {
        self.input.get(start..end).unwrap_or("")
    }

    /// An error of `kind` spanning from `start` to the current position.
    fn error(&self, start: usize, kind: LexErrorKind) -> LexError {
        LexError {
            kind,
            span: start..self.pos(),
        }
    }

    /// Consumes a maximal run of ASCII digits, appending them to `out`; returns the count.
    fn take_digits(&mut self, out: &mut String) -> i64 {
        let mut count: i64 = 0;
        while let Some((_, c)) = self.peek() {
            if !c.is_ascii_digit() {
                break;
            }
            out.push(c);
            self.bump();
            count += 1;
        }
        count
    }

    /// Lexes the number starting at byte `start` with first char `first` (`0`-`9`, or `.`
    /// followed by a digit): integer, decimal or scientific literal.
    fn number(&mut self, start: usize, first: char) -> Result<TokenKind, LexError> {
        // All digits of the literal (integer part + fraction) as one integer.
        let mut digits = String::new();
        // Count of fraction digits.
        let mut frac_digits: i64 = 0;
        // Whether the literal is a decimal (fraction or exponent present).
        let mut is_decimal = false;

        if first != '.' {
            self.take_digits(&mut digits);
        }
        if self.peek_char() == Some('.') {
            self.bump();
            let after_dot = self.pos();
            frac_digits = self.take_digits(&mut digits);
            if frac_digits == 0 {
                // A `.` with no digits after it (`1.`, `1.x`): the span includes the dot.
                return Err(LexError {
                    kind: LexErrorKind::BadNumber,
                    span: start..after_dot,
                });
            }
            is_decimal = true;
        }
        // Optional exponent. An `e` not followed by an optional sign and a digit ends the number
        // before the `e`; the `e` then lexes as a name.
        let mut exponent: Option<i64> = None;
        if self.peek_char() == Some('e') {
            let (sign, digits_at) = match self.peek_nth(1) {
                Some(s @ ('+' | '-')) => (Some(s), 2),
                _ => (None, 1),
            };
            if self.peek_nth(digits_at).is_some_and(|c| c.is_ascii_digit()) {
                self.bump(); // `e`
                let mut exp = String::new();
                if let Some(s) = sign {
                    self.bump(); // sign
                    exp.push(s);
                }
                self.take_digits(&mut exp);
                exponent = match exp.parse::<i64>() {
                    Ok(v) => Some(v),
                    Err(_) => return Err(self.error(start, LexErrorKind::BadNumber)),
                };
                is_decimal = true;
            }
        }
        let mantissa: BigInt = match digits.parse() {
            Ok(m) => m,
            Err(_) => return Err(self.error(start, LexErrorKind::BadNumber)),
        };
        if !is_decimal {
            return Ok(TokenKind::Int(mantissa));
        }
        // exp10 = -(fraction digits) + exponent, checked against i32.
        let exp10 = match exponent {
            Some(e) => (-frac_digits).checked_add(e),
            None => Some(-frac_digits),
        };
        match exp10.and_then(|v| i32::try_from(v).ok()) {
            Some(exp10) => Ok(TokenKind::Decimal(Decimal { mantissa, exp10 })),
            None => Err(self.error(start, LexErrorKind::BadNumber)),
        }
    }

    /// Lexes a name: a maximal run of letters, ASCII digits and `_` (the first char is a letter).
    fn name(&mut self) -> TokenKind {
        let start = self.pos();
        while let Some((_, c)) = self.peek() {
            if !c.is_alphabetic() && !c.is_ascii_digit() && c != '_' {
                break;
            }
            self.bump();
        }
        TokenKind::Name(self.text(start, self.pos()).to_string())
    }

    /// Lexes the entry reference `#n` starting at byte `start`. `#` without digits is
    /// `MissingEntryNumber` (span: the `#` only); a number too large for `usize` is `BadNumber`.
    fn entry_ref(&mut self, start: usize) -> Result<TokenKind, LexError> {
        self.bump(); // `#`
        let digits_start = self.pos();
        while self.peek_char().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
        }
        let digits = self.text(digits_start, self.pos());
        if digits.is_empty() {
            return Err(LexError {
                kind: LexErrorKind::MissingEntryNumber,
                span: start..self.pos(),
            });
        }
        match digits.parse::<usize>() {
            Ok(n) => Ok(TokenKind::EntryRef(n)),
            Err(_) => Err(self.error(start, LexErrorKind::BadNumber)),
        }
    }

    /// Lexes the operator or punctuation starting with `c` at byte `start`. Two-char operators
    /// (`<=`, `>=`, `/=`, `:=`) win over their one-char prefixes; a `.` reaching here has no
    /// digit after it.
    fn operator(&mut self, start: usize, c: char) -> Result<TokenKind, LexError> {
        self.bump();
        let kind = match c {
            '+' => TokenKind::Plus,
            '-' | '\u{2212}' => TokenKind::Minus,
            '*' | '\u{00B7}' | '\u{00D7}' => TokenKind::Star,
            '/' => {
                if self.eat('=') {
                    TokenKind::Ne
                } else {
                    TokenKind::Slash
                }
            }
            '\u{2260}' => TokenKind::Ne,
            '^' => TokenKind::Caret,
            '!' => TokenKind::Bang,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            '=' => TokenKind::Eq,
            ':' => {
                if self.eat('=') {
                    TokenKind::Define
                } else {
                    return Err(self.error(start, LexErrorKind::UnexpectedChar(c)));
                }
            }
            '<' => {
                if self.eat('=') {
                    TokenKind::Le
                } else {
                    TokenKind::Lt
                }
            }
            '\u{2264}' => TokenKind::Le,
            '>' => {
                if self.eat('=') {
                    TokenKind::Ge
                } else {
                    TokenKind::Gt
                }
            }
            '\u{2265}' => TokenKind::Ge,
            '.' => return Err(self.error(start, LexErrorKind::BadNumber)),
            _ => return Err(self.error(start, LexErrorKind::UnexpectedChar(c))),
        };
        Ok(kind)
    }
}
