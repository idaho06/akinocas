//! Parser: input text → expression tree in normal form.
//!
//! Numbers, names, parentheses, precedence levels 2–7 (postfix `!`, `!!` and the transpose
//! backquote included), implicit multiplication in normal and tight mode, character mode,
//! function application, definitions with `:=`, declarations with `:∈`, vectors and
//! matrices, and entry references `#n`.
//! `parse_canonical_text` parses in the fixed canonical context.

use crate::ast::{
    BoundValue, ChainKind, Expr, Head, Name, bound_value, build, interval_of_ends, range_end,
};
use crate::error::{Hint, ParseError, ParseErrorKind};
use crate::lexer::{
    LexError, LexErrorKind, Token, TokenKind, contains_declare_operator, digit_value,
    is_name_start, lex,
};
use crate::names::{
    CONSTANTS, DECLARATION_DOMAINS, LIMIT_DIRECTIONS, PAREN_FUNCTION_SPELLINGS, PIECEWISE_FUNCTION,
    TRANSPOSE_FUNCTION, UserName, UserNames, builtin_accepts, canonical_constant,
    canonical_function, constant_meaning, greek_letter_name, is_binder_function,
    is_builtin_function, is_if_function, is_non_character_mode_greek, is_optimize_function,
    is_piecewise_function, is_solve_function, is_unimplemented_function, needs_parentheses,
    paren_function_spelling, split_character_mode,
};
use crate::normal::are_matrix_rows;
use crate::relation;
use num_bigint::BigInt;
use num_rational::BigRational;
use std::collections::BTreeMap;
use std::ops::Range;

/// How runs of letters are read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    /// Every letter is a variable unless it starts a known name: `2xy` = 2·x·y.
    #[default]
    Character,
    /// A run of letters is one name: `2xy` = 2·{xy}.
    Word,
}

/// Precedence of implicit multiplication.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImplicitMul {
    /// Implicit multiplication binds like `*`: `1/2x` = (1/2)·x.
    #[default]
    Normal,
    /// Implicit multiplication binds tighter than `*` and `/`: `1/2x` = 1/(2x).
    Tight,
}

/// A source of entries for `#n` references, looked up by position. The session implements
/// it over its entries; [`Entries`] is the owned map the tests and canonical text use.
pub trait EntryLookup: std::fmt::Debug {
    /// The expression shown as `#n` (1-based position), or `None` when there is no entry at
    /// that position or it has no value (a comment).
    fn entry(&self, n: usize) -> Option<&Expr>;

    /// The smallest and largest `n` that have a value, or `None` when there are none (for the
    /// `UnknownEntry` hint).
    fn entry_range(&self) -> Option<(usize, usize)>;
}

/// Settings that affect parsing, borrowing the known names and the entries from the session:
/// nothing is copied. Build it with `..Default::default()`.
#[derive(Clone, Debug)]
pub struct ParseContext<'a> {
    /// Character or word mode.
    pub input_mode: InputMode,
    /// Precedence of implicit multiplication.
    pub implicit_mul: ImplicitMul,
    /// The base numbers are typed in, 2..=36 (10: decimal literals, with exponent notation).
    pub radix_in: u32,
    /// The names the session's definitions introduce (known names in character mode).
    pub user_names: &'a UserNames,
    /// The entries, for `#n` references.
    pub entries: &'a dyn EntryLookup,
}

impl Default for ParseContext<'_> {
    /// The default context: character mode, normal implicit multiplication, base 10, no user
    /// names and no entries.
    fn default() -> Self {
        static NO_USER_NAMES: UserNames = UserNames::new();
        static NO_ENTRIES: Entries = Entries::new();
        Self {
            input_mode: InputMode::default(),
            implicit_mul: ImplicitMul::default(),
            radix_in: 10,
            user_names: &NO_USER_NAMES,
            entries: &NO_ENTRIES,
        }
    }
}

/// The expressions of the session's entries by entry number (1-based), for `#n` references
/// A reference is replaced by a copy of the entry's expression at parse time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entries(BTreeMap<usize, Expr>);

impl Entries {
    /// No entries.
    pub const fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// Sets the expression of entry `number`.
    pub fn insert(&mut self, number: usize, expr: Expr) {
        self.0.insert(number, expr);
    }

    /// The expression of entry `number`, if there is one.
    pub fn get(&self, number: usize) -> Option<&Expr> {
        self.0.get(&number)
    }
}

impl EntryLookup for Entries {
    fn entry(&self, n: usize) -> Option<&Expr> {
        self.get(n)
    }

    fn entry_range(&self) -> Option<(usize, usize)> {
        Some((*self.0.keys().next()?, *self.0.keys().next_back()?))
    }
}

/// The nesting limit: [`MAX_DEPTH`] levels are allowed and the 101st is
/// [`ParseErrorKind::TooDeep`]. Every nesting construct counts — parentheses, brackets and each
/// `/` in a quotient chain, which folds into one more level of the left-deep `Div` tree. The
/// guard exists because one level costs stack (a few KiB in release, over 20 KiB in a Windows
/// debug build), yet on a 2 MiB-stack thread a debug build can still overflow before the guard
/// fires; callers that parse on small-stack threads keep inputs shallow or use a larger stack.
pub const MAX_DEPTH: usize = 100;

/// The most expression nodes one parse may build, entry-reference copies included; past it
/// the parse is [`ParseErrorKind::ExpressionTooLarge`]. A `#n` copies the entry's whole tree,
/// so chained references would otherwise double on every step and exhaust the memory, and a
/// huge flat input would build a tree no printer can walk. 100 000 nodes are a few MiB.
pub const MAX_NODES: usize = 100_000;

/// What the author line asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// An ordinary entry: an expression, relation or definition.
    Expr(Expr),
    /// `expr =` with nothing after the `=`: store `expr = Simplify(expr)`. `expr` is not a
    /// condition or a definition.
    Guess(Expr),
}

/// Parses an author-line input: like [`parse`], but a trailing `=` with nothing after it
/// gives [`Input::Guess`] of the expression before it. A trailing `=` after a condition is
/// `ChainedRelation` and after a definition `UnexpectedEnd`, both as in [`parse`].
pub fn parse_input(input: &str, ctx: &ParseContext) -> Result<Input, ParseError> {
    let tokens = match lex(input, ctx.radix_in) {
        Ok(tokens) => tokens,
        // `parse` reports the lex error — as a `BadDeclaration` over the whole input when a
        // `:∈` makes the input a declaration.
        Err(_) => return parse(input, ctx).map(Input::Expr),
    };
    let trailing_eq = match tokens.last() {
        Some(tok) if tok.kind == TokenKind::Eq => tok.span.clone(),
        _ => return parse(input, ctx).map(Input::Expr),
    };
    if tokens
        .iter()
        .any(|tok| matches!(tok.kind, TokenKind::Define | TokenKind::Declare))
    {
        return parse(input, ctx).map(Input::Expr);
    }
    let before = &input[..trailing_eq.start];
    match parse(before, ctx) {
        Ok(expr) if relation::is_condition(&expr) => Err(ParseError {
            kind: ParseErrorKind::ChainedRelation,
            span: trailing_eq,
            hint: None,
        }),
        Ok(expr) => Ok(Input::Guess(expr)),
        // `before` is incomplete (`x + =`, `=`): report the error `parse` gives on the whole
        // input, which points at the `=`.
        Err(before_err) => Err(parse(input, ctx).err().unwrap_or(before_err)),
    }
}

/// Parses `input` into an expression tree in normal form. The input is lexed once; in character
/// mode every `Name` token is first split into its parts — except on the left side of a
/// definition, which is read in word mode (see `parse_definition`).
pub fn parse(input: &str, ctx: &ParseContext) -> Result<Expr, ParseError> {
    parse_inner(input, ctx, false)
}

/// Parses `input` in the fixed canonical context: word mode, base 10, no implicit
/// multiplication (juxtaposition is `UnexpectedToken`), every `name(` an application — a
/// built-in function with its normal argument checks, otherwise a user function call of any
/// arity — and no user names or entries. Nothing is spliced flat, so a parenthesised
/// same-head group stays nested.
pub(crate) fn parse_canonical_text(input: &str) -> Result<Expr, ParseError> {
    let ctx = ParseContext {
        input_mode: InputMode::Word,
        ..Default::default()
    };
    parse_inner(input, &ctx, true)
}

/// The body of [`parse`]; `canonical` switches on the fixed canonical context.
fn parse_inner(input: &str, ctx: &ParseContext, canonical: bool) -> Result<Expr, ParseError> {
    let tokens = match lex(input, ctx.radix_in) {
        Ok(tokens) => tokens,
        Err(err) => {
            // A `:∈` anywhere makes the whole input a declaration, and a declaration's every
            // bad shape — a character the lexer refuses included — is a `BadDeclaration`
            // spanning the whole input, not a lex error.
            if contains_declare_operator(input) {
                return Err(bad_declaration(0..input.len()));
            }
            let hint = malformed_number_hint(input, &err, ctx.radix_in);
            return Err(ParseError { hint, ..err.into() });
        }
    };
    // A `:∈` switches to declaration parsing: a declaration is only the whole input.
    // Without one, a `:=` switches to definition parsing; without either the tokens are
    // read as a plain expression.
    let declare = tokens
        .iter()
        .enumerate()
        .find(|(_, tok)| tok.kind == TokenKind::Declare)
        .map(|(d, tok)| (d, tok.span.clone()));
    if let Some((d, declare_span)) = declare {
        return parse_declaration(&tokens, d, declare_span, input, ctx, canonical);
    }
    let define = tokens
        .iter()
        .enumerate()
        .find(|(_, tok)| tok.kind == TokenKind::Define)
        .map(|(d, tok)| (d, tok.span.clone()));
    if let Some((d, define_span)) = define {
        return parse_definition(tokens, d, define_span, input, ctx, canonical);
    }
    let tokens = prepare_tokens(tokens, ctx, ctx.user_names, canonical);
    let mut parser = Parser::from_tokens(
        tokens,
        input,
        is_tight(ctx),
        ctx.user_names,
        ctx.entries,
        canonical,
    );
    let expr = parse_condition(&mut parser)?;
    Ok(expr)
}

