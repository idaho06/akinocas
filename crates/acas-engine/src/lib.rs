//! The AkinoCAS engine interface (architecture.md §4.3).
//!
//! Phase 2 (P2.2) holds only what the walking skeleton needs: a `Simplify` request, the
//! [`Engine`] trait, a scripted [`FakeEngine`] for tests and the in-process [`SyncRunner`].
//! Phase 4 adds cancellation, capabilities, definitions, settings and the process runner.

mod cancel;
mod capabilities;
mod engine;
mod env;
mod fake;
mod options;
mod request;
mod runner;
mod settings;

pub use cancel::CancelToken;
pub use capabilities::{Capabilities, Capability, OpKind};
pub use engine::Engine;
pub use env::{Env, EnvDef};
pub use fake::FakeEngine;
pub use options::{Branch, FactorAmount, LogMode, SimplifyOptions, TrigMode};
pub use request::{EngineError, EngineOp, EngineRequest, EngineResponse};
pub use runner::SyncRunner;
pub use settings::{AngleUnit, Assumption, Domain, EvalSettings, VarDomain};
