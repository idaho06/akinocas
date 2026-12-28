//! Diagnostics: the warnings about an input that may not say what its writer means.
//!
//! In character mode a number glued to a variable (`x0`) reads as a product (`x·0`), so
//! [`diagnose`] offers the subscript name (`x_0`) the writer may have meant. In word mode
//! `log10(u)` reads as a product too (`log10·u`), and the warning offers `log(u, 10)`. The
//! warnings reuse the lexer and the parser's own name splitting, so they fire exactly where
//! the parser reads a product, and they never change how the input parses. A name subscripted
//! with the index of a binder around it (`a_k` in a `sum` over `k`) is one name whatever the
//! index, and [`index_subscripts`] says so. A call `name(` of a name that is no function reads
//! as a product too, and [`product_calls`] finds the ones the writer may not have meant. The
//! words `and`, `or`, `xor` and `not` read as products of letters between operands — there are
//! no boolean operators — and [`diagnose`] warns about them in both input modes.

use std::fmt;
use std::ops::Range;

use crate::ast::{BinderRole, Expr, Head, Name};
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
    /// A boolean word (`and`, `or`, `xor`, `not`) between operands reads as a product of
    /// letters: there are no boolean operators.
    BooleanWord {
        /// The word, as typed.
        word: String,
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
            Self::BooleanWord { word } => {
                write!(f, "there are no boolean operators: `{word}` is a product")
            }
        }
    }
}

