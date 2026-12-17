//! Requests and responses serialize with canonical text inside.

use acas_engine::{
    AngleUnit, Assumption, Branch, Domain, EngineError, EngineOp, EngineOutput, EngineRequest,
    EngineResponse, Env, EnvDef, EvalOrder, EvalSettings, FactorAmount, LogMode, SimplifyOptions,
    TrigMode, VarDomain,
};
use acas_expr::build::*;
use acas_expr::{Expr, Name, print_canonical};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Debug;

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let text = serde_json::to_string(value).expect("serializes");
    let back: T = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(&back, value);
}

fn request(op: EngineOp) -> EngineRequest {
    EngineRequest {
        op,
        env: Env::default(),
        settings: EvalSettings::default(),
        time_limit_ms: 5000,
        order: EvalOrder::Whole,
    }
}

fn every_op() -> Vec<EngineOp> {
    let e = pow(add(vec![sym("a"), sym("b")]), int(2));
    vec![
        EngineOp::Simplify {
            expr: e.clone(),
            options: SimplifyOptions::default(),
        },
        EngineOp::Simplify {
            expr: e.clone(),
            options: SimplifyOptions {
                trig: TrigMode::Expand,
                log: LogMode::Collect,
                branch: Branch::Real,
            },
        },
        EngineOp::Expand {
            expr: e.clone(),
            vars: vec![],
        },
        EngineOp::Expand {
            expr: e.clone(),
            vars: vec![Name::new("a")],
        },
        EngineOp::Factor {
            expr: e.clone(),
            amount: FactorAmount::Radical,
            vars: vec![Name::new("a"), Name::new("b")],
        },
        EngineOp::Approximate {
            expr: e.clone(),
            digits: 6,
        },
        EngineOp::Solve {
            expr: eq(pow(sym("x"), int(3)), neg(int(8))),
            vars: vec![Name::new("x")],
        },
        EngineOp::Check(eq(sym("x"), sym("x"))),
    ]
}

fn eq(lhs: Expr, rhs: Expr) -> Expr {
    node(acas_expr::Head::Eq, vec![lhs, rhs])
}

#[test]
fn every_op_round_trips_through_json() {
    for op in every_op() {
        round_trip(&request(op));
    }
}

#[test]
fn a_full_request_round_trips() {
    let req = EngineRequest {
        op: EngineOp::Simplify {
            expr: call("f", vec![sym("a")]),
            options: SimplifyOptions::default(),
        },
        env: Env {
            defs: vec![EnvDef {
                target: sym("a"),
                value: int(2),
            }],
        },
        settings: EvalSettings {
            domain: Domain::Complex,
            angle_unit: AngleUnit::Degree,
            assumptions: vec![Assumption {
                var: Name::new("a"),
                domain: VarDomain::Positive,
            }],
            ..Default::default()
        },
        time_limit_ms: 30_000,
        order: EvalOrder::Whole,
    };
    round_trip(&req);
}

#[test]
fn request_holds_canonical_text() {
    let expr = add(vec![sym("x"), int(1)]);
    let req = request(EngineOp::Simplify {
        expr: expr.clone(),
        options: SimplifyOptions::default(),
    });
    let json: serde_json::Value = serde_json::to_value(&req).expect("serializes");
    assert_eq!(json["op"]["Simplify"]["expr"], print_canonical(&expr));
    assert_eq!(json["time_limit_ms"], 5000);
}

#[test]
fn output_defaults_to_no_results_and_no_note() {
    assert_eq!(
        EngineOutput::default(),
        EngineOutput {
            results: vec![],
            note: None,
            warning: None,
        }
    );
}

#[test]
fn ok_response_round_trips() {
    let resp: EngineResponse = Ok(EngineOutput {
        results: vec![sym("x"), int(2)],
        note: None,
        warning: None,
    });
    round_trip(&resp);
    let with_note: EngineResponse = Ok(EngineOutput {
        results: vec![],
        note: Some("No solutions found".into()),
        warning: None,
    });
    round_trip(&with_note);
}

#[test]
fn a_warning_round_trips_and_an_output_without_one_decodes() {
    let warned: EngineResponse = Ok(EngineOutput {
        results: vec![sym("x")],
        note: None,
        warning: Some("check the bounds".into()),
    });
    round_trip(&warned);
    // An output with no warning does not carry the field.
    let json: serde_json::Value =
        serde_json::to_value(EngineOutput::default()).expect("serializes");
    assert!(json.get("warning").is_none(), "{json}");
    // A payload written without the field decodes to no warning.
    let plain: EngineOutput =
        serde_json::from_str(r#"{"results":[],"note":"n"}"#).expect("deserializes");
    assert_eq!(plain.warning, None);
    assert_eq!(plain.note.as_deref(), Some("n"));
}

#[test]
fn every_error_round_trips() {
    let errors = [
        EngineError::Unsupported("Limit from one side".into()),
        EngineError::Timeout,
        EngineError::Cancelled,
        EngineError::Math("division by zero".into()),
        EngineError::Internal("panic".into()),
        EngineError::TooLarge("result has 2000000 characters".into()),
    ];
    for err in errors {
        let resp: EngineResponse = Err(err);
        round_trip(&resp);
    }
}

#[test]
fn errors_have_messages() {
    let msg = EngineError::Math("division by zero".into()).to_string();
    assert!(msg.contains("division by zero"), "{msg}");
    assert!(!EngineError::Timeout.to_string().is_empty());
    let msg = EngineError::TooLarge("result nests too deeply".into()).to_string();
    assert!(msg.contains("result nests too deeply"), "{msg}");
}

#[test]
fn a_request_without_an_order_reads_as_whole() {
    let mut value = serde_json::to_value(request(EngineOp::Check(int(1)))).expect("serializes");
    value.as_object_mut().expect("an object").remove("order");
    let back: EngineRequest = serde_json::from_value(value).expect("deserializes");
    assert_eq!(back.order, EvalOrder::Whole);
}

#[test]
fn the_order_round_trips_with_snake_case_names() {
    for (order, name) in [
        (EvalOrder::Whole, "whole"),
        (EvalOrder::InnermostFirst, "innermost_first"),
    ] {
        let mut req = request(EngineOp::Check(int(1)));
        req.order = order;
        let value = serde_json::to_value(&req).expect("serializes");
        assert_eq!(value["order"], name);
        round_trip(&req);
    }
}
