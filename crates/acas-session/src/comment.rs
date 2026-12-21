//! Comment markup: reading a stored comment into its size, alignment, text and links,
//! classifying an author line as a comment, showing a stored comment as the text that
//! types it, and storing a plain text as markup.
//!
//! A comment is one string with a small markdown-like markup. Links are stored as entry
//! ids (`#{12}`), so they survive insertions and deletions, and are shown and typed as
//! the entry's current position (`#n`); a link whose entry was deleted reads `#?`.
//! Style markers (`**` bold, `*` italic) format only where they touch the word they
//! mark; a marker anywhere else is plain text.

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
/// (`**`) and italic (`*`) markers, which format only where they touch the word they mark
/// (see `parse_spans`).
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
        Some(inner) => (CommentAlign::Center, inner),
        None => (CommentAlign::Left, rest),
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
/// ([`Session::position_label`]), or `#?` when the entry was deleted, and a stored
/// `\#{` is typed as a literal `#{`. Every other escape pair and character is copied as
/// stored, so typing the result stores the same text again.
pub fn comment_typed(stored: &str, session: &Session) -> String {
    let mut typed = String::with_capacity(stored.len());
    let mut rest = stored;
    while let Some(c) = rest.chars().next() {
        match c {
            '\\' => {
                if let Some(after_brace) = rest.strip_prefix("\\#{") {
                    // A stored `\#{` is a typed literal `#{`.
                    typed.push_str("#{");
                    rest = after_brace;
                } else {
                    // Any other escape pair is typed as stored.
                    typed.push('\\');
                    let (escaped, after_pair) = escape_pair(rest);
                    if let Some(c) = escaped {
                        typed.push(c);
                    }
                    rest = after_pair;
                }
            }
            '#' => match link_at(rest) {
                Some(LinkRef::Id(id, len)) => {
                    // A link is typed as the entry's current position, or `#?` when the
                    // entry was deleted.
                    typed.push_str(&session.position_label(id));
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

/// The stored markup of a comment that reads as `text`, unformatted and without links: the
/// characters that markup gives a meaning are escaped, and so are quotes, which the author line
/// takes as closing a comment. A comment is one line that does not end with a space, so control
/// characters become spaces and the end is trimmed.
pub fn plain_comment(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut stored = String::with_capacity(spaced.len());
    for (index, c) in spaced.trim_end().char_indices() {
        // A `-` means something only at the start, where `->` centers the comment.
        if matches!(c, '\\' | '*' | '#' | '"') || (index == 0 && c == '-') {
            stored.push('\\');
        }
        stored.push(c);
    }
    stored
}

/// The inline markup of a comment's text, read left to right into spans: escapes, links
/// and the bold and italic markers, `**` tried first. A marker toggles its style only
/// where it touches the word it marks, judged by the source characters as written around
/// it: `prev` tracks the character before the rest of the text (the character an escape
/// produced, a link's closing `}`, a marker run's `*`, or the plain character itself),
/// and the character after a marker is the next one as written. Turning a style on needs
/// `can_open` plus a later occurrence of the same marker that `closes_later` finds able
/// to close it; turning a style off needs `can_close`, so a style never nests with
/// itself. Any other marker is literal text.
fn parse_spans(text: &str) -> Vec<CommentSpan> {
    let mut spans = Vec::new();
    let mut run = String::new();
    let mut bold = false;
    let mut italic = false;
    let mut rest = text;
    // The source character before `rest`, which a marker's `before` test reads.
    let mut prev: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        match c {
            '\\' => {
                // An escape yields the next character literally; a lone trailing
                // backslash is a literal backslash. The yielded character is the source
                // character before what follows.
                let (escaped, after) = escape_pair(rest);
                let yielded = escaped.unwrap_or('\\');
                run.push(yielded);
                prev = Some(yielded);
                rest = after;
            }
            '#' => match link_at(rest) {
                Some(LinkRef::Id(id, len)) => {
                    push_run(&mut spans, &mut run, bold, italic);
                    spans.push(CommentSpan::Link(id));
                    // The link's closing `}` is the source character before what follows.
                    prev = Some('}');
                    rest = &rest[len..];
                }
                // No link, or an id too large for `u64`: the `#` is literal text.
                _ => {
                    run.push('#');
                    prev = Some('#');
                    rest = &rest[1..];
                }
            },
            '*' => {
                // `**` toggles bold and `*` italic, `**` tried first. The marker reads
                // the source characters as written around it: `prev` before it and the
                // next character after it.
                let (marker, is_bold) = if rest.starts_with("**") {
                    ("**", true)
                } else {
                    ("*", false)
                };
                let after_marker = &rest[marker.len()..];
                let after = after_marker.chars().next();
                let style_on = if is_bold { bold } else { italic };
                let toggles = if style_on {
                    can_close(prev, after)
                } else {
                    can_open(prev, after) && closes_later(after_marker, marker)
                };
                if toggles {
                    push_run(&mut spans, &mut run, bold, italic);
                    if is_bold {
                        bold = !bold;
                    } else {
                        italic = !italic;
                    }
                } else {
                    // A marker that does not touch its word is literal text.
                    run.push_str(marker);
                }
                // A marker run's last source character is `*`.
                prev = Some('*');
                rest = after_marker;
            }
            _ => {
                run.push(c);
                prev = Some(c);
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

/// The escape pair at the start of `rest`, which begins with `\`: the escaped character
/// (`None` when the backslash is the last character) and the text after the pair.
fn escape_pair(rest: &str) -> (Option<char>, &str) {
    let mut chars = rest.chars();
    chars.next(); // the leading backslash, already matched by the caller
    (chars.next(), chars.as_str())
}

/// Whether a marker with `before` and `after` as the source characters around it can open
/// a style: the character before it is none or not alphanumeric, so the marker touches
/// the word from outside it, and the character after it is some non-whitespace character,
/// so the word starts right at the marker.
fn can_open(before: Option<char>, after: Option<char>) -> bool {
    before.is_none_or(|c| !c.is_alphanumeric()) && after.is_some_and(|c| !c.is_whitespace())
}

/// Whether a marker with `before` and `after` as the source characters around it can close
/// a style: the character before it is some non-whitespace character, so the word ends
/// right at the marker, and the character after it is none or not alphanumeric, so the
/// marker touches the word from outside it.
fn can_close(before: Option<char>, after: Option<char>) -> bool {
    before.is_some_and(|c| !c.is_whitespace()) && after.is_none_or(|c| !c.is_alphanumeric())
}

/// Whether `marker` occurs in `text` outside an escape pair at a position where it can
/// close a style — the lookahead that lets a marker turned on count only when the same
/// marker closes it later. The scan reads `text` as the inline scanner does (`**` before
/// `*`, escape pairs skipped, each marker run one unit) and applies `can_close` to every
/// occurrence of `marker` with its own source characters. It starts just after a marker,
/// so the source character before `text` is that marker's last `*`.
fn closes_later(text: &str, marker: &str) -> bool {
    let mut rest = text;
    let mut prev = Some('*');
    while let Some(c) = rest.chars().next() {
        if c == '\\' {
            // An escaped character is no marker; it is the source character before what
            // follows.
            let (escaped, after) = escape_pair(rest);
            prev = Some(escaped.unwrap_or('\\'));
            rest = after;
        } else if c == '*' {
            // A marker run is read as one unit, `**` before `*`, as the inline scanner
            // reads it.
            let unit = if rest.starts_with("**") { "**" } else { "*" };
            let after_unit = &rest[unit.len()..];
            if unit == marker && can_close(prev, after_unit.chars().next()) {
                return true;
            }
            prev = Some('*');
            rest = after_unit;
        } else {
            prev = Some(c);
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
                let (escaped, after) = escape_pair(rest);
                if let Some(c) = escaped {
                    stored.push(c);
                }
                rest = after;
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
    /// A link to this entry, with the byte length of the whole sequence.
    Id(EntryId, usize),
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
        Ok(id) => LinkRef::Id(EntryId(id), len),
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