/// The warnings for `input` read in `ctx`: the subscript or log warning of decimal input
/// (`x0` offers `x_0` in character mode, `log10(u)` offers `log(u, 10)` in word mode), then
/// the boolean warnings, then one [`Diagnostic`] per index warning (see
/// [`index_subscripts`]). The warnings never change how the input parses.
///
/// The index warnings read the parsed tree, so they fire in every base and both input modes;
/// each spans the first occurrence of the name in the input, or the whole input when the name
/// is not in it.
pub fn diagnose(input: &str, ctx: &ParseContext) -> Vec<Diagnostic> {
    let mut found: Vec<Diagnostic> = subscript_or_log(input, ctx).into_iter().collect();
    found.extend(boolean_words(input, ctx));
    if let Ok(Input::Expr(expr) | Input::Guess(expr)) = parse_input(input, ctx) {
        let referenced = referenced_subscripts(input, ctx);
        for kind in index_subscripts(&expr, ctx.user_names) {
            // A warning an entry reference brought in belongs to that entry.
            if let DiagnosticKind::IndexSubscript { name, .. } = &kind
                && !input.contains(name.as_str())
                && referenced.contains(&kind)
            {
                continue;
            }
            let span = match &kind {
                DiagnosticKind::IndexSubscript { name, .. } => name_span(input, name),
                _ => 0..input.len(),
            };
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

/// The boolean warnings of `input` read in `ctx`: one per distinct word `and`, `or`, `xor`
/// or `not` that reads as a product of letters between operands, in both input modes and
/// every base. `and`, `or` and `xor` warn with an operand before and after them, `not` with
/// an operand after it and none before, each operand separated from the word by whitespace;
/// an operator next to the word (`a*or`, `or + 1`) is no operand, so there is no warning. An
/// operand is a number, a name or a bracket — a closing one before the word, an opening one
/// after it. A user-defined word stays silent, and so does one the input itself defines; an
/// input that does not lex gives nothing, and the input does not have to parse.
fn boolean_words(input: &str, ctx: &ParseContext) -> Vec<Diagnostic> {
    let Ok(tokens) = lex(input, ctx.radix_in) else {
        return Vec::new();
    };
    // Read the input the way the parser does: the left side of a top-level `:=` stays
    // silent, and its defined name and parameters stay known on the right side.
    let mut known = ctx.user_names.clone();
    let scan = definition_scan(tokens, &mut known);
    let mut found: Vec<Diagnostic> = Vec::new();
    for (i, tok) in scan.iter().enumerate() {
        let TokenKind::Name(word) = &tok.kind else {
            continue;
        };
        let infix = match word.as_str() {
            "and" | "or" | "xor" => true,
            "not" => false,
            _ => continue,
        };
        // One warning per distinct word, and none for a word the context knows.
        if known.get(word).is_some()
            || found.iter().any(
                |d| matches!(&d.kind, DiagnosticKind::BooleanWord { word: seen } if seen == word),
            )
        {
            continue;
        }
        let before_operand = i
            .checked_sub(1)
            .is_some_and(|b| is_operand_before(&scan[b].kind));
        let after_operand = scan
            .get(i + 1)
            .is_some_and(|a| a.space_before && is_operand_after(&a.kind));
        // `and`, `or` and `xor` sit between their operands, `not` in front of its own.
        let warns = if infix {
            tok.space_before && before_operand && after_operand
        } else {
            after_operand && !before_operand
        };
        if warns {
            found.push(Diagnostic {
                span: tok.span.clone(),
                kind: DiagnosticKind::BooleanWord { word: word.clone() },
            });
        }
    }
    found
}

/// Whether the token kind reads as an operand before a word: a number, a name or a closing
/// bracket.
fn is_operand_before(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Int(_)
            | TokenKind::Decimal(_)
            | TokenKind::Name(_)
            | TokenKind::RParen
            | TokenKind::RBracket
    )
}

/// Whether the token kind reads as an operand after a word: a number, a name or an opening
/// bracket.
fn is_operand_after(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Int(_)
            | TokenKind::Decimal(_)
            | TokenKind::Name(_)
            | TokenKind::LParen
            | TokenKind::LBracket
    )
}

/// The index warnings of the entries `input` refers to.
fn referenced_subscripts(input: &str, ctx: &ParseContext) -> Vec<DiagnosticKind> {
    let Ok(tokens) = lex(input, ctx.radix_in) else {
        return Vec::new();
    };
    tokens
        .iter()
        .filter(|tok| matches!(tok.kind, TokenKind::EntryRef(_)))
        .filter_map(|tok| parse_input(&input[tok.span.clone()], ctx).ok())
        .flat_map(|(Input::Expr(expr) | Input::Guess(expr))| {
            index_subscripts(&expr, ctx.user_names)
        })
        .collect()
}

/// The byte span of the first occurrence of `name` in `input`, or the whole input when the
/// name is not in it — a name an entry reference brought into the tree.
fn name_span(input: &str, name: &str) -> Range<usize> {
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
                if bound.contains(&name) || user.get(name.as_str()).is_some() {
                    return;
                }
                // The first `_`-separated segment is the name's own stem; only the later ones
                // can be an index.
                for segment in name.as_str().split('_').skip(1) {
                    if !indices.iter().any(|index| index.as_str() == segment) {
                        continue;
                    }
                    let kind = DiagnosticKind::IndexSubscript {
                        name: name.as_str().to_owned(),
                        index: segment.to_owned(),
                    };
                    if !found.contains(&kind) {
                        found.push(kind);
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
                let index_binder = matches!(head, Head::Sum | Head::Product | Head::Limit)
                    || matches!(head, Head::Fn(name) if name.as_str() == "vector");
                // The variable is silent in every child, and is an index only in the body.
                bound.push(variable);
                for (position, child) in children.iter().enumerate() {
                    let in_body =
                        index_binder && expr.binder_role(position) == Some(BinderRole::Body);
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
    // Neither is a constant or a function, not even one that is also a Greek name (`pi`,
    // `gamma`) or a single letter (`e`, `i`), nor a Greek letter standing for a constant.
    if is_function_or_constant(part)
        || greek_letter_name(part).is_some_and(|name| CONSTANTS.contains(&name))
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
    let scan = definition_scan(tokens, &mut known);
    let mut calls: Vec<UnknownCall> = Vec::new();
    for (at, name) in unknown_sites(&scan, &known) {
        // Without repeats: the first occurrence stands.
        if calls.iter().any(|call| call.name == name) {
            continue;
        }
        calls.push(UnknownCall {
            name: name.to_owned(),
            span: scan[at].span.clone(),
        });
    }
    calls
}

/// The index and name of every token of `scan` that calls a name the context does not know.
fn unknown_sites<'a>(
    scan: &'a [Token],
    known: &'a UserNames,
) -> impl Iterator<Item = (usize, &'a str)> {
    scan.windows(2)
        .enumerate()
        .filter_map(move |(at, pair)| match &pair[0].kind {
            TokenKind::Name(name)
                if pair[1].kind == TokenKind::LParen && !is_known_call_name(name, known) =>
            {
                Some((at, name.as_str()))
            }
            _ => None,
        })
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

/// A call `name(` of an unknown name that warns. Its `Display` is the warning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductCall {
    /// The called name, as typed.
    pub name: String,
    /// The input text from the name to its matching `)`, as typed.
    pub call: String,
    /// The text inside the parentheses, as typed.
    pub args: String,
    /// Whether the arguments are parameters a definition accepts.
    pub definable: bool,
    /// Whether a top-level comma inside the parentheses makes the arguments several, so the
    /// call does not parse and the warning offers the definition instead of the product.
    pub several: bool,
}

impl fmt::Display for ProductCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            name, call, args, ..
        } = self;
        if self.several && !self.definable {
            write!(f, "`{name}` is not a function; define it first")
        } else if self.several {
            write!(
                f,
                "`{name}` is not a function; define it with `{name}({args}) := …`"
            )
        } else {
            write!(f, "`{name}` is not a function, so `{call}` is a product")
        }
    }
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
/// — and when it is not `log10`/`log2`. Two kinds of name warn for any argument their
/// parentheses hold: `ilog`, `nsolve` and `rsolve`, although character mode reads them as a
/// product ending in a real function (`ilog(x)` reads `i·log(x)`), and in character mode a
/// run of four or more letters that splits into single-letter parts only, constants like `e`
/// and `i` included (`range(x)` reads `r·a·n·g·e·x`) — which overrides the silence of a run
/// ending in a constant. Any other call stays silent when character mode splits the name run
/// into a last part that is a function or constant (`xsin(x)` reads `x·sin(x)`). A call of
/// several arguments (a top-level comma inside the parentheses) warns on these name rules
/// alone; any other call warns only when its parentheses hold exactly one variable or number
/// with an optional leading `-`, or when it lies inside a `diff`, `int` or `lim` call (an
/// alias spelling included) whose variable — the second argument, or `bound` given apart
/// from the text — occurs as a variable inside the parentheses, and the name is never that
/// variable. Empty parentheses hold no argument and warn for no name.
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
    for (i, name) in unknown_sites(&scan, &known) {
        // One sentence per distinct name; `log10` and `log2` have their own hints.
        if calls.iter().any(|call| call.name == name)
            || CONSTANTS.contains(&name)
            || matches!(name, "log10" | "log2")
        {
            continue;
        }
        let Some(close) = matching[i + 1] else {
            continue;
        };
        let inner = &scan[i + 2..close];
        // A name that warns for any argument: the command names ending in a real function,
        // and in character mode a run of single letters only.
        let any_argument = !inner.is_empty()
            && (matches!(name, "ilog" | "nsolve" | "rsolve")
                || (ctx.input_mode == InputMode::Character
                    && splits_into_letters(&scan[i], &scan[i + 1], &known)));
        if !any_argument
            && ctx.input_mode == InputMode::Character
            && splits_into_call(&scan[i], &scan[i + 1], &known)
        {
            continue;
        }
        let several = !top_level_commas(inner).is_empty();
        let warns = any_argument
            || several
            || match single_factor(inner, &known, ctx.input_mode) {
                Some(Factor::Number) => true,
                Some(Factor::Variable(variable)) => variable != name,
                None => false,
            }
            || enclosing_variable(&scan, &matching, i, close, &known, ctx.input_mode)
                .or_else(|| {
                    bound
                        .filter(|var| occurs_as_variable(inner, var, &known, ctx.input_mode))
                        .map(str::to_owned)
                })
                .is_some_and(|variable| variable != name);
        if warns {
            calls.push(ProductCall {
                name: name.to_owned(),
                call: input[scan[i].span.start..scan[close].span.end].to_owned(),
                args: input[scan[i + 1].span.end..scan[close].span.start].to_owned(),
                several,
                definable: target_shape(&scan[i..=close].iter().collect::<Vec<_>>())
                    .is_some_and(|target| check_target_names(&target).is_ok()),
            });
        }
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
/// ending in a real call and stays silent unless its name warns for any argument.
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

/// Whether the name run of `name_tok`, read directly before `(` as the parser reads it,
/// splits into four or more parts of one letter each, constants like `e` and `i` included —
/// so the call reads as a product of single-letter factors (`range(x)` reads `r·a·n·g·e·x`)
/// and warns for any argument. A shorter run (`ab(x)`) or one ending in a function or a
/// digit part (`xsin(x)`, `abc2(x)`) does not.
fn splits_into_letters(name_tok: &Token, lparen_tok: &Token, known: &UserNames) -> bool {
    let pair = split_name_tokens(vec![name_tok.clone(), lparen_tok.clone()], known);
    // The `(` passes through as the last token; the name's parts come before it.
    let parts = &pair[..pair.len() - 1];
    parts.len() >= 4
        && parts.iter().all(|part| match &part.kind {
            TokenKind::Name(part) => {
                let mut chars = part.chars();
                chars.next().is_some_and(|c| c.is_alphabetic()) && chars.next().is_none()
            }
            // A digit part is a number factor, not a letter.
            _ => false,
        })
}

/// Whether `name` reads as a function or a constant.
fn is_function_or_constant(name: &str) -> bool {
    is_function_name(name) || CONSTANTS.contains(&name) || canonical_constant(name).is_some()
}

/// The positions of the commas of `inner` outside any bracket.
fn top_level_commas(inner: &[Token]) -> Vec<usize> {
    let mut depth = 0i64;
    let mut commas = Vec::new();
    for (index, tok) in inner.iter().enumerate() {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth -= 1,
            TokenKind::Comma if depth == 0 => commas.push(index),
            _ => {}
        }
    }
    commas
}

/// The names the run `word` reads as in `mode`: its split parts in character mode, else the
/// whole word.
fn name_parts<'a>(word: &'a str, known: &UserNames, mode: InputMode) -> Vec<&'a str> {
    if mode == InputMode::Character {
        split_character_mode(word, known)
            .into_iter()
            .map(|range| &word[range])
            .collect()
    } else {
        vec![word]
    }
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
        TokenKind::Name(word) => match name_parts(word, known, mode)[..] {
            [part] if reads_as_variable(part, known) => Some(Factor::Variable(part.to_owned())),
            _ => None,
        },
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
    !is_function_or_constant(name)
}

/// Whether the name `var` occurs as a variable among the `inner` tokens, read in `mode`.
fn occurs_as_variable(inner: &[Token], var: &str, known: &UserNames, mode: InputMode) -> bool {
    if !reads_as_variable(var, known) {
        return false;
    }
    inner.iter().any(|tok| {
        matches!(&tok.kind, TokenKind::Name(word) if name_parts(word, known, mode).contains(&var))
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
    let commas = top_level_commas(inner);
    let first = *commas.first()?;
    let second = commas.get(1).copied().unwrap_or(inner.len());
    match single_factor(&inner[first + 1..second], known, mode) {
        Some(Factor::Variable(name)) => Some(name),
        _ => None,
    }
}
