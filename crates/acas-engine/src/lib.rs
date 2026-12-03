//! The AkinoCAS engine interface (architecture.md §4.3).
//!
//! Phase 2 (P2.2) holds only what the walking skeleton needs: a `Simplify` request, the
//! [`Engine`] trait, a scripted [`FakeEngine`] for tests and the in-process [`SyncRunner`].
//! Phase 4 adds cancellation, capabilities, definitions, settings and the process runner.

mod engine;
mod fake;
mod request;
mod runner;

pub use engine::Engine;
pub use fake::FakeEngine;
pub use request::{EngineError, EngineOp, EngineRequest, EngineResponse};
pub use runner::SyncRunner;
