//! The command palette: the matcher over the commands' titles and English names — our own, no
//! new dependency — and the open palette's state with its commands' handlers. The matcher
//! ignores case and accents, ranking a prefix first, then a word start, then a subsequence; a
//! match on the translated title of any rank sorts before a match on the English name alone,
//! and within a rank ties keep registry order. Only the commands that can run in the palette's
//! return mode are listed; greyed commands are listed too (the palette shows them greyed and
//! refuses them when run).

use crate::action::Action;
use crate::effect::Effect;
use crate::registry::Registry;
use crate::spec::{CommandSpec, Mode};
use crate::state::AppState;
use crate::update::{enter_mode, leave_mode, not_available, update};

/// The open palette's state: the query its text field holds and the chosen row.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PaletteState {
    /// The query text.
    pub query: String,
    /// The chosen row: an index into the matches of `query`.
    pub selected: usize,
}

/// `palette.open` (Ctrl+P): enters Palette mode (see [`enter_mode`]: the mode it was opened
/// from is remembered and the selection kept) and opens the palette with an empty query and
/// the first row chosen.
pub(crate) fn open(state: &mut AppState) {
    enter_mode(state, Mode::Palette);
    state.palette = Some(PaletteState::default());
}

/// `palette.close` (Esc): leaves Palette mode and forgets the query.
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
/// open. Otherwise the palette closes first, as [`close`] does, and the command runs exactly
/// as `update(state, registry, Action::Run(id))` from the return mode — a math command opens
/// its form with the right return mode, an App command runs at once — and its effects are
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
        not_available(state, spec.title());
        return Vec::new();
    }
    let id = spec.id.clone();
    close(state);
    update(state, registry, Action::Run(id))
}

/// The id prefixes of the moves and the plumbing, which the palette leaves out.
const EXCLUDED_PREFIXES: &[&str] = &["nav.", "select.", "menu.", "palette.", "job."];

impl Registry {
    /// The commands the palette lists for `query`, best match first: an empty (or
    /// all-whitespace) query lists every candidate in registry
    /// order; otherwise the candidates whose title or English name matches the trimmed query
    /// — case and accents ignored on both sides — ranked prefix < word start < subsequence, a
    /// title match of any rank before an English-only match, stable within a rank. Only the
    /// commands that can run in `mode`, the palette's return mode, are candidates.
    pub fn palette_matches(&self, query: &str, mode: Mode) -> Vec<&CommandSpec> {
        let query = fold(query.trim());
        let candidates: Vec<&CommandSpec> = self
            .iter()
            .filter(|spec| is_candidate(spec, mode))
            .collect();
        if query.is_empty() {
            return candidates;
        }
        let mut matched: Vec<(usize, usize, &CommandSpec)> = candidates
            .into_iter()
            .filter_map(|spec| match_rank(&query, spec).map(|(class, rank)| (class, rank, spec)))
            .collect();
        matched.sort_by_key(|(class, rank, _)| (*class, *rank));
        matched.into_iter().map(|(_, _, spec)| spec).collect()
    }
}

/// Whether the palette lists `spec` for `mode`: the command can run in `mode`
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

/// The match of the folded `query` against `spec` as `(class, rank)`: class 0 for the title
/// (the English name when untranslated), 1 for the English name alone; rank 0 a prefix, 1 a
/// word start, 2 a subsequence — see [`Registry::palette_matches`] for the ordering.
fn match_rank(query: &str, spec: &CommandSpec) -> Option<(usize, usize)> {
    match &spec.title {
        Some(title) => rank(query, &fold(title))
            .map(|rank| (0, rank))
            .or_else(|| rank(query, &fold(&spec.name)).map(|rank| (1, rank))),
        // No translation: the title is the English name, so one pass decides the match.
        None => rank(query, &fold(&spec.name)).map(|rank| (0, rank)),
    }
}

/// `text` lowercased, with the Spanish accented letters folded to plain ones, so a query
/// matches a name whatever its case or accents (`LÍMITE` and `limite` both read `limite`).
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            _ => c,
        })
        .collect()
}

/// How well the folded `query` matches the folded `name`:
/// 0 = the name starts with the query, 1 = some word of the name starts with it, 2 = the
/// query's characters appear in the name in order; `None` = no match.
fn rank(query: &str, name: &str) -> Option<usize> {
    if name.starts_with(query) {
        Some(0)
    } else if name.split_whitespace().any(|word| word.starts_with(query)) {
        Some(1)
    } else if is_subsequence(query, name) {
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
