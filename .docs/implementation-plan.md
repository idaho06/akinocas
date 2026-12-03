# AkinoCAS — Implementation plan

> Proposed plan. Phase 0 and Phase 1 are detailed to step level. Later phases are milestones and
> **must be re-planned at gate G0** (after the spikes), because their specs depend on facts the spikes
> establish (symplex round trip, renderer choice, egui version).
>
> Every step follows [`development-workflow.md`](development-workflow.md): tests first, `just`
> recipes, staged + one-line message + **STOP** before every commit, vibe for small implementation
> tasks with self-contained specs (template in development-workflow.md §5; paste the referenced
> rules into the vibe spec — vibe cannot read `.docs/`).

Step format:

- **Executor** — Claude, vibe, or Owner. "Claude (tests) → vibe (impl)" = the TDD loop of
  development-workflow.md §4.
- **Scope** — files/dirs that may change.
- **Spec** — what to build; for vibe, the rules to paste into the job spec.
- **Acceptance** — a `just` command that must pass (plus manual checks where stated).
- **Commits** — the expected small commits (each: stage → suggest message → STOP).

---

## Phase 0 — Foundation and spikes

### P0.0 Repository init
- **Status:** done (2026-12-02).
- **Executor:** Owner (Claude writes `.gitignore`, stages, suggests the message).
- **Scope:** repo root.
- **Spec:** owner runs `git init` in `/home/idaho/Projects/akinocas`. Claude adds `.gitignore`
  (`/target`, `.screenshots/`, `*.swp`, `.idea/`, `.vscode/`), stages `.docs/`, `CLAUDE.md`,
  `.gitignore`.
- **Acceptance:** `git status` clean after the owner commits.
- **Commits:** `docs: add founding design docs and project rules`.
- Note: vibe tools work only after this step (they need a git repository).

### P0.1 Workspace skeleton + toolchain pin
- **Status:** done (2026-12-02).
- **Executor:** Claude (foundational, small).
- **Scope:** `Cargo.toml` (workspace, `resolver = "3"`, `[workspace.package]` edition 2024,
  license `GPL-3.0-or-later`, `[workspace.lints]`), `rust-toolchain.toml` (channel `1.100.1`,
  components rustfmt + clippy), `crates/acas-expr/` (empty lib with one smoke test).
- **Spec:** workspace `exclude = ["spikes"]`.
- **Acceptance:** `cargo test --workspace` passes.
- **Commits:** `chore: add cargo workspace and toolchain pin`, `chore(expr): add empty acas-expr crate`.

### P0.2 justfile
- **Status:** done (2026-12-02).
- **Executor:** Claude.
- **Scope:** `justfile`.
- **Spec:** recipes from development-workflow.md §6 (`deny` and `snap` print an install hint if the
  tool is missing).
- **Acceptance:** `just ci` passes (`deny` may be skipped until P0.3).
- **Commits:** `chore: add justfile with build, test, lint and ci recipes`.

### P0.3 License and dependency policy
- **Status:** done (2026-12-02).
- **Executor:** Claude.
- **Scope:** `LICENSE` (GPL-3.0 text from gnu.org), `deny.toml`.
- **Spec:** license allow list compatible with GPL-3 (MIT, Apache-2.0, Apache-2.0 WITH
  LLVM-exception, BSD-2/3-Clause, ISC, Zlib, Unicode-3.0, MPL-2.0, OFL-1.1, GPL-3.0-or-later, …).
- **Acceptance:** `just deny` passes.
- **Commits:** `chore: add GPL-3.0 license`, `chore: add cargo-deny license policy`.

### P0.4 CI — dropped (ADR 0015)
The repo is hosted on GitHub as a plain git remote, with no hosted CI or provider features.
`just ci` run locally is the check; Windows is checked manually (S4).

### Spikes (throwaway code under `spikes/`, excluded from the workspace)

