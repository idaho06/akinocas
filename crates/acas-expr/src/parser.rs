//! Parser: input text → expression tree in normal form (input-syntax.md §4–§7).
//!
//! So far: numbers, names, parentheses, precedence levels 2–7 of input-syntax.md §6, implicit
//! multiplication in normal and tight mode (M1–M3, level 4b), character mode (N1–N7), function
//! application (F1–F5), definitions with `:=` (S3), vectors and matrices (S1), and entry
//! references `#n` (S4). [`parse_canonical_text`] parses in the fixed canonical context (C2).

use crate::ast::{Expr, Head, Name, build};
use crate::error::{Hint, ParseError, ParseErrorKind};
use crate::lexer::{Token, TokenKind, lex};
use crate::names::{
    LIMIT_DIRECTIONS, UserName, UserNames, builtin_accepts, greek_letter_name, is_builtin_function,
    split_character_mode,
};
use crate::relation::is_relation;
use num_bigint::BigInt;
use std::collections::BTreeMap;
use std::ops::Range;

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
    /// The names the session's definitions introduce (known names in character mode, N2).
    pub user_names: UserNames,
    /// The session's entries, for `#n` references (S4).
    pub entries: Entries,
}

/// The expressions of the session's entries by entry number (1-based), for `#n` references
/// (S4). A reference is replaced by a copy of the entry's expression at parse time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entries(BTreeMap<usize, Expr>);

impl Entries {
    /// No entries.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the expression of entry `number`.
    pub fn insert(&mut self, number: usize, expr: Expr) {
        self.0.insert(number, expr);
    }

    /// The expression of entry `number`, if there is one.
    pub fn get(&self, number: usize) -> Option<&Expr> {
        self.0.get(&number)
    }

    /// The smallest and largest entry numbers present, if there are any (for the
    /// `UnknownEntry` hint, S4).
    pub(crate) fn first_last(&self) -> Option<(usize, usize)> {
        Some((*self.0.keys().next()?, *self.0.keys().next_back()?))
    }
}

/// The deepest nesting the parser accepts; deeper input is `TooDeep` (E3). It protects the stack:
/// one level costs about 2–4 KiB in release and 8–16 KiB in debug builds, so 100 levels fit a
/// 2 MiB test thread and leave room on Windows' 1 MiB main thread.
pub const MAX_DEPTH: usize = 100;

/// What the author line asked for (R1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// An ordinary entry: an expression, relation or definition.
    Expr(Expr),
    /// `expr =` with nothing after the `=`: store `expr = Simplify(expr)` (R1). `expr` is not a
    /// relation or a definition.
    Guess(Expr),
}

