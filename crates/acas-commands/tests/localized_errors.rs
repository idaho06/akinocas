//! The errors and hints built from typed values, in Spanish: parse and lex errors, their
//! hints, the input warnings, the plot and session file errors.

use acas_commands::{Action, AppState, CommandId, Lang, Registry, localize, update};
use acas_expr::DiagnosticKind;
use acas_expr::error::{Hint, ParseError, ParseErrorKind};
use acas_expr::lexer::LexErrorKind;
use acas_expr::parser::parse;
use acas_plot::PlotError;
use acas_session::{FileError, Provenance};

fn lex_kinds() -> Vec<LexErrorKind> {
    vec![
        LexErrorKind::UnexpectedChar('$'),
        LexErrorKind::BadNumber,
        LexErrorKind::InvalidDigit { base: 2 },
        LexErrorKind::MissingEntryNumber,
        LexErrorKind::AmbiguousSuperscript,
        LexErrorKind::TooManyBangs,
        LexErrorKind::NumberTooLarge,
        LexErrorKind::NameTooLong,
    ]
}

fn parse_kinds() -> Vec<ParseErrorKind> {
    let mut kinds = vec![
        ParseErrorKind::UnexpectedEnd,
        ParseErrorKind::UnexpectedToken,
        ParseErrorKind::ChainedRelation,
        ParseErrorKind::AmbiguousArgument,
        ParseErrorKind::MissingArgument,
        ParseErrorKind::DefineNotTopLevel,
        ParseErrorKind::BadDeclaration,
        ParseErrorKind::BadDefinitionTarget,
        ParseErrorKind::DuplicateParameter,
        ParseErrorKind::ReservedName,
        ParseErrorKind::UnknownEntry(7),
        ParseErrorKind::RelationOperand,
        ParseErrorKind::UnknownSign,
        ParseErrorKind::MixedRelations,
        ParseErrorKind::TooDeep,
        ParseErrorKind::ExpressionTooLarge,
        ParseErrorKind::BadLimitDirection,
        ParseErrorKind::ArgumentCount {
            name: "gcd".to_owned(),
            found: 3,
        },
        ParseErrorKind::ConditionNotRelation,
        ParseErrorKind::NotImplemented {
            name: "curl".to_owned(),
        },
    ];
    kinds.extend(lex_kinds().into_iter().map(ParseErrorKind::Lex));
    kinds
}

fn hints() -> Vec<Hint> {
    vec![
        Hint::WriteEither("sin(2x)".to_owned(), "sin(2)·x".to_owned()),
        Hint::Write("sin(-x)".to_owned()),
        Hint::DefinitionAlone,
        Hint::EntryRange { first: 1, last: 4 },
        Hint::NoEntries,
        Hint::ReservedConstant {
            name: "i".to_owned(),
            meaning: "the imaginary unit",
        },
    ]
}

fn diagnostics() -> Vec<DiagnosticKind> {
    let names = |names: &[&str]| DiagnosticKind::Subscript {
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    };
    vec![
        names(&["x_0"]),
        names(&["x_0", "y_1"]),
        DiagnosticKind::LogBase {
            call: "log(u, 10)".to_owned(),
        },
        DiagnosticKind::IndexSubscript {
            name: "a_k".to_owned(),
            index: "k".to_owned(),
        },
        DiagnosticKind::BooleanWord {
            word: "xor".to_owned(),
        },
        DiagnosticKind::BooleanWord {
            word: "not".to_owned(),
        },
    ]
}

/// The phrases the plot refuses with, besides the names of functions.
const PLOT_PHRASES: [&str; 9] = [
    "a region with `or`",
    "an integer parameter",
    "three or more variables",
    "a system of equations",
    "a malformed vector",
    "a vector with non-numeric bounds",
    "a zero step",
    "a vector of more than 1000 elements",
    "an empty vector",
];

fn plot_errors() -> Vec<PlotError> {
    let mut errors: Vec<PlotError> = PLOT_PHRASES
        .iter()
        .map(|p| PlotError::unsupported(p))
        .collect();
    errors.push(PlotError::unsupported("a malformed node"));
    errors.push(PlotError::FreeVariable("a".to_owned()));
    errors.push(PlotError::NotFinite);
    errors
}

#[test]
fn english_reads_as_each_value_displays() {
    for kind in parse_kinds() {
        assert_eq!(localize::parse_kind(Lang::En, &kind), kind.to_string());
    }
    for hint in hints() {
        assert_eq!(localize::hint(Lang::En, &hint), hint.to_string());
    }
    for kind in diagnostics() {
        assert_eq!(localize::diagnostic(Lang::En, &kind), kind.to_string());
    }
    for error in plot_errors() {
        assert_eq!(localize::plot_error(Lang::En, &error), error.to_string());
    }
}

