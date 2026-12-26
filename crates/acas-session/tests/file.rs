//! The session file `*.acas`: JSON, expressions as canonical text, forward-tolerant, versioned;
//! and loading a file that has unreadable parts.

use std::collections::BTreeMap;

use acas_expr::build::*;
use acas_expr::parser::{ImplicitMul, InputMode};
use acas_expr::{Expr, Path, parse_canonical};
use acas_session::{
    AngleUnit, ArgValue, Body, CommentAlign, CommentSize, CommentSpan, Curve, Domain, Entry,
    EntryId, FORMAT_VERSION, FileError, LoadPart, LoadProblem, MAX_ENTRY_ID, Provenance, Session,
    SessionSettings, Unreadable, comment_edit_line, comment_line, migrate, parse_comment,
    plain_comment,
};
use insta::assert_snapshot;
use proptest::prelude::*;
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

// ---- unreadable parts ----

/// Two texts that are not canonical expressions.
const RESERVED: &str = "trace(v) := v^2";
const BAD_DOMAIN: &str = "x :∈ Quaternion";

const RECOVERING: [Unreadable; 2] = [Unreadable::KeepAsComment, Unreadable::Ignore];
const POLICIES: [Unreadable; 3] = [
    Unreadable::Refuse,
    Unreadable::KeepAsComment,
    Unreadable::Ignore,
];

fn load_with(value: &Value, policy: Unreadable) -> Result<(Session, Vec<LoadProblem>), FileError> {
    Session::from_json_with(&value.to_string(), policy)
}

fn recover(value: &Value, policy: Unreadable) -> (Session, Vec<LoadProblem>) {
    load_with(value, policy).unwrap_or_else(|e| panic!("{policy:?}: {e}"))
}

/// Why a text is not a canonical expression, without the place in the text.
fn why(text: &str) -> String {
    parse_canonical(text).expect_err(text).kind.to_string()
}

fn problem(part: LoadPart, position: usize, text: &str) -> LoadProblem {
    LoadProblem {
        part,
        position,
        text: text.to_string(),
        reason: why(text),
    }
}

/// `#1: x`, `#2: y`, `#3: z`, `#4: w`, with the ids 1 to 4.
fn four() -> Session {
    let mut s = Session::new();
    for name in ["x", "y", "z", "w"] {
        s.append(sym(name), Some(name.into()), Provenance::Authored);
    }
    s
}

fn ids(s: &Session) -> Vec<u64> {
    s.entries().iter().map(|e| e.id.0).collect()
}

/// The text a comment shows, which is one plain run: normal size, left aligned.
fn shown(entry: &Entry) -> String {
    let Body::Comment(stored) = &entry.body else {
        panic!("a comment: {entry:?}");
    };
    let doc = parse_comment(stored);
    assert_eq!(
        (doc.size, doc.align),
        (CommentSize::Normal, CommentAlign::Left),
        "{stored:?}"
    );
    match doc.spans.as_slice() {
        [
            CommentSpan::Text {
                text,
                bold: false,
                italic: false,
            },
        ] => text.clone(),
        spans => panic!("one plain run: {stored:?} reads as {spans:?}"),
    }
}

/// Opening a comment in the author line and accepting it stores the same markup.
fn assert_edits_to_itself(stored: &str) {
    let session = Session::new();
    let line = comment_edit_line(stored, &session);
    assert_eq!(
        comment_line(&line, &session),
        Some(Ok(stored.to_string())),
        "{line:?}"
    );
}

/// `#1` and `#3` readable, `#2` and `#4` not; `#2` was typed and `#4` made by a command.
fn two_bad_entries() -> Value {
    let mut v = saved(&four());
    v["entries"][1]["text"] = json!(RESERVED);
    v["entries"][3]["text"] = json!(BAD_DOMAIN);
    v["entries"][3]["provenance"] = json!({
        "type": "command",
        "command": "algebra.simplify",
        "inputs": [1],
        "selection": null,
        "args": {},
        "settings": v["settings"],
    });
    v
}

fn two_problems() -> Vec<LoadProblem> {
    vec![
        problem(LoadPart::Entry, 2, RESERVED),
        problem(LoadPart::Entry, 4, BAD_DOMAIN),
    ]
}

#[test]
fn keep_puts_a_comment_in_the_place_of_each_unreadable_entry() {
    let (s, problems) = recover(&two_bad_entries(), Unreadable::KeepAsComment);
    assert_eq!(problems, two_problems());
    assert_eq!(ids(&s), [1, 2, 3, 4]);
    let entries = s.entries();
    assert_eq!(
        shown(&entries[1]),
        "Unreadable (this name is reserved): trace(v) := v^2"
    );
    assert_eq!(
        shown(&entries[3]),
        format!("Unreadable ({}): {BAD_DOMAIN}", why(BAD_DOMAIN))
    );
    for index in [1, 3] {
        assert_eq!(entries[index].input, None);
        assert_eq!(entries[index].provenance, Provenance::Authored);
    }
    assert_eq!(entries[0].expr(), Some(&sym("x")));
    assert_eq!(entries[2].expr(), Some(&sym("z")));
    assert_eq!(entries[2].input.as_deref(), Some("z"));
}

