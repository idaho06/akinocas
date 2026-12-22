//! The library catalog: TOML decoding, the rules a topic obeys, and the embedded sources.

use std::collections::BTreeSet;

use acas_commands::{Item, Library};
use acas_expr::{parse_canonical, print_canonical};

/// A topic source with the id and title given, whose items are `items`.
fn topic(id: &str, title: &str, items: &str) -> String {
    format!(
        r#"
[library]
format = 1
id = "{id}"
area = "Geometry"
title = "{title}"
description = "Areas."
{items}
"#
    )
}

/// The one topic source `shapes` with these items.
fn shapes(items: &str) -> String {
    topic("shapes", "Shapes", items)
}

/// A function item with its example.
fn function(entry: &str) -> String {
    format!(
        r#"
[[library.entries]]
entry = "{entry}"
doc = "A helper."
example = "1"
expected = "1"
"#
    )
}

/// An item without an example: a constant or a declaration.
fn bare(entry: &str) -> String {
    format!(
        r#"
[[library.entries]]
entry = "{entry}"
doc = "A name."
"#
    )
}

/// An item with the fields given.
fn item(fields: &str) -> String {
    format!("\n[[library.entries]]\n{fields}\n")
}

fn decode(source: &str) -> Result<Library, String> {
    Library::decode(&[source])
}

#[track_caller]
fn accepted(source: &str) {
    if let Err(error) = decode(source) {
        panic!("{error}");
    }
}

/// The source is refused with a message that holds every one of `parts`.
#[track_caller]
fn refused(sources: &[&str], parts: &[&str]) {
    let error = Library::decode(sources).expect_err("the catalog is refused");
    for part in parts {
        assert!(error.contains(part), "no {part:?} in {error:?}");
    }
}

const GOOD: &str = r#"
[[library.entries]]
comment = "Areas, with **bold** text."

[[library.entries]]
entry = "square(a) := a^2"
doc = "The area of a square."
example = "square(3)"
expected = "9"

[[library.entries]]
entry = "box_area(a, b) := a*b"
doc = "The area of a rectangle."
example = "box_area(2, 3)"
approximate = true
expected = "6"
degree_example = "box_area(2, 3)"
degree_expected = "6"
plot = "box_area(2, x)"

[[library.entries]]
entry = "G_N := 2"
doc = "A constant."

[[library.entries]]
entry = "s :∈ Real (0, inf)"
doc = "A declared variable."
"#;

#[test]
fn decodes_a_topic() {
    let library = decode(&shapes(GOOD)).expect("the topic decodes");
    assert_eq!(library.topics().len(), 1);
    let topic = library.topic("shapes").expect("the topic by id");
    assert_eq!(topic, &library.topics()[0]);
    assert_eq!(topic.id, "shapes");
    assert_eq!(topic.area, "Geometry");
    assert_eq!(topic.title, "Shapes");
    assert_eq!(topic.description, "Areas.");
    assert_eq!(library.topic("nothing"), None);
    assert_eq!(topic.items.len(), 5);
    assert_eq!(
        topic.items[0],
        Item::Comment("Areas, with **bold** text.".to_string())
    );
    let Item::Entry {
        expr,
        doc,
        example,
        approximate,
        expected,
        degree_example,
        degree_expected,
        plot,
    } = &topic.items[2]
    else {
        panic!("an entry expected");
    };
    assert_eq!(print_canonical(expr), "box_area(a, b) := a*b");
    assert_eq!(doc, "The area of a rectangle.");
    assert_eq!(example.as_deref(), Some("box_area(2, 3)"));
    assert!(*approximate);
    assert_eq!(expected.as_deref(), Some("6"));
    assert_eq!(degree_example.as_deref(), Some("box_area(2, 3)"));
    assert_eq!(degree_expected.as_deref(), Some("6"));
    assert_eq!(plot.as_deref(), Some("box_area(2, x)"));
}

#[test]
fn the_optional_fields_default_to_nothing() {
    let library = decode(&shapes(&bare("G_N := 2"))).expect("the topic decodes");
    assert_eq!(
        library.topics()[0].items,
        [Item::Entry {
            expr: parse_canonical("G_N := 2").expect("parses"),
            doc: "A name.".to_string(),
            example: None,
            approximate: false,
            expected: None,
            degree_example: None,
            degree_expected: None,
            plot: None,
        }]
    );
}

