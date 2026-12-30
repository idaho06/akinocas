//! The demos in Spanish: titles, descriptions, explanations and comments are translated, and
//! what is computed stays.

use acas_commands::{Catalog, Lang, StepAction};

/// The `#n` links of a comment, in order.
fn links(text: &str) -> Vec<&str> {
    text.split('#')
        .skip(1)
        .map(|rest| {
            &rest[..rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len())]
        })
        .filter(|digits| !digits.is_empty())
        .collect()
}

#[test]
fn every_demo_reads_in_spanish() {
    let catalog = Catalog::embedded().expect("the embedded catalog");
    let mut left = Vec::new();
    for demo in catalog.demos() {
        let spanish = demo.localized(Lang::Es);
        assert_eq!(spanish.id, demo.id);
        for (english, spanish) in [
            (&demo.description, &spanish.description),
            (&demo.title, &spanish.title),
        ] {
            if english == spanish {
                left.push(english.clone());
            }
        }
        assert_eq!(spanish.steps.len(), demo.steps.len());
        for (en, es) in demo.steps.iter().zip(&spanish.steps) {
            if en.explanation == es.explanation {
                left.push(en.explanation.clone());
            }
            if en.action == StepAction::Comment {
                if en.input == es.input {
                    left.push(en.input.clone());
                }
                assert!(es.input.starts_with('"'), "{}", es.input);
                assert_eq!(links(&en.input), links(&es.input), "{}", es.input);
            } else {
                assert_eq!(en.input, es.input);
            }
            assert_eq!(en.expected, es.expected);
        }
    }
    assert_eq!(left, Vec::<String>::new());
}

#[test]
fn an_english_demo_stays_as_it_is() {
    for demo in Catalog::embedded().expect("the embedded catalog").demos() {
        assert_eq!(&demo.localized(Lang::En), demo);
    }
}
