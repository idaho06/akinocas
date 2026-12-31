//! Lexer: input text → tokens with byte spans.
//!
//! Names are lexed as maximal runs (`xy2` is one name token); splitting them into single-letter
//! variables in character mode is the parser's job. An arbitrary constant — `@` followed by ASCII
//! digits (`@1`, `@007`) — and an integer parameter — `@n` followed by ASCII digits (`@n1`,
//! `@n12`) — are also one name token each, and never split. A `.` followed by a digit starts a
//! decimal literal; a `.` that directly follows a name, `)`, `]` or a superscript power (`²`/`³`,
//! which holds no decimal point) is the product operator, exactly as `*`; any other `.` is a
//! malformed number.
//!
//! Numbers are read in the base `radix` (2..=36): a token that starts with an ASCII digit is a
//! number and continues over every ASCII alphanumeric digit of the base and one `.` followed by
//! digits of the base; a letter that is not a digit of the base ends the number (`1g` in base
//! 16 is `1·g`), and an ASCII digit the base does not have, anywhere in the number, is
//! [`LexErrorKind::InvalidDigit`]. Exponent notation (`2e3`) is read only in base 10.

use crate::ast::Decimal;
use crate::radix::RADIX_TEN;
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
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
    /// An integer literal: `123` — or the second token a `²`/`³` lexes into.
    Int(BigInt),
    /// A decimal or scientific literal, kept as typed: `1.5`, `.5`, `2e3`, `1.5e-3`.
    Decimal(Decimal),
    /// A name: a letter followed by letters, digits or `_` (Greek letters are letters), an
    /// arbitrary constant (`@` followed by ASCII digits, `@1`), or an integer parameter (`@n`
    /// followed by ASCII digits, `@n1`).
    Name(String),
    /// An entry reference `#n`.
    EntryRef(usize),
    /// `+`
    Plus,
    /// `-` or `−`
    Minus,
    /// `*`, `·`, `×`, or a `.` between two operands (`m.m` = `m·m`, `m².v` = `m²·v`)
    Star,
    /// `/`
    Slash,
    /// `^` — or the first token a `²`/`³` lexes into.
    Caret,
    /// `!`
    Bang,
    /// `!!` — two adjacent `!`, one token: the double factorial. A space between the marks
    /// keeps them two `!` tokens.
    BangBang,
    /// `` ` `` — the postfix transpose.
    Backquote,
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
    /// `:∈` — or the ASCII spelling `:epsilon`, which consumes exactly the 7 letters
    /// `epsilon`
    Declare,
    /// `and` — the word as a whole name token, or `∧`
    And,
    /// `or` — the word as a whole name token, or `∨`
    Or,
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
    /// A malformed number: a `.` without digits after it, or an exponent that does not fit an
    /// `i64` (or whose power of ten does not fit an `i32`).
    #[error("malformed number")]
    BadNumber,
    /// A decimal digit the base does not have, anywhere in a number (`2` in base 2, also after
    /// the point). Span: the whole number token.
    #[error("digit not valid in base {base}")]
    InvalidDigit {
        /// The base the number is read in.
        base: u32,
    },
    /// `#` not followed by digits.
    #[error("`#` must be followed by an entry number")]
    MissingEntryNumber,
    /// `²` or `³` followed by another superscript, `^` or `!`: `x²³`, `x²^3`, `x²!`.
    #[error("a superscript power cannot be followed by another power or `!`")]
    AmbiguousSuperscript,
    /// Three or more adjacent `!` (`n!!!`): ambiguous between the nestings `(n!!)!` and
    /// `(n!)!!`, so parentheses must say which is meant. Span: the whole run of marks.
    #[error(
        "three or more adjacent `!` are ambiguous: use parentheses, as in `(n!!)!` or `(n!)!!`"
    )]
    TooManyBangs,
    /// A decimal whose power of ten is beyond [`Decimal::MAX_EXP10`]:
    /// `1e100001`, `1e-100001`.
    #[error("number too large: the power of ten is limited to ±100000")]
    NumberTooLarge,
    /// A name longer than [`MAX_NAME_LEN`] characters.
    #[error("name too long: at most 255 characters")]
    NameTooLong,
}

