//! The engine's view of the session settings (moved with `eval_settings` from the app in P5.6;
//! first written in P4.1b).

use acas_commands::eval_settings;
use acas_engine::{
    AngleUnit as EngineAngle, Assumption, Domain as EngineDomain, EngineError, EvalSettings,
    VarDomain,
};
use acas_expr::Name;
use acas_session::{AngleUnit, Domain, SessionSettings};

#[test]
fn default_session_settings_convert_to_default_eval_settings() {
    assert_eq!(
        eval_settings(&SessionSettings::default()),
        Ok(EvalSettings::default())
    );
}

#[test]
fn domain_angle_unit_and_assumptions_convert() {
    let session = SessionSettings {
        domain: Domain::Complex,
        angle_unit: AngleUnit::Degree,
        assumptions: vec!["x > 0".into(), "n integer".into()],
        ..SessionSettings::default()
    };
    assert_eq!(
        eval_settings(&session),
        Ok(EvalSettings {
            domain: EngineDomain::Complex,
            angle_unit: EngineAngle::Degree,
            assumptions: vec![
                Assumption {
                    var: Name::new("x"),
                    domain: VarDomain::Positive,
                },
                Assumption {
                    var: Name::new("n"),
                    domain: VarDomain::Integer,
                },
            ],
        })
    );
}

#[test]
fn an_unreadable_assumption_is_an_error() {
    let session = SessionSettings {
        assumptions: vec!["x > 0".into(), "x positive".into()],
        ..SessionSettings::default()
    };
    assert!(matches!(
        eval_settings(&session),
        Err(EngineError::Unsupported(_))
    ));
}
