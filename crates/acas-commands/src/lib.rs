//! AkinoCAS commands: the registry that drives keys, menus, palette, which-key and help, and
//! the egui-free app state and `update()`.

pub mod action;
mod args;
mod build;
mod clipboard;
mod declare_form;
pub mod defaults;
pub mod demo;
pub mod display;
pub mod effect;
pub mod env;
pub mod export;
pub mod files;
pub mod form;
pub mod help;
pub mod library;
mod link;
pub mod localize;
pub mod mcp;
pub mod menu;
pub mod palette;
pub mod plot;
mod precision_form;
pub mod prefs;
mod prefs_form;
mod radix_form;
pub mod registry;
mod run;
mod select;
pub mod settings;
pub mod spec;
pub mod state;
mod status;
pub mod update;

pub use acas_i18n::Lang;
pub use action::Action;
pub use defaults::preferred_variable;
pub use demo::{Catalog, Demo, DemoControl, DemoPhase, DemoPlayback, DemoStatus, Step, StepAction};
pub use display::display_style;
pub use effect::{Effect, JobId};
pub use env::env_from;
pub use files::{FilePurpose, FileRequest, RECENT_LIMIT, remember};
pub use form::{FieldKind, FormField, FormState};
pub use help::{
    HelpKind, HelpPage, HelpRow, HelpScroll, HelpSection, author_sections, functions_page,
    library_page, library_page_in, syntax_page,
};
pub use library::{Item, Library, Topic};
pub use mcp::{McpOp, McpReply, McpRequest, McpRequestKind, ParsedForms, ReplyTx};
pub use menu::{Menu, MenuItem, MenuValue, Setting};
pub use palette::PaletteState;
pub use plot::PlotState;
pub use prefs::{CopyFormat, Preferences, Theme, key_issue, preferences_issue};
pub use registry::Registry;
pub use settings::{eval_settings, plot_angle};
pub use spec::{
    Applicability, ArgKind, ArgSpec, ChoiceOption, CommandId, CommandKind, CommandSpec, Mode,
};
pub use state::AppState;
pub use status::{Message, MessageKind, StatusLine};
pub use update::{DEFAULT_TIME_LIMIT_MS, update};
