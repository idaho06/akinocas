# ADR 0035 — an option letter on a form's last field submits the form at once

- **Status:** Decided (owner, 2026-12-09, approving the plan in session).
- **Date:** 2026-12-09

## Context

Usability request, 2026-12-09: in a form whose last field is a choice (the Quit dialog's
`Unsaved changes` — Save/Discard/Cancel — is the single field), the option letter only picked the
option and `Enter` was still needed. The owner wants the option key to accept the form
immediately: in the Quit form, `D` discards and quits at once.

## Decision

1. When an edit picks a choice option (letter match) on the **last** field of the open form, the
   form is submitted immediately — through the same `submit` path as `Enter`
   (`form.submit`), so validation errors, busy-refusal (the form stays open) and command
   continuations (e.g. the unsaved form's `Discard` → `Effect::Quit`) behave exactly as with
   Enter. This holds for keys and for clicks on the option alike, since both arrive as
   `Action::FormEdit`.
2. On a non-last choice field the letter keeps the old behavior: pick the option and move the
   focus to the next field.
3. `Enter` and `Ctrl+Enter` are unchanged.

## Consequences

- `form::edit_field` returns whether the edit was an option-letter pick on the last field; the
  `Action::FormEdit` handler in `update()` then calls `submit(state, registry, false)`.
- This applies uniformly to every form whose last field is a choice: the unsaved-changes form,
  the recent-file form, and math forms ending in a choice (Simplify's Branch, Declare's
  interval).

## Tests

`acas-commands/tests/files.rs` (the unsaved form and the recent form are submitted by the letter
alone), `acas-commands/tests/update_form.rs` (last-field letter submits with the picked option —
the Simplify request carries `Branch::Real`; non-last letter still only moves the focus), and
`acas-app/tests/files.rs` (close with changes, `d` quits at once, `c` stays).
