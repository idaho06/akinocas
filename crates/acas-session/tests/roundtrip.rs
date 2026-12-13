//! Golden session files and round-trip properties: parser output and nested groups reload
//! exactly; engine-only nodes reach a text fixpoint.

use std::collections::BTreeMap;

use acas_expr::build::*;
use acas_expr::{Expr, Head, Name, Path};
use acas_session::{ArgValue, Provenance, Session, SessionSettings};
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;

// The printers' tree generator, shared with acas-expr's tests: normal-form trees shaped like
// parser output, and the same with nested groups (`grouped`).
#[allow(dead_code)]
#[path = "../../acas-expr/tests/common/generate.rs"]
mod generate;
use generate::{grouped, top};

const BASIC: &str = include_str!("fixtures/v1-basic.acas");

// ---- golden files ----

/// What `fixtures/v1-basic.acas` holds, built in code.
fn basic() -> Session {
    let mut s = Session::new();
    let f = s.append(
        define(call("f", vec![sym("x")]), pow(sym("x"), int(2))),
        Some("f(x):=x^2".into()),
        Provenance::Authored,
    );
    let eq3 = s.append(
        eq(add(vec![mul(vec![int(2), sym("x")]), int(3)]), int(11)),
        Some("2x+3=11".into()),
        Provenance::Authored,
    );
    s.append_comment("solve the equation next".into());
    let mut args = BTreeMap::new();
    args.insert("var".to_string(), ArgValue::Text("x".into()));
    args.insert("order".to_string(), ArgValue::Int(1));
    s.append(
        node(
            Head::Diff,
            vec![call("f", vec![sym("x")]), sym("x"), int(1)],
        ),
        None,
        Provenance::Command {
            command: "calculus.diff".into(),
            inputs: vec![f],
            selection: Some(Path(vec![0])),
            args,
            settings: SessionSettings::default(),
        },
    );
    // a rewriting command on a part keeps the replaced part nested
    s.append(
        eq(
            add(vec![mul(vec![int(2), sym("x")]), add(vec![int(3), int(0)])]),
            int(11),
        ),
        None,
        Provenance::Command {
            command: "algebra.simplify".into(),
            inputs: vec![eq3],
            selection: Some(Path(vec![0, 1])),
            args: BTreeMap::new(),
            settings: SessionSettings::default(),
        },
    );
    s
}

#[test]
fn the_golden_file_loads_as_expected() {
    let loaded = Session::from_json(BASIC).expect("the fixture loads");
    assert_eq!(loaded, basic());
    for (got, want) in loaded.entries().iter().zip(basic().entries()) {
        assert_eq!(got.id, want.id);
        assert_eq!(got.input, want.input);
        assert_eq!(got.provenance, want.provenance);
    }
}

#[test]
fn saving_writes_the_golden_file() {
    // The exact bytes, in the field order of the file (header first; an entry's id, kind and
    // text before its provenance): a change to the file format shows up here first. The
    // fixture was written by version 0.0.0; the version is the only field allowed to differ.
    let expected = BASIC.replace(
        "\"app_version\": \"0.0.0\"",
        &format!("\"app_version\": \"{}\"", env!("CARGO_PKG_VERSION")),
    );
    assert_eq!(
        basic().to_json().expect("serializes").trim_end(),
        expected.trim_end()
    );
}

// ---- properties ----

/// A session of 0–6 entries: `exprs` in order, with a comment after every third one.
fn session_of(exprs: &[Expr]) -> Session {
    let mut s = Session::new();
    for (i, e) in exprs.iter().enumerate() {
        s.append(e.clone(), Some(format!("input {i}")), Provenance::Authored);
        if i % 3 == 2 {
            s.append_comment(format!("note {i}"));
        }
    }
    s
}

/// Engine-only leaves: exact fractions, which the parser never produces, and their
/// negations. A negative engine value arrives as `Neg(literal)` (`acas-symplex`'s `from_tree`),
/// so literals stay ≥ 0 as in normal form.
fn engine_leaf() -> impl Strategy<Value = Expr> {
    let fraction = (1i64..50, 2i64..50).prop_filter_map("a proper fraction", |(p, q)| {
        let r = BigRational::new(BigInt::from(p), BigInt::from(q));
        (!r.is_integer()).then_some(Expr::Rational(r))
    });
    prop_oneof![
        fraction.clone(),
        fraction.prop_map(neg),
        "[a-z]".prop_map(|v| sym(&v)),
    ]
}

/// Trees with engine-only nodes: the leaves above, `Opaque` nodes and engine functions the
/// parser does not know, inside sums, products, quotients and powers.
fn engine_tree() -> impl Strategy<Value = Expr> {
    engine_leaf().prop_recursive(3, 24, 3, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 2..=3).prop_map(|cs| node(Head::Add, cs)),
            proptest::collection::vec(inner.clone(), 2..=3).prop_map(|cs| node(Head::Mul, cs)),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| div(a, b)),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| pow(a, b)),
            proptest::collection::vec(inner.clone(), 1..=2)
                .prop_map(|cs| node(Head::Opaque("RootOf".into()), cs)),
            inner.prop_map(|a| node(Head::Fn(Name::new("Si")), vec![a])),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn parser_output_reloads_exactly(exprs in proptest::collection::vec(top(), 0..6)) {
        let s = session_of(&exprs);
        let loaded = Session::from_json(&s.to_json().expect("serializes")).expect("loads");
        prop_assert_eq!(loaded, s);
    }

    #[test]
    fn nested_groups_reload_exactly(exprs in proptest::collection::vec(grouped(), 1..6)) {
        let s = session_of(&exprs);
        let loaded = Session::from_json(&s.to_json().expect("serializes")).expect("loads");
        prop_assert_eq!(loaded, s);
    }

    #[test]
    fn engine_only_nodes_reach_a_text_fixpoint(exprs in proptest::collection::vec(engine_tree(), 1..4)) {
        // The value is kept but not the tree, so compare files, not sessions
        let first = session_of(&exprs).to_json().expect("serializes");
        let reloaded = Session::from_json(&first).expect("loads").to_json().expect("serializes");
        prop_assert_eq!(reloaded, first);
    }
}
