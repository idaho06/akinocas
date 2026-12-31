//! The syntax, functions and author help pages in Spanish: every sentence is translated, and
//! what is typed stays.

use acas_commands::localize::page;
use acas_commands::{HelpPage, Lang, author_sections, functions_page, syntax_page};

fn author_page() -> HelpPage {
    HelpPage {
        title: "Input syntax".to_string(),
        sections: author_sections(),
    }
}

/// The sentences of `english` that `spanish` leaves as they are.
fn untranslated(english: &HelpPage, spanish: &HelpPage, details: bool) -> Vec<String> {
    let mut left = Vec::new();
    let mut compare = |english: &str, spanish: &str| {
        if !english.is_empty() && english == spanish {
            left.push(english.to_string());
        }
    };
    compare(&english.title, &spanish.title);
    for (en, es) in english.sections.iter().zip(&spanish.sections) {
        compare(&en.heading, &es.heading);
        compare(&en.description, &es.description);
        for (en, es) in en.rows.iter().zip(&es.rows) {
            compare(&en.label, &es.label);
            if details && !en.detail.contains(" → ") {
                compare(&en.detail, &es.detail);
            }
        }
    }
    left
}

#[track_caller]
fn assert_typed_text_stays(english: &HelpPage, spanish: &HelpPage) {
    for (en, es) in english.sections.iter().zip(&spanish.sections) {
        assert_eq!(en.rows.len(), es.rows.len(), "{}", en.heading);
        for (en, es) in en.rows.iter().zip(&es.rows) {
            assert_eq!(en.keys, es.keys);
        }
    }
}

#[test]
fn the_syntax_page_reads_in_spanish() {
    let english = syntax_page();
    let spanish = page(english.clone(), Lang::Es);
    assert_eq!(spanish.title, "Sintaxis de entrada");
    assert_eq!(
        untranslated(&english, &spanish, false),
        Vec::<String>::new()
    );
    assert_typed_text_stays(&english, &spanish);
}

#[test]
fn the_functions_page_reads_in_spanish() {
    let english = functions_page();
    let spanish = page(english.clone(), Lang::Es);
    assert_eq!(spanish.title, "Funciones");
    assert_eq!(
        untranslated(&english, &spanish, false),
        Vec::<String>::new()
    );
    assert_typed_text_stays(&english, &spanish);
}

#[test]
fn the_author_sections_read_in_spanish() {
    let english = author_page();
    let spanish = page(english.clone(), Lang::Es);
    assert_eq!(untranslated(&english, &spanish, true), Vec::<String>::new());
    assert_typed_text_stays(&english, &spanish);
}

#[test]
fn an_english_page_stays_as_it_is() {
    assert_eq!(page(syntax_page(), Lang::En), syntax_page());
}
