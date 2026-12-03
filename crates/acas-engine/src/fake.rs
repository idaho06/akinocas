//! A scripted engine for tests.

use crate::{Engine, EngineError, EngineRequest, EngineResponse};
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
        todo!()
    }

    /// An engine that gives these responses, in order.
    pub fn with_responses(responses: impl IntoIterator<Item = EngineResponse>) -> Self {
        let _ = responses.into_iter();
        todo!()
    }

    /// Adds a response at the end of the script.
    pub fn push_response(&mut self, response: EngineResponse) {
        let _ = response;
        todo!()
    }

    /// The requests received so far, oldest first.
    pub fn requests(&self) -> &[EngineRequest] {
        todo!()
    }
}

impl Engine for FakeEngine {
    fn run(&mut self, req: &EngineRequest) -> EngineResponse {
        let _ = (req, EngineError::Cancelled);
        todo!()
    }
}
