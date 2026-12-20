//! Comment markup and links: reading a stored comment, classifying an author line as a comment,
//! and showing a stored comment as typed text, with `#n` links stored as entry ids.

use acas_expr::{ParseError, ParseErrorKind};
use acas_session::{
    CommentAlign, CommentDoc, CommentSize, CommentSpan, EntryId, Session, comment_edit_line,
    comment_line, comment_typed, parse_comment,
};

/// A session of `n` comments with the ids 1..=n, so `#k` is the entry with id `k`.
fn session_of(n: usize) -> Session {
    let mut s = Session::new();
    for k in 1..=n {
        s.append_comment(format!("c{k}"));
    }
    s
}

fn text(t: &str) -> CommentSpan {
    span(t, false, false)
}

fn bold(t: &str) -> CommentSpan {
    span(t, true, false)
}

fn italic(t: &str) -> CommentSpan {
    span(t, false, true)
}

fn both(t: &str) -> CommentSpan {
    span(t, true, true)
}

fn span(t: &str, bold: bool, italic: bool) -> CommentSpan {
    CommentSpan::Text {
        text: t.to_string(),
        bold,
        italic,
    }
}

fn link(id: u64) -> CommentSpan {
    CommentSpan::Link(EntryId(id))
}

fn doc(size: CommentSize, align: CommentAlign, spans: Vec<CommentSpan>) -> CommentDoc {
    CommentDoc { size, align, spans }
}

fn plain(spans: Vec<CommentSpan>) -> CommentDoc {
    doc(CommentSize::Normal, CommentAlign::Left, spans)
}

/// The stored text of `line`, which must be a valid non-error comment.
fn stored(line: &str, session: &Session) -> String {
    comment_line(line, session)
        .expect("a comment")
        .expect("no error")
}

/// The error of `line`, which must be a comment with a link error.
fn error_of(line: &str, session: &Session) -> ParseError {
    comment_line(line, session)
        .expect("a comment")
        .expect_err("an error")
}

// ---------------------------------------------------------------- parse_comment: size, alignment

#[test]
fn sizes_and_alignments_are_read_from_the_stored_text() {
    use CommentAlign::{Center, Left};
    use CommentSize::{Large, Medium, Normal};
    for (stored, expected) in [
        ("plain", doc(Normal, Left, vec![text("plain")])),
        ("# Title", doc(Large, Left, vec![text("Title")])),
        ("## Sub", doc(Medium, Left, vec![text("Sub")])),
        ("->Title<-", doc(Normal, Center, vec![text("Title")])),
        ("# ->Title<-", doc(Large, Center, vec![text("Title")])),
        ("## ->Sub<-", doc(Medium, Center, vec![text("Sub")])),
        ("->a<-  ", doc(Normal, Center, vec![text("a")])),
        ("-><-", doc(Normal, Center, vec![])),
        ("", doc(Normal, Left, vec![])),
        ("# ", doc(Large, Left, vec![])),
    ] {
        assert_eq!(parse_comment(stored), expected, "{stored:?}");
    }
}

#[test]
fn text_that_only_looks_like_a_size_or_alignment_is_literal() {
    use CommentAlign::{Center, Left};
    use CommentSize::Normal;
    for (stored, expected) in [
        ("### x", doc(Normal, Left, vec![text("### x")])),
        ("#x", doc(Normal, Left, vec![text("#x")])),
        ("#", doc(Normal, Left, vec![text("#")])),
        ("->x", doc(Normal, Left, vec![text("->x")])),
        ("->", doc(Normal, Left, vec![text("->")])),
        ("<-x->", doc(Normal, Left, vec![text("<-x->")])),
        ("a ->b<-", doc(Normal, Left, vec![text("a ->b<-")])),
        ("->b<-", doc(Normal, Center, vec![text("b")])),
    ] {
        assert_eq!(parse_comment(stored), expected, "{stored:?}");
    }
}

