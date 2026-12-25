//! The engine's view of the session settings.

use acas_engine::{AngleUnit, Assumption, Domain, EngineError, EvalSettings, Precision};
use acas_session::SessionSettings;

/// The digits an engine job of an MCP request uses when neither the request nor the session
/// says: the MCP server's own default.
pub const MCP_DEFAULT_DIGITS: u32 = 10;

/// The engine's evaluation settings for `settings`: the domain, the angle unit, the precision
/// with its digits and the parsed assumptions. The significant digits are the session's `digits`
/// when set, else `default_digits` — the surface's own default (the window's preference, or
/// [`MCP_DEFAULT_DIGITS`] for an MCP request). An assumption that does not parse is an error
/// (`Assumption::parse`). For a whole session, the caller passes its settings with
/// [`acas_session::Session::assumptions_for`] (`None`) as the `assumptions`, so every
/// declaration entry's assumptions reach the engine.
pub fn eval_settings(
    settings: &SessionSettings,
    default_digits: u32,
) -> Result<EvalSettings, EngineError> {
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
        precision_digits: settings.digits.unwrap_or(default_digits),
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
