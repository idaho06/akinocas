//! Parser: input text → expression tree in normal form (input-syntax.md §4–§7).
//!
//! So far: numbers, names, parentheses, precedence levels 2–7 of input-syntax.md §6, implicit
//! multiplication in normal and tight mode (M1–M3, level 4b), character mode (N1–N6a) and
//! function application (F1–F5). Vectors, definitions and entry references come in later steps.

use crate::ast::{Expr, Head, Name, build};
use crate::error::{ParseError, ParseErrorKind};
use crate::lexer::{Token, TokenKind, lex};
use crate::names::{
    UserName, UserNames, builtin_accepts, greek_letter_name, is_builtin_function,
    split_character_mode,
};
use num_bigint::BigInt;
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
}

/// Parses `input` into an expression tree in normal form.
pub fn parse(input: &str, ctx: &ParseContext) -> Result<Expr, ParseError> {
    let mut parser = Parser::new(input, ctx)?;
    let expr = parser.relation()?;
    // top := relation EOF — any leftover token is an error.
    if let Some(tok) = parser.peek() {
        return Err(ParseError {
            kind: ParseErrorKind::UnexpectedToken,
            span: tok.span.clone(),
        });
    }
    Ok(expr)
}

/// A recursive-descent parser over the token stream (input-syntax.md §6).
struct Parser {
    /// The tokens of the input.
    tokens: Vec<Token>,
    /// Index of the next unconsumed token.
    pos: usize,
    /// Byte length of the input, for `UnexpectedEnd` spans.
    end: usize,
    /// Tight mode: implicit multiplication binds tighter than `*` and `/` (level 4b).
    tight: bool,
    /// The session's user-defined names (N2, F1): which names are user functions.
    user_names: UserNames,
}

impl Parser {
    /// Lexes `input` and positions the cursor at the first token. In character mode every
    /// `Name` token is first split into its parts (N2–N4).
    fn new(input: &str, ctx: &ParseContext) -> Result<Self, ParseError> {
        let tokens = lex(input)?;
        let tokens = match ctx.input_mode {
            InputMode::Character => split_name_tokens(&tokens, &ctx.user_names),
            InputMode::Word => tokens,
        };
        Ok(Self {
            tokens,
            pos: 0,
            end: input.len(),
            tight: ctx.implicit_mul == ImplicitMul::Tight,
            user_names: ctx.user_names.clone(),
        })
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
        }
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

    /// unary := '-' unary | '+' unary | power — prefix `+` is dropped.
    fn unary(&mut self) -> Result<Expr, ParseError> {
        match self.peek_kind().cloned() {
            Some(TokenKind::Minus) => {
                self.bump();
                let inner = self.unary()?;
                Ok(build::neg(inner))
            }
            Some(TokenKind::Plus) => {
                self.bump();
                self.unary()
            }
            _ => self.power(),
        }
    }

    /// power := postfix ['^' unary] — right-associative, exponent may start with '-'.
    fn power(&mut self) -> Result<Expr, ParseError> {
        let base = self.postfix()?;
        if self.peek_kind() == Some(&TokenKind::Caret) {
            self.bump();
            let exponent = self.unary()?;
            return Ok(build::pow(base, exponent));
        }
        Ok(base)
    }

    /// postfix := primary ('!')* — each '!' wraps `Factorial`.
    fn postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.primary()?;
        while self.peek_kind() == Some(&TokenKind::Bang) {
            self.bump();
            expr = build::fact(expr);
        }
        Ok(expr)
    }

    /// primary := Int | Decimal | Name | '(' relation ')'. A `Name` goes through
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
                self.bump();
                let inner = self.relation()?;
                self.expect_rparen()?;
                Ok(inner)
            }
            _ => Err(ParseError {
                kind: ParseErrorKind::UnexpectedToken,
                span: tok.span,
            }),
        }
    }

    /// The kind of the token at index `i`, if any.
    fn peek_kind_at(&self, i: usize) -> Option<&TokenKind> {
        self.tokens.get(i).map(|tok| &tok.kind)
    }

    /// Whether `name` is a function when the token after it is `next` (F1): a built-in other
    /// than `gamma` always is (F2 applies without parentheses); `gamma` and a user-defined
    /// function only when `next` is `(`.
    fn is_function(&self, name: &str, next: Option<&TokenKind>) -> bool {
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
        if !self.is_function(&name, next.as_ref()) {
            return Ok(Expr::Sym(Name::new(name)));
        }
        if matches!(next, Some(TokenKind::LParen)) {
            self.paren_call(span, name)
        } else {
            self.simple_call(span, &name)
        }
    }

    /// Parses the `(args…)` after a function name at `span` (F1, F3, F4): comma-separated
    /// arguments at the `sum` level, the argument count checked, then the node built.
    fn paren_call(&mut self, span: Range<usize>, name: String) -> Result<Expr, ParseError> {
        self.bump(); // `(`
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
                });
            }
            None => return Err(self.end_error()),
        };
        let accepts = if is_builtin_function(&name) {
            builtin_accepts(&name, args.len())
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
                return Err(ParseError {
                    kind: ParseErrorKind::AmbiguousArgument,
                    span: span.start..tok.span.end,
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
                return Err(ParseError {
                    kind: ParseErrorKind::AmbiguousArgument,
                    span: span.start..next.span.end,
                });
            }
        }
        Ok(build::func(name, vec![arg]))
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

/// Whether a token can start an implicit factor (M1): a number, a name or `(`. The previous
/// token always ends an operand (number, name, `)` or `!`), because `product` only gets here
/// after a complete factor.
fn starts_operand(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Int(_) | TokenKind::Decimal(_) | TokenKind::Name(_) | TokenKind::LParen
    )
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