Each spike is its own small Cargo project (`spikes/<name>/`), run with `just spike <name>`, and ends
with a short report in `.docs/research/spike-<name>.md` and, where a decision results, an ADR.

### S1 — symplex round trip and capability matrix
- **Status:** done 2026-12-02 — **passed**; report in
  [`research/spike-s1-symplex.md`](research/spike-s1-symplex.md).
- **Executor:** Claude (investigation and reasoning); vibe for boilerplate if useful.
- **Scope:** `spikes/s1-symplex/`, `.docs/research/spike-s1-symplex.md`.
- **Spec:**
  1. Pin `symplex = "=0.60.1"` (or newest at the time; record it).
  2. For a corpus of ~40 expressions (polynomials, rationals, trig, exp/log, radicals, equations,
     matrices, unevaluated integrals/limits), build them with symplex, walk the result with
     `ExprNode`/`args()`, and print a tree in our planned AST shape.
  3. Check whether `NumId`/`SymbolId` resolve to values/names from outside the crate.
  4. For every v1 command (ADR 0012) name the symplex call(s): simplify, expand, factor, solve,
     substitute, approximate to N digits, diff, integrate (indef./definite), limit, Taylor, sum,
     product, det, inverse, transpose, eigen, rref. Mark missing ones.
  5. Check whether `Budget` (time/work limit) can be passed to simplify/integrate/solve/limit.
  6. Check how definitions could be applied (variables `a := 3`, user functions `f(x) := …`).
  7. Note what the results imply for our `Head` set and number representation (feeds P1.1).
- **Acceptance:** `just spike s1-symplex` runs and prints the corpus report.
- **Pass:** every corpus item round-trips (AST → symplex → AST) structurally **or** via the fallback
  (print symplex result → our parser), and ≥ 90% of v1 commands have a symplex call.
- **Fail →** re-open ADR 0002 (consider alkahest-cas or an external CAS for missing pieces).
- **Commits:** `spike: symplex round trip and capability probe`, `docs: record spike s1 results`.

### S2 — engine execution: time limits and cancellation
- **Status:** done 2026-12-02 — **passed**; recommends a child-process worker for v1 (ADR 0011,
  awaiting confirmation); report in [`research/spike-s2-cancel.md`](research/spike-s2-cancel.md).
- **Executor:** Claude.
- **Scope:** `spikes/s2-cancel/`, `.docs/research/spike-s2-cancel.md`, ADR 0011 status update.
- **Spec:** run a deliberately hard integral/simplification on a worker thread; measure whether
  `Budget` stops it; implement the "abandon stuck worker and respawn" pattern; measure CPU leak of
  abandoned workers.
- **Acceptance:** `just spike s2-cancel` runs all scenarios and prints timings.
- **Pass:** the requesting side receives `Timeout`/`Cancelled` within 100 ms of the deadline/cancel
  in all scenarios.
- **Commits:** `spike: engine cancellation patterns`, `docs: record spike s2 results (ADR 0011)`.

### S3 — renderer comparison (needs the owner's display session)
- **Status:** done 2026-12-03 — **passed**; formulary + our glyph-texture painter (painter B),
  STIX Two Math default, font user-selectable (ADR 0016); report in
  [`research/spike-s3-render.md`](research/spike-s3-render.md).
- **Executor:** Claude (MathML corpus, harness) → vibe (glyph painter in egui, small tasks) →
  **Owner** (run, screenshots).
- **Scope:** `spikes/s3-render/`, `.docs/research/spike-s3-render.md`, ADR 0016.
- **Spec:** [`rendering.md`](rendering.md) §7 (corpus, criteria). Compare `formulary` (+ our glyph
  painter, option B then A) with `latex-rust` (its egui backend). Also check: egui 0.38 vs 0.37
  compatibility, preview layout time, whether egui can draw glyphs by id.
- **Acceptance:** `just spike s3-render` opens the comparison window; layout-timing test prints.
- **Pass:** criteria table in rendering.md §7, including the owner's screenshot judgement.
- **Commits:** several small ones (`spike: formulary layout harness`, `spike: glyph texture painter`,
  …), then `docs: choose math renderer (ADR 0016)`.

