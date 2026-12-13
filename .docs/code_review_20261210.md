# Code review — 2026-12-10

> **Historical.** The open findings are planned in [ADR 0042](adr/0042-code-review-follow-ups.md).

- **Status:** record of a full-workspace review at HEAD `ebdbbb9` (branch `main`). Findings were
  produced by seven parallel read-only passes (one per crate area plus one architecture pass,
  navigating with Serena's semantic tools) and then re-verified line-by-line against the code by
  the reviewer. `cargo clippy --workspace --all-targets --all-features` is clean and `cargo test
  --workspace --all-features` passes (170 suites, 1956 passed, 0 failed, 1 ignored).
  Not a decision document — fixes are **Proposed** until the owner picks them up.
- **Date:** 2026-12-10
- **Scope:** all 8 workspace crates under `crates/` (137 `src/` files, ~28.9k lines of `src/`),
  at HEAD `ebdbbb9`. Code changed since the previous review (`c7a00cf..HEAD`: 79 `src/` files,
  ADR 0031–0037 and the ADR 0030 fix round) was reviewed first; the rest swept afterwards.
- **Builds on:** [code_review20261207.md](code_review20261207.md) and
  [ADR 0030](adr/0030-code-review-fixes.md).

## Prior findings — status at HEAD

Every finding of the 2026-12-07 review is verifiably fixed at HEAD: the uncapped-numeric cluster
(lexer `MAX_EXP10`/`MAX_NAME_LEN`, `Decimal::value` owned by `acas-expr`, diff order ≤ 1000 in both
`to_tree.rs:289` and `ops/calculus.rs:51`, result depth ≤ 1000 checked before printing at
`engine/worker.rs:142-160`, entry ids > 2^53 refused at load, SVG tick loop enumerated by integer
index `svg.rs:81-84`), the stale selection after delete/undo (`update.rs:968,989`), mode gating in
`run_id` (`update.rs:209-215`), the single-dialog rule (`files.rs:126-134`), the key-prefix reset
(`app.rs:627-628`), the font-switch cache reset (`app.rs:274-277`), the bound-variable expansion
(`engine/env.rs`), the second-pole cut (`plot/adaptive.rs:240-241`), the factor-order keys
(`ops/factor.rs:325-336`), the `convolve` sign, and the `solve` zip (`pair_solution`,
`solve.rs:148-165`). Of the three recorded LOW follow-ups, `write_atomic` is fixed
(`io.rs:28-65`: `create_new(true)`/O_EXCL temp name, fsync, symlink-plant test) and `restrict()`
now falls back to the first remaining option (`registry.rs:89-104`); nothing remains open.

## Bug findings (severity-ordered)

No HIGH findings this round — no reachable crash/OOM from a small input was found; every cap the
last review demanded is enforced on all reachable paths.

### MEDIUM — wrong behavior or resource exhaustion under specific conditions

- `crates/acas-commands/src/plot/mode.rs:88` — `set_cross` enters Plot mode without clearing
  `state.selection` (the guard at :76-79 excludes only overlays and Author). Clicking the pane from
  Select mode (`acas-app/plot.rs:280-287` always dispatches `PlotSetCross`) leaves a stale
  `Some(path)`, violating the invariant documented at `state.rs:55-57` ("`None` in every other
  mode"): after `Esc` (`plot/mod.rs:151-154`) the app is in Home with a selection, so the next math
  command silently targets the selected part (`form.rs:158` → `select::command_target`,
  `select.rs:141`) and records it in provenance, and `author.cancel` (`update.rs:748-751`) jumps
  back to Select unexpectedly.
- `crates/acas-commands/src/files.rs:247` — `read()` (`Action::FileRead`) sets `state.mode =
  Mode::Home` directly and only calls `reset_view` (:353-360: highlight/selection/plot), leaving an
  open form, palette or help and a leaked `saved_return_modes` entry. Reachable because the native
  dialog runs on its own thread while keys and menus stay live (`acas-app/files.rs:40-42`): open a
  form, click the menu bar (OpenMenu is ungated), File ▸ Open, pick a file → the form is stranded
  in Home (the panel still renders, `app.rs:406`; submit is refused outside Form mode) and a later
  overlay close pops a stale return mode (`update.rs:875-877`).
- `crates/acas-symplex/src/present.rs:688` — `fold_diff` sums derivative orders without the engine
  cap: `simplify diff(diff(f(x), x, 1000), x, 1000)` yields the entry `Diff[f, x, 2000]` (each
  nested order ≤ 1000 passes `to_tree.rs:289`), and any later engine command on that entry is
  refused with "derivative order above 1000" — a legitimate engine-produced result becomes
  un-processable. The cap is enforced per node, not on the folded result.
- `crates/acas-engine/src/worker.rs:69` — no size cap on protocol **request** lines: the worker
  reads each request with `input.lines()` and the runner's reader thread with
  `BufReader::lines()` (`process.rs:248`); requests are serialized whole (`process.rs:141`) and
  only results are capped (`check_caps`, `worker.rs:142-160`). A crafted `.acas` whose one entry is
  a huge flat expression (the lexer caps depth, `exp10` and name length, but not total input size)
  makes any engine command on it buffer a multi-hundred-MB line in both processes → memory spike
  in the app and OOM-kill of the worker. Amplification is roughly linear in the crafted file's
  size, hence MEDIUM rather than HIGH.
- `crates/acas-plot/src/implicit.rs:12-30,191,201` — implicit contouring memory is O(pane area)
  with no cap on segments/points: cells of ~4 px (`nx = px.0/4`), each sign-changing cell refined
  once and emitting up to 8 segments plus `points`/`at` map entries. A high-frequency implicit
  curve (e.g. `sin(500*x)*sin(500*y) = 0`) on a 4K pane makes ~518k cells emit several hundred MB
  in one sampling pass. The doc (:10) says "the effort is bounded by the grid" — true, but the
  grid itself is unbounded in absolute terms.

### LOW

- `crates/acas-session/src/plot.rs:47-54` — `is_usable` enforces only the *relative* span rule
  (`span ≥ 1e-12·max|bound|`); the absolute `span ≥ 1e-12` rule lives only in acas-commands'
  `drawable_span` (`plot/mode.rs:219-231`), which the file-load check (`file.rs:210` →
  `files.rs:252-256`) does not apply. A crafted file with `"x": [0, 5e-13]` loads as "usable"
  (5e-13 ≥ 1e-12·5e-13) although `store_view` would refuse to store it — the pane opens collapsed
  and every pan/zoom is silently rejected until a zoom-out.
- `crates/acas-symplex/src/ops/poly_roots.rs:43-53` — `distinct_by_tree` is O(n²) (`Vec::contains`
  per item): a substituted factor like `x^65536 + p` (gcd k = 65536, just under symplex's dense
  degree cap) makes `solve` build ~65k roots → ~2·10⁹ tree comparisons, burning CPU until the
  worker time-limit kill. `substituted_roots` (:152-160) also materializes all k roots per reduced
  root. A stall, not a freeze — the worker is killed and respawned.
- `crates/acas-symplex/src/ops/matrix.rs:208-211` — matrix `Pow` accepts any positive exponent
  fitting `u32` and calls `powi(k)` before any result cap: `simplify [[2]]^4294967295` materializes
  a ~512 MiB `BigInt` entry — OOM-abort of the worker on smaller machines; the time limit cannot
  preempt the allocation. Same accepted trade-off class as a scalar `2^huge` runaway, but the cap
  the docs rely on (result size) is checked only after the allocation.
- `crates/acas-expr/src/print/canonical.rs:102` — engine-only nodes do not survive the canonical
  save→load round-trip that `serde_impl` uses for every `Expr` in a `.acas`: `Opaque("Piecewise")`
  prints as `Piecewise(…)` and re-parses as `Call("Piecewise")` (every `name(` is a call in
  canonical mode), and a negative `Rational` prints as `num/den` (:51-58) and re-parses as
  `Div`. Reloading a saved engine result silently mutates the tree, and re-evaluating changes
  outcome because `to_tree` refuses `Opaque` (`to_tree.rs:201-203`) but converts `Call` to `Apply`.
- `crates/acas-expr/src/serde_impl.rs:27-33` — `Name`'s `Deserialize` checks only non-emptiness,
  not the lexer caps (`MAX_NAME_LEN = 255`, charset, `lexer.rs:115,176-184`), so a hand-crafted
  worker-protocol JSON (`Assumption.var`, `acas-engine/settings.rs:51`) accepts arbitrary names; and
  the LaTeX printer writes names **unescaped** (`\mathrm{…}` `print/latex.rs:318-320`,
  `\operatorname{…}` :394-397 — MathML escapes, :525). Safe today only because every reachable `Name`
  passes the lexer charset; `Assumption::parse` (`settings.rs:66-92`) re-implements the charset
  without the 255-length cap. Latent injection into `.tex` export if a non-lexer path ever feeds a
  name.
- `crates/acas-session/src/file.rs:107` — `to_json` swallows a serialization failure into `"null"`
  (`unwrap_or_else(|_| "null")`); `save_to` → `write_atomic` (`io.rs:104-105`) then renames that
  over the existing good file, so the next open fails — any future fallible field becomes silent
  data loss on the save path instead of an error. Currently unreachable (mirror serializers are
  infallible).
- `crates/acas-session/src/file.rs:451` — `parse_plots` takes only `plots[0]` (`array.first()`) and
  silently drops further plot objects: a hand-edited/forward file with `"plots": [p1, p2]` loads
  p1 and loses p2 with no error or status note.
- `crates/acas-plot/src/svg.rs:48` — `((range / max as f64).log10().floor() as i64 - 1)`: with a
  denormal span and `max ≥ 2`, `range/max` underflows to `0.0`, `log10(0.0) = -inf`, the
  saturating cast gives `i64::MIN`, and `i64::MIN - 1` overflows → panic in debug builds (release
  wraps, clamps to 300, terminates). Unreachable through the app (stored views need
  `span ≥ 1e-12`), but the pub fn's own guards (:44) do not exclude denormal spans.
- `crates/acas-symplex/src/to_tree.rs:377` — `taylor()` passes `degree + 1` to symplex as an
  uncapped `BigInt` series order, inconsistent with the Diff-order cap (`to_tree.rs:289`) and with
  `calculus.rs:159`'s own `u32` bound on its series call; benign only because symplex clamps series
  terms internally.
- `crates/acas-app/src/menu.rs:238` — residual hard-coded `egui::Key::F10`: in Menu mode the menu
  layer still consumes F10 to close the bar, so with `menu.open` rebound in `keymap.toml`
  (`registry.rs:278`) F10 both is unbound there and acts — the opening path was moved to the key map
  (ADR 0030 §4) but the closing path was not, contradicting ADR 0017's "the menu layer no longer
  handles F10".

### Verified clean (checked and refuted)

No `unwrap`/`expect`/`panic!`/`unreachable!` in library `src` outside tests (grep; workspace lints
forbid `unsafe_code`); every indexing site bounds-guarded. Caps enforced on all input paths:
`MAX_DEPTH = 100` per parser recursion (`parser.rs:777-806`), `MAX_EXP10`, `MAX_NAME_LEN`,
`MAX_DIFF_ORDER = 1000` in both conversion directions, `MAX_RESULT_DEPTH = 1000` checked before
`print_canonical` (`worker.rs:147`), `MAX_ENTRY_ID = 2^53` at load including provenance and curve
sources (`file.rs:199-201`), duplicate ids refused. Worker protocol: job ids matched on reply, stale
replies dropped, timeout/cancel/disconnect each kill+wait the child (no zombies) and respawn, EOF
ends `serve`, panics in a job become `Internal`. Undo stack capped at 500, redo cleared, ids never
reissued. `env.rs` expansion follows ADR 0030 §10 (bound variable stays symbolic through function
bodies, dynamic capture, result re-expanded; cycle guard). Plot: `pixel()` can't divide by zero
(pane clamped ≥ 1 px, `mode.rs:41-43`), every stored view passes `is_usable` + `drawable_span`,
non-finite clicks/steps rejected, `svg::multiples` enumerated by integer index, adaptive sampler
recursion and budget bounded, second pole in one seed interval cut. Keys: single `machine.feed`
call site (`app.rs:563`), prefix reset on non-key mode change (`app.rs:627-628`), TOML overrides
report all invalid keys. One-way flow: one dispatch path (`app.rs:623` → `runtime.rs:38` →
`update()`); the only direct `AppState` writes in acas-app are the documented pre-frame
construction ones (`app.rs:246-255`). All 13 `Effect` variants handled exactly once across
`runtime.rs:50-68` and `app.rs:640-700`. `cargo clippy` clean, 1956 tests pass.

## Architecture critique

**What holds up.** Rule 5 is airtight: `egui`/`eframe` exist only in `acas-app`, `symplex` only in
`acas-symplex` (the app touches only `acas_symplex::SymplexEngine`), `serde_json` is a
dev-dependency-only in `acas-expr`; the real dependency graph built from all 9 `Cargo.toml`s
matches the `architecture.md` §2 diagram edge-for-edge, with no cycles and no upward dependencies.
Rule 3 holds in practice: one dispatch path, widgets collect actions during draw and dispatch after
panels. Rule 4 holds for keys (one `machine.feed` call site) and the registry drives menus, palette,
which-key and help. Error convention is uniform (one thiserror enum per library crate; `anyhow`
only in the app). ADRs 0031–0037 are all implemented as documented, with matching tests.

**Where it drifts from `architecture.md`:**

1. **A documented cross-cutting convention does not exist.** §5 promises `tracing` /
   `tracing-subscriber` with `RUST_LOG` honored (architecture.md:260) — zero occurrences of
   `tracing` in any `Cargo.toml` or `src`. Either implement it or delete the line. §6's test table
   also lists `insta` for `acas-symplex` and `acas-render`, which do not depend on it.
2. **Public-API discipline is soft and two styles coexist (MEDIUM).** ~60 files across 5 crates
   deep-import non-re-exported modules (`acas_expr::parser::{…}`, `acas_expr::lexer::…`,
   `acas_expr::names::…`, `acas_expr::print::mathml::…`, `acas_keys::help::page`,
   `acas_plot::svg::{…}`, `acas_commands::prefs::…`, `acas_commands::export::…`), while
   `acas-engine`/`acas-session`/`acas-render`/`acas-symplex` use the clean `mod` + `pub use`
   encapsulation (0 `pub mod` in their `lib.rs`). `acas-expr`/`acas-keys`/`acas-commands` expose 9/6/17
   `pub mod`s, so "internal" modules are de-facto public and every module-path refactor touches
   dozens of files in other crates.
3. **God files are still growing** (ADR 0030 deferred this "for later"; still true at HEAD):
   `parser.rs` 1410, `app.rs` 1169 (`show()` mixes frame orchestration, engine-reply polling,
   dialogs, screenshots, key feeding and panel drawing), `update.rs` 1113 (~40 private handlers in
   one file — splitting by domain as already done for `plot/` would ease review),
   `print/mathml.rs` 810, `run.rs` 720, `present.rs` 704, `registry.rs` 653.
4. **Dependency-table drift (LOW).** The §2 table's "checked against the Cargo.toml files on
   2026-12-07" note (architecture.md:53) is stale: `acas-app` gained `clap` and `winit` in Phase 9
   (`acas-app/Cargo.toml:40,47`), `acas-plot` omits `num-traits`/`thiserror`, and `skrifa` appears as
   a dev-dependency of `acas-render` while the table assigns it to `acas-app` only.
5. **Duplication (LOW).** Four hand-rolled recursive tree walkers live in three crates
   (`acas-expr/free.rs:37`, `acas-engine/env.rs:60`, `acas-symplex/ops/simplify.rs:54`,
   `ops/approximate.rs:30`) — a generic `Expr::walk`/`map_children` in `acas-expr` (the owner of the
   AST) would remove ~3 of them. Five near-identical `tests/common/mod.rs` harnesses drift
   independently per crate.
6. **Mode-transition invariants are maintained at scattered clearers.** The invariant "`selection`
   is `None` outside Select/Author-from-Select" is enforced by individual call sites (the
   `set_cross` MEDIUM above is exactly such a hole); routing every transition through
   `enter_mode`-style helpers that also clear overlays on `FileRead` would make the invariant
   structural. Related: app-internal modules `snap.rs`, `stack.rs`, `welcome.rs` are absent from
   `architecture.md`, and ADR 0017's "menu layer no longer handles F10" is not literally true
   (menu.rs:238, LOW above).

**Suggested first fix (Proposed):** route all mode transitions (including `PlotSetCross` and
`FileRead`) through one function that maintains the mode invariants — clears `selection` outside
Select/Author and closes form/palette/help/return-mode stacks on session replacement — closing the
two MEDIUM state findings at once; and add a `max_chars` cap on worker **request** lines (the
symmetric counterpart of `check_caps`), closing the protocol MEDIUM.
