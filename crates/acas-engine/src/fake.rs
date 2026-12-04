//! A scripted engine for tests.

use crate::{CancelToken, Capabilities, Engine, EngineError, EngineRequest, EngineResponse};
use std::collections::VecDeque;

/// An engine that answers from a script, in order, and records every request it gets.
///
/// When the script is used up it answers `EngineError::Internal`.
#[derive(Clone, Debug, Default)]
pub struct FakeEngine {
    responses: VecDeque<EngineResponse>,
    requests: Vec<EngineRequest>,
}

impl FakeEngine {
    /// An engine with an empty script.
    pub fn new() -> Self {
        Self::default()
    }

    /// An engine that gives these responses, in order.
    pub fn with_responses(responses: impl IntoIterator<Item = EngineResponse>) -> Self {
        Self {
            responses: responses.into_iter().collect(),
            requests: Vec::new(),
        }
    }

    /// Adds a response at the end of the script.
    pub fn push_response(&mut self, response: EngineResponse) {
        self.responses.push_back(response);
    }

    /// The requests received so far, oldest first.
    pub fn requests(&self) -> &[EngineRequest] {
        &self.requests
    }
}

impl Engine for FakeEngine {
    /// Every capability.
    fn capabilities(&self) -> Capabilities {
        Capabilities::all()
    }

    /// The next scripted response; the cancel token is ignored.
    fn run(&mut self, req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        self.requests.push(req.clone());
        self.responses.pop_front().unwrap_or_else(|| {
            Err(EngineError::Internal(
                "FakeEngine: no scripted response left".into(),
            ))
        })
    }
}
