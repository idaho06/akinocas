# ADR 0027 — Phase 6 mini-gate: app UX

- **Status:** Decided (owner, 2026-12-06): items 1–7 from the owner's answers at the mini-gate,
  items 8–17 Claude's proposals, accepted with the plan. The step details in implementation-plan
  Phase 6 are Proposed.
- **Date:** 2026-12-06
- **Amends:** [interaction.md](../interaction.md) §2–§5; [ADR 0017](0017-egui-version-and-keyboard.md)
  item 3 (Shift as a chord class for named keys); the wording of [ADR 0021](0021-gate-g0-decisions.md)
  §1 (where the app goes after a command on a part); [ADR 0012](0012-v1-scope.md) (later list);
  the sketches in [architecture.md](../architecture.md) §3 and §4.4
- **Background:** [ADR 0020](0020-derive-behaviour-by-default.md),
  [ADR 0026](0026-phase-5-commands-and-keys.md), research/derive-reference.md §1, §2a, §2c

## Context

Phase 6 turns the Phase 5 command layer into Derive's way of working: Select mode, argument forms,
a richer status line, menus, a command palette, a which-key popup, a background engine with `Esc`
cancel, error display, and a cheaper frame. Several questions were open at the mini-gate:

- the README left "inequalities need `or`/`and` heads" to be decided before Phase 6;
- with a background engine, something must happen when a second command arrives;
- Phase 4 follow-ups 4 and 5 had no phase;
- the menu structure (interaction §4) was still Proposed;
- Derive opened a prompt for every command, while Phase 5 runs commands at once with their
  defaults (ADR 0026 §2);
- interaction §3 said a command in Select mode stays in Select (P), but ADR 0021 §1 and Derive
  highlight the whole new entry.

## Decision

1. **Inequalities and the `or`/`and` heads come after v1.** Solve on an inequality keeps its
   refusal. ADR 0012's later list records it. *(2026-12-16: Solve of inequalities is taken up in
   [ADR 0063](0063-solve-inequalities.md); the `or`/`and` heads stay later.)*
2. **A second engine command is refused while a job runs**: the status line says `computing… (Esc
   cancels)`. Navigation, Author and Select keep working. A job queue is a post-v1 idea; the owner
   will revisit it.
3. **Phase 4 follow-ups 4 (`Head::Transpose`) and 5 (presentation rule 7 as a stable partition)
   move to Phase 9** (P9.6). Follow-up 3, the lazy worker start, is part of P6.7.
4. **The menus are interaction §4 as written, now Decided.** Items that belong to Phases 7–9 show
   greyed, with "not available yet". The Session menu's settings (input mode, multiplication,
   domain, angles) become App commands in Phase 6: the submenus pick a value, and the commands
   cycle it from the keys or the palette.
5. **Every math command opens a form, as in Derive** (ADR 0020): `S Enter` simplifies. This
   replaces ADR 0026 §2's "run at once with the defaults". The owner will test the rhythm with
   users; a preference "run at once, form with Shift" may follow after v1 (ADR 0012).
6. **A form's first field is Derive's expression field**, pre-filled with `#n`, the highlighted
   entry. Left as it is, it keeps the selected part as the target. Typing `#k` or an expression
   targets that instead.
7. **Enter runs the form from any field. Focus starts on the first option field**, or on the
   expression field when there is none. In a choice field, an option's letter picks it and moves
   to the next field. So `S Enter` simplifies, `F R Enter` is Factor Rational and `F D Enter`
   Factor raDical. `Shift+Tab` goes back to the expression field.
8. **After a command in Select mode the app goes back to Home**, with the whole new entry
   highlighted (ADR 0021 §1; derive-reference §2a finding 4). Interaction §3's "stay in Select"
   is dropped.
9. **Mode return.** A form, the menu or the palette opened from Select returns to Select on `Esc`,
   with the selection kept (`AppState.return_mode`).
10. **Substitute** (derive-reference §2c check 17):
    - on a part it asks one value, replaces every copy equal to the part, and is recorded
      **unprimed** (`Sub(#1)`): `selection: None`, with the args `part` and `value` as `Expr`;
    - on a whole entry, a new `ArgKind::Bindings` becomes one field per free variable when the
      form opens, each pre-filled with its name, and is recorded as one `Expr` argument per
      variable, keyed `sub:<name>` so that a variable called `part` or `value` cannot clash;
    - both fit ADR 0026 §9's encoding, so the file format does not change.