#[test]
fn an_entry_has_a_signature() {
    let library = decode(&shapes(GOOD)).expect("the topic decodes");
    let signatures: Vec<Option<String>> = library.topics()[0]
        .items
        .iter()
        .map(Item::signature)
        .collect();
    let expected = [
        None,
        Some("square(a)"),
        Some("box_area(a, b)"),
        Some("G_N"),
        Some("s"),
    ];
    assert_eq!(signatures, expected.map(|s| s.map(str::to_string)));
}

#[test]
fn topics_and_areas_keep_the_order_of_the_sources() {
    let one = topic("one", "One", &bare("G_N := 2"));
    let two = topic("two", "Two", &bare("G_N := 2")).replace("Geometry", "Calculus");
    let three = topic("three", "Three", &bare("G_N := 2"));
    let library = Library::decode(&[&one, &two, &three]).expect("the topics decode");
    let ids: Vec<&str> = library.topics().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["one", "two", "three"]);
    assert_eq!(library.areas(), ["Geometry", "Calculus"]);
}

#[test]
fn the_table_is_validated() {
    let good = shapes(GOOD);
    refused(&["[library"], &["invalid library source"]);
    refused(
        &[&good.replace("format = 1", "format = 2")],
        &["shapes", "format"],
    );
    refused(&[&good.replace("id = \"shapes\"", "id = \"\"")], &["id"]);
    for (field, value) in [
        ("area", "Geometry"),
        ("title", "Shapes"),
        ("description", "Areas."),
    ] {
        let source = good.replace(
            &format!("{field} = \"{value}\""),
            &format!("{field} = \"\""),
        );
        refused(&[&source], &["shapes", field]);
    }
    refused(&[&shapes("")], &["shapes", "entries"]);
}

#[test]
fn an_item_is_a_comment_or_an_entry_with_its_doc() {
    refused(&[&shapes(&item("comment = \"\""))], &["shapes", "comment"]);
    refused(&[&shapes(&item(""))], &["shapes"]);
    refused(
        &[&shapes(&item(
            "comment = \"A.\"\nentry = \"G_N := 2\"\ndoc = \"B.\"",
        ))],
        &["shapes", "comment"],
    );
    refused(
        &[&shapes(&item("entry = \"G_N := 2\""))],
        &["shapes", "doc"],
    );
    refused(
        &[&shapes(&item("entry = \"G_N := 2\"\ndoc = \"\""))],
        &["shapes", "doc"],
    );
    refused(
        &[&shapes(&item("comment = \"A.\"\ndoc = \"B.\""))],
        &["shapes"],
    );
}

#[test]
fn an_entry_is_a_canonical_definition_or_declaration() {
    for entry in [
        "square(a):=a ^ 2",
        "square(a) = a^2",
        "square(a)",
        "square(a) := ",
    ] {
        refused(&[&shapes(&function(entry))], &["shapes", "square"]);
    }
}

#[test]
fn a_bound_variable_is_a_parameter_or_ends_in_an_underscore() {
    accepted(&shapes(&function("total(n) := sum(k_^2, k_, 1, n)")));
    accepted(&shapes(&function("slope_at(u, x) := diff(u, x)")));
    accepted(&shapes(&function("steps(n) := vector(k_, k_, 1, n)")));
    for entry in [
        "total(n) := sum(k^2, k, 1, n)",
        "total(n) := vector(k, k, 1, n)",
        "total(n) := n*int(k, k, 0, 1)",
    ] {
        refused(&[&shapes(&function(entry))], &["shapes", "total", "k"]);
    }
}

#[test]
fn a_definition_has_no_free_names() {
    accepted(&shapes(&function(
        "circle_area(r) := pi*r^2 + 0*deg + 0*rad",
    )));
    let declared = bare("s :∈ Real (0, inf)") + &function("pole(a) := 1/(s - a)");
    accepted(&shapes(&declared));
    let constant = function("scaled(a) := a*G_N") + &bare("G_N := 2");
    accepted(&shapes(&constant));
    accepted(&shapes(&function("general(x) := @1*cos(x) + @2*sin(x)")));
    refused(
        &[&shapes(&function("scaled(a) := a*factor_q"))],
        &["shapes", "scaled", "factor_q"],
    );
    refused(&[&shapes(&bare("G_N := 2*q_"))], &["shapes", "G_N", "q_"]);
}

#[test]
fn a_call_names_a_definition_of_the_topic() {
    let pair = function("twice(a) := 2*base(a)") + &function("base(a) := a");
    accepted(&shapes(&pair));
    refused(
        &[&shapes(&function("twice(a) := 2*base(a)"))],
        &["shapes", "twice", "base"],
    );
    let inside = function("total(n) := sum(base(k_), k_, 1, n)");
    refused(&[&shapes(&inside)], &["shapes", "total", "base"]);
    refused(
        &[&shapes(&function("again(a) := again(a - 1)"))],
        &["shapes", "again"],
    );
}

