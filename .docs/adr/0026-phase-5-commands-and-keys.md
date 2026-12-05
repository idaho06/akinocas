# ADR 0026 — Phase 5 mini-gate: commands and keys

- **Status:** Decided (owner, 2026-12-05). The step details in implementation-plan Phase 5 are
  Proposed.
- **Date:** 2026-12-05
- **Amends:** the wording of [ADR 0017](0017-egui-version-and-keyboard.md) item 2 (who owns the
  mode); the type sketches in [architecture.md](../architecture.md) §3 and §4.4
- **Background:** [ADR 0006](0006-command-registry.md), [ADR 0017](0017-egui-version-and-keyboard.md),
  [ADR 0021](0021-gate-g0-decisions.md) §1, research/spike-s5-egui-keys.md

## Context

Phase 5 replaces the temporary Phase 2 key layer in `acas-app` (`keys.rs`, the hard-wired `S`,
`status.rs`'s `display_name`). The replacement has three parts:

- a command registry (`acas-commands`);
- an egui-free `update()` that turns actions into effects;
- an egui-free key machine (`acas-keys`) behind a thin egui adapter.

Several questions were open at the mini-gate:

- Bindings differ per mode (`F10` opens the menu in Home and zooms in Plot), but the key map file
  sketched in document-model §6 has no mode.
- Forms arrive only in P6.2.
- Today the engine runs on the UI thread.
- Phase 4's closing review left two possible bugs. One of them, `free_names`, is what Phase 5's
  default variable needs.

## Decision

1. **The key map file names no mode.** Each command declares in the registry the modes it lives
   in. The TOML stays `"algebra.simplify" = "S"`, with `""` to unbind, and conflicts are checked
   per mode.
2. **Commands with arguments run at once with their defaults** in Phase 5. This is Derive's
   "Enter alone" path, and P6.2 puts the forms in front. Substitute waits for P6.2, because with
   its defaults it changes nothing.
3. **Engine jobs stay synchronous until P6.7.** The app runtime runs `Effect::RunEngine` at once
   and feeds `Action::EngineDone(job, response)` back. `update()` ignores unknown and stale job
   ids. The background thread, the lazy worker start (Phase 4 follow-up 3) and `Esc` cancel come
   together in P6.7.
4. **Phase 4 follow-ups 1 and 2 run first**, as P5.0a and P5.0b.
5. **Mode ownership.** `AppState` owns the persistent mode: Home and Author now, then Select,
   Plot, Form and Menu. `acas-keys` keeps only transient key state: a pending prefix, the text
   swallow and Alt-alone. It reads the mode before each event, because a command can change the
   mode in the middle of a batch (`A` then text; Enter with a parse error stays in Author). The
   adapter therefore runs one event through keys, then `update`, then effects, before the next
   event. Everything else in ADR 0017 stands.
6. **`CommandSpec` is owned, serializable data** (`String`/`Vec`), not `&'static`, so that
   scripts can register commands later (ADR 0006).
7. **Every command has a kind: `Rewrite | Build | App`.**
   - `Rewrite` and `Build` are ADR 0021 §1.
   - `App` covers commands that make no entry: navigation, delete, undo, files, menus.
8. **Matrix `M` commands are Build.** They append `det(#n)` and the other functions unevaluated,
   as calculus does (D20). Derive has no such commands.
9. **Provenance arguments need no file-format change:**
   - a choice is `Text("Rational")`;
   - digits and order are `Int`;
   - a variable list is `Text("x,y")`, where empty means all;
   - points and bounds are `Expr`.
10. **Author-mode keys are registry commands** (`author.accept`, `author.cancel`,
    `author.accept_simplify`), so they can be rebound like any other.
11. **A registered command whose effect belongs to Phases 6–8** (save, open, palette, menus, plot,
    Substitute) shows "not available yet" in the status line.

## Consequences

- `free_variables` (binder-aware) moves to `acas-expr`, and both symplex and `acas-commands` use
  it.
- Command defaults and the kind of Substitute and of calculus on a part come from new Derive
  checks (P5.1). Until a test pins them, they are Unverified.
- `acas-app` loses `keys.rs` and the `display_name` match. Its key tests move to `acas-keys`.
- The app sends the session's definitions as `Env` from P5.3b on.
- Reading the key map file from the config directory comes with the preferences (P8.2). Phase 5
  only parses and merges text.