### S4 — build times and Windows
- **Status:** done 2026-12-03 — **passed**: a one-line edit rebuilds `acas-expr` in 0.4 s on Linux
  (egui app ~2 s; Windows VM 1.5 s / 9 s); symplex and eframe build on Windows with plain MSVC;
  the S2 worker works on Windows (spawn ~11 ms, kill ~6 ms, children exit with the parent, Job
  Object memory cap works). Report in [`research/spike-s4-build.md`](research/spike-s4-build.md).
- **Executor:** Claude (Linux, and Windows over SSH on the VM: development-workflow.md §9).
- **Scope:** `.docs/research/spike-s4-build.md` (uses the S1, S2 and S3 projects; small Windows port of S2).
- **Spec:** clean and incremental build times of a crate depending on symplex and of the S3 app, on
  Linux and Windows; note toolchain requirements on Windows (MSVC).
- **Acceptance:** measurements recorded (commands: `cargo build --timings` in the spike folders).
- **Pass (target, P):** incremental rebuild of a leaf crate < 10 s on the dev machine.
- **Also (from S2):** run `spikes/s2-cancel` on Windows: child spawn cost, kill/cancel latency, children
  exiting when the parent dies, and memory-cap options (Job Object). Needs a Windows port of the
  `prlimit`/`/proc` parts of the spike.
- **Commits:** `docs: record build time measurements`.

### S5 — egui keyboard capabilities
- **Status:** done 2026-12-03 — **passed** on Linux (Wayland) and Windows; egui 0.38 plus our own
  keyboard layer (ADR 0017); report in
  [`research/spike-s5-egui-keys.md`](research/spike-s5-egui-keys.md).
- **Executor:** Claude → Owner (display).
- **Scope:** `spikes/s5-egui-keys/`, `.docs/research/spike-s5-egui-keys.md`, ADR 0017.
- **Spec:** in a tiny eframe app: keyboard navigation of egui menus (Alt/F10, arrows, mnemonics);
  focus control of a single-line `TextEdit` (author line) while global keys are captured in Home mode;
  key event ordering; decide the egui version for the project.
- **Acceptance:** `just spike s5-egui-keys` runs; owner confirms behaviour on screen.
- **Pass:** a documented approach for each item (built-in or custom layer).
- **Commits:** `spike: egui keyboard navigation probe`,
  `docs: record egui version and keyboard approach (ADR 0017)`.

### S6 — symplex: relations, zero test and command options (ADR 0018, 0019)
- **Status:** done 2026-12-03 — **passed**; report in
  [`research/spike-s6-relations.md`](research/spike-s6-relations.md). Relations are simplified side
  by side in the adapter; Check from `equals` + `is_identity`; Factor radical/complex not yet.
- **Executor:** Claude.
- **Scope:** `spikes/s6-relations/`, `.docs/research/spike-s6-relations.md`.
- **Spec:** with the S1 converter, probe:
  1. Simplify each side of an equation separately, and keep the relation as typed: `38*42 = 1596`
     → `1596 = 1596`, not `true`.
  2. Zero test for Check: `simplify(lhs - rhs)` on about 30 identities and non-identities (trig,
     log, radicals, rationals). Record whether "not zero" can be told apart from "could not
     decide".
  3. Factor levels: rational, radical (`x^2 - 2`) and complex (`x^2 + 2`); trig expand and collect
     (`sin(2x)`, `sin(x+y)`); real branch (`(-8)^(1/3)`); partial fractions; solving `|3x+2| > 5`
     and `k x < 12` with and without `k > 0`.
- **Acceptance:** `just spike s6-relations` prints the probe table.
- **Pass:** items 1–2 work, or work with a documented workaround in `acas-symplex`. Item 3 only
  decides which options the forms offer (ADR 0019).
