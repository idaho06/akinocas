//! The demo catalog: TOML decoding, default actions, argument and metadata validation,
//! and coverage of the embedded sources.

mod common;
use common::registry;

use acas_commands::{Catalog, CommandId, StepAction};
use acas_expr::build::int;
use acas_expr::parse_canonical;
use acas_session::ArgValue;

fn decode(source: &str) -> Result<Catalog, String> {
    Catalog::decode(&[source], &registry())
}

/// A valid step's fields.
const STEP: &str = r#"
input = "2*x + 3*x"
explanation = "Like terms combine."
"#;

/// A one-step demo source whose step's fields are `step`.
fn demo_with(step: &str) -> String {
    let mut source = String::from(
        r#"
[demo]
format = 1
id = "basics"
title = "Basics"
description = "First steps."

[[demo.steps]]
"#,
    );
    source.push_str(step);
    source
}

fn only_step(source: &str) -> acas_commands::Step {
    let catalog = decode(source).expect("the demo decodes");
    assert_eq!(catalog.demos().len(), 1);
    assert_eq!(catalog.demos()[0].steps.len(), 1);
    catalog.demos()[0].steps[0].clone()
}

#[test]
fn decodes_a_valid_demo() {
    let catalog = decode(&demo_with(STEP)).expect("the demo decodes");
    assert_eq!(catalog.demos().len(), 1);
    let demo = &catalog.demos()[0];
    assert_eq!(demo.id, "basics");
    assert_eq!(demo.title, "Basics");
    assert_eq!(demo.description, "First steps.");
    assert_eq!(demo.steps.len(), 1);
    let step = &demo.steps[0];
    assert_eq!(step.input, "2*x + 3*x");
    assert_eq!(
        step.action,
        StepAction::Command(CommandId::new("algebra.simplify"))
    );
    assert!(step.args.is_empty());
    assert_eq!(step.explanation, "Like terms combine.");
    assert_eq!(step.expected, None);
    assert!(!step.expected_error);
}

#[test]
fn an_explicit_command_action() {
    let step = only_step(&demo_with(
        r#"
input = "(a + b)^2"
action = "algebra.expand"
explanation = "Multiply the square out."
"#,
    ));
    assert_eq!(
        step.action,
        StepAction::Command(CommandId::new("algebra.expand"))
    );
}

#[test]
fn an_input_only_step() {
    let step = only_step(&demo_with(
        r#"
input = "f(x) := x^2 + 1"
action = "append"
explanation = "A definition stands on its own."
"#,
    ));
    assert_eq!(step.action, StepAction::Append);
}

#[test]
fn an_unknown_action_is_rejected() {
    let error = decode(&demo_with(
        r#"
input = "2*x"
action = "no.such"
explanation = "Nothing runs."
"#,
    ))
    .unwrap_err();
    assert_eq!(error, "demo \"basics\" step 1: unknown command \"no.such\"");
}