#[test]
fn a_link_after_the_hash_is_not_a_size_prefix() {
    assert_eq!(parse_comment("#{1} x"), plain(vec![link(1), text(" x")]));
}

// ---------------------------------------------------------------- parse_comment: inline

#[test]
fn bold_and_italic_are_read_from_the_markers() {
    for (stored, expected) in [
        ("a **b** c", vec![text("a "), bold("b"), text(" c")]),
        ("a *b* c", vec![text("a "), italic("b"), text(" c")]),
        ("***x***", vec![both("x")]),
        ("**a *b* c**", vec![bold("a "), both("b"), bold(" c")]),
        ("*a **b** c*", vec![italic("a "), both("b"), italic(" c")]),
        ("**a** and **b**", vec![bold("a"), text(" and "), bold("b")]),
    ] {
        assert_eq!(parse_comment(stored), plain(expected), "{stored:?}");
    }
}

#[test]
fn a_marker_that_never_closes_is_literal() {
    for (stored, expected) in [
        ("**a", vec![text("**a")]),
        ("*a", vec![text("*a")]),
        ("a * b", vec![text("a * b")]),
        ("**a** *b", vec![bold("a"), text(" *b")]),
    ] {
        assert_eq!(parse_comment(stored), plain(expected), "{stored:?}");
    }
}

#[test]
fn a_marker_inside_or_between_words_is_plain_text() {
    for stored in [
        "6*x^2 + 11*x",
        "2 * 3 * 4",
        "a*b*c",
        "3**2 + 4**2",
        "x*y + z*w",
        "* a*",
        "*b*s",
        "**a**b",
        "α*β*γ",
    ] {
        assert_eq!(
            parse_comment(stored),
            plain(vec![text(stored)]),
            "{stored:?}"
        );
    }
}

#[test]
fn a_marker_that_touches_its_word_still_formats() {
    for (stored, expected) in [
        ("a *b* c", vec![text("a "), italic("b"), text(" c")]),
        ("(*b*)", vec![text("("), italic("b"), text(")")]),
        ("*b*,", vec![italic("b"), text(",")]),
        ("**b**.", vec![bold("b"), text(".")]),
        ("*a * b*", vec![italic("a * b")]),
        ("**3*x** is bold", vec![bold("3*x"), text(" is bold")]),
        (
            "f(x) = 6*x^2 and *this* matters",
            vec![text("f(x) = 6*x^2 and "), italic("this"), text(" matters")],
        ),
        (
            "ángulo **α** y *β*",
            vec![text("ángulo "), bold("α"), text(" y "), italic("β")],
        ),
    ] {
        assert_eq!(parse_comment(stored), plain(expected), "{stored:?}");
    }
}

