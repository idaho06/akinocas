//! Diagnostics: the warnings about an input that may not say what its writer means.
//!
//! In character mode a number glued to a variable (`x0`) reads as a product (`x·0`), so
//! [`diagnose`] offers the subscript name (`x_0`) the writer may have meant. In word mode
//! `log10(u)` reads as a product too (`log10·u`), and the warning offers `log(u, 10)`. The
//! warnings reuse the lexer and the parser's own name splitting, so they fire exactly where
//! the parser reads a product, and they never change how the input parses. A name subscripted
//! with the index of a binder around it (`a_k` in a `sum` over `k`) is one name whatever the
//! index, and [`index_subscripts`] says so. A call `name(` of a name that is no function reads
//! as a product too, and [`product_calls`] finds the ones the writer may not have meant.

use std::fmt;
use std::ops::Range;

use crate::ast::{Expr, Head, Name};
use crate::lexer::{Token, TokenKind, lex};
use crate::names::{
    CHARACTER_MODE_GREEK, CONSTANTS, UserName, UserNames, canonical_constant, canonical_function,
    greek_letter_name, is_builtin_function, is_unimplemented_function, paren_function_spelling,
    split_character_mode,
};
use crate::parser::{
    Input, InputMode, ParseContext, at_top_level, check_target_names, define_target_names,
    parse_input, split_name_tokens, target_shape,
};
use crate::radix::RADIX_TEN;

/// A warning about an input that may not say what its writer means: what it suggests and
/// where (a byte range of the input).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Byte range of the input the warning is about: the first occurrence it offers.
    pub span: Range<usize>,
    /// What the warning suggests.
    pub kind: DiagnosticKind,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)
    }
}

/// What a [`Diagnostic`] suggests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// A number glued to a variable (`x0`) reads as a product, so the subscript name
    /// (`x_0`) is offered instead.
    Subscript {
        /// The subscript names offered, in order of their first occurrence, without repeats.
        names: Vec<String>,
    },
    /// A call of `log10` or `log2`, which name no function, so it reads as a product.
    LogBase {
        /// The call of `log` offered, with the base as its second argument.
        call: String,
    },
    /// A name subscripted with the index of a binder around it (`a_k` in a `sum` over `k`):
    /// one name, the same for every value of the index.
    IndexSubscript {
        /// The whole name, as typed.
        name: String,
        /// The bound variable of the enclosing binder.
        index: String,
    },
}

impl fmt::Display for DiagnosticKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Subscript { names } => {
                let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
                match quoted.as_slice() {
                    [] => Ok(()),
                    [one] => write!(f, "did you mean a subscript {one}?"),
                    [rest @ .., last] => {
                        write!(
                            f,
                            "did you mean the subscripts {} and {last}?",
                            rest.join(", ")
                        )
                    }
                }
            }
            Self::LogBase { call } => write!(f, "did you mean `{call}`?"),
            Self::IndexSubscript { name, index } => {
                write!(f, "`{name}` is one name, the same for every `{index}`")
            }
        }
    }
}

/// The warnings for `input` read in `ctx`: the subscript or log warning of decimal input
/// (`x0` offers `x_0` in character mode, `log10(u)` offers `log(u, 10)` in word mode), then
/// one [`Diagnostic`] per index warning (see [`index_subscripts`]). The warnings never change
/// how the input parses.
///
/// The index warnings read the parsed tree, so they fire in every base and both input modes;
/// each spans the first occurrence of the name in the input, or the whole input when the name
/// is not in it.
pub fn diagnose(input: &str, ctx: &ParseContext) -> Vec<Diagnostic> {
    let mut found: Vec<Diagnostic> = subscript_or_log(input, ctx).into_iter().collect();
    // The index warnings read the parsed tree, so no base or input mode check gates them.
    if let Ok(parsed) = parse_input(input, ctx) {
        let expr = match parsed {
            Input::Expr(expr) | Input::Guess(expr) => expr,
        };
        for kind in index_subscripts(&expr, ctx.user_names) {
            let span = index_span(input, &kind);
            found.push(Diagnostic { span, kind });
        }
    }
    found
}

