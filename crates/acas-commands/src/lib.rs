//! AkinoCAS commands: the registry that drives keys, menus, palette, which-key and help
//! (ADR 0006, ADR 0026), and the egui-free app state and `update()` (architecture rule 3).

pub mod action;
pub mod defaults;
pub mod effect;
pub mod registry;
pub mod spec;
pub mod state;
pub mod update;

pub use action::Action;
pub use defaults::preferred_variable;
pub use effect::{Effect, JobId};
pub use registry::Registry;
pub use spec::{
    Applicability, ArgKind, ArgSpec, ChoiceOption, CommandId, CommandKind, CommandSpec, Mode,
};
pub use state::AppState;
pub use update::update;
