//! AkinoCAS desktop app: the egui window, the author line,
//! the entry list and painter B, which draws `acas-render` display lists from a glyph atlas.

pub mod app;
pub mod args;
pub mod atlas;
pub mod comment_layout;
pub mod config;
pub mod eval;
pub mod export;
pub mod files;
pub mod fonts;
pub mod icon;
pub mod logging;
pub mod mcp;
pub mod paint;
pub mod raster;
pub mod snap;
pub mod text;
pub mod welcome;
pub mod worker;

mod author;
mod demo;
mod engine_host;
mod entries;
mod form;
mod help;
mod input;
mod layout_cache;
mod menu;
mod palette;
mod plot;
mod popup;
mod runtime;
mod stack;
mod status;
mod whichkey;

pub use stack::MAIN_STACK_BYTES;

// `winit` is a dependency only to enable its default features.
use winit as _;