/// The subscript or log warning of `input` read in `ctx`, at most one. Only decimal input is
/// warned about, and an input that does not lex gives no warning; the input does not have to
/// parse otherwise.
///
/// In character mode, where the parser splits a name run into parts (see
/// [`crate::names::split_character_mode`]), an all-digit part directly after a variable part
/// offers `{variable}_{digits}`, because `x0` reads as the product `x·0`. The one warning
/// offers every such name — in order, without repeats — and spans the first occurrence. A
/// variable part is a single letter, a Greek name or a user-defined variable — never a
/// built-in or unimplemented function, a user function or a constant such as `pi`, `e`, `i`
/// or `deg`. Names the input itself introduces are read whole and stay silent: the left side
/// of `:=`, whose defined name and parameters stay known on the right side, and the name of a
/// `:∈` declaration.
///
/// In word mode the first `log10(u)` or `log2(u)` offers `log(u, 10)` or `log(u, 2)`, unless
/// the name is user-defined.
fn subscript_or_log(input: &str, ctx: &ParseContext) -> Option<Diagnostic> {
    // In another base the digits of a name or of a log base are other numbers.
    if ctx.radix_in != RADIX_TEN {
        return None;
    }
    let Ok(tokens) = lex(input, ctx.radix_in) else {
        return None;
    };
    // Read the input the way the parser does: a `:∈` makes it a declaration, whose name is
    // read in word mode; else a top-level `:=` makes it a definition, whose left side is
    // read in word mode while its defined name and parameters stay known on the right side.
    let declare = tokens.iter().position(|tok| tok.kind == TokenKind::Declare);
    let mut known = ctx.user_names.clone();
    let scan = if let Some(d) = declare {
        let mut scan = tokens;
        // The declared name is the one name token before the `:∈`.
        if d == 1 && matches!(&scan[0].kind, TokenKind::Name(_)) {
            scan.remove(0);
        }
        scan
    } else {
        definition_scan(tokens, &mut known)
    };
    if ctx.input_mode == InputMode::Word {
        return log_base(input, &scan, &known);
    }
    // Split the name runs exactly as the parser does, and collect every digit part directly
    // after a variable part.
    let split = split_name_tokens(scan, &known);
    let mut offered: Vec<(String, Range<usize>)> = Vec::new();
    for pair in split.windows(2) {
        let (var_tok, digits_tok) = (&pair[0], &pair[1]);
        // An integer token touching a name token on its left is a digit part of that name
        // run: a name run absorbs its digits, so raw tokens never touch (the single-char
        // constants `∞` and `°` excepted, refused by their names below), and a superscript
        // power keeps its `^` token in between.
        let TokenKind::Name(variable) = &var_tok.kind else {
            continue;
        };
        if !matches!(&digits_tok.kind, TokenKind::Int(_))
            || var_tok.span.end != digits_tok.span.start
        {
            continue;
        }
        let digits = &input[digits_tok.span.clone()];
        if !digits.bytes().all(|b| b.is_ascii_digit()) || !is_variable_part(variable, &known) {
            continue;
        }
        let name = format!("{variable}_{digits}");
        // Without repeats: the first occurrence stands.
        if offered.iter().any(|(seen, _)| seen == &name) {
            continue;
        }
        offered.push((name, var_tok.span.start..digits_tok.span.end));
    }
    let (_, first_span) = offered.first()?;
    let span = first_span.clone();
    let names = offered.into_iter().map(|(name, _)| name).collect();
    Some(Diagnostic {
        span,
        kind: DiagnosticKind::Subscript { names },
    })
}

/// The byte span of an index warning in `input`: the first occurrence of the name, or the
/// whole input when the name is not in it — a name an entry reference brought into the tree.
fn index_span(input: &str, kind: &DiagnosticKind) -> Range<usize> {
    let name = match kind {
        DiagnosticKind::IndexSubscript { name, .. } => name.as_str(),
        _ => return 0..input.len(),
    };
    input
        .find(name)
        .map_or(0..input.len(), |at| at..at + name.len())
}

