//! AkinoCAS desktop app (architecture.md §4.6; ADR 0016, 0017): the egui window, the author line,
//! the entry list and painter B, which draws `acas-render` display lists from a glyph atlas.

pub mod app;
pub mod args;
pub mod atlas;
pub mod config;
pub mod export;
pub mod files;
pub mod fonts;
pub mod icon;
pub mod paint;
pub mod raster;
pub mod snap;
pub mod welcome;
pub mod worker;

mod author;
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

// `winit` is a dependency only to enable its default features (see Cargo.toml).
use winit as _;
