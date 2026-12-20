//! Comment markup: reading a stored comment into its size, alignment, text and links,
//! classifying an author line as a comment, and showing a stored comment as the text that
//! types it.
//!
//! A comment is one string with a small markdown-like markup. Links are stored as entry
//! ids (`#{12}`), so they survive insertions and deletions, and are shown and typed as
//! the entry's current position (`#n`); a link whose entry no longer exists reads `#?`.

use acas_expr::{ParseError, ParseErrorKind};

use crate::entry::EntryId;
use crate::session::Session;

/// The size of a comment, read from its leading marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentSize {
    /// No marker: normal text.
    Normal,
    /// A `## ` marker.
    Medium,
    /// A `# ` marker.
    Large,
}

/// The alignment of a comment, read from the markers around its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentAlign {
    /// No markers: left-aligned.
    Left,
    /// `->` and `<-` around the text: centered.
    Center,
}

/// One span of a comment: a run of equally styled text or a link to an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentSpan {
    /// A run of text with one style; adjacent runs of the same style are one span.
    Text {
        /// The text, with escapes resolved and markers dropped.
        text: String,
        /// Whether the run is bold.
        bold: bool,
        /// Whether the run is italic.
        italic: bool,
    },
    /// A link to an entry, stored as its id; a link carries no style.
    Link(EntryId),
}

/// A comment read from its stored text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentDoc {
    /// The size the leading marker gives.
    pub size: CommentSize,
    /// The alignment the surrounding markers give.
    pub align: CommentAlign,
    /// The text runs and links, in order; empty when the comment is empty.
    pub spans: Vec<CommentSpan>,
}

/// Reads a stored comment into its size, alignment and spans. A leading `## ` or `# `
/// sets the size, `->…<-` around the rest (trailing spaces ignored) centers it, and the
/// inline markup reads as escapes (`\x` is the literal `x`), links (`#{id}`) and bold
/// (`**`) and italic (`*`) toggles. A toggle that turns a style on counts only when the
/// same marker appears again later, unescaped; one that turns a style off always counts,
/// and a marker that never closes is literal text.
pub fn parse_comment(stored: &str) -> CommentDoc {
    let (size, rest) = if let Some(rest) = stored.strip_prefix("## ") {
        (CommentSize::Medium, rest)
    } else if let Some(rest) = stored.strip_prefix("# ") {
        (CommentSize::Large, rest)
    } else {
        (CommentSize::Normal, stored)
    };
    let trimmed = rest.trim_end_matches(' ');
    let centered = trimmed
        .strip_prefix("->")
        .and_then(|text| text.strip_suffix("<-"));
    let (align, text) = match centered {
        Some(inner) if trimmed.len() >= 4 => (CommentAlign::Center, inner),
        _ => (CommentAlign::Left, rest),
    };
    CommentDoc {
        size,
        align,
        spans: parse_spans(text),
    }
}

/// Classifies an author line as a comment: `None` when its first non-whitespace character
/// is not `"`, otherwise the comment's stored text. A typed position `#n` is stored as the
/// link `#{id}` of the entry at that position ([`Session::by_position`]), a typed `#{` as
/// the escaped `\#{`, and an escape pair is kept as typed; one trailing unescaped `"`
/// closes the comment and trailing whitespace is dropped. A position with no entry fails with
/// [`ParseErrorKind::UnknownEntry`], the span counting bytes of the original `line`; an
/// empty comment gives an empty string.
pub fn comment_line(line: &str, session: &Session) -> Option<Result<String, ParseError>> {
    let trimmed = line.trim_start();
    let after_quote = trimmed.strip_prefix('"')?;
    // The content starts one byte past the quote; error spans count the line's bytes.
    let base = line.len() - trimmed.len() + 1;
    let content = after_quote.trim_end();
    // One trailing unescaped `"` closes the comment; a `"` after an odd run of
    // backslashes is escaped and stays. The trim repeats because removing the quote can
    // expose whitespace: a comment's stored text never ends with whitespace.
    let content = match content.strip_suffix('"') {
        Some(before) if !ends_with_odd_backslashes(before) => before,
        _ => content,
    };
    let content = content.trim_end();
    Some(store_content(content, base, session))
}

