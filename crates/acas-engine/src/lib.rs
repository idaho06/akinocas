//! The AkinoCAS engine interface (architecture.md §4.3).
//!
//! It holds the requests and responses (six operations, definitions and settings), the
//! [`Engine`] trait with cancellation and capabilities, a scripted [`FakeEngine`] for tests and
//! the in-process [`SyncRunner`], and the worker's line protocol and [`serve`] loop. The process
//! runner arrives in P4.3.

mod cancel;
mod capabilities;
mod engine;
mod env;
mod fake;
mod options;
mod protocol;
mod request;
mod runner;
mod settings;
mod worker;

pub use cancel::CancelToken;
pub use capabilities::{Capabilities, Capability, OpKind};
pub use engine::Engine;
pub use env::{Env, EnvDef};
pub use fake::FakeEngine;
pub use options::{Branch, FactorAmount, LogMode, SimplifyOptions, TrigMode};
pub use protocol::{PROTOCOL_VERSION, Ready, WorkerReply, WorkerRequest};
pub use request::{EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse};
pub use runner::SyncRunner;
pub use settings::{AngleUnit, Assumption, Domain, EvalSettings, VarDomain};
pub use worker::{ServeConfig, serve, serve_with};
