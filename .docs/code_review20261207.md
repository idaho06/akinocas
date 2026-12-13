# Code review — 2026-12-07

> **Historical.** Every finding is fixed or refuted: see [code_review_20261210.md](code_review_20261210.md) and [ADR 0030](adr/0030-code-review-fixes.md).

- **Status:** record of a full-workspace review at HEAD `c7a00cf` (branch `main`). Findings were
  verified line-by-line against the code by the reviewer; `cargo clippy --workspace
  --all-targets --all-features` is clean and `cargo test --workspace --all-features` passes.
  Not a decision document — fixes are **Proposed** until the owner picks them up.
- **Checked by Claude (2026-12-07):** every finding was re-read against the code. The fixes are
  planned in [ADR 0030](adr/0030-code-review-fixes.md) and implementation-plan "Code-review fixes
  (before Phase 9)". Corrections to this record:
  - **Refuted:** the provenance-id finding (`file.rs:272-278`). `entry_max_id` does count
    `Provenance::Command { inputs }`, and the test `ids_continue_after_a_deleted_input` covers it.
  - **Narrowed:**
    - `adaptive.rs`: the flag is meant to be off at the cut's own edge, but it stays off for
      the rest of the seed interval.
    - The hidden-pane screenshot is not stuck forever. It finishes when the pane is shown
      again, with the wrong crop.
    - `solve.rs`: symplex returns one value per unknown, so the zip is only a defensive gap.
  - **Worse than recorded** (found by reading; each is pinned by a red test before it is fixed):
    - `factor.rs::poly_coeffs` copies unsimplified trees, so `factor((x+1)^30, x)` builds about
      2^30 nodes, under the 64 cap.
    - `convolve` drops the sign when one side is `-1`.
    - `env.rs` also expands the bound variable through a function call
      (`f(t):=t^2, x:=3, INT(f(x),x)`).
    - A dropped second `ChooseFile` leaves a stale `after_save`, which can quit or wipe the
      session on the next save.
    - The renderer lays out through formulary, so the name length needs a lexer bound, not
      only an iterative printer.
  - **The "suggested first fix" overstates its reach.** A lexer bound alone does not fix
    `write_name`, the derivative order, `multiples` or `last_id`; each needs its own fix.
- **Date:** 2026-12-07
- **Scope:** all 8 workspace crates under `crates/` (~24.7k lines of `src/`), reviewed by nine
  parallel read-only passes (one per crate area plus one architecture pass), then re-verified.

## Bug findings (severity-ordered)

### HIGH — crash / OOM / freeze on reachable input

- `crates/acas-expr/src/print/mod.rs:98-108` — `write_decimal_point` loops `|exp10|` times pushing
  `'0'`s; the lexer accepts `exp10 = i32::MIN` (`lexer.rs:320-326`), so typing `1e-2147483648`
  makes every printer (canonical save/clipboard, MathML render, LaTeX export) build a ~2 GiB
  string → freeze/OOM abort from a 14-char input.
- `crates/acas-expr/src/print/mathml.rs:433-438` — `write_name` recurses once per `_` in a name
  (same in `latex.rs:259-264`); a name with ~1e5 underscores is one lexer token, so rendering it
  (or loading it from a crafted `.acas`) overflows the 8 MiB main-thread stack → abort. Parser
  `MAX_DEPTH` doesn't help (no nesting involved).
- `crates/acas-symplex/src/to_tree.rs:48-50` — `decimal_value` computes `10^|exp10|` uncapped;
  `simplify 1e2147483647` builds a ~0.9 GB `BigInt` + gcd in the worker → OOM/CPU burn before any
  symplex cap applies.
- `crates/acas-symplex/src/to_tree.rs:258-267` — `Diff` order is accepted up to `u32::MAX` and
  looped into that many nested boxed nodes; `expand diff(x, x, 4294967295)` OOM-aborts the worker
  in conversion (the comment at :255 claims orders are "refused" — the bound is 4 billion, not
  real).
- `crates/acas-plot/src/svg.rs:80-99` — `multiples()`: when the tick index `n ≥ 2^53`, `n += 1.0`
  is absorbed by f64 rounding so the `while n <= n_hi` loop never ends while the count guard at
  :74-76 passes; setting the plot x-range to `[1e16, 1e16+2]` via the options form and then
  exporting SVG freezes the app and grows the `Vec` until OOM.
- `crates/acas-session/src/session.rs:243` — `self.last_id += 1` overflows on a crafted `.acas`
  with `"id": 18446744073709551615` (`file.rs:185-198` takes the max id unbounded): debug panic on
  first append; in release it wraps to `EntryId(0)` → id collision, and delete/move/edit then
  resolve to the wrong entry.