- **Commits:** `spike: symplex relations and option probes`, `docs: record spike s6 results`.

### Gate G0 — re-plan
- **Executor:** Claude with the owner.
- **Scope:** `.docs/`.
- **Spec:** update ADRs (0011 status, 0016 renderer, 0017 egui version/keyboard), resolve the open
  questions in `input-syntax.md` §10 and `interaction.md` §7, then detail Phases 2–9 to step level.
- **Acceptance:** owner approves the revised plan.
- **Commits:** `docs: re-plan after phase 0 spikes`.

**Parallelism:** Phase 1 steps P1.2–P1.10 (lexer, parser, canonical and LaTeX printers) can start
while the spikes run. **P1.1 (the `Head` set and number representation) should wait for S1**, and
**P1.11 (MathML) for S3** (both done), because those results may change them. Input-syntax questions Q6–Q8 (decided 2026-12-02) had to be
answered before P1.2/P1.6.

---

## Phase 1 — `acas-expr`: AST, lexer, parser, printers (detailed)

Spec sources: [`input-syntax.md`](input-syntax.md), [`architecture.md`](architecture.md) §4.1.
Common to all Phase 1 steps:

- **Executor:** Claude (tests) → vibe (implementation) → optional vibe `simplify` pass, unless noted.
- **Acceptance:** `just test acas-expr` and `just lint`.
- Test files live in `crates/acas-expr/tests/`; table rows from input-syntax.md become test cases
  one-to-one (test names carry the rule id, e.g. `m1_number_then_name`).

### P1.1 AST types, normal form and `Path`
- **Status:** done (2026-12-02): `ast.rs`, `normal.rs`, `path.rs`; 52 tests.
- **Executor:** Claude (types + tests) → vibe (`is_normal_form`, `Path` operations).
- **Scope:** `crates/acas-expr/{Cargo.toml,src/lib.rs,src/ast.rs,src/normal.rs,src/path.rs}`,
  `tests/{normal_form,path}.rs`. Dependencies: `num-bigint`, `num-rational`, `num-traits`,
  `thiserror`.
- **Spec:** `Expr`, `Decimal`, `Name`, `Head`, `Path` and the six normal-form rules exactly as in
  architecture §4.1 (decided 2026-12-02; paste them into the vibe spec), plus small constructors for
  tests (`int`, `sym`, `add`, `neg`, …). vibe implements `is_normal_form(&Expr) -> bool`,
  `Expr::get(&Path) -> Option<&Expr>`, `Expr::replace_at(&Path, Expr) -> Result<Expr, PathError>`,
  `Path::parent()`, `Path::child(i)`, `next_sibling/prev_sibling(&Expr)`, `first_child(&Expr)`.
- **Commits:** `feat(expr): define expression tree types`, `test(expr): specify normal form`,
  `feat(expr): check normal form`, `test(expr): specify path navigation`,
  `feat(expr): implement path navigation and replacement`.

### P1.2 Lexer
- **Status:** done (2026-12-02): `lexer.rs`, 26 tests.
- **Scope:** `src/lexer.rs`, `tests/lexer.rs`.
- **Spec:** rules L1–L5 (+ Q1, Q8 decisions): tokens with byte spans; numbers; names (Unicode Greek);
  operators incl. Unicode synonyms; `#n`; a "preceded by whitespace" flag on each token (needed for
  implicit multiplication and tight mode).
- **Commits:** `test(expr): specify lexer tokens and spans`, `feat(expr): implement lexer`.

### P1.3 Parser core (explicit operators only)
- **Status:** done (2026-12-02): recursive descent in `parser.rs` (not Pratt), 30 tests.
- **Scope:** `src/parser.rs`, `tests/parse_explicit.rs`.
- **Spec:** precedence levels 1–8 of input-syntax §6 using explicit `*` only; rules P1–P2; word mode;
  no implicit multiplication yet; parser emits normal form (C3).
- **Commits:** `test(expr): specify operator precedence`,
  `feat(expr): pratt parser for explicit operators`.

