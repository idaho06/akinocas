//! Command options: defaults as in Derive and serde round trips (implementation-plan P4.1a;
//! ADR 0024 §7).

use acas_engine::{Branch, FactorAmount, LogMode, SimplifyOptions, TrigMode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Debug;

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: T) {
    let text = serde_json::to_string(&value).expect("serializes");
    let back: T = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, value);
}

#[test]
fn defaults_are_derives() {
    assert_eq!(TrigMode::default(), TrigMode::Auto);
    assert_eq!(LogMode::default(), LogMode::Auto);
    assert_eq!(Branch::default(), Branch::Principal);
    assert_eq!(FactorAmount::default(), FactorAmount::Rational);
    assert_eq!(
        SimplifyOptions::default(),
        SimplifyOptions {
            trig: TrigMode::Auto,
            log: LogMode::Auto,
            branch: Branch::Principal,
        }
    );
}

#[test]
fn every_option_round_trips() {
    for t in [TrigMode::Auto, TrigMode::Collect, TrigMode::Expand] {
        round_trip(t);
    }
    for l in [LogMode::Auto, LogMode::Collect, LogMode::Expand] {
        round_trip(l);
    }
    for b in [Branch::Principal, Branch::Real, Branch::Any] {
        round_trip(b);
    }
    for f in [
        FactorAmount::Trivial,
        FactorAmount::Squarefree,
        FactorAmount::Rational,
        FactorAmount::Radical,
        FactorAmount::Complex,
    ] {
        round_trip(f);
    }
    round_trip(SimplifyOptions {
        trig: TrigMode::Expand,
        log: LogMode::Collect,
        branch: Branch::Real,
    });
}
