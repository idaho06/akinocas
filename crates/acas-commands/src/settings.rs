//! The engine's view of the session settings.

use acas_engine::{AngleUnit, Assumption, Domain, EngineError, EvalSettings, Precision};
use acas_session::SessionSettings;

/// The engine's evaluation settings for `settings`: the domain, the angle unit, the precision
/// with its digits and the parsed assumptions. An assumption that does not parse is an error
/// (`Assumption::parse`). For a whole session, the caller passes its settings with
/// [`acas_session::Session::assumptions`] as the `assumptions`, so every declaration entry's
/// assumptions reach the engine.
pub fn eval_settings(settings: &SessionSettings) -> Result<EvalSettings, EngineError> {
    let domain = match settings.domain {
        acas_session::Domain::Real => Domain::Real,
        acas_session::Domain::Complex => Domain::Complex,
    };
    let angle_unit = match settings.angle_unit {
        acas_session::AngleUnit::Radian => AngleUnit::Radian,
        acas_session::AngleUnit::Degree => AngleUnit::Degree,
    };
    let precision = match settings.precision {
        acas_session::Precision::Exact => Precision::Exact,
        acas_session::Precision::Mixed => Precision::Mixed,
        acas_session::Precision::Approximate => Precision::Approximate,
    };
    let assumptions = settings
        .assumptions
        .iter()
        .map(|text| Assumption::parse(text))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(EvalSettings {
        domain,
        angle_unit,
        precision,
        precision_digits: settings.digits.unwrap_or(6),
        assumptions,
    })
}

/// The plot evaluator's angle unit of the session's angle setting: in degrees the
/// trigonometric arguments are converted.
pub fn plot_angle(unit: acas_session::AngleUnit) -> acas_plot::Angle {
    match unit {
        acas_session::AngleUnit::Radian => acas_plot::Angle::Radian,
        acas_session::AngleUnit::Degree => acas_plot::Angle::Degree,
    }
}