### MEDIUM — wrong behavior under specific conditions

- `crates/acas-commands/src/update.rs:830-842` — `delete_highlighted` never clears
  `state.selection` or leaves Select mode (`undo_redo` at :848-863 does via
  `select::leave_if_select`); a stale `Path` into the deleted entry is later resolved against the
  newly highlighted entry, and `put_back` (`run.rs:693`) can silently rewrite an arbitrary
  subexpression of the wrong entry.
- `crates/acas-commands/src/update.rs:147-178` — `run_id` never checks `spec.modes` against
  `state.mode` (mode filtering exists only in `acas-keys/keymap.rs:34`); any `Action::Run` from
  menu/palette in Plot/Select mode can run Home-only commands (e.g. `author.start` flips mode
  mid-plot).
- `crates/acas-engine/src/env.rs:69,112` — expanding a defined name's value re-walks it with the
  shadowed set wiped (`&[]`), so with `x := 3`, `a := x` the body of `Integral(a, x)` becomes
  `Integral(3, x)`, contradicting the file's own doc (`env.rs:39-41`: the bound variable must not
  be expanded).
- `crates/acas-engine/src/worker.rs:134` — `print_canonical` runs before any depth cap; a very
  deep engine-built result overflows the worker stack and aborts the process — not catchable by
  `job.join()` (`worker.rs:118`), contradicting the documented invariant at `worker.rs:48`; the
  whole worker dies instead of one job erroring.
- `crates/acas-commands/src/plot/mode.rs:205-211` — `pixel()` divides by `pane.0/pane.1`
  unguarded; the pane can be 0 (`acas-app/plot.rs:283-285` rounds rect width to `u32`) →
  inf/NaN step poisons cross/view via `move_cross`/`pan`/`set_cross` — the `set_cross_finite`
  guard (:266-270) isn't applied on those paths.
- `crates/acas-app/src/app.rs:498-507` — a second `Effect::ChooseFile` while a dialog is open is
  silently dropped with no `FileChosen(purpose, None)` answer (unlike the no-chooser branch at
  :505); a pending `after_save` continuation (`files.rs:194,407`) then fires at an unrelated later
  moment.
- `crates/acas-keys/src/machine.rs:84` — `KeyMachine::reset()` has zero callers in the repo, so a
  pending key prefix survives externally-driven mode changes (menu click, plot-pane click); the
  next key is looked up as `stale_prefix + chord` in the new mode — swallowed or bound to the
  wrong mode's command.
- `crates/acas-app/src/entries.rs:166` (+`app.rs:244-246`) — a math-font switch resets the layout
  cache but not `rows`, and `BoxKey { entry, selection, ppp, size }` carries no font, so row
  metrics measured through the old font persist → permanently mis-sized entry rows.
- `crates/acas-app/src/plot.rs:247,283-285` — `transform.value_from_position` is fed unvalidated
  into view/cross state; on a degenerate view it is inf/NaN, and since `NaN != NaN` the pane
  requests repaint + full resample every frame → continuous max-rate repaint loop with a NaN
  plot.
- `crates/acas-plot/src/adaptive.rs:209,247-248` — `cut()` hardcodes `allow_cut = false` and
  `interval()` propagates it into the whole refinement subtree, so a second pole inside the same
  seed interval is never cut → a false near-vertical segment joins branches across it.
- `crates/acas-symplex/src/ops/calculus.rs:46-53` — `Diff` order is capped only by
  `usize::try_from` (~1.8e19) and passed to symplex's `diff_n` loop; inconsistent with
  `to_tree`'s `u32` cap, runs until the worker time limit.
- `crates/acas-symplex/src/ops/factor.rs:351-359,404` — each `Pow` exponent is capped at 64 but
  the accumulated degree isn't; nested `(x+1)^64^5` survives as ~1e9 coefficients → ~1e9-element
  `Vec` allocation abort.

### LOW

- `crates/acas-commands/src/registry.rs:67-72` — `restrict()` with emptied options keeps
  `default` naming a removed option; the invariant in the :59-60 doc comment breaks for the
  empty case.
- `crates/acas-symplex/src/ops/solve.rs:94` — `unknowns.iter().zip(solution)` silently
  truncates/misaligns if `solve_system_ex` ever returns a mismatched tuple.
- `crates/acas-app/src/app.rs:559-580` — a plot PNG/clipboard screenshot requested while the pane
  is hidden never completes (`finish_shot` returns early, `request_shot` drops later ones) —
  blocks all further screenshots until the pane is shown.
