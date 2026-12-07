//! The command palette (implementation-plan P6.5; ADR 0027 §16; interaction.md §2): the
//! matcher over the commands' display names — our own, no new dependency (loop a) — and the
//! open palette's state with its commands' handlers (loop b). The matcher is
//! case-insensitive, ranking a prefix first, then a word start, then a subsequence; within a
//! rank, registry order. Only the commands that can run in the palette's return mode are
//! listed (ADR 0030 §1); greyed commands are listed too (the palette shows them greyed and
//! refuses them when run).

use crate::action::Action;
use crate::effect::Effect;
use crate::registry::Registry;
use crate::spec::{CommandSpec, Mode};
use crate::state::AppState;
use crate::update::{enter_mode, leave_mode, not_available, update};

/// The open palette's state (implementation-plan P6.5 loop b; ADR 0027 §9, §12, §16): the
/// query its text field holds and the chosen row.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PaletteState {
    /// The query text.
    pub query: String,
    /// The chosen row: an index into the matches of `query`.
    pub selected: usize,
}

/// `palette.open` (Ctrl+P): enters Palette mode (see [`enter_mode`], ADR 0027 §9: the mode it
/// was opened from is remembered and the selection kept) and opens the palette with an empty
/// query and the first row chosen (implementation-plan P6.5 loop b; ADR 0027 §12, §16).
pub(crate) fn open(state: &mut AppState) {
    enter_mode(state, Mode::Palette);
    state.palette = Some(PaletteState::default());
}

/// `palette.close` (Esc): leaves Palette mode (see [`leave_mode`], ADR 0027 §9) and forgets
/// the query.
pub(crate) fn close(state: &mut AppState) {
    state.palette = None;
    leave_mode(state);
}

/// `Action::PaletteEdit(text)`: the palette's text field was edited — the query becomes
/// `text` and the first row is chosen again; ignored when no palette is open.
pub(crate) fn edit_query(state: &mut AppState, text: String) {
    if let Some(palette) = state.palette.as_mut() {
        palette.query = text;
        palette.selected = 0;
    }
}

/// `palette.next` / `palette.prev` (Down/Up): moves the chosen row by one within the matches
/// `0..len`, clamped — no wrap; nothing when there are no matches.
pub(crate) fn move_selection(state: &mut AppState, registry: &Registry, down: bool) {
    let Some(palette) = state.palette.as_mut() else {
        return;
    };
    let len = registry
        .palette_matches(&palette.query, state.return_mode)
        .len();
    if len == 0 {
        return;
    }
    palette.selected = if down {
        (palette.selected + 1).min(len - 1)
    } else {
        palette.selected.saturating_sub(1)
    };
}

/// `palette.run` (Enter): runs the chosen row's command — the spec
/// `registry.palette_matches(&query)[selected]`, nothing when it is out of range or there
/// are no matches. A greyed command is refused with [`not_available`] and the palette stays
/// open (implementation-plan P6.5 loop b; ADR 0027 §16). Otherwise the palette closes first,
/// as [`close`] does (ADR 0027 §9), and the command runs exactly as
/// `update(state, registry, Action::Run(id))` from the return mode — a math command opens its
/// form with the right return mode, an App command runs at once — and its effects are
/// returned.
pub(crate) fn run(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let Some(palette) = state.palette.as_ref() else {
        return Vec::new();
    };
    let matches = registry.palette_matches(&palette.query, state.return_mode);
    let Some(spec) = matches.get(palette.selected) else {
        return Vec::new();
    };
    if !spec.available {
        not_available(state, &spec.name);
        return Vec::new();
    }
    let id = spec.id.clone();
    close(state);
    update(state, registry, Action::Run(id))
}

/// The id prefixes of the moves and the plumbing, which the palette leaves out (P).
const EXCLUDED_PREFIXES: &[&str] = &["nav.", "select.", "menu.", "palette.", "job."];

impl Registry {
    /// The commands the palette lists for `query`, best match first (implementation-plan P6.5;
    /// ADR 0027 §16): an empty (or all-whitespace) query lists every candidate in registry
    /// order; otherwise the candidates whose display name matches the trimmed query,
    /// ranked prefix < word start < subsequence, stable within a rank. Only the commands that
    /// can run in `mode`, the palette's return mode, are candidates (ADR 0030 §1).
    pub fn palette_matches(&self, query: &str, mode: Mode) -> Vec<&CommandSpec> {
        let query = query.trim().to_lowercase();
        let candidates: Vec<&CommandSpec> = self
            .iter()
            .filter(|spec| is_candidate(spec, mode))
            .collect();
        if query.is_empty() {
            return candidates;
        }
        let mut matched: Vec<(usize, &CommandSpec)> = candidates
            .into_iter()
            .filter_map(|spec| rank(&query, &spec.name).map(|rank| (rank, spec)))
            .collect();
        matched.sort_by_key(|(rank, _)| *rank);
        matched.into_iter().map(|(_, spec)| spec).collect()
    }
}

/// Whether the palette lists `spec` for `mode` (P; ADR 0030 §1): the command can run in `mode`
/// ([`CommandSpec::runs_in`]) and is either a command with a menu item or one whose id is not
/// one of the moves or the plumbing ([`EXCLUDED_PREFIXES`]). A greyed (unavailable) command is
/// a candidate too.
fn is_candidate(spec: &CommandSpec, mode: Mode) -> bool {
    spec.runs_in(mode)
        && (spec.menu.is_some()
            || !EXCLUDED_PREFIXES
                .iter()
                .any(|prefix| spec.id.as_str().starts_with(prefix)))
}

/// How well `query` (already trimmed and lowercased) matches the display name `name`:
/// 0 = the name starts with the query, 1 = some word of the name starts with it, 2 = the
/// query's characters appear in the name in order; `None` = no match.
fn rank(query: &str, name: &str) -> Option<usize> {
    let name = name.to_lowercase();
    if name.starts_with(query) {
        Some(0)
    } else if name.split_whitespace().any(|word| word.starts_with(query)) {
        Some(1)
    } else if is_subsequence(query, &name) {
        Some(2)
    } else {
        None
    }
}

/// Whether `query`'s characters appear in `text` in order (a subsequence; spaces in the query
/// are characters too).
fn is_subsequence(query: &str, text: &str) -> bool {
    let mut rest = text.chars();
    query.chars().all(|q| rest.any(|c| c == q))
}
