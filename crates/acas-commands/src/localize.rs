//! The text of errors and hints that other crates give as typed values, in the interface
//! language. Each value's own `Display` is the English text and stands in for a message the
//! catalog lacks; details that come from the operating system or a parser stay as they are.

use crate::HelpPage;
use acas_expr::error::{Hint, ParseError, ParseErrorKind};
use acas_expr::lexer::LexErrorKind;
use acas_expr::{DiagnosticKind, ProductCall};
use acas_i18n::{Lang, format_or, prose, text_or};
use acas_plot::PlotError;
use acas_session::{EditError, FileError};

/// What a parse error says, without its place.
pub fn parse_kind(lang: Lang, kind: &ParseErrorKind) -> String {
    let english = kind.to_string();
    let plain = |id: &str| text_or(lang, id, &english);
    match kind {
        ParseErrorKind::Lex(kind) => lex_kind(lang, kind),
        ParseErrorKind::UnexpectedEnd => plain("msg-parse-unexpected-end"),
        ParseErrorKind::UnexpectedToken => plain("msg-parse-unexpected-token"),
        ParseErrorKind::ChainedRelation => plain("msg-parse-chained-relation"),
        ParseErrorKind::AmbiguousArgument => plain("msg-parse-ambiguous-argument"),
        ParseErrorKind::MissingArgument => plain("msg-parse-missing-argument"),
        ParseErrorKind::DefineNotTopLevel => plain("msg-parse-define-not-top-level"),
        ParseErrorKind::BadDeclaration => plain("msg-parse-bad-declaration"),
        ParseErrorKind::BadDefinitionTarget => plain("msg-parse-bad-definition-target"),
        ParseErrorKind::DuplicateParameter => plain("msg-parse-duplicate-parameter"),
        ParseErrorKind::ReservedName => plain("msg-parse-reserved-name"),
        ParseErrorKind::UnknownEntry(n) => {
            let n = n.to_string();
            format_or(lang, "msg-parse-unknown-entry", &[("n", &n)], &english)
        }
        ParseErrorKind::RelationOperand => plain("msg-parse-relation-operand"),
        ParseErrorKind::UnknownSign => plain("msg-parse-unknown-sign"),
        ParseErrorKind::MixedRelations => plain("msg-parse-mixed-relations"),
        ParseErrorKind::TooDeep => plain("msg-parse-too-deep"),
        ParseErrorKind::ExpressionTooLarge => plain("msg-parse-too-large"),
        ParseErrorKind::BadLimitDirection => plain("msg-parse-limit-direction"),
        ParseErrorKind::ArgumentCount { name, found } => {
            let found = found.to_string();
            format_or(
                lang,
                "msg-parse-argument-count",
                &[("name", name), ("found", &found)],
                &english,
            )
        }
        ParseErrorKind::ConditionNotRelation => plain("msg-parse-condition-not-relation"),
        ParseErrorKind::NotACondition => plain("msg-parse-not-a-condition"),
        ParseErrorKind::NotImplemented { name } => format_or(
            lang,
            "msg-parse-not-implemented",
            &[("name", name)],
            &english,
        ),
    }
}

fn lex_kind(lang: Lang, kind: &LexErrorKind) -> String {
    let english = kind.to_string();
    let plain = |id: &str| text_or(lang, id, &english);
    match kind {
        LexErrorKind::UnexpectedChar(character) => {
            let character = format!("{character:?}");
            format_or(
                lang,
                "msg-lex-unexpected-character",
                &[("character", &character)],
                &english,
            )
        }
        LexErrorKind::BadNumber => plain("msg-lex-bad-number"),
        LexErrorKind::InvalidDigit { base } => {
            let base = base.to_string();
            format_or(lang, "msg-lex-invalid-digit", &[("base", &base)], &english)
        }
        LexErrorKind::MissingEntryNumber => plain("msg-lex-missing-entry-number"),
        LexErrorKind::AmbiguousSuperscript => plain("msg-lex-superscript"),
        LexErrorKind::TooManyBangs => plain("msg-lex-bangs"),
        LexErrorKind::NumberTooLarge => plain("msg-lex-number-too-large"),
        LexErrorKind::NameTooLong => plain("msg-lex-name-too-long"),
    }
}

/// A parse error as its `Display` writes it: what it says and, for most kinds, where.
pub fn parse_error(lang: Lang, error: &ParseError) -> String {
    let kind = parse_kind(lang, &error.kind);
    if matches!(error.kind, ParseErrorKind::NotImplemented { .. }) {
        return kind;
    }
    let (start, end) = (error.span.start.to_string(), error.span.end.to_string());
    format_or(
        lang,
        "msg-parse-at",
        &[("error", &kind), ("start", &start), ("end", &end)],
        &error.to_string(),
    )
}

/// The suggestion of a parse error.
pub fn hint(lang: Lang, hint: &Hint) -> String {
    let english = hint.to_string();
    match hint {
        Hint::WriteEither(first, second) => format_or(
            lang,
            "msg-hint-write-either",
            &[("first", first), ("second", second)],
            &english,
        ),
        Hint::Write(reading) => {
            format_or(lang, "msg-hint-write", &[("reading", reading)], &english)
        }
        Hint::DefinitionAlone => text_or(lang, "msg-hint-definition-alone", &english),
        Hint::EntryRange { first, last } => {
            let (first, last) = (first.to_string(), last.to_string());
            format_or(
                lang,
                "msg-hint-entry-range",
                &[("first", &first), ("last", &last)],
                &english,
            )
        }
        Hint::NoEntries => text_or(lang, "msg-hint-no-entries", &english),
        Hint::ReservedConstant { name, meaning } => {
            let meaning = prose(lang, "constant", meaning);
            format_or(
                lang,
                "msg-hint-reserved-constant",
                &[("name", name), ("meaning", &meaning)],
                &english,
            )
        }
    }
}

