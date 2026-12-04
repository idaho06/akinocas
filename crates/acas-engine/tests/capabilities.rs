//! Capabilities: what an engine can do (implementation-plan P4.1a; ADR 0019).

use acas_engine::{Branch, Capabilities, Capability, FactorAmount, LogMode, OpKind, TrigMode};

fn every_capability() -> Vec<Capability> {
    let mut caps = Vec::new();
    for op in [
        OpKind::Simplify,
        OpKind::Expand,
        OpKind::Factor,
        OpKind::Approximate,
        OpKind::Solve,
        OpKind::Check,
    ] {
        caps.push(Capability::Op(op));
    }
    for t in [TrigMode::Auto, TrigMode::Collect, TrigMode::Expand] {
        caps.push(Capability::Trig(t));
    }
    for l in [LogMode::Auto, LogMode::Collect, LogMode::Expand] {
        caps.push(Capability::Log(l));
    }
    for b in [Branch::Principal, Branch::Real, Branch::Any] {
        caps.push(Capability::Branch(b));
    }
    for f in [
        FactorAmount::Trivial,
        FactorAmount::Squarefree,
        FactorAmount::Rational,
        FactorAmount::Radical,
        FactorAmount::Complex,
    ] {
        caps.push(Capability::Factor(f));
    }
    caps
}

#[test]
fn all_holds_every_capability_and_nothing_else() {
    let all = Capabilities::all();
    let every = every_capability();
    for cap in &every {
        assert!(all.supports(cap), "{cap:?}");
    }
    assert_eq!(all.0.len(), every.len());
}

#[test]
fn empty_supports_nothing() {
    let none = Capabilities::default();
    for cap in every_capability() {
        assert!(!none.supports(&cap), "{cap:?}");
    }
}

#[test]
fn supports_only_what_is_listed() {
    let caps = Capabilities(
        [
            Capability::Op(OpKind::Simplify),
            Capability::Trig(TrigMode::Auto),
        ]
        .into_iter()
        .collect(),
    );
    assert!(caps.supports(&Capability::Op(OpKind::Simplify)));
    assert!(caps.supports(&Capability::Trig(TrigMode::Auto)));
    assert!(!caps.supports(&Capability::Op(OpKind::Solve)));
    assert!(!caps.supports(&Capability::Trig(TrigMode::Expand)));
}

#[test]
fn capabilities_round_trip() {
    let all = Capabilities::all();
    let text = serde_json::to_string(&all).expect("serializes");
    let back: Capabilities = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, all);
}
