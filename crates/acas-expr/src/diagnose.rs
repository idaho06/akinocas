//! Diagnostics: the warnings about an input that may not say what its writer means.
//!
//! In character mode a number glued to a variable (`x0`) reads as a product (`x·0`), so
//! [`diagnose`] offers the subscript name (`x_0`) the writer may have meant. In word mode
//! `log10(u)` reads as a product too (`log10·u`), and the warning offers `log(u, 10)`. The
//! warnings reuse the lexer and the parser's own name splitting, so they fire exactly where
//! the parser reads a product, and they never change how the input parses. A name subscripted
//! with the index of a binder around it (`a_k` in a `sum` over `k`) is one name whatever the
//! index, and [`index_subscripts`] says so.

use std::fmt;
use std::ops::Range;

use crate::ast::{Expr, Head, Name};
use crate::lexer::{Token, TokenKind, lex};
use crate::names::{
    CHARACTER_MODE_GREEK, CONSTANTS, UserName, UserNames, canonical_constant, canonical_function,
    greek_letter_name, is_builtin_function, is_unimplemented_function, paren_function_spelling,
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

/// The warnings for `input` read in `ctx`: the subscript or log warning of decimal input,
/// then one [`Diagnostic`] per index warning. An input that does not lex gives no subscript or
/// log warning, and one that does not parse gives no index warning; the warnings never change
/// how the input parses.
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
///
/// The index warnings (see [`index_subscripts`]) read the parsed tree, so they fire in every
/// base and both input modes; each spans the first occurrence of the name in the input, or
/// the whole input when the name is not in it.
pub fn diagnose(input: &str, ctx: &ParseContext) -> Vec<Diagnostic> {
    let mut found: Vec<Diagnostic> = Vec::new();
    // In another base the digits of a name or of a log base are other numbers.
    if ctx.radix_in == RADIX_TEN
        && let Ok(tokens) = lex(input, ctx.radix_in)
    {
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
            found.extend(log_base(input, &scan, &known));
        } else {
            // Split the name runs exactly as the parser does, and collect every digit part
            // directly after a variable part.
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
                if !digits.bytes().all(|b| b.is_ascii_digit())
                    || !is_variable_part(variable, &known)
                {
                    continue;
                }
                let name = format!("{variable}_{digits}");
                // Without repeats: the first occurrence stands.
                if offered.iter().any(|(seen, _)| seen == &name) {
                    continue;
                }
                offered.push((name, var_tok.span.start..digits_tok.span.end));
            }
            if let Some((_, first_span)) = offered.first() {
                let span = first_span.clone();
                let names = offered.into_iter().map(|(name, _)| name).collect();
                found.push(Diagnostic {
                    span,
                    kind: DiagnosticKind::Subscript { names },
                });
            }
        }
    }
    // The index warnings read the parsed tree, so they are not behind the decimal check above.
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

/// The byte span of an index warning in `input`: the first occurrence of the name, or the
/// whole input when the name is not in it — a name an entry reference brought into the tree.
fn index_span(input: &str, kind: &DiagnosticKind) -> Range<usize> {
    let DiagnosticKind::IndexSubscript { name, .. } = kind else {
        return 0..input.len();
    };
    input
        .find(name.as_str())
        .map_or(0..input.len(), |at| at..at + name.len())
}

/// The index warnings of a parsed expression: one [`DiagnosticKind::IndexSubscript`] per
/// distinct (name, index) pair, in order of their first occurrence.
///
/// A symbol warns when it lies in the body (child 0) of a binder — a [`Head::Sum`],
/// [`Head::Product`] or [`Head::Limit`] node, or a `vector` call — and one of its
/// `_`-separated segments after the first equals the binder's bound variable (see
/// [`Expr::bound_variable`]): `a_k` in `sum(a_k x^k, k, 0, 2)` is one name, the same for every
/// `k`. Every enclosing index binder counts, through any nodes — an integral inside a sum
/// included — while `int`, `diff`, `taylor`, `solve`, `iterate` and `iterates` bind no index.
/// Silent too: a name the user defined, the bound variable itself, and symbols outside the
/// body (in bounds or points). The walk only reads the tree.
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
                let mut segments = name.as_str().split('_');
                // The first segment is the name's own stem; only the later ones can be an index.
                segments.next();
                for segment in segments {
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
                let variable = expr.bound_variable();
                // Only a sum, product, limit or `vector` call binds an index; another binder
                // (`int`, `diff`, `taylor`, `solve`, `iterate`, `iterates`) binds a variable
                // that warns about nothing.
                let index_binder = matches!(head, Head::Sum | Head::Product | Head::Limit)
                    || matches!(head, Head::Fn(name) if name.as_str() == "vector");
                for (position, child) in children.iter().enumerate() {
                    // The bound variable joins `bound` for every child, so the variable itself
                    // stays silent wherever it appears; only in the body (child 0) does an index
                    // binder's variable join `indices`.
                    let in_body = position == 0 && index_binder && variable.is_some();
                    if let Some(v) = variable {
                        bound.push(v);
                        if in_body {
                            indices.push(v);
                        }
                    }
                    go(child, user, indices, bound, found);
                    if in_body {
                        indices.pop();
                    }
                    if variable.is_some() {
                        bound.pop();
                    }
                }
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