/// The longest name the lexer accepts, in characters. It bounds the depth of a
/// name's subscripts (`a_b_c`) for the printers and the layout.
pub const MAX_NAME_LEN: usize = 255;

/// Splits `input` into tokens, reading numbers in the base `radix` (2..=36; base 10 reads the
/// decimal literals `123`, `1.5`, `.5`, `2e3`).
pub fn lex(input: &str, radix: u32) -> Result<Vec<Token>, LexError> {
    let mut lexer = Lexer::new(input);
    let mut tokens = Vec::new();
    // Whether whitespace directly precedes the next token.
    let mut space = false;
    while let Some((start, c)) = lexer.peek() {
        if c.is_whitespace() {
            lexer.bump();
            space = true;
            continue;
        }
        let space_before = space && !tokens.is_empty();
        if let Some(n) = superscript_power(c) {
            // `²`/`³` lex as the two tokens `Caret` and `Int(n)`, both spanning the
            // superscript char itself. Whitespace before it is allowed (`x ²`); the synthetic
            // `Int` directly follows the `Caret`, so it never has space before it.
            let span = lexer.superscript(start)?;
            tokens.push(Token {
                kind: TokenKind::Caret,
                span: span.clone(),
                space_before,
            });
            tokens.push(Token {
                kind: TokenKind::Int(BigInt::from(n)),
                span,
                space_before: false,
            });
        } else if c.is_ascii_digit()
            || (c == '.'
                && lexer
                    .peek_nth(1)
                    .is_some_and(|d| digit_value(d, radix).is_some()))
        {
            // A number: in base 10 one literal token; in another base one token too, except a
            // fraction that is not a finite decimal, which lexes as the exact quotient
            // `Int / Int`.
            if radix == RADIX_TEN {
                let kind = lexer.number(start, c)?;
                tokens.push(Token {
                    kind,
                    span: start..lexer.pos(),
                    space_before,
                });
            } else {
                lexer.number_radix(start, c, radix, &mut tokens, space_before)?;
            }
        } else {
            let kind = match c {
                // A `.` that cannot start a number and directly follows a token that can end
                // an operand is the product, exactly as `*`: `m.m`, `(a+b).(c+d)`, `m².v`.
                '.' if dot_is_product(&tokens, space_before) => lexer.dot_product(),
                _ if is_name_start(c) => lexer.name()?,
                // `@` followed by a digit starts an arbitrary constant name, `@n` followed by
                // a digit an integer parameter name; any other `@` falls through to `operator`,
                // which reports it as an unexpected char.
                '@' if lexer.peek_nth(1).is_some_and(|d| d.is_ascii_digit())
                    || (lexer.peek_nth(1) == Some('n')
                        && lexer.peek_nth(2).is_some_and(|d| d.is_ascii_digit())) =>
                {
                    lexer.at_name(start)?
                }
                '#' => lexer.entry_ref(start)?,
                _ => lexer.operator(start, c)?,
            };
            tokens.push(Token {
                kind,
                span: start..lexer.pos(),
                space_before,
            });
        }
        space = false;
    }
    Ok(tokens)
}

/// The value of `c` as a digit of `base` (2..=36): `0`-`9`, then `a`-`z` in either case with
/// `a` = 10. `None` when `c` is not a digit of the base.
pub(crate) fn digit_value(c: char, base: u32) -> Option<u32> {
    let value = c.to_digit(36)?;
    (value < base).then_some(value)
}

/// The value of `digits` read in `base`: every char must be a digit of the base.
fn bigint_in_base(digits: &str, base: u32) -> Option<BigInt> {
    let mut value = BigInt::from(0u32);
    for c in digits.chars() {
        value = value * base + digit_value(c, base)?;
    }
    Some(value)
}

