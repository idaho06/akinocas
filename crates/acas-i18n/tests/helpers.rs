//! The helpers that translate text built in code: a message with an English stand-in, a
//! message chosen by a number, a sentence of prose with its id, and the slug ids are made of.

use acas_i18n::{Lang, format_count_or, format_or, prose, prose_id, slug};

#[test]
fn a_message_with_arguments_replaces_the_english_given() {
    let args = [("step", "2"), ("total", "3")];
    assert_eq!(
        format_or(Lang::Es, "app-demo-step", &args, "Step 2 of 3"),
        "Paso 2 de 3"
    );
    assert_eq!(
        format_or(Lang::Es, "no-such-message", &args, "Step 2 of 3"),
        "Step 2 of 3"
    );
}

#[test]
fn english_without_a_message_keeps_the_english_given() {
    assert_eq!(
        format_or(
            Lang::En,
            "msg-library-added",
            &[],
            "Mechanics: 1 definition added"
        ),
        "Mechanics: 1 definition added"
    );
}

#[test]
fn a_number_chooses_the_plural_form() {
    let added = |count| {
        format_count_or(
            Lang::Es,
            "msg-library-added",
            count,
            &[("title", "Mecánica")],
            "unused",
        )
    };
    assert_eq!(added(1), "Mecánica: 1 definición añadida");
    assert_eq!(added(0), "Mecánica: 0 definiciones añadidas");
    assert_eq!(added(15), "Mecánica: 15 definiciones añadidas");
}

#[test]
fn a_counted_message_that_is_missing_gives_the_english() {
    assert_eq!(
        format_count_or(Lang::Es, "no-such-message", 2, &[], "2 things"),
        "2 things"
    );
}

#[test]
fn a_prose_id_is_its_prefix_the_words_and_a_hash_of_the_sentence() {
    assert_eq!(
        prose_id("syntax", "An integer."),
        "syntax-an-integer-ede0af26"
    );
}

#[test]
fn a_prose_id_tells_apart_sentences_with_the_same_words() {
    let id = prose_id("help", "An integer.");
    assert_ne!(id, prose_id("help", "An integer"));
    assert_ne!(id, prose_id("help", "an integer."));
}

#[test]
fn a_prose_id_of_any_sentence_is_a_short_fluent_id() {
    for english in [
        "`x*y` — α, β and {braces}, [brackets]: ≤ ≥!",
        "≤ ≥ ≠",
        "",
        &"a very long sentence ".repeat(20),
    ] {
        let id = prose_id("help", english);
        assert!(id.starts_with("help-"), "{id}");
        assert!(id.len() <= 60, "{id}");
        assert!(
            id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "{id}"
        );
        assert!(!id.contains("--"), "{id}");
    }
}

#[test]
fn a_sentence_of_prose_is_found_by_its_english() {
    let english = "no such sentence";
    assert_eq!(prose(Lang::Es, "help", english), english);
    assert_eq!(
        prose(Lang::En, "constant", "the imaginary unit"),
        "the imaginary unit"
    );
    assert_ne!(
        prose(Lang::Es, "constant", "the imaginary unit"),
        "the imaginary unit"
    );
}

#[test]
fn a_slug_is_the_lowercase_words_joined_by_hyphens() {
    assert_eq!(slug("Time limit (s)"), "time-limit-s");
    assert_eq!(slug("Numbers and finance"), "numbers-and-finance");
    assert_eq!(slug("≤ α ≥"), "");
}
