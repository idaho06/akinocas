//! The precision mode and its digits in the evaluation settings: defaults, serde, and request
//! text written before the fields existed.

use acas_engine::{
    AngleUnit, Domain, EngineOp, EngineRequest, EvalOrder, EvalSettings, Precision, SimplifyOptions,
};
use acas_expr::build::*;
use serde_json::json;

#[test]
fn the_defaults_are_exact_with_six_digits() {
    let settings = EvalSettings::default();
    assert_eq!(settings.precision, Precision::Exact);
    assert_eq!(Precision::default(), Precision::Exact);
    assert_eq!(settings.precision_digits, 6);
}

#[test]
fn the_precision_fields_round_trip() {
    for precision in [Precision::Exact, Precision::Mixed, Precision::Approximate] {
        let settings = EvalSettings {
            domain: Domain::Complex,
            angle_unit: AngleUnit::Degree,
            precision,
            precision_digits: 33,
            ..EvalSettings::default()
        };
        let text = serde_json::to_string(&settings).expect("serializes");
        let back: EvalSettings = serde_json::from_str(&text).expect("deserializes");
        assert_eq!(back, settings);
    }
}

#[test]
fn settings_text_without_the_fields_reads_as_exact_with_six_digits() {
    let text = json!({
        "domain": "Real",
        "angle_unit": "Radian",
        "assumptions": []
    })
    .to_string();
    let settings: EvalSettings = serde_json::from_str(&text).expect("an older text reads");
    assert_eq!(settings, EvalSettings::default());
}

#[test]
fn a_request_carries_the_precision() {
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr: func("sqrt", vec![int(2)]),
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: EvalSettings {
            precision: Precision::Mixed,
            precision_digits: 12,
            ..EvalSettings::default()
        },
        time_limit_ms: 5000,
        order: EvalOrder::Whole,
    };
    let text = serde_json::to_string(&request).expect("serializes");
    let back: EngineRequest = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, request);
    assert_eq!(back.settings.precision, Precision::Mixed);
    assert_eq!(back.settings.precision_digits, 12);
}
