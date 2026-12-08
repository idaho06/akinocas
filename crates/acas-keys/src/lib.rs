//! AkinoCAS keys (ADR 0017, ADR 0026 §5): the egui-free key machine. The app adapter turns
//! egui's events into [`KeyEvent`]s, feeds them one at a time with the app state's current
//! mode, and drops or passes on each one by its [`KeyOutcome`].

pub mod chord;
pub mod event;
pub mod help;
pub mod keymap;
pub mod machine;
pub mod overrides;

pub use chord::{ChordClass, ChordError, KeyChord, KeySeq, Trigger, f_key};
pub use event::{Key, KeyEvent, Mods};
pub use keymap::{KeyMap, Lookup, repeats};
pub use machine::{KeyMachine, KeyOutcome};
pub use overrides::KeymapIssue;