/// Parses an author-line input (R1): like [`parse`], but a trailing `=` with nothing after it
/// gives [`Input::Guess`] of the expression before it. A trailing `=` after a relation is
/// `ChainedRelation` and after a definition `UnexpectedEnd`, both as in [`parse`].
pub fn parse_input(input: &str, ctx: &ParseContext) -> Result<Input, ParseError> {
    let tokens = lex(input)?;
    let trailing_eq = match tokens.last() {
        Some(tok) if tok.kind == TokenKind::Eq => tok.span.clone(),
        _ => return parse(input, ctx).map(Input::Expr),
    };
    if tokens.iter().any(|tok| tok.kind == TokenKind::Define) {
        return parse(input, ctx).map(Input::Expr);
    }
    let before = &input[..trailing_eq.start];
    match parse(before, ctx) {
        Ok(expr) if is_relation(&expr) => Err(ParseError {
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
/// mode every `Name` token is first split into its parts (N2–N4) — except on the left side of a
/// definition, which is read in word mode (N7, see [`parse_definition`]).
pub fn parse(input: &str, ctx: &ParseContext) -> Result<Expr, ParseError> {
    parse_inner(input, ctx, false)
}

/// Parses `input` in the fixed canonical context (C2): word mode, no implicit multiplication
/// (juxtaposition is `UnexpectedToken`), every `name(` an application — a built-in function with
/// its normal argument checks, otherwise a user function call of any arity — and no user names
/// or entries.
pub(crate) fn parse_canonical_text(input: &str) -> Result<Expr, ParseError> {
    let ctx = ParseContext {
        input_mode: InputMode::Word,
        ..Default::default()
    };
    parse_inner(input, &ctx, true)
}

/// The body of [`parse`]; `canonical` switches on the fixed canonical context (C2).
fn parse_inner(input: &str, ctx: &ParseContext, canonical: bool) -> Result<Expr, ParseError> {
    let tokens = lex(input)?;
    let tight = ctx.implicit_mul == ImplicitMul::Tight;
    // A `:=` switches to definition parsing (S3); without one the tokens are read as a plain
    // expression.
    if let Some((d, define)) = tokens
        .iter()
        .enumerate()
        .find(|(_, tok)| tok.kind == TokenKind::Define)
    {
        return parse_definition(&tokens, d, define, input, ctx, canonical);
    }
    let tokens = match ctx.input_mode {
        InputMode::Character if !canonical => split_name_tokens(&tokens, &ctx.user_names),
        _ => tokens,
    };
    let mut parser = Parser::from_tokens(
        tokens,
        input,
        tight,
        ctx.user_names.clone(),
        &ctx.entries,
        canonical,
    );
    let expr = parse_relation(&mut parser)?;
    distribute(expr, input.len())
}

/// Parses a full `relation` from `parser` and rejects any leftover token (top := relation EOF).
fn parse_relation(parser: &mut Parser<'_>) -> Result<Expr, ParseError> {
    let expr = parser.relation()?;
    if let Some(tok) = parser.peek() {
        return Err(ParseError {
            kind: ParseErrorKind::UnexpectedToken,
            span: tok.span.clone(),
            hint: None,
        });
    }
    Ok(expr)
}

/// Applies equation arithmetic to a parsed expression (R2–R4); a relation error spans the whole
/// input.
fn distribute(expr: Expr, input_len: usize) -> Result<Expr, ParseError> {
    crate::relation::distribute_relations(expr).map_err(|kind| ParseError {
        kind,
        span: 0..input_len,
        hint: None,
    })
}

/// Parses a definition (S3): `tokens[d]` is the first `:=`. The left side `tokens[..d]` is read
/// in word mode (N7) and must be a name or `f(parameters)`; the right side `tokens[d+1..]` is
/// parsed as a full `relation` with the defined name and the parameters added to the known
/// names, so they are read whole in character mode.
fn parse_definition(
    tokens: &[Token],
    d: usize,
    define: &Token,
    input: &str,
    ctx: &ParseContext,
    canonical: bool,
) -> Result<Expr, ParseError> {
    // `:=` must sit at the top level: not inside brackets.
    let mut depth: i64 = 0;
    for tok in tokens.iter().take(d) {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth -= 1,
            _ => {}
        }
    }
    if depth != 0 {
        return Err(ParseError {
            kind: ParseErrorKind::DefineNotTopLevel,
            span: define.span.clone(),
            hint: Some(Hint::DefinitionAlone),
        });
    }
    // Only one `:=` per input; a second one is not at the top level either.
    if let Some(second) = tokens
        .iter()
        .skip(d + 1)
        .find(|tok| tok.kind == TokenKind::Define)
    {
        return Err(ParseError {
            kind: ParseErrorKind::DefineNotTopLevel,
            span: second.span.clone(),
            hint: Some(Hint::DefinitionAlone),
        });
    }
    let lhs: Vec<&Token> = tokens.iter().take(d).collect();
    let def_target = definition_target(&lhs, define)?;
    let (name, params) = check_target_names(&def_target)?;
    // The right side knows the defined name and the parameters.
    let mut names = ctx.user_names.clone();
    let kind = if params.is_empty() {
        UserName::Variable
    } else {
        UserName::Function {
            arity: params.len(),
        }
    };
    names.define(name.clone(), kind);
    for param in &params {
        names.define(param.clone(), UserName::Variable);
    }
    let rhs: Vec<Token> = tokens.iter().skip(d + 1).cloned().collect();
    let rhs = match ctx.input_mode {
        InputMode::Character if !canonical => split_name_tokens(&rhs, &names),
        _ => rhs,
    };
    let mut parser = Parser::from_tokens(
        rhs,
        input,
        ctx.implicit_mul == ImplicitMul::Tight,
        names,
        &ctx.entries,
        canonical,
    );
    let rhs = parse_relation(&mut parser)?;
    let target = if params.is_empty() {
        Expr::Sym(Name::new(name))
    } else {
        build::call(
            &name,
            params
                .into_iter()
                .map(|p| Expr::Sym(Name::new(p)))
                .collect(),
        )
    };
    distribute(build::define(target, rhs), input.len())
}

/// The left side of `:=` with its names as lexed, before they are normalized and checked (S3).
struct DefinitionTarget {
    /// The defined name (a Greek letter not yet stored by its name).
    name: String,
    /// Span of the defined name's token.
    name_span: Range<usize>,
    /// The parameter names with their token spans, in order.
    params: Vec<(String, Range<usize>)>,
}

/// Checks the shape of the left side of `:=` (S3): exactly `Name` or `Name ( Name {, Name} )`,
/// read in word mode (N7) — the tokens are never split. An empty left side spans the `:=` itself,
/// any other bad shape the whole left side.
fn definition_target(lhs: &[&Token], define: &Token) -> Result<DefinitionTarget, ParseError> {
    let Some(target) = target_shape(lhs) else {
        let span = match (lhs.first(), lhs.last()) {
            (Some(first), Some(last)) => first.span.start..last.span.end,
            _ => define.span.clone(),
        };
        return Err(ParseError {
            kind: ParseErrorKind::BadDefinitionTarget,
            span,
            hint: None,
        });
    };
    Ok(target)
}

/// The `Name` or `Name ( Name {, Name} )` shape of the left side of `:=`, or `None` if the
/// tokens have any other shape (at least one parameter, so `f()` is not a definition target).
fn target_shape(lhs: &[&Token]) -> Option<DefinitionTarget> {
    let name_tok = lhs.first()?;
    let TokenKind::Name(name) = &name_tok.kind else {
        return None;
    };
    if lhs.len() == 1 {
        return Some(DefinitionTarget {
            name: name.clone(),
            name_span: name_tok.span.clone(),
            params: Vec::new(),
        });
    }
    if lhs.get(1)?.kind != TokenKind::LParen || lhs.last()?.kind != TokenKind::RParen {
        return None;
    }
    let middle = lhs.get(2..lhs.len().saturating_sub(1))?;
    if middle.is_empty() || middle.len() % 2 == 0 {
        return None;
    }
    let mut params = Vec::new();
    for (i, tok) in middle.iter().enumerate() {
        if i % 2 == 0 {
            let TokenKind::Name(param) = &tok.kind else {
                return None;
            };
            params.push((param.clone(), tok.span.clone()));
        } else if tok.kind != TokenKind::Comma {
            return None;
        }
    }
    Some(DefinitionTarget {
        name: name.clone(),
        name_span: name_tok.span.clone(),
        params,
    })
}

/// Normalizes the left-side names (N6a: a Greek letter is stored by its name) and checks them
/// left to right (S3): a reserved name gives `ReservedName`, a parameter equal to an earlier
/// parameter `DuplicateParameter`.
fn check_target_names(target: &DefinitionTarget) -> Result<(String, Vec<String>), ParseError> {
    let name = normalize_name(&target.name);
    check_reserved(&name, &target.name_span)?;
    let mut params: Vec<String> = Vec::with_capacity(target.params.len());
    for (raw, span) in &target.params {
        let param = normalize_name(raw);
        check_reserved(&param, span)?;
        if params.contains(&param) {
            return Err(ParseError {
                kind: ParseErrorKind::DuplicateParameter,
                span: span.clone(),
                hint: None,
            });
        }
        params.push(param);
    }
    Ok((name, params))
}

/// `name` with a single Greek letter replaced by its name (N6a): `α` → `alpha`.
fn normalize_name(name: &str) -> String {
    match greek_letter_name(name) {
        Some(letter) => letter.to_string(),
        None => name.to_string(),
    }
}

/// A built-in function or a reserved constant (`pi`, `e`, `inf`) may not be defined or used as
/// a parameter (S3): `ReservedName` spanning that name's token.
fn check_reserved(name: &str, span: &Range<usize>) -> Result<(), ParseError> {
    if is_builtin_function(name) || matches!(name, "pi" | "e" | "inf") {
        return Err(ParseError {
            kind: ParseErrorKind::ReservedName,
            span: span.clone(),
            hint: None,
        });
    }
    Ok(())
}

/// A recursive-descent parser over the token stream (input-syntax.md §6).
struct Parser<'a> {
    /// The tokens of the input.
    tokens: Vec<Token>,
    /// Index of the next unconsumed token.
    pos: usize,
    /// The whole input text; token spans are byte offsets into it (also on the right side of a
    /// `:=`, whose token list is a sub-list but keeps the original spans).
    input: &'a str,
    /// Byte length of the input, for `UnexpectedEnd` spans.
    end: usize,
    /// The current nesting depth (E3); [`MAX_DEPTH`] is the limit.
    depth: usize,
    /// Tight mode: implicit multiplication binds tighter than `*` and `/` (level 4b).
    tight: bool,
    /// The session's user-defined names (N2, F1): which names are user functions.
    user_names: UserNames,
    /// The session's entries, for `#n` references (S4).
    entries: &'a Entries,
    /// The fixed canonical context (C2): no implicit multiplication, every `name(` an
    /// application, built-ins only with parentheses.
    canonical: bool,
}

impl<'a> Parser<'a> {
    /// Builds a parser over an already prepared token list: `input` is the whole input text
    /// (its length gives the `UnexpectedEnd` spans and its slices the hints; token spans index
    /// it), `tight` the implicit-multiplication mode and `user_names` the known user-defined
    /// names (N2, F1), `entries` the targets of `#n` (S4), `canonical` the fixed canonical
    /// context (C2). Splitting `Name` tokens in character mode happens before, in
    /// [`split_name_tokens`].
    fn from_tokens(
        tokens: Vec<Token>,
        input: &'a str,
        tight: bool,
        user_names: UserNames,
        entries: &'a Entries,
        canonical: bool,
    ) -> Self {
        Self {
            tokens,
            pos: 0,
            input,
            end: input.len(),
            depth: 0,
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
        ParseError {
            kind: ParseErrorKind::UnexpectedEnd,
            span: self.end..self.end,
            hint: None,
        }
    }

    /// The input text in `range`, or `None` when the range is out of bounds (a hint then falls
    /// back to `None`).
    fn text(&self, range: Range<usize>) -> Option<&str> {
        self.input.get(range)
    }

    /// Scans, without consuming anything, the end byte of the factor starting at token index
    /// `i` (for the F2/F2a hints): one primary — a number, a name, `#n`, or a balanced
    /// `( … )` / `[ … ]` — followed by any `!` tokens. `None` when token `i` cannot start a
    /// primary.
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
            if tok.kind != TokenKind::Bang {
                break;
            }
            end = tok.span.end;
            i += 1;
        }
        Some(end)
    }

    /// Enters one nesting level (E3), returning `TooDeep` spanning `span` when the input would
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

    /// Parses `f` at one deeper nesting level (E3): the level is entered before `f` runs —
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

    /// relation := sum [relop sum] — a second relop after the right side is `ChainedRelation`.
    fn relation(&mut self) -> Result<Expr, ParseError> {
        let lhs = self.sum()?;
        let Some(tok) = self.peek().cloned() else {
            return Ok(lhs);
        };
        let Some(head) = relop_head(&tok.kind) else {
            return Ok(lhs);
        };
        self.bump();
        let rhs = self.sum()?;
        if let Some(next) = self.peek()
            && relop_head(&next.kind).is_some()
        {
            return Err(ParseError {
                kind: ParseErrorKind::ChainedRelation,
                span: next.span.clone(),
                hint: None,
            });
        }
        Ok(build::node(head, vec![lhs, rhs]))
    }

    /// sum := product (('+' | '-') product)* — flat `Add`, `-` terms wrapped in `Neg`.
    fn sum(&mut self) -> Result<Expr, ParseError> {
        let mut terms = Vec::new();
        push_flat(&mut terms, &Head::Add, self.product()?);
        loop {
            match self.peek_kind().cloned() {
                Some(TokenKind::Plus) => {
                    self.bump();
                    push_flat(&mut terms, &Head::Add, self.product()?);
                }
                Some(TokenKind::Minus) => {
                    self.bump();
                    let term = build::neg(self.product()?);
                    push_flat(&mut terms, &Head::Add, term);
                }
                _ => break,
            }
        }
        Ok(flat_node(Head::Add, terms))
    }

    /// product := factor (('*' | '/') factor | power)* — flat `Mul`; `/` divides the product so
    /// far. In normal mode a factor written directly after another one is an implicit
    /// multiplication (M1–M3) with the same precedence as `*`; in tight mode `factor` has
    /// already taken it.
    fn product(&mut self) -> Result<Expr, ParseError> {
        let mut factors = Vec::new();
        push_flat(&mut factors, &Head::Mul, self.factor()?);
        loop {
            match self.peek_kind().cloned() {
                Some(TokenKind::Star) => {
                    self.bump();
                    push_flat(&mut factors, &Head::Mul, self.factor()?);
                }
                Some(kind) if starts_operand(&kind) => {
                    // C2: canonical text has an explicit `*` everywhere; a juxtaposed factor is
                    // an `UnexpectedToken` at that token.
                    if self.canonical {
                        return Err(match self.peek() {
                            Some(tok) => ParseError {
                                kind: ParseErrorKind::UnexpectedToken,
                                span: tok.span.clone(),
                                hint: None,
                            },
                            None => self.end_error(),
                        });
                    }
                    push_flat(&mut factors, &Head::Mul, self.power()?);
                }
                Some(TokenKind::Slash) => {
                    self.bump();
                    let rhs = self.factor()?;
                    let lhs = flat_node(Head::Mul, std::mem::take(&mut factors));
                    factors.push(build::div(lhs, rhs));
                }
                _ => break,
            }
        }
        Ok(flat_node(Head::Mul, factors))
    }

    /// factor := unary, or in tight mode unary power* — the run of implicit factors that
    /// follows is grouped into one product before `*` and `/` see it (`1/2x` = 1/(2x)).
    fn factor(&mut self) -> Result<Expr, ParseError> {
        let first = self.unary()?;
        if !self.tight {
            return Ok(first);
        }
        let mut factors = Vec::new();
        push_flat(&mut factors, &Head::Mul, first);
        while self.peek_kind().is_some_and(starts_operand) {
            push_flat(&mut factors, &Head::Mul, self.power()?);
        }
        Ok(flat_node(Head::Mul, factors))
    }

    /// unary := '-' unary | '+' unary | power — prefix `+` is dropped. A prefix sign adds a
    /// nesting level (E3) for its operand.
    fn unary(&mut self) -> Result<Expr, ParseError> {
        let Some(tok) = self.peek().cloned() else {
            return self.power();
        };
        match tok.kind {
            TokenKind::Minus => {
                self.bump();
                let inner = self.nested(tok.span, |p| p.unary())?;
                Ok(build::neg(inner))
            }
            TokenKind::Plus => {
                self.bump();
                self.nested(tok.span, |p| p.unary())
            }
            _ => self.power(),
        }
    }

    /// power := postfix ['^' unary] — right-associative, exponent may start with '-'. The
    /// operand of `^` adds a nesting level (E3).
    fn power(&mut self) -> Result<Expr, ParseError> {
        let base = self.postfix()?;
        let Some(tok) = self.peek().cloned() else {
            return Ok(base);
        };
        if tok.kind != TokenKind::Caret {
            return Ok(base);
        }
        self.bump();
        let exponent = self.nested(tok.span, |p| p.unary())?;
        Ok(build::pow(base, exponent))
    }

    /// postfix := primary ('!')* — each '!' wraps `Factorial`. Every consumed '!' adds a
    /// nesting level (E3) that stays counted until the loop ends.
    fn postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.primary()?;
        let mut entered = 0;
        while let Some(tok) = self.peek().cloned() {
            if tok.kind != TokenKind::Bang {
                break;
            }
            if let Err(e) = self.enter(tok.span) {
                self.depth -= entered;
                return Err(e);
            }
            entered += 1;
            self.bump();
            expr = build::fact(expr);
        }
        self.depth -= entered;
        Ok(expr)
    }

    /// primary := Int | Decimal | Name | '#n' | '(' relation ')' | '[' sum {',' sum} ']'. A `Name` goes through
    /// [`Parser::name_operand`]: a function application or a plain `Sym`.
    fn primary(&mut self) -> Result<Expr, ParseError> {
        let Some(tok) = self.peek().cloned() else {
            return Err(self.end_error());
        };
        match tok.kind {
            TokenKind::Int(n) => {
                self.bump();
                Ok(Expr::Int(n))
            }
            TokenKind::Decimal(d) => {
                self.bump();
                Ok(Expr::Decimal(d))
            }
            TokenKind::Name(name) => {
                self.bump();
                self.name_operand(tok.span, name)
            }
            TokenKind::LParen => {
                let span = tok.span.clone();
                self.bump();
                // A `(` adds a nesting level (E3) covering the parenthesized relation.
                self.nested(span, |p| {
                    let inner = p.relation()?;
                    p.expect_rparen()?;
                    Ok(inner)
                })
            }
            TokenKind::LBracket => {
                let start = tok.span.start;
                // A `[` adds a nesting level (E3) covering the bracket list.
                self.nested(tok.span, |p| p.bracket_list(start))
            }
            TokenKind::EntryRef(n) => {
                self.bump();
                // S4: a copy of the entry's expression, like a parenthesised expression.
                self.entries.get(n).cloned().ok_or(ParseError {
                    kind: ParseErrorKind::UnknownEntry(n),
                    span: tok.span,
                    hint: Some(self.entry_hint()),
                })
            }
            _ => Err(ParseError {
                kind: ParseErrorKind::UnexpectedToken,
                span: tok.span,
                hint: None,
            }),
        }
    }

    /// The kind of the token at index `i`, if any.
    fn peek_kind_at(&self, i: usize) -> Option<&TokenKind> {
        self.tokens.get(i).map(|tok| &tok.kind)
    }

    /// Whether `name` is a function when the token after it is `next` (F1): a built-in other
    /// than `gamma` always is (F2 applies without parentheses); `gamma` and a user-defined
    /// function only when `next` is `(`. In the canonical context (C2) only `next == (` makes
    /// a name a function: every `name(` is an application.
    fn is_function(&self, name: &str, next: Option<&TokenKind>) -> bool {
        if self.canonical {
            return matches!(next, Some(TokenKind::LParen));
        }
        if is_builtin_function(name) {
            return name != "gamma" || matches!(next, Some(TokenKind::LParen));
        }
        matches!(self.user_names.get(name), Some(UserName::Function { .. }))
            && matches!(next, Some(TokenKind::LParen))
    }

    /// Handles a consumed `Name` token at `span` (F1, F2, N6a): a Greek letter is stored by its
    /// name; a function name becomes an application — with `(` a parenthesized call, without
    /// one a simple argument — and anything else a plain `Sym`.
    fn name_operand(&mut self, span: Range<usize>, name: String) -> Result<Expr, ParseError> {
        let name = match greek_letter_name(&name) {
            Some(letter) => letter.to_string(),
            None => name,
        };
        let next = self.peek_kind().cloned();
        // C2: in canonical text a built-in function is only an application with parentheses;
        // `gamma` without `(` is the Greek variable, as in ordinary input (F1).
        if self.canonical
            && is_builtin_function(&name)
            && name != "gamma"
            && !matches!(next, Some(TokenKind::LParen))
        {
            return Err(missing_argument(&span));
        }
        if !self.is_function(&name, next.as_ref()) {
            return Ok(Expr::Sym(Name::new(name)));
        }
        if matches!(next, Some(TokenKind::LParen)) {
            self.paren_call(span, name)
        } else {
            self.simple_call(span, &name)
        }
    }

    /// Parses the `(args…)` after a function name at `span` (F1, F3, F4). The `(` of the call
    /// adds a nesting level (E3) covering the whole argument list.
    fn paren_call(&mut self, span: Range<usize>, name: String) -> Result<Expr, ParseError> {
        let Some(open) = self.peek().cloned() else {
            return Err(self.end_error());
        };
        self.bump(); // `(`
        self.nested(open.span, |p| p.call_args(span, name))
    }

    /// Parses the `args…)` of a parenthesized call whose `(` is already consumed (F1, F3, F4):
    /// comma-separated arguments at the `sum` level, the argument count checked, then the node
    /// built.
    fn call_args(&mut self, span: Range<usize>, name: String) -> Result<Expr, ParseError> {
        let mut args = vec![self.sum()?];
        while self.peek_kind() == Some(&TokenKind::Comma) {
            self.bump();
            args.push(self.sum()?);
        }
        let close = match self.peek().cloned() {
            Some(tok) if tok.kind == TokenKind::RParen => {
                self.bump();
                tok
            }
            Some(tok) => {
                return Err(ParseError {
                    kind: ParseErrorKind::UnexpectedToken,
                    span: tok.span,
                    hint: None,
                });
            }
            None => return Err(self.end_error()),
        };
        let accepts = if is_builtin_function(&name) {
            builtin_accepts(&name, args.len())
        } else if self.canonical {
            // C2: every `name(` that is not a built-in is a user function call of any arity.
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
        // F4a: the direction of a one-sided limit is `left` or `right`.
        if name == "lim"
            && let Some(dir) = args.get(3)
            && !matches!(dir, Expr::Sym(d) if LIMIT_DIRECTIONS.contains(&d.as_str()))
        {
            return Err(ParseError {
                kind: ParseErrorKind::BadLimitDirection,
                span: span.start..close.span.end,
                hint: None,
            });
        }
        Ok(build_call(&name, args))
    }

    /// Parses one simple argument without parentheses after a built-in name at `span`
    /// (F2–F2b): a number literal or a name that is not itself a function. A `-` or a token
    /// that cannot be an argument is an error, and so is a factor following the argument —
    /// except another function name (F2b), which the product loop picks up as the next factor.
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
                let arg_name = match greek_letter_name(&raw) {
                    Some(letter) => letter.to_string(),
                    None => raw,
                };
                if self.is_function(&arg_name, self.peek_kind_at(self.pos + 1)) {
                    return Err(missing_argument(&span));
                }
                self.bump();
                Expr::Sym(Name::new(arg_name))
            }
            TokenKind::Minus => {
                // F2a: the intended reading is `f(-…)`; scan the factor after the `-` for the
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
        if let Some(next) = self.peek() {
            let ambiguous = match &next.kind {
                TokenKind::Int(_)
                | TokenKind::Decimal(_)
                | TokenKind::LParen
                | TokenKind::Caret => true,
                TokenKind::Name(raw) => {
                    let after = greek_letter_name(raw).unwrap_or(raw.as_str());
                    !self.is_function(after, self.peek_kind_at(self.pos + 1))
                }
                _ => false,
            };
            if ambiguous {
                let hint = self.ambiguous_hint(&span, &arg_span, next);
                return Err(ParseError {
                    kind: ParseErrorKind::AmbiguousArgument,
                    span: span.start..next.span.end,
                    hint,
                });
            }
        }
        Ok(build::func(name, vec![arg]))
    }

    /// The hint for an `AmbiguousArgument` error after the simple argument `arg_span` of the
    /// function at `span` (F2, F2a): `next` is the token at the cursor that makes the argument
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

    /// The hint for an `UnknownEntry` error (S4): the range of entries that do exist, or
    /// `NoEntries` when there are none.
    fn entry_hint(&self) -> Hint {
        match self.entries.first_last() {
            Some((first, last)) => Hint::EntryRange { first, last },
            None => Hint::NoEntries,
        }
    }

    /// Parses `[item, …]` after the `[` at byte `start` (S1): a vector, or a matrix when every
    /// item is a vector of the same length (the rows). Rows of different lengths, or rows mixed
    /// with plain items, are `BadMatrix` spanning the whole bracket.
    fn bracket_list(&mut self, start: usize) -> Result<Expr, ParseError> {
        self.bump(); // `[`
        let mut items = vec![self.sum()?];
        while self.peek_kind() == Some(&TokenKind::Comma) {
            self.bump();
            items.push(self.sum()?);
        }
        let end = match self.bump() {
            Some(tok) if tok.kind == TokenKind::RBracket => tok.span.end,
            Some(tok) => {
                return Err(ParseError {
                    kind: ParseErrorKind::UnexpectedToken,
                    span: tok.span,
                    hint: None,
                });
            }
            None => return Err(self.end_error()),
        };
        let row_lens: Vec<Option<usize>> = items.iter().map(vector_len).collect();
        if row_lens.iter().all(Option::is_none) {
            return Ok(build::vector(items));
        }
        let first = row_lens.first().copied().flatten();
        if first.is_some() && row_lens.iter().all(|len| *len == first) {
            return Ok(build::node(Head::Matrix, items));
        }
        Err(ParseError {
            kind: ParseErrorKind::BadMatrix,
            span: start..end,
            hint: None,
        })
    }

    /// Consumes the ')' that closes a parenthesized expression.
    fn expect_rparen(&mut self) -> Result<(), ParseError> {
        match self.peek().cloned() {
            Some(tok) if tok.kind == TokenKind::RParen => {
                self.bump();
                Ok(())
            }
            Some(tok) => Err(ParseError {
                kind: ParseErrorKind::UnexpectedToken,
                span: tok.span,
                hint: None,
            }),
            None => Err(self.end_error()),
        }
    }
}