### P1.4 Implicit multiplication (normal mode)
- **Status:** done (2026-12-02): 16 tests.
- **Scope:** `src/parser.rs`, `tests/parse_implicit.rs`.
- **Spec:** M1–M3; tables in §4 and §6 (column `normal`).
- **Commits:** `test(expr): specify implicit multiplication`,
  `feat(expr): parse implicit multiplication`.

### P1.5 Tight mode
- **Status:** done (2026-12-02): 16 tests.
- **Scope:** `src/parser.rs`, `tests/parse_tight.rs`.
- **Spec:** level 4b with option (a) (space counts as implicit); P3; §6 table column `tight`.
- **Commits:** `test(expr): specify tight implicit multiplication`,
  `feat(expr): tight precedence mode`.

### P1.6 Character mode and known names
- **Status:** done (2026-12-02): `names.rs` (F5 tables, `UserNames` in `ParseContext` instead of a `KnownNames` trait), 22 tests. N7 moved to P1.7.
- **Scope:** `src/names.rs` (new: `KnownNames` trait, built-in tables), `src/parser.rs`,
  `tests/parse_character_mode.rs`.
- **Spec:** N2–N6 (+ Q6 decision); §3 table.
- **Commits:** `test(expr): specify character-mode name splitting`,
  `feat(expr): character input mode`.

