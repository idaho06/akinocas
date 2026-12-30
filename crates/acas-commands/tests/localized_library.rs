//! The library in Spanish: titles, descriptions, comments and each definition's sentence are
//! translated, and what runs stays.

use acas_commands::{Item, Lang, Library, library_page, library_page_in};

#[test]
fn every_topic_reads_in_spanish() {
    let library = Library::embedded().expect("the embedded catalog");
    let mut left = Vec::new();
    for topic in library.topics() {
        let spanish = topic.localized(Lang::Es);
        assert_eq!(spanish.id, topic.id);
        assert_eq!(spanish.area, topic.area);
        if spanish.description == topic.description {
            left.push(topic.description.clone());
        }
        assert_eq!(spanish.items.len(), topic.items.len());
        for (en, es) in topic.items.iter().zip(&spanish.items) {
            match (en, es) {
                (Item::Comment(en), Item::Comment(es)) => {
                    if en == es {
                        left.push(en.clone());
                    }
                }
                (
                    Item::Entry { doc: en_doc, .. },
                    Item::Entry { doc: es_doc, .. },
                ) => {
                    if en_doc == es_doc {
                        left.push(en_doc.clone());
                    }
                    let mut same = es.clone();
                    if let Item::Entry { doc, .. } = &mut same {
                        doc.clone_from(en_doc);
                    }
                    assert_eq!(&same, en);
                }
                other => panic!("{}: an item changed its kind: {other:?}", topic.id),
            }
        }
    }
    assert_eq!(left, Vec::<String>::new());
}

#[test]
fn an_english_topic_stays_as_it_is() {
    for topic in Library::embedded().expect("the embedded catalog").topics() {
        assert_eq!(&topic.localized(Lang::En), topic);
    }
}

#[test]
fn the_library_page_reads_in_spanish() {
    let english = library_page();
    let spanish = library_page_in(Lang::Es);
    assert_eq!(library_page_in(Lang::En), english);
    assert_eq!(spanish.title, "Biblioteca");
    assert_eq!(spanish.sections.len(), english.sections.len());
    assert!(
        spanish.sections.iter().any(|section| section.heading == "Geometría ▸ Triángulos"),
        "{:?}",
        spanish.sections.first().map(|section| &section.heading)
    );
    for (en, es) in english.sections.iter().zip(&spanish.sections) {
        assert_ne!(en.description, es.description);
        for (en, es) in en.rows.iter().zip(&es.rows) {
            assert_eq!(en.keys, es.keys);
            assert_eq!(en.detail, es.detail);
            assert_ne!(en.label, es.label);
        }
    }
}
