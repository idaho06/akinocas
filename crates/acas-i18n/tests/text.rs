//! `Text`: English text made in one process and written in any language by another.

use acas_i18n::{Lang, Text};

#[test]
fn a_message_reads_as_its_english_and_renders_the_language_asked_for() {
    let text = Text::new("app-demo-step", "Step 2 of 3")
        .arg("step", "2")
        .arg("total", "3");
    assert_eq!(text, "Step 2 of 3");
    assert_eq!(text.to_string(), "Step 2 of 3");
    assert!(text.starts_with("Step"));
    assert_eq!(text.render(Lang::En), "Step 2 of 3");
    assert_eq!(text.render(Lang::Es), "Paso 2 de 3");
}

#[test]
fn an_argument_that_is_a_text_is_rendered_too() {
    let inner = Text::new("app-demo-next", "Next");
    let outer = Text::new("app-demo-step", "Step Next of 3")
        .arg("step", inner)
        .arg("total", "3");
    assert_eq!(outer.render(Lang::Es), "Paso Siguiente de 3");
}

#[test]
fn a_count_chooses_the_plural_form() {
    let text = Text::new("msg-digits", "1 digits").count(1);
    assert_eq!(text.render(Lang::Es), "1 cifra");
}

#[test]
fn joined_texts_render_each_part() {
    let joined = Text::join(
        [Text::new("app-demo-next", "Next"), Text::plain("x + 1")],
        "; ",
    )
    .expect("two parts");
    assert_eq!(joined, "Next; x + 1");
    assert_eq!(joined.render(Lang::Es), "Siguiente; x + 1");
    assert_eq!(Text::join([], "; "), None);
}

#[test]
fn a_text_without_a_message_stays_as_it_is() {
    assert_eq!(
        Text::plain("index out of range").render(Lang::Es),
        "index out of range"
    );
    assert_eq!(
        Text::new("no-such-message", "Kept").render(Lang::Es),
        "Kept"
    );
}

#[cfg(feature = "serde")]
#[test]
fn a_text_crosses_a_process_as_json() {
    let text = Text::join(
        [
            Text::new("msg-digits", "2 digits").count(2),
            Text::plain("a"),
        ],
        "; ",
    )
    .expect("two parts");
    let json = serde_json::to_string(&text).expect("serializes");
    let back: Text = serde_json::from_str(&json).expect("parses");
    assert_eq!(back, text);
    assert_eq!(
        serde_json::to_string(&Text::plain("a")).expect("serializes"),
        "\"a\""
    );
}
