//! The layout cache: the [`DisplayList`]s formulas are laid out
//! into, keyed by `(EntryId, Option<Path>, em size, number style)`, plus a counter of the
//! actual layouts.
//!
//! An entry's formula is laid out at most once per selection — and the selection is part of
//! the key, so a future Select highlight gets its own entry and never shows a stale list.
//! Layout failures are cached too, so a failing formula is not retried on every frame. Entry
//! ids are only unique within one session replacement, so the app starts a new cache whenever
//! the session is replaced.
//!
//! The em size is part of the key too (as bits, `f32` is not `Eq`), so a zoom step re-lays every
//! formula out at the new size instead of showing a stale list. The font is still assumed never
//! to change (the app's bundled font); if it ever does, the cache must be cleared by starting a
//! new `LayoutCache`.

use std::collections::HashMap;
use std::sync::Arc;

use acas_expr::{Expr, NumberStyle, Path};
use acas_render::{DisplayList, LoadedFont, render};
use acas_session::{Entry, EntryId};

/// The cache key: an entry's formula at a selection (`None` = no selection), an em size and a
/// number style.
#[derive(PartialEq, Eq, Hash)]
struct ListKey {
    /// The entry whose formula is laid out.
    entry: EntryId,
    /// The highlighted subexpression, if any.
    selection: Option<Path>,
    /// The em size the list was laid out at, as bits (f32 is not `Eq`) — another zoom step
    /// gets its own entry and never shows a stale list.
    size: u32,
    /// The number style the list was laid out with — another output base gets its own entry
    /// and never shows a stale list.
    style: NumberStyle,
}

/// The laid-out formulas by (entry, selection, em size), and how many times a formula was laid
/// out.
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
    /// entries and the author preview. A repaint that changes nothing adds none.
    pub(crate) fn layouts(&self) -> u64 {
        self.layouts
    }

    /// The laid-out form of `entry`'s formula at `selection`, laid out at em `size` and in the
    /// number `style` (and counted) on the first use of the key and cached after; `None` for a
    /// comment or a failed layout — the failure is cached too, so a failing formula is not
    /// retried on every frame.
    pub(crate) fn entry_list(
        &mut self,
        entry: &Entry,
        selection: Option<&Path>,
        font: &LoadedFont,
        size: f32,
        style: NumberStyle,
    ) -> Option<Arc<DisplayList>> {
        let expr = entry.expr()?;
        let key = ListKey {
            entry: entry.id,
            selection: selection.cloned(),
            size: size.to_bits(),
            style,
        };
        if let Some(hit) = self.lists.get(&key) {
            return hit.clone();
        }
        let list = self.layout(expr, selection, font, size, style);
        self.lists.insert(key, list.clone());
        list
    }

    /// Lays out `expr` at `selection` now — the author preview, whose caller keeps the result
    /// under its own key — counting it; `None` when the layout fails.
    pub(crate) fn layout(
        &mut self,
        expr: &Expr,
        selection: Option<&Path>,
        font: &LoadedFont,
        size: f32,
        style: NumberStyle,
    ) -> Option<Arc<DisplayList>> {
        self.layouts += 1;
        render(expr, selection, font, size, &style)
            .ok()
            .map(Arc::new)
    }
}
