//! A flag the app sets to cancel a running job.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// A shared cancel flag. Clones share the flag. It is not serialized.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A token that is not cancelled.
    pub fn new() -> Self {
        todo!("P4.1a")
    }

    /// Sets the flag; every clone sees it.
    pub fn cancel(&self) {
        todo!("P4.1a")
    }

    /// Whether the flag is set.
    pub fn is_cancelled(&self) -> bool {
        todo!("P4.1a: read {:?}", self.0)
    }
}
