//! The command palette's matcher (implementation-plan P6.5 loop a; ADR 0027 §16;
//! interaction.md §2): our own matcher over the commands' display names — no new dependency —
//! case-insensitive, ranking a prefix first, then a word start, then a subsequence; within a
//! rank, registry order. Greyed commands are listed too (the palette shows them greyed and
//! refuses them when run).

use crate::registry::Registry;
use crate::spec::{CommandSpec, Mode};

/// The id prefixes of the moves and the plumbing, which the palette leaves out (P).
const EXCLUDED_PREFIXES: &[&str] = &["nav.", "select.", "menu.", "palette.", "job."];

impl Registry {
    /// The commands the palette lists for `query`, best match first (implementation-plan P6.5;
    /// ADR 0027 §16): an empty (or all-whitespace) query lists every candidate in registry
    /// order; otherwise the candidates whose display name matches the trimmed query,
    /// ranked prefix < word start < subsequence, stable within a rank.
    pub fn palette_matches(&self, query: &str) -> Vec<&CommandSpec> {
        let query = query.trim().to_lowercase();
        let candidates: Vec<&CommandSpec> = self.iter().filter(|spec| is_candidate(spec)).collect();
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

/// Whether the palette lists `spec` at all (P): a command with a menu item, or a Home/Select
/// command whose id is not one of the moves or the plumbing ([`EXCLUDED_PREFIXES`]). A greyed
/// (unavailable) command is a candidate too.
fn is_candidate(spec: &CommandSpec) -> bool {
    spec.menu.is_some()
        || ((spec.modes.contains(&Mode::Home) || spec.modes.contains(&Mode::Select))
            && !EXCLUDED_PREFIXES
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