/// `base` factored as `2^twos · 5^fives · rest`, in u32 arithmetic: a fraction in `base` is a
/// finite decimal exactly when `rest` is 1, and its power of ten is then
/// `max(twos, fives) · (fraction digits)`.
fn factor_two_five(base: u32) -> (u32, u32, u32) {
    let (mut twos, mut fives, mut rest) = (0u32, 0u32, base);
    while rest % 2 == 0 {
        rest /= 2;
        twos += 1;
    }
    while rest % 5 == 0 {
        rest /= 5;
        fives += 1;
    }
    (twos, fives, rest)
}

/// The power a superscript char stands for: `²` → 2, `³` → 3, anything else `None`.
fn superscript_power(c: char) -> Option<u32> {
    match c {
        '\u{00B2}' => Some(2),
        '\u{00B3}' => Some(3),
        _ => None,
    }
}

/// Whether `c` can start a name: a letter, except the superscript/subscript and modifier
/// letters, which are never name characters and fall through to `operator`.
pub(crate) fn is_name_start(c: char) -> bool {
    c.is_alphabetic() && !is_superscript_or_modifier(c)
}

/// Whether `c` can continue a name: a name start, an ASCII digit or `_`.
fn is_name_char(c: char) -> bool {
    is_name_start(c) || c.is_ascii_digit() || c == '_'
}

/// Whether a `.` after the last token of `tokens` is the product operator rather than a
/// malformed number: the last token must be one that can end an operand — a name, `)` or `]`,
/// with or without whitespace between them (whitespace never becomes a token) — or a number
/// with whitespace before the dot (`2 . [1, 2]`). A number touching the dot keeps the error
/// (`2.[1, 2]`): there the dot reads as the number's own decimal point. A superscript power
/// ends in an `Int` too, but a superscript holds no decimal point, so the dot after it is the
/// product (`m².v`), while a typed exponent keeps the error (`m^2.v`).
fn dot_is_product(tokens: &[Token], space_before: bool) -> bool {
    match tokens.last().map(|t| &t.kind) {
        Some(TokenKind::Name(_) | TokenKind::RParen | TokenKind::RBracket) => true,
        Some(TokenKind::Int(_)) if ends_in_superscript(tokens) => true,
        Some(TokenKind::Int(_) | TokenKind::Decimal(_)) => space_before,
        _ => false,
    }
}

/// Whether the last token is the `Int` of a `²`/`³` power: a superscript lexes as a `Caret` and
/// an `Int` that both span the superscript char itself, while a typed `^2` spans its two chars,
/// so equal spans mark the superscript.
fn ends_in_superscript(tokens: &[Token]) -> bool {
    if tokens.len() < 2 {
        return false;
    }
    let caret = &tokens[tokens.len() - 2];
    let int = &tokens[tokens.len() - 1];
    caret.kind == TokenKind::Caret
        && matches!(int.kind, TokenKind::Int(_))
        && caret.span == int.span
}

/// Whether `c` is a superscript, subscript or modifier letter: U+2070..=U+209F (superscripts
/// and subscripts, incl. `⁰`, `⁴`, `ⁱ`, `ⁿ`), U+02B0..=U+02FF (spacing modifier letters) or
/// U+1D2C..=U+1D6A (modifier letters, e.g. `ᵃ`). Unicode calls them letters, but they are not
/// name characters: `xⁿ` is `x` followed by an unexpected `ⁿ`, not the name `xⁿ`.
fn is_superscript_or_modifier(c: char) -> bool {
    matches!(
        c,
        '\u{2070}'..='\u{209F}' | '\u{02B0}'..='\u{02FF}' | '\u{1D2C}'..='\u{1D6A}'
    )
}

