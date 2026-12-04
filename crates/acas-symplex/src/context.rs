//! The one place every operation gets its symplex context (implementation-plan P4.5).

use acas_engine::EvalSettings;
use symplex::config::EvalConfig;
use symplex::context::Context;

/// A fresh symplex context for one request.
///
/// symplex's caps on automatic numeric evaluation (`max_pow_exponent` 1000, `max_result_digits`
/// 5000) are lifted, so every integer result is exact, as in Derive (`1000!`, `2^1001`; see
/// `.docs/research/phase4-probes.md`). A runaway such as `9^9^9` is stopped by the worker's time
/// limit and result cap instead (ADR 0021 §5). The settings declare variables in P4.8.
pub(crate) fn new_context(_settings: &EvalSettings) -> Context {
    Context::with_config(EvalConfig {
        max_pow_exponent: usize::MAX,
        max_result_digits: usize::MAX,
        ..EvalConfig::default()
    })
}