#[test]
fn every_value_has_a_spanish_text() {
    for kind in parse_kinds() {
        assert_ne!(localize::parse_kind(Lang::Es, &kind), kind.to_string());
    }
    for hint in hints() {
        assert_ne!(localize::hint(Lang::Es, &hint), hint.to_string());
    }
    for kind in diagnostics() {
        assert_ne!(localize::diagnostic(Lang::Es, &kind), kind.to_string());
    }
    for error in plot_errors() {
        assert_ne!(localize::plot_error(Lang::Es, &error), error.to_string());
    }
}

#[test]
fn a_parse_error_keeps_its_span_and_its_values() {
    let error = ParseError {
        kind: ParseErrorKind::UnknownEntry(7),
        span: 0..2,
        hint: None,
    };
    assert_eq!(
        localize::parse_error(Lang::Es, &error),
        "no existe la entrada #7 en los bytes 0..2"
    );
    assert_eq!(localize::parse_error(Lang::En, &error), error.to_string());
}

#[test]
fn a_hint_and_a_plot_error_read_in_spanish() {
    assert_eq!(
        localize::hint(Lang::Es, &Hint::Write("sin(-x)".to_owned())),
        "escribe sin(-x)"
    );
    assert_eq!(
        localize::plot_error(Lang::Es, &PlotError::unsupported("erf")),
        "no se puede representar erf"
    );
}

#[test]
fn file_errors_translate_the_fixed_words_and_pass_details_through() {
    let newer = FileError::NewerVersion {
        found: 9,
        supported: 4,
    };
    assert_eq!(localize::file_error(Lang::En, &newer), newer.to_string());
    let spanish = localize::file_error(Lang::Es, &newer);
    assert!(
        spanish.contains('9') && spanish.contains("actualiza AkinoCAS"),
        "{spanish}"
    );
    let io = FileError::Io("permission denied".to_owned());
    assert_eq!(localize::file_error(Lang::Es, &io), "permission denied");
}

#[test]
fn a_form_field_shows_a_parse_error_in_spanish() {
    let registry = Registry::builtin().localized(Lang::Es);
    let mut state = AppState::new();
    state.system_lang = Lang::Es;
    let expr = parse("x", &state.session.parse_context()).expect("parses");
    let id = state.session.append(expr, None, Provenance::Authored);
    state.highlight = Some(id);
    let run = |state: &mut AppState, id: &str| {
        update(state, &registry, Action::Run(CommandId::new(id)));
    };
    run(&mut state, "algebra.simplify");
    update(&mut state, &registry, Action::FormEdit(0, "x +".to_owned()));
    run(&mut state, "form.submit");
    let error = state.form.as_ref().expect("a form is open").fields[0]
        .error
        .clone()
        .expect("an error");
    assert!(
        error.starts_with("la entrada termina antes de tiempo"),
        "{error}"
    );
}

#[test]
fn the_warnings_about_unknown_calls_read_in_spanish() {
    let state = AppState::new();
    let ctx = state.session.parse_context();
    let warnings = |lang| {
        acas_commands::library::call_warnings_in(
            lang,
            &ctx,
            "f(x) + g(a, b) + heron(3, 4, 5)",
            None,
        )
    };
    let (english, spanish) = (warnings(Lang::En), warnings(Lang::Es));
    assert_eq!(
        spanish.product,
        ["`f` no es una función, así que `f(x)` es un producto"]
    );
    assert_eq!(english.product.len(), 1);
    assert!(
        spanish.hint[0]
            .starts_with("¿querías la función `heron`? Cárgala desde Biblioteca ▸ Geometría ▸ "),
        "{:?}",
        spanish.hint
    );
    assert_eq!(
        spanish.hint[1],
        "`g` no es una función; defínela con `g(a, b) := …`"
    );
}

#[test]
fn a_preferences_file_with_mistakes_is_reported_in_spanish() {
    let text = "[appearance]\nmath_size = 999\ntheme = \"blue\"\n";
    let (_, issues) = acas_commands::Preferences::read_toml(text);
    let spanish: Vec<String> = issues.iter().map(|issue| issue.render(Lang::Es)).collect();
    assert_eq!(
        spanish,
        [
            "preferencias: math_size: 999 no está en 10..=48",
            "preferencias: theme: \"blue\" no es un nombre conocido",
        ]
    );
}
