//! The symplex engine adapter (architecture.md; research/spike-s1-symplex.md).
//!
//! Our AST is converted to symplex's public interchange type `symplex::tree::ExprTree` only when a
//! command runs (S1 §6); symplex internals are never used.

mod context;
mod engine;
mod from_tree;
mod ops;
mod present;
mod to_tree;

pub use engine::SymplexEngine;
pub use from_tree::from_tree;
pub use present::present;
pub use to_tree::{ConvertError, to_tree};
