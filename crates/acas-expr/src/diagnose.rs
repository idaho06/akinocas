//! Diagnostics: the warnings about an input that may not say what its writer means.
//!
//! In character mode a number glued to a variable (`x0`) reads as a product (`x·0`), so
//! [`diagnose`] offers the subscript name (`x_0`) the writer may have meant. The warnings
//! reuse the lexer and the parser's own name splitting, so they fire exactly where the
//! parser reads a name run as several parts, and they never change how the input parses.

use std::fmt;
use std::ops::Range;

use crate::lexer::{Token, TokenKind, lex};
use crate::names::{
    CHARACTER_MODE_GREEK, CONSTANTS, UserName, UserNames, canonical_constant, canonical_function,
    greek_letter_name, is_builtin_function, is_unimplemented_function, paren_function_spelling,
};
use crate::parser::{
    InputMode, ParseContext, at_top_level, check_target_names, define_target_names,
    split_name_tokens, target_shape,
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
        }
    }
}

/// The warnings for `input` read in `ctx`: at most one [`Diagnostic`], which offers every
/// subscript name the input suggests — in order, without repeats — and spans the first
/// occurrence.
///
/// The warning fires in character mode with decimal input only, the one case where the
/// parser splits a name run into parts (see [`crate::names::split_character_mode`]): an
/// all-digit part directly after a variable part offers `{variable}_{digits}`, because `x0`
/// reads as the product `x·0`. A variable part is a single letter, a Greek name or a
/// user-defined variable — never a built-in or unimplemented function, a user function or a
/// constant such as `pi`, `e`, `i` or `deg`.
///
/// Names the input itself introduces are read whole and stay silent: the left side of `:=`,
/// whose defined name and parameters stay known on the right side, and the name of a `:∈`
/// declaration. An input that does not lex gives no warning, and the input does not have to
/// parse otherwise.
pub fn diagnose(input: &str, ctx: &ParseContext) -> Vec<Diagnostic> {
    // The warning is about the character-mode splitting of name runs, which decimal
    // character-mode input alone does.
    if ctx.input_mode != InputMode::Character || ctx.radix_in != RADIX_TEN {
        return Vec::new();
    }
    let Ok(tokens) = lex(input, ctx.radix_in) else {
        return Vec::new();
    };
    // Read the input the way the parser does: a `:∈` makes it a declaration, whose name is
    // read in word mode; else a top-level `:=` makes it a definition, whose left side is
    // read in word mode while its defined name and parameters stay known on the right side.
    let declare = tokens.iter().position(|tok| tok.kind == TokenKind::Declare);
    let define = tokens.iter().position(|tok| tok.kind == TokenKind::Define);
    let mut known = ctx.user_names.clone();
    let mut scan = tokens;
    if let Some(d) = declare {
        // The declared name is the one name token before the `:∈`.
        if d == 1 && matches!(&scan[0].kind, TokenKind::Name(_)) {
            scan.remove(0);
        }
    } else if let Some(d) = define
        && at_top_level(&scan, d)
    {
        let lhs: Vec<&Token> = scan.iter().take(d).collect();
        if let Some(target) = target_shape(&lhs)
            && let Ok((name, params)) = check_target_names(&target)
        {
            // The names the right side knows, defined as the parser defines them.
            define_target_names(&mut known, &name, &params);
        }
        // The left side is read in word mode: only the right side is split.
        scan = scan.split_off(d + 1);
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
    let Some((_, first_span)) = offered.first() else {
        return Vec::new();
    };
    let span = first_span.clone();
    let names = offered.into_iter().map(|(name, _)| name).collect();
    vec![Diagnostic {
        span,
        kind: DiagnosticKind::Subscript { names },
    }]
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
    if is_builtin_function(part)
        || is_unimplemented_function(part)
        || canonical_function(part).is_some()
    {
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
    let mut scan = tokens.as_slice();
    if let Some(d) = tokens.iter().position(|tok| tok.kind == TokenKind::Define)
        && at_top_level(&tokens, d)
    {
        let lhs: Vec<&Token> = tokens.iter().take(d).collect();
        if let Some(target) = target_shape(&lhs)
            && let Ok((name, params)) = check_target_names(&target)
        {
            define_target_names(&mut known, &name, &params);
        }
        scan = &tokens[d + 1..];
    }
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
    is_builtin_function(name)
        || is_unimplemented_function(name)
        || canonical_constant(name).is_some()
        || canonical_function(name).is_some()
        || paren_function_spelling(name).is_some()
        || known.get(name).is_some()
}