/// Whether `text` is `prefix` followed by one or more ASCII digits, at most [`MAX_NAME_LEN`]
/// characters — the shape both `@` names share, so the two predicates below cannot drift apart.
fn at_digits(text: &str, prefix: &str) -> bool {
    let Some(digits) = text.strip_prefix(prefix) else {
        return false;
    };
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && text.chars().count() <= MAX_NAME_LEN
}

/// Whether `text` is an arbitrary constant name: `@` followed by one or more ASCII digits
/// (`@1`, `@23`, `@007`), at most [`MAX_NAME_LEN`] characters. Such a name is one token in both
/// input modes and is never split in character mode.
pub fn is_arbitrary_constant(text: &str) -> bool {
    at_digits(text, "@")
}

/// Whether `text` is an integer parameter name: `@n` followed by one or more ASCII digits
/// (`@n1`, `@n12`), at most [`MAX_NAME_LEN`] characters. Such a name is one token in both input
/// modes and is never split in character mode.
pub(crate) fn is_integer_parameter(text: &str) -> bool {
    at_digits(text, "@n")
}

/// Whether `text` is one of the `@` names, an arbitrary constant or an integer parameter.
pub(crate) fn is_at_name(text: &str) -> bool {
    is_arbitrary_constant(text) || is_integer_parameter(text)
}

/// Whether `text` is a name the lexer accepts: non-empty, at most [`MAX_NAME_LEN`] characters,
/// an arbitrary constant (`@1`), an integer parameter (`@n1`), or a name starting with a
/// name-start char and continuing with name chars only. Anything else cannot come out of
/// [`lex`] as a single name token.
pub fn is_valid_name(text: &str) -> bool {
    if is_at_name(text) {
        return true;
    }
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    is_name_start(first) && text.chars().count() <= MAX_NAME_LEN && chars.all(is_name_char)
}

