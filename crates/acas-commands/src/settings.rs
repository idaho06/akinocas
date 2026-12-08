//! The engine's view of the session settings (moved from the app, P5.3b).

use acas_engine::{AngleUnit, Assumption, Domain, EngineError, EvalSettings};
use acas_session::SessionSettings;

/// The engine's evaluation settings for `settings`: the domain, the angle unit and the parsed
/// assumptions. An assumption that does not parse is an error (`Assumption::parse`). For a
/// whole session, the caller passes its settings with [`acas_session::Session::assumptions`] as
/// the `assumptions`, so every declaration entry's assumptions reach the engine
/// (implementation-plan P9.8c; ADR 0031 §7).
pub fn eval_settings(settings: &SessionSettings) -> Result<EvalSettings, EngineError> {
    let domain = match settings.domain {
        acas_session::Domain::Real => Domain::Real,
        acas_session::Domain::Complex => Domain::Complex,
    };
    let angle_unit = match settings.angle_unit {
        acas_session::AngleUnit::Radian => AngleUnit::Radian,
        acas_session::AngleUnit::Degree => AngleUnit::Degree,
    };
    let assumptions = settings
        .assumptions
        .iter()
        .map(|text| Assumption::parse(text))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(EvalSettings {
        domain,
        angle_unit,
        assumptions,
    })
}

/// The plot evaluator's angle unit of the session's angle setting (ADR 0028 §6: in degrees the
/// trigonometric arguments are converted).
pub fn plot_angle(unit: acas_session::AngleUnit) -> acas_plot::Angle {
    match unit {
        acas_session::AngleUnit::Radian => acas_plot::Angle::Radian,
        acas_session::AngleUnit::Degree => acas_plot::Angle::Degree,
    }
}