#[test]
fn ignore_leaves_the_unreadable_entries_out() {
    let (s, problems) = recover(&two_bad_entries(), Unreadable::Ignore);
    assert_eq!(problems, two_problems());
    assert_eq!(ids(&s), [1, 3]);
    assert_eq!(s.entries()[0].expr(), Some(&sym("x")));
    assert_eq!(s.entries()[1].expr(), Some(&sym("z")));
}

#[test]
fn an_unreadable_argument_leaves_the_entry_as_if_typed() {
    let mut v = saved(&sample());
    v["entries"][1]["provenance"]["args"]["point"] = json!({ "expr": "1 +" });
    // A second bad argument of the same entry is the same problem.
    v["entries"][1]["provenance"]["args"]["upper"] = json!({ "expr": "2 +" });
    for policy in RECOVERING {
        let (s, problems) = recover(&v, policy);
        assert_eq!(
            problems,
            [problem(LoadPart::Origin, 2, "1 +")],
            "{policy:?}"
        );
        assert_eq!(ids(&s), [1, 2, 3], "{policy:?}");
        assert_eq!(s.entries()[1].expr(), sample().entries()[1].expr());
        assert_eq!(s.entries()[1].provenance, Provenance::Authored);
    }
}

#[test]
fn an_unreadable_entry_text_hides_its_unreadable_argument() {
    let mut v = saved(&sample());
    v["entries"][1]["text"] = json!(RESERVED);
    v["entries"][1]["provenance"]["args"]["point"] = json!({ "expr": "1 +" });
    for policy in RECOVERING {
        let (_, problems) = recover(&v, policy);
        assert_eq!(
            problems,
            [problem(LoadPart::Entry, 2, RESERVED)],
            "{policy:?}"
        );
    }
}

/// `four()` with a plot of three curves, `second` between two readable ones.
fn with_curve(second: Value) -> Value {
    let mut v = saved(&four());
    v["plots"] = json!([{
        "curves": [
            { "expr": "x" },
            second,
            { "expr": "[cos(t), sin(t)]", "range": ["-pi", "pi"] },
        ],
        "view": { "x": [-5.0, 5.0], "y": [-2.0, 2.0], "lock_aspect": false, "grid": false },
        "pane": "under",
        "last_pane": "under",
    }]);
    v
}

#[test]
fn an_unreadable_curve_is_left_out() {
    let count = |n: u32| format!("discrete count {n} is outside 2..=10000");
    let cases = [
        (json!({ "expr": "x +" }), "x +", why("x +")),
        (
            json!({ "expr": "x", "range": ["t +", "1"] }),
            "t +",
            why("t +"),
        ),
        (
            json!({ "expr": "x", "range": ["0", "1 +"] }),
            "1 +",
            why("1 +"),
        ),
        (
            json!({ "expr": "x^2", "discrete": 20000 }),
            "x^2",
            count(20000),
        ),
        (json!({ "expr": "x^3", "discrete": 1 }), "x^3", count(1)),
    ];
    let good = recover(&with_curve(json!({ "expr": "y" })), Unreadable::Refuse).0;
    for (curve, text, reason) in cases {
        for policy in RECOVERING {
            let (s, problems) = recover(&with_curve(curve.clone()), policy);
            assert_eq!(
                problems,
                [LoadProblem {
                    part: LoadPart::Curve,
                    position: 2,
                    text: text.to_string(),
                    reason: reason.clone(),
                }],
                "{curve}"
            );
            assert_eq!(
                s.curves(),
                [good.curves()[0].clone(), good.curves()[2].clone()]
            );
            assert_eq!(s.plot_view(), good.plot_view());
            assert_eq!(s.pane(), good.pane());
            assert_eq!(ids(&s), [1, 2, 3, 4]);
        }
    }
}

#[test]
fn a_curve_with_two_faults_is_one_problem() {
    let v = with_curve(json!({ "expr": "x +", "discrete": 1 }));
    let (s, problems) = recover(&v, Unreadable::Ignore);
    assert_eq!(s.curves().len(), 2);
    let parts: Vec<_> = problems.iter().map(|p| (p.part, p.position)).collect();
    assert_eq!(parts, [(LoadPart::Curve, 2)]);
}

