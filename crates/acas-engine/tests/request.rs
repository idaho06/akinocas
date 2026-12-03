//! Requests and responses serialize with canonical text inside (implementation-plan P2.2;
//! architecture.md §4.3).

use acas_engine::{EngineError, EngineOp, EngineRequest, EngineResponse};
use acas_expr::build::*;
use acas_expr::print_canonical;

fn simplify(expr: acas_expr::Expr) -> EngineRequest {
    EngineRequest {
        op: EngineOp::Simplify(expr),
        time_limit_ms: 5000,
    }
}

#[test]
fn request_round_trips_through_json() {
    let req = simplify(pow(add(vec![sym("a"), sym("b")]), int(2)));
    let text = serde_json::to_string(&req).expect("serializes");
    let back: EngineRequest = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, req);
}

#[test]
fn request_holds_canonical_text() {
    let expr = add(vec![sym("x"), int(1)]);
    let req = simplify(expr.clone());
    let json: serde_json::Value = serde_json::to_value(&req).expect("serializes");
    assert_eq!(json["op"]["Simplify"], print_canonical(&expr));
    assert_eq!(json["time_limit_ms"], 5000);
}

#[test]
fn ok_response_round_trips() {
    let resp: EngineResponse = Ok(vec![sym("x"), int(2)]);
    let text = serde_json::to_string(&resp).expect("serializes");
    let back: EngineResponse = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, resp);
}

#[test]
fn every_error_round_trips() {
    let errors = [
        EngineError::Unsupported("Limit from one side".into()),
        EngineError::Timeout,
        EngineError::Cancelled,
        EngineError::Math("division by zero".into()),
        EngineError::Internal("panic".into()),
    ];
    for err in errors {
        let resp: EngineResponse = Err(err);
        let text = serde_json::to_string(&resp).expect("serializes");
        let back: EngineResponse = serde_json::from_str(&text).expect("deserializes");
        assert_eq!(back, resp);
    }
}

#[test]
fn errors_have_messages() {
    let msg = EngineError::Math("division by zero".into()).to_string();
    assert!(msg.contains("division by zero"), "{msg}");
    assert!(!EngineError::Timeout.to_string().is_empty());
}