/// A `MissingArgument` error spanning the function name (F2).
fn missing_argument(span: &Range<usize>) -> ParseError {
    ParseError {
        kind: ParseErrorKind::MissingArgument,
        span: span.clone(),
        hint: None,
    }
}

/// Builds the application node for `name(args)` (F1, F4): the calculus functions get their own
/// `Head` (`diff` defaults to order 1), other built-ins `Fn(name)`, user functions `Call(name)`.
fn build_call(name: &str, args: Vec<Expr>) -> Expr {
    match name {
        "diff" => {
            let mut children = args;
            if children.len() == 2 {
                children.push(build::int(1));
            }
            build::node(Head::Diff, children)
        }
        "int" => build::node(Head::Integral, args),
        "lim" => build::node(Head::Limit, args),
        "sum" => build::node(Head::Sum, args),
        "prod" => build::node(Head::Product, args),
        "taylor" => build::node(Head::Taylor, args),
        _ if is_builtin_function(name) => build::func(name, args),
        _ => build::call(name, args),
    }
}

/// Whether a token can start an implicit factor (M1): a number, a name, `(`, `[` or `#n`. The previous
/// token always ends an operand (number, name, `)`, `]` or `!`), because `product` only gets here
/// after a complete factor.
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

/// The number of items of `expr` if it is a vector, else `None` (a matrix row candidate, S1).
fn vector_len(expr: &Expr) -> Option<usize> {
    match expr {
        Expr::Node(Head::Vector, items) => Some(items.len()),
        _ => None,
    }
}

