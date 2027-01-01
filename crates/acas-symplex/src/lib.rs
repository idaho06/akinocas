//! The symplex engine adapter.
//!
//! Our AST is converted to symplex's public interchange type `symplex::tree::ExprTree` only when a
//! command runs; symplex internals are never used.

#[macro_use]
mod message;

mod bound_names;
mod context;
mod engine;
mod from_tree;
mod num;
mod ops;
mod present;
mod to_tree;

pub use engine::SymplexEngine;
pub use from_tree::from_tree;
pub use present::present;
pub use to_tree::{ConvertError, to_tree};
