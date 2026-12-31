//! The AkinoCAS engine interface.
//!
//! It holds the requests and responses (six operations, definitions and settings), the
//! [`Engine`] trait with cancellation and capabilities, a scripted [`FakeEngine`] for tests and
//! the in-process [`SyncRunner`], the worker's line protocol and [`serve`] loop, and the
//! [`ProcessRunner`] that runs a worker process with a time limit and cancellation, and
//! [`run_ordered`], which runs a request innermost first when its order asks for it.

mod cancel;
mod capabilities;
mod engine;
mod env;
mod fake;
mod options;
mod order;
mod process;
mod protocol;
mod request;
mod runner;
mod settings;
mod worker;

pub use acas_i18n::Text;
pub use cancel::CancelToken;
pub use capabilities::{Capabilities, Capability, OpKind};
pub use engine::Engine;
pub use env::{Env, EnvDef};
pub use fake::FakeEngine;
pub use options::{Branch, EvalOrder, FactorAmount, LogMode, SimplifyOptions, TrigMode};
pub use order::{SPECIAL_VALUE_WARNINGS, UNBOUNDED_WARNING, UNDEFINED_WARNING, run_ordered};
pub use process::{ProcessRunner, WorkerCommand};
pub use protocol::{PROTOCOL_VERSION, Ready, WorkerReply, WorkerRequest};
pub use request::{EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse};
pub use runner::SyncRunner;
pub use settings::{AngleUnit, Assumption, Domain, EvalSettings, Precision, VarDomain};
pub use worker::{MAX_REQUEST_CHARS, MAX_RESULT_DEPTH, ServeConfig, serve, serve_with};