#[test]
fn a_backslash_makes_the_next_character_literal() {
    for (stored, expected) in [
        (r"a\*b", vec![text("a*b")]),
        (r"x \*y\* z", vec![text("x *y* z")]),
        (r"\#3", vec![text("#3")]),
        (r"\\", vec![text(r"\")]),
        (r#"\""#, vec![text("\"")]),
        (r"\#{1}", vec![text("#{1}")]),
        (r"a\", vec![text(r"a\")]),
        (r"**a\***", vec![bold("a*")]),
    ] {
        assert_eq!(parse_comment(stored), plain(expected), "{stored:?}");
    }
}

#[test]
fn stored_links_are_read_as_entry_ids() {
    for (stored, expected) in [
        ("see #{12}", vec![text("see "), link(12)]),
        ("#{3}", vec![link(3)]),
        ("#{1}#{2}", vec![link(1), link(2)]),
        ("**#{3}**", vec![link(3)]),
        ("**see #{3}**", vec![bold("see "), link(3)]),
    ] {
        assert_eq!(parse_comment(stored), plain(expected), "{stored:?}");
    }
}

#[test]
fn a_brace_without_digits_and_a_closing_brace_is_literal() {
    for stored in ["a #{ b", "#{x}", "#{}", "#{5", "a #{ 5}"] {
        assert_eq!(
            parse_comment(stored),
            plain(vec![text(stored)]),
            "{stored:?}"
        );
    }
}

#[test]
fn non_ascii_text_is_kept() {
    assert_eq!(
        parse_comment("ángulo **α**"),
        plain(vec![text("ángulo "), bold("α")])
    );
}

// ---------------------------------------------------------------- comment_line: classification

#[test]
fn a_line_without_a_leading_quote_is_not_a_comment() {
    let s = session_of(2);
    for line in ["x + 1", "  x", "", "   ", "a \"b\"", "#1"] {
        assert_eq!(comment_line(line, &s), None, "{line:?}");
    }
}

#[test]
fn a_leading_quote_after_whitespace_makes_a_comment() {
    let s = session_of(0);
    for (line, expected) in [
        ("\"Note", "Note"),
        ("\"Note\"", "Note"),
        ("  \"Note", "Note"),
        ("\"Note  ", "Note"),
        ("\"Note\"  ", "Note"),
        ("\"a **b**", "a **b**"),
        ("\"a*b*", "a*b*"),
        ("\"# Title", "# Title"),
    ] {
        assert_eq!(stored(line, &s), expected, "{line:?}");
    }
}

#[test]
fn an_empty_comment_is_an_empty_string() {
    let s = session_of(0);
    for line in ["\"", "\"   ", "  \"", "\"\"", "\" \""] {
        assert_eq!(comment_line(line, &s), Some(Ok(String::new())), "{line:?}");
    }
}

#[test]
fn only_one_unescaped_closing_quote_is_removed() {
    let s = session_of(0);
    for (line, expected) in [
        (r#""a\""#, r#"a\""#),
        (r#""a\\""#, r"a\\"),
        (r#""a"""#, "a\""),
        (r#""say \"hi\""#, r#"say \"hi\""#),
    ] {
        assert_eq!(stored(line, &s), expected, "{line:?}");
    }
}

#[test]
fn an_optional_closing_quote_gives_the_same_comment() {
    let s = session_of(3);
    for (open, closed) in [("\"a", "\"a\""), ("\"see #2", "\"see #2\"")] {
        assert_eq!(stored(open, &s), stored(closed, &s), "{open:?}");
    }
}

// ---------------------------------------------------------------- comment_line: links

#[test]
fn a_typed_position_is_stored_as_the_entry_id() {
    let s = session_of(3);
    for (line, expected) in [
        ("\"see #1", "see #{1}"),
        ("\"#2 and #3", "#{2} and #{3}"),
        ("\"a#1b", "a#{1}b"),
        ("\"x #3.", "x #{3}."),
        ("\"see #1\"", "see #{1}"),
    ] {
        assert_eq!(stored(line, &s), expected, "{line:?}");
    }
}

#[test]
fn a_position_is_resolved_to_the_id_at_that_position() {
    let mut s = session_of(3);
    s.move_to(EntryId(3), 1).expect("moves");
    // The entries are now c3, c1, c2: #1 is id 3, #2 is id 1.
    assert_eq!(stored("\"#1 #2 #3", &s), "#{3} #{1} #{2}");
}

#[test]
fn an_escaped_hash_is_not_a_link() {
    let s = session_of(3);
    for (line, expected) in [
        (r#""\#3"#, r"\#3"),
        (r#""a \#1 b"#, r"a \#1 b"),
        (r#""\\#3"#, r"\\#{3}"),
    ] {
        assert_eq!(stored(line, &s), expected, "{line:?}");
    }
}

#[test]
fn a_typed_hash_and_brace_is_stored_escaped() {
    let s = session_of(3);
    for (line, expected) in [
        ("\"a #{ b", r"a \#{ b"),
        ("\"#{3}", r"\#{3}"),
        ("\"#{", r"\#{"),
    ] {
        assert_eq!(stored(line, &s), expected, "{line:?}");
    }
}

#[test]
fn a_position_with_no_entry_is_an_unknown_entry_error() {
    let s = session_of(3);
    for (line, n, span) in [
        ("\"#9", 9, 1..3),
        ("\"#0", 0, 1..3),
        ("\"see #4 and #1", 4, 5..7),
        ("\"#9\"", 9, 1..3),
        ("  \"x #9", 9, 5..7),
        ("\"#10", 10, 1..4),
        ("\"ángulo #9", 9, 9..11),
    ] {
        let error = error_of(line, &s);
        assert_eq!(error.kind, ParseErrorKind::UnknownEntry(n), "{line:?}");
        assert_eq!(error.span, span, "{line:?}");
    }
}

#[test]
fn a_position_too_large_for_usize_is_an_unknown_entry_error() {
    let s = session_of(3);
    let line = "\"#99999999999999999999999999";
    let error = error_of(line, &s);
    assert_eq!(error.kind, ParseErrorKind::UnknownEntry(usize::MAX));
    assert_eq!(error.span, 1..line.len());
}

#[test]
fn the_first_unknown_position_is_the_one_reported() {
    let s = session_of(2);
    let error = error_of("\"#5 #7", &s);
    assert_eq!(error.kind, ParseErrorKind::UnknownEntry(5));
    assert_eq!(error.span, 1..3);
}

// ---------------------------------------------------------------- comment_typed and the edit line

#[test]
fn a_stored_link_is_typed_as_its_current_position() {
    let mut s = session_of(3);
    assert_eq!(comment_typed("see #{2} and #{3}", &s), "see #2 and #3");
    s.move_to(EntryId(3), 1).expect("moves");
    assert_eq!(comment_typed("see #{2} and #{3}", &s), "see #3 and #1");
    s.delete(EntryId(1)).expect("deletes");
    // The entries are now c3, c2.
    assert_eq!(comment_typed("see #{2} and #{3}", &s), "see #2 and #1");
}

#[test]
fn a_deleted_target_is_typed_as_a_question_mark_and_undo_brings_it_back() {
    let mut s = session_of(3);
    s.delete(EntryId(2)).expect("deletes");
    assert_eq!(comment_typed("a #{2} b #{3}", &s), "a #? b #2");
    assert!(s.undo());
    assert_eq!(comment_typed("a #{2} b #{3}", &s), "a #2 b #3");
}

#[test]
fn a_link_to_an_id_that_never_existed_is_typed_as_a_question_mark() {
    let s = session_of(2);
    assert_eq!(comment_typed("#{99}", &s), "#?");
}

#[test]
fn typed_text_keeps_the_markup_and_unescapes_only_a_literal_hash_and_brace() {
    let s = session_of(2);
    for (stored, expected) in [
        ("**b** *i* # x", "**b** *i* # x"),
        (r"a\*b", r"a\*b"),
        (r"\#3", r"\#3"),
        (r"\\#{2}", r"\\#2"),
        (r"a \#{ b", "a #{ b"),
        ("ángulo #{1}", "ángulo #1"),
    ] {
        assert_eq!(comment_typed(stored, &s), expected, "{stored:?}");
    }
}

#[test]
fn the_edit_line_is_the_typed_text_after_a_quote() {
    let s = session_of(2);
    assert_eq!(comment_edit_line("see #{2}", &s), "\"see #2");
    assert_eq!(comment_edit_line("", &s), "\"");
}

#[test]
fn typing_the_edit_line_back_gives_the_same_stored_text() {
    let mut s = session_of(4);
    s.move_to(EntryId(4), 2).expect("moves");
    for stored_text in [
        "plain",
        "# **Title** with #{1}",
        "->centered #{2} and #{4}<-",
        r"literal \#{ and \#3 and \* and \\",
        r"\\#{3}",
        "ángulo *α* #{3}",
        "",
    ] {
        let line = comment_edit_line(stored_text, &s);
        assert_eq!(stored(&line, &s), stored_text, "{stored_text:?}");
    }
}
