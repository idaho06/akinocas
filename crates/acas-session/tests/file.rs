//! The session file `*.acas`: JSON, expressions as canonical text, forward-tolerant, versioned.

use std::collections::BTreeMap;

use acas_expr::build::*;
use acas_expr::parser::{ImplicitMul, InputMode};
use acas_expr::{Expr, Path};
use acas_session::{
    AngleUnit, ArgValue, Domain, EntryId, FORMAT_VERSION, FileError, MAX_ENTRY_ID, Provenance,
    Session, SessionSettings, migrate,
};
use insta::assert_snapshot;
use serde_json::{Value, json};

/// `#1: f(x) := x^2*sin(x)` (typed), `#2: diff(f(x), x)` (Differentiate of #1, on part [1]),
/// `#3:` a comment.
fn sample() -> Session {
    let mut s = Session::new();
    let f = s.append(
        define(
            call("f", vec![sym("x")]),
            mul(vec![pow(sym("x"), int(2)), func("sin", vec![sym("x")])]),
        ),
        Some("f(x):=x^2sin(x)".into()),
        Provenance::Authored,
    );
    let mut args = BTreeMap::new();
    args.insert("var".to_string(), ArgValue::Text("x".into()));
    args.insert("order".to_string(), ArgValue::Int(1));
    args.insert("point".to_string(), ArgValue::Expr(div(int(1), int(2))));
    s.append(
        node(
            acas_expr::Head::Diff,
            vec![call("f", vec![sym("x")]), sym("x"), int(1)],
        ),
        None,
        Provenance::Command {
            command: "calculus.diff".into(),
            inputs: vec![f],
            selection: Some(Path(vec![1])),
            args,
            settings: SessionSettings {
                angle_unit: AngleUnit::Degree,
                ..Default::default()
            },
        },
    );
    s.append_comment("now simplify".into());
    s
}

