//! `update()`: the app logic (architecture rule 3).

use crate::action::Action;
use crate::effect::Effect;
use crate::registry::Registry;
use crate::state::AppState;

/// Applies `action` to `state` and returns the effects for the runtime.
///
/// `Run(id)` first clears the message. Then:
/// - an unknown id sets the message `unknown command <id>`;
/// - a command whose applicability fails sets `<Name>: no entry highlighted` (no highlight),
///   `<Name>: the entry is a comment` (a comment where an expression is needed) or
///   `<Name>: not a relation`, and does nothing else;
/// - `author.start` enters Author mode;
/// - `author.accept`: a blank line returns to Home; a line that parses with the session's
///   parse context is appended (input kept, provenance Authored), highlighted and cleared,
///   and the mode returns to Home; a line that does not parse stays, in Author mode (the
///   author line shows the error);
/// - `author.cancel` clears the line and returns to Home;
/// - `nav.prev`/`next`/`first`/`last` move the highlight by position, clamped to the entries;
///   with no highlight they start from the last entry; with no entries nothing is highlighted;
/// - `entry.delete` deletes the highlighted entry and highlights the entry now at its
///   position, else the new last entry, else nothing;
/// - `edit.undo`/`edit.redo` undo or redo (the message says `Nothing to undo` /
///   `Nothing to redo` when there is nothing); a highlight whose entry no longer exists moves
///   to the last entry;
/// - any other command not implemented yet sets `<Name>: not available yet` (ADR 0026 §11).
pub fn update(state: &mut AppState, registry: &Registry, action: Action) -> Vec<Effect> {
    let _ = (state, registry, action);
    todo!("P5.3a")
}