#[test]
fn a_defined_name_leaves_the_letters_to_the_student() {
    accepted(&shapes(&function("abc(a) := a")));
    accepted(&shapes(&function("f_x(a) := a")));
    accepted(&shapes(&bare("s :∈ Real (0, inf)")));
    for entry in ["sq(a) := a^2", "g := 2", "a_b_c(x) := x"] {
        let name = entry.split([' ', '(']).next().expect("a name");
        refused(&[&shapes(&function(entry))], &["shapes", name]);
    }
}

#[test]
fn names_are_defined_once() {
    let twice = function("abc(a) := a") + &function("abc(a) := 2*a");
    refused(&[&shapes(&twice)], &["shapes", "abc"]);
    let same = bare("G_N := 2") + &bare("G_N := 2");
    refused(&[&shapes(&same)], &["shapes", "G_N"]);
}

#[test]
fn topics_agree_on_the_names_they_share() {
    let one = topic("one", "One", &bare("G_N := 2"));
    let same = topic("two", "Two", &bare("G_N := 2"));
    Library::decode(&[&one, &same]).expect("the same definition twice");
    let other = topic("two", "Two", &bare("G_N := 3"));
    refused(&[&one, &other], &["two", "G_N"]);
}

#[test]
fn ids_are_unique_and_titles_are_unique_within_an_area() {
    let one = topic("one", "Same", &bare("G_N := 2"));
    refused(&[&one, &topic("one", "Other", &bare("G_N := 2"))], &["one"]);
    let two = topic("two", "Same", &bare("G_N := 2"));
    refused(&[&one, &two], &["two", "Same"]);
    let elsewhere = two.replace("Geometry", "Calculus");
    Library::decode(&[&one, &elsewhere]).expect("the title in another area");
}

#[test]
fn a_function_has_an_example_and_the_results_come_in_pairs() {
    refused(
        &[&shapes(&bare("square(a) := a^2"))],
        &["shapes", "square", "example"],
    );
    let entry = "entry = \"square(a) := a^2\"\ndoc = \"A.\"\n";
    let example = "example = \"square(3)\"\nexpected = \"9\"\n";
    accepted(&shapes(&item(&format!("{entry}{example}"))));
    for (fields, word) in [
        ("example = \"square(3)\"", "expected"),
        ("expected = \"9\"", "example"),
        ("degree_example = \"square(3)\"", "degree_expected"),
        ("degree_expected = \"9\"", "degree_example"),
    ] {
        let base = if word.starts_with("degree") {
            format!("{entry}{example}")
        } else {
            entry.to_string()
        };
        refused(
            &[&shapes(&item(&format!("{base}{fields}")))],
            &["shapes", "square", word],
        );
    }
    let constant = "entry = \"G_N := 2\"\ndoc = \"A.\"\napproximate = true";
    refused(
        &[&shapes(&item(constant))],
        &["shapes", "G_N", "approximate"],
    );
}

#[test]
fn an_expected_result_is_canonical_text() {
    let entry = "entry = \"square(a) := a^2\"\ndoc = \"A.\"\nexample = \"square(3)\"\n";
    refused(
        &[&shapes(&item(&format!("{entry}expected = \"9 +\"")))],
        &["shapes", "square", "expected"],
    );
    let degree = "expected = \"9\"\ndegree_example = \"square(3)\"\ndegree_expected = \"9 +\"";
    refused(
        &[&shapes(&item(&format!("{entry}{degree}")))],
        &["shapes", "square", "degree_expected"],
    );
}

#[test]
fn the_embedded_catalog_decodes() {
    let library = Library::embedded().expect("the embedded catalog decodes");
    for id in ["lines", "triangles", "conics", "solids", "curves"] {
        let topic = library.topic(id).expect("a Geometry topic");
        assert_eq!(topic.area, "Geometry", "{id}");
    }
}

#[test]
fn every_file_of_the_library_is_embedded() {
    let library = Library::embedded().expect("the embedded catalog decodes");
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/library");
    let files: BTreeSet<String> = std::fs::read_dir(directory)
        .expect("the library directory")
        .map(|file| {
            let path = file.expect("a directory entry").path();
            assert_eq!(path.extension().and_then(|e| e.to_str()), Some("toml"));
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a file name")
                .to_string()
        })
        .collect();
    let ids: BTreeSet<String> = library.topics().iter().map(|t| t.id.clone()).collect();
    assert_eq!(ids, files);
}
