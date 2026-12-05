//! The built-in commands (interaction.md §3, ADR 0021, ADR 0026).

use acas_engine::Capabilities;

use crate::spec::CommandSpec;

/// Every command the app knows, in a fixed order.
#[derive(Clone, Debug, PartialEq)]
pub struct Registry {
    commands: Vec<CommandSpec>,
}

impl Registry {
    /// The built-in commands.
    pub fn builtin() -> Self {
        todo!("P5.2")
    }

    /// The command with this id.
    pub fn get(&self, id: &str) -> Option<&CommandSpec> {
        let _ = id;
        todo!("P5.2")
    }

    /// Every command, in registry order.
    pub fn iter(&self) -> impl Iterator<Item = &CommandSpec> {
        self.commands.iter()
    }

    /// The display name of `id` (the status line's provenance name), or `id` itself when the
    /// registry does not know it.
    pub fn display_name<'a>(&'a self, id: &'a str) -> &'a str {
        let _ = id;
        todo!("P5.2")
    }

    /// The registry with every choice option the engine does not support left out (ADR 0019).
    /// A default that is left out falls back to the first option still offered.
    pub fn restricted_to(&self, caps: &Capabilities) -> Self {
        let _ = caps;
        todo!("P5.2")
    }
}
