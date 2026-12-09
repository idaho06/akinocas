# ADR 0034 — Author mode from Select: `A` keeps the selection

- **Status:** Decided (owner, 2026-12-09, approving the plan in session).
- **Date:** 2026-12-09

## Context

Usability bug reported 2026-12-09: in Select mode `A` was an unbound plain key and was swallowed,
so a selected part (one side of an equation, the numerator of a fraction) could not be carried
into the author line. F3/F4 already inserted the selected part from Select (ADR 0030 §1), but
cleared the selection, so the two-step flow — enter Author mode, then paste the part with F3/F4 —
did not exist.

## Decision

1. `author.start` (`A`) is registered for Home **and** Select. In Select it enters Author mode
   and **keeps the selection**; the selected part stays highlighted in the entry list while
   authoring.
2. In that Author mode, F3/F4 (`author.insert_entry` / `author.insert_entry_paren`) paste the
   selected part (canonical text; F4 in parentheses) at the caret; a repeated F3 re-pastes the
   part.
3. F3/F4 pressed directly in Select keep their one-step behavior (open Author and insert the
   part immediately) and now also keep the selection.
4. `Esc` (`author.cancel`) in that Author mode returns to **Select** with the selection kept.
   Accepting the line (Enter, blank or not) returns to Home and **clears** the selection, so a
   stale path can never make a later Home command target a part unknowingly.
5. A click on the author line from Select behaves like `A`.

## Consequences

- `AppState.selection` is `Some` in Select **or** Author mode now (doc comment in
  `state.rs`); it is cleared on every return to Home from Author.
- The entry list draws the selection highlight in Author mode too, on the part only — the row
  itself is not filled while a selection is active (`entries.rs`: `select_mode` is true when
  Select mode or any selection, so the row fill and the part's `mathbackground` never compete).
- The generated help and which-key pages list `A` under SELECT automatically (they are built
  from the registry and the key map).

## Tests

`acas-commands` (registry table, mode gating, `update_nav` author flows, `update_form` F3/F4),
`acas-keys` (keymap lookup, key machine, SELECT help page) and `acas-app` (`tests/select.rs`
headless scenarios: `A` in Select → Author, F3/F4 paste the part, highlight visible, Esc →
Select, Enter → Home with the highlight cleared).
