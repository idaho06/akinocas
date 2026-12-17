//! The precision mode, the session digits and the two radixes: defaults, the file spelling
//! (only values that differ from the default are written, an older file reads as the defaults,
//! an out-of-range value is refused) and undo.

use acas_session::{FileError, Precision, Session, SessionSettings};
use serde_json::{Value, json};

fn saved(s: &Session) -> Value {
    serde_json::from_str(&s.to_json().expect("serializes")).expect("the file is JSON")
}

fn with(settings: SessionSettings) -> Session {
    let mut s = Session::new();
    s.set_settings(settings);
    s
}

/// A session file whose settings object is `settings`.
fn file_with(settings: Value) -> String {
    json!({
        "format": "akinocas-session",
        "format_version": 1,
        "app_version": "test",
        "settings": settings,
        "entries": []
    })
    .to_string()
}

/// The four settings every older file has.
fn old_settings() -> Value {
    json!({
        "input_mode": "character",
        "implicit_mul": "normal",
        "domain": "real",
        "angle_unit": "radian",
        "assumptions": []
    })
}

fn with_extra(key: &str, value: Value) -> Value {
    let mut settings = old_settings();
    settings[key] = value;
    settings
}

#[test]
fn the_defaults_are_exact_no_digits_and_base_ten() {
    let s = SessionSettings::default();
    assert_eq!(s.precision, Precision::Exact);
    assert_eq!(Precision::default(), Precision::Exact);
    assert_eq!(s.digits, None);
    assert_eq!(s.radix_in, 10);
    assert_eq!(s.radix_out, 10);
}

#[test]
fn a_default_session_writes_none_of_the_four() {
    let settings = &saved(&Session::new())["settings"];
    for key in ["precision", "digits", "radix_in", "radix_out"] {
        assert!(settings.get(key).is_none(), "{key} is written: {settings}");
    }
}

#[test]
fn each_value_that_differs_is_written_alone() {
    let settings = |change: fn(&mut SessionSettings)| {
        let mut base = SessionSettings::default();
        change(&mut base);
        saved(&with(base))["settings"].clone()
    };
    assert_eq!(
        settings(|s| s.precision = Precision::Mixed)["precision"],
        "mixed"
    );
    assert_eq!(
        settings(|s| s.precision = Precision::Approximate)["precision"],
        "approximate"
    );
    assert_eq!(settings(|s| s.digits = Some(12))["digits"], 12);
    assert_eq!(settings(|s| s.radix_in = 16)["radix_in"], 16);
    assert_eq!(settings(|s| s.radix_out = 2)["radix_out"], 2);
    // Only the one that changed is there.
    let only_digits = settings(|s| s.digits = Some(12));
    assert!(only_digits.get("precision").is_none());
    assert!(only_digits.get("radix_out").is_none());
}

#[test]
fn the_four_round_trip() {
    let settings = SessionSettings {
        precision: Precision::Approximate,
        digits: Some(33),
        radix_in: 16,
        radix_out: 2,
        ..SessionSettings::default()
    };
    let text = with(settings.clone()).to_json().expect("serializes");
    let back = Session::from_json(&text).expect("reads");
    assert_eq!(back.settings(), &settings);
}

#[test]
fn an_older_file_reads_as_the_defaults() {
    let s = Session::from_json(&file_with(old_settings())).expect("reads");
    let settings = s.settings();
    assert_eq!(settings.precision, Precision::Exact);
    assert_eq!(settings.digits, None);
    assert_eq!((settings.radix_in, settings.radix_out), (10, 10));
}

#[test]
fn a_file_may_hold_one_of_the_four() {
    let s = Session::from_json(&file_with(with_extra("precision", json!("mixed")))).expect("reads");
    assert_eq!(s.settings().precision, Precision::Mixed);
    assert_eq!(s.settings().radix_out, 10);
}

#[test]
fn the_edges_of_the_ranges_read() {
    for (key, value) in [
        ("digits", 1),
        ("digits", 100),
        ("radix_in", 2),
        ("radix_in", 36),
        ("radix_out", 2),
        ("radix_out", 36),
    ] {
        let result = Session::from_json(&file_with(with_extra(key, json!(value))));
        assert!(result.is_ok(), "{key} = {value}: {result:?}");
    }
}

#[test]
fn a_value_out_of_range_is_refused() {
    for (key, value) in [
        ("digits", 0),
        ("digits", 101),
        ("radix_in", 0),
        ("radix_in", 1),
        ("radix_in", 37),
        ("radix_out", 1),
        ("radix_out", 37),
    ] {
        let result = Session::from_json(&file_with(with_extra(key, json!(value))));
        assert!(
            matches!(result, Err(FileError::Invalid(_))),
            "{key} = {value}: {result:?}"
        );
    }
}

#[test]
fn an_unknown_precision_is_refused() {
    let result = Session::from_json(&file_with(with_extra("precision", json!("loose"))));
    assert!(matches!(result, Err(FileError::Invalid(_))), "{result:?}");
}

#[test]
fn a_change_is_one_undo_step() {
    let mut s = Session::new();
    s.set_settings(SessionSettings {
        precision: Precision::Mixed,
        digits: Some(20),
        radix_out: 8,
        ..SessionSettings::default()
    });
    assert_eq!(s.settings().precision, Precision::Mixed);
    assert!(s.undo());
    assert_eq!(s.settings(), &SessionSettings::default());
    assert!(s.redo());
    assert_eq!(s.settings().digits, Some(20));
}