#[test]
fn the_entries_are_reported_before_the_curves() {
    let mut v = with_curve(json!({ "expr": "x +" }));
    v["entries"][3]["text"] = json!(RESERVED);
    let (_, problems) = recover(&v, Unreadable::Ignore);
    assert_eq!(
        problems,
        [
            problem(LoadPart::Entry, 4, RESERVED),
            problem(LoadPart::Curve, 2, "x +"),
        ]
    );
}

#[test]
fn a_kept_comment_shows_the_text_as_it_was() {
    // The text in the file, and as the comment shows it: control characters are spaces, and a
    // comment does not end with one.
    let cases = [
        ("2*x*y +", "2*x*y +"),
        ("a ** b **", "a ** b **"),
        ("x + #{3}", "x + #{3}"),
        ("x + #3 +", "x + #3 +"),
        (r"x \ y", r"x \ y"),
        (r"x + \", r"x + \"),
        (r#"x + "y""#, r#"x + "y""#),
        ("# title", "# title"),
        ("x +\ny + ", "x + y +"),
    ];
    for (text, plain) in cases {
        let mut v = saved(&four());
        v["entries"][0]["text"] = json!(text);
        let (s, _) = recover(&v, Unreadable::KeepAsComment);
        let entry = &s.entries()[0];
        assert_eq!(shown(entry), format!("Unreadable ({}): {plain}", why(text)));
        let Body::Comment(stored) = &entry.body else {
            panic!("a comment: {entry:?}");
        };
        assert_edits_to_itself(stored);
    }
}

#[test]
fn plain_text_that_looks_like_markup_stays_plain() {
    for text in [
        "# large",
        "## medium",
        "->centered<-",
        "**bold** and *italic*",
        "#3",
        "#{3}",
        r"\#{3}",
        r#"ends with a quote""#,
        r"ends with a backslash \",
    ] {
        let stored = plain_comment(text);
        let mut session = Session::new();
        session.append_comment(stored.clone());
        assert_eq!(shown(&session.entries()[0]), text);
        assert_edits_to_itself(&stored);
    }
}

proptest! {
    #[test]
    fn any_text_reads_back_as_plain_text(text in r#"[a-z0-9 *#\\"{}<>().\-\n\tπ]{0,24}"#) {
        let spaced: String = text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let plain = spaced.trim_end();
        let stored = plain_comment(&text);
        let doc = parse_comment(&stored);
        prop_assert_eq!(doc.size, CommentSize::Normal);
        prop_assert_eq!(doc.align, CommentAlign::Left);
        let spans: Vec<CommentSpan> = (!plain.is_empty())
            .then(|| CommentSpan::Text {
                text: plain.to_string(),
                bold: false,
                italic: false,
            })
            .into_iter()
            .collect();
        prop_assert_eq!(doc.spans, spans);
        let session = Session::new();
        let line = comment_edit_line(&stored, &session);
        prop_assert_eq!(comment_line(&line, &session), Some(Ok(stored.clone())));
    }
}

#[test]
fn new_ids_stay_above_every_id_of_a_recovered_file() {
    let next = |v: &Value, policy| {
        let (mut s, _) = recover(v, policy);
        s.append(sym("n"), None, Provenance::Authored).0
    };
    // An unreadable entry: its own id and its inputs.
    let mut v = two_bad_entries();
    v["entries"][1]["id"] = json!(40);
    for policy in RECOVERING {
        assert_eq!(next(&v, policy), 41, "{policy:?}");
    }
    v["entries"][3]["provenance"]["inputs"] = json!([90]);
    for policy in RECOVERING {
        assert_eq!(next(&v, policy), 91, "{policy:?}");
    }
    // The inputs of a dropped origin.
    let mut v = saved(&sample());
    v["entries"][1]["provenance"]["inputs"] = json!([200]);
    v["entries"][1]["provenance"]["args"]["point"] = json!({ "expr": "1 +" });
    for policy in RECOVERING {
        assert_eq!(next(&v, policy), 201, "{policy:?}");
    }
    // The source of a left-out curve.
    let v = with_curve(json!({ "expr": "x +", "source": 120 }));
    for policy in RECOVERING {
        assert_eq!(next(&v, policy), 121, "{policy:?}");
    }
}

#[test]
fn a_readable_file_loads_the_same_under_every_policy() {
    let mut s = sample();
    s.add_curves(vec![Curve {
        expr: sym("x"),
        source: Some(EntryId(1)),
        range: None,
        discrete: None,
        domain: Vec::new(),
    }]);
    let v = saved(&s);
    let expected = load(&v).expect("loads");
    for policy in POLICIES {
        assert_eq!(
            load_with(&v, policy),
            Ok((expected.clone(), Vec::new())),
            "{policy:?}"
        );
    }
}

#[test]
fn what_is_not_about_one_part_refuses_under_every_policy() {
    let good = || saved(&four());
    let mut files = vec!["{ not json".to_string(), "[]".to_string()];
    let mut add = |edit: &dyn Fn(&mut Value)| {
        let mut v = good();
        edit(&mut v);
        files.push(v.to_string());
    };
    add(&|v| v["format"] = json!("something-else"));
    add(&|v| v["format_version"] = json!(2));
    add(&|v| v["entries"][0] = json!({ "id": 1 }));
    add(&|v| v["settings"]["digits"] = json!(0));
    add(&|v| v["entries"][2]["id"] = json!(1));
    add(&|v| v["entries"][0]["id"] = json!(MAX_ENTRY_ID + 1));
    add(&|v| v["plots"] = json!({}));
    add(&|v| *v = with_curve(json!({ "expr": 1 })));
    for text in files {
        let expected = Session::from_json(&text).expect_err(&text);
        for policy in POLICIES {
            assert_eq!(
                Session::from_json_with(&text, policy),
                Err(expected.clone()),
                "{policy:?}: {text}"
            );
        }
    }
}

#[test]
fn an_unreadable_part_still_counts_for_the_id_rules() {
    let too_high = MAX_ENTRY_ID + 1;
    let above = FileError::Invalid(format!("entry id {too_high} is above {MAX_ENTRY_ID}"));
    let repeated = FileError::DuplicateId(EntryId(2));

    // The unreadable entry `#2` and a later one with its id.
    let mut twice = two_bad_entries();
    twice["entries"][2]["id"] = json!(2);
    // The id of the unreadable entry `#2` is too high.
    let mut id = two_bad_entries();
    id["entries"][1]["id"] = json!(too_high);
    // An input of the unreadable entry `#4` is.
    let mut input = two_bad_entries();
    input["entries"][3]["provenance"]["inputs"] = json!([too_high]);
    // The source of an unreadable curve is.
    let source = with_curve(json!({ "expr": "x +", "source": too_high }));

    for policy in RECOVERING {
        assert_eq!(load_with(&twice, policy), Err(repeated.clone()));
        assert_eq!(load_with(&id, policy), Err(above.clone()));
        assert_eq!(load_with(&input, policy), Err(above.clone()));
        assert_eq!(load_with(&source, policy), Err(above.clone()));
    }
}

#[test]
fn refusing_reports_the_first_failure() {
    // Here the message says where in the text the parser stopped.
    let full = |text: &str| parse_canonical(text).expect_err(text).to_string();
    let entry = |what: &str, text: &str| {
        FileError::Invalid(format!(
            "entry #2: the {what} {text:?} does not parse as a canonical expression: {}",
            full(text)
        ))
    };
    let curve = |what: &str| {
        FileError::Plot(format!(
            "{what} \"x +\" does not parse as a canonical expression: {}",
            full("x +")
        ))
    };
    let mut argument = saved(&sample());
    argument["entries"][1]["provenance"]["args"]["point"] = json!({ "expr": "1 +" });
    let cases = [
        // Before the second unreadable entry and before anything about ids.
        (two_bad_entries(), entry("entry text", RESERVED)),
        (argument, entry("argument expression", "1 +")),
        (
            with_curve(json!({ "expr": "x +" })),
            curve("a curve's expr"),
        ),
        (
            with_curve(json!({ "expr": "x", "range": ["x +", "1"] })),
            curve("a range's min"),
        ),
        (
            with_curve(json!({ "expr": "x", "discrete": 20000 })),
            FileError::Plot("a curve's discrete count 20000 is outside 2..=10000".into()),
        ),
    ];
    for (v, expected) in cases {
        assert_eq!(load(&v), Err(expected.clone()), "{v}");
        assert_eq!(load_with(&v, Unreadable::Refuse), Err(expected), "{v}");
    }
}

#[test]
fn a_recovered_session_saves_to_a_readable_file() {
    let mut v = with_curve(json!({ "expr": "x +" }));
    v["entries"][1]["text"] = json!(RESERVED);
    for policy in RECOVERING {
        let (s, _) = recover(&v, policy);
        let (again, problems) = recover(&saved(&s), Unreadable::Refuse);
        assert_eq!(problems, []);
        assert_eq!(again.entries(), s.entries(), "{policy:?}");
        assert_eq!(again.curves(), s.curves(), "{policy:?}");
    }
}

#[test]
fn a_saved_entry_naming_an_optimization_function_is_a_load_problem() {
    for text in ["maximize(v) := v^2", "minimize := 3"] {
        let mut v = saved(&four());
        v["entries"][1]["text"] = json!(text);
        let (_, problems) = recover(&v, Unreadable::KeepAsComment);
        assert_eq!(problems, [problem(LoadPart::Entry, 2, text)]);
        assert!(problems[0].reason.contains("reserved"), "{text}");
    }
}