/// The whole file of the sample session: the field names, their order and the canonical text of
/// every expression are the reviewed format. The app version is masked.
#[test]
fn the_sample_session_file() {
    let text = sample().to_json().expect("serializes");
    assert_snapshot!(text.replace(env!("CARGO_PKG_VERSION"), "<version>"), @r#"
    {
      "format": "akinocas-session",
      "format_version": 1,
      "app_version": "<version>",
      "settings": {
        "input_mode": "character",
        "implicit_mul": "normal",
        "domain": "real",
        "angle_unit": "radian",
        "assumptions": []
      },
      "entries": [
        {
          "id": 1,
          "kind": "definition",
          "text": "f(x) := x^2*sin(x)",
          "input": "f(x):=x^2sin(x)",
          "provenance": {
            "type": "authored"
          }
        },
        {
          "id": 2,
          "kind": "expression",
          "text": "diff(f(x), x)",
          "provenance": {
            "type": "command",
            "command": "calculus.diff",
            "inputs": [
              1
            ],
            "selection": [
              1
            ],
            "args": {
              "order": 1,
              "point": {
                "expr": "1/2"
              },
              "var": "x"
            },
            "settings": {
              "input_mode": "character",
              "implicit_mul": "normal",
              "domain": "real",
              "angle_unit": "degree",
              "assumptions": []
            }
          }
        },
        {
          "id": 3,
          "kind": "comment",
          "text": "now simplify",
          "provenance": {
            "type": "authored"
          }
        }
      ]
    }
    "#);
}

fn saved(s: &Session) -> Value {
    serde_json::from_str(&s.to_json().expect("serializes")).expect("the file is JSON")
}

fn load(value: &Value) -> Result<Session, FileError> {
    Session::from_json(&value.to_string())
}

// ---- writing ----

#[test]
fn the_header() {
    let v = saved(&Session::new());
    assert_eq!(v["format"], "akinocas-session");
    assert_eq!(v["format_version"], 1);
    assert_eq!(FORMAT_VERSION, 1);
    assert!(v["app_version"].is_string());
    assert_eq!(v["entries"], json!([]));
}

#[test]
fn the_settings() {
    let mut s = Session::new();
    assert_eq!(
        saved(&s)["settings"],
        json!({
            "input_mode": "character",
            "implicit_mul": "normal",
            "domain": "real",
            "angle_unit": "radian",
            "assumptions": []
        })
    );
    s.set_settings(SessionSettings {
        input_mode: InputMode::Word,
        implicit_mul: ImplicitMul::Tight,
        domain: Domain::Complex,
        angle_unit: AngleUnit::Degree,
        assumptions: vec!["x > 0".into()],
        ..Default::default()
    });
    assert_eq!(
        saved(&s)["settings"],
        json!({
            "input_mode": "word",
            "implicit_mul": "tight",
            "domain": "complex",
            "angle_unit": "degree",
            "assumptions": ["x > 0"]
        })
    );
}

#[test]
fn a_typed_entry() {
    let v = saved(&sample());
    assert_eq!(
        v["entries"][0],
        json!({
            "id": 1,
            "kind": "definition",
            "text": "f(x) := x^2*sin(x)",
            "input": "f(x):=x^2sin(x)",
            "provenance": { "type": "authored" }
        })
    );
}

#[test]
fn a_command_result() {
    let v = saved(&sample());
    let entry = &v["entries"][1];
    assert_eq!(entry["id"], 2);
    assert_eq!(entry["kind"], "expression");
    assert_eq!(entry["text"], "diff(f(x), x)");
    assert!(
        entry.get("input").is_none(),
        "no input key when nothing was typed"
    );
    let prov = &entry["provenance"];
    assert_eq!(prov["type"], "command");
    assert_eq!(prov["command"], "calculus.diff");
    assert_eq!(prov["inputs"], json!([1]));
    assert_eq!(prov["selection"], json!([1]));
    // an integer is a number, text a string, an expression its canonical text in an object
    assert_eq!(
        prov["args"],
        json!({ "order": 1, "point": { "expr": "1/2" }, "var": "x" })
    );
    assert_eq!(prov["settings"]["angle_unit"], "degree");
}

#[test]
fn a_command_on_the_whole_entry_has_a_null_selection() {
    let mut s = Session::new();
    let a = s.append(sym("a"), None, Provenance::Authored);
    s.append(
        sym("a"),
        None,
        Provenance::Command {
            command: "algebra.simplify".into(),
            inputs: vec![a],
            selection: None,
            args: BTreeMap::new(),
            settings: SessionSettings::default(),
        },
    );
    let prov = &saved(&s)["entries"][1]["provenance"];
    assert_eq!(prov["selection"], Value::Null);
    assert_eq!(prov["args"], json!({}));
}

#[test]
fn a_comment() {
    let v = saved(&sample());
    assert_eq!(
        v["entries"][2],
        json!({
            "id": 3,
            "kind": "comment",
            "text": "now simplify",
            "provenance": { "type": "authored" }
        })
    );
}

#[test]
fn a_nested_group_is_written_with_its_parentheses() {
    // no extra field: the canonical text keeps the group
    let mut s = Session::new();
    s.append(
        add(vec![int(2), int(3), add(vec![sym("x"), int(1)])]),
        None,
        Provenance::Authored,
    );
    assert_eq!(saved(&s)["entries"][0]["text"], "2 + 3 + (x + 1)");
}

// ---- reading ----

#[test]
fn save_then_load_gives_the_same_session() {
    let s = sample();
    let loaded = Session::from_json(&s.to_json().expect("serializes")).expect("loads");
    assert_eq!(loaded, s);
    assert_eq!(loaded.entries()[1].provenance, s.entries()[1].provenance);
    assert_eq!(loaded.entries()[0].input, s.entries()[0].input);
    assert!(
        loaded.definitions().get("f").is_some(),
        "definitions rebuilt"
    );
    assert!(
        !loaded.can_undo(),
        "a loaded session starts with no history"
    );
}

#[test]
fn a_nested_group_loads_nested() {
    let nested = add(vec![int(2), int(3), add(vec![sym("x"), int(1)])]);
    let mut s = Session::new();
    s.append(nested.clone(), None, Provenance::Authored);
    let loaded = Session::from_json(&s.to_json().expect("serializes")).expect("loads");
    assert_eq!(loaded.entries()[0].expr(), Some(&nested));
}

#[test]
fn ids_continue_after_the_highest_id_in_the_file() {
    let mut v = saved(&sample());
    v["entries"][0]["id"] = json!(7);
    v["entries"][1]["provenance"]["inputs"] = json!([7]);
    v["entries"][2]["id"] = json!(4);
    let mut s = load(&v).expect("loads");
    assert_eq!(s.position_of(EntryId(7)), Some(1));
    assert_eq!(s.append(sym("y"), None, Provenance::Authored), EntryId(8));
}

#[test]
fn ids_continue_after_a_deleted_input() {
    // an input id still named in provenance must not be issued again
    let mut v = saved(&sample());
    v["entries"][1]["provenance"]["inputs"] = json!([12]);
    let mut s = load(&v).expect("loads");
    assert_eq!(s.append(sym("y"), None, Provenance::Authored), EntryId(13));
}

// Ids above 2^53 are refused, so `last_id` cannot overflow on the next append.

#[test]
fn the_id_bound_is_2_pow_53() {
    assert_eq!(MAX_ENTRY_ID, 9_007_199_254_740_992);
}

#[test]
fn an_id_at_the_bound_loads_and_the_next_id_follows() {
    let mut v = saved(&sample());
    v["entries"][0]["id"] = json!(MAX_ENTRY_ID);
    let mut s = load(&v).expect("loads");
    assert_eq!(
        s.append(sym("y"), None, Provenance::Authored),
        EntryId(MAX_ENTRY_ID + 1)
    );
}

#[test]
fn an_entry_id_above_the_bound_is_refused() {
    for id in [MAX_ENTRY_ID + 1, u64::MAX] {
        let mut v = saved(&sample());
        v["entries"][0]["id"] = json!(id);
        assert!(matches!(load(&v), Err(FileError::Invalid(_))), "{id}");
    }
}

#[test]
fn a_provenance_input_above_the_bound_is_refused() {
    let mut v = saved(&sample());
    v["entries"][1]["provenance"]["inputs"] = json!([u64::MAX]);
    assert!(matches!(load(&v), Err(FileError::Invalid(_))));
}

// The lexer's caps hold for files too.

#[test]
fn a_number_past_the_cap_in_a_file_is_refused() {
    let mut v = saved(&sample());
    v["entries"][0]["text"] = json!("1e-100001");
    assert!(matches!(load(&v), Err(FileError::Invalid(_))));
}

#[test]
fn a_name_past_the_cap_in_a_file_is_refused() {
    let mut v = saved(&sample());
    v["entries"][0]["text"] = json!("a".repeat(256));
    assert!(matches!(load(&v), Err(FileError::Invalid(_))));
}

#[test]
fn the_kind_is_read_from_the_text_not_trusted() {
    let mut v = saved(&sample());
    v["entries"][0]["kind"] = json!("expression");
    let s = load(&v).expect("loads");
    assert!(s.definitions().get("f").is_some());
}

#[test]
fn unknown_fields_are_ignored() {
    let mut v = saved(&sample());
    v["future"] = json!({ "anything": 1 });
    v["later"] = json!([{ "id": 1 }]);
    v["settings"]["new_setting"] = json!(true);
    v["entries"][0]["label"] = json!("main");
    v["entries"][1]["provenance"]["duration_ms"] = json!(12);
    assert_eq!(load(&v), Ok(sample()));
}

#[test]
fn a_newer_version_is_refused_with_a_clear_message() {
    let mut v = saved(&sample());
    v["format_version"] = json!(2);
    let err = load(&v).expect_err("too new");
    assert_eq!(
        err,
        FileError::NewerVersion {
            found: 2,
            supported: 1
        }
    );
    let message = err.to_string();
    assert!(message.contains("newer"), "{message}");
    assert!(message.contains('2') && message.contains('1'), "{message}");
}

#[test]
fn another_format_is_refused() {
    let mut v = saved(&sample());
    v["format"] = json!("something-else");
    assert!(matches!(load(&v), Err(FileError::WrongFormat(f)) if f == "something-else"));
}

#[test]
fn bad_json_is_refused() {
    assert!(matches!(
        Session::from_json("{ not json"),
        Err(FileError::Invalid(_))
    ));
    assert!(matches!(
        Session::from_json("[]"),
        Err(FileError::Invalid(_))
    ));
}

#[test]
fn a_bad_expression_is_refused() {
    let mut v = saved(&sample());
    v["entries"][0]["text"] = json!("x +");
    assert!(matches!(load(&v), Err(FileError::Invalid(_))));
}

#[test]
fn a_repeated_id_is_refused() {
    let mut v = saved(&sample());
    v["entries"][2]["id"] = json!(1);
    assert_eq!(load(&v), Err(FileError::DuplicateId(EntryId(1))));
}

// ---- migrations ----

#[test]
fn the_current_version_needs_no_migration() {
    let v = saved(&sample());
    assert_eq!(migrate(v.clone(), FORMAT_VERSION), Ok(v));
}

#[test]
fn migrate_refuses_a_version_it_does_not_know() {
    let v = saved(&sample());
    assert_eq!(
        migrate(v.clone(), 2),
        Err(FileError::NewerVersion {
            found: 2,
            supported: 1
        })
    );
    assert_eq!(migrate(v, 0), Err(FileError::UnknownVersion(0)));
}

#[test]
fn every_expression_reloads() {
    // canonical text covers every entry the parser can produce
    let exprs: Vec<Expr> = vec![
        eq(add(vec![mul(vec![int(2), sym("x")]), int(3)]), int(11)),
        vector(vec![int(1), sym("y")]),
        neg(div(sym("a"), sym("b"))),
        node(acas_expr::Head::Lt, vec![sym("x"), int(4)]),
    ];
    let mut s = Session::new();
    for e in &exprs {
        s.append(e.clone(), None, Provenance::Authored);
    }
    assert_eq!(Session::from_json(&s.to_json().expect("serializes")), Ok(s));
}

#[test]
fn an_entry_with_a_reserved_bound_variable_still_loads() {
    // `sum(i^2, i, 1, 4)` was accepted when it was saved; the file must open as it was.
    let mut s = Session::new();
    s.append(
        node(
            acas_expr::Head::Sum,
            vec![pow(sym("i"), int(2)), sym("i"), int(1), int(4)],
        ),
        None,
        Provenance::Authored,
    );
    let text = s.to_json().expect("serializes");
    assert!(text.contains("sum(i^2, i, 1, 4)"), "{text}");
    assert_eq!(Session::from_json(&text), Ok(s));
}
