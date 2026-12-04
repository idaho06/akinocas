//! The worker wire protocol (implementation-plan P4.2; ADR 0011, ADR 0024 §5).
//!
//! One JSON object per line. Expressions inside are canonical-text strings, so JSON's nesting
//! limit never applies. The worker's first line is [`Ready`]; then it answers each
//! [`WorkerRequest`] with a [`WorkerReply`] carrying the same job id.

use crate::{Capabilities, EngineRequest, EngineResponse};
use serde::{Deserialize, Serialize};

/// The protocol version the worker announces in [`Ready`].
pub const PROTOCOL_VERSION: u32 = 1;

/// The worker's first line: it is ready, speaks this protocol version and has these
/// capabilities (so the runner answers `capabilities()` without a round trip).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ready {
    /// The protocol version, [`PROTOCOL_VERSION`].
    pub protocol: u32,
    /// The worker engine's capabilities.
    pub capabilities: Capabilities,
}

/// One job sent to the worker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerRequest {
    /// The job id; the reply carries it back.
    pub job: u64,
    /// The request.
    pub request: EngineRequest,
}

/// The worker's answer to one job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerReply {
    /// The id of the job this answers, or 0 when a line could not be read at all.
    pub job: u64,
    /// The engine's response.
    pub response: EngineResponse,
}