### P1.7 Functions, definitions, relations, vectors, references
- **Status:** done (2026-12-02): functions (26 tests), definitions (15), vectors and matrices (11),
  entry references (7). Entries reach the parser as an owned `Entries` map in `ParseContext`, not
  a callback (a callback would break the context's derived `Default`/`Clone`).
- **Scope:** `src/parser.rs`, `tests/parse_{functions,definitions,relations,vectors,references}.rs`.
- **Spec:** F1–F5, S1–S4 (entry references resolved through a callback in `ParseContext`), and
  N7 (left side of `:=` read in word mode). Open: `gamma(` is the function, `gamma` alone the
  variable γ (P); whether a typed `α` is the same variable as `alpha` (P: store `alpha`).
- **Commits:** one test + one feat commit per feature (five pairs).

### P1.7b Relations as operands; trailing `=` (ADR 0018)
- **Status:** done (2026-12-03): equation arithmetic (22 tests; since P1.12 applied node by node
  through `relation::distribute_node`) and `parse_input` → `Input::Expr` / `Input::Guess` for a
  trailing `=` (8 tests). Relation errors spanned the whole input until E4 (P1.12).
- **Scope:** `src/parser.rs`, `src/relation.rs`,
  `tests/parse_relations_arith.rs`.
- **Spec:** input-syntax.md R1–R4 and the R2 table; F2, F2a, F2b (function without parentheses)
  belong to P1.7.
- **Commits:** `test(expr): specify equation arithmetic`, `feat(expr): apply arithmetic to both
  sides of a relation`, `test(expr): specify trailing equals`, `feat(expr): parse trailing equals`.

### P1.8 Errors and hints
- **Status:** done (2026-12-03): `Hint` data on `ParseError` (E2) and the nesting limit
  `MAX_DEPTH = 100` (E3), 19 tests. Follow-ups for P1.12: character-mode splitting is slow on very
  long words (5000 letters ≈ 7 s), and `postfix` counts its `!` levels by hand.
- **Scope:** `src/error.rs`, `src/parser.rs`, `tests/parse_errors.rs`.
- **Spec:** E1–E2; `ParseError { span, kind, hint }`.
- **Commits:** `test(expr): specify parse errors and hints`, `feat(expr): parse error hints`.

### P1.9 Canonical printer + round-trip property
- **Status:** done (2026-12-03): `print_canonical` / `parse_canonical` (C5 layout, C6 for
  `Rational`, `Opaque` and engine functions), 14 tests with 10,000 round-trip cases; `serde` feature
  (7 tests). Also F4a one-sided limits. `just test`, `lint` and `check` now use `--all-features`.
- **Executor:** Claude (proptest generator of normal-form trees + tests) → vibe (printer).
- **Scope:** `src/print/canonical.rs`, `tests/canonical.rs`; dev-dependency `proptest`.
- **Spec:** C1–C4; `print_canonical(&Expr) -> String`, `parse_canonical(&str) -> Result<Expr, _>`;
  optional `serde` feature serializing `Expr` via canonical text.
- **Acceptance:** as above; the property test runs ≥ 10,000 cases.
- **Commits:** `test(expr): round-trip property for canonical form`, `feat(expr): canonical printer`,
  `feat(expr): serde support via canonical text`.

### P1.10 LaTeX printer
- **Status:** done (2026-12-03): `print_latex`, rules T1–T11 decided in rendering.md §3a, 18 inline
  snapshot tests.
- **Scope:** `src/print/latex.rs`, `tests/latex.rs` + `insta` snapshots.
- **Spec:** export-quality LaTeX, rules T1–T11 in [`rendering.md`](rendering.md) §3a;
  `print_latex(&Expr) -> String`.
- **Commits:** `test(expr): latex snapshots`, `feat(expr): latex printer`.

### P1.11 MathML printer with highlight
- **Status:** done (2026-12-03): `print_mathml` and `MathTheme`, rules ML1–ML13 in rendering.md §3,
  28 tests (inline snapshots, highlight placement, a 1,000-case property test over every path),
  plus a refactor commit. ML8's unparenthesised exponent was confirmed by the owner from Derive, and the
  LaTeX printer now matches it (`x^{a + 1}`, T7). Follow-up for Phase 2: an `acas-render`
  test that feeds `print_mathml` output through formulary.
- **Executor:** Claude (shared generator + tests) → vibe (printer) → optional vibe `simplify`.
- **Scope:** `src/print/mathml.rs`, `src/print/mod.rs`, `src/lib.rs`, `tests/mathml.rs` + inline
  snapshots, `tests/common/mod.rs` (the normal-form generator moves there from
  `tests/canonical.rs`); dev-dependency `roxmltree` (already in the tree through formulary).
- **Spec:** rules ML1–ML13 in [`rendering.md`](rendering.md) §3;
  `print_mathml(&Expr, Option<&Path>, &MathTheme) -> String`. Property test: for every path of a
  generated tree the output is well-formed XML, removing the `mathbackground` attributes gives the
  unselected output byte for byte, and the attribute occurs once (except ML2's split nodes).
  The wrapped negative term and limit direction were checked in spike S3 (identical layout).
- **Commits:** `test(expr): share the normal-form generator`, `test(expr): mathml snapshots`,
  `feat(expr): mathml printer with selection highlight`, `refactor(expr): share element and
  token helpers in the mathml printer`.

### P1.12 Simplification pass (owner, 2026-12-02)
- **Status:** done (2026-12-03): four refactor commits (relation distribution; lexer, normal-form
  check and paths; shared printer precedence levels; parser and character-mode splitting, a
  5000-letter word now 0.12 s instead of 7 s). The relation-error spans became rule E4 (owner) with
  its own test and feat commits.
- **Executor:** vibe `skill="simplify"` (or `simplify-fanout` for the parser) → Claude reviews.
- **Scope:** `crates/acas-expr/src/`.
- **Spec:** review all of `acas-expr` for reuse, simplification and clarity without changing
  behaviour; tests unchanged. Known items from earlier steps:
  - `parser.rs`: character-mode splitting and the `tight` flag are computed twice; `postfix`
    counts its `!` levels by hand; splitting is quadratic (a 5000-letter word takes ≈ 7 s).
  - `relation.rs`: relation detection repeated in the `Add` and `Mul` branches; clones in the
    `Div` and `Pow` branches.
  - `latex.rs`: deciding whether content is tall prints it to a string first.
  - `names.rs`: the doc comment of `builtin_accepts` still says one-sided `lim` is not typeable.
  - Not a simplification, decided separately as E4: relation errors (R2–R4) spanned the whole
    input.
- **Follow-up (owner, 2026-12-03):** a Claude `/simplify` review of `src/` and `tests/` after the
  vibe pass gave four more commits (one relation-head check, shared parser helpers, a clone fewer
  in `replace_at`, shared test helpers in `tests/common/`). Output for 3,331 inputs stayed
  byte-identical. Left for a later cleanup, as design changes:
  - LaTeX printer: a writer struct carrying `in_exp`, and tallness / leading digit decided from
    the tree instead of the printed text;
  - one table for the calculus functions (keyword, head, argument counts, `diff` default order);
  - one private policy for the canonical context instead of the `canonical` flag tested in
    several places;
  - Greek letters converted to their names once, when tokens are prepared;
  - `parse_input` without lexing the input twice.
- **Known risk:** the 100-level nesting tests (E3) need just under the 2 MiB stack of a debug
  test thread. Any extra stack frame per grammar level overflows it (seen with a `spanned(|p| …)`
  helper). Before adding grammar levels: shrink the frames, or parse on a thread with a larger
  stack.
- **Acceptance:** `just ci`. Phase 1 is not finished before this step.
- **Commits:** `refactor(expr): …` (one per coherent change).

---

## Phase 2 — Walking skeleton (milestone M1 "first light")

Thin vertical slice to retire integration risk early: type an expression, press Enter, see it
typeset; press `S`, see the simplified result.

- `acas-session`: minimal `Session` (entries with ids, append).
- `acas-engine`: `Engine` trait, `EngineRequest/Response` (Simplify only), `FakeEngine`, synchronous
  runner first.
- `acas-symplex`: converter for the S1 corpus subset; Simplify.
- `acas-render`: chosen renderer → `DisplayList`; a test lays out `print_mathml` output (P1.11)
  with formulary, including selections.
- `acas-app`: window, entry list, author line + live preview, `S` key hard-wired (temporary).
- Owner: screenshot check.

## Phase 3 — Session model (full)
Entries/kinds/provenance, definitions environment, settings, undo/redo, JSON save/load + migrations,
fixtures.

## Phase 4 — Engine (full)
Child-process worker runner with time limits/cancel/kill and respawn (ADR 0011, S2 pattern; canonical
text on the wire); all v1 operations one per commit, each with golden tests, including
per-side Simplify of relations and Check (ADR 0018, per S6) and the command options that S6 found
supported (ADR 0019); definitions applied
(user functions expanded in our AST, S1 §5); presentation pass on results (S1 §6); capability table.

## Phase 5 — Commands and keys
Command registry with metadata; `AppState`, `Action`, `Effect`, `update()`; key state machine (modes,
prefixes, which-key data); TOML key map merge; replace the hard-wired keys from Phase 2.

## Phase 6 — App UX
Select mode with highlight; forms for command arguments (Enter-only completion, `Ctrl+Enter` = run
and simplify, F3/F4 into fields, option fields; interaction.md §5); provenance in the status bar; menus (keyboard-operable per S5); command
palette; which-key popup; status bar; computing indicator + `Esc` cancel; error display.

## Phase 7 — Plotting
`acas-plot` evaluator + samplers (TDD with the test functions in plotting.md §4); plot pane with
`egui_plot`; plot mode keys; options form; plots saved in sessions.

## Phase 8 — Persistence UX and preferences
Open/save/recent files, atomic writes, preferences TOML + form, export LaTeX/SVG/PNG, clipboard.

## Phase 9 — Polish and release 0.1.0 (milestone M3)
Help (`F1`, `?`, syntax reference), themes, Windows packaging (installer or zip; tool TBD), README,
screenshots, tag `v0.1.0`.

Milestones: **M0** spikes done (G0) · **M1** first light (Phase 2) · **M2** v1 feature-complete
(Phase 8) · **M3** release 0.1.0.
