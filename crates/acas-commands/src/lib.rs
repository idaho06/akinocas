//! AkinoCAS commands: the registry that drives keys, menus, palette, which-key and help
//! (ADR 0006, ADR 0026), and later the egui-free app state and `update()` (architecture rule 3).

pub mod defaults;
pub mod registry;
pub mod spec;

pub use defaults::preferred_variable;
pub use registry::Registry;
pub use spec::{
    Applicability, ArgKind, ArgSpec, ChoiceOption, CommandId, CommandKind, CommandSpec, Mode,
};