/// The text that types this stored comment back through [`comment_line`] (without the
/// leading quote): a link `#{id}` is typed as the entry's current position `#n`
/// ([`Session::position_of`]), or `#?` when the entry no longer exists, and a stored
/// `\#{` is typed as a literal `#{`. Every other escape pair and character is copied as
/// stored, so typing the result stores the same text again.
pub fn comment_typed(stored: &str, session: &Session) -> String {
    let mut typed = String::with_capacity(stored.len());
    let mut rest = stored;
    while let Some(c) = rest.chars().next() {
        match c {
            '\\' => {
                let after = &rest[1..];
                match after.strip_prefix("#{") {
                    // A stored `\#{` is a typed literal `#{`.
                    Some(after_brace) => {
                        typed.push_str("#{");
                        rest = after_brace;
                    }
                    // Any other escape pair is typed as stored.
                    None => {
                        typed.push('\\');
                        match after.chars().next() {
                            Some(next) => {
                                typed.push(next);
                                rest = &after[next.len_utf8()..];
                            }
                            None => rest = after,
                        }
                    }
                }
            }
            '#' => match link_at(rest) {
                Some(LinkRef::Id(id, len)) => {
                    // A link is typed as the entry's current position, or `#?` when the
                    // entry no longer exists.
                    match session.position_of(EntryId(id)) {
                        Some(n) => {
                            typed.push('#');
                            typed.push_str(&n.to_string());
                        }
                        None => typed.push_str("#?"),
                    }
                    rest = &rest[len..];
                }
                Some(LinkRef::TooLarge(len)) => {
                    typed.push_str("#?");
                    rest = &rest[len..];
                }
                None => {
                    typed.push('#');
                    rest = &rest[1..];
                }
            },
            _ => {
                typed.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    typed
}

/// The author line that edits this stored comment: a `"` followed by its [`comment_typed`]
/// text.
pub fn comment_edit_line(stored: &str, session: &Session) -> String {
    let mut line = String::with_capacity(stored.len() + 1);
    line.push('"');
    line.push_str(&comment_typed(stored, session));
    line
}

/// The inline markup of a comment's text, read left to right into spans: escapes, links
/// and the bold and italic toggles.
fn parse_spans(text: &str) -> Vec<CommentSpan> {
    let mut spans = Vec::new();
    let mut run = String::new();
    let mut bold = false;
    let mut italic = false;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        match c {
            '\\' => {
                // An escape yields the next character literally; a lone trailing
                // backslash is a literal backslash.
                let after = &rest[1..];
                match after.chars().next() {
                    Some(next) => {
                        run.push(next);
                        rest = &after[next.len_utf8()..];
                    }
                    None => {
                        run.push('\\');
                        rest = after;
                    }
                }
            }
            '#' => match link_at(rest) {
                Some(LinkRef::Id(id, len)) => {
                    push_run(&mut spans, &mut run, bold, italic);
                    spans.push(CommentSpan::Link(EntryId(id)));
                    rest = &rest[len..];
                }
                // No link, or an id too large for `u64`: the `#` is literal text.
                _ => {
                    run.push('#');
                    rest = &rest[1..];
                }
            },
            '*' => {
                // `**` toggles bold and `*` italic, `**` tried first. A marker that
                // turns a style on counts only when the same marker appears again
                // later, unescaped; one that turns a style off always counts.
                let (marker, is_bold) = if rest.starts_with("**") {
                    ("**", true)
                } else {
                    ("*", false)
                };
                let style_on = if is_bold { bold } else { italic };
                if style_on || appears_later(&rest[marker.len()..], marker) {
                    push_run(&mut spans, &mut run, bold, italic);
                    if is_bold {
                        bold = !bold;
                    } else {
                        italic = !italic;
                    }
                } else {
                    // A marker that never closes is literal text.
                    run.push_str(marker);
                }
                rest = &rest[marker.len()..];
            }
            _ => {
                run.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    push_run(&mut spans, &mut run, bold, italic);
    spans
}

/// Ends the current run of text as a span, merging into the previous span when that is
/// text of the same style (a link between them keeps the runs apart). An empty run gives
/// no span.
fn push_run(spans: &mut Vec<CommentSpan>, run: &mut String, bold: bool, italic: bool) {
    if run.is_empty() {
        return;
    }
    let text = std::mem::take(run);
    match spans.last_mut() {
        Some(CommentSpan::Text {
            text: previous,
            bold: b,
            italic: i,
        }) if *b == bold && *i == italic => previous.push_str(&text),
        _ => spans.push(CommentSpan::Text { text, bold, italic }),
    }
}

/// Whether `marker` appears in `text` outside an escape pair: the lookahead that lets a
/// style marker turned on count only when the same marker closes it later.
fn appears_later(text: &str, marker: &str) -> bool {
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '\\' {
            // An escaped character is no marker.
            rest = &rest[1..];
            if let Some(next) = rest.chars().next() {
                rest = &rest[next.len_utf8()..];
            }
        } else if rest.starts_with(marker) {
            return true;
        } else {
            rest = &rest[c.len_utf8()..];
        }
    }
    false
}

/// The stored text of a comment's content: a position `#n` becomes the link `#{id}` of
/// the entry at that position, a typed `#{` becomes `\#{`, an escape pair is copied as
/// typed, and everything else is copied unchanged. `base` is the content's byte offset in
/// the original line, which the error span counts; the first position with no entry
/// fails.
fn store_content(content: &str, base: usize, session: &Session) -> Result<String, ParseError> {
    let mut stored = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(c) = rest.chars().next() {
        match c {
            '\\' => {
                // An escape pair is copied as typed and never interpreted.
                stored.push('\\');
                let after = &rest[1..];
                match after.chars().next() {
                    Some(next) => {
                        stored.push(next);
                        rest = &after[next.len_utf8()..];
                    }
                    None => rest = after,
                }
            }
            '#' => {
                let after = &rest[1..];
                if let Some(after_brace) = after.strip_prefix('{') {
                    // A typed `#{` is a literal, stored escaped so it does not read back
                    // as a link.
                    stored.push_str("\\#{");
                    rest = after_brace;
                } else if let Some((n, len)) = position_at(rest) {
                    match session.by_position(n) {
                        Some(entry) => {
                            stored.push_str("#{");
                            stored.push_str(&entry.id.0.to_string());
                            stored.push('}');
                        }
                        None => {
                            let start = base + content.len() - rest.len();
                            return Err(ParseError {
                                kind: ParseErrorKind::UnknownEntry(n),
                                span: start..start + len,
                                hint: None,
                            });
                        }
                    }
                    rest = &rest[len..];
                } else {
                    stored.push('#');
                    rest = after;
                }
            }
            _ => {
                stored.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    Ok(stored)
}

/// A `#{digits}` sequence at the start of a text.
enum LinkRef {
    /// A link to this entry id, with the byte length of the whole sequence.
    Id(u64, usize),
    /// Digits too large for a `u64` id, with the byte length of the whole sequence.
    TooLarge(usize),
}

/// Reads the `#{digits}` sequence at the start of `text` — `#`, `{`, one or more ASCII
/// digits, `}` — if there is one. The length counts the whole sequence.
fn link_at(text: &str) -> Option<LinkRef> {
    let rest = text.strip_prefix("#{")?;
    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 || !rest[digits..].starts_with('}') {
        return None;
    }
    let len = digits + 3;
    Some(match rest[..digits].parse::<u64>() {
        Ok(id) => LinkRef::Id(id, len),
        Err(_) => LinkRef::TooLarge(len),
    })
}

/// The `#digits` position at the start of `text`: the position and the byte length of `#`
/// plus its digits. The position is `usize::MAX` when the digits overflow `usize`, which
/// no entry has. `None` when `#` is not followed by an ASCII digit.
fn position_at(text: &str) -> Option<(usize, usize)> {
    let rest = text.strip_prefix('#')?;
    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let n = rest[..digits].parse::<usize>().unwrap_or(usize::MAX);
    Some((n, digits + 1))
}

/// Whether `text` ends with an odd run of backslashes, which escapes the character that
/// follows it.
fn ends_with_odd_backslashes(text: &str) -> bool {
    text.chars().rev().take_while(|c| *c == '\\').count() % 2 == 1
}