- `crates/acas-session/src/io.rs:24-37` — `write_atomic` uses a predictable temp name and
  `File::create` follows symlinks (no `O_EXCL`) — a pre-planted symlink in a shared dir redirects
  the save.
- `crates/acas-session/src/file.rs:272-278` — provenance command ids aren't counted in
  `entry_max_id`, so an id can be reissued after load and `origin_text` can name the wrong command
  (cosmetic).

### Verified clean (checked and refuted)

No `unwrap`/`expect`/`panic!` in library code; parser depth-capped at 100; engine process
protocol (line framing, cancel, kill/zombie handling) sound; job replies matched by id so no
misapplication to the wrong entry; undo/redo, form-focus invariant, and palette indexing all
guarded.

## Architecture critique

**What holds up.** The dependency graph is genuinely clean: `egui`/`eframe` appear only in
`acas-app`, `symplex` only in `acas-symplex` (the app touches only the `acas_symplex` wrapper),
`serde_json` is not a dependency of `acas-expr`. The one-way-flow core is real:
`update(&mut state, action) -> Vec<Effect>` lives in egui-free `acas-commands`, and Effect/Action
variant coverage between producer and runtime is exhaustive (all 12 `Effect`s handled in
`acas-app`, all 17 `Action`s matched in `update.rs`). Worker protocol and session-file format
contracts are consistent across crates.

**Where it drifts from `architecture.md`:**

1. **Doc/table reality mismatch.** The §2 table says `acas-render` depends on `skrifa` and owns
   glyph-outline extraction — in fact `skrifa` is a real dependency of `acas-app` and the
   raster/atlas code lives there (`acas-app/src/raster.rs`, `atlas.rs`); `acas-render` is
   layout-only (its `lib.rs` says so). The table also omits `acas-commands →
   acas-plot/serde/toml`.
2. **Rule 3 (one-way flow) has holes in `acas-app`.** `app.rs:226,511,524,598,683` and
   `author.rs:38` mutate `AppState` directly (status messages, author text via `TextEdit` on
   `&mut String`) with no corresponding `Action` variants — these paths bypass `update()` and
   its `FakeEngine` tests. Each new app-side side effect widens this untested hole.
3. **Rule 4 (everything is a command) is violated by the menu layer.** `acas-app/src/menu.rs:194`
   hard-codes `F10` and consumes keys *before* the key machine, so the registry's
   `("menu.open", …, &["F10"], …)` binding (`registry.rs:247`) is dead from the keyboard and
   cannot be rebound via `keymap.toml` — TOML overrides silently don't apply to menu opening.
4. **Mode gating is enforced at one input layer only.** `spec.modes` is read by
   `acas-keys/keymap.rs:34` and `palette.rs:119`, never by `update()`/`run_id` — the "command X
   works in modes Y" contract is not enforced at the architectural boundary (finding above, but
   architectural: the check belongs in `update()`).
5. **God files are growing in the two crates meant to stay thin.** Largest src files:
   `acas-expr/parser.rs` 1250, `acas-commands/update.rs` 986, `acas-app/app.rs` 955,
   `acas-expr/print/mathml.rs` 766, `acas-commands/run.rs` 715. `update+run+form+registry` ≈ 2.9k
   lines in `acas-commands` erodes the "pure, unit-testable `update()`" story, and `app.rs` mixes
   the egui shell with the effect runtime and screenshot handling.
6. **Duplicated semantics for the core type.** The exact value of `Decimal`
   (`mantissa·10^exp10`) is implemented in `acas-symplex/to_tree.rs:45`, re-implemented as f64 in
   `acas-plot/eval.rs:336-350`, while `acas-expr` — the type's owner — has no value method. Three
   encodings of "what is this literal" can drift; the helper belongs in `acas-expr` (as
   `free_variables` already did, correctly).
7. **Public-API discipline is soft.** `acas-app` imports non-re-exported paths
   (`acas_commands::export::PlotFormat`, `acas_plot::svg::SvgCurve`), and
   `acas-commands/lib.rs` exposes 15 `pub mod`s, so "internal" modules are de-facto public. The
   SVG export format contract is likewise split between `acas-plot/svg.rs` (writer) and
   `acas-app/plot.rs` (colours/labels/sampling) with no single owner.

**Suggested first fix (Proposed):** the uncapped-numeric cluster — one shared sanity bound on
`Decimal::exp10` at the lexer, plus caps in `to_tree` (decimal + derivative order),
`svg::multiples` (tick index), and `session::last_id` — closes six of the seven HIGH findings at
once.