/// Whether the raw input contains a declare operator — `:∈` or the ASCII `:epsilon`
/// spelling — which [`lex`] reads as a [`TokenKind::Declare`] when it reaches it.
pub fn contains_declare_operator(input: &str) -> bool {
    input.contains(":\u{2208}") || input.contains(":epsilon")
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

    /// Consumes `word` iff the input from the cursor on starts with it, and returns whether
    /// it did (nothing is consumed when it does not). Used for the ASCII `:epsilon` spelling
    /// of `:∈`, which takes exactly the 7 lowercase letters `epsilon`, whatever
    /// follows them.
    fn eat_word(&mut self, word: &str) -> bool {
        if !self
            .input
            .get(self.pos..)
            .is_some_and(|rest| rest.starts_with(word))
        {
            return false;
        }
        for _ in word.chars() {
            self.bump();
        }
        true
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
    /// followed by a digit): integer, decimal or scientific literal in base 10. A decimal's
    /// power of ten is capped at ±[`Decimal::MAX_EXP10`]: past it the literal is
    /// [`LexErrorKind::NumberTooLarge`], spanning the whole literal.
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
            frac_digits = self.take_digits(&mut digits);
            if frac_digits == 0 {
                // A `.` with no digits after it (`1.`, `1.x`): the span includes the dot.
                return Err(self.error(start, LexErrorKind::BadNumber));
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
                let Ok(value) = exp.parse::<i64>() else {
                    return Err(self.error(start, LexErrorKind::BadNumber));
                };
                exponent = Some(value);
                is_decimal = true;
            }
        }
        let Ok(mantissa) = digits.parse::<BigInt>() else {
            return Err(self.error(start, LexErrorKind::BadNumber));
        };
        if !is_decimal {
            return Ok(TokenKind::Int(mantissa));
        }
        // exp10 = -(fraction digits) + exponent, checked against i32. Past ±MAX_EXP10 the
        // literal is NumberTooLarge; the whole literal is already consumed, so
        // the error spans it. A value that does not fit an i64/i32 exponent stays BadNumber.
        let exp10 = (-frac_digits)
            .checked_add(exponent.unwrap_or(0))
            .and_then(|v| i32::try_from(v).ok());
        let Some(exp10) = exp10 else {
            return Err(self.error(start, LexErrorKind::BadNumber));
        };
        if exp10.unsigned_abs() > Decimal::MAX_EXP10.unsigned_abs() {
            return Err(self.error(start, LexErrorKind::NumberTooLarge));
        }
        Ok(TokenKind::Decimal(Decimal { mantissa, exp10 }))
    }

    /// Lexes the number starting at byte `start` with first char `first` (an ASCII digit, or
    /// `.` followed by a digit of `base`) in a base other than 10, and pushes its token(s): one
    /// `Int` or `Decimal` token, or — when the fraction's value is not a finite decimal — the
    /// exact quotient as the three tokens `Int / Int`, all spanning the whole number. A decimal
    /// digit the base does not have, anywhere in the number, is
    /// [`LexErrorKind::InvalidDigit`] spanning the whole number; exponent notation does not
    /// exist here (`e` is an ordinary digit or letter). A finite-decimal fraction whose power
    /// of ten would pass ±[`Decimal::MAX_EXP10`] is [`LexErrorKind::NumberTooLarge`], refused
    /// from the fraction's digit count alone, before any big integer is built.
    fn number_radix(
        &mut self,
        start: usize,
        first: char,
        base: u32,
        tokens: &mut Vec<Token>,
        space_before: bool,
    ) -> Result<(), LexError> {
        // Every digit of the number (integer part then fraction) as one string; `frac_len`
        // counts the fraction's.
        let mut digits = String::new();
        // Set when an ASCII digit the base does not have was consumed: it stays part of the
        // number token (so the error spans all of it), but the number is refused.
        let mut invalid = false;
        if first != '.' {
            self.take_radix_digits(&mut digits, base, &mut invalid);
        }
        let frac_len = if self.peek_char() == Some('.') {
            self.bump();
            let count = self.take_radix_digits(&mut digits, base, &mut invalid);
            if count == 0 && !invalid {
                // A `.` with no digit of the base after it (`1.`, `1.x`): the span includes
                // the dot, exactly as in base 10.
                return Err(self.error(start, LexErrorKind::BadNumber));
            }
            count
        } else {
            0
        };
        if invalid {
            return Err(self.error(start, LexErrorKind::InvalidDigit { base }));
        }
        let span = start..self.pos();
        // `base = 2^a · 5^b · rest`, factored in u32 arithmetic before any big integer is
        // built: the fraction is a finite decimal exactly when `rest` is 1, and then its
        // power of ten is `max(a, b) · frac_len` — computable from `frac_len` alone, so an
        // absurd fraction is refused here, before the digit accumulation and the
        // denominator power whose cost grows with it.
        let (twos, fives, rest) = factor_two_five(base);
        // A fraction length that does not fit a u32 is too large to power, and a finite
        // decimal whose `k = max(a, b) · frac_len` is past ±MAX_EXP10 is NumberTooLarge.
        let Ok(frac32) = u32::try_from(frac_len) else {
            return Err(self.error(start, LexErrorKind::NumberTooLarge));
        };
        if rest == 1
            && !matches!(
                twos.max(fives).checked_mul(frac32),
                Some(k) if k <= Decimal::MAX_EXP10.unsigned_abs()
            )
        {
            return Err(self.error(start, LexErrorKind::NumberTooLarge));
        }
        let Some(numerator) = bigint_in_base(&digits, base) else {
            return Err(self.error(start, LexErrorKind::BadNumber));
        };
        if frac_len == 0 {
            tokens.push(Token {
                kind: TokenKind::Int(numerator),
                span,
                space_before,
            });
            return Ok(());
        }
        let denominator = BigInt::from(base).pow(frac32);
        if rest == 1 {
            // Finite decimal: the value is `numerator / denominator = mantissa · 10^-k`, with
            // `k = max(a, b) · (fraction digits)`. `k` was checked above, so it fits a u32
            // within ±MAX_EXP10: the multiplication, the `as i32` and the powers below
            // cannot overflow.
            let k = twos.max(fives) * frac32;
            let ten = BigInt::from(10u32);
            let mut mantissa = numerator * ten.pow(k) / &denominator;
            let mut exp10 = -(k as i32);
            // Normalize: no trailing zero under a negative power of ten, and an integral
            // value is an `Int`, not a decimal.
            while exp10 < 0 && (&mantissa % &ten).sign() == Sign::NoSign {
                mantissa /= &ten;
                exp10 += 1;
            }
            let kind = if exp10 == 0 {
                TokenKind::Int(mantissa)
            } else {
                TokenKind::Decimal(Decimal { mantissa, exp10 })
            };
            tokens.push(Token {
                kind,
                span,
                space_before,
            });
        } else {
            // Not a finite decimal: the exact quotient in normal form, as `Int / Int` tokens
            // when the denominator is not 1.
            let value = BigRational::new(numerator, denominator);
            let num = value.numer().clone();
            let den = value.denom().clone();
            tokens.push(Token {
                kind: TokenKind::Int(num),
                span: span.clone(),
                space_before,
            });
            if den != BigInt::from(1u32) {
                tokens.push(Token {
                    kind: TokenKind::Slash,
                    span: span.clone(),
                    space_before: false,
                });
                tokens.push(Token {
                    kind: TokenKind::Int(den),
                    span,
                    space_before: false,
                });
            }
        }
        Ok(())
    }

    /// Consumes the run of digits of `base` at the cursor, appending them to `out` and returning
    /// the count. An ASCII digit that is not a digit of `base` is consumed as well and sets
    /// `invalid`; any other char ends the run (a letter that is not a digit of the base ends
    /// the number and lexes as a name).
    fn take_radix_digits(&mut self, out: &mut String, base: u32, invalid: &mut bool) -> usize {
        let mut count = 0;
        while let Some((_, c)) = self.peek() {
            match digit_value(c, base) {
                Some(_) => {
                    out.push(c);
                    self.bump();
                    count += 1;
                }
                None if c.is_ascii_digit() => {
                    *invalid = true;
                    self.bump();
                }
                None => break,
            }
        }
        count
    }

    /// Lexes a name: a maximal run of name characters (the first char is a name start). A run
    /// whose whole text is exactly `and` or `or` is the condition operator token, not a name.
    fn name(&mut self) -> Result<TokenKind, LexError> {
        let start = self.pos();
        let kind = self.name_run(start, is_name_char)?;
        Ok(match &kind {
            TokenKind::Name(text) if text == "and" => TokenKind::And,
            TokenKind::Name(text) if text == "or" => TokenKind::Or,
            _ => kind,
        })
    }

    /// Lexes a maximal run of `is_char` chars starting at byte `start` as one name token.
    /// More than [`MAX_NAME_LEN`] characters is [`LexErrorKind::NameTooLong`]; the whole run
    /// is consumed first, so the error spans all of it.
    fn name_run(&mut self, start: usize, is_char: fn(char) -> bool) -> Result<TokenKind, LexError> {
        while self.peek_char().is_some_and(is_char) {
            self.bump();
        }
        let text = self.text(start, self.pos());
        if text.chars().count() > MAX_NAME_LEN {
            return Err(self.error(start, LexErrorKind::NameTooLong));
        }
        Ok(TokenKind::Name(text.to_string()))
    }

    /// Consumes the superscript power char at byte `start` and returns its span; the two
    /// tokens emitted for it both carry that span. When the next non-whitespace char after
    /// it is another superscript power, `^` or `!`, the input is ambiguous — `x²³`, `x²^3` and
    /// `x²!` would otherwise read as `x^(2^3)`, `x^(2^3)` and `x^(2!)` — and the error spans
    /// from `start` to the end of that char.
    fn superscript(&mut self, start: usize) -> Result<Range<usize>, LexError> {
        self.bump(); // the superscript char
        for (i, next) in self.chars.clone() {
            if next.is_whitespace() {
                continue;
            }
            if superscript_power(next).is_some() || matches!(next, '^' | '!') {
                return Err(LexError {
                    kind: LexErrorKind::AmbiguousSuperscript,
                    span: start..i + next.len_utf8(),
                });
            }
            break;
        }
        Ok(start..self.pos())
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
            return Err(self.error(start, LexErrorKind::MissingEntryNumber));
        }
        match digits.parse::<usize>() {
            Ok(n) => Ok(TokenKind::EntryRef(n)),
            Err(_) => Err(self.error(start, LexErrorKind::BadNumber)),
        }
    }

    /// Lexes the `@` name starting at byte `start`: an arbitrary constant (`@` followed by a
    /// maximal run of ASCII digits, `@1`) or an integer parameter (`@n` followed by a maximal
    /// run of ASCII digits, `@n1`). The name ends after the digits, so `@n1x` lexes as `@n1`
    /// then `x`, and `@n1_2` errors on the `_`.
    fn at_name(&mut self, start: usize) -> Result<TokenKind, LexError> {
        self.bump(); // `@`
        self.eat('n'); // the `n` of an integer parameter, when present
        self.name_run(start, |c| c.is_ascii_digit())
    }

    /// Consumes the `.` at the cursor and returns it as the product operator
    /// ([`TokenKind::Star`]): the dot is not followed by a digit, so it cannot start a
    /// decimal, and it directly follows a token that can end an operand — a name, `)`, `]`, a
    /// number with whitespace before the dot, or the `Int` of a `²`/`³` power, which holds no
    /// decimal point.
    fn dot_product(&mut self) -> TokenKind {
        self.bump();
        TokenKind::Star
    }

    /// Lexes the operator or punctuation starting with `c` at byte `start`. Two-char operators
    /// (`<=`, `>=`, `/=`, `:=`, `!!`) win over their one-char prefixes; a `.` reaching here has no
    /// digit after it and does not follow an operand, so it is a malformed number. `∞`
    /// (U+221E) is a Unicode synonym of the name `inf`, like `π` is of `pi`, and `°` (U+00B0)
    /// is one of `deg`: each lexes as the single name token of its constant.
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
            '!' => {
                // Eats the whole run of adjacent `!` marks so an error span covers it all: one
                // mark is the factorial, two the double factorial, three or more ambiguous.
                let mut marks = 1;
                while self.eat('!') {
                    marks += 1;
                }
                match marks {
                    1 => TokenKind::Bang,
                    2 => TokenKind::BangBang,
                    _ => return Err(self.error(start, LexErrorKind::TooManyBangs)),
                }
            }
            '`' => TokenKind::Backquote,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            '=' => TokenKind::Eq,
            ':' => {
                if self.eat('=') {
                    TokenKind::Define
                } else if self.eat('\u{2208}') {
                    // `:∈` — the declare-variable operator.
                    TokenKind::Declare
                } else if self.eat_word("epsilon") {
                    // The ASCII spelling `:epsilon`: exactly
                    // the 7 letters `epsilon` are consumed, whatever follows, so `Real` after
                    // `:epsilonReal` lexes as its own name token.
                    TokenKind::Declare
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
            // `∧` (U+2227) is the conjunction operator, `∨` (U+2228) the disjunction.
            '\u{2227}' => TokenKind::And,
            '\u{2228}' => TokenKind::Or,
            '.' => return Err(self.error(start, LexErrorKind::BadNumber)),
            // `∞` (U+221E) is the name `inf`: the char is already consumed.
            '\u{221E}' => TokenKind::Name("inf".to_string()),
            // `°` (U+00B0) is the name `deg`, the angle unit: the char is already consumed.
            '\u{00B0}' => TokenKind::Name("deg".to_string()),
            _ => return Err(self.error(start, LexErrorKind::UnexpectedChar(c))),
        };
        Ok(kind)
    }
}