/// In character mode, replaces every `Name` token by one token per part of
/// [`split_character_mode`] (N2–N4). A part's span is its range shifted by the original token's
/// span start, so spans index the original input; only the first part keeps the original token's
/// `space_before`.
fn split_name_tokens(tokens: &[Token], user: &UserNames) -> Vec<Token> {
    let mut out = Vec::new();
    for tok in tokens {
        let TokenKind::Name(word) = &tok.kind else {
            out.push(tok.clone());
            continue;
        };
        for (i, range) in split_character_mode(word, user).into_iter().enumerate() {
            let part = word.get(range.clone()).unwrap_or("");
            out.push(Token {
                kind: part_kind(part),
                span: (tok.span.start + range.start)..(tok.span.start + range.end),
                space_before: i == 0 && tok.space_before,
            });
        }
    }
    out
}

/// The token kind for one part of a split name: an all-ASCII-digit part is an integer literal
/// (N4: `x2` = `x·2`), anything else — a function name included — stays a name.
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

/// Appends `term` to `terms`, splicing in the children when `term` is itself a node with `head`
/// (keeps `Add`/`Mul` flat).
fn push_flat(terms: &mut Vec<Expr>, head: &Head, term: Expr) {
    match term {
        Expr::Node(h, children) if h == *head => terms.extend(children),
        other => terms.push(other),
    }
}

/// Builds a flat n-ary node `head` over `terms`; a single term is returned unchanged.
fn flat_node(head: Head, mut terms: Vec<Expr>) -> Expr {
    if terms.len() == 1
        && let Some(only) = terms.pop()
    {
        return only;
    }
    build::node(head, terms)
}