/// The hint for a lex error on `input`: a malformed number made of digits of the base `radix`
/// and a `.` directly followed by a name, `(` or `[` (`2.v`, `2.(a+b)`, `m^2.v`) reads as a
/// product with `*` in the dot's place. The hint is the whole input with every such `.`
/// replaced, so that following it does not end at the next one.
fn malformed_number_hint(input: &str, err: &LexError, radix: u32) -> Option<Hint> {
    let mut dot = product_dot(input, err, radix)?;
    let mut fixed = input.to_owned();
    loop {
        fixed.replace_range(dot..=dot, "*");
        let next = lex(&fixed, radix)
            .err()
            .and_then(|err| product_dot(&fixed, &err, radix));
        match next {
            Some(next) => dot = next,
            None => return Some(Hint::Write(fixed)),
        }
    }
}

/// The position of the `.` that makes `err` a malformed number on `input` and stands for a
/// product: the last char of the error span, after digits of the base `radix` and before a
/// name, `(` or `[`. A trailing `.` (`1.`) has nothing after it, and a dot with no digits
/// before it (`.a`) is not one.
fn product_dot(input: &str, err: &LexError, radix: u32) -> Option<usize> {
    if err.kind != LexErrorKind::BadNumber {
        return None;
    }
    let digits = input.get(err.span.clone())?.strip_suffix('.')?;
    if digits.is_empty() || !digits.chars().all(|c| digit_value(c, radix).is_some()) {
        return None;
    }
    let next = input.get(err.span.end..)?.chars().next()?;
    (is_name_start(next) || matches!(next, '(' | '[')).then(|| err.span.end - 1)
}

/// Whether implicit multiplication binds tighter than `*` and `/` (level 4b).
fn is_tight(ctx: &ParseContext) -> bool {
    ctx.implicit_mul == ImplicitMul::Tight
}

/// Outside the canonical context, prepares the tokens for the parser: in character mode
/// every `Name` token is split into its parts ([`split_name_tokens`]), and in word mode a
/// before-`(` spelling directly before `(` is read as its function
/// ([`spell_name_tokens`]). The canonical context keeps every name as typed, so stored
/// text keeps the typed names of user functions.
fn prepare_tokens(
    tokens: Vec<Token>,
    ctx: &ParseContext,
    names: &UserNames,
    canonical: bool,
) -> Vec<Token> {
    if canonical {
        return tokens;
    }
    match ctx.input_mode {
        InputMode::Character => split_name_tokens(tokens, names),
        InputMode::Word => spell_name_tokens(tokens, names),
    }
}

/// Parses a full `condition` from `parser` and rejects any leftover token (top := condition EOF).
fn parse_condition(parser: &mut Parser<'_>) -> Result<Expr, ParseError> {
    let expr = parser.condition()?;
    if let Some(tok) = parser.peek() {
        return Err(unexpected_token(tok.span.clone()));
    }
    Ok(expr)
}

/// Parses a definition: `tokens[d]` is the first `:=`, of span `define_span`. The left
/// side `tokens[..d]` is read in word mode and must be a name or `f(parameters)`; the
/// right side `tokens[d+1..]` is parsed as a full `condition` with the defined name and the
/// parameters added to the known names, so they are read whole in character mode.
fn parse_definition(
    tokens: Vec<Token>,
    d: usize,
    define_span: Range<usize>,
    input: &str,
    ctx: &ParseContext,
    canonical: bool,
) -> Result<Expr, ParseError> {
    // `:=` must sit at the top level: not inside brackets.
    if !at_top_level(&tokens, d) {
        return Err(define_not_top_level(define_span));
    }
    // Only one `:=` per input; a second one is not at the top level either.
    if let Some(second) = tokens
        .iter()
        .skip(d + 1)
        .find(|tok| tok.kind == TokenKind::Define)
    {
        return Err(define_not_top_level(second.span.clone()));
    }
    let lhs: Vec<&Token> = tokens.iter().take(d).collect();
    // The left side must be `Name` or `Name ( Name {, Name} )`, read in word mode: the
    // tokens are never split. A bad shape spans the whole left side, an empty one the `:=`.
    let target_span = match (lhs.first(), lhs.last()) {
        (Some(first), Some(last)) => first.span.start..last.span.end,
        _ => define_span,
    };
    let def_target = target_shape(&lhs).ok_or_else(|| ParseError {
        kind: ParseErrorKind::BadDefinitionTarget,
        span: target_span.clone(),
        hint: None,
    })?;
    let (name, params) = check_target_names(&def_target)?;
    // The right side knows the defined name and the parameters.
    let mut names = ctx.user_names.clone();
    define_target_names(&mut names, &name, &params);
    let rhs = prepare_tokens(
        tokens.into_iter().skip(d + 1).collect(),
        ctx,
        &names,
        canonical,
    );
    let mut parser = Parser::from_tokens(rhs, input, is_tight(ctx), &names, ctx.entries, canonical);
    let rhs = parse_condition(&mut parser)?;
    let rhs_span = parser.operand_span(0);
    let target = if params.is_empty() {
        parser.leaf(Expr::Sym(Name::new(name)), &target_span)?
    } else {
        let mut args = Vec::with_capacity(params.len());
        for (p, span) in params {
            let param = parser.leaf(Expr::Sym(Name::new(p)), &span)?;
            args.push((param, span));
        }
        parser.build(Head::Call(Name::new(name)), args)?
    };
    parser.build(Head::Define, vec![(target, target_span), (rhs, rhs_span)])
}