11. **Form keys are registry commands**: `form.next` (`Tab`), `form.prev` (`Shift+Tab`),
    `form.submit` (`Enter`), `form.submit_simplify` (`Ctrl+Enter`) and `form.cancel` (`Esc`). To
    bind `Shift+Tab`, Shift becomes a chord class for named keys (Tab, F-keys, arrows); Phase 7's
    `Shift+F7` needs it too. Letters with Shift still match as plain.
12. **One rule for `Esc`**, first match wins: a pending prefix, then the palette or the menu, then a
    form, then Author (cancel the line), then a running job (cancel, from Home or Select), then
    Select (back to Home).
13. **A form opens even while a job runs.** Submit is refused only when the command needs the
    engine (Ctrl+Enter on a Build command does). Applicability is checked at submit, on the
    form's resolved target: `#k`, a typed expression, or the selected part.
14. **Runs without a form** — `entry.reevaluate`, `author.accept_simplify` and the trailing `=` —
    go through the same internal `apply_command(spec, target, args)` that a form's submit uses.
15. **The registry is restricted at start by `SymplexEngine::capabilities()`**, which is static and
    available in the app process, so the lazy worker does not have to be running (ADR 0019: an
    unsupported option is not offered).
16. **The command palette uses our own subsequence matcher**, with no new dependency.
17. **Declare variable** stays greyed in Phase 6 and comes with the preference forms (P8.2).
    *Amended by ADR 0029 §5 (2026-12-07): it moves to Phase 9 (P9.7).*
18. **Ctrl+Enter runs and simplifies in every form, Substitute included** (owner, 2026-12-06,
    after P6.0). Derive 3.14 treated Ctrl+Enter in a Substitute value prompt as Enter and left
    the result unsimplified (derive-reference check 23); AkinoCAS stays consistent with ADR 0018
    instead. This is a deliberate exception to ADR 0020. The result is one entry, with the origin
    `Simplify(Substitute(#n))`, as Derive's `Simp(Int(#1,x))` (check 22).
19. **Forms are a bottom panel above the author line** (owner, 2026-12-06, for now): not a
    popup or a modal dialog. As Derive's prompt lines, the entries stay visible above it (so the
    highlighted part can be watched and picked with `F3`/`F4`); it takes the keyboard through
    Form mode and disappears when the form ends. The which-key popup (P6.6) is a small floating
    area just above the status line that never takes the focus (Proposed).
20. **Ctrl+Enter on an engine command chains a Simplify job** (owner, 2026-12-06, at the Phase 6
    re-plan): Factor + Ctrl+Enter runs Factor, then Simplify on each result, one entry per
    result, recorded `Simplify(Factor(#1))`. Simplify + Ctrl+Enter is plain Simplify. A building
    command (Integrate, Substitute, …) runs one Simplify job on the built node. The outer
    Simplify is recorded as the argument `then` = `algebra.simplify` (its command id, so the
    status line takes the name from the registry), so the file format does not change. On a
    part, each result is simplified before it is put back. `Esc` stops the chain.
21. **A typed expression in a form's expression field follows Derive** (owner, 2026-12-06;
    derive-reference check 25): only the result is appended, with no entry for the typed
    expression. Its provenance has no input entry and records the typed expression as the
    `Expr` argument `target` (Proposed), so `entry.reevaluate` can replay it; the status line
    reads `Simplify(typed)`, as Derive's `Simp(User)`.

## Consequences

- `AppState` gains `selection: Option<Path>`, `form: Option<FormState>`, `return_mode` and a
  busy state derived from the pending job. `Action` gains `FormEdit`; `Effect` gains
  `CancelEngine` and `InsertText` (F3/F4 at the caret, which the app's widget owns).
- `append_command` takes the selection; Rewrite on a part uses `Expr::replace_at`, so the part
  stays nested (ADR 0021 §2).
- The Phase 5 tests that run commands with their defaults are rewritten in P6.2's test commit
  (`X Enter` instead of `X`).
- `acas-keys` gains the Shift chord class (P6.2a).
- `acas-app` runs the engine on a thread, starts the worker on the first request, and draws only
  visible rows from a cache keyed by entry, selection and size (P6.9).
- New App commands for menu items: `session.save_as`, `app.quit`, `entry.copy_text`,
  `view.plot_pane`, `view.zoom_in`, `view.zoom_out`, `view.theme`, `session.input_mode`,
  `session.multiplication`, `session.domain`, `session.angles`, `session.declare`, `help.about`.
- New Derive checks (P6.0) settle where a selection starts, the arrows at the edges, Ctrl+Enter
  in prompts and `Esc` at each level, before any test depends on them.