/// The index warnings of a parsed expression: one [`DiagnosticKind::IndexSubscript`] per
/// distinct (name, index) pair, in order of their first occurrence.
///
/// A symbol warns when it lies in the body (child 0) of an index binder — a [`Head::Sum`],
/// [`Head::Product`] or [`Head::Limit`] node, or a `vector` call — and one of its
/// `_`-separated segments after the first equals the binder's bound variable (see
/// [`Expr::bound_variable`]): `a_k` in `sum(a_k x^k, k, 0, 2)` is one name, the same for
/// every `k`. Every enclosing index binder counts, through any nodes, while `int`, `diff`,
/// `taylor`, `solve`, `iterate` and `iterates` bind no index. Silent too: a user-defined
/// name, the bound variable itself, and symbols outside the body.
pub fn index_subscripts(expr: &Expr, user: &UserNames) -> Vec<DiagnosticKind> {
    fn go<'a>(
        expr: &'a Expr,
        user: &UserNames,
        indices: &mut Vec<&'a Name>,
        bound: &mut Vec<&'a Name>,
        found: &mut Vec<DiagnosticKind>,
    ) {
        match expr {
            Expr::Sym(name) => {
                // The bound variable itself and a user-defined name stay silent.
                if bound.contains(&name) || user.get(name.as_str()).is_some() {
                    return;
                }
                // The first `_`-separated segment is the name's own stem; only the later ones
                // can be an index.
                for segment in name.as_str().split('_').skip(1) {
                    for index in indices.iter() {
                        if segment == index.as_str() {
                            let kind = DiagnosticKind::IndexSubscript {
                                name: name.as_str().to_owned(),
                                index: index.as_str().to_owned(),
                            };
                            // One warning per distinct (name, index): the first occurrence stands.
                            if !found.contains(&kind) {
                                found.push(kind);
                            }
                        }
                    }
                }
            }
            Expr::Node(head, children) => {
                let Some(variable) = expr.bound_variable() else {
                    for child in children {
                        go(child, user, indices, bound, found);
                    }
                    return;
                };
                // Only a sum, product, limit or `vector` call binds an index; another binder
                // (`int`, `diff`, `taylor`, `solve`, `iterate`, `iterates`) binds a variable
                // that warns about nothing.
                let index_binder = matches!(head, Head::Sum | Head::Product | Head::Limit)
                    || matches!(head, Head::Fn(name) if name.as_str() == "vector");
                // The bound variable joins `bound` for every child, so the variable itself
                // stays silent wherever it appears; only in the body (child 0) does an index
                // binder's variable join `indices`.
                bound.push(variable);
                for (position, child) in children.iter().enumerate() {
                    let in_body = position == 0 && index_binder;
                    if in_body {
                        indices.push(variable);
                    }
                    go(child, user, indices, bound, found);
                    if in_body {
                        indices.pop();
                    }
                }
                bound.pop();
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    go(expr, user, &mut Vec::new(), &mut Vec::new(), &mut found);
    found
}

/// The warning for the first call of `log10` or `log2` in the `tokens` of `input` that has a
/// matching `)` and something between the parentheses.
fn log_base(input: &str, tokens: &[Token], known: &UserNames) -> Option<Diagnostic> {
    tokens.windows(2).enumerate().find_map(|(at, pair)| {
        let TokenKind::Name(name) = &pair[0].kind else {
            return None;
        };
        let base = match name.as_str() {
            "log10" => 10,
            "log2" => 2,
            _ => return None,
        };
        if pair[1].kind != TokenKind::LParen || known.get(name).is_some() {
            return None;
        }
        let mut depth = 0usize;
        let close = tokens[at + 1..].iter().find(|tok| {
            match tok.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        let inner = input[pair[1].span.end..close.span.start].trim();
        (!inner.is_empty()).then(|| Diagnostic {
            span: pair[0].span.start..close.span.end,
            kind: DiagnosticKind::LogBase {
                call: format!("log({inner}, {base})"),
            },
        })
    })
}

/// Whether the name part `part` reads as a variable whose glued digits could be a subscript:
/// a user-defined variable, a Greek name or a single letter — but never a constant (`pi`,
/// `e`, `i`, `deg`, and `π` for `pi`), a built-in or unimplemented function (a function
/// alias included) or a user function, which the parser reads as one whole name.
fn is_variable_part(part: &str, known: &UserNames) -> bool {
    match known.get(part) {
        Some(UserName::Variable) => return true,
        Some(UserName::Function { .. }) => return false,
        None => {}
    }
    // A constant is no variable, even one that is also a Greek name (`pi`) or a single
    // letter (`e`, `i`); a Greek letter standing for a constant (`π`) is none either.
    if CONSTANTS.contains(&part)
        || canonical_constant(part).is_some()
        || greek_letter_name(part).is_some_and(|name| CONSTANTS.contains(&name))
    {
        return false;
    }
    // A function name is no variable, not even one that is also a Greek name (`gamma`).
    if is_function_name(part) {
        return false;
    }
    // A Greek name or a single letter (a Greek letter included) is a variable.
    CHARACTER_MODE_GREEK.contains(&part) || part.chars().count() == 1
}

/// A call `name(` whose name the input's context does not know: the name as the raw lexer
/// token reads it, and its byte span in the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownCall {
    /// The called name, as typed.
    pub name: String,
    /// Byte range of the name token in the input.
    pub span: Range<usize>,
}

/// The calls `name(` of `input` whose name is not a built-in or unimplemented function, a
/// constant or function alias, a before-`(` spelling or a user-defined name. The names come
/// from the raw lexer tokens, so both input modes count, a name with `_` included, and a name
/// character mode would split still counts. The left side of a top-level `:=` is excluded,
/// and so is the name the input itself defines; an input that does not lex gives nothing, and
/// the input does not have to parse.
pub fn unknown_calls(input: &str, ctx: &ParseContext) -> Vec<UnknownCall> {
    let Ok(tokens) = lex(input, ctx.radix_in) else {
        return Vec::new();
    };
    // A top-level `:=` makes the input a definition: its left side is excluded, and the
    // defined name and parameters stay known on the right side, as the parser reads them.
    let mut known = ctx.user_names.clone();
    let scan = definition_scan(tokens, &mut known);
    let mut calls: Vec<UnknownCall> = Vec::new();
    for pair in scan.windows(2) {
        let (name_tok, next) = (&pair[0], &pair[1]);
        let TokenKind::Name(name) = &name_tok.kind else {
            continue;
        };
        if next.kind != TokenKind::LParen || is_known_call_name(name, &known) {
            continue;
        }
        // Without repeats: the first occurrence stands.
        if calls.iter().any(|call| call.name == *name) {
            continue;
        }
        calls.push(UnknownCall {
            name: name.clone(),
            span: name_tok.span.clone(),
        });
    }
    calls
}

/// Whether `name` is a known call name, so no hint is offered for it: a built-in or
/// unimplemented function, a constant or function alias, a before-`(` spelling, or a
/// user-defined name.
fn is_known_call_name(name: &str, known: &UserNames) -> bool {
    is_function_name(name)
        || canonical_constant(name).is_some()
        || paren_function_spelling(name).is_some()
        || known.get(name).is_some()
}

/// The tokens a scan reads, read the way the parser reads a definition: a top-level `:=`
/// reads its left side in word mode, so the scan starts after it, with the defined name and
/// parameters added to `known`. With no top-level definition, the whole `tokens`.
fn definition_scan(mut tokens: Vec<Token>, known: &mut UserNames) -> Vec<Token> {
    if let Some(d) = tokens.iter().position(|tok| tok.kind == TokenKind::Define)
        && at_top_level(&tokens, d)
    {
        let lhs: Vec<&Token> = tokens.iter().take(d).collect();
        if let Some(target) = target_shape(&lhs)
            && let Ok((name, params)) = check_target_names(&target)
        {
            define_target_names(known, &name, &params);
        }
        return tokens.split_off(d + 1);
    }
    tokens
}

/// Whether `name` reads as a function: a built-in or unimplemented function or a function
/// alias.
fn is_function_name(name: &str) -> bool {
    is_builtin_function(name)
        || is_unimplemented_function(name)
        || canonical_function(name).is_some()
}

// ---------------------------------------------------------------- the product warning

/// What the warning for a call `name(` of an unknown name says about it: the name, the call
/// text and the arguments, as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductCall {
    /// The called name, as typed.
    pub name: String,
    /// The input text from the name to its matching `)`, as typed.
    pub call: String,
    /// The text inside the parentheses, as typed.
    pub args: String,
    /// Whether a top-level comma inside the parentheses makes the arguments several, so the
    /// call does not parse and the warning offers the definition instead of the product.
    pub several: bool,
}

/// What the parentheses of a call hold when they read as one factor.
enum Factor {
    /// One variable, by name.
    Variable(String),
    /// One number.
    Number,
}

/// The calls `name(` of `input` that read as a product the writer may not have meant, one per
/// distinct name in order of appearance, with what the warning says about each.
///
/// A call warns when its name is unknown — no user definition, built-in or unimplemented
/// function, alias or constant, so [`unknown_calls`] reads the same names plus the constants
/// — when it is not `log10`/`log2`, and when character mode does not split the name run into
/// a last part that is a function or constant (`xsin(x)` reads `x·sin(x)` and stays silent).
/// A call of several arguments (a top-level comma inside the parentheses) warns on these name
/// rules alone; any other call warns only when its parentheses hold exactly one variable or
/// number with an optional leading `-`, or when it lies inside a `diff`, `int` or `lim` call
/// (an alias spelling included) whose variable — the second argument, or `bound` given apart
/// from the text — occurs as a variable inside the parentheses, and the name is never that
/// variable.
///
/// The left side of a top-level `:=` is excluded, and so is the name the input itself
/// defines; an input that does not lex gives nothing, and the input does not have to parse.
pub fn product_calls(input: &str, ctx: &ParseContext, bound: Option<&str>) -> Vec<ProductCall> {
    let Ok(tokens) = lex(input, ctx.radix_in) else {
        return Vec::new();
    };
    let mut known = ctx.user_names.clone();
    let scan = definition_scan(tokens, &mut known);
    let matching = matching_brackets(&scan);
    let mut calls: Vec<ProductCall> = Vec::new();
    for i in 0..scan.len().saturating_sub(1) {
        let TokenKind::Name(name) = &scan[i].kind else {
            continue;
        };
        if scan[i + 1].kind != TokenKind::LParen {
            continue;
        }
        // A known name — a function, alias, constant or user definition — and `log10`/`log2`,
        // which have their own hints, stay silent.
        if is_known_call_name(name, &known)
            || CONSTANTS.contains(&name.as_str())
            || matches!(name.as_str(), "log10" | "log2")
        {
            continue;
        }
        let Some(&close) = matching[i + 1].as_ref() else {
            continue;
        };
        // In character mode a name run whose last part is a function or constant reads as a
        // product ending in a real call, so it stays silent.
        if ctx.input_mode == InputMode::Character
            && splits_into_call(&scan[i], &scan[i + 1], &known)
        {
            continue;
        }
        let inner = &scan[i + 2..close];
        let args = input[scan[i + 1].span.end..scan[close].span.start].to_string();
        let call = input[scan[i].span.start..scan[close].span.end].to_string();
        let several = top_level_comma(inner);
        // Several arguments warn on the name rules alone; any other call needs its
        // parentheses to read as one factor or to lie in a diff/int/lim call of a variable
        // that occurs inside them, and the name is never that variable.
        let warns = if several {
            true
        } else {
            let single = single_factor(inner, &known, ctx.input_mode);
            let variable = enclosing_variable(&scan, &matching, i, close, &known, ctx.input_mode)
                .or_else(|| match bound {
                    Some(b) if occurs_as_variable(inner, b, &known, ctx.input_mode) => {
                        Some(b.to_string())
                    }
                    _ => None,
                });
            let one_factor = match &single {
                Some(Factor::Number) => true,
                Some(Factor::Variable(v)) => v != name,
                None => false,
            };
            let in_binder = variable.as_ref().is_some_and(|v| v != name);
            one_factor || in_binder
        };
        if !warns {
            continue;
        }
        // One sentence per distinct name: the first occurrence stands.
        if calls.iter().any(|call| call.name == name.as_str()) {
            continue;
        }
        calls.push(ProductCall {
            name: name.clone(),
            call,
            args,
            several,
        });
    }
    calls
}

/// The matching bracket index of every bracket token, both ways; `None` for other tokens and
/// for unbalanced brackets.
fn matching_brackets(tokens: &[Token]) -> Vec<Option<usize>> {
    let mut matching = vec![None; tokens.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (i, tok) in tokens.iter().enumerate() {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBracket => stack.push(i),
            TokenKind::RParen | TokenKind::RBracket => {
                if let Some(open) = stack.pop() {
                    matching[open] = Some(i);
                    matching[i] = Some(open);
                }
            }
            _ => {}
        }
    }
    matching
}

/// Whether the name run of `name_tok`, read directly before `(` as the parser reads it,
/// splits into parts whose last is a function or constant — so the call reads as a product
/// ending in a real call and stays silent.
fn splits_into_call(name_tok: &Token, lparen_tok: &Token, known: &UserNames) -> bool {
    let pair = split_name_tokens(vec![name_tok.clone(), lparen_tok.clone()], known);
    // The `(` passes through as the last token; the name's parts come before it.
    let parts = &pair[..pair.len() - 1];
    if parts.len() < 2 {
        return false;
    }
    match &parts[parts.len() - 1].kind {
        TokenKind::Name(last) => is_function_or_constant(last),
        // A digit part is a number factor, no function or constant.
        _ => false,
    }
}

/// Whether `name` reads as a function or a constant.
fn is_function_or_constant(name: &str) -> bool {
    is_function_name(name) || CONSTANTS.contains(&name) || canonical_constant(name).is_some()
}

/// Whether `inner` holds a comma at the top level (outside any bracket), so the parentheses
/// hold several arguments.
fn top_level_comma(inner: &[Token]) -> bool {
    let mut depth = 0i64;
    for tok in inner {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth -= 1,
            TokenKind::Comma if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

/// What the `inner` tokens hold when they read as one factor: the variable's name or a
/// number; `None` when they hold no single factor. A leading `-` is allowed, and in
/// character mode a name reads as its split parts, so `ab` is two variables and `x_0` one.
fn single_factor(inner: &[Token], known: &UserNames, mode: InputMode) -> Option<Factor> {
    let inner = match inner.first() {
        Some(tok) if tok.kind == TokenKind::Minus => &inner[1..],
        _ => inner,
    };
    let [only] = inner else {
        return None;
    };
    match &only.kind {
        TokenKind::Int(_) | TokenKind::Decimal(_) => Some(Factor::Number),
        TokenKind::Name(word) => {
            // In character mode the name reads as its split parts; one part that is a
            // variable is one variable (`x_0`), several are a product (`ab`).
            let part = if mode == InputMode::Character {
                let ranges = split_character_mode(word, known);
                if ranges.len() != 1 {
                    return None;
                }
                &word[ranges[0].clone()]
            } else {
                word.as_str()
            };
            reads_as_variable(part, known).then(|| Factor::Variable(part.to_string()))
        }
        _ => None,
    }
}

/// Whether `name` reads as a variable: a user variable, or a name that is no function and no
/// constant.
fn reads_as_variable(name: &str, known: &UserNames) -> bool {
    match known.get(name) {
        Some(UserName::Variable) => return true,
        Some(UserName::Function { .. }) => return false,
        None => {}
    }
    !is_function_name(name) && !CONSTANTS.contains(&name) && canonical_constant(name).is_none()
}

/// Whether the name `var` occurs as a variable among the `inner` tokens, read in `mode`.
fn occurs_as_variable(inner: &[Token], var: &str, known: &UserNames, mode: InputMode) -> bool {
    if !reads_as_variable(var, known) {
        return false;
    }
    inner.iter().any(|tok| {
        let TokenKind::Name(word) = &tok.kind else {
            return false;
        };
        if mode == InputMode::Character {
            split_character_mode(word, known)
                .iter()
                .any(|range| &word[range.clone()] == var)
        } else {
            word == var
        }
    })
}

/// The variable of an enclosing `diff`, `int` or `lim` call (an alias spelling included)
/// that occurs as a variable inside the parentheses of the call whose name is at `i` and
/// whose `)` is at `close`; `None` when no enclosing call qualifies.
fn enclosing_variable(
    scan: &[Token],
    matching: &[Option<usize>],
    i: usize,
    close: usize,
    known: &UserNames,
    mode: InputMode,
) -> Option<String> {
    let inner = &scan[i + 2..close];
    // Every call whose parentheses enclose this one, from the innermost out.
    for k in (0..i).rev() {
        let TokenKind::Name(name) = &scan[k].kind else {
            continue;
        };
        if scan[k + 1].kind != TokenKind::LParen {
            continue;
        }
        let Some(&open_close) = matching[k + 1].as_ref() else {
            continue;
        };
        if open_close <= close {
            continue;
        }
        // Only a diff, int or lim call binds a variable that counts.
        let canonical = canonical_function(name).unwrap_or(name.as_str());
        if !matches!(canonical, "diff" | "int" | "lim") {
            continue;
        }
        if let Some(variable) = second_argument(&scan[k + 2..open_close], known, mode)
            && occurs_as_variable(inner, &variable, known, mode)
        {
            return Some(variable);
        }
    }
    None
}

/// The second argument of a call whose inner tokens are `inner`, when it is one variable:
/// the tokens between the first and second top-level commas (or the closing bracket).
fn second_argument(inner: &[Token], known: &UserNames, mode: InputMode) -> Option<String> {
    let mut depth = 0i64;
    let mut commas: Vec<usize> = Vec::new();
    for (index, tok) in inner.iter().enumerate() {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth -= 1,
            TokenKind::Comma if depth == 0 => commas.push(index),
            _ => {}
        }
    }
    let first = *commas.first()?;
    let second = commas.get(1).copied().unwrap_or(inner.len());
    match single_factor(&inner[first + 1..second], known, mode) {
        Some(Factor::Variable(name)) => Some(name),
        _ => None,
    }
}
