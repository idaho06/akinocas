//! The layout cache (implementation-plan P6.9): the [`DisplayList`]s formulas are laid out
//! into, keyed by `(EntryId, Option<Path>)`, plus a counter of the actual layouts.
//!
//! Entries never change after they are appended (C4), so an entry's formula is laid out at most
//! once per selection — and the selection is part of the key, so a future Select highlight gets
//! its own entry and never shows a stale list. Layout failures are cached too, so a failing
//! formula is not retried on every frame.
//!
//! The cache assumes the font and the em size it is filled with never change; they are
//! constants today (the app's bundled font and `FORMULA_SIZE` in `app.rs`). If they ever do
//! change, the cache must be cleared by starting a new `LayoutCache`.

use std::collections::HashMap;
use std::sync::Arc;

use acas_expr::{Expr, Path};
use acas_render::{DisplayList, LoadedFont, render};
use acas_session::EntryId;

/// The cache key: an entry's formula at a selection (`None` = no selection).
#[derive(Clone, PartialEq, Eq, Hash)]
struct ListKey {
    /// The entry whose formula is laid out.
    entry: EntryId,
    /// The highlighted subexpression, if any.
    selection: Option<Path>,
}

/// The laid-out formulas by (entry, selection), and how many times a formula was laid out.
pub(crate) struct LayoutCache {
    /// The cached layouts; `None` = the layout failed (kept, so it is not retried).
    lists: HashMap<ListKey, Option<Arc<DisplayList>>>,
    /// How many times `render` was called through this cache since it was created.
    layouts: u64,
}

impl LayoutCache {
    /// An empty cache.
    pub(crate) fn new() -> Self {
        Self {
            lists: HashMap::new(),
            layouts: 0,
        }
    }

    /// How many times a formula was actually laid out (`render` called) through this cache: the
    /// entries and the author preview. A repaint that changes nothing adds none (P6.9).
    pub(crate) fn layouts(&self) -> u64 {
        self.layouts
    }

    /// The laid-out form of `entry`'s `expr` at `selection`, laid out (and counted) on the first
    /// use of the key and cached after. `None` when the layout fails — the failure is cached
    /// too, so a failing formula is not retried on every frame.
    pub(crate) fn entry_list(
        &mut self,
        entry: EntryId,
        selection: Option<&Path>,
        expr: &Expr,
        font: &LoadedFont,
        size: f32,
    ) -> Option<Arc<DisplayList>> {
        let key = ListKey {
            entry,
            selection: selection.cloned(),
        };
        if let Some(hit) = self.lists.get(&key) {
            return hit.clone();
        }
        let list = self.render(expr, selection, font, size);
        self.lists.insert(key, list.clone());
        list
    }

    /// Lays out `expr` at `selection` now — the author preview — counting it; the caller keeps
    /// the result under its own key. `None` when the layout fails.
    pub(crate) fn layout_now(
        &mut self,
        expr: &Expr,
        selection: Option<&Path>,
        font: &LoadedFont,
        size: f32,
    ) -> Option<Arc<DisplayList>> {
        self.render(expr, selection, font, size)
    }

    /// One counted `render` call; `None` on failure.
    fn render(
        &mut self,
        expr: &Expr,
        selection: Option<&Path>,
        font: &LoadedFont,
        size: f32,
    ) -> Option<Arc<DisplayList>> {
        self.layouts += 1;
        render(expr, selection, font, size).ok().map(Arc::new)
    }
}

impl Default for LayoutCache {
    /// [`LayoutCache::new`].
    fn default() -> Self {
        Self::new()
    }
}
