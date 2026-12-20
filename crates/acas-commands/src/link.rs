//! Following a highlighted comment's links: `entry.activate` follows the comment's focused
//! link (and starts selecting inside an expression, as `select.start` does), `link.next` and
//! `link.prev` move the focus among the comment's links without wrapping, and a click on a
//! link (`Action::FollowLink`) follows it. The focus lives in [`AppState::link`].

use acas_session::{Body, CommentSpan, EntryId, parse_comment};

use crate::effect::Effect;
use crate::select;
use crate::spec::Mode;
use crate::state::AppState;

/// The status message a follow sets when the link's target entry does not exist.
const DELETED: &str = "Follow link: the entry was deleted";

/// The focused link index of the highlighted comment: [`AppState::link`]'s index while its
/// entry is the highlighted one, and 0 otherwise, so a link command on another entry starts
/// from the first link.
fn focused(state: &AppState) -> usize {
    match state.link {
        Some((id, index)) if Some(id) == state.highlight => index,
        _ => 0,
    }
}

/// The links of the stored comment `stored`, in text order — dead ones included: a link whose
/// entry was deleted is still a link.
fn links(stored: &str) -> Vec<EntryId> {
    parse_comment(stored)
        .spans
        .iter()
        .filter_map(|span| match span {
            CommentSpan::Link(id) => Some(*id),
            CommentSpan::Text { .. } => None,
        })
        .collect()
}

/// The highlighted comment, as its entry's id and stored text, when the highlighted entry
/// exists and is a comment. The applicability checks (`NeedsEntry`, `NeedsComment`) already
/// refused the runs this module's commands see, so the other cases only no-op here.
fn highlighted_comment(state: &AppState) -> Option<(EntryId, String)> {
    let id = state.highlight?;
    let entry = state.session.get(id)?;
    match &entry.body {
        Body::Comment(stored) => Some((id, stored.clone())),
        Body::Expr(_) => None,
    }
}

/// Follows the link to `target`: the entry exists — it becomes the highlighted entry and
/// nothing else changes (the app scrolls the highlight into view); it does not — the status
/// line says the entry was deleted and nothing changes.
fn follow(state: &mut AppState, target: EntryId) {
    if state.session.get(target).is_some() {
        state.highlight = Some(target);
    } else {
        state.error(DELETED);
    }
}

/// `entry.activate`: on an expression entry exactly what `select.start` does, with the same
/// effects; on a comment, follows its focused link. A comment with no links is refused with
/// `<name>: the comment has no link`.
pub(crate) fn activate(state: &mut AppState, name: &str) -> Vec<Effect> {
    let Some((_, stored)) = highlighted_comment(state) else {
        return select::start(state);
    };
    let links = links(&stored);
    if links.is_empty() {
        state.error(format!("{name}: the comment has no link"));
        return Vec::new();
    }
    // The focus is clamped to the comment's current links: an edit may have removed some.
    let index = focused(state).min(links.len() - 1);
    if let Some(&target) = links.get(index) {
        follow(state, target);
    }
    Vec::new()
}

/// `link.next` (`forward`) and `link.prev`: moves the focus among the highlighted comment's
/// links without wrapping — at the last link `link.next` stays, at the first `link.prev`
/// stays — and records it as [`AppState::link`]. A comment with no links is refused with
/// `<name>: the comment has no link`.
pub(crate) fn step(state: &mut AppState, name: &str, forward: bool) {
    let Some((id, stored)) = highlighted_comment(state) else {
        return;
    };
    let links = links(&stored);
    if links.is_empty() {
        state.error(format!("{name}: the comment has no link"));
        return;
    }
    let last = links.len() - 1;
    let current = focused(state).min(last);
    let next = if forward {
        (current + 1).min(last)
    } else {
        current.saturating_sub(1)
    };
    state.link = Some((id, next));
}

/// `Action::FollowLink(target)` — a click on a comment's link: follows it as [`follow`] does,
/// handled like `Action::Highlight` is (see [`crate::update()`]): only in Home, Select and
/// Plot, ignored in the other modes; from Select or Plot the app goes back to Home first, and
/// a successful follow clears the status message, as that click does.
pub(crate) fn click(state: &mut AppState, target: EntryId) {
    if !matches!(state.mode, Mode::Home | Mode::Select | Mode::Plot) {
        return;
    }
    if state.session.get(target).is_some() {
        select::leave_if_select(state);
        state.mode = Mode::Home;
        state.message = None;
    }
    follow(state, target);
}
