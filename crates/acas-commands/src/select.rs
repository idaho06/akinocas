//! Select mode (implementation-plan P6.1b; ADR 0021 §1–2, ADR 0027 §8; derive-reference §2a and
//! §2d checks 18–20): moving a selection — a [`Path`] inside the highlighted entry — with the
//! `select.*` commands, and the helpers that say which part of an entry a command runs on.

use acas_expr::{Expr, Path};

use crate::spec::Mode;
use crate::state::AppState;
use crate::update::highlighted_expr;

/// `select.start`: enters Select mode; the selection is the root's first child, or the root
/// itself (`Path::root()`) when the entry is an atom (derive-reference check 18). The
/// applicability check already refused an entry without an expression.
pub(crate) fn start(state: &mut AppState) {
    let Some(expr) = highlighted_expr(state) else {
        return;
    };
    state.mode = Mode::Select;
    state.selection = Some(Path::root().first_child(&expr).unwrap_or_else(Path::root));
}

/// `select.next`: moves the selection to the next sibling; at the last sibling — or at the root
/// — the selection stays put (no wrap).
pub(crate) fn next(state: &mut AppState) {
    move_to(state, |expr, path| path.next_sibling(expr));
}

/// `select.prev`: moves the selection to the previous sibling; at the first sibling — or at the
/// root — the selection stays put (no wrap).
pub(crate) fn prev(state: &mut AppState) {
    move_to(state, |expr, path| path.prev_sibling(expr));
}

/// `select.child`: moves the selection to the first child; at an atom the selection stays put.
pub(crate) fn child(state: &mut AppState) {
    move_to(state, |expr, path| path.first_child(expr));
}

/// `select.first`: moves the selection to the first sibling (itself when already there); at the
/// root the selection stays put.
pub(crate) fn first(state: &mut AppState) {
    move_to(state, |expr, path| path.first_sibling(expr));
}

/// `select.last`: moves the selection to the last sibling (itself when already there); at the
/// root the selection stays put.
pub(crate) fn last(state: &mut AppState) {
    move_to(state, |expr, path| path.last_sibling(expr));
}

/// `select.parent`: moves the selection to the parent part — the parent of a top operand is the
/// root, still in Select; at the root it leaves Select mode instead (mode Home, selection
/// `None`, the same entry stays highlighted; ADR 0027 §8).
pub(crate) fn parent(state: &mut AppState) {
    let Some(path) = state.selection.clone() else {
        return;
    };
    if path.is_root() {
        leave(state);
    } else if let Some(parent) = path.parent() {
        state.selection = Some(parent);
    }
}

/// `select.whole`: selects the whole entry (`Path::root()`), still in Select mode.
pub(crate) fn whole(state: &mut AppState) {
    state.selection = Some(Path::root());
}

/// `select.exit`: leaves Select mode (mode Home, selection `None`); the highlight is unchanged.
pub(crate) fn exit(state: &mut AppState) {
    leave(state);
}

/// Moves the selection with `step` — a path operation on the current selection in the
/// highlighted entry's expression; when it gives no path (an end, an atom or the root) or there
/// is no selection, the selection stays put.
fn move_to(state: &mut AppState, step: impl Fn(&Expr, &Path) -> Option<Path>) {
    let Some(expr) = highlighted_expr(state) else {
        return;
    };
    let Some(path) = &state.selection else {
        return;
    };
    if let Some(next) = step(&expr, path) {
        state.selection = Some(next);
    }
}

/// Leaves Select mode: mode Home, selection `None`; the highlight is unchanged.
pub(crate) fn leave(state: &mut AppState) {
    state.mode = Mode::Home;
    state.selection = None;
}

/// Leaves Select mode when the app is in it (a command ran, undo/redo); a no-op in any other
/// mode.
pub(crate) fn leave_if_select(state: &mut AppState) {
    if state.mode == Mode::Select {
        leave(state);
    }
}

/// The expression a command sees on the highlighted entry `expr` now: the selected part when
/// the selection is a non-root path inside `expr`, else `expr` itself (the whole entry).
pub(crate) fn target_expr<'a>(state: &AppState, expr: &'a Expr) -> &'a Expr {
    match &state.selection {
        Some(path) if !path.is_root() => expr.get(path).unwrap_or(expr),
        _ => expr,
    }
}

/// The target of a command run on `expr` with the selection `selection`, and the selection to
/// record in the result's provenance (ADR 0026 §9): the part at `path` — recorded as
/// `Some(path)` — when it is a non-root path inside `expr`; the whole `expr` — recorded as
/// `None`, no prime — for the root, no selection, or a path no longer in `expr`.
pub(crate) fn command_target(expr: &Expr, selection: Option<&Path>) -> (Expr, Option<Path>) {
    match selection {
        Some(path) if !path.is_root() => match expr.get(path) {
            Some(part) => (part.clone(), Some(path.clone())),
            None => (expr.clone(), None),
        },
        _ => (expr.clone(), None),
    }
}
