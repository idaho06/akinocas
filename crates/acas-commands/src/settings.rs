//! The engine's view of the session settings (moved from the app, P5.3b).

use acas_engine::{AngleUnit, Assumption, Domain, EngineError, EvalSettings};
use acas_session::{Session, SessionSettings};

/// What [`eval_settings`] builds the engine's settings from (implementation-plan P9.8c;
/// ADR 0031 §7): the session settings — the domain and the angle unit — and the assumption
/// texts to parse. A [`SessionSettings`] contributes its own `assumptions`; a whole
/// [`Session`] contributes [`Session::assumptions`]: the settings' assumptions followed by
/// each declaration entry's (`x > 0`, `n integer`).
pub trait AssumptionSource {
    /// The session settings: the domain and the angle unit.
    fn settings(&self) -> &SessionSettings;
    /// The assumption texts, in the session's spelling.
    fn assumption_texts(&self) -> Vec<String>;
}

impl AssumptionSource for SessionSettings {
    fn settings(&self) -> &SessionSettings {
        self
    }

    fn assumption_texts(&self) -> Vec<String> {
        self.assumptions.clone()
    }
}

impl AssumptionSource for Session {
    fn settings(&self) -> &SessionSettings {
        Session::settings(self)
    }

    fn assumption_texts(&self) -> Vec<String> {
        Session::assumptions(self)
    }
}

/// The engine's evaluation settings for `source`: the domain, the angle unit and the parsed
/// assumptions — for a [`Session`], [`Session::assumptions`], so every declaration entry's
/// assumptions reach the engine (implementation-plan P9.8c; ADR 0031 §7). An assumption that
/// does not parse is an error (`Assumption::parse`).
pub fn eval_settings(source: &impl AssumptionSource) -> Result<EvalSettings, EngineError> {
    let settings = source.settings();
    let domain = match settings.domain {
        acas_session::Domain::Real => Domain::Real,
        acas_session::Domain::Complex => Domain::Complex,
    };
    let angle_unit = match settings.angle_unit {
        acas_session::AngleUnit::Radian => AngleUnit::Radian,
        acas_session::AngleUnit::Degree => AngleUnit::Degree,
    };
    let assumptions = source
        .assumption_texts()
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
