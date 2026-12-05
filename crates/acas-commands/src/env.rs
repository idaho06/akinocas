//! The session's definitions as the engine's environment (P4.7 left this to Phase 5).

use acas_engine::{Env, EnvDef};
use acas_session::Definitions;

/// The engine environment of `definitions`: one `target := value` per defined name (the
/// session already applies "the later definition wins").
pub fn env_from(definitions: &Definitions) -> Env {
    Env {
        defs: definitions
            .iter()
            .map(|(_, d)| EnvDef {
                target: d.target.clone(),
                value: d.value.clone(),
            })
            .collect(),
    }
}