/// Whether the token at index `d` sits at the top level: the brackets before it balance.
pub(crate) fn at_top_level(tokens: &[Token], d: usize) -> bool {
    let mut depth: i64 = 0;
    for tok in tokens.iter().take(d) {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

/// Parses a declaration:
/// `tokens[d]` is the `:∈` of span `declare_span`. A declaration is only the whole input:
/// the tokens before the `:∈` must be exactly one name token (read in word mode, never split,
/// so `rate :∈ Real` declares `rate`), after it one domain name and optionally an interval,
/// read as raw tokens before any character-mode splitting. A `:∈` that is not alone, sits
/// inside brackets or comes with a `:=` is `BadDeclaration` spanning that `:∈`; any other bad
/// shape (a bad left side, an unknown or missing domain, a bad interval, extra tokens, an
/// interval on Complex) spans the whole input.
fn parse_declaration(
    tokens: &[Token],
    d: usize,
    declare_span: Range<usize>,
    input: &str,
    ctx: &ParseContext,
    canonical: bool,
) -> Result<Expr, ParseError> {
    // More than one `:∈`: the second one is refused on its own span.
    if let Some(second) = tokens
        .iter()
        .skip(d + 1)
        .find(|tok| tok.kind == TokenKind::Declare)
    {
        return Err(bad_declaration(second.span.clone()));
    }
    // A `:=` anywhere in the input: the declaration is not the whole input.
    if tokens.iter().any(|tok| tok.kind == TokenKind::Define) {
        return Err(bad_declaration(declare_span.clone()));
    }
    // The `:∈` must sit at the top level: not inside parentheses or brackets.
    if !at_top_level(tokens, d) {
        return Err(bad_declaration(declare_span.clone()));
    }
    let whole = || 0..input.len();
    // The left side: exactly one name token, read in word mode. A reserved name is
    // `NotImplemented` on that token, as on the left of `:=`; an `and`/`or` operator token is
    // the reserved word it stands for.
    let name = match tokens.get(..d) {
        Some([tok]) => match &tok.kind {
            TokenKind::Name(raw) => {
                check_reserved(raw, &tok.span)?;
                normalize_name(raw)
            }
            TokenKind::And | TokenKind::Or => {
                // The operator token stands for its word, which `check_reserved` refuses on
                // this token.
                if let Some(word) = target_name(tok) {
                    check_reserved(&word, &tok.span)?;
                }
                return Err(bad_declaration(whole()));
            }
            _ => return Err(bad_declaration(whole())),
        },
        _ => return Err(bad_declaration(whole())),
    };
    // The domain: one name token, matched case-insensitively against Real/Integer/Complex.
    let rest = &tokens[d + 1..];
    let domain = match rest.first() {
        Some(tok) => match &tok.kind {
            TokenKind::Name(raw) => {
                declaration_domain(raw).ok_or_else(|| bad_declaration(whole()))?
            }
            _ => return Err(bad_declaration(whole())),
        },
        None => return Err(bad_declaration(whole())),
    };
    // The interval: nothing (all), one of the four zero-bounded words, or any other
    // interval of exact bounds as a range. Complex takes no interval.
    let interval = declaration_interval(&rest[1..], input, ctx, canonical)
        .ok_or_else(|| bad_declaration(whole()))?;
    let expr = match interval {
        DeclarationInterval::Word(word) => {
            if domain == "complex" && word != "all" {
                return Err(bad_declaration(whole()));
            }
            build::declare(&name, domain, word)
        }
        DeclarationInterval::Range(lower, upper) => {
            if domain == "complex" {
                return Err(bad_declaration(whole()));
            }
            build::declare_range(&name, domain, lower, upper)
        }
    };
    Ok(expr)
}

/// A `BadDeclaration` error spanning `span`: the whole input for a bad shape, the
/// `:∈` token itself when the declaration is not the whole input.
fn bad_declaration(span: Range<usize>) -> ParseError {
    ParseError {
        kind: ParseErrorKind::BadDeclaration,
        span,
        hint: None,
    }
}

/// The stored domain of a declaration for the domain word `word`, matched case-insensitively
/// `Real` → `real`, `COMPLEX` → `complex`. `None` for any
/// other word.
fn declaration_domain(word: &str) -> Option<&'static str> {
    DECLARATION_DOMAINS
        .iter()
        .find(|domain| word.eq_ignore_ascii_case(domain))
        .copied()
}

/// The interval of a declaration as parsed: one of the stored words, or a range as its two
/// end expressions.
enum DeclarationInterval {
    Word(&'static str),
    Range(Expr, Expr),
}

/// The interval of a declaration for the raw tokens after the domain: nothing (`all`), or
/// `open bound , bound close` — `(`, `[` … `)`, `]` — with each bound read as an ordinary
/// expression over the raw tokens and required to be a plain number (`inf` / `-inf`
/// included), the left bound below the right one, an infinite end open, `inf` only on the
/// right and `-inf` only on the left. The four zero-bounded intervals and the whole line
/// keep their stored words; any other valid interval is a range. `None` for anything else —
/// another shape, extra tokens, a bound that is not a plain number.
fn declaration_interval(
    tokens: &[Token],
    input: &str,
    ctx: &ParseContext,
    canonical: bool,
) -> Option<DeclarationInterval> {
    if tokens.is_empty() {
        return Some(DeclarationInterval::Word("all"));
    }
    let (open, close) = (tokens.first()?, tokens.last()?);
    if !matches!(open.kind, TokenKind::LParen | TokenKind::LBracket)
        || !matches!(close.kind, TokenKind::RParen | TokenKind::RBracket)
    {
        return None;
    }
    let lower_closed = open.kind == TokenKind::LBracket;
    let upper_closed = close.kind == TokenKind::RBracket;
    // The inside, `lower bound , upper bound`: each bound parses as an ordinary expression,
    // which stops on its own at the `,` and at the closing bracket.
    let inner = &tokens[1..tokens.len() - 1];
    let (lower, used) = parse_bound(inner, input, ctx, canonical)?;
    if inner.get(used)?.kind != TokenKind::Comma {
        return None;
    }
    let rest = &inner[used + 1..];
    let (upper, used) = parse_bound(rest, input, ctx, canonical)?;
    if used != rest.len() {
        return None;
    }
    let lower_value = bound_value(&lower)?;
    let upper_value = bound_value(&upper)?;
    // The four zero-bounded intervals and the whole line keep their stored words; an
    // infinite end is always open. Any other interval is a range, accepted when it reads
    // back as a well-formed interval (see [`interval_of_ends`]).
    let zero = BigRational::from_integer(BigInt::from(0));
    match (&lower_value, &upper_value) {
        (BoundValue::Finite(value), BoundValue::PosInf) if *value == zero && !upper_closed => {
            Some(DeclarationInterval::Word(if lower_closed {
                "nonnegative"
            } else {
                "positive"
            }))
        }
        (BoundValue::NegInf, BoundValue::Finite(value)) if *value == zero && !lower_closed => {
            Some(DeclarationInterval::Word(if upper_closed {
                "nonpositive"
            } else {
                "negative"
            }))
        }
        (BoundValue::NegInf, BoundValue::PosInf) if !lower_closed && !upper_closed => {
            Some(DeclarationInterval::Word("all"))
        }
        _ => {
            let lower_end = range_end(lower_closed, lower);
            let upper_end = range_end(upper_closed, upper);
            interval_of_ends(&lower_end, &upper_end)
                .map(|_| DeclarationInterval::Range(lower_end, upper_end))
        }
    }
}

/// Parses one bound of a declaration interval as an ordinary expression over `tokens` (raw,
/// unsplit), returning the expression and the number of tokens it consumed; `None` when the
/// tokens do not start an expression.
fn parse_bound(
    tokens: &[Token],
    input: &str,
    ctx: &ParseContext,
    canonical: bool,
) -> Option<(Expr, usize)> {
    let mut parser = Parser::from_tokens(
        tokens.to_vec(),
        input,
        is_tight(ctx),
        ctx.user_names,
        ctx.entries,
        canonical,
    );
    let bound = parser.relation().ok()?;
    (parser.pos > 0).then_some((bound, parser.pos))
}

/// A normalized left-side name of a definition with its token span: the defined name or one
/// parameter of `f(x, …)`.
pub(crate) type DefName = (String, Range<usize>);
/// The left side of `:=` with its names as lexed, before they are normalized and checked.
pub(crate) struct DefinitionTarget {
    /// The defined name (a Greek letter not yet stored by its name).
    name: String,
    /// Span of the defined name's token.
    name_span: Range<usize>,
    /// The parameter names with their token spans, in order.
    params: Vec<DefName>,
}

/// A `DefineNotTopLevel` error spanning `span`, with its hint.
fn define_not_top_level(span: Range<usize>) -> ParseError {
    ParseError {
        kind: ParseErrorKind::DefineNotTopLevel,
        span,
        hint: Some(Hint::DefinitionAlone),
    }
}

/// The text of a token that can be a definition target name: a `Name` token's text, or the
/// word of an `and`/`or` operator token, which `check_reserved` refuses.
fn target_name(tok: &Token) -> Option<String> {
    match &tok.kind {
        TokenKind::Name(name) => Some(name.clone()),
        TokenKind::And => Some("and".to_string()),
        TokenKind::Or => Some("or".to_string()),
        _ => None,
    }
}

/// The `Name` or `Name ( Name {, Name} )` shape of the left side of `:=`, or `None` if the
/// tokens have any other shape (at least one parameter, so `f()` is not a definition target).
pub(crate) fn target_shape(lhs: &[&Token]) -> Option<DefinitionTarget> {
    let name_tok = lhs.first()?;
    let name = target_name(name_tok)?;
    if lhs.len() == 1 {
        return Some(DefinitionTarget {
            name,
            name_span: name_tok.span.clone(),
            params: Vec::new(),
        });
    }
    if lhs.get(1)?.kind != TokenKind::LParen || lhs.last()?.kind != TokenKind::RParen {
        return None;
    }
    let middle = lhs.get(2..lhs.len() - 1)?;
    if middle.is_empty() || middle.len() % 2 == 0 {
        return None;
    }
    let mut params = Vec::new();
    for (i, tok) in middle.iter().enumerate() {
        if i % 2 == 0 {
            let param = target_name(tok)?;
            params.push((param, tok.span.clone()));
        } else if tok.kind != TokenKind::Comma {
            return None;
        }
    }
    Some(DefinitionTarget {
        name,
        name_span: name_tok.span.clone(),
        params,
    })
}

/// Normalizes the left-side names (a Greek letter is stored by its name, a constant alias
/// by its canonical constant) and checks them left to right: a reserved unimplemented function
/// gives `NotImplemented`, a built-in or reserved constant `ReservedName`, a parameter
/// equal to an earlier parameter `DuplicateParameter`. The parameters come back with their
/// token spans.
pub(crate) fn check_target_names(
    target: &DefinitionTarget,
) -> Result<(String, Vec<DefName>), ParseError> {
    check_reserved(&target.name, &target.name_span)?;
    let name = normalize_name(&target.name);
    let mut params: Vec<DefName> = Vec::with_capacity(target.params.len());
    for (raw, span) in &target.params {
        check_reserved(raw, span)?;
        let param = normalize_name(raw);
        if params.iter().any(|(p, _)| *p == param) {
            return Err(ParseError {
                kind: ParseErrorKind::DuplicateParameter,
                span: span.clone(),
                hint: None,
            });
        }
        params.push((param, span.clone()));
    }
    Ok((name, params))
}

/// Records the defined name and its parameters in `known`, as the right side of `:=` knows
/// them: the name as a variable, or as a function of the parameters' arity when it has
/// parameters, and each parameter as a variable.
pub(crate) fn define_target_names(known: &mut UserNames, name: &str, params: &[DefName]) {
    let kind = if params.is_empty() {
        UserName::Variable
    } else {
        UserName::Function {
            arity: params.len(),
        }
    };
    known.define(name, kind);
    for (param, _) in params {
        known.define(param.clone(), UserName::Variable);
    }
}

/// `name` with a single Greek letter replaced by its name (`α` → `alpha`), a constant
/// alias replaced by its canonical constant (`uinf` → `zoo`) and a function alias by its
/// canonical function (`conjugate` → `conj`): the AST never holds an alias.
fn normalize_name(name: impl Into<String>) -> String {
    let name = name.into();
    greek_letter_name(&name)
        .or_else(|| canonical_constant(&name))
        .or_else(|| canonical_function(&name))
        .map_or(name, str::to_string)
}

/// A reserved unimplemented function name ([`UNIMPLEMENTED_FUNCTIONS`](crate::names::UNIMPLEMENTED_FUNCTIONS))
/// — `curl`, `trace`, … — may not be defined, used as a parameter or declared:
/// `curl := 3`, `f(trace) := 1`, `curl :∈ Real` are the `NotImplemented` error spanning that
/// name's token, naming it as typed. A built-in function, a reserved constant
/// ([`CONSTANTS`]: `pi`, `e`, `i`, `inf`, `zoo`, `nan`, `deg`, `rad`) or the condition
/// operator word `and`/`or` is `ReservedName` on the normalized name, so an alias is refused
/// on its own token's span: `sin := 3`, `conjugate := 3`, `π := 3`, `and := 3`. `i` is
/// reserved too, though it is an ordinary variable in the real domain — the constants `pi`
/// and `î` are reserved there too.
fn check_reserved(raw: &str, span: &Range<usize>) -> Result<(), ParseError> {
    if is_unimplemented_function(raw) {
        return Err(not_implemented(raw, span));
    }
    let name = normalize_name(raw);
    if name == "and"
        || name == "or"
        || is_builtin_function(&name)
        || CONSTANTS.contains(&name.as_str())
    {
        return Err(ParseError {
            kind: ParseErrorKind::ReservedName,
            span: span.clone(),
            hint: None,
        });
    }
    Ok(())
}

/// A `NotImplemented` error naming the reserved unimplemented function `raw`, spanning `span`.
fn not_implemented(raw: &str, span: &Range<usize>) -> ParseError {
    ParseError {
        kind: ParseErrorKind::NotImplemented {
            name: raw.to_string(),
        },
        span: span.clone(),
        hint: None,
    }
}

/// A recursive-descent parser over the token stream.
struct Parser<'a> {
    /// The tokens of the input.
    tokens: Vec<Token>,
    /// Index of the next unconsumed token.
    pos: usize,
    /// The whole input text; token spans are byte offsets into it (also on the right side of a
    /// `:=`, whose token list is a sub-list but keeps the original spans).
    input: &'a str,
    /// The current nesting depth; [`MAX_DEPTH`] is the limit.
    depth: usize,
    /// How many expression nodes the parse has built, copies included; [`MAX_NODES`] is the
    /// limit.
    nodes: usize,
    /// Tight mode: implicit multiplication binds tighter than `*` and `/` (level 4b).
    tight: bool,
    /// The session's user-defined names: which names are user functions.
    user_names: &'a UserNames,
    /// The entries, for `#n` references.
    entries: &'a dyn EntryLookup,
    /// The fixed canonical context: no implicit multiplication, every `name(` an
    /// application, built-ins only with parentheses.
    canonical: bool,
}

impl<'a> Parser<'a> {
    /// Builds a parser over an already prepared token list: `input` is the whole input text
    /// (its length gives the `UnexpectedEnd` spans and its slices the hints; token spans index
    /// it), `tight` the implicit-multiplication mode, `user_names` the known user-defined names
    ///, `entries` the targets of `#n`, `canonical` the fixed canonical context
    /// Splitting `Name` tokens in character mode happens before, in
    /// [`split_name_tokens`].
    fn from_tokens(
        tokens: Vec<Token>,
        input: &'a str,
        tight: bool,
        user_names: &'a UserNames,
        entries: &'a dyn EntryLookup,
        canonical: bool,
    ) -> Self {
        Self {
            tokens,
            pos: 0,
            input,
            depth: 0,
            nodes: 0,
            tight,
            user_names,
            entries,
            canonical,
        }
    }

    /// The token at the cursor, if any.
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    /// The kind of the token at the cursor, if any.
    fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|tok| &tok.kind)
    }

    /// Consumes and returns the token at the cursor, if any.
    fn bump(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    /// An `UnexpectedEnd` error spanning the empty range at the end of the input.
    fn end_error(&self) -> ParseError {
        let end = self.input.len();
        ParseError {
            kind: ParseErrorKind::UnexpectedEnd,
            span: end..end,
            hint: None,
        }
    }

    /// The input text in `range`, or `None` when the range is out of bounds (a hint then falls
    /// back to `None`).
    fn text(&self, range: Range<usize>) -> Option<&str> {
        self.input.get(range)
    }

    /// The span of the operand parsed between token index `start` and the cursor: from the
    /// operand's first token to its last token, so including surrounding parentheses, a leading
    /// prefix sign and the `-` of a subtraction term. An empty range at the end of the
    /// input when nothing was consumed.
    fn operand_span(&self, start: usize) -> Range<usize> {
        if start < self.pos {
            self.tokens[start].span.start..self.tokens[self.pos - 1].span.end
        } else {
            let end = self.input.len();
            end..end
        }
    }

    /// `{sep parse_item}` after one item parsed by `parse_item`: the items of an argument
    /// list ([`Self::sum`]), of a bracket list or of an `and`/`or` chain ([`Self::condition`]
    /// — its items may be conditions). Each item comes with its span.
    fn separated_list(
        &mut self,
        parse_item: fn(&mut Self) -> Result<Expr, ParseError>,
        sep: TokenKind,
    ) -> Result<Vec<(Expr, Range<usize>)>, ParseError> {
        let mut items = Vec::new();
        loop {
            let start = self.pos;
            let item = parse_item(self)?;
            items.push((item, self.operand_span(start)));
            if self.peek_kind() != Some(&sep) {
                return Ok(items);
            }
            self.bump();
        }
    }

    /// Consumes the token at the cursor, which must be of `kind` (a closing `)` or `]`);
    /// otherwise `UnexpectedToken` on that token, or `UnexpectedEnd`.
    fn expect(&mut self, kind: TokenKind) -> Result<Token, ParseError> {
        match self.bump() {
            Some(tok) if tok.kind == kind => Ok(tok),
            Some(tok) => Err(unexpected_token(tok.span)),
            None => Err(self.end_error()),
        }
    }

    /// Builds one node from its `operands` and applies equation arithmetic to it right away
    ///, so a relation operand is distributed as soon as its node exists. A lone operand
    /// of an `Add`/`Mul`/`And`/`Or` is returned unchanged (normal form: ≥ 2 children); otherwise the
    /// operands are spliced flat first, each spliced child keeping the span of the operand it
    /// came from. The canonical context splices nothing: there a same-head
    /// operand can only come from parentheses, so it is a nested group. A relation error is reported on the span of the child at fault.
    /// The node counts toward the node budget; the last operand's span is where an
    /// `ExpressionTooLarge` is reported.
    fn build(
        &mut self,
        head: Head,
        operands: Vec<(Expr, Range<usize>)>,
    ) -> Result<Expr, ParseError> {
        let mut flat = operands;
        if matches!(head, Head::Add | Head::Mul | Head::And | Head::Or) {
            if flat.len() == 1
                && let Some((only, _)) = flat.pop()
            {
                return Ok(only);
            }
            let mut spliced = Vec::with_capacity(flat.len());
            for (expr, span) in flat {
                match expr {
                    Expr::Node(h, children) if h == head && !self.canonical => {
                        spliced.extend(children.into_iter().map(|c| (c, span.clone())));
                    }
                    other => spliced.push((other, span)),
                }
            }
            flat = spliced;
        }
        let span = flat.last().map_or(0..0, |(_, s)| s.clone());
        self.charge(1, span)?;
        let mut children = Vec::with_capacity(flat.len());
        let mut spans = Vec::with_capacity(flat.len());
        for (expr, span) in flat {
            children.push(expr);
            spans.push(span);
        }
        relation::distribute_node(head, children).map_err(|err| ParseError {
            kind: err.kind,
            span: spans[err.child].clone(),
            hint: None,
        })
    }

    /// Scans, without consuming anything, the end byte of the factor starting at token index
    /// `i` (for the ambiguous-argument hints): one primary — a number, a name, `#n`, or a balanced
    /// `( … )` / `[ … ]` — followed by any postfix tokens (`!`, `!!` or `` ` ``). `None` when token
    /// `i` cannot start a primary.
    fn factor_end(&self, i: usize) -> Option<usize> {
        let tok = self.tokens.get(i)?;
        let mut end = tok.span.end;
        let mut i = i + 1;
        let balance = match tok.kind {
            TokenKind::LParen => Some((TokenKind::LParen, TokenKind::RParen)),
            TokenKind::LBracket => Some((TokenKind::LBracket, TokenKind::RBracket)),
            TokenKind::Int(_)
            | TokenKind::Decimal(_)
            | TokenKind::Name(_)
            | TokenKind::EntryRef(_) => None,
            _ => return None,
        };
        if let Some((open, close)) = balance {
            let mut depth = 1;
            while let Some(tok) = self.tokens.get(i) {
                end = tok.span.end;
                i += 1;
                if tok.kind == open {
                    depth += 1;
                } else if tok.kind == close {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
        while let Some(tok) = self.tokens.get(i) {
            if !matches!(
                tok.kind,
                TokenKind::Bang | TokenKind::BangBang | TokenKind::Backquote
            ) {
                break;
            }
            end = tok.span.end;
            i += 1;
        }
        Some(end)
    }

    /// Enters one nesting level, returning `TooDeep` spanning `span` when the input would
    /// nest deeper than [`MAX_DEPTH`]. The check happens before any further recursion; the
    /// level must be left with [`Parser::leave`] once its content is parsed.
    fn enter(&mut self, span: Range<usize>) -> Result<(), ParseError> {
        if self.depth >= MAX_DEPTH {
            return Err(ParseError {
                kind: ParseErrorKind::TooDeep,
                span,
                hint: None,
            });
        }
        self.depth += 1;
        Ok(())
    }

    /// Leaves one nesting level entered with [`Parser::enter`].
    fn leave(&mut self) {
        self.depth -= 1;
    }

    /// Parses `f` at one deeper nesting level: the level is entered before `f` runs —
    /// failing with `TooDeep` spanning `span` past [`MAX_DEPTH`] — and left again however `f`
    /// returns, so error paths unwind the depth too.
    fn nested<T>(
        &mut self,
        span: Range<usize>,
        f: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        self.enter(span)?;
        let result = f(self);
        self.leave();
        result
    }

    /// Adds `count` to the parse's node count, returning `ExpressionTooLarge` spanning `span`
    /// when the total passes [`MAX_NODES`]: one input must not build an unbounded tree.
    fn charge(&mut self, count: usize, span: Range<usize>) -> Result<(), ParseError> {
        self.nodes = self.nodes.saturating_add(count);
        if self.nodes > MAX_NODES {
            return Err(ParseError {
                kind: ParseErrorKind::ExpressionTooLarge,
                span,
                hint: None,
            });
        }
        Ok(())
    }

    /// A leaf the parser just created, at `span`: it counts toward the node budget like a
    /// built node.
    fn leaf(&mut self, expr: Expr, span: &Range<usize>) -> Result<Expr, ParseError> {
        self.charge(1, span.clone())?;
        Ok(expr)
    }

    /// condition := conjunction { 'or' conjunction } — flat `Or`, `or` the loosest operator.
    fn condition(&mut self) -> Result<Expr, ParseError> {
        let operands = self.separated_list(Self::conjunction, TokenKind::Or)?;
        self.build(Head::Or, operands)
    }

    /// conjunction := relation { 'and' relation } — flat `And`, `and` binding tighter than `or`.
    fn conjunction(&mut self) -> Result<Expr, ParseError> {
        let operands = self.separated_list(Self::relation, TokenKind::And)?;
        self.build(Head::And, operands)
    }

    /// relation := sum [relop sum] — an ascending second relop (`<`/`≤` after `<`/`≤`) reads a
    /// chain `sum relop sum relop sum`; every other second relop is `ChainedRelation` on its own
    /// token, and so is a third relop after a chain.
    fn relation(&mut self) -> Result<Expr, ParseError> {
        let lhs_start = self.pos;
        let lhs = self.sum()?;
        let lhs_span = self.operand_span(lhs_start);
        let Some(head) = self.peek_kind().and_then(relop_head) else {
            return Ok(lhs);
        };
        self.bump();
        let rhs_start = self.pos;
        let rhs = self.sum()?;
        let rhs_span = self.operand_span(rhs_start);
        // The next token's relop head with its span, when the next token is a relop.
        let relop = |t: &Token| relop_head(&t.kind).map(|h| (t.span.clone(), h));
        let Some((next_span, next_head)) = self.peek().and_then(relop) else {
            return self.build(head, vec![(lhs, lhs_span), (rhs, rhs_span)]);
        };
        // Only an ascending pair chains: both relops must be `<` or `≤`.
        if !matches!(head, Head::Lt | Head::Le) || !matches!(next_head, Head::Lt | Head::Le) {
            return Err(chained_relation(next_span));
        }
        self.bump();
        let hi_start = self.pos;
        let hi = self.sum()?;
        let hi_span = self.operand_span(hi_start);
        if let Some((third_span, _)) = self.peek().and_then(relop) {
            return Err(chained_relation(third_span));
        }
        let kind = ChainKind::new(head == Head::Le, next_head == Head::Le);
        self.build(
            Head::Chain(kind),
            vec![(lhs, lhs_span), (rhs, rhs_span), (hi, hi_span)],
        )
    }

    /// sum := product (('+' | '-') product)* — flat `Add`, `-` terms wrapped in `Neg`.
    fn sum(&mut self) -> Result<Expr, ParseError> {
        let mut terms: Vec<(Expr, Range<usize>)> = Vec::new();
        let start = self.pos;
        let term = self.product()?;
        terms.push((term, self.operand_span(start)));
        loop {
            match self.peek_kind() {
                Some(TokenKind::Plus) => {
                    self.bump();
                    let start = self.pos;
                    let term = self.product()?;
                    terms.push((term, self.operand_span(start)));
                }
                Some(TokenKind::Minus) => {
                    // The `-` belongs to the term's span: `- #5` underlines the `-` too.
                    let start = self.pos;
                    self.bump();
                    let inner_start = self.pos;
                    let product = self.product()?;
                    let term =
                        self.build(Head::Neg, vec![(product, self.operand_span(inner_start))])?;
                    terms.push((term, self.operand_span(start)));
                }
                _ => break,
            }
        }
        self.build(Head::Add, terms)
    }

    /// product := factor (('*' | '/') factor | power)* — flat `Mul`; `/` divides the product so
    /// far. In normal mode a factor written directly after another one is an implicit
    /// multiplication (M1–M3) with the same precedence as `*`; in tight mode `factor` has
    /// already taken it.
    fn product(&mut self) -> Result<Expr, ParseError> {
        // The span of the product starts at its first factor; it is the left
        // operand of a `/`.
        let start = self.pos;
        let first = self.factor()?;
        let factors = vec![(first, self.operand_span(start))];
        self.product_rest(start, factors)
    }

    /// The operator loop of [`Parser::product`] after its first factor: `start` is the token
    /// index the product began at, `factors` the factors parsed already. Each `/` folds them
    /// into one more level of a left-deep `Div` chain, and that level encloses the rest of
    /// the product, so a slash chain counts toward [`MAX_DEPTH`] like any other nesting:
    /// `1/2/2/…` is as deep as it looks, and the `/` past the limit is `TooDeep` on its span.
    fn product_rest(
        &mut self,
        start: usize,
        mut factors: Vec<(Expr, Range<usize>)>,
    ) -> Result<Expr, ParseError> {
        while let Some(tok) = self.peek().cloned() {
            match tok.kind {
                TokenKind::Star => {
                    self.bump();
                    let factor_start = self.pos;
                    let factor = self.factor()?;
                    factors.push((factor, self.operand_span(factor_start)));
                }
                TokenKind::Slash => {
                    let slash_span = tok.span.clone();
                    let lhs_span = self.operand_span(start);
                    self.bump();
                    let rhs_start = self.pos;
                    // The `/` adds a nesting level covering the divisor and the rest of
                    // the product.
                    return self.nested(slash_span, |p| {
                        let rhs = p.factor()?;
                        let rhs_span = p.operand_span(rhs_start);
                        // The accumulated product is built (and distributed) before the `Div`.
                        let lhs = p.build(Head::Mul, std::mem::take(&mut factors))?;
                        let div = p.build(Head::Div, vec![(lhs, lhs_span), (rhs, rhs_span)])?;
                        let div_span = p.operand_span(start);
                        p.product_rest(start, vec![(div, div_span)])
                    });
                }
                _ if starts_operand(&tok.kind) => {
                    // Canonical text has an explicit `*` everywhere; a juxtaposed factor is
                    // an `UnexpectedToken` at that token.
                    if self.canonical {
                        return Err(match self.peek() {
                            Some(next) => unexpected_token(next.span.clone()),
                            None => self.end_error(),
                        });
                    }
                    let factor_start = self.pos;
                    let factor = self.power()?;
                    factors.push((factor, self.operand_span(factor_start)));
                }
                _ => break,
            }
        }
        self.build(Head::Mul, factors)
    }

    /// factor := unary, or in tight mode unary power* — the run of implicit factors that
    /// follows is grouped into one product before `*` and `/` see it (`1/2x` = 1/(2x)).
    fn factor(&mut self) -> Result<Expr, ParseError> {
        let first_start = self.pos;
        let first = self.unary()?;
        if !self.tight {
            return Ok(first);
        }
        let mut factors: Vec<(Expr, Range<usize>)> = vec![(first, self.operand_span(first_start))];
        while self.peek_kind().is_some_and(starts_operand) {
            let factor_start = self.pos;
            let factor = self.power()?;
            factors.push((factor, self.operand_span(factor_start)));
        }
        self.build(Head::Mul, factors)
    }

    /// unary := '-' unary | '+' unary | power — prefix `+` is dropped. A prefix sign adds a
    /// nesting level for its operand.
    fn unary(&mut self) -> Result<Expr, ParseError> {
        let Some(tok) = self.peek() else {
            return self.power();
        };
        if !matches!(tok.kind, TokenKind::Minus | TokenKind::Plus) {
            return self.power();
        }
        let span = tok.span.clone();
        let neg = tok.kind == TokenKind::Minus;
        self.bump();
        let inner_start = self.pos;
        let inner = self.nested(span, |p| p.unary())?;
        if neg {
            self.build(Head::Neg, vec![(inner, self.operand_span(inner_start))])
        } else {
            Ok(inner)
        }
    }

    /// power := postfix ['^' unary] — right-associative, exponent may start with '-'. The
    /// operand of `^` adds a nesting level.
    fn power(&mut self) -> Result<Expr, ParseError> {
        let base_start = self.pos;
        let base = self.postfix()?;
        let base_span = self.operand_span(base_start);
        let Some(tok) = self.peek() else {
            return Ok(base);
        };
        if tok.kind != TokenKind::Caret {
            return Ok(base);
        }
        let span = tok.span.clone();
        self.bump();
        let exp_start = self.pos;
        let exponent = self.nested(span, |p| p.unary())?;
        let exp_span = self.operand_span(exp_start);
        self.build(Head::Pow, vec![(base, base_span), (exponent, exp_span)])
    }

    /// postfix := primary (('!' | '!!' | '`')*) — each '!' wraps `Factorial`, each '!!' wraps
    /// `Head::DoubleFactorial`, each '`' wraps `Head::Transpose` (the postfix transpose; a typed
    /// `transpose(A)` is the same node).
    fn postfix(&mut self) -> Result<Expr, ParseError> {
        let start = self.pos;
        let expr = self.primary()?;
        let span = self.operand_span(start);
        let (expr, _) = self.postfix_ops(expr, span)?;
        Ok(expr)
    }

    /// The run of postfix tokens after a primary of span `span`: each '!' wraps the operand on
    /// its left in `Factorial`, each '!!' in `Head::DoubleFactorial`, each '`' in
    /// `Head::Transpose` (a relation as the operand is refused), the tokens applying in the
    /// order they appear — `A!` is `Factorial(A)` and ``A!` `` is `transpose(Factorial(A))`.
    /// Every consumed token adds a nesting level that stays counted until the run ends, so the
    /// 101st token of a run is `TooDeep` on its own span. Returns the wrapped expression with
    /// the span it covers, the postfix tokens included.
    fn postfix_ops(
        &mut self,
        expr: Expr,
        span: Range<usize>,
    ) -> Result<(Expr, Range<usize>), ParseError> {
        let Some(tok) = self.peek() else {
            return Ok((expr, span));
        };
        let head = match tok.kind {
            TokenKind::Bang => Head::Factorial,
            TokenKind::BangBang => Head::DoubleFactorial,
            TokenKind::Backquote => Head::Transpose,
            _ => return Ok((expr, span)),
        };
        let op = tok.span.clone();
        self.bump();
        // The level entered for this token covers the rest of the run (the recursive call
        // below runs inside it), so the depth grows by one per token until the run ends.
        self.nested(op.clone(), |p| {
            let node = p.build(head, vec![(expr, span.clone())])?;
            let end = op.end.max(span.end);
            p.postfix_ops(node, span.start..end)
        })
    }

    /// primary := Int | Decimal | Name | '#n' | '(' condition ')' | '[' [condition {',' condition}] ']'.
    /// A `Name` goes through [`Parser::name_operand`]: a function application or a plain `Sym`.
    fn primary(&mut self) -> Result<Expr, ParseError> {
        let Some(tok) = self.peek().cloned() else {
            return Err(self.end_error());
        };
        match tok.kind {
            TokenKind::Int(n) => {
                self.bump();
                self.leaf(Expr::Int(n), &tok.span)
            }
            TokenKind::Decimal(d) => {
                self.bump();
                self.leaf(Expr::Decimal(d), &tok.span)
            }
            TokenKind::Name(name) => {
                self.bump();
                self.name_operand(tok.span, name)
            }
            TokenKind::LParen => {
                let span = tok.span.clone();
                self.bump();
                // A `(` adds a nesting level covering the parenthesized condition.
                self.nested(span, |p| {
                    let inner = p.condition()?;
                    p.expect(TokenKind::RParen)?;
                    Ok(inner)
                })
            }
            TokenKind::LBracket => {
                // A `[` adds a nesting level covering the bracket list.
                self.nested(tok.span, Self::bracket_list)
            }
            TokenKind::EntryRef(n) => {
                self.bump();
                // A copy of the entry's expression, like a parenthesised expression. The
                // copy is charged whole before it is made: chained references double each
                // time, and the budget is what stops them.
                let span = tok.span;
                let Some(entry) = self.entries.entry(n) else {
                    return Err(ParseError {
                        kind: ParseErrorKind::UnknownEntry(n),
                        span,
                        hint: Some(self.entry_hint()),
                    });
                };
                self.charge(node_count(entry), span.clone())?;
                Ok(entry.clone())
            }
            _ => Err(unexpected_token(tok.span)),
        }
    }

    /// The kind of the token at index `i`, if any.
    fn peek_kind_at(&self, i: usize) -> Option<&TokenKind> {
        self.tokens.get(i).map(|tok| &tok.kind)
    }

    /// Whether `name` is a function when the token after it is `next`: a built-in always
    /// is (with or without parentheses), except one that is also a Greek name (`gamma`,
    /// [`needs_parentheses`]); that one and a user-defined function only when `next` is `(`. In the canonical context only `next == (` makes
    /// a name a function: every `name(` is an application.
    fn is_function(&self, name: &str, next: Option<&TokenKind>) -> bool {
        if self.canonical {
            return matches!(next, Some(TokenKind::LParen));
        }
        if is_builtin_function(name) {
            return !needs_parentheses(name) || matches!(next, Some(TokenKind::LParen));
        }
        matches!(self.user_names.get(name), Some(UserName::Function { .. }))
            && matches!(next, Some(TokenKind::LParen))
    }

    /// Whether the name token `raw` at `span` is a reserved unimplemented function name
    /// ([`UNIMPLEMENTED_FUNCTIONS`](crate::names::UNIMPLEMENTED_FUNCTIONS)): the
    /// `NotImplemented` error naming it, spanning its token. The check runs on the name as
    /// typed, before [`normalize_name`]. The canonical context accepts every name, so a
    /// saved session that uses a reserved name as a variable or function still opens.
    fn check_unimplemented(&self, raw: &str, span: &Range<usize>) -> Result<(), ParseError> {
        if !self.canonical && is_unimplemented_function(raw) {
            return Err(not_implemented(raw, span));
        }
        Ok(())
    }

    /// Whether `name` reads as the matrix inverse spelling: only typed input does, and a
    /// user definition of the name wins over the spelling.
    fn is_inverse_spelling(&self, name: &str) -> bool {
        !self.canonical && name == "inverse" && self.user_names.get(name).is_none()
    }

    /// Handles a consumed `Name` token at `span`: a Greek letter is stored by its name, a
    /// constant alias by its canonical constant; a function name becomes an application —
    /// with `(` a parenthesized call, without one a simple argument — and anything else a
    /// plain `Sym`. The conditional `if` is a call only with its parentheses. The matrix
    /// inverse spelling `inverse` is a call only directly before `(` in typed input, while
    /// the user has not defined it, and the parser rewrites the call to the power -1 of its
    /// one argument, as `if(` becomes `piecewise(`; canonical text keeps the name as typed.
    fn name_operand(&mut self, span: Range<usize>, name: String) -> Result<Expr, ParseError> {
        self.check_unimplemented(&name, &span)?;
        let name = normalize_name(name);
        let paren = self.peek_kind() == Some(&TokenKind::LParen);
        // Without its `(` a built-in function is the `MissingArgument` error (bare `sin`):
        // in canonical text every built-in but a Greek-letter name — `gamma` alone is the
        // Greek variable — and `if` in every mode, never a simple call or a variable named `if`.
        if !paren
            && (is_if_function(&name)
                || (self.canonical && is_builtin_function(&name) && !needs_parentheses(&name)))
        {
            return Err(missing_argument(&span));
        }
        // The inverse spelling is no built-in function, so `is_function` does not know it.
        let inverse = paren && self.is_inverse_spelling(&name);
        if !inverse && !self.is_function(&name, self.peek_kind()) {
            return self.leaf(Expr::Sym(Name::new(name)), &span);
        }
        if paren {
            self.paren_call(span, name)
        } else {
            self.simple_call(span, &name)
        }
    }

    /// Parses the `(args…)` after a function name at `span`. The `(` of the call
    /// adds a nesting level covering the whole argument list.
    fn paren_call(&mut self, span: Range<usize>, name: String) -> Result<Expr, ParseError> {
        let Some(open_span) = self.peek().map(|tok| tok.span.clone()) else {
            return Err(self.end_error());
        };
        self.bump();
        self.nested(open_span, |p| p.call_args(span, name))
    }

    /// Parses the `args…)` of a parenthesized call whose `(` is already consumed:
    /// comma-separated arguments, the argument count checked, then the node built. The
    /// arguments parse at the `sum` level, except `solve`'s, `piecewise`'s and `if`'s, which
    /// parse at the `condition` level because their arguments include relations
    /// (`solve(sin(x) = 1/2, x)`, `piecewise(m, r = 1, f)` and `if(r, t, f)`), and an
    /// optimization function's, whose objective (the first argument) parses at the `sum`
    /// level and whose constraints parse at the `condition` level
    /// (`maximize(3x + 2y, x + y <= 4)`). The inverse spelling `inverse(` parses its argument
    /// at the `sum` level like any other call and is rewritten to the power -1 of its one
    /// argument after the count check.
    fn call_args(&mut self, span: Range<usize>, mut name: String) -> Result<Expr, ParseError> {
        let mut args = if is_optimize_function(&name) {
            // The objective is a sum-level expression; the constraints are conditions.
            let start = self.pos;
            let objective = Self::sum(self)?;
            let mut args = vec![(objective, self.operand_span(start))];
            if self.peek_kind() == Some(&TokenKind::Comma) {
                self.bump();
                args.extend(self.separated_list(Self::condition, TokenKind::Comma)?);
            }
            args
        } else {
            let parse_arg = if is_solve_function(&name)
                || is_piecewise_function(&name)
                || is_if_function(&name)
            {
                Self::condition
            } else {
                Self::sum
            };
            self.separated_list(parse_arg, TokenKind::Comma)?
        };
        let close = self.expect(TokenKind::RParen)?;
        // The inverse spelling takes exactly one argument; any other count is the usual
        // argument-count error.
        let inverse = self.is_inverse_spelling(&name);
        let accepts = if inverse {
            args.len() == 1
        } else if is_builtin_function(&name) {
            builtin_accepts(&name, args.len())
        } else if self.canonical {
            // Every `name(` that is not a built-in is a user function call of any arity.
            true
        } else {
            matches!(
                self.user_names.get(&name),
                Some(UserName::Function { arity }) if arity == args.len()
            )
        };
        if !accepts {
            return Err(ParseError {
                kind: ParseErrorKind::ArgumentCount {
                    name,
                    found: args.len(),
                },
                span: span.start..close.span.end,
                hint: None,
            });
        }
        // `inverse(M)` reads as `M^-1`: the one argument the count check left, raised to the
        // power -1. The exponent is `Neg(1)` — normal form holds no negative literal — so the
        // node is the one `M^-1` parses to, and the tree never holds the spelling.
        if inverse {
            let (arg, arg_span) = args.remove(0);
            self.charge(2, close.span.clone())?;
            return self.build(
                Head::Pow,
                vec![(arg, arg_span), (build::neg(build::int(1)), close.span)],
            );
        }
        // `if(r, t, f)` reads as `piecewise(t, r, f)` and `if(r)` as `piecewise(1, r, 0)`: the
        // arguments are rearranged (the one-argument form gains the values 1 and 0 at the `)`)
        // and the call continues under the piecewise name, so the condition check below and
        // the built node are exactly the piecewise ones. The AST never holds an `if` node.
        if is_if_function(&name) {
            let value_span = close.span.clone();
            if args.len() == 1 {
                let condition =
                    std::mem::replace(&mut args[0], (build::int(1), value_span.clone()));
                self.charge(2, value_span.clone())?;
                args.push(condition);
                args.push((build::int(0), value_span));
            } else {
                args.swap(0, 1);
            }
            name = PIECEWISE_FUNCTION.to_string();
        }
        // Every condition of a `piecewise` call (the 2nd, 4th, … argument) must be a
        // condition — for an `if` call that is its rearranged first argument.
        if is_piecewise_function(&name)
            && let Some((_, arg_span)) = args
                .iter()
                .skip(1)
                .step_by(2)
                .find(|(arg, _)| !relation::is_condition(arg))
        {
            return Err(ParseError {
                kind: ParseErrorKind::ConditionNotRelation,
                span: arg_span.clone(),
                hint: None,
            });
        }
        // The variable a binder binds is refused when it is a reserved constant: `sum(i, i, 1, 3)`
        // would bind the imaginary unit, not a variable. The unknowns of `solve(eq, [x, y])` are
        // a vector in child 1; each of them is checked like a single variable, with the vector's
        // span. Canonical text keeps accepting it, so a saved file still opens.
        if !self.canonical
            && is_binder_function(&name)
            && let Some((bound, bound_span)) = args.get(1)
        {
            // The unknowns of `solve(eq, [x, y])` are a vector in child 1; each of them is
            // checked like a single variable, with the vector's span.
            let unknowns = match bound {
                Expr::Node(Head::Vector, items) => items.as_slice(),
                other => std::slice::from_ref(other),
            };
            if let Some(Expr::Sym(var)) = unknowns
                .iter()
                .find(|expr| matches!(expr, Expr::Sym(name) if CONSTANTS.contains(&name.as_str())))
            {
                return Err(ParseError {
                    kind: ParseErrorKind::ReservedName,
                    span: bound_span.clone(),
                    hint: Some(Hint::ReservedConstant {
                        name: var.as_str().to_owned(),
                        meaning: constant_meaning(var.as_str()),
                    }),
                });
            }
        }
        // The direction of a one-sided limit is `left` or `right`.
        if name == "lim"
            && let Some((dir, _)) = args.get(3)
            && !matches!(dir, Expr::Sym(d) if LIMIT_DIRECTIONS.contains(&d.as_str()))
        {
            return Err(ParseError {
                kind: ParseErrorKind::BadLimitDirection,
                span: span.start..close.span.end,
                hint: None,
            });
        }
        let head = match name.as_str() {
            "diff" => {
                if args.len() == 2 {
                    // The default order 1; its span is never an error span (an `Int` is not a
                    // relation).
                    self.charge(1, close.span.clone())?;
                    args.push((build::int(1), close.span.clone()));
                }
                Head::Diff
            }
            "int" => Head::Integral,
            "lim" => Head::Limit,
            "sum" => Head::Sum,
            "prod" => Head::Product,
            "taylor" => Head::Taylor,
            // A typed one-argument `transpose(A)` is the postfix transpose's own head; the
            // arity was checked above (`transpose` takes exactly one argument).
            TRANSPOSE_FUNCTION => Head::Transpose,
            _ if is_builtin_function(&name) => Head::Fn(Name::new(&name)),
            _ => Head::Call(Name::new(&name)),
        };
        self.build(head, args)
    }

    /// Parses one simple argument without parentheses after a built-in name at `span`
    /// A number literal or a name that is not itself a function. A `-` or a token
    /// that cannot be an argument is an error, and so is a factor following the argument —
    /// except another function name, which the product loop picks up as the next factor.
    fn simple_call(&mut self, span: Range<usize>, name: &str) -> Result<Expr, ParseError> {
        let Some(tok) = self.peek().cloned() else {
            return Err(missing_argument(&span));
        };
        let arg_span = tok.span.clone();
        let arg = match tok.kind {
            TokenKind::Int(n) => {
                self.bump();
                Expr::Int(n)
            }
            TokenKind::Decimal(d) => {
                self.bump();
                Expr::Decimal(d)
            }
            TokenKind::Name(raw) => {
                self.check_unimplemented(&raw, &tok.span)?;
                let arg_name = normalize_name(raw);
                if self.is_function(&arg_name, self.peek_kind_at(self.pos + 1)) {
                    return Err(missing_argument(&span));
                }
                self.bump();
                Expr::Sym(Name::new(arg_name))
            }
            TokenKind::Minus => {
                // The intended reading is `f(-…)`; scan the factor after the `-` for the
                // hint without consuming anything.
                let hint = self
                    .factor_end(self.pos + 1)
                    .and_then(|end| self.text(tok.span.start..end))
                    .zip(self.text(span.clone()))
                    .map(|(arg, f)| Hint::Write(format!("{f}({arg})")));
                return Err(ParseError {
                    kind: ParseErrorKind::AmbiguousArgument,
                    span: span.start..tok.span.end,
                    hint,
                });
            }
            _ => return Err(missing_argument(&span)),
        };
        self.charge(1, arg_span.clone())?;
        if !builtin_accepts(name, 1) {
            return Err(ParseError {
                kind: ParseErrorKind::ArgumentCount {
                    name: name.to_string(),
                    found: 1,
                },
                span: span.start..tok.span.end,
                hint: None,
            });
        }
        if let Some(next) = self.peek()
            && self.ambiguous_after_simple_arg(next)
        {
            let hint = self
                .log_base_hint(&span, &arg_span, next)
                .or_else(|| self.ambiguous_hint(&span, &arg_span, next));
            return Err(ParseError {
                kind: ParseErrorKind::AmbiguousArgument,
                span: span.start..next.span.end,
                hint,
            });
        }
        // A simple `transpose A` is the postfix transpose's own head, like `transpose(A)`.
        let head = if name == TRANSPOSE_FUNCTION {
            Head::Transpose
        } else {
            Head::Fn(Name::new(name))
        };
        self.build(head, vec![(arg, arg_span)])
    }

    /// Whether the token `next` right after a simple call's argument makes that argument
    /// ambiguous: a number, `(`, `^` or a non-function name follows it, so the input reads
    /// either with everything up to the end of the next factor inside the parentheses or
    /// with the simple argument and the rest as a following factor. A reserved unimplemented
    /// name is not one: `name_operand` refuses it on its own token when the product loop
    /// reaches it, not here.
    fn ambiguous_after_simple_arg(&self, next: &Token) -> bool {
        match &next.kind {
            TokenKind::Int(_) | TokenKind::Decimal(_) | TokenKind::LParen | TokenKind::Caret => {
                true
            }
            TokenKind::Name(raw) if is_unimplemented_function(raw) => false,
            TokenKind::Name(raw) => {
                // Normalized like the argument parse, so a following function alias
                // (`conjugate`) is a function here, not an ambiguous factor.
                let after = normalize_name(raw.as_str());
                !self.is_function(&after, self.peek_kind_at(self.pos + 1))
            }
            _ => false,
        }
    }

    /// The hint for an input that reads as `log10(u)` or `log2(u)`: in character mode the run
    /// splits into `log` and the number `10`/`2`, which [`Self::simple_call`] takes as the
    /// simple argument, and the `(` after it makes that argument ambiguous. The intended call
    /// is `log(u, 10)`/`log(u, 2)` with `u` as typed between the parentheses. `span` is the
    /// `log` token's and `arg_span` the number's — they must touch, so `log 10(u)` keeps the
    /// ambiguous-argument hint — and `next` is the `(`. `None` for any other shape.
    fn log_base_hint(
        &self,
        span: &Range<usize>,
        arg_span: &Range<usize>,
        next: &Token,
    ) -> Option<Hint> {
        if next.kind != TokenKind::LParen
            || arg_span.start != span.end
            || self.text(span.clone())? != "log"
        {
            return None;
        }
        let base = match self.text(arg_span.clone())? {
            "10" => "10",
            "2" => "2",
            _ => return None,
        };
        // The typed text between the `(` and its matching `)`.
        let mut depth = 0usize;
        for tok in &self.tokens[self.pos..] {
            match tok.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        let inner = self.text(next.span.end..tok.span.start)?;
                        return (!inner.is_empty())
                            .then(|| Hint::Write(format!("log({inner}, {base})")));
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The hint for an `AmbiguousArgument` error after the simple argument `arg_span` of the
    /// function at `span`: `next` is the token at the cursor that makes the argument
    /// ambiguous. The two readings either put everything from the argument to the end of the
    /// next factor (or of the exponent after `^`) into the parentheses, or keep the simple
    /// argument and continue with the rest as a factor or exponent. `None` when the needed
    /// input slices are unavailable.
    fn ambiguous_hint(
        &self,
        span: &Range<usize>,
        arg_span: &Range<usize>,
        next: &Token,
    ) -> Option<Hint> {
        let f = self.text(span.clone())?;
        let a = self.text(arg_span.clone())?;
        if next.kind == TokenKind::Caret {
            // A `²`/`³` lexes as a `Caret` whose span text is the superscript char itself,
            // so the hint keeps it verbatim: `sin x²` → `sin(x²)` or `sin(x)²`.
            if let Some(sup) = self.text(next.span.clone())
                && (sup == "²" || sup == "³")
            {
                return Some(Hint::WriteEither(
                    format!("{f}({a}{sup})"),
                    format!("{f}({a}){sup}"),
                ));
            }
            // `sin x^2`: scan the factor after the `^`.
            let end = self.factor_end(self.pos + 1)?;
            let exp = self.text(next.span.end..end)?;
            let whole = self.text(arg_span.start..end)?;
            Some(Hint::WriteEither(
                format!("{f}({whole})"),
                format!("{f}({a})^{exp}"),
            ))
        } else {
            // `sin 2x`: scan the factor that follows the argument.
            let end = self.factor_end(self.pos)?;
            let rest = self.text(next.span.start..end)?;
            let whole = self.text(arg_span.start..end)?;
            Some(Hint::WriteEither(
                format!("{f}({whole})"),
                format!("{f}({a})·{rest}"),
            ))
        }
    }

    /// The hint for an `UnknownEntry` error: the range of entries that do exist, or
    /// `NoEntries` when there are none.
    fn entry_hint(&self) -> Hint {
        match self.entries.entry_range() {
            Some((first, last)) => Hint::EntryRange { first, last },
            None => Hint::NoEntries,
        }
    }

    /// Parses `[item, …]` after the `[`: a matrix when every item is a non-empty vector of one
    /// length (the rows) and no cell is a relation, else a vector of the items as they are,
    /// which may be conditions or vectors. `[]` and `[ ]` are the empty list, a vector with no
    /// items.
    fn bracket_list(&mut self) -> Result<Expr, ParseError> {
        self.bump();
        // `[]` and `[ ]`: the empty list — a vector with no items, never a matrix.
        if self.peek_kind() == Some(&TokenKind::RBracket) {
            self.bump();
            return self.build(Head::Vector, Vec::new());
        }
        let items = self.separated_list(Self::condition, TokenKind::Comma)?;
        self.expect(TokenKind::RBracket)?;
        let head = if are_matrix_rows(items.iter().map(|(row, _)| row)) {
            Head::Matrix
        } else {
            Head::Vector
        };
        self.build(head, items)
    }
}

/// A `MissingArgument` error spanning the function name.
fn missing_argument(span: &Range<usize>) -> ParseError {
    ParseError {
        kind: ParseErrorKind::MissingArgument,
        span: span.clone(),
        hint: None,
    }
}

/// An `UnexpectedToken` error spanning `span`.
fn unexpected_token(span: Range<usize>) -> ParseError {
    ParseError {
        kind: ParseErrorKind::UnexpectedToken,
        span,
        hint: None,
    }
}

/// Whether a token can start an implicit factor (M1): a number, a name, `(`, `[` or `#n`. The
/// previous token always ends an operand (number, name, `)`, `]`, `!`, `!!` or `` ` ``),
/// because `product` only gets here after a complete factor.
fn starts_operand(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Int(_)
            | TokenKind::Decimal(_)
            | TokenKind::Name(_)
            | TokenKind::LParen
            | TokenKind::LBracket
            | TokenKind::EntryRef(_)
    )
}

/// The number of expressions in `expr`, leaves included, counted with an explicit stack so
/// that a deep tree cannot overflow it here either. It charges an entry-reference copy to
/// the node budget before the copy is made.
fn node_count(expr: &Expr) -> usize {
    let mut count = 0;
    let mut stack = vec![expr];
    while let Some(e) = stack.pop() {
        count += 1;
        if let Expr::Node(_, children) = e {
            stack.extend(children.iter());
        }
    }
    count
}

/// In character mode, replaces every `Name` token by one token per part of
/// [`split_character_mode`]. A part's span is its range shifted by the original token's
/// span start, so spans index the original input; only the first part keeps the original token's
/// `space_before`. Two readings happen only directly before `(`:
///
/// - a built-in function that is also a Greek name outside the character-mode set (`chi`, see
///   [`is_non_character_mode_greek`]) stays one name, so the parser reads `chi(1, 2, 3)` as the
///   call, exactly as in word mode; anywhere else `chi` splits into the letters c·h·i
///   (`2chi` = 2·c·h·i);
/// - a run ending in a before-`(` spelling ([`PAREN_FUNCTION_SPELLINGS`]: `sen`, `tg`, `ctg`,
///   `determinant`, `inverse`) splits, directly before `(`, into the parts of the run before
///   the spelling and one token carrying the name it stands for over the spelling's bytes, so
///   `xtg(x)` reads `x·tan(x)` and `inverse(M)` reaches the parser whole; a user-defined
///   spelling or run keeps its meaning, and anywhere but before `(` the run splits as any
///   other (`tg` = `t·g`).
pub(crate) fn split_name_tokens(tokens: Vec<Token>, user: &UserNames) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut tokens = tokens.into_iter().peekable();
    while let Some(tok) = tokens.next() {
        let before_paren = matches!(
            tokens.peek().map(|next| &next.kind),
            Some(TokenKind::LParen)
        );
        match &tok.kind {
            TokenKind::Name(word) => {
                if before_paren && is_builtin_function(word) && is_non_character_mode_greek(word) {
                    out.push(tok);
                } else if before_paren
                    && let Some((spelling, canonical)) = spelling_at_end(word, user)
                {
                    // The run before the spelling splits as usual; the spelling itself becomes
                    // one token with the name it stands for, spanning the spelling's bytes.
                    let prefix_len = word.len() - spelling.len();
                    let prefix = &word[..prefix_len];
                    let ranges = split_character_mode(prefix, user);
                    let spaced = ranges.is_empty() && tok.space_before;
                    push_name_parts(&mut out, &tok, prefix, &ranges);
                    out.push(Token {
                        kind: TokenKind::Name(canonical.to_string()),
                        span: (tok.span.start + prefix_len)..tok.span.end,
                        space_before: spaced,
                    });
                } else {
                    let ranges = split_character_mode(word, user);
                    push_name_parts(&mut out, &tok, word, &ranges);
                }
            }
            _ => out.push(tok),
        }
    }
    out
}

/// Pushes one token per part of `ranges` — byte ranges of `word` — each spanning its range
/// shifted by `tok`'s span start, so spans index the original input; only the first part
/// keeps `tok`'s `space_before`.
fn push_name_parts(out: &mut Vec<Token>, tok: &Token, word: &str, ranges: &[Range<usize>]) {
    for (i, range) in ranges.iter().enumerate() {
        let part = &word[range.clone()];
        out.push(Token {
            kind: part_kind(part),
            span: (tok.span.start + range.start)..(tok.span.start + range.end),
            space_before: i == 0 && tok.space_before,
        });
    }
}

/// The before-`(` spelling ([`PAREN_FUNCTION_SPELLINGS`]) at the end of the name run `word`
/// and the name it stands for, or `None` when the run ends with none. The
/// longest spelling wins, so `ctg` is `cot`, not `c` + `tan`. A spelling the user defined,
/// or a run that is itself a user-defined name, keeps its meaning: a user definition wins
/// over the spelling.
fn spelling_at_end(word: &str, user: &UserNames) -> Option<(&'static str, &'static str)> {
    PAREN_FUNCTION_SPELLINGS
        .iter()
        .filter(|(spelling, _)| word.ends_with(*spelling))
        .max_by_key(|(spelling, _)| spelling.len())
        .filter(|(spelling, _)| user.get(spelling).is_none() && user.get(word).is_none())
        .copied()
}

/// In word mode, replaces a name token that is exactly a before-`(` spelling
/// ([`PAREN_FUNCTION_SPELLINGS`]) and directly precedes `(` — with or without a space — by
/// one token carrying the name it stands for, so `tg(x)` and `tg (x)` read `tan(x)`.
/// A user-defined name keeps its meaning, and anywhere but before `(` the name stays as
/// typed. In character mode the same reading happens in [`split_name_tokens`].
fn spell_name_tokens(tokens: Vec<Token>, user: &UserNames) -> Vec<Token> {
    // No name is a before-`(` spelling: nothing to rewrite, so the tokens stay as they are.
    if !tokens.iter().any(
        |tok| matches!(&tok.kind, TokenKind::Name(word) if paren_function_spelling(word).is_some()),
    ) {
        return tokens;
    }
    let mut out = Vec::with_capacity(tokens.len());
    let mut tokens = tokens.into_iter().peekable();
    while let Some(tok) = tokens.next() {
        let before_paren = matches!(
            tokens.peek().map(|next| &next.kind),
            Some(TokenKind::LParen)
        );
        match &tok.kind {
            TokenKind::Name(word) => {
                let canonical = if before_paren && user.get(word).is_none() {
                    paren_function_spelling(word)
                } else {
                    None
                };
                match canonical {
                    Some(canonical) => out.push(Token {
                        kind: TokenKind::Name(canonical.to_string()),
                        span: tok.span,
                        space_before: tok.space_before,
                    }),
                    None => out.push(tok),
                }
            }
            _ => out.push(tok),
        }
    }
    out
}

/// The token kind for one part of a split name: an all-ASCII-digit part is an integer literal
/// (`x2` = `x·2`), anything else — a function name included — stays a name.
fn part_kind(part: &str) -> TokenKind {
    if part.bytes().all(|b| b.is_ascii_digit())
        && let Ok(n) = part.parse::<BigInt>()
    {
        TokenKind::Int(n)
    } else {
        TokenKind::Name(part.to_string())
    }
}

/// The `Head` of a relation operator token, if `kind` is one.
fn relop_head(kind: &TokenKind) -> Option<Head> {
    match kind {
        TokenKind::Eq => Some(Head::Eq),
        TokenKind::Ne => Some(Head::Ne),
        TokenKind::Lt => Some(Head::Lt),
        TokenKind::Le => Some(Head::Le),
        TokenKind::Gt => Some(Head::Gt),
        TokenKind::Ge => Some(Head::Ge),
        _ => None,
    }
}

/// A `ChainedRelation` error spanning `span`, the offending relop token.
fn chained_relation(span: Range<usize>) -> ParseError {
    ParseError {
        kind: ParseErrorKind::ChainedRelation,
        span,
        hint: None,
    }
}