#[test]
fn an_app_command_action_is_rejected() {
    let error = decode(&demo_with(
        r#"
input = "2*x"
action = "entry.delete"
explanation = "Not a math command."
"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        "demo \"basics\" step 1: \"entry.delete\" is not a math command"
    );
}

#[test]
fn a_choice_argument() {
    let step = only_step(&demo_with(
        r#"
input = "sin(x)^2 + cos(x)^2"
explanation = "Pythagoras."
[demo.steps.args]
trig = "Expand"
"#,
    ));
    assert_eq!(
        step.args.get("trig"),
        Some(&ArgValue::Text("Expand".to_string()))
    );
}

#[test]
fn a_choice_argument_with_an_unknown_label() {
    let error = decode(&demo_with(
        r#"
input = "sin(x)^2"
explanation = "Bad label."
[demo.steps.args]
trig = "Bogus"
"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        "demo \"basics\" step 1: argument \"trig\": expected one of Auto, Collect, Expand"
    );
}

#[test]
fn an_integer_argument() {
    let step = only_step(&demo_with(
        r#"
input = "1/3"
action = "algebra.approximate"
explanation = "Digits."
[demo.steps.args]
digits = 8
"#,
    ));
    assert_eq!(step.args.get("digits"), Some(&ArgValue::Int(8)));
}

#[test]
fn an_integer_argument_out_of_range() {
    let error = decode(&demo_with(
        r#"
input = "1/3"
action = "algebra.approximate"
explanation = "Out of range."
[demo.steps.args]
digits = 0
"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        "demo \"basics\" step 1: argument \"digits\": expected an integer in 1..=100"
    );
}

#[test]
fn an_integer_argument_of_the_wrong_type() {
    let error = decode(&demo_with(
        r#"
input = "1/3"
action = "algebra.approximate"
explanation = "Wrong type."
[demo.steps.args]
digits = "8"
"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        "demo \"basics\" step 1: argument \"digits\": expected an integer in 1..=100"
    );
}

#[test]
fn an_expression_argument() {
    let step = only_step(&demo_with(
        r#"
input = "x^2"
action = "calculus.integrate"
explanation = "A bound."
[demo.steps.args]
lower = "0"
"#,
    ));
    assert_eq!(step.args.get("lower"), Some(&ArgValue::Expr(int(0))));
}

#[test]
fn an_expression_argument_that_does_not_parse() {
    let error = decode(&demo_with(
        r#"
input = "x^2"
action = "calculus.integrate"
explanation = "Bad bound."
[demo.steps.args]
lower = "1 +"
"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        "demo \"basics\" step 1: argument \"lower\": expected an expression"
    );
}

#[test]
fn an_unknown_argument() {
    let error = decode(&demo_with(
        r#"
input = "2*x"
explanation = "Unknown argument."
[demo.steps.args]
bogus = "x"
"#,
    ))
    .unwrap_err();
    assert_eq!(error, "demo \"basics\" step 1: unknown argument \"bogus\"");
}

#[test]
fn arguments_on_an_input_only_step() {
    let error = decode(&demo_with(
        r#"
input = "f(x) := x^2"
action = "append"
explanation = "No arguments here."
[demo.steps.args]
trig = "Expand"
"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        "demo \"basics\" step 1: an input-only step takes no arguments"
    );
}

#[test]
fn a_bindings_argument_is_not_supported() {
    let error = decode(&demo_with(
        r#"
input = "x + y"
action = "algebra.substitute"
explanation = "Bindings unsupported."
[demo.steps.args]
bindings = "x"
"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        "demo \"basics\" step 1: argument \"bindings\": not supported in demos"
    );
}

#[test]
fn an_expected_result_is_parsed() {
    let step = only_step(&demo_with(
        r#"
input = "2*x + 3*x"
explanation = "Like terms combine."
expected = "5*x"
"#,
    ));
    assert_eq!(
        step.expected,
        Some(parse_canonical("5*x").expect("canonical"))
    );
}

#[test]
fn an_expected_result_that_does_not_parse() {
    let error = decode(&demo_with(
        r#"
input = "2*x"
explanation = "Bad expected."
expected = "1 +"
"#,
    ))
    .unwrap_err();
    assert!(
        error.starts_with("demo \"basics\" step 1: expected result does not parse:"),
        "{error}"
    );
}

#[test]
fn expected_and_expected_error_together() {
    let error = decode(&demo_with(
        r#"
input = "2*x"
explanation = "Contradictory."
expected = "2*x"
expected_error = true
"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        "demo \"basics\" step 1: expected and expected_error are both set"
    );
}

#[test]
fn an_expected_error_step_may_have_an_unparseable_input() {
    let step = only_step(&demo_with(
        r#"
input = "(1"
explanation = "This input does not parse, on purpose."
expected_error = true
"#,
    ));
    assert!(step.expected_error);
}

#[test]
fn an_unparseable_input() {
    let error = decode(&demo_with(
        r#"
input = "(1"
explanation = "Broken."
"#,
    ))
    .unwrap_err();
    assert!(
        error.starts_with("demo \"basics\" step 1: input does not parse:"),
        "{error}"
    );
}

#[test]
fn a_guess_input_is_rejected() {
    let error = decode(&demo_with(
        r#"
input = "2*x ="
explanation = "A trailing = guess."
"#,
    ))
    .unwrap_err();
    assert_eq!(error, "demo \"basics\" step 1: input must be an expression");
}

#[test]
fn an_empty_input() {
    let error = decode(&demo_with(
        r#"
input = ""
explanation = "Empty."
"#,
    ))
    .unwrap_err();
    assert_eq!(error, "demo \"basics\" step 1: empty input");
}

// ---------------------------------------------------------------- comment steps

#[test]
fn an_input_that_starts_with_a_quote_is_a_comment_step() {
    for input in ["\"A note", "  \"A note", "\"# ->Title<-", "\"see #1"] {
        let step = only_step(&demo_with(&format!(
            "input = '{input}'\nexplanation = \"A comment.\"\n"
        )));
        assert_eq!(step.action, StepAction::Comment, "{input}");
        assert_eq!(step.input, input);
        assert!(step.args.is_empty());
        assert_eq!(step.expected, None);
        assert!(!step.expected_error);
    }
}

#[test]
fn a_comment_step_does_not_need_an_expression() {
    // `*` and `**` are markup in a comment, not an unfinished product.
    only_step(&demo_with(
        "input = '\"a **bold** word and an *italic* one'\nexplanation = \"Markup.\"\n",
    ));
}

#[test]
fn an_empty_comment_step() {
    for input in ["\"", "\"   "] {
        let error = decode(&demo_with(&format!(
            "input = '{input}'\nexplanation = \"Empty.\"\n"
        )))
        .unwrap_err();
        assert_eq!(error, "demo \"basics\" step 1: empty comment", "{input:?}");
    }
}

#[test]
fn a_comment_step_takes_no_action_arguments_or_expectation() {
    for (extra, message) in [
        ("action = \"append\"", "a comment step takes no action"),
        (
            "action = \"algebra.simplify\"",
            "a comment step takes no action",
        ),
        ("expected = \"x\"", "a comment step has no expected result"),
        (
            "expected_error = true",
            "a comment step cannot be an expected error",
        ),
        (
            "[demo.steps.args]\ntrig = \"Expand\"",
            "a comment step takes no arguments",
        ),
    ] {
        let error = decode(&demo_with(&format!(
            "input = '\"A note'\nexplanation = \"A comment.\"\n{extra}\n"
        )))
        .unwrap_err();
        assert_eq!(
            error,
            format!("demo \"basics\" step 1: {message}"),
            "{extra}"
        );
    }
}

#[test]
fn an_empty_explanation() {
    let error = decode(&demo_with(
        r#"
input = "2*x"
explanation = ""
"#,
    ))
    .unwrap_err();
    assert_eq!(error, "demo \"basics\" step 1: empty explanation");
}

#[test]
fn a_missing_explanation() {
    let error = decode(&demo_with(
        r#"
input = "2*x"
"#,
    ))
    .unwrap_err();
    assert!(error.starts_with("invalid demo source:"), "{error}");
}

#[test]
fn an_unsupported_format() {
    let error = decode(
        r#"
[demo]
format = 2
id = "basics"
title = "Basics"
description = "First steps."

[[demo.steps]]
input = "2*x"
explanation = "Like terms combine."
"#,
    )
    .unwrap_err();
    assert_eq!(error, "demo \"basics\": unsupported format 2");
}

#[test]
fn an_empty_id() {
    let error = decode(
        r#"
[demo]
format = 1
id = ""
title = "Basics"
description = "First steps."

[[demo.steps]]
input = "2*x"
explanation = "Like terms combine."
"#,
    )
    .unwrap_err();
    assert_eq!(error, "demo #1: empty id");
}

#[test]
fn duplicate_demo_ids() {
    let first = demo_with(STEP);
    let second = demo_with(STEP);
    let error = Catalog::decode(&[&first, &second], &registry()).unwrap_err();
    assert_eq!(error, "duplicate demo id \"basics\"");
}

#[test]
fn an_empty_title() {
    let error = decode(
        r#"
[demo]
format = 1
id = "basics"
title = ""
description = "First steps."

[[demo.steps]]
input = "2*x"
explanation = "Like terms combine."
"#,
    )
    .unwrap_err();
    assert_eq!(error, "demo \"basics\": empty title");
}

#[test]
fn an_empty_description() {
    let error = decode(
        r#"
[demo]
format = 1
id = "basics"
title = "Basics"
description = ""

[[demo.steps]]
input = "2*x"
explanation = "Like terms combine."
"#,
    )
    .unwrap_err();
    assert_eq!(error, "demo \"basics\": empty description");
}

#[test]
fn a_demo_without_steps() {
    let error = decode(
        r#"
[demo]
format = 1
id = "basics"
title = "Basics"
description = "First steps."
"#,
    )
    .unwrap_err();
    assert_eq!(error, "demo \"basics\": no steps");
}

#[test]
fn the_embedded_catalog_is_valid() {
    let catalog = Catalog::embedded().expect("the embedded catalog decodes");
    assert!(!catalog.demos().is_empty());
}

#[test]
fn every_demo_source_is_embedded() {
    let catalog = Catalog::embedded().expect("the embedded catalog decodes");
    let entries = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/demos"))
        .expect("the demos directory exists");
    let mut stems: Vec<String> = entries
        .map(|entry| entry.expect("a readable entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .map(|path| {
            path.file_stem()
                .expect("a file name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    stems.sort();
    let mut ids: Vec<String> = catalog.demos().iter().map(|demo| demo.id.clone()).collect();
    ids.sort();
    assert_eq!(
        stems, ids,
        "every demos/*.toml file is embedded, named after its demo id"
    );
}
