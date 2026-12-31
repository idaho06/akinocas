//! The message catalogs: lookup by language, the English fallback, arguments, the choice of
//! language from a system locale, and the consistency of the `.ftl` files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use acas_i18n::{Lang, attribute, format_or, has, ids, text, text_or};

#[test]
fn a_spanish_message_and_its_attribute_are_found() {
    assert_eq!(
        text(Lang::Es, "cmd-calculus-diff").as_deref(),
        Some("Derivar")
    );
    assert_eq!(
        attribute(Lang::Es, "cmd-calculus-diff", "description").as_deref(),
        Some("Derivar la parte seleccionada.")
    );
    assert!(has(Lang::Es, "cmd-calculus-diff"));
}

#[test]
fn an_unknown_message_or_attribute_is_none() {
    assert_eq!(text(Lang::Es, "no-such-message"), None);
    assert_eq!(attribute(Lang::Es, "no-such-message", "description"), None);
    assert_eq!(attribute(Lang::Es, "cmd-calculus-diff", "no-such"), None);
    assert!(!has(Lang::Es, "no-such-message"));
}

#[test]
fn the_english_text_given_stands_in_for_a_missing_message() {
    assert_eq!(
        text_or(Lang::En, "cmd-calculus-diff", "Differentiate"),
        "Differentiate"
    );
    assert_eq!(
        text_or(Lang::Es, "cmd-calculus-diff", "Differentiate"),
        "Derivar"
    );
    assert_eq!(text_or(Lang::Es, "no-such-message", "Plain"), "Plain");
}

#[test]
fn arguments_go_in_as_given_with_no_isolation_marks() {
    let args = [("step", "2"), ("total", "1.5")];
    assert_eq!(
        format_or(Lang::Es, "app-demo-step", &args, "Step 2 of 1.5"),
        "Paso 2 de 1.5"
    );
}

#[test]
fn english_has_no_catalog() {
    assert!(ids(Lang::En).is_empty());
    assert_eq!(text(Lang::En, "cmd-calculus-diff"), None);
}

#[test]
fn a_spanish_system_locale_gives_spanish_and_anything_else_english() {
    for locale in ["es", "es-ES", "es-MX", "es_ES.UTF-8", "ES-es"] {
        assert_eq!(Lang::from_locale(Some(locale)), Lang::Es, "{locale}");
    }
    for locale in ["en-US", "en", "C", "POSIX", "", "est-EE", "de-ES"] {
        assert_eq!(Lang::from_locale(Some(locale)), Lang::En, "{locale}");
    }
    assert_eq!(Lang::from_locale(None), Lang::En);
    assert_eq!(Lang::default(), Lang::En);
}

/// The `.ftl` files of the Spanish catalog.
fn files() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales/es-ES");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("a locale directory")
        .map(|entry| entry.expect("a directory entry").path())
        .collect();
    files.sort();
    files
}

/// The message ids of the files. A file with a syntax error or an id written twice fails the
/// test.
fn messages() -> BTreeSet<String> {
    let mut messages = BTreeSet::new();
    for path in files() {
        let source = std::fs::read_to_string(&path).expect("a readable file");
        assert!(
            fluent_syntax::parser::parse(source.as_str()).is_ok(),
            "syntax error in {}",
            path.display()
        );
        for line in source.lines() {
            if line.starts_with(|c: char| c.is_ascii_alphabetic()) {
                let id = line.split('=').next().unwrap_or_default().trim();
                assert!(messages.insert(id.to_owned()), "{id} is written twice");
            }
        }
    }
    messages
}

#[test]
fn the_catalog_holds_exactly_the_files_messages() {
    let loaded: BTreeSet<String> = ids(Lang::Es).into_iter().collect();
    assert_eq!(loaded, messages());
}