/// A warning about an input that parses.
pub fn diagnostic(lang: Lang, kind: &DiagnosticKind) -> String {
    let english = kind.to_string();
    match kind {
        DiagnosticKind::Subscript { names } => {
            let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            match quoted.as_slice() {
                [] => english,
                [one] => format_or(lang, "msg-warn-subscript", &[("name", one)], &english),
                [rest @ .., last] => {
                    let rest = rest.join(", ");
                    format_or(
                        lang,
                        "msg-warn-subscripts",
                        &[("names", &rest), ("last", last)],
                        &english,
                    )
                }
            }
        }
        DiagnosticKind::LogBase { call } => {
            format_or(lang, "msg-warn-log-base", &[("call", call)], &english)
        }
        DiagnosticKind::IndexSubscript { name, index } => format_or(
            lang,
            "msg-warn-index-subscript",
            &[("name", name), ("index", index)],
            &english,
        ),
        DiagnosticKind::BooleanWord { word } => {
            let id = match word.as_str() {
                "xor" => "msg-warn-xor",
                _ => "msg-warn-not",
            };
            format_or(lang, id, &[], &english)
        }
    }
}

/// The warning of a call of a name that is no function.
pub fn product(lang: Lang, call: &ProductCall) -> String {
    let english = call.to_string();
    let id = match (call.several, call.definable) {
        (true, false) => "msg-warn-define-first",
        (true, true) => "msg-warn-define-with",
        (false, _) => "msg-warn-product",
    };
    format_or(
        lang,
        id,
        &[
            ("name", &call.name),
            ("call", &call.call),
            ("args", &call.args),
        ],
        &english,
    )
}

/// Why an expression cannot be plotted.
pub fn plot_error(lang: Lang, error: &PlotError) -> String {
    let english = error.to_string();
    match error {
        // What cannot be plotted is a phrase or a function's name, which has no message and
        // stays as it is.
        PlotError::Unsupported(what) => {
            let what = prose(lang, "plot", what);
            format_or(lang, "msg-plot-unsupported", &[("what", &what)], &english)
        }
        PlotError::FreeVariable(name) => {
            format_or(lang, "msg-plot-free-variable", &[("name", name)], &english)
        }
        PlotError::NotFinite => text_or(lang, "msg-plot-not-finite", &english),
    }
}

/// Why an edit of the session's entries is refused, in `lang`.
#[must_use]
pub fn edit_error(lang: Lang, error: &EditError) -> String {
    let id = match error {
        EditError::NoSuchPosition(_) => "msg-edit-no-position",
        EditError::NoSuchEntry(_) => "msg-edit-no-entry",
        EditError::NotAComment(_) => "msg-edit-not-comment",
        EditError::NoSuchCurve(_) => "msg-edit-no-curve",
    };
    acas_i18n::text_or(lang, id, &error.to_string())
}

/// Why a session file cannot be read or written.
pub fn file_error(lang: Lang, error: &FileError) -> String {
    let english = error.to_string();
    match error {
        FileError::Invalid(_) | FileError::Io(_) => english,
        FileError::WrongFormat(found) => {
            let found = format!("{found:?}");
            format_or(
                lang,
                "msg-file-wrong-format",
                &[("found", &found)],
                &english,
            )
        }
        FileError::NewerVersion { found, supported } => {
            let (found, supported) = (found.to_string(), supported.to_string());
            format_or(
                lang,
                "msg-file-newer-version",
                &[("found", &found), ("supported", &supported)],
                &english,
            )
        }
        FileError::UnknownVersion(found) => {
            let found = found.to_string();
            let read = acas_session::FORMAT_VERSION.to_string();
            format_or(
                lang,
                "msg-file-unknown-version",
                &[("found", &found), ("read", &read)],
                &english,
            )
        }
        FileError::DuplicateId(id) => {
            let id = format!("{id:?}");
            format_or(lang, "msg-file-duplicate-id", &[("id", &id)], &english)
        }
        FileError::Plot(detail) => {
            format_or(lang, "msg-file-plot", &[("detail", detail)], &english)
        }
        FileError::Serialize(detail) => {
            format_or(lang, "msg-file-serialize", &[("detail", detail)], &english)
        }
    }
}

/// `Open: <why>`, the refusal of a session file that cannot be read.
#[must_use]
pub fn open_failed(lang: Lang, error: &FileError) -> String {
    let reason = file_error(lang, error);
    format_or(
        lang,
        "msg-open-failed",
        &[("reason", &reason)],
        &format!("Open: {reason}"),
    )
}

/// A help page in `lang`: its title, headings, descriptions and each row's label and detail,
/// found by their English. The typed text of a row, and whatever has no translation, stay.
pub fn page(mut page: HelpPage, lang: Lang) -> HelpPage {
    if lang == Lang::En {
        return page;
    }
    let translate = |english: &mut String| {
        if !english.is_empty() {
            *english = prose(lang, "help", english);
        }
    };
    translate(&mut page.title);
    for section in &mut page.sections {
        translate(&mut section.heading);
        translate(&mut section.description);
        for row in &mut section.rows {
            translate(&mut row.label);
            translate(&mut row.detail);
        }
    }
    page
}
