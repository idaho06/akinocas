//! The message catalogs: lookup by language, the English fallback, arguments, the choice of
//! language from a system locale, and the consistency of the `.ftl` files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use acas_i18n::{Lang, attribute, format, has, ids, text, text_or};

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
    assert_eq!(format(Lang::En, "app-demo-step", &args), "Step 2 of 1.5");
    assert_eq!(format(Lang::Es, "app-demo-step", &args), "Paso 2 de 1.5");
}

#[test]
fn formatting_an_unknown_message_gives_its_id() {
    assert_eq!(format(Lang::Es, "no-such-message", &[]), "no-such-message");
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

/// The `.ftl` files of the language directory `language`.
fn files(language: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("locales")
        .join(language);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("a locale directory")
        .map(|entry| entry.expect("a directory entry").path())
        .collect();
    files.sort();
    files
}

/// The message ids of `language`'s files, each with the arguments its value and attributes
/// name. A file with a syntax error or an id written twice fails the test.
fn messages(language: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut messages: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in files(language) {
        let source = std::fs::read_to_string(&path).expect("a readable file");
        assert!(
            fluent_syntax::parser::parse(source.as_str()).is_ok(),
            "syntax error in {}",
            path.display()
        );
        let mut current: Option<String> = None;
        for line in source.lines() {
            if line.starts_with(|c: char| c.is_ascii_alphabetic()) {
                let id = line.split('=').next().unwrap_or_default().trim();
                assert!(
                    messages.insert(id.to_owned(), BTreeSet::new()).is_none(),
                    "{id} is written twice"
                );
                current = Some(id.to_owned());
            }
            if let Some(args) = current.as_ref().and_then(|id| messages.get_mut(id)) {
                for part in line.split('$').skip(1) {
                    args.insert(
                        part.chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                            .collect(),
                    );
                }
            }
        }
    }
    messages
}

#[test]
fn the_catalogs_hold_exactly_the_files_messages() {
    for (lang, directory) in [(Lang::En, "en-US"), (Lang::Es, "es-ES")] {
        let loaded: BTreeSet<String> = ids(lang).into_iter().collect();
        let written: BTreeSet<String> = messages(directory).into_keys().collect();
        assert_eq!(loaded, written, "{directory}");
    }
}

#[test]
fn every_english_message_has_a_spanish_one_with_the_same_arguments() {
    let spanish = messages("es-ES");
    for (id, args) in messages("en-US") {
        assert_eq!(spanish.get(&id), Some(&args), "{id}");
    }
}
