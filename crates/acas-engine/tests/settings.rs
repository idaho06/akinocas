//! Evaluation settings, assumptions and definitions.

use acas_engine::{
    AngleUnit, Assumption, CancelToken, Domain, EngineError, Env, EnvDef, EvalSettings, VarDomain,
};
use acas_expr::build::*;
use acas_expr::{Expr, Name, parse_canonical};

fn assume(var: &str, domain: VarDomain) -> Assumption {
    Assumption {
        var: Name::new(var),
        domain,
    }
}

#[test]
fn settings_default_to_real_radian_and_no_assumptions() {
    assert_eq!(
        EvalSettings::default(),
        EvalSettings {
            domain: Domain::Real,
            angle_unit: AngleUnit::Radian,
            assumptions: vec![],
            ..Default::default()
        }
    );
}

#[test]
fn settings_round_trip() {
    let settings = EvalSettings {
        domain: Domain::Complex,
        angle_unit: AngleUnit::Degree,
        assumptions: vec![
            assume("x", VarDomain::Positive),
            assume("n", VarDomain::Integer),
        ],
        ..Default::default()
    };
    let text = serde_json::to_string(&settings).expect("serializes");
    let back: EvalSettings = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, settings);
}

#[test]
fn assumption_var_is_stored_as_text() {
    let json = serde_json::to_value(assume("x", VarDomain::Positive)).expect("serializes");
    assert_eq!(json["var"], "x");
}

#[test]
fn parse_accepts_each_form() {
    let cases = [
        ("x > 0", "x", VarDomain::Positive),
        ("x >= 0", "x", VarDomain::NonNegative),
        ("x < 0", "x", VarDomain::Negative),
        ("x <= 0", "x", VarDomain::NonPositive),
        ("x real", "x", VarDomain::Real),
        ("x complex", "x", VarDomain::Complex),
        ("n integer", "n", VarDomain::Integer),
    ];
    for (text, var, domain) in cases {
        assert_eq!(Assumption::parse(text), Ok(assume(var, domain)), "{text}");
    }
}

#[test]
fn parse_accepts_an_at_name() {
    let cases = [
        ("@1 real", "@1", VarDomain::Real),
        ("@n1 integer", "@n1", VarDomain::Integer),
        ("@n1 real", "@n1", VarDomain::Real),
        ("@n12 > 0", "@n12", VarDomain::Positive),
    ];
    for (text, var, domain) in cases {
        assert_eq!(Assumption::parse(text), Ok(assume(var, domain)), "{text}");
    }
}

/// The exact number `text`, as the engine stores a bound.
fn number(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

#[test]
fn parse_accepts_a_nonzero_bound() {
    let above = |text: &str, closed: bool| VarDomain::Above {
        bound: number(text),
        closed,
    };
    let below = |text: &str, closed: bool| VarDomain::Below {
        bound: number(text),
        closed,
    };
    let cases = [
        ("b > 1", above("1", false)),
        ("b >= 1", above("1", true)),
        ("b >= 1/2", above("1/2", true)),
        ("b > -1/2", above("-1/2", false)),
        ("b > -3", above("-3", false)),
        ("b < 5", below("5", false)),
        ("b <= 5", below("5", true)),
        ("b <= -2", below("-2", true)),
        ("b < 5/2", below("5/2", false)),
        ("b>0.5", above("0.5", false)),
        ("  b <= 3  ", below("3", true)),
    ];
    for (text, domain) in cases {
        assert_eq!(Assumption::parse(text), Ok(assume("b", domain)), "{text}");
    }
}

#[test]
fn a_zero_bound_is_still_a_sign() {
    for (text, domain) in [
        ("x > 0.0", VarDomain::Positive),
        ("x >= 0/5", VarDomain::NonNegative),
        ("x <= 0.00", VarDomain::NonPositive),
    ] {
        assert_eq!(Assumption::parse(text), Ok(assume("x", domain)), "{text}");
    }
}

#[test]
fn a_bound_round_trips_through_json() {
    let settings = EvalSettings {
        domain: Domain::Real,
        angle_unit: AngleUnit::Radian,
        assumptions: vec![
            Assumption::parse("b > 1").expect("parses"),
            Assumption::parse("b < -1/2").expect("parses"),
        ],
        ..Default::default()
    };
    let text = serde_json::to_string(&settings).expect("serializes");
    let back: EvalSettings = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, settings);
}

#[test]
fn parse_ignores_spacing() {
    assert_eq!(
        Assumption::parse("x>0"),
        Ok(assume("x", VarDomain::Positive))
    );
    assert_eq!(
        Assumption::parse("  y<=0 "),
        Ok(assume("y", VarDomain::NonPositive))
    );
    assert_eq!(
        Assumption::parse("t   real"),
        Ok(assume("t", VarDomain::Real))
    );
    assert_eq!(
        Assumption::parse("alpha_2 > 0"),
        Ok(assume("alpha_2", VarDomain::Positive))
    );
}

#[test]
fn parse_refuses_a_name_longer_than_the_lexer_allows() {
    assert!(Assumption::parse(&format!("{} > 0", "a".repeat(255))).is_ok());
    assert!(Assumption::parse(&format!("{} > 0", "a".repeat(256))).is_err());
}

#[test]
fn parse_refuses_anything_else() {
    for text in [
        "",
        "x",
        "0 < x",
        "x = 0",
        "x == 0",
        "x positive",
        "x real y",
        "2 > 0",
        "x + y > 0",
        "x > a",
        "x > 1 + 1",
        "x > inf",
        "x < -inf",
        "x > 1/0",
        "x > 1 2",
        "x >",
        "x >= 1,",
        "x > sqrt(2)",
        "> 0",
        "real",
    ] {
        assert!(
            matches!(Assumption::parse(text), Err(EngineError::Unsupported(_))),
            "{text:?} should be refused"
        );
    }
}

#[test]
fn env_defaults_empty_and_round_trips() {
    assert!(Env::default().defs.is_empty());
    let env = Env {
        defs: vec![
            EnvDef {
                target: sym("a"),
                value: add(vec![sym("b"), int(1)]),
            },
            EnvDef {
                target: call("f", vec![sym("x")]),
                value: pow(sym("x"), int(2)),
            },
        ],
    };
    let text = serde_json::to_string(&env).expect("serializes");
    let back: Env = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, env);
}

#[test]
fn cancel_token_starts_clear() {
    assert!(!CancelToken::new().is_cancelled());
    assert!(!CancelToken::default().is_cancelled());
}

#[test]
fn cancel_is_seen_by_clones_across_threads() {
    let token = CancelToken::new();
    let seen = token.clone();
    std::thread::spawn(move || token.cancel())
        .join()
        .expect("thread runs");
    assert!(seen.is_cancelled());
}
