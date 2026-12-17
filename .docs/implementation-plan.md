# AkinoCAS — Implementation plan

> Phases 0–5 are done (M1 on 2026-12-04). Re-planned at gate G0 (2026-12-03; decisions in ADR
> 0021): Phases 2–3 were detailed to step level, and Phases 4–9 named, each detailed at a
> mini-gate before the phase starts. Approved by the owner on 2026-12-03. Phase 4 was detailed at
> its mini-gate on 2026-12-04 (ADR 0024), Phase 5 at its mini-gate on 2026-12-05 (ADR 0026), and
> Phase 6 at its mini-gate on 2026-12-06 (ADR 0027), Phase 7 at its mini-gate on 2026-12-07
> (ADR 0028), and Phase 8 at its mini-gate on 2026-12-07 (ADR 0029). Phase 8 was done on
> 2026-12-07 (milestone M2). The code-review fixes (ADR 0030) were done on 2026-12-08. Phase 9 was detailed at its
> mini-gate on 2026-12-08 (ADR 0031). Phase 10 (LLM access: the MCP server and `--eval`) was
> decided on 2026-12-10 (ADR 0038); the step plan below was approved by the owner on 2026-12-10
> and is implemented on branch `phase-10-mcp`.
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
- **Status:** done 2026-12-03: decisions in ADR 0021; Phases 2–9 re-planned below and approved by
  the owner.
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

## Common to Phases 2–3

- **Executor:** Claude (tests) → vibe (implementation) → optional vibe `simplify`, unless noted.
- **Acceptance:** `just test <crate>` and `just lint`; **plus `just deny`** in every step that adds a
  dependency. Pins taken from the spikes: `symplex =0.60.1`, `formulary =0.3.0`, `skrifa =0.49.0`,
  `tiny-skia 0.11`, `eframe =0.38.0`, `egui_kittest =0.38.0` (dev).
- New crates use `[lints] workspace = true` (`missing_docs` warns, `unsafe_code` is forbidden). Every
  vibe spec says: **document every `pub` item**; no `unwrap()`/`expect()` outside tests; errors via
  `thiserror`.
- Tests live in `crates/<crate>/tests/`. **`acas-app` is a library plus a thin `main.rs`** (as in
  `spikes/s5-egui-keys`), so integration tests can import it. App steps are tested headless with
  `egui_kittest` (the S5 pattern). The **owner** checks screenshots only at the marked steps.
- Spike code is **a guide, not a port**. The spikes used their own AST (`spikes/s1-symplex/src/ast.rs`
  has `Sub` and `Decimal(String)`); the new code is written against `acas-expr`.
- **Parallelism:** P2.1, P2.2 and P2.6 have disjoint scopes and can run as parallel vibe jobs after
  their test commits.

---

## Phase 2: walking skeleton (milestone M1 "first light")

Goal: type an expression, press Enter and see it typeset; press `S` and see the simplified result
as a new entry. Engine calls are synchronous in Phase 2. The worker process comes in Phase 4.

### P2.1 `acas-session`: minimal session
- **Status:** done (2026-12-03): `session.rs`, 10 tests (`28c6cd9`, `aa0a550`); the simplify pass
  found nothing to change.
- **Scope:** `crates/acas-session/{Cargo.toml,src/lib.rs,src/session.rs}`, `tests/session.rs`.
  Depends on `acas-expr`.
- **Spec:**
  - `EntryId(u64)`;
  - `Provenance::{Authored, Command { command: String, inputs: Vec<EntryId>, selection: Option<Path> }}`;
  - `Entry { id, expr: Expr, input: Option<String>, provenance }`;
  - `Session::new()`, `append(expr, input, provenance) -> EntryId`, `entries()`, `get(EntryId)`,
    `by_position(n)` (1-based), `position_of(EntryId)`;
  - `parse_entries() -> acas_expr::parser::Entries`, so that `#n` works on the author line.

  Ids never repeat, and positions are 1-based (ADR 0021 §4).
- **Commits:** `test(session): specify minimal session`, `feat(session): minimal session`.

### P2.2 `acas-engine`: Simplify only
- **Status:** done (2026-12-03): 15 tests (`f83ff37`, `e3aa2e7`); the simplify pass found nothing
  to change.
- **Scope:** `crates/acas-engine/{Cargo.toml,src/{lib,request,engine,fake,runner}.rs}`,
  `tests/{request,fake,runner}.rs`. Depends on `acas-expr` (feature `serde`) and `serde`.
- **Spec:**
  - `EngineOp::Simplify(Expr)`, `EngineRequest { op, time_limit_ms }`,
    `EngineResponse = Result<Vec<Expr>, EngineError>`;
  - `EngineError { Unsupported, Timeout, Cancelled, Math, Internal }`;
  - `trait Engine: Send { fn run(&mut self, req: &EngineRequest) -> EngineResponse }`;
  - `FakeEngine` (scripted responses, records requests);
  - `SyncRunner` (in-process; used by tests and Phase 2). It **cannot enforce `time_limit_ms`**;
    Phase 4's `ProcessRunner` does;
  - the request and response serialize with serde (canonical text inside, architecture §4.3).

  Deliberately smaller than architecture §4.3: Phase 4 adds `CancelToken`, `capabilities()`, `env`
  (definitions) and `settings`, and changes the trait signature then.
- **Commits:** `test(engine): specify requests and fake engine`, `feat(engine): engine trait, fake and sync runner`.

### P2.3 `acas-symplex`: AST → symplex tree
- **Status:** done (2026-12-04): 32 tests (`3ae58c0`, `e6f3847`, refactor `04bfcdf`); a derivative
  order must fit in `u32`. Owner decision (2026-12-04): `Vector` and `Matrix` →
  `ConvertError::Unsupported` for now; matrices are a separate symplex type and arrive with the
  matrix commands in Phase 4. `ConvertError` also has `Malformed` (wrong arity).
- **Scope:** `crates/acas-symplex/{Cargo.toml,src/{lib,to_tree}.rs}`, `tests/to_tree.rs`.
  Adds `symplex =0.60.1`.
- **Spec:**
  - `to_tree(&Expr) -> Result<symplex::tree::ExprTree, ConvertError>` for the S1 corpus subset:
    arithmetic, powers, functions, relations (`Lt`/`Le` as `Gt`/`Ge` with sides swapped), vectors
    and calculus nodes;
  - typed decimals become exact rationals;
  - `Define`, `Opaque` and one-sided `Limit` → `ConvertError::Unsupported`.

  Guide: `spikes/s1-symplex/src/convert.rs::to_tree` and research/spike-s1-symplex.md §1–§3.
  Convert only when a command runs (S1 §6).
- **Commits:** `test(symplex): specify ast to symplex conversion`, `feat(symplex): convert ast to symplex`.

### P2.4 `acas-symplex`: symplex tree → AST
- **Status:** done (2026-12-04): 23 tests (`9b23a35`, `e6bcd82`). Structural only (no rewriting);
  symplex functions we have no name for keep the variant name (`Si`, `LambertW`, `RootOf`) and
  every argument; other variants become `Opaque(variant)` with their children.
- **Scope:** `crates/acas-symplex/src/from_tree.rs`, `tests/from_tree.rs`.
- **Spec:**
  - `from_tree(&ExprTree) -> Result<Expr, ConvertError>`;
  - `Builtin(name)` keeps any number of arguments and never drops a child (`erf`, `Si`, `RootOf`,
    `Gamma`, `LambertW`; S1 L111);
  - unknown nodes become `Opaque`.
- **Commits:** `test(symplex): specify symplex to ast conversion`, `feat(symplex): convert symplex to ast`.

### P2.5 `acas-symplex`: Simplify and a minimal presentation pass
- **Status:** done (2026-12-04), split in two TDD steps:
  - P2.5a presentation pass: 16 tests (`8ed4918`, `4c254b4`, refactor `edab2d4`). Owner decision
    (2026-12-04): the plan's three rules **plus** a negative leading coefficient as a negation
    (`(−2)·x` → `−(2x)`) and negative powers as division (`a·b⁻¹` → `a/b`, `x^(−1/2)` → `1/sqrt(x)`).
    Folding nested derivatives and term order stay for Phase 4.
  - P2.5b `SymplexEngine`: 11 tests (`83bf948`, `a59b753`, refactor `6934943`), with 38 golden
    results in `tests/fixtures/simplify.txt` produced by symplex and checked by hand. Term order is
    symplex's (`1 + x^2 + 2*x`); `sqrt(x)^2` → `x` assumes x ≥ 0 (symplex's choice). A fresh
    `Context` per request; `From<ConvertError> for EngineError`.
- **Scope:** `crates/acas-symplex/src/{engine,present}.rs`, `tests/{simplify,present}.rs`,
  `tests/fixtures/corpus.txt` (the S1 corpus subset).
- **Spec:**
  - `SymplexEngine: Engine` handles `Simplify`;
  - a relation is simplified side by side and keeps its typed head (S6 §1);
  - a presentation pass undoes `a + (−1)·b`, `^(1/2)` → `sqrt` and `exp(x)` → `e^x` (S1 §6);
  - golden tests on the corpus.
- **Commits:** `test(symplex): specify simplify golden results`, `feat(symplex): simplify with presentation pass`.

### P2.6 `acas-render`: fonts and MathML → display list
- **Status:** done (2026-12-04): fonts bundled (`15c1386`), 18 tests (`63b60e1`, `ce4d9e5`); the
  simplify pass found nothing to change. `render` returns `Result<DisplayList, RenderError>` and
  `MathFont` has a `file` field (for the licence tests). Follow-up for P2.7: `render` loads the
  formulary font on every call; keep a loaded font in the app.
- **Scope:** `crates/acas-render/{Cargo.toml,src/{lib,font,layout}.rs}`, `tests/{fonts,layout}.rs`,
  `crates/acas-render/assets/fonts/`. Adds `formulary =0.3.0`.
- **Spec:**
  - the fonts are copied from `spikes/s3-render/fonts/` **with their licence files and `LICENSES.md`**:
    STIX Two Math (default), Latin Modern Math, New Computer Modern Math;
  - `acas-render` embeds them (`include_bytes!`) and exposes `MathFont { name, bytes }`, which is
    the only source of font bytes, including for `acas-app`'s rasteriser;
  - `render(expr, selection, font, size) -> DisplayList` via `print_mathml` and formulary;
  - `DisplayItem::{Glyph, Rule, Background}` as in `spikes/s3-render/src/layout.rs`;
  - tests:
    - `tests/fonts.rs`: every bundled font has its licence file named in `LICENSES.md`, which
      cargo-deny cannot check;
    - layout: sizes are positive, a selection produces one `Background` covering its glyphs, and
      every glyph id exists in the font.

  Rasterising and the atlas belong to `acas-app` (ADR 0016).
- **Commits:** `chore(render): bundle math fonts with licences`, `test(render): specify fonts and layout`,
  `feat(render): lay out formulas with formulary`.

### P2.7 `acas-app`: window and display-list painter
- **Status:** done (2026-12-04), after a step 0 in `acas-render`: `LoadedFont` loads the math
  font once and `render` takes it (`bc03680`, `114cfd2`). Split in two TDD steps:
  - P2.7a raster + atlas, egui-free: `rasterize`, `mask_rect`/`snap_rect` and `GlyphAtlas`
    (square pages, shelf packing, 1-texel padding, a bigger page for an oversized glyph, dirty
    rects) (`85231a1`, `1d38611`, refactor `5fbaab1`).
  - P2.7b painter + window: one NEAREST texture per atlas page updated with `set_partial`, DX12 on
    Windows (`4d5654e`, `8202cdd`, refactor `a21d173`). `just deny` rejected egui's default fonts
    (Ubuntu Font Licence), so the app bundles Noto Sans / Noto Sans Mono with STIX Two Math as
    the fallback for the UI arrows (ADR 0022, `cb7ebce`).
- **Scope:** `crates/acas-app/{Cargo.toml,src/{lib,main,paint,atlas}.rs}`, `tests/paint.rs`. Adds
  `eframe`, `skrifa` and `tiny-skia`; `egui_kittest` (dev).
- **Spec:**
  - glyph raster at physical pixel size (skrifa + tiny-skia);
  - a glyph atlas keyed by (font, glyph, pixel size), drawn 1:1 on a snapped origin (ADR 0016 §3);
  - force DX12 on Windows (S5 #10);
  - app fonts cover the UI arrows (S5 #11);
  - kittest: a formula paints without panic, and the atlas reuses glyphs.
- **Commits:** `test(app): specify display-list painting`, `feat(app): window and glyph-atlas painter`.

### P2.8 `acas-app`: entry list and author line
- **Status:** done (2026-12-04), split in two TDD steps:
  - P2.8a key layer (`keys.rs`, 22 tests): exact chords, `Text` swallowing across frames, repeats
    run only navigation, modes Home/Author (`5a6ba18`, `f79e312`, refactor `a3e0c85`). Temporary
    until `acas-keys` (P5.3).
  - P2.8b author line + entry list (14 tests): `A` starts authoring, Enter appends, Esc cancels,
    ↑/↓/Home/End move the highlight, the list scrolls only when the highlight changes
    (`e1d781f`, `af14bf6`, refactor `56ca7bd`).
- **Scope:** `crates/acas-app/src/{app,entries,author}.rs`, `tests/author.rs`.
- **Spec:**
  - the entry list shows `#n: <typeset>`, and ↑/↓ move the highlight;
  - the author line has a live typeset preview, or the parse error with its hint;
  - Enter appends an entry (canonical text plus the input kept, C1/C4), with `#n` references;
  - key handling follows S5 workarounds:
    - #1–#4: exact modifiers, a swallowed `Text` event, logical letters, the AltGr guard;
    - #7: re-request focus on the author line until it holds;
    - #9: no key repeat for commands;
  - kittest: type, Enter, the entry appears; ↑/↓ moves the highlight.
- **Commits:** `test(app): specify author line and entry list`, `feat(app): author line and entry list`.

### P2.9 `S` hard-wired to Simplify
- **Status:** done (2026-12-04) → **M1 reached.** `AkinoApp<E: Engine = SymplexEngine>`; the status
  line shows the highlighted entry's origin (`typed`, `Simplify(#n)`) or an engine error until the
  next key command (8 tests; `2fa0186`, `346c1c8`, refactor `2b15468`). After the owner's first
  screenshot: readable ink on the highlighted row and `#n:` labels on the formula's baseline
  (`fe6950c`, `89b5ef4`, refactor `01bf807`). Windows CI then overflowed the stack in
  `acas-expr`'s E3 test (debug frames are > 20 KiB per level there): the Windows executable gets
  an 8 MiB main-thread stack and test threads get 8 MiB via `.cargo/config.toml`
  (`1006008`, `239fb95`).
  - **Owner check (2026-12-04):** `just ci` green on Linux and on the Windows VM at `239fb95`;
    screenshots on Linux and Windows (DX12) at 100 %, and Windows at 125 % and 150 % display
    scale: sharp glyphs and rules, labels on the baseline. 200 % not shown.
  - **Open for Phase 4:** term order comes from symplex (`2 + x² − x`, `43 + x³ + …`); Derive
    prints descending powers (`x² − x + 2`). Belongs to the full presentation pass.
- **Executor:** Claude (tests) → vibe, then the owner.
- **Scope:** `crates/acas-app/src/app.rs`, `tests/simplify_key.rs`.
- **Spec:**
  - `S` in the entry list runs `SyncRunner` + `SymplexEngine` on the highlighted entry;
  - the result is appended with `Provenance::Command`, the status line shows `Simplify(#n)`, and the
    new entry is highlighted;
  - temporary code, to be replaced in Phase 5;
  - kittest with `FakeEngine`.
- **Owner check:** screenshots on Linux and Windows, including HiDPI with a scale above 1 (still
  Unverified since S3).
- **Acceptance:** `just ci` on Linux and on the Windows VM, plus the owner's screenshots → **M1**.
- **Commits:** `test(app): specify simplify key`, `feat(app): hard-wired simplify`.

---

## Phase 3: session model (full)

Detailed again on 2026-12-04, after P3.0, to fix gaps found against the code: a `Comment` entry
changes `Entry`, which `acas-app` reads; provenance needs the settings first; the `Arc` storage is
chosen once; the round trip follows C6 (ADR 0023).

- **Executor (every step):** Claude (tests) → vibe (implementation) → vibe `simplify`.
- **Commits (every step):** `test(<crate>): specify …`, then `feat(<crate>): …`, then optionally
  `refactor(<crate>): …`.
- **Acceptance:** `just test <crate>` for each crate the step touches, plus `just lint`.
- Steps are in `crates/acas-session/` unless the scope says otherwise.
- **(P)** marks a detail Claude proposes and the owner confirms in the step's test commit.

### P3.0 Design: keeping nested groups in the session file (owner decision)
- **Status:** done (2026-12-04), ADR 0023 (`9237f9a`):
  - in canonical text, a parenthesised group with the same head as its parent (`Add` or `Mul`)
    stays nested, and typed input still flattens (input-syntax C7);
  - the canonical printer parenthesises every such group, the first factor of a product included;
  - the round trip is exact for normal form plus nested groups, and modulo C6 for engine-only
    nodes.

### P3.0b `acas-expr`: canonical text keeps nested groups
- **Status:** done (2026-12-04): 10 new tests (`3e5366b`, `29b9617`, refactor `127bf50`). The
  parser keeps a group only when the operand's tokens are exactly one balanced `( … )` pair, so
  `((b + c))` is one group and `(a)*(b)` is not. The printers share `factor_level`. The proptest
  generator's `grouped()` nests about half of its sums and products.
- **Scope:** `crates/acas-expr/src/{parser.rs,print/}`, `crates/acas-expr/tests/canonical.rs`, and the
  proptest generator in `crates/acas-expr/tests/common/`.
- **Spec (C7):**
  - `parse_canonical("2 + 3 + (x + 1)")` is `Add[2, 3, Add[x, 1]]`, and `parse_canonical("(a*b)*c")`
    is `Mul[Mul[a, b], c]`;
  - `parse` (typed input) still flattens both;
  - `print_canonical(Mul[Mul[a, b], c])` is `(a*b)*c`; a nested sum already prints its
    parentheses;
  - LaTeX and MathML show the same grouping;
  - the C3 proptest generator adds same-head groups.
- **Acceptance:** `just test acas-expr`.
- **Commits:** `test(expr): specify nested groups in canonical text`, `feat(expr): keep nested groups in canonical text`.

### P3.1 Session settings
- **Status:** done (2026-12-04): 6 tests (`45fee50`, `2e350c3`; written by Claude, too small for
  vibe). `input_mode` and `implicit_mul` reuse `acas-expr`'s enums; `assumptions` is
  `Vec<String>` (raw text, parsed by the engine's `Assumption::parse`, P4.1a, and used from P4.8).
- **Scope:** `src/settings.rs`, `src/session.rs`, `tests/settings.rs`.
- **Spec (document-model §3):**
  - `SessionSettings { input_mode, implicit_mul, domain, angle_unit, assumptions }`;
  - defaults: character mode, normal precedence, real domain, radians (ADR 0021 §11);
  - `assumptions` is a list, empty by default, with no behaviour until P4.8 (P);
  - `Session::settings()` and `Session::set_settings(..)`.
- **Commits:** `test(session): specify session settings`, `feat(session): session settings`.

### P3.2 Entry kinds and full provenance
- **Status:** done (2026-12-04): 18 tests (`a0662e9`, `5461a5a`, refactor `317e8fb`). Module split:
  `entry.rs`, `provenance.rs`. `origin_text(id, name)` takes the command-name lookup from the
  caller (the registry arrives in Phase 5); only the first input is primed; a comment reads
  `typed`, and `#n` on a comment is an unknown entry. `S` on a comment does nothing. A comment
  row has not been seen on screen yet (no way to type one until editing commands exist).
- **Scope:** `src/{entry,provenance,session}.rs`, `tests/{entry,provenance}.rs`. It also touches
  `crates/acas-app/src/{entries,status,author,app}.rs` and their tests, which read `Entry`.
- **Spec:**
  - `Entry { id, body, input, provenance }`, with `Body::{Expr(Expr), Comment(String)}` (P);
  - `Entry::kind()` returns `EntryKind::{Expression, Equation, Definition, Comment}`:
    - `Comment` comes from the body (it is set explicitly and holds text, not an `Expr`);
    - the other kinds come from the expression's head;
  - entries are stored as `Vec<Arc<Entry>>` from this step on, so that P3.6 snapshots are cheap,
    and `entries()` returns `&[Arc<Entry>]`;
  - `Provenance::Command` gains:
    - `args: BTreeMap<String, ArgValue>`, with `ArgValue::{Int(i64), Text(String), Expr(Expr)}`
      (P; command options, ADR 0019);
    - `settings: SessionSettings`, the settings used;
  - `Session::origin_text(id)` gives the status-line text (moved from `acas-app/src/status.rs`):
    - `typed`;
    - `Simplify(#n)`;
    - primes for a selection, `Simplify(#18')` (ADR 0021 §1);
    - `#?` for an input that no longer exists.
- **Acceptance:** `just test acas-session`, `just test acas-app`, `just lint`.
- **Commits:** `test(session): specify entry kinds and provenance`, `feat(session): entry kinds and provenance`.

### P3.3 Definitions environment
- **Status:** done (2026-12-04): 9 tests (`a8e136f`, `4706616`; written by Claude). `Definitions`
  maps a name to `Definition { id, target, value }` and keeps the parser's `UserNames`; an append
  records the new entry, and `Definitions::from_entries` rebuilds the map (for P3.5).
- **Scope:** `src/definitions.rs`, `src/session.rs`, `tests/definitions.rs`.
- **Spec (document-model §2.2):**
  - the later definition (higher position) wins;
  - deleting a definition entry removes the definition;
  - the parser's `UserNames` come from the definitions, cached in `Session` and rebuilt when the
    entries change.
- **Commits:** `test(session): specify definitions environment`, `feat(session): definitions environment`.

### P3.4 Parse context that borrows the session
- **Status:** done (2026-12-04): 8 new tests plus the existing parser tests adapted (`4041fa9`,
  `68119c1`, `63962df`). `EntryLookup { entry, entry_range }` is implemented by `Entries` and
  `Session`; `ParseContext::default()` borrows static empty names and entries. The vibe job hit
  its 30-minute limit after the `acas-expr` part, and Claude finished the session and app parts.
  The author line now follows the session's settings and definitions.
- **Scope:** `crates/acas-expr/src/parser.rs` (and its tests that build a `ParseContext`),
  `src/session.rs`, `tests/parse_context.rs`, `crates/acas-app/src/author.rs`.
- **Spec:**
  - `ParseContext<'a>` borrows `&'a UserNames` and reads the entries through a lookup trait,
    `fn entry(&self, n: usize) -> Option<&Expr>` (P);
  - `Entries` implements the trait (it stays for the tests), and so does `Session`;
  - `Session::parse_context()` builds a context from the settings, definitions and entries
    without copying any `Expr`;
  - `parse_entries` is removed;
  - this was the P6.9 item "the author preview copies every entry's `Expr`".
- **Acceptance:** `just test acas-expr`, `just test acas-session`, `just test acas-app`, `just lint`.
- **Commits:** `test(session): specify borrowing parse context`, `feat(session): borrowing parse context`.

### P3.5 Insert, delete, move and edit entries
- **Status:** done (2026-12-04): 19 tests (`8b200eb`, `d28efa3`, refactor `f400381`). Adds
  `thiserror`; `EditError::{NoSuchPosition, NoSuchEntry, NotAComment}` leaves the session
  unchanged. Inserts, deletes and moves rebuild the definitions; an append records the new entry
  directly.
- **Scope:** `src/session.rs`, `tests/editing.rs`.
- **Spec:**
  - `insert_at(n, ..)`, `delete(id)`, `move_to(id, n)`, `edit_comment(id, text)`;
  - expressions are snapshots, so only a comment's text can be edited (P);
  - positional `#n` with stable ids (ADR 0021 §4): ids are never reused, and provenance keeps
    ids;
  - a deleted input shows as `#?` (`origin_text`, P3.2).
- **Commits:** `test(session): specify entry editing`, `feat(session): insert, delete, move and edit entries`.

### P3.6 Undo and redo
- **Status:** done (2026-12-04): 13 tests (`7e194ba`, lint fix `a10ff42`, `eb1b68c`, refactor
  `0cfc081`). `Session` equality now compares only settings and entries (not the history or the
  id counter), so an undone session equals its earlier self. `replace_all` (for loading) keeps
  the id counter at the higher of the two sessions.
- **Scope:** `src/undo.rs`, `src/session.rs`, `tests/undo.rs`.
- **Spec (document-model §2.6):**
  - each snapshot holds `(Vec<Arc<Entry>>, SessionSettings)`;
  - the last issued id stays outside the snapshots, so undo never reissues an id;
  - every state change is undoable: append, insert, delete, edit, move, settings, and
    `replace_all` (used by load);
  - the stack is capped at 500 steps;
  - a new change clears the redo stack.
- **Commits:** `test(session): specify undo and redo`, `feat(session): undo and redo`.

### P3.7 JSON save and load
- **Status:** done (2026-12-04): 21 tests (`65b449c`, `f1f7f6d`, refactor `1a7f988`, key order
  `93eeebb`). `Session::to_json` / `from_json`, `FileError`, `migrate`; private serde mirror
  types (serde `remote` for the settings), so the public types carry no serde. Adds `serde` and
  `serde_json`. A loaded session's next id is above every id the file names, inputs included.
- **Scope:** `src/file.rs`, `tests/file.rs`, `tests/fixtures/`. Adds `serde`, `serde_json` and
  `acas-expr`'s `serde` feature.
- **Spec (document-model §4, `*.acas`, `format_version` 1):**
  - `kind` is written for readers and ignored on load (P3.2 derives it);
  - unknown fields are ignored;
  - a newer `format_version` is refused with a clear message;
  - a `migrate(value, from)` chain hook;
  - nested groups follow ADR 0023, with no extra field.
- **Acceptance:** `just test acas-session`, `just lint`, `just deny`.
- **Commits:** `test(session): specify session file`, `feat(session): save and load sessions`.

### P3.8 Golden fixtures and round-trip properties
- **Status:** done (2026-12-04): golden `tests/fixtures/v1-basic.acas` and 3 properties
  (`7186e0f`), checked with 5000 cases. They found that the writer sorted keys alphabetically
  (`93eeebb`). A negative-integer printing fix (`6c7ef9d`) was reverted by the Phase 3 review:
  engine numbers reach the session as `Neg(literal)` (`from_tree`), so literals stay ≥ 0 and the
  generator no longer makes `Int(-n)`. Uses `acas-expr`'s tree generator by path.
- **Executor:** Claude (tests only).
- **Scope:** `tests/{fixtures/,roundtrip.rs}`.
- **Spec:**
  - golden `.acas` files;
  - proptest, for trees in normal form and with nested groups: save → load equals the original;
  - for engine-only nodes (`Rational`, negative literals, `Opaque`, engine functions): save →
    load → save gives the same text (modulo C6, ADR 0023).
- **Commits:** `test(session): golden fixtures and round trip`.

---

## Phase 4: engine (full)

Detailed at the Phase 4 mini-gate on 2026-12-04. The owner's decisions are in
[ADR 0024](adr/0024-phase-4-engine-decisions.md):

- Solve gives one entry per solution;
- Factor raDical/Complex find their extension from the roots;
- the worker is `acas-app --engine-worker`;
- there is no memory cap in v1;
- the default time limit is 30 s;
- the option layout is Derive's.

Derive checks 1–4 are done (derive-reference §2b). Check 5 (degrees) is optional; P4.8 proposes a rule until then.

- **Executor (every step):** Claude (tests) → vibe (implementation) → vibe `simplify`, unless the
  step says otherwise. In a probe step, Claude writes a short exploratory test, records what it
  finds in `research/phase4-probes.md` (created by the first probe step, P4.5) and marks it
  **Unverified** until a test pins it.
- **Commits (every step):** `test(<crate>): specify …`, then `feat(<crate>): …`, then optionally
  `refactor(<crate>): …`.
- **Acceptance:** `just test <crate>` for each crate the step touches, plus `just lint`. Add
  `just deny` when the step adds a dependency.
- **Golden fixtures** follow P2.5b. symplex produces them, Claude checks them by hand, and each
  operation has its own file `crates/acas-symplex/tests/fixtures/<op>.txt` with lines
  `input ⟶ result`, both in canonical text.
- **Engine operations follow Derive (ADR 0020).** The calculus commands build an unevaluated node,
  and Simplify evaluates it (derive-reference §7, D20). Matrix operations are matrix arithmetic and
  functions that Simplify evaluates. Substitute is a tree substitution in `acas-expr` (ADR 0018
  item 5). So `EngineOp` has only Simplify, Expand, Factor, Approximate, Solve and Check.
- **Side by side:** Simplify, Expand, Factor and Approximate on a relation work on each side
  separately and keep the typed head (S6 §1).
- **One module per operation.** P4.1b creates `crates/acas-symplex/src/ops/` with a stub per
  operation, each returning `Unsupported`. It also creates `calculus` and `matrix` stubs that
  Simplify already calls. Each module holds its own capabilities. An operation step then touches
  only its module, test file and fixture.
- **Parallelism:** after P4.9, these groups have disjoint scopes and can run as parallel vibe
  jobs after their test commits. Steps inside a group run in order.
  - P4.10;
  - P4.11;
  - P4.12 → P4.13;
  - P4.14;
  - P4.15;
  - P4.16;
  - P4.17a → P4.17b → P4.17c → P4.18a → P4.18b, because 17b and 18a both edit `to_tree.rs`.
- **Depth (P):** the nesting limit stays at `acas-expr`'s `MAX_DEPTH` = 100 (E3) everywhere.
  - `MAX_DEPTH` counts parser nesting levels, not tree depth. So the worker's test is that the
    result's canonical text parses back with `parse_canonical`.
  - A result that fails that test is refused with `EngineError::TooLarge`, so the app and the
    session file never meet text they cannot parse.
  - This replaces the "about 1000" of S2 §6, which predates E3.
  - A job thread's large stack is still needed for symplex's own recursion.
- **(P)** marks a detail Claude proposes and the owner confirms in the step's test commit.

### P4.1a Engine option, settings and capability types (additive)
- **Scope:** `crates/acas-engine/src/{lib,options,env,settings,cancel,capabilities}.rs`,
  `tests/{options,settings,capabilities}.rs`; `crates/acas-expr/src/serde_impl.rs`,
  `tests/serde.rs`. Additive only.
- **Spec:**
  - Options (`options.rs`), all serde, with `Default` as marked:
    - `TrigMode::{Auto*, Collect, Expand}` and `LogMode::{Auto*, Collect, Expand}`;
    - `Branch::{Principal*, Real, Any}`;
    - `FactorAmount::{Trivial, Squarefree, Rational*, Radical, Complex}`;
    - `SimplifyOptions { trig, log, branch }`.
  - The settings (`settings.rs`), acas-engine's own serde types. `acas-session` does not depend
    on `acas-engine`, so the caller converts (`acas-app` now, `acas-commands` in Phase 5):
    - `EvalSettings { domain: Domain, angle_unit: AngleUnit, assumptions: Vec<Assumption> }`;
    - `Domain::{Real, Complex}` and `AngleUnit::{Radian, Degree}`;
    - `Assumption { var: Name, domain: VarDomain }`;
    - `VarDomain::{Real, Complex, Integer, Positive, Negative, NonNegative, NonPositive}` (P);
    - `Assumption::parse(&str) -> Result<Assumption, EngineError>`, which accepts `x > 0`,
      `x >= 0`, `x < 0`, `x <= 0`, `x real`, `x complex` and `x integer` (P).
  - The definitions (`env.rs`): `Env { defs: Vec<EnvDef> }` with
    `EnvDef { target: Expr, value: Expr }`, at most one per name (the session already applies
    "later wins").
  - `CancelToken` (`cancel.rs`) wraps `Arc<AtomicBool>` and has `new`, `cancel`, `is_cancelled`
    and `Clone`. It is not serialized.
  - Capabilities (`capabilities.rs`):
    - `Capability::{Op(OpKind), Trig(TrigMode), Log(LogMode), Branch(Branch), Factor(FactorAmount)}`;
    - `OpKind::{Simplify, Expand, Factor, Approximate, Solve, Check}`;
    - `Capabilities(BTreeSet<Capability>)` with `supports(&Capability) -> bool`;
    - `Capabilities::all()`.
  - `acas_expr::Name` gains serde behind the existing `serde` feature, as a plain string
    (`Assumption` here and `vars: Vec<Name>` in P4.1b need it).
  - Tests: serde round trips, defaults, and `Assumption::parse` accepting and refusing.
- **Acceptance:** `just test acas-engine`, `just lint`.
- **Commits:** `test(engine): specify engine options, settings and capabilities`,
  `feat(engine): engine options, settings and capabilities`.

### P4.1b Full request, response and trait
- **Scope:**
  - `crates/acas-engine/src/{request,engine,fake,runner}.rs` and `tests/{request,fake,runner}.rs`;
  - `crates/acas-symplex/src/{lib,engine}.rs`,
    `src/ops/{mod,simplify,expand,factor,approximate,solve,check,calculus,matrix}.rs` (stubs) and
    `tests/simplify.rs`;
  - `crates/acas-app/src/app.rs`, `tests/simplify_key.rs`.

  It ripples into `acas-symplex` and `acas-app`, as P3.2 did.
- **Spec:**
  - The operations:

    ```rust
    pub enum EngineOp {
        Simplify { expr: Expr, options: SimplifyOptions },
        Expand { expr: Expr, vars: Vec<Name> },              // empty = all (Derive)
        Factor { expr: Expr, amount: FactorAmount, vars: Vec<Name> },
        Approximate { expr: Expr, digits: u32 },
        Solve { expr: Expr, vars: Vec<Name> },              // Branch does not apply (§2b, check 4)
        Check(Expr),
    }
    ```

  - The request is `EngineRequest { op, env: Env, settings: EvalSettings, time_limit_ms: u64 }`.
  - The response:
    - `EngineOutput { results: Vec<Expr>, note: Option<String> }`;
    - `EngineResponse = Result<EngineOutput, EngineError>`;
    - `note` is status-line text, such as Check's reason or Solve's "No solutions found" (P).
  - `EngineError` gains `TooLarge(String)` for a result over the size or depth cap.
  - The trait:

    ```rust
    pub trait Engine: Send {
        fn capabilities(&self) -> Capabilities;
        fn run(&mut self, req: &EngineRequest, cancel: &CancelToken) -> EngineResponse;
    }
    ```

    `FakeEngine` reports `Capabilities::all()`. `SyncRunner::run(req, cancel)` passes the token
    through.
  - `SymplexEngine` dispatches each op to `ops::<op>::run`:
    - only `simplify` is real: today's code, plus a shared `ops::per_side(expr, f)` for
      relations;
    - the other ops return `Unsupported`;
    - Simplify's bottom-up walk calls `ops::calculus::eval(node)` and `ops::matrix::eval(node)`,
      stubs that leave the node unchanged, so P4.17 and P4.18 never edit `simplify.rs`;
    - each `ops/<op>.rs` has `pub fn capabilities() -> Vec<Capability>`, and the engine takes
      the union. Today that is `Op(Simplify)`, `Trig(Auto)`, `Log(Auto)` and
      `Branch(Principal)`.
  - `acas-app` sends `EngineOp::Simplify` with default options, an empty `Env` and settings
    converted from the session's, and reads `results`.
  - Request and response still serialize (serde round-trip tests).
- **Acceptance:** `just test acas-engine`, `just test acas-symplex`, `just test acas-app`,
  `just lint`.
- **Commits:** `test(engine): specify full requests and engine trait`,
  `feat(engine): full request, response and engine trait`.

### P4.2 Worker protocol and serve loop
- **Scope:** `crates/acas-engine/src/{protocol,worker}.rs`, `tests/worker.rs`. Adds `serde_json` as
  a normal dependency.
- **Spec:**
  - The wire carries one JSON object per line (P). Expressions inside are canonical-text strings,
    so JSON's nesting limit of 128 never applies (ADR 0011):
    - `WorkerRequest { job: u64, request: EngineRequest }`;
    - `WorkerReply { job: u64, response: EngineResponse }`;
    - the worker's first line is `Ready { protocol: u32 }`, with protocol version 1 (P4.3 adds
      `capabilities`).
  - `pub fn serve<E: Engine>(engine: E, input: impl BufRead, output: impl Write) -> io::Result<()>`:
    - it runs one job at a time (P);
    - each job runs on a thread with a 64 MiB stack (P; S2 §6), and the stack is a parameter
      for tests;
    - a panic in a job becomes `Internal("panic: <message>")`, and the worker keeps serving;
    - **result caps (P):**
      - canonical text over 1,000,000 characters gives `TooLarge("result has N characters")`;
      - text that `parse_canonical` does not accept (it nests deeper than `MAX_DEPTH`) gives
        `TooLarge("result nests too deeply")`;
      - the character cap is a parameter with this default;
    - EOF on input returns `Ok(())`, and the caller then exits the process (S4: this is how
      workers die with the app);
    - a line that does not parse gives a reply with `Internal`. The job id is taken from the
      line if it can be read, and is 0 otherwise.
  - Tests use in-memory pipes and `FakeEngine`, plus a panicking engine written in the test file.
- **Acceptance:** `just test acas-engine`, `just lint`, `just deny`.
- **Commits:** `test(engine): specify worker protocol`, `feat(engine): worker protocol and serve loop`.

### P4.3 `ProcessRunner`
- **Scope:** `crates/acas-engine/src/{process,protocol,worker}.rs`, `src/bin/acas-test-worker.rs`,
  `tests/process.rs`, `Cargo.toml` (a `[[bin]]` with `required-features = ["test-worker"]`, so it
  is built only by `just test`, which uses `--all-features`).
- **Spec:**
  - `WorkerCommand { program: PathBuf, args: Vec<String> }`.
  - `ProcessRunner::new(cmd) -> Result<Self, EngineError>` spawns one warm worker and waits for
    `Ready`.
  - `impl Engine for ProcessRunner`. `run` writes the request and waits for the reply with the
    same job id until one of these happens:
    - the deadline `time_limit_ms` passes: kill, respawn, `Timeout`;
    - the cancel token is set, checked every 10 ms (P): kill, respawn, `Cancelled`;
    - the worker exits or closes stdout: `Internal("engine worker stopped")`, then respawn.
  - Replies with stale job ids are dropped.
  - A reader thread per worker forwards lines over a channel. stderr is inherited.
  - `capabilities()` are the ones the worker announced in its first line,
    `Ready { protocol, capabilities }` (owner, 2026-12-04). `Engine::capabilities(&self)` cannot
    do I/O, so the runner keeps what the newest worker announced. Protocol version stays 1
    (nothing released).
  - Dropping the runner closes stdin and kills the worker.
  - `acas-test-worker` serves a scripted engine. It reads `Simplify` of a symbol:
    - `spin` loops forever;
    - `panic` panics;
    - `abort` calls `process::abort`;
    - `huge` returns a 2,000,000-character sum;
    - anything else is echoed back.
  - `tests/process.rs` starts with `#![cfg(feature = "test-worker")]`, so a plain
    `cargo test -p acas-engine` still compiles. The vibe spec's DONE WHEN uses
    `cargo test -p acas-engine --all-features`.
  - Tests use `env!("CARGO_BIN_EXE_acas-test-worker")`:
    - echo round trip;
    - `spin` with a 300 ms limit returns `Timeout` within 250 ms of the deadline (owner,
      2026-12-04: kill and respawn included, slower on Windows), the old process is gone (checked
      through `/proc` on Linux only), and the next request works;
    - cancel at 300 ms likewise gives `Cancelled`;
    - `abort` gives `Internal`, and the next request works;
    - `huge` gives `TooLarge`;
    - after the runner is dropped, the worker exits within 1 s.
- **Acceptance:** `just test acas-engine`, `just lint`, plus `just test acas-engine` on the Windows VM
  (`ssh akinocas-win`, development-workflow §9).
- **Commits:** `test(engine): specify process runner`, `feat(engine): process runner with timeout,
  cancel and respawn`.

### P4.4 Worker entry point in `acas-app`
- **Scope:** `crates/acas-app/src/{main,lib,app}.rs`, `tests/worker.rs`.
- **Spec:**
  - `acas-app --engine-worker` (ADR 0024) runs
    `acas_engine::serve(SymplexEngine::new(), stdin.lock(), stdout.lock())` before anything
    starts eframe, then exits 0.
  - Any other arguments start the app as today.
  - The app builds `ProcessRunner::new(WorkerCommand { program: current_exe()?, args:
    ["--engine-worker"] })`. If the spawn fails, the status line shows the error and the app runs
    with no engine.
  - `DEFAULT_TIME_LIMIT_MS = 30_000` (ADR 0024). It becomes a preference in P8.2.
  - The request still runs on the UI thread, blocking for at most the time limit. The effect
    runtime and a background job arrive in P5.2 and P6.7 (P).
  - The test runs `env!("CARGO_BIN_EXE_acas-app") --engine-worker` through `ProcessRunner`. It
    checks that `Simplify((x^2 - 1)/(x - 1))` gives `x + 1`, and that closing stdin ends the
    process.
- **Acceptance:** `just test acas-app`, `just lint`; the same test on the Windows VM.
- **Commits:** `test(app): specify engine worker entry point`, `feat(app): run the engine in a
  worker process`.

### P4.5 Big integers (ADR 0021 §5)
- **Executor:** Claude (probe) → Claude (tests) → vibe.
- **Scope:** `crates/acas-symplex/src/{context,ops/simplify}.rs`, `tests/bigint.rs`,
  `crates/acas-app/tests/worker.rs`, `research/phase4-probes.md`.
- **Probe (Unverified):**
  - where `EvalConfig::{max_pow_exponent, max_result_digits}` and the factorial limit are set
    per `Context`;
  - which values make `1000!`, `2^1001` and `100000!` exact;
  - what `9^9^9` does then.
- **Spec:**
  - `fn new_context(settings: &EvalSettings) -> Context` is the one place every op gets its
    context. It raises the caps to the probe's values (P: unbounded, or the largest the API takes).
  - Runaway jobs are stopped by the time limit and `TooLarge`, not by low caps.
  - Tests:
    - `1000!` equals the product computed with `num-bigint` in the test;
    - `2^1001` is exact;
    - through the worker, `9^9^9` with a 2 s limit gives `Timeout` or `TooLarge`, never a hang.
- **Commits:** `docs: record big integer probe`, `test(symplex): specify exact large integers`,
  `feat(symplex): raise symplex number caps`.

### P4.6 Substitute in `acas-expr` (ADR 0018 item 5)
- **Scope:** `crates/acas-expr/src/{lib,substitute}.rs`, `tests/substitute.rs`.
- **Spec:**
  - `pub fn substitute(expr: &Expr, pairs: &[(Expr, Expr)]) -> Expr`.
  - The substitution is simultaneous: `x → y, y → x` swaps.
  - A pattern matches every structurally equal subtree. A symbol pattern matches its free
    occurrences only.
  - The bound variable of `Diff`, `Integral`, `Sum`, `Product`, `Limit` and `Taylor` is not
    replaced inside the node's body (P).
  - The result is **not** simplified.
  - An inserted value keeps its own node, so a sum inserted into a sum stays nested (ADR 0021
    §2). Normal form is not required of the result.
  - Pure tree code with no engine. Phase 5's Substitute command and P4.7 use it.
- **Acceptance:** `just test acas-expr`, `just lint`.
- **Commits:** `test(expr): specify substitution`, `feat(expr): simultaneous tree substitution`.

### P4.7 Definitions expanded before every operation
- **Scope:** `crates/acas-engine/src/env.rs`, `tests/env.rs`, `crates/acas-symplex/src/engine.rs`.
- **Spec (derive-reference §6; S1 §5):**
  - `Env::expand(&self, expr: &Expr) -> Result<Expr, EngineError>`:
    - defined variables are substituted again and again until no defined name is left
      (`a := b + 1`, `b := 2` gives `a·b` → `(2 + 1)·2`);
    - a call `f(args)` whose arity matches `f(params) := body` becomes `body` with the
      parameters substituted simultaneously (P4.6);
    - nested definitions work (`g` uses `f`);
    - an undefined call stays as it is.
  - Recursion guard (P): a name met again while its own expansion is in progress, or more than
    64 expansion rounds, gives `Math("recursive definition of f")`.
  - Bound variables follow P4.6.
  - `SymplexEngine::run` expands the op's expression with `req.env` before converting. A
    definition entry itself (`Define`) stays `Unsupported` as a command target (P).
- **Acceptance:** `just test acas-engine`, `just test acas-symplex`, `just lint`.
- **Commits:** `test(engine): specify definition expansion`, `feat(engine): expand definitions
  before engine operations`.

### P4.8 Domain, assumptions and angle unit in the adapter
- **Scope:** `crates/acas-symplex/src/{context,to_tree}.rs`, `tests/settings.rs`, and the P2.5b
  fixture `tests/fixtures/simplify.txt` where results change.
- **Spec (S6 §2; ADR 0020 consequences):**
  - Before converting, every free variable of the expression is declared with
    `Context::symbol_with`:
    - its `Assumption` if there is one;
    - otherwise real in the `Real` domain and complex in the `Complex` domain.
  - A Solve unknown is always declared complex, so `x^3 = −8` gives three roots in either
    domain, as Derive does (derive-reference §2b, check 4; P4.15).
  - Tests:
    - `sqrt(x^2)` → `|x|` by default, `x` with `x > 0`, and unchanged in the complex domain;
    - `ln(exp(x))` → `x` by default.
  - Degrees (P, **Unverified** until derive-reference §2b, check 5): in `Degree`, the argument of
    every trig function is multiplied by `pi/180` before converting, so `sin(30)` → `1/2`.
  - P2.5b goldens that change are checked by hand again in this step's test commit.
- **Commits:** `test(symplex): specify domain, assumptions and angle unit`, `feat(symplex): declare
  variables from settings and assumptions`.

### P4.9 Full presentation pass and Derive term order
- **Derive check:** derive-reference §2b, check 1, done 2026-12-04.
- **Scope:** `crates/acas-symplex/src/present.rs`, `tests/present.rs`,
  `tests/fixtures/simplify.txt`.
- **Spec (S1 §6; P2.9):**
  - **Term order as in Derive** (derive-reference §2b, check 1):
    - lexicographic, with the variables in alphabetical order;
    - descending power of the first variable, ties broken by the next variable, constant last:
      `x^2 + 2·x·y + 2·x + y^2 + 2·y + 1`, and `(b + a + 2)^2` gives `a^2 + 2·a·b + 4·a + …`;
    - the factors of a product are alphabetical after the number: `2·a·b`;
    - Simplify's results are ordered too (`x^3 + x·y + y^2 + 3`);
    - the four rows of check 1 are golden rows;
    - a sum of exactly two terms with only the first negative reads `positive − negative`
      (`5 − x`, `y − x`; derive-reference §2b, check 6, 2026-12-05). It applies to every sum.
      With three or more terms a leading minus stays (`−x² + 2x + 1`).
  - The terms of a sum are sorted only when they are polynomial terms. Other sums keep symplex's
    order (P).
  - Nested `Derivative`s fold back into `Diff(f, x, n)`.
  - `Gt`/`Ge` that symplex made from a typed `Lt`/`Le` keep the typed head. This already holds
    for side-by-side ops. **Not done in P4.9:** the presentation pass cannot know the typed head,
    and no Phase 4 result holds another inequality (inequality solving is a recorded gap,
    ADR 0024). It returns with that gap.
  - `-1/2*x^(-2)` → `−1/(2x²)` (S6 §3).
  - Coverage: every rule of P2.5a still holds, and new rows go in `present.rs`'s table tests.
  - The P2.5b goldens are regenerated and checked by hand.
- **Commits:** `test(symplex): specify Derive term order`, `feat(symplex): full presentation pass`.

### P4.10 Simplify options
- **Scope:** `crates/acas-symplex/src/ops/simplify.rs`, `tests/simplify_options.rs`,
  `tests/fixtures/simplify_options.txt`.
- **Spec (ADR 0019 as amended by ADR 0024; S6 §4; derive-reference §5):**
  - Derive's Exponential setting (Auto / Collect / Expand) and Trigonometry "toward Sines /
    Cosines" are not in Phase 4 (P). ADR 0024 records them as gaps to settle with the owner.
  - Trigonometry:
    - Auto is `simplify()`;
    - Expand is `expand_trig()` then `simplify()`;
    - Collect is `trig_combine()` then `simplify()`. S6 §3 found `trig_combine` untidy; the
      test checks that `sin x cos y + cos x sin y` → `sin(x + y)`.
  - Logarithm:
    - Auto is `simplify()`;
    - Expand is `expand_log()`, which is valid only under assumptions, so `ln(a·b)` stays unless
      `a, b > 0`. This follows Derive's "valid for the declared domains".
    - Collect is `log_combine()` then `simplify()` (the call exists in symplex 0.60.1; a test
      pins its behaviour).
  - Branch (derive-reference §2b, check 4; §5):
    - Principal applies `expand_complex()` to roots of negative numbers: `(−8)^(1/3)` →
      `1 + √3·i`, and `√(x²)` → `|x|`;
    - Real applies `real_root`: `(−8)^(1/3)` → `−2`, and `√(x²)` → `|x|`;
    - Any is P4.19.
  - `ops::simplify::capabilities()` lists exactly the modes that pass.
- **Commits:** `test(symplex): specify simplify options`, `feat(symplex): simplify trig, log and
  branch options`.
- **Done 2026-12-05.** Confirmed by the owner in the test commit:
  - Trigonometry Expand is `expand_trig()` with no `simplify()` after it, because `simplify()`
    collects it back;
  - Principal makes only numeric roots of negative numbers explicit; `expand_complex()` on a
    whole expression would split a complex `x` into `Re(x) + Im(x)·i`;
  - the roots are rewritten before simplifying, so their values combine with the rest.

### P4.11 Expand
- **Scope:** `crates/acas-symplex/src/ops/expand.rs`, `tests/expand.rs`, `tests/fixtures/expand.txt`.
- **Spec (derive-reference §2a, §7):**
  - `Expand { expr, vars }` uses `expand()`, side by side on relations.
  - A rational expression in one variable (P: in the chosen variable) gives
    `partial_fractions(var)`, as Derive does: `1/(x² − 1)` → `1/(2(x − 1)) − 1/(2(x + 1))`.
  - With `vars` given: expand with respect to those variables only. The probe finds the call
    (**Unverified**). Without one, `vars` is ignored and the capability notes it.
  - Golden rows include §2a's `(a + b)^2` → `a² + 2·a·b + b²`.
- **Commits:** `test(symplex): specify expand`, `feat(symplex): expand`.
- **Done 2026-12-05.** symplex has no "expand with respect to" call (phase4-probes.md), so
  chosen variables only pick the variable of partial fractions.

### P4.12 Factor: Trivial, Squarefree, Rational
- **Scope:** `crates/acas-symplex/src/ops/factor.rs`, `tests/factor.rs`, `tests/fixtures/factor.txt`.
- **Spec (ADR 0019; S6 §4):**
  - Trivial is `factor_terms()`.
  - Squarefree is `sqf_list(x)`, rebuilt as a product of powers.
  - Rational is `factor(var)` with one variable, otherwise `factor_all()`.
  - Each works side by side on relations.
  - An integer factors into primes (`360` → `2^3·3^2·5`, derive-reference §7) with symplex's
    `ntheory::factorint(n) -> Vec<(BigInt, u32)>`; the test confirms its public path.
  - Nothing to factor echoes the input.
- **Commits:** `test(symplex): specify factor amounts`, `feat(symplex): factor trivial, squarefree and
  rational`.
- **Done 2026-12-05.** Derive check 7 (derive-reference §2b) fixed the factor order:
  `2·(x + 1)·(x − 1)`. Products are built in our AST, because symplex multiplies a number back
  into a sum.

### P4.13 Factor: raDical and Complex (ADR 0024)
- **Executor:** Claude (probe) → Claude (tests) → vibe.
- **Scope:** `crates/acas-symplex/src/ops/factor.rs`, `tests/factor_extension.rs`,
  `research/phase4-probes.md`.
- **Spec:**
  - Factor over the rationals first.
  - For each irreducible factor, `solve` it and collect the square roots in its roots, plus `i`
    for Complex.
  - Call `factor_extension(x, &extension)`.
  - A factor whose roots are not radicals (`RootOf`) stays unsplit, which echoes as Derive does.
  - Tests:
    - Radical: `x^2 − 2` → `(x + √2)(x − √2)`;
    - Complex: `x^2 + 2` → `(x + √2·i)(x − √2·i)`;
    - Radical: `x^4 − 4` → `(x² + 2)(x + √2)(x − √2)`;
    - Complex splits it fully;
    - `x^5 − x − 1` is unchanged.
  - If the probe fails beyond quadratic factors, the step ships quadratics only and records the
    gap. If it fails entirely, the two amounts stay out of the capabilities (ADR 0020 item 4).
- **Commits:** `docs: record factor extension probe`, `test(symplex): specify radical and complex
  factoring`, `feat(symplex): factor over radical and complex extensions`.
- **Done 2026-12-05.** Derive check 10 set the goldens: factors are monic, and the factor order
  (number, powers of the variable, linear factors, higher degrees) applies to every amount.

### P4.14 Approximate
- **Derive check:** derive-reference §2b, check 2, done 2026-12-04.
- **Scope:** `crates/acas-symplex/src/ops/approximate.rs`, `tests/approximate.rs`,
  `tests/fixtures/approximate.txt`.
- **Spec (ADR 0021 §7; derive-reference §2a):**
  - `Approximate { expr, digits }` gives a `Decimal` with `digits` significant digits, and a
    trailing zero is shown: `sin(1)` → `0.841470`, `√2` → `1.41421`.
  - It parses `eval_decimal`'s text, including the exponent form `1e40` and the complex form
    `a + b*i`.
  - Free variables (derive-reference §2b, check 2): every numeric subterm is approximated and
    the symbols are kept:
    - `x + √2` → `x + 1.41421`;
    - `sin(x) + π·x` → `sin(x) + 3.14159·x`, with the sum's order kept;
    - both are golden rows.
  - It works side by side on relations.
- **Commits:** `test(symplex): specify approximate`, `feat(symplex): approximate`.
- **Done 2026-12-05.** Correct rounding (owner): `sin(1)` → `0.841471`, where Derive shows
  `0.841470`. No padding: `1/8` → `0.125`.

### P4.15 Solve (ADR 0024: one entry per solution)
- **Scope:** `crates/acas-symplex/src/ops/solve.rs`, `tests/solve.rs`, `tests/fixtures/solve.txt`.
- **Spec (derive-reference §2a, §7; S1 §3; S6 §4):**
  - `results` holds one `x = value` per solution. Phase 5 appends one entry each, all with the
    same provenance.
  - A non-relation `e` is solved as `e = 0` (§2a).
  - `vars` empty means the only free variable; with several, `Unsupported("choose a variable")`
    (the form will ask, Phase 6).
  - A `Vector` of equations is a system. It uses `polysys::solve_system_ex`, and each solution is
    one `[x = a, y = b]` (P).
  - No solution gives empty `results` and `note = "No solutions found"` (Derive's message).
  - **Every root, complex ones included** (derive-reference §2b, check 4). Branch does not
    apply to Solve. The unknown is declared complex (P4.8): `x^3 = −8` → `x = −2`,
    `x = 1 + √3·i`, `x = 1 − √3·i`, in either domain.
  - Degree ≥ 5 keeps `RootOf(p, k)` results (honest).
  - **Inequalities (P, gap recorded):** symplex solves some, but the result is a union of
    intervals, which needs logic heads (`or`/`and`) that our AST lacks. Phase 4 returns
    `Unsupported("solving inequalities is not available yet")`. ADR 0024 records the gap, to be
    settled before Phase 6.
- **Commits:** `test(symplex): specify solve`, `feat(symplex): solve with one result per solution`.
- **Done 2026-12-05.** Systems moved to P4.15b.

### P4.15b Relations inside vectors; systems (ADR 0025)
- **Why:** Solve's systems and `EIGENVALUES` (P4.18b) need a vector of equations, which
  input-syntax R4 refused. The owner amended it on 2026-12-05 (new rule R5).
- **P4.15b-1 `acas-expr`:**
  - `parse` and `parse_canonical` read a relation as a vector element: `[x + y = 3, x - y = 1]`,
    `[x = 1, 2]`, `[#4, 1]`;
  - matrix rows and every other R4 place stay errors;
  - the canonical printer writes it, and canonical text round-trips;
  - the R4 test drops `[#4, 1]`.
  - Scope: `crates/acas-expr/src/{parser,relation}.rs` and the printers if needed,
    `tests/parse_relations_arith.rs`, a new `tests/vector_relations.rs`.
- **P4.15b-2 Solve systems:**
  - a `Vector` of equations is solved with `polysys::solve_system_ex` for its free variables
    (or the chosen ones);
  - each solution is one result `[x = a, y = b]`;
  - no solution gives "No solutions found".
  - Scope: `crates/acas-symplex/src/ops/solve.rs`, `tests/solve.rs`, `tests/fixtures/solve.txt`.
- **Commits:** test and feat for each sub-step.
- **Done 2026-12-05.** Derive 3.14 answers "No solutions found" for a nonlinear system; AkinoCAS
  solves it (owner).

### P4.16 Check (ADR 0018 amendment 2026-12-03)
- **Scope:** `crates/acas-symplex/src/ops/check.rs`, `tests/check.rs`, `tests/fixtures/check.txt`
  (S6 §2's 37 pairs).
- **Spec:**
  - The result is `true` when `Ex::equals` or `Equation::is_identity` is `Some(true)`, and `false`
    when `equals` is `Some(false)`.
  - Otherwise the relation is echoed unchanged, with `note` "depends on x" (`is_identity` is
    `Some(false)`) or "could not decide".
  - `true` and `false` are `Sym("true")` and `Sym("false")` (P).
  - An inequality between numbers is decided as in S6 §3. Any other inequality is echoed with
    "could not decide".
  - A non-relation gives `Unsupported("Check needs a relation")`.
  - Assumptions apply: `ln(a·b) = ln a + ln b` is true with `a, b > 0`.
- **Commits:** `test(symplex): specify check`, `feat(symplex): check verdicts`.
- **Done 2026-12-05.** `≠` and inequalities are decided only between numbers.

### P4.17 Calculus evaluated by Simplify (D20)
Simplify walks the AST bottom-up. A calculus node whose body is already simplified is computed
with its symplex call. A node symplex cannot do stays unevaluated (the honest result: `∫x^x dx`).
The walk lives in `ops/calculus.rs` (`eval`, hooked into Simplify by P4.1b). Only P4.17b edits
`to_tree.rs`. Three TDD steps, each with its own test file and fixture:

- **P4.17a Diff and Integrate.**
  - `diff(f, x, n)` uses `diff_n`.
  - `int(f, x)` uses `integrate`, and `int(f, x, a, b)` uses `integrate_definite`, infinite
    bounds included.
  - Scope: `src/ops/calculus.rs`, `tests/calculus_diff_int.rs`.
- **P4.17b Limit and Taylor.**
  - A two-sided limit uses `limit`. A one-sided limit uses `limit_left`/`limit_right` from the
    node's direction, so `to_tree` no longer refuses it. A limit that does not exist stays
    unevaluated.
  - `taylor(f, x, p, n)` uses `series(x, p, n + 1)`, with the order term dropped (S1 §3).
  - Scope: `src/ops/calculus.rs`, `src/to_tree.rs`, `tests/calculus_lim_taylor.rs`.
- **P4.17c Sum and Product.**
  - `summation` and `product_over`, with ∞ allowed.
  - Scope: `src/ops/calculus.rs`, `tests/calculus_sum_prod.rs`.
- **Commits:** a test and a feat commit for each sub-step (`test(symplex): specify … evaluation`,
  `feat(symplex): evaluate …`).
- **P4.17a done 2026-12-05.**
- **P4.17b–c done 2026-12-05.** One-sided limits cross the adapter as `limit_left` /
  `limit_right` calls. symplex already evaluated sums and products with numeric bounds.

### P4.18 Matrices (P2.3 decision: they arrive here)
- **P4.18a Conversion and arithmetic.**
  - `Vector` and `Matrix` convert to `symplex::matrix::Matrix` in the adapter, not in
    `ExprTree`. A vector is a one-row matrix (P).
  - Simplify evaluates `+`, `−`, `·` (matmul), scalar·matrix, `A^n` and `A^(−1)` (inverse; a
    singular matrix echoes, derive-reference §6 echo 1).
  - A shape mismatch gives `Math(…)`.
  - Scope: `crates/acas-symplex/src/{ops/matrix,to_tree,from_tree}.rs`, `tests/matrix.rs`.
- **P4.18b Matrix functions.**
  - Simplify evaluates `det`, `row_reduce`, `eigenvalues` and the transpose. `eigenvectors` is
    dropped: Derive 3.14 has no `EIGENVECTORS` (`just derive`, 2026-12-05). `eigenvalues` needs
    P4.15b (ADR 0025). The names are Derive's (derive-reference §2b, check 3). The
    symplex calls are `Matrix::rref`, `Matrix::eigenvals` and `Matrix::eigenvects`
    (`domains::matrix`).
  - `eigenvalues(A)` gives **one** result, a vector of equations in `w`, as Derive:
    `[[1, 2], [3, 4]]` → `[w = √33/2 + 5/2, w = 5/2 − √33/2]`.
  - **Transpose is Derive's postfix backquote**, ``A` ``. P: the lexer and parser read it
    as a postfix operator, like `!`. It is stored as `transpose(A)`, and the canonical and
    display printers write ``A` ``. This adds `crates/acas-expr/src/{lexer,parser}.rs`, the
    printers and their tests to this step's scope. The owner confirms in the test commit.
  - The five rows of check 3 are golden rows.
  - The names are added to `acas-expr`'s function table (F5).
  - Scope: `crates/acas-expr/src/names.rs` (and its tests),
    `crates/acas-symplex/src/ops/matrix.rs`, `tests/matrix_functions.rs`.
- **P4.18a–b done 2026-12-05.**
  - Derive check 9: vector times vector is the dot product, and matrix times vector takes the
    vector as a column.
  - Check 12: `eigenvalues` is one vector of `w = λ`, in symplex's order. Derive's order is its
    solver's, so it is not followed.
- **Commits:** test and feat for each sub-step.

### P4.19 Branch Any
- **Derive check:** derive-reference §2b, check 4, done 2026-12-04.
- **Executor:** Claude (probe) → Claude (tests) → vibe, or a docs-only step.
- **Scope:** `crates/acas-symplex/src/ops/simplify.rs`, `tests/simplify_options.rs`,
  `research/phase4-probes.md`.
- **Spec:**
  - Any is a Simplify option only. Solve has no branch.
  - Any gives `(−8)^(1/3)` → `−2` (as Real) and `√(x²)` → `x`. The probe looks for symplex's
    forced power simplification (`(x²)^(1/2)` → `x`).
  - If it passes, `Branch(Any)` joins `ops::simplify::capabilities()`, with the check's rows as
    golden rows.
  - Otherwise Any stays out of the capabilities and is recorded as **Unverified** later work
    (ADR 0019, 0020 item 4).
- **Commits:** `docs: record branch any check`, then a test and a feat commit if implemented.
- **Done 2026-12-05.** Any force-denests powers of variables that have no assumption, before
  the declared Simplify.

### P4.20 Capability table
- **Scope:** `crates/acas-symplex/src/{engine,capabilities}.rs`, `tests/capabilities.rs`.
- **Spec:**
  - `SymplexEngine::capabilities()` lists exactly what P4.10–P4.19 delivered.
  - A test runs every listed capability on one fixture row and expects success.
  - It runs each `OpKind` or option **not** listed and expects `Unsupported`.
  - The forms (Phase 6) offer only listed options (ADR 0019).
  - `ProcessRunner` answers the same table through the worker (P4.3).
- **Commits:** `test(symplex): specify capability table`, `feat(symplex): capability table`.
- **Done 2026-12-05.**
  - The table is `Capabilities::all()`: every operation, every Trigonometry, Logarithm and
    Branch mode, and all five Factor amounts.
  - `engine.rs` already builds the union, so no `capabilities.rs` was needed. The step was one
    pinning commit, `test(symplex): pin the capability table`.
  - The worker announces the same table (P4.4's test).

### P4.21 Phase check
- **Executor:** Claude, with the owner for the Windows VM run if SSH is unavailable.
- **Spec:**
  - `just ci` on Linux and on the Windows VM.
  - Through `acas-app --engine-worker`, runaway cases are killed and the next request works, on
    both systems: `expand((x+y+z+w+1)^60)` with a 2 s limit, and `9^9^9`. This is an ignored
    test run with `just test-slow` (a new recipe, P).
  - Update the README status row and this section's statuses.
- **Commits:** `chore: add slow test recipe`, `docs: record phase 4 done`.
- **Done 2026-12-05.**
  - Linux: `just ci` and `just test-slow` green.
  - Windows VM: `just ci` and `just test-slow` green at `dd2a25a`.
  - The first full Windows run found a Phase 3 golden file checked out with CRLF line endings;
    `.gitattributes` now keeps `*.acas` LF everywhere.
  - Before closing, a `/simplify` review of all Phase 4 code was applied in four commits with no
    behaviour change (differential checks against the previous commit, byte-identical). What it
    left out is listed under "Phase 4 follow-ups".
  - The slow test is `expand((x+y+z+w+1)^60)` at 2 s; `9^9^9` has been a normal test since P4.5.

### Phase 4 follow-ups (found in the closing review, 2026-12-05)
The `/simplify` review of all Phase 4 code (four reviewers: reuse, simplification, efficiency,
altitude) found these. The cleanups it applied changed no behaviour. These items would, so they
wait. Each starts with a failing test that shows the problem; none is confirmed yet.

**Possible bugs** (both scheduled as P5.0a and P5.0b, ADR 0026):
1. **A relation inside a vector reaches symplex whole.**
   - Where: Simplify's structural recursion (`crates/acas-symplex/src/ops/simplify.rs`,
     `simplify_one`) handles vectors entry by entry, but `per_side` (`ops/mod.rs`) splits a
     relation into its sides only at the top level.
   - Effect: since ADR 0025 a vector can hold relations (a system, an `eigenvalues` result).
     Such an entry may collapse to `true`/`false`, which is what `per_side` exists to prevent.
   - Test first: Simplify of `[x = 1 + 1, y = 2*1]` should keep both equations.
   - Likely fix: one structural map in `ops/mod.rs` that splits relation sides, vector entries
     and matrix rows; `per_side` becomes one case of it.
2. **`free_names` treats bound variables and a limit's direction as free.**
   - Where: `crates/acas-symplex/src/context.rs`, `free_names`. It collects every `Sym` except
     the constants, so `declare` also declares the bound variable of `diff`, `int`, `sum`, …
     and the `left`/`right` direction symbol of a one-sided limit.
   - Today this seems harmless. But variable choice uses the same function: with no variable
     chosen, `target_vars`/`single_var` pick from it, so Solve and Expand on an expression that
     holds a binder could see a bound variable as a candidate.
   - Fix: use `Expr::binder_role` (`acas-expr`), as `substitute` and `Env::expand` already do.

**Design changes left out of the cleanup** (they change behaviour or the representation):
3. **Scheduled as P6.7b (ADR 0027 §3).** **Start the worker lazily.**
   - Today `ProcessRunner` waits for a fresh worker's `Ready` right after a timeout or cancel,
     on the UI thread, and the app starts its worker while the window opens.
   - Alternative: leave the slot empty and spawn on the next request (the respawn path already
     exists). This fits Phase 5's effect runtime (P5.2) and the background job (P6.7).
4. **Moved to P9.6 (ADR 0027 §3).** **A `Head::Transpose`** instead of the function name `transpose`, which is special-cased in
   about six places (parser, three printers, `level_of`, the matrix pass).
5. **Moved to P9.6 (ADR 0027 §3).** **Presentation rule 7 as a stable partition** (numbers first, then names among the simple
   factors). This would let Factor drop its own "numbers first with several variables" branch.
   Do it only if no golden row changes.

---

## Phase 5: commands and keys

Detailed at the Phase 5 mini-gate on 2026-12-05. The owner's decisions are in
[ADR 0026](adr/0026-phase-5-commands-and-keys.md):

- the key map file names no mode, because the registry gives each command its modes;
- commands with arguments run with their defaults until the forms (P6.2);
- engine jobs stay synchronous until P6.7;
- Phase 4 follow-ups 1 and 2 run first;
- `AppState` owns the mode;
- `kind: Rewrite | Build | App`;
- the matrix commands are Build;
- provenance arguments need no format change.

Phase 5 replaces the Phase 2 key layer in `acas-app` (`keys.rs`, the hard-wired `S`, and
`status.rs`'s `display_name`).

- **Executor (every step):** Claude (tests) → vibe (implementation) → vibe `simplify`, unless the
  step says otherwise. Each vibe job stays in one crate (P3.4 hit its time limit when it spanned
  crates).
- **Commits (every step):** `test(<crate>): specify …`, then `feat(<crate>): …` (or `fix(…)`), then
  optionally `refactor(<crate>): …`.
- **Acceptance:** `just test <crate>` for each crate the step touches, plus `just lint`. Add
  `just deny` when the step adds a crate or a dependency.
- New crates use `[lints] workspace = true` and `thiserror`, with no `unwrap()` outside tests.
- **Parallelism:** in each item, the steps joined by ∥ run in parallel:
  - P5.0a ∥ P5.0b ∥ P5.1;
  - after P5.2: P5.3a → P5.3b ∥ P5.4 → P5.5;
  - then P5.6 and P5.7.
- **(P)** marks a detail Claude proposes and the owner confirms in the step's test commit.

### P5.0a Free variables respect binders (Phase 4 follow-up 2)
- **Status:** done (2026-12-05): 14 tests (`eeeaa6f`, `49c9439`; written by Claude, smaller
  than a vibe spec). `acas_expr::free_variables` skips constants, bound variables and a limit's
  direction. In symplex, `free_names` (variable choice and Check's note) uses it, and
  `all_names` keeps declaring every symbol, so no golden row changed.
- **Scope:** `crates/acas-expr/src/` (a new public `free_variables`) and its tests, then
  `crates/acas-symplex/src/context.rs` and its tests. This is two vibe jobs, one per crate.
- **Spec:**
  - `free_variables(&Expr) -> BTreeSet<Name>` is built on `Expr::binder_role`, the way
    `substitute` and `Env::expand` are.
  - It leaves out the bound variable of `diff`, `int`, `sum`, `prod`, `lim` and `taylor`, and the
    `left`/`right` direction of a one-sided limit.
  - `free_names` in symplex uses it. Solve and Expand on `x + int(t, t)` see only `x`.
- **Commits:** `test(expr): specify binder-aware free variables`, `feat(expr): binder-aware free
  variables`, `fix(symplex): free names skip bound variables`.

### P5.0b Relation sides inside vectors (Phase 4 follow-up 1)
- **Status:** done (2026-12-05): 7 tests (`2ae2e4c`, `68b1dce`). `per_side` maps relation sides
  through vector and matrix nodes for all four operations (Expand, Factor and Approximate now
  accept a vector of relations too). No golden row changed.
- **Scope:** `crates/acas-symplex/src/ops/{mod,simplify}.rs` and their tests.
- **Spec:**
  - Simplify of `[x = 1 + 1, y = 2*1]` gives `[x = 2, y = 2]`, and the same holds for matrix rows.
  - One structural map in `ops/mod.rs` splits relation sides, vector entries and matrix rows.
    `per_side` becomes one case of it.
  - Every golden row is unchanged.
- **Commits:** `test(symplex): specify relations inside vectors per side`, `fix(symplex): relations
  inside vectors simplify per side`.

### P5.1 Derive checks for command defaults and parts
- **Status:** done (2026-12-05), derive-reference §2c checks 14–17:
  - the default variable is `x`, then `y`, then `z`, then the first alphabetically;
  - Differentiate's default order is 1, and Integrate defaults to indefinite;
  - Limit defaults to point 0 from both sides, Sum and Product to the bounds 1 to `n`, and
    Taylor to point 0 and degree 5;
  - soLve asks for a variable when there are several, and the last new entry is highlighted;
  - on a part, the calculus commands are Build;
  - Substitute on a part is Rewrite: it asks one value, for the part itself, replaces every
    equal copy, and its annotation has no prime.
- **Executor:** Claude, with `just derive`, before any test depends on the results. The results
  go into derive-reference §2b as new checks, each Unverified until a test pins it.
- **Spec:**
  - On a whole entry:
    - Differentiate's default variable and order;
    - Integrate's default variable, and what blank bounds do;
    - the prompts and defaults of Limit (Above/Below/Both), Taylor, Sum and Product;
    - whether soLve asks for a variable when there are several.
  - Which entry is highlighted after a soLve that gives several roots.
  - The pre-Phase-6 checklist. Run Substitute, Integrate, Limit, Taylor, Sum and Product on a
    part, and record for each whether it is Rewrite or Build and what its annotation is. Until
    now ADR 0021 classified them by extrapolation from Differentiate.
- **Commit:** `docs: derive checks for command defaults and parts`.

### P5.2 `acas-commands`: the registry (new crate)
- **Status:** done (2026-12-05): 31 tests (`ec8c5b0`, `3c45864`, refactor `b2614a4`). 50 commands
  in one table, one row each (`#[rustfmt::skip]`). Limit's direction is Both/Left/Right (P,
  confirmed); Check is Build; plot-mode commands wait for Phase 7.
- **Scope:** `crates/acas-commands/{Cargo.toml,src/{lib,spec,registry}.rs}`, `tests/registry.rs`.
  It depends on `acas-session`, `acas-engine` and `acas-expr`.
- **Spec:**
  - `CommandId(String)`.
  - `CommandSpec { id, name, description, kind: CommandKind, modes: Vec<Mode>,
    default_keys: Vec<String>, menu: Option<String>, args: Vec<ArgSpec>,
    applies_to: Applicability }`, with serde.
  - `CommandKind::{Rewrite, Build, App}` and `Mode::{Home, Author, Select, Plot, Form, Menu}`.
  - `ArgSpec { name, label, kind: ArgKind }`, where `ArgKind` is one of:
    - `Choice { options: Vec<(String, char)>, default }`;
    - `Int { default, min, max }`;
    - `Vars`, whose default comes from `free_variables` (P5.1);
    - `Expr { optional }`.
  - `Applicability::{Always, NeedsEntry, NeedsExpression, NeedsRelation}`.
  - `Registry::builtin()` holds every id in interaction.md §3. This includes the Author-mode
    commands `author.accept`, `author.cancel` and `author.accept_simplify` (ADR 0026 §10).
  - `Registry::get`, `iter` and `display_name(id)`. `display_name` replaces `status.rs`'s match.
  - `choices_supported(&Capabilities)` leaves out the options the engine does not support
    (ADR 0019).
  - The option layout and defaults follow ADR 0019 and ADR 0024: Factor Rational, Approximate 6,
    Simplify Auto/Auto/Principal.
- **Tests:**
  - ids are unique;
  - default key sequences are unique per mode, and none is a prefix of another in the same mode;
  - every algebra, calculus and matrix command has its kind;
  - the defaults are as above;
  - the option letters are Derive's.
- **Acceptance:** `just test acas-commands`, `just lint`, `just deny`.
- **Commits:** `test(commands): specify the command registry`, `feat(commands): command
  registry`.

### P5.3a `AppState`, `Action`, `Effect`, `update()`: navigation and author
- **Status:** done (2026-12-05): 21 tests (`56578d7`, `da1d58f`). Refusals name the command
  (`Simplify: the entry is a comment`). `Session::origin_text` now takes `impl Fn(&str) ->
  String`, so the registry's names can be passed in.
- **Scope:** `crates/acas-commands/src/{state,action,effect,update}.rs`, `tests/update_nav.rs`.
- **Spec:**
  - `AppState { session, mode, highlight: Option<EntryId>, author: String, message, next_job }`.
  - It ports what `AkinoApp` does today:
    - `author.start`, `author.accept` and `author.cancel`;
    - after a parse error the mode stays Author;
    - `nav.prev`, `nav.next`, `nav.first` and `nav.last`;
    - after an append, the new entry is highlighted.
  - New: `entry.delete`, `edit.undo` and `edit.redo`.
  - Tests take the form "state S + action A ⇒ S′ + effects [E]".
- **Commits:** `test(commands): specify navigation and author actions`, `feat(commands): app
  state and update for navigation and author`.

### P5.3b `update()`: commands to effects
- **Status:** done (2026-12-05), split in two:
  - P5.3b, engine commands: 20 tests (`ac6cdb4`, `59b4177`). Solve uses the preferred variable,
    a system all its variables. Only the latest job is pending. A trailing `=` is stored as
    typed;
  - P5.3c, building commands and re-evaluate: 12 tests (`9acee11`, `828bde8`). With no variable,
    calculus uses `x` (P). Re-evaluating a typed entry parses its input again;
  - refactor `c50ee86` shares the result append and the command dispatch.
- **Scope:** `crates/acas-commands/src/{run,env,settings}.rs`, `tests/update_commands.rs`.
- **Spec:**
  - `eval_settings` moves here from the app.
  - The new `env_from(&Definitions) -> Env` sends the session's definitions (P4.7 left this to
    Phase 5).
  - `Run(id)` first checks applicability. If it fails, the status line gets a message and nothing
    else happens. Otherwise:
    - Rewrite on an entry (Simplify, Expand, Factor, Approximate) gives `RunEngine(job, req)` with
      the default arguments;
    - Solve gives `RunEngine` with the default variables;
    - Check gives `RunEngine`;
    - Build (calculus and matrix) appends the unevaluated node with P5.1's defaults, with no
      engine call;
    - an App command does its own state change.
  - `EngineDone(job, response)`:
    - an unknown or stale job is ignored;
    - otherwise it appends one entry per result, so Solve appends one per root (ADR 0024);
    - a note with no result goes to the status line ("No solutions found"), and a Check note is
      the reason;
    - an error becomes `"Name(#n): …"`;
    - provenance records the arguments in ADR 0026 §9's encoding.
  - `author.accept_simplify` (`Ctrl+Enter`) and a trailing `=` (ADR 0018) follow the accept with a
    Simplify.
  - `entry.reevaluate` (`R`) runs the source entry's provenance command and arguments again on its
    inputs, and appends the result (ADR 0021 §3).
  - A command whose effect belongs to Phases 6–8 sets "not available yet" (ADR 0026 §11).
  - Tests use `FakeEngine` responses fed in as `EngineDone`.
- **Commits:** `test(commands): specify running commands`, `feat(commands): commands to engine
  requests and entries`.

### P5.4 `acas-keys`: the key machine (new crate)
- **Status:** done (2026-12-05): 44 tests (`d63fd6b`, `ffac9d4`, refactor `7aa2638`). Events
  are press, release or text, as egui sends them. A key nothing binds after a prefix cancels it.
  Shift is not a chord class yet (Phase 7's `Shift+F7` will need it).
- **Scope:** `crates/acas-keys/{Cargo.toml,src/{chord,event,machine,whichkey}.rs}`,
  `tests/machine.rs`. It depends on `acas-commands` and needs only P5.2.
- **Spec (ADR 0017, S5 findings):**
  - `KeyEvent { key: Key, text: Option<String>, mods, repeat, pressed }` and `Key` are egui-free.
  - `KeyChord` matching is exact: plain (no modifier or Shift only), Ctrl, or Alt (#1). Ctrl+Alt
    is never a shortcut (#4).
  - Letters, digits, F-keys and navigation keys match by key; punctuation matches by text (#3).
  - A key that ran a command swallows its own `Text`, even when the text arrives a frame later. A
    key that did nothing passes its text on (#2).
  - Repeats run only navigation commands (#9).
  - Alt pressed and released with nothing between gives `menu.open` (#5).
  - `KeyMachine::feed(mode, &KeyMap, &KeyEvent)` returns one of
    `KeyOutcome::{Command(id), Pending(prefix), Unbound, Swallowed}`.
  - `Esc` cancels a pending prefix.
  - For which-key, `pending_children(prefix)` returns `Vec<(KeyChord, CommandId, name)>`; the popup
    comes in P6.6.
  - `KeyMap::defaults(&Registry)`.
- **Tests:**
  - the 22 tests in `crates/acas-app/tests/keys.rs`, ported;
  - prefix namespaces: `S` is Simplify and `C S` is Sum;
  - S5's Spanish-layout cases (`?`, `ñ`).
- **Acceptance:** `just test acas-keys`, `just lint`, `just deny`.
- **Commits:** `test(keys): specify the key machine`, `feat(keys): key machine`.

### P5.5 `acas-keys`: TOML key map merge
- **Status:** done (2026-12-05): 15 tests (`4708294`, `0e20608`, refactor `c57c73f`). A value may
  be a list of sequences. A key that does not parse keeps the command's defaults.
- **Scope:** `crates/acas-keys/src/keymap_toml.rs`, `tests/keymap_toml.rs`. It adds `toml`.
- **Spec (document-model §6, ADR 0026 §1):**
  - `KeyMap::merge(defaults, &str) -> (KeyMap, Vec<KeymapIssue>)`.
  - An override replaces the command's default keys, and `""` unbinds.
  - `KeymapIssue` is one of `UnknownCommand`, `BadChord`, `Conflict { mode, keys, a, b }` and
    `PrefixConflict`.
  - On a conflict the override wins and the default it clashes with is dropped (P).
  - Reading the file from the config directory comes with the preferences (P8.2).
- **Acceptance:** `just test acas-keys`, `just lint`, `just deny`.
- **Commits:** `test(keys): specify key map overrides`, `feat(keys): TOML key map merge`.

### P5.6 `acas-app`: egui adapter and effect runtime
- **Status:** done (2026-12-05): 16 app tests and 4 command tests (`a286b98`, `ddca80e`,
  `b360bc3`). `Action::EngineUnavailable` keeps the "engine not available" message. An empty
  answer reads `<Name>(#n): the engine gave no result`. `keys.rs`, the hard-wired `S` and
  `status.rs`'s names are gone.
- **Scope:** `crates/acas-app/src/{app,input,runtime,status}.rs`; delete `keys.rs`. In the tests:
  `simplify_key.rs` becomes `commands.rs`, `author.rs` is adapted, and `keys.rs` is removed (it
  was ported in P5.4).
- **Spec:**
  - The adapter takes `i.events` and turns each one into a `KeyEvent`. For each event it runs
    `feed`, then `update`, then the effects. It puts back only the events nothing handled.
  - It keeps the focus re-request (S5 #7) and Home mode's `move_focus(None)`.
  - The runtime runs `RunEngine` synchronously through the runner and feeds `EngineDone` back.
  - `AkinoApp` keeps the rendering: the entries, the author line and the status line.
- **Tests (kittest and `FakeEngine`):**
  - `S`, `E`, `F`, `X`, `K` and `L` send the right operations with the default arguments and the
    session's `Env`;
  - `C D` appends `diff(…)`;
  - `Del`, `Ctrl+Z` and `Ctrl+Y` work;
  - `Ctrl+Enter` on the author line accepts and simplifies;
  - a command letter in Author mode is typed into the line.
- **Acceptance:** `just test acas-app`, `just lint`.
- **Commits:** `test(app): specify keys through the registry`, `feat(app): egui adapter and
  effect runtime`.

### P5.7 Phase check
- **Status:** done (2026-12-06):
  - `just ci` green on Linux and on the Windows VM (at `9403ebf`);
  - the owner's live key test passed: every key in the checklist works;
  - simplify pass on the adapter: `2c39a91`.

  **Phase 5 done.**
- **Executor:** Claude, with the owner for the live test.
- **Spec:**
  - `just ci` on Linux and on the Windows VM.
  - The owner tests every Phase 5 key live on Linux and Windows:
    - `S E F X K L R`;
    - `C D/I/L/T/S/P` and `M …`;
    - `Del`, `Ctrl+Z/Y` and `Ctrl+Enter`;
    - the Spanish layout and AltGr.
  - Update the README status row and this section's statuses.
- **Commit:** `docs: record phase 5 done`.

---

## Phases 6–9

Each phase starts with a **mini-gate**: Claude details its steps to the Phase 2–5 level, the owner
approves, then `docs: detail phase N`. Phases 6–9 are detailed.

## Phase 6: app UX

Detailed at the Phase 6 mini-gate on 2026-12-06. The owner's decisions are in
[ADR 0027](adr/0027-phase-6-app-ux.md):

- inequalities and the `or`/`and` heads come after v1;
- a second engine command is refused while a job runs (a queue after v1);
- Phase 4 follow-ups 4 and 5 move to P9.6, follow-up 3 joins P6.7;
- the menus are interaction §4, with greyed items for later phases;
- every math command opens a form, as in Derive (`S Enter`);
- a form starts with the expression field `#n`;
- Enter runs the form from any field, focus starts on the first option field.

Phase 6 brings Derive's way of working to the Phase 5 command layer. The *Exploring Derive*
activities that v1 can do become acceptance scenarios (ADR 0021 §10).

- **Executor (every step):** Claude (tests) → vibe (implementation) → vibe `simplify`, unless the
  step says otherwise. Each vibe job stays in one crate.
- **Commits (every step):** `test(<crate>): specify …`, then `feat(<crate>): …` (or `fix(…)`), then
  optionally `refactor(<crate>): …`. A step with parts in two crates has these per part.
- **Acceptance:** `just test <crate>` for each crate the step touches, plus `just lint`. GUI steps
  end with the owner's live check, with screenshots in `.screenshots/p6.N-*.png`
  (development-workflow §7).
- **Waves** (parts joined by ∥ touch different crates or files):
  1. P6.0 ∥ P6.1a ∥ P6.9;
  2. P6.1b (needs P6.0);
  3. P6.7a ∥ P6.1c;
  4. P6.7b ∥ P6.2a;
  5. P6.3 (moved ahead of the forms at the owner's request, 2026-12-06: a running-job
     indicator);
  6. P6.2b ∥ P6.6;
  7. P6.2c;
  8. P6.8;
  9. P6.4;
  10. P6.5;
  11. P6.10;
  12. P6.11.
- **(P)** marks a detail Claude proposes and the owner confirms in the step's test commit.

### P6.0 Derive checks for Select, forms and Esc
- **Status:** done (2026-12-06): checks 18–24 in derive-reference §2d; checks 22–24 from the
  owner's screenshots, as AUTOTYPE cannot hold Ctrl. The owner kept ADR 0018 for Ctrl+Enter in
  Substitute (ADR 0027 §18).
- **Executor:** Claude, with `just derive`, before any test depends on the results. They go into
  derive-reference as §2d, checks 18 and up, each Unverified until a test pins it.
- **Spec:**
  - where Enter or `→` starts the selection in an entry;
  - the arrows at the edges: the last operand, an atom, function arguments, powers, fractions,
    matrices;
  - Ctrl+Enter in a calculus prompt and in a Substitute prompt: one entry or two, and the
    annotation;
  - what `Esc` does at each level, and during a computation;
  - the expression prompt given `#k` or a typed expression, and the annotation.
- **Commit:** `docs: derive checks for select and forms`.

### P6.1 Select mode
- **Needs:** P6.0.
- **P6.1a `acas-expr`** (Claude directly; smaller than a vibe spec). **Status:** done (2026-12-06):
  9 tests (`5d1c31a`, `dd1345d`). `Home`/`End` at an end stay put; the root has no siblings.
  - Scope: `crates/acas-expr/src/path.rs`, `tests/path.rs`.
  - `Path::last_child`, `first_sibling` and `last_sibling`, like the existing helpers.
  - Commits: `test(expr): specify path ends`, `feat(expr): path ends`.
- **P6.1b `acas-commands`:** **Status:** done (2026-12-06): 22 tests (`11d7b9b`, `9ea7ae9`,
  refactor `957b4cd`). `←` starts Select too (check 18). An atom entry selects the whole entry;
  `↑` at the whole entry leaves Select on the same entry (P). A whole-entry selection is recorded
  unprimed. Not covered: a Rewrite on a part whose source entry is deleted before the job ends
  appends the bare result.
  - Scope: `src/{state,update,run,build}.rs`, new `src/select.rs`, `tests/update_select.rs`.
  - `AppState.selection: Option<Path>`.
  - `select.start`, `select.exit`, `prev`, `next`, `up`, `down`, `first`, `last` and `all`, per
    interaction §3 and P6.0.
  - Rewrite on a selection runs the engine on the part, puts the result back with
    `Expr::replace_at` (it stays nested, ADR 0021 §2) and records `selection: Some(path)`.
  - Build on a selection uses the part alone and records the selection.
  - Afterwards the mode is Home and the whole new entry is highlighted (ADR 0027 §8).
  - `entry.reevaluate` replays the path on its input; a path that no longer exists gives
    `<Name>(#n'): the part is gone` (P).
  - `append_command` takes the selection.
  - Tests: the rows of derive-reference §2a as update tests (`Simplify(#1')`, `Dif(#1',a)`, Solve
    on a part with one entry per root).
  - Commits: `test(commands): specify select mode`, `feat(commands): select mode`.
- **P6.1c `acas-app`** (after P6.9). **Status:** done (2026-12-06): 5 tests (`188c8b8`,
  `3bc4443`, refactor `5585879`). In Select mode the row is not filled; only the part carries the
  selection colour, as in Derive. The list scrolls both ways and the selected part is scrolled
  into view. Owner's live check passed (part highlight, Expand on a part kept nested as
  `Expand(#1')`, long entries scroll sideways).
  - Scope: `src/{entries,app}.rs`, `tests/select.rs`.
  - The highlighted entry is rendered with the selection (`render(expr, Some(path), …)`).
  - The entry list also scrolls horizontally (`ScrollArea::both`), and the selected part is
    scrolled into view (P). Found in the P6.9 live check: a long number or expression cannot be
    seen whole today. Derive scrolled a wide expression with Ctrl+←/→ (derive-reference §2).
  - Test: Enter, the arrows, then `S` on `2+3+(x^2-1)/(x-1)` appends `2+3+(x+1)`.
  - Commits: `test(app): specify the selection highlight`, `feat(app): selection highlight`.
  - Owner live check: moving through `(a+b)^2 + (c+d)^2`.

### P6.7 Background engine and Esc cancel
- **Status:** P6.7a done (2026-12-06): 11 tests (`5a1d721`, `f5f5247`, `377bce0`, refactor
  `b3aedeb`). `job.cancel` is `Esc` in Home; in Select, `select.exit` cancels a running job first.
  A cancelled job reads `<Name>(#n): aborted`. Two Phase 5 engine tests were rewritten to answer
  each job before the next (a vibe workaround that let some second jobs through was rejected).
Before the forms, because it settles the busy state and `Esc` (ADR 0026 §3).
- **P6.7a `acas-commands`:**
  - Scope: `src/{state,run,update,action,effect}.rs`, `tests/update_engine.rs`.
  - `AppState::busy()` comes from the pending job.
  - A second engine command is refused with `computing… (Esc cancels)` (ADR 0027 §2).
  - `job.cancel` (`Esc` in Home or Select while busy; in Author, `Esc` still cancels the line)
    gives `Effect::CancelEngine(job)`.
  - A `Cancelled` reply sets `<Name>(#n): aborted` (Derive's message is `Aborted`, check 24),
    appends nothing and keeps the source highlighted.
  - Commits: `test(commands): specify busy and cancel`, `feat(commands): busy and cancel`.
- **P6.7b `acas-app`:** **Status:** done (2026-12-06): 6 tests (`c123fc2`, `7fcf095`, refactor
  `3352f1f`). An `EngineHost` thread owns the engine, made on the first job; the app keeps a
  request log (`AkinoApp::requests`) as tests can no longer borrow the engine. A worker that
  cannot start now shows at the first engine command, not when the window opens. Owner's live
  check passed (`9^9^9`: busy refusal, `Esc` → `aborted`, the 30 s limit).
  - Scope: `src/{runtime,app,worker}.rs`, `tests/common`, new `tests/background.rs`.
  - The engine runs on its own thread, joined by `mpsc` channels: `RunEngine` sends the job, each
    frame drains the replies and asks for a repaint while busy.
  - `CancelEngine` sets the job's `CancelToken` (`ProcessRunner` polls it every 10 ms).
  - The worker starts lazily (Phase 4 follow-up 3): on the first request, and after a cancel or a
    timeout the slot stays empty until the next one.
  - `Registry::restricted_to(&SymplexEngine::capabilities())` at start (ADR 0027 §15).
  - A test helper `run_until_idle` steps frames until no job is pending.
  - Tests: the UI answers keys during a slow fake job; `Esc` cancels it; a second `S` is refused;
    `tests/worker.rs` stays green with the real `ProcessRunner`.
  - Commits: `test(app): specify the background engine`, `feat(app): background engine and
    cancel`.
  - Owner live check: `9^9^9`, then `Esc`, on Linux and Windows.

### P6.2 Forms
- **Needs:** P6.1b and P6.7a.
- **P6.2a `acas-keys`:** **Status:** done (2026-12-06): 4 tests (`09b6de4`, `cd154ac`, Claude).
  `ChordClass::Shift` for Shift alone on a named key or an F-key; `Shift+↑` is no longer `↑`.
  - Scope: `src/{chord,keymap}.rs`, `tests/{chord,machine}.rs`.
  - Shift is a chord class for named keys (Tab, F-keys, arrows); a letter with Shift still matches
    as plain (ADR 0027 §11). `Shift+Tab` must parse as a key sequence.
  - The Form-mode bindings themselves come from the registry rows (`KeyMap::defaults` reads
    `default_keys`), so they arrive with P6.2b.
  - Commits: `test(keys): specify shift chords`, `feat(keys): shift chords`.
- **P6.2b `acas-commands`:**
  - Scope: new `src/form.rs`, `src/{spec,registry,update,args}.rs`, new `tests/update_form.rs`;
    `tests/update_engine.rs`, `tests/update_build.rs` and `tests/update_select.rs` are rewritten
    for forms.
  - `FormState { command, target_text, fields, focus }`, built from the `ArgSpec`s and
    `default_args`. Variable defaults come from the selection's free variables (derive-reference
    §2a).
  - `Action::FormEdit(field, text)` and the `form.*` commands, registered with their Form-mode
    keys (`Tab`, `Shift+Tab`, `Enter`, `Ctrl+Enter`, `Esc`). Enter runs from any field; focus
    starts on the first option field, or on the expression field when there is none; a choice
    letter picks and moves on (ADR 0027 §7).
  - The expression field takes `#k` or an expression. Applicability is checked at submit on the
    resolved target (ADR 0027 §13).
  - Each field is parsed with the session's parse context; a bad field keeps the form open with
    the error on it.
  - `form.submit_simplify` runs the command, then simplifies its result (D20). It appends **one**
    entry, and the origin reads `Simplify(Integrate(#1))` as Derive's `Simp(Int(#1,x))`
    (derive-reference check 22). How provenance records the outer Simplify without a file-format
    change is settled in the test commit (P: a `then` argument).
  - `author.insert_entry` and `author.insert_entry_paren` (`F3`, `F4`) give
    `Effect::InsertText(text)`: the highlighted entry or the selection, in canonical text.
  - `ArgKind::Bindings` and Substitute (ADR 0027 §10), `matrix.eigen` (variable `w`) and
    `matrix.rref` leave "not available yet".
  - Every math command opens its form (ADR 0027 §5). `entry.reevaluate`, `author.accept_simplify`
    and the trailing `=` still run without one (§14).
  - Ctrl+Enter on an engine command chains a Simplify job (ADR 0027 §20); a typed expression in
    the expression field appends only the result, recorded with no input and the `target`
    argument (§21, derive-reference check 25).
  - **Status:** done (2026-12-06). Loop 4: `1b156c3`, `f5264de`, refactor `2f6d478`; loops
    1–3: `3af97b1`, `4e5d471`, refactor `0047100`;
    `0355ee2`, `d62d06a`, `99741be`, refactor `a0a6198`; `a55d4de`, `31d6f12`, `3f1df73`. Loop 1
    also submits with the form's values (else every math command would stop working); loop 2
    took `#k`, the typed expression and re-evaluate with the recorded arguments. A refusal of
    applicability closes the form (as Derive opens no prompt then); a bad field or the busy
    refusal keeps it open. `Tab` wraps; a command while a form is open replaces it.
    `matrix.eigen` and `matrix.rref` needed nothing: they already built and Simplify evaluates
    them (P4.18b). Substitute on a part pre-fills its value with the part (P); variables are
    asked in alphabetical order (P).
  - Done in four loops (re-plan, 2026-12-06), each with its test and feat commits:
    1. **lifecycle:** `FormState`, opening, `form.next`/`prev`/`cancel`, `FormEdit`, choice
       letters, `return_mode`, the `form.*` rows;
    2. **submit:** the expression field, field parsing and errors, applicability, the busy
       refusal, `apply_command` with the form's args; the Phase 5 tests become `X Enter`;
    3. **Ctrl+Enter:** `then` and the chained Simplify; an `acas-session` part prints
       `Simplify(Integrate(#1))` and `Simplify(typed)` in `origin_text`;
    4. **F3/F4, Substitute and the matrix leftovers.**
- **P6.2c `acas-app`:** **Status:** done (2026-12-06): 13 tests (`f7de671`, `84ab429`). A
  focused field's default is selected, so typing replaces it (P, owner confirmed); the focused
  field's label is highlighted (found in the live check: a choice row has no caret). After a
  command key that types nothing, the key machine's text swallow is reset. Owner's live check
  passed (defaults, `F R`/`F T`, Tab, Ctrl+Enter, F3 in a field, Substitute on an entry and a
  part, the Spanish layout).
  - Scope: new `src/form.rs`, `src/{app,runtime}.rs`, `tests/{commands,worker,select,background}.rs`
    (adapted), new `tests/form.rs`.
  - A form panel above the author line (a bottom panel, not a popup or a modal: ADR 0027 §19):
    one `TextEdit` per text field, a choice field as a row with the current option marked.
  - `InsertText` goes in at the caret of the focused field or of the author line.
  - Tests: every form completes with Enter alone; Ctrl+Enter; F3 and F4 in the author line and in
    a field; `F R Enter`; Substitute on a part and on a whole entry.
  - Commits: `test(app): specify forms`, `feat(app): forms`.
  - Owner live check: the keystroke recipes of P6.10, and the Spanish layout in a field.

### P6.6 Which-key popup
- **Status:** done (2026-12-06): 8 tests (`924c3b7`, `637ff3f`). The labels never wrap (owner's
  live check: `D Differentiate` wrapped onto two lines). Owner's live check passed.
- **Scope:** `crates/acas-app`: new `src/whichkey.rs`, `src/app.rs`, `tests/whichkey.rs`.
- **Spec:** after a prefix has been pending for 300 ms (P), a small floating area just above the
  status line, which never takes the focus (ADR 0027 §19, P), lists its continuations
  from `KeyMap::continuations` (`D Differentiate`, `I Integrate`, …). It closes on the next key or
  `Esc`.
- **Commits:** `test(app): specify the which-key popup`, `feat(app): which-key popup`.

### P6.3 Status line
- **Status:** done (2026-12-06): 10 + 5 tests (`8e8259d`, `1ee6059`, `f7fb948`, `793890d`,
  `e33acf8`, refactors `403bef2`, `e95474f`). Messages have a kind (`Info` / `Error`). The time
  part uses Derive's wording: `computing… 1.2 seconds`, `Compute time: 0.3 seconds`; none after
  a cancelled job. The engine host owns the job clock. Owner's live check passed (the running
  time, `aborted` in the error colour, `Compute time: 0.0 seconds`).
- **Scope:** `crates/acas-commands`: `src/state.rs`, new `src/status.rs`, and every file that sets
  the message (`src/{update,run,select,form}.rs`), `tests/status.rs`; then
  `crates/acas-app/src/status.rs`.
- **Spec:**
  - `StatusLine { mode, settings, origin, message: Option<Message>, busy, compute_time }`, with
    `Message { kind: Info | Error, text }`.
  - The app draws three parts: the mode and settings (`HOME · char · normal · real · rad`); the
    message, or else the highlighted entry's origin (`Simplify(#3')`); `computing… 1.2 s` while
    busy, or `Compute time: 0.3 s` as in Derive.
- **Commits:** `test(commands): specify the status line`, `feat(commands): status line`,
  `feat(app): three-part status line`.

### P6.8 Error display
- **Status:** done (2026-12-06): 8 tests (`7dc5741`, `6decc63`), with both Phase 6 follow-ups
  below. The caret moves to the error only on a failed `Enter` (P); the underline goes with the
  next edit. Rows are sized from the formula's real ink (the glyph boxes), as the reported
  ascent/descent of a deep stacked fraction was short. Owner's live check passed (caret and
  underline on `2+*3`, the status gap, `a/(b/(c/(d/e)))/33` inside its row).
- **Needs:** P6.3 (the `Message` type).
- **Scope:** `crates/acas-app`: `src/{author,form,status}.rs`, new `tests/errors.rs`.
- **Spec:**
  - a parse error on the author line puts the caret at the error and underlines the span, with the
    hint below (as Derive put the cursor where the error was);
  - a form field's error shows under the field;
  - engine errors and refusals use the error style;
  - a message clears on the next command, as today.
- **Commits:** `test(app): specify error display`, `feat(app): error display`.

### P6.4 Menus
- **Status:** done (2026-12-06): menus, availability
  and the menu commands in `acas-commands` (`5a06ed7`, `de9c5cf`, refactor `1fe8a62`); the menu
  bar in `acas-app` (`2c7a5b8`, refactor `f8f9822`), math zoom (`2a9fbf2`, refactor `ec5c5cc`)
  and the keys next to the items (`KeyMap::keys`, `a49db69`). Decisions (P): Algebra gains Check, the
  Matrix item reads `Eigenvalues`; `app.quit` is `Ctrl+Q`; an item's mnemonic is its command's
  own key letter when the label has it (`soLve`), else the label's first free letter; a zoom
  step scales the math by 10 %, from −4 to +8 steps, with no default keys; Esc in a submenu goes
  back one level. Owner's live check passed on Linux (F10, Alt, Alt+letter, submenus, zoom,
  the keys) and on Windows; screenshots `.screenshots/p6.4-*.png`.
- **Scope:** `crates/acas-commands`: `src/registry.rs` (menu paths, new App ids, the session
  toggles), `src/update.rs`, `tests/registry.rs`; then `crates/acas-app`: new `src/menu.rs`,
  `src/app.rs`, `tests/menu.rs`.
- **Spec (interaction §4, S5 #8, ADR 0017 §6):**
  - the bar is built from `CommandSpec.menu`, in §4's order, with each item's active key;
  - `Alt` alone or `F10` opens it; `Alt+letter`, `←`/`→` between menus, mnemonics, and `Esc` one
    level back are our layer;
  - items of later phases are greyed and show "not available yet". Today that text is a fallback
    arm in `update.rs`, so the registry gains a queryable `available` flag (or
    `Registry::is_available(id)`) that `update`, the menus and the palette (P6.5) all read;
  - the item → command table is interaction §4; new App ids: `session.save_as`, `app.quit`,
    `entry.copy_text`, `view.plot_pane`, `view.zoom_in`, `view.zoom_out`, `view.theme`,
    `session.input_mode`, `session.multiplication`, `session.domain`, `session.angles`,
    `session.declare`, `help.about`;
  - the Session submenus (▸) list each setting's values and picking one sets it, with undo; the
    four `session.*` commands, from the keys or the palette, cycle the value; zoom changes the
    math size.
- **Commits:** `test(commands): specify menu commands`, `feat(commands): menu commands`,
  `test(app): specify the menu bar`, `feat(app): menu bar`.
- Owner live check: every menu by keyboard on Linux and Windows.

### P6.5 Command palette
- **Status:** done (2026-12-07): the matcher (`3d43032`, `37022eb`), the palette's state and
  mode (`5af9226`, `76f601f`, `0bad4de`, refactor `12c04a8`) and the panel (`093bb3e`,
  `3e87483`, refactor `e148f85`). Decisions (P): the candidates are every command with a menu
  item plus the other Home/Select commands, except `nav.*`, `select.*`, `menu.*`, `palette.*`
  and `job.*`; greyed commands are listed and refused, the palette staying open; matching is on
  the display name, ignoring case, registry order within a rank; a new `Mode::Palette` with its
  own key commands (`palette.next`/`prev`/`run`/`close`); ↑/↓ stop at the ends; a row shows the
  path as `Calculus ▸ Integrate…`; at most 15 rows. A Ctrl chord no longer swallows the next
  typed letter. Owner's live check on Linux passed; screenshots `.screenshots/p6.5-*.png`.
- **Scope:** `crates/acas-commands`: new `src/palette.rs`, `tests/palette.rs`; then
  `crates/acas-app`: new `src/palette.rs`, `tests/palette.rs`.
- **Spec:**
  - `Ctrl+P` opens it; our own matcher ranks a prefix first, then a word start, then a subsequence
    (ADR 0027 §16);
  - each row shows the name, the keys and the menu path;
  - Enter runs the command or opens its form; greyed commands cannot run.
- **Commits:** `test(commands): specify palette matching`, `feat(commands): palette matching`,
  `test(app): specify the palette`, `feat(app): command palette`.

### P6.9 Per-frame cost
- **Status:** done (2026-12-06): 7 tests (`25176b3`, `74546b0`, refactor `765e61c`). A
  `LayoutCache` keyed by `(EntryId, Option<Path>)` with a layout counter (`AkinoApp::layouts`);
  the author preview is cached by text and entry count; `show_viewport` paints only visible rows
  (every entry is laid out once, for the row heights); one dirty rect per atlas page. "Parse the
  glyph font once" was dropped: each glyph is rasterised once (atlas cache) and `FontRef::new`
  only reads the table directory. A comment row is sized as one line. The owner's live check
  found the visible rows taken from the screen clip rect instead of the scroll viewport (rows
  missing once scrolled); fixed with a test (`7ff6662`, `278c0da`), and the live check then passed
  (scroll, `Home`/`End`, arrows, labels on the baseline).
Found by the Phase 2 simplify review, 2026-12-04. Today every repaint (a mouse move, a caret blink)
does work that grows with the session.
- **Scope:** `crates/acas-app`: `src/{entries,app,author,atlas,fonts}.rs`, `tests/entry_rows.rs`.
- **Spec:**
  - entries never change after they are appended (C4), so keep a `DisplayList` per
    `(EntryId, Option<Path>, font size)`; the selection is part of the key, so the Select
    highlight never shows a stale list;
  - draw only the visible rows (`ScrollArea::show_viewport` with cached row heights, P;
    `show_rows` needs equal heights);
  - parse the author preview once per edit;
  - one `set_partial` per atlas page per frame instead of one per new glyph, and parse the glyph
    font once (let `LoadedFont` serve the painter and the rasteriser, one font id).
- **Acceptance:** also a test that a repaint with many entries lays out none of them again.
- **Commits:** `test(app): specify the layout cache`, `feat(app): layout cache and visible rows`.

### Phase 6 follow-ups (found during the phase)
- **Status:** both done in P6.8 (`6decc63`).
- **The top of a very tall formula is cut** (owner's P6.9 live check, 2026-12-06): in a deep
  stacked fraction such as `a/(b/(c/(d/…)))/33`, the top glyph pokes out of the highlighted row's
  fill. The formula's ascent (from `formulary`'s layout) may be short for nested fractions, or
  the row height may drop part of it. Check later with a test on the row rect against the glyph
  meshes' bounds.
- **The status line's middle text runs into the settings** (owner's P6.3 live check,
  2026-12-06): `… · real · rad typed`, `… · rad Simplify(#2)`. In the normal colour the origin
  reads as one more setting. Set it apart gently: a wider gap or a thin separator between the
  left and middle parts of `crates/acas-app/src/status.rs` (`show`). Fold it into P6.8, which
  touches the same file.

### Phase 6 follow-ups (owner's P6.4 live check, 2026-12-06)
- **Status:** open; none blocks Phase 6. Moved to Phase 9 at the Phase 7 mini-gate (ADR 0028).
- **A click on an entry highlights it**, as the arrows do.
- **A visible multiplication between word variables:** in Word input mode `mass*acceleration`
  prints as `massacceleration`, which reads as one name. Print a multiplication sign (or a
  space) between two multi-letter names.
- **`Ctrl` + mouse wheel zooms the math** in the entry list (`view.zoom_in` / `view.zoom_out`).
- **Edit ▸ Author expression** (`A`), so the menu also offers the way into the author line.
- **The author line's hint shows only in Author mode:** `Enter: append · Esc: cancel` shown in
  Home or Menu mode reads as if `Enter` authored.
- **A click on the author line enters Author mode** (the owner tried it by instinct, several
  times).
- **The highlight leaves the part after a command on it** (Windows check): Expand on `#1'`
  appends the result and highlights the whole new entry, so the next command on the same part
  must select it again. Check in Derive (`just derive`) where its cursor goes, and follow it
  (ADR 0020).
- **CPU use rises while the mouse moves over the window** (owner, 2026-12-07). egui repaints
  on every pointer move, so some is expected; measure the frame time and check that nothing
  asks for a repaint every frame when idle.
- **The palette shows at most 15 rows**, so with a broad query `↓` can choose a row below the
  last one shown (P6.5). Scroll the list to keep the chosen row visible.
- **A greyed palette row looks available when chosen**: the selection fill hides the greyed
  text (P6.5 live check). Draw the chosen greyed row greyed too.

### Phase 6 follow-ups (Claude's /simplify review of Phase 6, 2026-12-07)
- **Status:** open, moved to Phase 9 at the Phase 7 mini-gate (ADR 0028), except `F10` in Plot
  mode (P7.10). The review's behaviour-preserving fixes were applied (`1f16b48`, `2429719`,
  `010e645`, `2ba669a`); these were left, as too deep for a cleanup
  pass, risky, or needing test changes.
- **The menu keys bypass the key machine.** `acas-app/src/menu.rs` handles `Alt` alone, `F10`,
  `Alt+letter`, `Esc` and the mnemonics before the machine, so the machine's Alt-alone rule,
  the registry's `menu.open` (`F10`) and `menu.close` (`Esc`) bindings never fire and cannot be
  rebound, and the menu layer keeps its own swallow and text rule. Route these keys through the
  machine (Menu mode consuming unbound keys like Home; `Alt+letter` as bindings; Esc one level
  back as the effect of `menu.close`), leaving the app only the egui popup plumbing.
- **The author line is parsed twice on a failed accept.** `update()` drops the parse error and
  the app parses the line again to mark it (`app.rs` `mark_parse_error`, matched by command
  id). Keep the error in the state, or return it as an effect.
- **A choice field's letters are routed in the key adapter** (`app.rs` `feed_key`): let the
  form panel's choice row take its own text, as the text fields do.
- **Registry flags instead of id lists:** the palette's candidates (`EXCLUDED_PREFIXES`) and the
  engine commands (`ENGINE_COMMANDS`, plus `entry.reevaluate` refused while busy) could be
  `CommandSpec` fields.
- **Per-frame caches:** the status line, the entry rows' geometry (every entry is walked each
  frame) and the palette's matches are recomputed every frame; cache them with care for
  invalidation. `EntryRows`' box cache could live in `LayoutCache` next to the list.
- **Test-only state in the app:** `EngineHost` keeps every request for `AkinoApp::requests`,
  growing for the app's life; `AkinoApp<E>`'s type parameter only feeds `PhantomData` now.
  Both need test-helper changes.

### P6.10 *Exploring Derive* scenarios
- **Status:** done (2026-12-07): 10 scenarios (`5aa7ef8`), all green with the real symplex
  engine on the first run, so no fix loop. The Factor-on-a-part recipe below was wrong: a typed
  `(a^2+2a b+b^2) + (c+d)^2` is one flat sum, so it has no first sum to select. Derive's entry
  #21 in derive-reference §2a came from an Expand on a part, whose result stays nested. The
  scenario does that: Expand `(a+b)^2` in `(a+b)^2 + (c+d)^2` (`Expand(#1')`), then Factor the
  nested sum (`Factor(#2')`).
- **Executor:** Claude (the tests are the step).
- **Scope:** `crates/acas-app/tests/scenarios.rs`, kittest with the real symplex engine.
- **Spec** (derive-reference §9, what v1 can do):
  - guess and check: `38*42 = 1596`, then `K Enter`;
  - `38*42 =` stores the value;
  - simplify only a part: `2+3+(x^2-1)/(x-1)` → `2+3+(x+1)`, `Simplify(#1')`;
  - Factor on a part: select the first sum of `(a^2+2a b+b^2) + (c+d)^2`, then `F Enter`, gives
    `(a+b)^2 + (c+d)^2`, `Factor(#1')` (derive-reference §2a);
  - a non-default option letter: `7x+21z-35y`, then `F T Enter` (Factor Trivial);
  - `x^2-5x+6=0` by `L Enter` (two entries) and by Factor;
  - Integrate with Ctrl+Enter;
  - substitute without simplifying, then simplify ("slow motion");
  - F3, edit one number, Enter ("edit, don't retype").
  - No `VECTOR`, no Build and no plots: they are not in v1.
- **Commit:** `test(app): exploring derive scenarios`.

### P6.11 Phase check
- **Status:** done (2026-12-07): `just ci` green on Linux and on the Windows VM. On the VM two
  worker tests first stalled past `settle`'s 5 s limit when run in parallel (one at a time they
  passed); the limit is now 30 s (`1d65530`). The owner's live test of every Phase 6 key passed
  on Linux and Windows. **Phase 6 done 2026-12-07.**
- **Executor:** Claude, with the owner for the live test.
- **Spec:**
  - `just ci` on Linux and on the Windows VM;
  - the owner tests every Phase 6 key live on Linux and Windows: Select, forms, menus, palette,
    which-key, `Esc` cancel on `9^9^9`, and the Spanish layout in forms;
  - update the README status row and this section's statuses.
- **Commit:** `docs: record phase 6 done`.

## Phase 7: plotting

Detailed at the Phase 7 mini-gate on 2026-12-07. The owner's decisions are in
[ADR 0028](adr/0028-phase-7-plotting.md):

- a curve plots the expression as written, with definitions expanded and no engine (Derive); a
  preference (P8.2) can switch to "engine-simplified first";
- a curve keeps a copy of its expression plus the source entry id;
- the first `P` opens the pane Beside; View ▸ Show/hide plot pane cycles Beside → Under → hidden;
- the options form has no colours; curves take a fixed palette in order.

- **Executor (every step):** Claude (tests, plus `todo!()` stubs for new signatures) → vibe
  (implementation) → vibe `simplify`, unless the step says otherwise. Each vibe job stays in one
  crate.
- **Commits (every step):** `test(<crate>): specify …`, then `feat(<crate>): …`, then optionally
  `refactor(<crate>): …`.
- **Acceptance:** `just test <crate>` for each crate the step touches, plus `just lint`. GUI steps
  end with the owner's live check, with screenshots in `.screenshots/p7.N-*.png`.
- **Waves** (parts joined by ∥ touch different crates or files):
  1. P7.0 ∥ P7.1 ∥ P7.2 ∥ P7.3;
  2. P7.4 ∥ P7.8;
  3. P7.5 ∥ P7.9a;
  4. P7.6 ∥ P7.7 ∥ P7.9b;
  5. P7.9c, then P7.9d;
  6. P7.10;
  7. P7.11.
- **(P)** marks a detail Claude proposes and the owner confirms in the step's test commit.

### P7.0 Derive checks for plotting
- **Status:** checks 26–33 in derive-reference §2e from the headless runs (2026-12-07): the
  cross starts at (1, 1), F9 in / F10 out ×2 around the centre, Center on the cross, two
  variables are a 3D plot. Check 33 lists what waits for the owner's VGA screenshots.
- **Executor:** Claude, with `just derive`; the owner for what AUTOTYPE cannot press (Shift and
  F-keys), from screenshots. They go into derive-reference as §2e, checks 26 and up, each
  Unverified until a test pins it.
- **Spec:**
  - what `P` does on `x^2`, `y=x^2`, `x^2+y^2=1`, a solvable `u=v`, `[cos t, sin t]` (the min/max
    prompt and its −π..π default), an expression in `a` alone and one in `a, b`;
  - the default ranges and scale; where the cross starts; its step (arrows, PgUp);
  - the zoom factor of F9/F10; Center; what `Esc` does;
  - trace and Up/Down between curves; the Delete keys;
  - the status line (`Cross x: y:  Scale`).
- **Commit:** `docs: derive checks for plotting`.

### P7.1 `egui_plot` check
- **Status:** passed (2026-12-07), 7 kittest checks in `spikes/s7-egui-plot/tests/plot.rs`:
  bounds set every frame are the ones drawn; with drag, zoom, scroll, boxed zoom and double-click
  reset off, egui_plot changes nothing itself; our drag, wheel (raw `MouseWheel` events, one
  notch = one step; `smooth_scroll_delta` spreads a notch over frames) and click work through
  `PlotTransform` (`dvalue_dpos`, `value_from_position`); the curve's path lies in the frame;
  grid off draws fewer shapes. With `data_aspect` the drawn bounds differ from the requested
  ones (egui_plot widens one axis), so the app must read the drawn bounds back
  (`transform.bounds()`) for the one-pixel cross step and the view it saves. Owner's live
  check passed (keys, mouse, zoom down to 0.001 per tick). For P7.10: egui_plot draws its own
  hover lines at the pointer (turn them off) and lists the cross's two lines in the legend
  (leave them out of it).
- **Executor:** Claude, a throwaway spike `spikes/s7-egui-plot`.
- **Spec:** `egui_plot = "=0.39.0"` (the release on egui 0.38). Show:
  - bounds driven every frame from our own state;
  - its own drag, zoom and scroll off, with drag, wheel and click read from the response;
  - a `Line` and a cross (`VLine` + `HLine`); grid on/off; `data_aspect`;
  - kittest finds the line shapes inside the pane's rect;
  - `just deny` passes with the dependency.
  If it fails, the app draws its own axes (plotting.md §2). The owner runs
  `just spike s7-egui-plot` once and sends a screenshot.
- **Commit:** `spike: egui_plot with external bounds`.

### P7.2 `acas-keys`: `+` and repeats
- **Status:** done (2026-12-07): 3 tests (`b66c318`, `dde71bd`).
- **Executor:** Claude directly (smaller than a vibe spec).
- **Scope:** `src/{chord,keymap}.rs`, `tests/{chord,keymap}.rs`.
- **Spec:** `KeyChord::parse("+")` and `"Shift++"` give the text trigger `+` (today `split('+')`
  fails); `keymap::repeats` includes `plot.cross_*` and `plot.zoom_*`.
- **Commits:** `test(keys): specify plus and plot repeats`, `feat(keys): plus and plot repeats`.

### P7.3 `acas-plot`: the evaluator
- **Status:** done (2026-12-07): 23 tests (`53b24c5`, `553e91e`, refactor `f34df6a`).
- **New crate** `crates/acas-plot`, depending on `acas-expr` only. Claude writes the skeleton
  with the tests.
- **Scope:** `Cargo.toml`, `src/{lib,eval,error}.rs`, `tests/eval.rs`.
- **Spec:**
  - `compile(expr: &Expr, vars: &[Name], angle: Angle) -> Result<Compiled, PlotError>` and
    `Compiled::eval(&self, args: &[f64]) -> f64`;
  - numbers (`Int`, `Rational`, `Decimal`), `pi`, `e`; `Add`, `Neg`, `Mul`, `Div`, `Pow` (a real
    odd root of a negative base: `(-8)^(1/3) = -2`, P); `Factorial` of a non-negative integer;
  - `sqrt exp ln log` (one or two arguments, as acas-symplex reads them), `abs sign floor ceil`,
    the trigonometric and hyperbolic functions and their inverses, `max min mod`;
  - refused with `PlotError` (`cannot plot erf`): `erf gamma comb gcd lcm`, `i`, `inf`, the
    calculus heads, unexpanded `Call`s, vectors, matrices, `Opaque`, nested relations, a free
    variable not in `vars`;
  - degrees as in `acas-symplex/src/context.rs`: the arguments of `sin cos tan cot sec csc`
    × π/180; inverse and hyperbolic functions unchanged;
  - `mod(a, b)` = `a − b·floor(a/b)`, the sign of the divisor (P); a huge integer is `±inf`, not
    an error;
  - domain errors give `NaN`.
- **Tests:** relative tolerance 1e-12, no float snapshots (CI also runs on Windows).
- **Commits:** `test(plot): specify the evaluator`, `feat(plot): f64 evaluator`.

### P7.4 `acas-plot`: what can be plotted
- **Scope:** `src/{classify,view}.rs`, `tests/classify.rs`.
- **Spec:** `classify(expr) -> Result<CurveKind, PlotError>` with `Explicit { f, var }`,
  `Parametric { x, y, param }`, `Implicit { f, x, y }`; the `View` and `Polyline` types. Rules
  (ADR 0028 §5, checked in P7.0): no free variable → a horizontal line; one variable → explicit;
  `y = f(x)` or `f(x) = y` → explicit; another `u = v` with at most two variables → implicit
  `u − v` (with `y` as the second variable when there is one); `x` horizontal when present, else
  the first in alphabetical order; a 2-vector with one variable → parametric. Refused, as
  `cannot plot …`: an expression in two variables (`a surface`: Derive plots it in 3D,
  derive-reference §2e), three or more variables, inequalities, definitions, a numeric 2-vector
  (`a point`, later), other vectors and matrices.
- **Status:** done (2026-12-07): 13 tests (`32ffe50`, `7e489ed`, refactor `a45a677`). vibe's
  first try rewrote `y = x + y^2` to fit a wrong test point; the test was fixed instead.
- **Commits:** `test(plot): specify curve kinds`, `feat(plot): curve kinds`.

### P7.5 Explicit adaptive sampler
- **Status:** done (2026-12-07; `84e700e`, `febb6d1`, refactor `cce428f`): 12 tests: points exactly on the curve, x
  increasing, visible segments at most 8 px, cuts at poles and domain gaps, at most 20 points
  per pixel column.
- **Scope:** `src/explicit.rs`, `tests/explicit.rs`.
- **Spec (plotting.md §4):** `sample_explicit(&Compiled, &View, px: (u32, u32)) ->
  Vec<Polyline>`; about `px.0 / 2` uniform samples, subdivided where the angle or the pixel length
  of a segment is large, with a depth limit and a point budget; a break where a value is not
  finite, or jumps far beyond the view with the slope changing sign.
- **Tests (properties):** `x^2` on the curve and spanning the view; `1/x` two polylines, no
  segment across 0; `tan x` one polyline per branch; `sin(1/x)` within the budget; `sqrt x`
  nothing left of 0; a constant.
- **Commits:** `test(plot): specify explicit sampling`, `feat(plot): explicit sampler`.

### P7.6 Parametric sampler
- **Status:** done (2026-12-07): 7 tests (`29b6a13`, `c6f2f54`, refactor `f66a282`); a pole in
  x cuts the curve too; the shared core lives in `src/adaptive.rs`.
- **Scope:** `src/parametric.rs`, `tests/parametric.rs`.
- **Spec:** the same adaptive core over `t ∈ [a, b]`.
- **Tests:** `[cos t, sin t]` closed with radius 1; `[t, 1/t]` broken at the pole; `[x, sin x]`
  on −π/2..π/2.
- **Commits:** `test(plot): specify parametric sampling`, `feat(plot): parametric sampler`.

### P7.7 Implicit contouring
- **Status:** done (2026-12-07; `29b6a13`, `9cc1f4f`, refactor `f66a282`): 7 tests; points within a cell of the curve (by
  `|F|/|∇F|` where the curve is not a circle), a closed curve ends at its first point.
- **Scope:** `src/implicit.rs`, `tests/implicit.rs`.
- **Spec:** marching squares on cells of about 4 px, cells with a sign change refined once,
  segments joined into polylines, bounded effort. Synchronous; the app caches it per view (P). A
  background thread is a follow-up if P7.10 measures a need.
- **Tests:** the circle is one closed polyline within a cell of radius 1; the lemniscate
  `(x^2+y^2)^2 = 2(x^2-y^2)` passes through the origin; `x y = 1` two branches;
  `x^2+y^2 = -1` nothing.
- **Commits:** `test(plot): specify implicit contouring`, `feat(plot): implicit contouring`.

### P7.8 `acas-session`: plots in the session and the file
- **Status:** done (2026-12-07; `67ee459`, `19ceb61`, refactor `907a9eb`): 21 tests in
  `tests/plot.rs` and the golden `v1-plot.acas`. A parametric
  range is kept as two expressions as typed (`-pi`, `pi`), so the document stays `Eq`; the
  default view is −5..5 on both axes with a grid (P).
- **Scope:** `src/{plot,session,file,lib}.rs`, `tests/{plot,file,roundtrip}.rs`, new fixture
  `tests/fixtures/v1-plot.acas`.
- **Spec (ADR 0028 §2, §7–9):**
  - `Curve { expr: Expr, source: Option<EntryId>, range: Option<(f64, f64)> }` in `Document`:
    adding, removing and clearing curves is undoable;
  - `PlotView { x, y, lock_aspect, grid }` and `PanePlace::{Beside, Under, Hidden}` in `Session`,
    outside the undo snapshots: saved, not undone;
  - one plot per session; the curve kind is classified again from `expr`, not stored;
  - the file: `"plots": [{ "curves": [{ "expr": "x^2", "source": 3 }], "view": {…},
    "pane": "beside" }]`, written only when the plot is not the default (format version 1, the
    golden file unchanged); a malformed `plots` gives `FileError::Plot`.
- **Tests:** `tests/file.rs`' unknown-field test uses another field name; the new fixture round
  trips.
- **Commits:** `test(session): specify plots`, `feat(session): plots in the session and file`.

### P7.9 `acas-commands`: plot commands and Plot mode
- **Status:** done (2026-12-07): loop a (`d19d2f9`, `c2e194b`, refactor `5ff10de`), b
  (`1a81cee`, `5bd2726`), c (`b6902bd`, `2dc89de`), d (`f789085`, `47f1088`), refactor into
  `src/plot/` (`bdca873`). Three vibe workarounds of test gaps were replaced: the Plot keys kept
  out of `Registry::iter` (so the key map never bound them), a dummy undo step, and forms
  submitted by any other key.
`acas-commands` gains a dependency on `acas-plot`. Four loops, each with test and feat commits.
- **Scope:** `src/{registry,menu,update,state,action,form,status}.rs`, new `src/plot.rs`,
  `tests/update_plot.rs`, `tests/{update_form,status,registry,menus}.rs`.
- **a. `plot.add`, `plot.clear`, `view.plot_pane`, `plot.exit`:** (tests written: 17 in
  `tests/update_plot.rs`; `P`, the pane toggle and Clear plot also work in Plot mode, P; `P`
  clears the selection; plotting is not refused while a job runs) out of `LATER_PHASES`. `P` takes
  the target (`select::command_target`), expands it (`env_from(defs).expand`), checks it with
  `classify` and `compile` in the session's angle unit, adds the curve (a parametric one on
  −π..π until loop c), shows the pane Beside if it is hidden and enters `Mode::Plot`. Errors read
  `Plot: cannot plot erf`. `Esc` goes back to Home.
- **b. Plot-mode keys** (tests written: 25 in `tests/plot_mode.rs`. From the Derive runs: F9
  zooms in and F10 out, ×2 around the view's centre, not the cross; the cross starts at (1, 1);
  `C` centres on the cross. P: F7/F8 vertical in/out and Shift+F7/F8 horizontal, until the
  owner's screenshot; parametric trace starts at the middle of the range and steps it by
  range/width; `Trace: no curves`; a click enters Plot mode; coordinates show 4 significant
  digits) (interaction §3, mode const `PLOT`): arrows move the cross one pixel
  (`Shift` ×10); `F10`/`+` and `F9`/`-` zoom both axes around the cross, `F8`/`F7` vertically,
  `Shift+F8`/`Shift+F7` horizontally, by P7.0's factor; `C` centre, `R` reset, `Del` remove the
  current curve; trace `F3`/`T` with `Tab` between curves (explicit: the cross follows `f(x)`;
  parametric: steps in `t`; implicit: `Trace: not for implicit curves`, P). Actions
  `PlotResized(w, h)` (for the pixel step), `PlotPan`, `PlotZoomAt`, `PlotSetCross` (mouse). The
  status line's middle part in Plot mode: `Cross x: 1.25 y: 0.5`, and `Tracing #3`.
- **c. Forms for App commands** (tests written: 14 in `tests/plot_forms.rs`; P: the bounds
  show as Rust prints them (`-5`, `1.5`), the choices are No/Yes, a bad bound or min ≥ max puts
  the error on the field (`must be more than y min`), the options are not an undo step, the
  range form's fields are `t min`/`t max` after the parameter): a `FormState` without the expression field; `submit` hands App
  commands to a handler. `plot.options` (`O`, Plot menu): x and y min/max as expressions
  (`-pi`), evaluated with `compile`; aspect lock Off/On; grid On/Off; min ≥ max keeps the form
  open with the error on the field. A parametric `P` opens a t min/max form (−π..π).
- **d. Simplify first** (tests written: 7 in `tests/plot_simplify.rs`; nothing is appended to
  the entries; a 2-vector asks for its range after the reply; an unplottable target is refused
  before the job) (ADR 0028 §1): `AppState.plot_simplify` (default false); when set, `P`
  sends a Simplify job on the expanded expression and the reply adds the curve; refused while
  busy like any engine command.

### P7.10 `acas-app`: the plot pane
- **Status:** done (2026-12-07; `cd0408c`, `82a7db4`, refactor `3a9b684`; aspect lock
  `2b72be4`, `5dcb4b5`). `egui_plot` drew dense runs as a band, so lines set
  `allow_band(false)`. Tests: 3 passed early, as the Plot-mode keys,
  `F10` included, already reach the key machine once the mode is Plot. Accessors
  `AkinoApp::plot_rect`, `samples` (stubs) and `plot_state`.
- **Scope:** new `src/plot.rs`, `src/{app,menu,status,lib}.rs`, `Cargo.toml`, new
  `tests/plot.rs`.
- **Spec:**
  - `Panel::right` or `Panel::bottom` by the pane's place, before the `CentralPanel`; `egui_plot`
    or our own axes (P7.1); bounds from the session view;
  - the mouse sends the P7.9b actions (drag pans, wheel zooms, click places the cross); a click in
    the pane enters Plot mode;
  - polylines cached by (curves, view, pane size); the cross; grid and aspect lock; a text legend
    with each curve's colour, `#n` source and canonical text (a typeset legend after v1);
  - in Plot mode `menu.rs` leaves `F10` to the key machine (ADR 0028 §10).
- **Tests:** `P` on `x^2` shows the pane and its lines; `F10` zooms, not the menu; `Esc` → Home;
  `view.plot_pane` cycles; a repaint without a change samples nothing (a counter, as in P6.9).
- **Commits:** `test(app): specify the plot pane`, `feat(app): plot pane`.
- **Owner live check:** every plot key and the mouse, Beside and Under, `1/sin x` without
  vertical lines.

### P7.12 The owner's P7.11 live-check findings (2026-12-07)
- **Status:** done (2026-12-07): 5 tests in `acas-commands`, 1 in `acas-app`; the P7.9a test
  that expected a copy now expects none. Implemented by Claude (smaller than a spec).
- Only the status line said which side had the keys: a border in the selection colour around
  the plot pane in Plot mode (P).
- `P` again on a plotted entry added the curve again, so its colour changed and the legend
  merged the copies: `P` on an expression already plotted makes that curve current and adds
  nothing (P). The palette loses its grey, which read as a hidden curve.
- A click in the pane under an open form entered Plot mode, and `Esc` then left the form open
  with no way to close it: while a form, the menu or the palette is open, a click changes
  nothing.
- `Ctrl+P` did not work in Plot mode: the palette, undo, redo and quit keys work there too.
- Commits: `test(commands): specify the plot live-check fixes`, `test(app): …`, then the feats.

### P7.11 *Exploring Derive* plots and phase check
- **Status:** done (2026-12-07): 6 scenarios in `crates/acas-app/tests/plot_scenarios.rs`
  (`7ea2ac8`), green at once; `just ci` green on Linux and on the Windows VM at `807fe52`;
  the owner's live check passed after the P7.12 fixes. `cargo deny` first failed on
  RUSTSEC-2026-0649 (serde_json 1.0.154, already locked): bumped to 1.0.157 (`5c3ce49`).
  **Phase 7 done 2026-12-07.**
- **Executor:** Claude, with the owner for the live test.
- **Spec:**
  - scenarios in `crates/acas-app/tests/scenarios.rs` with the real engine: `x^2` and the
    microscope (zoom in at a point), `1/sin(x)`, `x^2+y^2=1` with the aspect lock,
    `[cos t, sin t]`, trace, save and reload with the plot;
  - `just ci` on Linux and on the Windows VM;
  - the owner tests every plot key live on Linux and Windows;
  - update the README status row and this section's statuses.
- **Commit:** `docs: record phase 7 done`.

### Phase 7 follow-ups (open; none blocks Phase 7)
- **Derive check 33** waits for the owner's VGA screenshots: the circle, the parametric prompts,
  `1/sin x`, F7/F8 and Shift+F7/F8 (AkinoCAS assumes F7 in, F8 out), trace with ↑/↓ and the
  Delete menu, the `a^2` axis label, `Esc` in the plot window.
- **With the aspect lock the cross step and Centre use the stored view**, not the widened one
  egui_plot draws: a step is a little short of a pixel on the widened axis.
- **The legend's `#n` can go stale**: the sample cache's key has no entry positions, so after an
  entry is deleted or moved the label waits for the next resample.
- **Implicit contouring misses** an oval smaller than a 4-px cell and a curve that only touches
  zero (`(x^2+y^2-1)^2`): the corners of the cells never change sign.
- **Colours follow the curve's index**, so deleting a curve recolours the ones after it.
- **The live test on Windows** covered `just ci`; the owner's GUI check was on Linux.

### Phase 7 follow-ups (Claude's /simplify review of Phase 7, 2026-12-07)
- **Status:** open. The review's behaviour-preserving fixes were applied (`8c21fe6`, `92df74b`,
  `27f2c8a`, `1e8cbdb`, `2702411`); these were left, as they change behaviour, need test
  changes or reach beyond a cleanup.
- **One place for the aspect-locked bounds:** a pure `View::effective(pane_px)` in acas-plot
  (egui_plot's widening around the centre) used by the command layer's pixel step and by the
  app's sampling, which then sets those bounds itself and drops `data_aspect` and the `drawn`
  record. Fixes the cross step under the lock and the double resample on each view change.
- **Parametric curves are not deduplicated:** `P` again with the same range still adds a copy
  (the P7.12 rule covers the other kinds); move the check into `finish_add` comparing
  `expr` and `range`.
- **The range form's pending curve** lives in `PlotState` and is not cleared on `Esc`
  (harmless today); a context payload on `FormState`, dropped by `form::close`, would scope it.
- **`remove_curve` returns a clone nobody reads** (`mode.rs` discards it); return `()`
  (`tests/plot.rs` in acas-session reads it).
- **Key repeat by id prefix** (`keymap::repeats`): a `repeats` flag on `CommandSpec` instead.
- **Huge rationals give NaN:** `rational_to_f64` divides two `f64`s that can both overflow;
  `BigRational::to_f64` avoids it.

### Deferred (ADR 0028)
- Export as SVG/PNG (P8.4); the simplify-first preference in the UI (P8.2); a typeset legend,
  1-2-5 snapping and inserting the cross coordinates (D24, D27) after v1.
- The open Phase 6 follow-ups move to Phase 9, except `F10` in Plot mode (P7.10).

## Phase 8: persistence UX and preferences

Phase 8 was detailed at its mini-gate on 2026-12-07. The owner's decisions are in
[ADR 0029](adr/0029-phase-8-persistence.md):

- Open, Save as and the exports use a native file dialog (`rfd`);
- Export LaTeX writes the whole session as a compilable `.tex` document;
- New, Open, Open recent, Quit and the close button ask Save / Discard / Cancel when the session
  is dirty;
- the clipboard gains Copy as MathML, Copy session as text, Copy plot as image and pinned paste;
- Declare variable moves to Phase 9 (P9.8).

- **Scope:** `crates/acas-session` (files on disk, revision), `crates/acas-commands` (file
  commands, preferences, LaTeX export, clipboard commands), `crates/acas-plot` (SVG),
  `crates/acas-keys` (only if the key map merge needs a change), `crates/acas-app` (dialog, config
  directory, runtime, plot export, title, close button).
- **Acceptance:** `just ci` on Linux and on the Windows VM. → **M2**
- **Executor (every step):** Claude writes the tests and `todo!()` stubs for new signatures, vibe
  implements, then vibe runs `simplify`, unless the step says otherwise. Each vibe job stays in
  one crate.
- **Commits (every step):** `test(<crate>): specify …`, then `feat(<crate>): …`, then optionally
  `refactor(<crate>): …`. A step with parts in two crates has these per part.
- **Acceptance per step:** `just test <crate>` for each crate the step touches, plus `just lint`.
  GUI steps end with the owner's live check, with screenshots in `.screenshots/p8.N-*.png`.
- **No test uses the real config directory or opens a dialog.** Tests use a fake `FileChooser`
  and a temporary `ConfigDir` (ADR 0029 §15).
- **Waves** (parts joined by ∥ touch different crates or files):
  1. P8.0 ∥ P8.1a ∥ P8.1b ∥ P8.2a ∥ P8.4a;
  2. P8.1c, then P8.3 (both in acas-commands);
  3. P8.1d, then P8.2b (both in acas-app);
  4. P8.2c, then P8.4b;
  5. P8.5;
  6. P8.6.
- **(P)** marks a detail Claude proposes and the owner confirms in the step's test commit.

### P8.0 Derive checks for files
- **Status:** done (2026-12-07): checks 34–38 in derive-reference §2f. The save prompt starts
  with the current file name, saving over a file asks `Overwrite existing file (Y/N)?`, and the
  status line shows the current file. Check 38 (the Quit prompt, Load replacing or adding) waits
  for the owner's screenshots.
- **Executor:** Claude, with `just derive`. What AUTOTYPE cannot show comes from the owner's
  screenshots. The results go into derive-reference as §2f, checks 34 and up, each Unverified
  until a test pins it.
- **Spec:**
  - Transfer Save: the prompt, the default extension, and what happens when the file exists;
  - Transfer Load: the prompt, a missing file, and whether it replaces or merges the entries;
  - Quit and Transfer Load with unsaved expressions: whether Derive asks, and the wording.
- **Commit:** `docs: derive checks for files`.

### P8.1a `acas-session`: files on disk
- **Status:** done (2026-12-07): 14 tests (`5631638`, `4f522b5`, refactor `f6f22b3`).
- **Scope:** `src/{io,file,session,error}.rs`, `tests/io.rs`.
- **Spec:**
  - `write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()>`:
    - writes a temporary file in the same directory, fsyncs it and renames it over the target;
    - the rename replaces an existing file, on Windows as well;
    - on any error, the temporary file is removed and the target is left unchanged.
  - `Session::save_to(&self, path)` and `Session::load_from(path) -> Result<Session, FileError>`.
  - `FileError::Io(String)`. The error is carried as a string, so `FileError` stays
    `Clone + Eq`.
  - `Session::revision() -> u64` (ADR 0029 §6). It goes up on every recorded change: append,
    insert, delete, edit, move, settings, undo, redo, `replace_all`, the plot view and the pane's
    place. Reads leave it unchanged.
- **Tests:**
  - overwriting an existing file;
  - no temporary file left behind after a failed write (target directory missing);
  - save, then load, then compare, through the v1 fixtures;
  - the revision rules.
- **Commits:** `test(session): specify files on disk`, then `feat(session): atomic save and load`.

### P8.1b Library check (spike `spikes/s8-files`)
- **Status:** passed on Linux (2026-12-07):
  - `rfd` 0.18 (MIT; XDG portal by default, no GTK) runs on a thread, and the frame loop keeps
    painting while the dialog is open (owner's live check);
  - egui 0.38's `request_screenshot` callback, `ColorImage::region` and `png` 0.18 give the
    pane's PNG (2 spike tests and the owner's saved file);
  - `copy_image` pastes into another app (owner);
  - `directories` 6 gives `~/.config/akinocas`;
  - `cargo deny` with the project policy and `just spike-check-win s8-files` pass.

  Not done yet: a run on the Windows VM. It joins P8.1d's live check. The spike enables
  `default_fonts`, which the app leaves off: the app bundles Noto.
- **Executor:** Claude; a throwaway spike, as in P7.1.
- **Spec:**
  - Check with Context7:
    - the current `rfd` API and its Linux back-ends (XDG portal or GTK);
    - egui 0.38's `ViewportCommand::Screenshot`, `Event::Screenshot` and `copy_image`;
    - `png`;
    - `directories`.
  - The spike must show:
    - a dialog run on its own thread while the frame loop keeps painting;
    - a screenshot cropped to one panel's rect and encoded as PNG;
    - `copy_image` putting the image on the clipboard;
    - `ProjectDirs` paths on Linux and Windows.
  - Then:
    - `just deny` passes with the new dependencies;
    - `just spike-check-win s8-files` passes and the spike builds on the Windows VM;
    - the owner runs `just spike s8-files` once and pastes the image into another app.
  - If the screenshot route fails, PNG export rasterises the SVG model with `tiny-skia`
    (ADR 0029 §14).
- **Commit:** `spike: file dialog, screenshot and image clipboard`.

### P8.2a `acas-commands`: the preferences model
- **Status:** done (2026-12-07): 17 tests (`d054c13`, `c0826bc`, refactor `24962a7`).
  `Session::with_settings` was added so New has no undo step for its settings.
- **Scope:** `Cargo.toml` (`toml`), `src/{prefs,state,run,registry,form}.rs`, `tests/prefs.rs`.
- **Spec:**
  - `Preferences`, with defaults, holds the keys of document-model §5 (ADR 0029 §9).
  - `Preferences::from_toml(&str) -> (Preferences, Vec<String>)`. A malformed file, or an unknown
    value, keeps the default for that key and adds an issue.
  - `to_toml()` round-trips.
  - `AppState.prefs` replaces three constants:
    - `DEFAULT_TIME_LIMIT_MS`, which becomes `time_limit_seconds × 1000` in `run.rs`;
    - `plot_simplify`, which becomes `prefs.simplify_first`;
    - the digits default of the Approximate form, now read when the form opens (ADR 0029 §10).
  - `Session::new` for New takes `prefs.session_defaults`.
- **Commits:** `test(commands): specify preferences`, then `feat(commands): preferences model`.

### P8.4a `acas-plot`: SVG
- **Status:** done (2026-12-07): 13 tests (`3fb05b1`, `95ea322`, refactor `48c4751`).
- **Scope:** `src/svg.rs`, `tests/svg.rs`.
- **Spec:**
  - `ticks(lo, hi, max) -> Vec<f64>` gives a 1-2-5 step.
  - `render(curves: &[SvgCurve], view: &View, size: (u32, u32), grid: bool) -> String`, where
    `SvgCurve { polylines: Vec<Polyline>, rgb: [u8; 3], label: String }`, writes:
    - a `viewBox` of the given size;
    - the axes where they are in view;
    - grid lines on the ticks, and tick labels;
    - one `<path>` per polyline, skipping non-finite points;
    - a text legend.
  - Labels are XML-escaped.
  - Tests:
    - the structure (counts of paths and ticks, the escaping), not float snapshots;
    - a point maps to the right pixel within 1e-9.
- **Commits:** `test(plot): specify svg`, then `feat(plot): svg export`.

### P8.1c `acas-commands`: file commands
- **Status:** done (2026-12-07): 42 tests (`b1a7835`, `2f9be6a`, refactors `84438b4`,
  `4905345`). No `SetTitle` effect: the app reads `AppState::title()` (ADR 0029 amendment).
- **Scope:** `src/{files,effect,action,state,update,registry,menu}.rs`, `tests/files.rs`, plus
  updates to `tests/{registry,menus}.rs`.
- **Spec:**
  - `AppState` gains three fields:
    - `file: Option<PathBuf>`;
    - `saved_revision: u64`;
    - `recent: Vec<PathBuf>`, at most 10 and newest first (ADR 0029 §8).
  - New effects:
    - `ChooseFile(FileRequest { purpose, suggested })`;
    - `WriteFile { path, text, purpose }`;
    - `ReadFile(path)`;
    - `SetTitle(String)`;
    - `SaveRecent(Vec<PathBuf>)`.
  - New actions:
    - `FileChosen(purpose, Option<PathBuf>)`;
    - `FileWritten(purpose, path)`;
    - `FileRead(path, String)`;
    - `FileFailed(String)`;
    - `CloseRequested`.
  - `session.save` writes to `file`; with no file it acts as Save as.
  - `session.save_as` → `ChooseFile` → `WriteFile`.
  - `session.open` → `ChooseFile` → `ReadFile` → `from_json` → `replace_all`, and `file` is set.
  - `session.new` gives an empty session with the preference defaults.
  - `session.open_recent` opens a `Choice` form over `recent`.
  - **Unsaved changes (ADR 0029 §3):** when the session is dirty, New, Open, Open recent,
    `app.quit` and `CloseRequested` open a Save / Discard / Cancel form, with Save first. It keeps
    a pending continuation: New, Open, OpenPath or Quit. Save then continues after
    `FileWritten`; a failed save does not continue.
  - Busy: New, Open and Quit are refused while a job runs (ADR 0029 §11).
  - `FileFailed` shows `Save: …` or `Open: …` in the message line.
  - The title text follows ADR 0029 §7.
  - These ids leave `LATER_PHASES`. Wording follows P8.0.
- **Commits:** `test(commands): specify file commands`, then `feat(commands): file commands`.

### P8.3 `acas-commands`: Export LaTeX
- **Status:** done (2026-12-07): 10 tests (`be9ba2f`, `7717c2b`).
- **Scope:** `src/{export,update,registry}.rs`, `tests/export_latex.rs`.
- **Spec:**
  - `latex_document(&Session) -> String`:
    - `\documentclass{article}`, `\usepackage{amsmath}`;
    - each math entry in `\begin{equation*} … \tag*{\#n} \end{equation*}`, through `print_latex`;
    - definitions as printed by `print_latex`;
    - comments as paragraphs, with `\ # $ % & _ { } ~ ^` escaped;
    - `\n` line endings only.
  - `export.latex` → `ChooseFile(.tex)` → `WriteFile`.
  - The registry text reads `Export the session as a LaTeX document.`
- **Commits:** `test(commands): specify latex export`, then `feat(commands): latex export`.

### P8.1d `acas-app`: file runtime and dialog
- **Status:** done (2026-12-07), together with P8.2b: 27 tests (`fe0b3d2`, `5d204a0`,
  refactor `962e63a`). The owner's live check on Linux passed, with the P8.1e findings.
- **Scope:** `Cargo.toml` (`rfd`), `src/{files,runtime,app,main}.rs`, `tests/files.rs`.
- **Spec:**
  - The `FileChooser` trait:
    - `RfdChooser` runs the dialog on its own thread and answers with `FileChosen`;
    - `FakeChooser` serves tests.
  - The runtime:
    - `WriteFile` → `write_atomic` → `FileWritten` or `FileFailed`;
    - `ReadFile` → `FileRead` or `FileFailed`.
  - The close button: `close_requested` → `ViewportCommand::CancelClose` plus
    `Action::CloseRequested`. A real close follows `Effect::Quit`.
  - `SetTitle` → `ViewportCommand::Title`.
  - kittest tests with the fake chooser and a temporary directory.
- **Live check (owner, Linux and Windows):** Ctrl+S, Save as, Ctrl+O, Open recent, and the close
  button with unsaved changes.
- **Commits:** `test(app): specify the file runtime`, then `feat(app): file dialog and runtime`.

### P8.1e The owner's P8.1d live-check findings (2026-12-07)
- **Status:** done (2026-12-07): 2 tests in `acas-app` `tests/form.rs`. Implemented by Claude
  (smaller than a spec). The live check of Ctrl+S, Ctrl+O, Open recent and the close button
  passed on Linux.
- The arrow keys did not move between a choice field's options; only the letters did, and
  nothing showed them (owner: "not intuitive"). Now `←`/`→` step through the focused choice's
  options, wrapping around, without moving the focus (P), and each option's letter is
  underlined, as in the menu bar (P). This holds for every form's choice fields.
- Commits: `test(app): specify the arrows in a choice`, `fix(app): arrows and underlined letters
  in a choice`.

### P8.2b `acas-app`: config directory, preferences, key map and recent files
- **Status:** done (2026-12-07), with P8.1d (one TDD loop: both change the app's builder).
- **Scope:** `Cargo.toml` (`directories`), `src/{config,app,main}.rs`, `tests/config.rs`.
- **Spec:**
  - `ConfigDir` holds the `ProjectDirs` config path. Tests can inject it.
  - At start-up the app reads:
    - `preferences.toml`;
    - `keymap.toml`, through `KeyMap::merge`, with any issues shown in the message line;
    - `recent.toml`.
  - It writes `recent.toml` on `SaveRecent`.
  - It applies the math font (`MathFont::by_name`) and size; the zoom steps still scale it.
  - Missing files mean the defaults, without a message.
- **Commits:** `test(app): specify the config directory`, then `feat(app): preferences and key
  map from the config directory`.

### P8.2c Preferences form
- **Status:** done (2026-12-07): 12 tests (`2c4f7d6`, `b5603d9`, refactor `962e63a`). The
  owner's live check passed, with the P8.2d findings.
- **Scope:** acas-commands (`src/prefs_form.rs`, `tests/prefs_form.rs`), then acas-app (apply and
  write).
- **Spec:**
  - `app.preferences` opens an App form:
    - Choice fields: input mode, multiplication, domain, angles, math font, simplify-first;
    - Int fields: digits (1–100), math size (10–48), time limit in seconds (1–3600).
  - Submit sets `AppState.prefs` and emits `Effect::SavePreferences(text)`. The runtime writes it
    atomically and applies the font.
  - Changing a preference never changes the session (ADR 0019 §4).
- **Live check:** change the font and the digits, restart, and both persist.
- **Commits:** a test and a feat commit per crate.

### P8.2d The owner's P8.2c live-check findings (2026-12-07)
- **Status:** done (2026-12-07): 6 tests in `acas-commands`, 1 in `acas-app`. Implemented by
  Claude (smaller than a spec). The rest of the preferences form passed the live check.
- A click on a form's text field did not give it the keys: the form kept its own focused field
  and took the egui focus back. `Action::FormFocus(index)` now makes the clicked field the
  focused one, in every form.
- No way back to the defaults: **File ▸ Reset preferences** (`app.reset_preferences`, also in
  the palette) asks Reset / Cancel, then applies and saves the defaults (ADR 0029 amendment).
- Commits: `test(commands): specify the field click and reset preferences`, `fix: the field click
  and reset preferences`.

### P8.4b Export plot
- **Status:** done (2026-12-07): 7 tests in `acas-commands`, 4 in `acas-app` (`6ba8138`,
  `f55ca4b`, `0c0d86f`, `2ef047d`). The owner's live check passed for the PNG; the SVG
  findings are P8.4c.
- **Scope:** acas-commands (`export.plot` → `ChooseFile(svg|png)` → `ExportPlot { path, format }`),
  then acas-app (`src/plot.rs`, export).
- **Spec:**
  - SVG: the compiled curves are sampled at the pane's size with the stored view, then go through
    `acas_plot::svg::render` and `write_atomic`.
  - PNG: the route proved in P8.1b.
  - With no curves, the message reads `Export plot: nothing to export`.
- **Live check:** open both files in an image viewer.
- **Commits:** a test and a feat commit per crate.

### P8.4c The owner's P8.4b live-check findings (2026-12-07)
- **Status:** done (2026-12-07): 3 tests in `acas-plot` `tests/svg.rs`. Implemented by Claude
  (smaller than a spec). The live check passed for the PNG export, Copy plot as image, Copy
  as MathML / text / LaTeX; the SVG drew the right curve, grid and legend.
- In the SVG, Claude found two flaws, reading the file:
  - the tick labels sat on the picture's edges, so a viewer could cut them;
  - the curve's off-picture points were drawn unclipped.
- Now the labels sit beside the axes, as in the pane (or at the bottom/left edges while an
  axis is out of view), always inside the picture, and the curves are drawn inside a
  `<clipPath>` of the picture.
- Commits: `test(plot): specify svg labels beside the axes and clipping`, `fix(plot): svg labels
  beside the axes and clipped curves`.

### P8.5 Clipboard
- **Status:** done (2026-12-07): 7 tests in `acas-commands` (`6ba8138`, `f55ca4b`), the
  image copy in `2ef047d`, 4 paste tests pinning egui's behaviour (`f92582e`). The owner's live
  check passed (MathML, text, LaTeX, plot image).
- **Scope:** acas-commands (`entry.copy_mathml`, `session.copy_text`, `plot.copy_image`, the Edit
  menu items, `tests/{menu_commands,menus}.rs`), then acas-app (`Effect::CopyImage`, paste tests).
- **Spec:**
  - `entry.copy_mathml` copies the MathML printer's output with no highlight, of the selection or
    the entry.
  - `session.copy_text` copies each entry's canonical text, one per line, so that each line pastes
    back as an entry.
  - `plot.copy_image` → `CopyImage` → the P8.1b raster → `ctx.copy_image`.
  - Paste in the author line and in form fields: one line is kept as it is, and multi-line text is
    joined with a space (P).
- **Live check:** paste each copy into another app, on both OSes.
- **Commits:** a test and a feat commit per crate.

### P8.6 Scenarios and phase check
- **Status:** done (2026-12-07): 4 scenarios in `crates/acas-app/tests/file_scenarios.rs`
  (`6704c56`), green at once. `just ci` is green on Linux and on the Windows VM at `6704c56`
  (1682 tests). `LATER_PHASES` holds only `view.theme`, `session.declare` and `help.*`. The
  owner's live checks passed on Linux and on Windows: the dialog, Open recent, the close
  button, preferences, PNG/SVG export and the clipboard. **Phase 8 done 2026-12-07 —
  milestone M2.**
- **Executor:** Claude, with the owner for the live test.
- **Spec:**
  - `crates/acas-app/tests/file_scenarios.rs`, with the fake chooser and a temporary directory:
    - author, save, New, then Open recent gives the same entries and plot back;
    - Quit with unsaved changes, then Save: the file exists and the app quits;
    - a changed preference is used by New and by the Approximate form;
    - Export LaTeX and SVG.
  - `LATER_PHASES` holds only `view.theme`, `session.declare` and `help.*`.
  - `just ci` on Linux and on the Windows VM.
  - The owner's live check on Linux and Windows.
  - Update the README status row, this section's statuses and **M2**.
- **Commit:** `docs: record phase 8 done`.

### Phase 8 follow-ups (open; none blocks Phase 8)
- **SVG points near a pole** (`1/x^2`): the sampler keeps points far outside the picture
  (y ≈ −2.6·10²³), and they are written as they are. The `<clipPath>` hides them, but
  dropping points far beyond the picture would make the file smaller and safer to import.
- **Derive check 38** waits for the owner's screenshots: Quit with unsaved expressions, and
  whether Transfer Load replaces or adds to the entries.
- **The tick labels and the 1-2-5 steps** of the SVG differ from egui_plot's own in the pane.
  The pane's ticks are egui_plot's; the SVG's are `acas_plot::svg::ticks`.

### Phase 8 follow-ups (Claude's /simplify review of Phase 8, 2026-12-07)
- **Status:** open. The review's behaviour-preserving fixes were applied (`refactor: simplify
  the phase 8 code`, `refactor(plot): …`). These were left, as they change an API across crates
  or reach beyond a cleanup:
- **A purpose on every form:** forms opened with `form::open_fields` are told apart by command
  id and, under `session.open_recent`, by field name. A `FormPurpose` on `FormState` (unsaved,
  recent, preferences, reset, plot options, plot range) would route submits by what the form is.
- **One spelling of the session settings:** `prefs.rs` has its own name tables for the four
  settings, the session file has serde mirrors with the same spellings, and the Session menu
  has its own labels (`Radians` there, `Radian` in the preferences form).
- **Background file I/O:** saving, opening and the PNG export run `write_atomic` (with
  `sync_all`) and the PNG encoding on the UI thread. That is fine for small files on a local
  disk; a worker thread, as the file dialog already uses, would keep slow disks from freezing
  the window. The `writing` revision in `AppState` is kept for that.
- **`Session::save_to`/`load_from`** are used by tests only; the app writes through
  `WriteFile` and parses in `files::read`.

## Code-review fixes (before Phase 9)

Vibe's review of the whole workspace at `c7a00cf`
([code_review20261207.md](code_review20261207.md)) was checked against the code. The owner's
decisions are in [ADR 0030](adr/0030-code-review-fixes.md).

- **Scope:** every crate except `acas-keys` and `acas-render`.
- **Acceptance:** `just ci` on Linux and on the Windows VM, plus the owner's live check (R11d).
- **Executor (every step):** Claude writes the tests and `todo!()` stubs, then vibe implements
  and runs `simplify`, unless the step says otherwise. Each vibe job stays in one crate. A change
  to a public API puts its downstream users in that step's scope.
- **Commits (every step):** `test(<crate>): …`, then `fix(<crate>): …` or `feat(<crate>): …`,
  then optionally `refactor(<crate>): …`.
- **Acceptance per step:** `just test <crate>` for each crate the step touches, plus `just lint`.
- **Red tests for hangs, OOMs and aborts:**
  - caps are tested at the bound ±1;
  - a loop that allocates is tested in its own test file, with a watchdog thread that calls
    `std::process::abort()` after a short timeout;
  - for a stack overflow, red is a process abort.
- **Waves** (parts joined by ∥ touch different crates or files):
  1. R0, R0b;
  2. R1a ∥ R1b, then R1c;
  3. R2 ∥ R3 ∥ R4 ∥ R5 (R5a after R0b);
  4. R6, R7, R8, R9, R10 (all in acas-commands);
  5. R11a, R11b, R11c, R11d (all in acas-app);
  6. R12.
- **(P)** marks a detail Claude proposes and the owner confirms in the step's test commit.

### R0 Record the review and the plan
- **Status:** done (2026-12-07): `51ebf91`, plus the corrected crate table.
- **Executor:** Claude.
- **Spec:**
  - the review, with a status note listing the corrections;
  - ADR 0030;
  - this section;
  - the README rows;
  - the corrected crate table and diagram in architecture.md §2:
    - `acas-render` is layout-only;
    - `skrifa` and the raster/atlas code live in `acas-app`;
    - `acas-commands` also depends on `acas-plot`, `serde` and `toml`;
    - `acas-plot` sits below `acas-commands`.
- **Commits:** `docs: record the code review and plan its fixes`, then `docs: correct the crate
  table in architecture`.

### R0b Derive checks for bound variables and huge numbers
- **Status:** done (2026-12-07): checks 39–42 in derive-reference §2g. The owner chose to follow Derive's second pass (check 40).
- **Executor:** Claude, with `just derive`. The results go into derive-reference as checks 39 and
  up, each Unverified until a test pins it.
- **Spec:**
  - how Derive reports a huge exponent (`1e-200000`) and a very long name;
  - `x:=3, a:=x, INT(a,x)`;
  - `f(t):=t^2, x:=3, INT(f(x),x)`;
  - `f(t):=t^2+x, x:=3, INT(f(2),x)`: whether a free name in a function body is captured by an
    outer binder. This case decides R5a.
- **Commit:** `docs: derive checks for bound variables and huge numbers`.

### R1a `acas-expr`: lexer caps and Decimal helpers
- **Status:** done (2026-12-07): `c9c684c`, `c71047e`, refactor `0068961`.
- **Scope:** `src/{ast,lexer,error}.rs`, `tests/lexer.rs`, `tests/decimal.rs`; downstream matches
  on `LexErrorKind`.
- **Spec:**
  - The caps:
    - `Decimal::MAX_EXP10 = 100_000`. The lexer refuses `|exp10|` above it with
      `LexErrorKind::NumberTooLarge` (P).
    - `MAX_NAME_LEN = 255` characters. The lexer refuses a longer name with
      `LexErrorKind::NameTooLong` (P).
  - The helpers:
    - `Decimal::value(&self) -> Option<BigRational>`, `None` beyond the cap;
    - `Decimal::to_f64(&self) -> f64`.
- **Tests:** `1e100000` and `1e-100000` lex, while `1e100001` and `1e-100001` are refused. A
  255-character name lexes and a 256-character one is refused. Values and f64s of sample
  decimals.

### R1b `acas-expr`: iterative `write_name`
- **Status:** done (2026-12-07): `1a73c04`, `e5d1f41`.
- **Scope:** `src/print/{mathml,latex}.rs`, `tests/{mathml,latex}.rs`.
- **Spec:** `write_name` loops over the parts between `_` instead of recursing, with the same
  output.
- **Tests:** the `t2_names` tests stay green. A 255-character `a_a_…` name prints.

### R1c `acas-expr`: `Expr::depth()`
- **Status:** done (2026-12-07): `990ce47`, `18d9995`.
- **Spec:** the depth of an expression, computed with an explicit stack and no recursion.
- **Tests:** small trees, and a chain 10⁶ deep (built and dropped iteratively in the test).

### R2 `acas-symplex`: caps and factor-order keys
- **Status:** done (2026-12-07): `db2c050`, `ddc081f`, refactor `c8900f7`.
- **Spec:**
  - **R2a, the caps:**
    - `to_tree` uses `Decimal::value`. Past the cap it returns `ConvertError::Unsupported`.
    - `MAX_DIFF_ORDER = 1000` is checked in `to_tree` and in `ops/calculus.rs`. Both say
      "derivative order above 1000" (P).
    - Approximate maps a symplex decimal refused for `NumberTooLarge` to
      `EngineError::TooLarge`.
  - **R2b, the factor-order keys (derive-reference check 43):**
    - A factor `base^k` (k ≥ 1; `k = 1` for a factor that is not a power) is keyed by the
      total degree `k·deg(base)` ascending, then `deg(base)` ascending, then the base's next
      coefficient, descending.
    - The keys come from the base's coefficients only, so no power is ever expanded.
    - Linear factors (`k = 1`, degree 1) keep check 10's order, by their constant, descending.
    - `poly_coeffs` expands a `Pow` only when its base is a monomial.
    - `convolve` keeps the sign of a `-1` operand.
- **Tests:**
  - order 1000 passes and 1001 is refused;
  - expanded `(x+1)^30`, `(x-2)^40*(x+1)` and `(x^2+x+1)^20*(x^2-3)` factor at once, under a
    watchdog in `tests/factor_big_power.rs`;
  - the check 43 goldens in `fixtures/factor.txt` (green today, kept green);
  - the existing factor tests stay green.

### R3 `acas-plot`: ticks, second poles, decimals
- **Status:** done (2026-12-07): `6393b7e`, `2ad5a97`, refactor `c8900f7`.
- **Spec:**
  - `svg::multiples` iterates over an integer index;
  - a second pole in the same seed interval is cut, on either side of the first. Today the
    stretch before a cut is drawn as one segment, and the stretch after it has pole detection
    switched off. Both sides are now refined, and detection is off only next to the cut's own
    edge (P);
  - `eval.rs` uses `Decimal::to_f64`.
- **Tests:**
  - `ticks(1e16, 1e16+2, 5)` returns (under a watchdog, in its own file);
  - in `tests/explicit.rs`, `1/(x - a) + 1/(x - b)` with both poles in one seed interval
    crosses neither;
  - the existing sampler tests stay green.

### R4 `acas-session`: id bound, usable plot view
- **Status:** done (2026-12-07): `822edb4`, `9258ac8`.
- **Spec:**
  - A loaded file with an entry or curve-source id above `MAX_ENTRY_ID = 2^53` (P) is
    `FileError::Invalid`.
  - `PlotView::is_usable()` is true when both bounds are finite, `min < max` on each axis, and
    the span is ≥ `max(|min|,|max|)·1e-12` (P).
- **Tests:**
  - an id of 18446744073709551615 is refused and `2^53` loads;
  - a file holding `1e-100001` or a 256-character name is refused;
  - `is_usable` cases.

### R5 `acas-engine`: bound variables, result depth
- **Status:** done (2026-12-07): `ea589eb`, `46ca458`, refactor `c8900f7`. R5a waits for R0b.
- **Spec:**
  - **R5a (ADR 0030 §10; derive-reference checks 39–41):**
    - `Env::expand` walks a defined value and a substituted function body with the current
      bound variables, not with none.
    - After the operation, the engine expands the result with the definitions again.
  - **R5b:** `check_caps` checks `Expr::depth` against `MAX_RESULT_DEPTH` (P) before
    `print_canonical`. The cap sits well above what `a_result_at_the_nesting_limit_passes`
    builds. The parse-back check stays.
- **Tests:**
  - checks 39 and 41 in `tests/env.rs`;
  - check 40 through the symplex engine: with `x:=3`, `INT(x,x)` gives `9/2`;
  - a deep result in `tests/worker.rs` is "too large" before it is printed.

### R6 `acas-commands`: Delete leaves Select
- **Status:** done (2026-12-07): `effed62`, `9e48900`.
- **Spec:** `delete_highlighted` calls `select::leave_if_select`.
- **Tests:** `select.start` then `entry.delete` leaves Select and clears the selection.

### R7 `acas-commands`: mode gating
- **Status:** done (2026-12-07): `806c797`, `8af88a0`.
- **Scope:** `update.rs`, `registry.rs`, `palette.rs`, `menu.rs`; `acas-app/src/{menu,palette}.rs`
  for the new signatures and the greying.
- **Spec (ADR 0030 §1–2):**
  - **`run_id`:**
    - In Select, a command whose modes include Home but not Select leaves Select first.
    - Otherwise, a command whose modes lack the current mode is refused:
      `<name>: not in <mode> mode` (P).
  - **Plot mode:** the File, View and copy items join Plot.
  - **The palette** lists the commands runnable in its return mode
    (`palette_matches(query, mode)`).
  - **The menus** grey the others (`Registry::is_enabled(id, mode)`).
  - **A click on the menu bar** is a new `Action::OpenMenu`. Like the plot pane's mouse actions
    it is not gated, so the menu opens from Plot too. `menu.open` (`F10`) stays a Home/Select
    command, so F10 keeps zooming in Plot.
  - **Insert entry** (`author.insert_entry`, `_paren`) is registered for Home, Select, Author
    and Form, because Edit ▸ Insert entry starts the author line from Home or Select (P6.4).
    So F3/F4 now work in Home and Select too (P).
  - **A math command run while a form is open** is refused. Only the form keys reach a form,
    so the old "replaces the form" path could not be reached from the app.
- **Tests:**
  - from Plot, `author.start` is refused, while `export.plot` and `plot.options` run;
  - from Select, Edit ▸ Delete leaves Select and deletes;
  - the palette in Plot lists Export plot but not Simplify.

  The test commit lists every command's modes.

### R8 `acas-commands`: plot guards
- **Status:** done (2026-12-07): `6f40f50`, `b1a81b6`. `set_view` also requires an absolute span of at least 1e-12, so a wheel zoom around 0 cannot collapse the view.
- **Spec:**
  - A pane size is stored as at least 1×1.
  - The cross moves never divide by zero.
  - Non-finite cross values are dropped.
  - Pan, zoom and a new view keep the old view when the new one is not usable.
  - The plot range form refuses a range that is too narrow.
  - Opening a file whose view is not usable resets it to the default and says
    `Opened <name> (plot view reset)` (P).
- **Tests:**
  - a 0×0 pane then an arrow key;
  - a NaN click;
  - xmin=1e16 with xmax=1e16+2 is a form error;
  - a file with a NaN view.

### R9 `acas-commands`: one file dialog at a time
- **Status:** done (2026-12-07): `fdb3a06`, `3a3d59b`.
- **Spec:**
  - `AppState::choosing` is set when `ChooseFile` is emitted and cleared by `FileChosen`.
  - While it is set, anything that would choose a file is refused with `A file dialog is already
    open` (P), and `after_save` is untouched.
  - One `choose_file` helper does the check.
- **Tests:** with Open pending, Quit (unsaved) ▸ Save is refused, and a later successful save
  does not quit.

### R10 `acas-commands`: app state through actions
- **Status:** done (2026-12-07): `9fe43c0`, `0a50cad`.
- **Spec:**
  - `Action::Notice(StatusKind, String)` (P) for the app's own messages.
  - `Action::AuthorEdit(String)`, as `PaletteEdit`. It is a no-op outside Author mode.
- **Tests:** in `tests/update_*.rs`.

### R11a `acas-app`: robustness
- **Status:** done (2026-12-07): `91ac912`, `98ddad4`.
- **Spec:**
  - The key prefix is reset when the mode changes outside the key machine.
  - A font switch also resets the entry rows.
  - A screenshot whose pane is hidden is dropped, with `Copy plot: the plot pane is hidden` (P).
    egui_kittest delivers no screenshots, so this is checked live (R11d).
  - The plot pane's non-finite values and zero size are already refused in `acas-commands`
    (R8), so the app adds no guard of its own.
- **Tests:**
  - `tests/whichkey.rs`: a pending `C`, a click on the menu bar, then `Esc` and `D` do not
    complete `C D`;
  - `tests/config.rs`: after a font switch, the glyphs sit where an app started with that font
    puts them.

### R11b `acas-app`: F10 through the key map
- **Status:** done (2026-12-07): `3164b93`, `d76667b`.
- **Spec:**
  - The hard-coded `F10` in `menu.rs` goes. The registry's `menu.open` opens the first menu
    through the key machine.
  - `Alt` and `Alt+letter` stay in the menu layer.
  - Plot keeps `F10` for zooming.
- **Tests:** F10 opens the menu in Home. A `keymap.toml` that moves `menu.open` frees F10.

### R11c `acas-app`: use the new actions
- **Status:** done (2026-12-07): `50f0a09` (a refactor; the existing author, paste and error tests are its check).
- **Spec:**
  - The app's status messages go through `Action::Notice`.
  - The F3/F4 insert and the author line's text field go through `Action::AuthorEdit`, as the
    palette's field does.
  - `with_config` runs at construction and stays direct.
- **Tests:** `tests/author.rs` and `tests/errors.rs` stay green, and new ones cover the edit path.

### R11d The owner's live check
- **Status:** done (2026-12-08): passed on Linux.
- **Executor:** the owner, on Linux.
- **Spec:**
  - switch the math font;
  - F10, with a rebind;
  - squeeze the plot pane to 0, then click;
  - Copy plot, then hide the pane;
  - F3 and typing in Author;
  - the palette and menu in Plot;
  - `1e-100000` (render cost) and `1e-100001` (error).

  Screenshots go in `.screenshots/r11-*.png`.

### R12 Check and record
- **Status:** done (2026-12-08): `just ci` green on Linux and the Windows VM (1757 tests). **Code-review fixes done.**
- **Spec:**
  - `just ci` on Linux and on the Windows VM;
  - update these statuses, the README row and ADR 0030;
  - record the follow-ups below.
- **Commit:** `docs: record the code-review fixes done`.

### Code-review follow-ups (not fixed in this round)
- **`restrict()` keeps a stale default** when capabilities remove every option
  (`registry.rs:67-72`).
- **`solve.rs:94` zips without a length check.** symplex returns one value per unknown today.
- **`write_atomic`** opens its temporary file with `File::create` (it follows symlinks, and there
  is no `O_EXCL`), does not sync the directory after the rename, and drops the original file's
  permissions.
- **God files:** `parser.rs`, `update.rs`, `app.rs`.
- **Factor returns an already-factored product as typed.** Derive reorders it (derive-reference
  check 43).
- **Public-API discipline:**
  - `acas-commands` has 15 `pub mod`s;
  - `acas-app` imports paths that are not re-exported;
  - the SVG format is split between `acas-plot/svg.rs` and `acas-app/plot.rs`, with no single
    owner.

## Phase 9: polish and release 0.1.0 (milestone M3)

Phase 9 was detailed at its mini-gate on 2026-12-08. The owner's decisions are in
[ADR 0031](adr/0031-phase-9-polish-and-release.md):

- before the tag, fix the user-visible Phase 6 follow-ups, Phase 4 follow-ups 4–5 and the small
  bugs; the refactors move to "After 0.1.0" below;
- Declare variable makes a visible entry, as in Derive;
- a Windows installer only, its tool chosen by a spike;
- help in a side pane with its own Help mode.

- **Scope:**
  - `crates/acas-expr` and `crates/acas-symplex` (P9.6, declarations);
  - `crates/acas-session` (the declaration entry, `write_atomic`);
  - `crates/acas-keys` (Help mode);
  - `crates/acas-commands` (help pages, theme, declare, follow-ups);
  - `crates/acas-plot` (small bugs);
  - `crates/acas-app` (help pane, theme, GUI subsystem);
  - `packaging/`, `justfile` and the root `README.md`.
- **Acceptance:** `just ci` on Linux and on the Windows VM; the installer installs and runs on a
  Windows without Build Tools; the owner's final check. → **M3**
- **Executor (every step):** Claude writes the tests and `todo!()` stubs for new signatures, vibe
  implements, then vibe runs `simplify`, unless the step says otherwise. Each vibe job stays in
  one crate.
- **Commits (every step):** `test(<crate>): specify …`, then `feat(<crate>): …` (or `fix(…)`),
  then optionally `refactor(<crate>): …`. A step with parts in two crates has these per part.
- **Acceptance per step:** `just test <crate>` for each crate the step touches, plus `just lint`.
  GUI steps end with the owner's live check, with screenshots in `.screenshots/p9.N-*.png`.
- **Waves** (parts joined by ∥ touch different crates or files):
  1. P9.00, then P9.0 ∥ P9.3a;
  2. P9.6 ∥ P9.1a;
  3. P9.1b, then P9.2a, then P9.2b (P9.1a and P9.2a both edit `registry.rs` and the menu and
     gating tests);
  4. P9.8a ∥ P9.8b, then P9.8c, then P9.8d;
  5. P9.7: the acas-plot and acas-session bugs ∥ the acas-commands and acas-app items (in
     series);
  6. P9.3b, then P9.3c;
  7. P9.4;
  8. P9.9, then P9.5.
- **(P)** marks a detail Claude proposes and the owner confirms in the step's test commit.

### P9.00 Detail Phase 9
- **Status:** done (2026-12-08).
- **Executor:** Claude.
- **Spec:**
  - ADR 0031;
  - this section, and the "After 0.1.0" list;
  - ADR 0029 §5 corrected (Declare variable is P9.8);
  - the README rows.
- **Commit:** `docs: detail phase 9`.

### P9.0 Derive checks for Declare and Help
- **Status:** done (2026-12-08): checks 44–50 in derive-reference §2h. The owner chose that
  deleting a declaration entry drops the declaration (Derive keeps it until a reload, check 47).
- **Executor:** Claude, with `just derive`. What AUTOTYPE cannot show comes from the owner's
  screenshots. The results go into derive-reference as §2h, checks 44 and up, each Unverified
  until a test pins it.
- **Spec:**
  - Declare Variable:
    - the form's fields and defaults;
    - the inserted entry's text;
    - whether a later declaration of the same name replaces the earlier one;
    - what deleting the entry does;
  - whether `x :∈ …` can be typed into Author;
  - Derive's Help screens and what F1 shows;
  - where the highlight goes after a command on a part (P9.7).
- **Commit:** `docs: derive checks for declare and help`.

### P9.1 Help
- **Status:** done (2026-12-08).
  - **P9.1a:** `dd6c264` and `6941bba` (tests), `fa844e4` (feat), refactor `c905d81` (one
    `Mode::name`).
    - The registry adds `help.close`, `help.line_up/down` and `help.page_up/down`.
    - F1 and `?` also work in Plot.
    - The syntax page has 38 examples, each with its rule id.
  - **P9.1b:** `5133da0` (tests), `7bad7a8` (feat), refactor `2f19e0d`.
    - The pane takes the plot pane's place while it is open.
  - **The owner's live check (Linux) found two layout faults,** both fixed before the feat
    commit, with a test each:
    - a three-column grid squeezed the descriptions to a few letters a line, so a row is now
      the keys, then the name with its description wrapping under it;
    - the pane could not be resized, because the scroll area shrank to its content.

    The check then passed.
- **P9.1a `acas-keys` + `acas-commands`:**
  - **Help mode:** a `Mode::Help`. `Esc` and `F1` close it, and `↑`/`↓` and `PgUp`/`PgDn`
    scroll.
  - **The commands:** `help.context`, `help.keys` and `help.syntax` leave `LATER_PHASES` and open
    the pane through an effect.
  - **The page model:** a pure `help::page(kind, &Registry, &KeyMap, mode) -> HelpPage`.
    - The context page shows the current mode's bindings with each command's description.
    - The key page shows every command, grouped by mode.
    - The syntax page is static text (P).
  - **Tests:**
    - the pages list the effective key map's keys, and a `keymap.toml` rebind shows;
    - every rule id that the syntax page names exists in `input-syntax.md`;
    - Help mode's keys.
- **P9.1b `acas-app`:**
  - the help pane, placed Beside or Under like the plot pane;
  - `tests/help.rs` (kittest): F1 from Home and from Author, `?`, Esc back to the mode it came
    from;
  - the owner's live check (`.screenshots/p9.1-*.png`).

### P9.2 Themes
- **Status:** done (2026-12-08). The owner's live check passed on Linux.
  - **P9.2a:** `8ee2593` (tests), `ad4c499` (feat). Declare variable is the last greyed
    command.
  - **P9.2b:** `40c6665` (tests), `adc9cb6` (feat).
    - `sync_theme` sets egui's theme preference only when it differs.
    - The colours are read from the visuals every frame, so no cache needs resetting.
- **P9.2a `acas-commands`:**
  - `[appearance] theme = "system" | "light" | "dark"` in `Preferences`, with `system` the
    default. An unknown value gives `system` and a message;
  - `view.theme` cycles the theme and saves the preference;
  - the preferences form gains a theme field.
- **P9.2b `acas-app`:**
  - the theme is applied with egui's theme setting;
  - the entry rows and the layout cache are reset, as after a font switch (R11a);
  - the math ink, the highlight and the plot follow the visuals;
  - **Tests:** the glyph colours after a switch;
  - the owner's live check of both themes, the plot and a PNG export included.

### P9.8 Session ▸ Declare variable… (the visible entry)
- **Status:** done (2026-12-08). The owner's live check passed on Linux.
  - **P9.8b** (acas-expr): `82d1c6a` (tests), `443e18d` (feat), `56b0203` (a space before the
    interval, found in the live check).
    - A declaration is an expression node, `Head::Declare`, not a separate session body: the
      session already takes an entry's kind from its expression, so the file stays at
      version 1.
    - The owner chose to reserve `i` with the other constants for `:=` and `:∈`
      (input-syntax S3a); using `i` as an index is for after 0.1.0.
  - **P9.8a** (acas-session): `d9dfe56` (tests), `af03183` (feat).
  - **P9.8c** (acas-commands): `57c1c95` (tests), `fb84bd1` (feat).
    - The owner chose to keep the greying mechanism with an empty `LATER_PHASES`;
      `Registry::with_unavailable` greys a command for the tests.
    - The name is parsed in word mode.
  - **P9.8d** (acas-app): `c9e80d9` (scenarios).
Follows derive-reference checks 44–48 and ADR 0031 §7.
- **P9.8a `acas-session`:**
  - `EntryKind::Declaration`, with a body that holds a name, a domain (Real, Integer, Complex)
    and an interval (All, Positive, Negative, non-positive, non-negative);
  - `Session::assumptions()` comes from the declaration entries only:
    - a later declaration wins for the same name;
    - a deleted entry no longer counts;
  - the file form: version 1 under its tolerance rules, or version 2 with a migration (P,
    decided in the test commit);
  - a version-1 file without declarations still loads;
  - fixtures, and the round-trip property.
- **P9.8b `acas-expr`:**
  - a declaration parses as `x :∈ Real (0, ∞)`, with `:epsilon` as the ASCII spelling, and `inf`
    or `∞` for the bound;
  - it prints in canonical text, LaTeX and MathML in Derive's form. All shows no interval.
- **P9.8c `acas-commands`:**
  - the `session.declare` form: the name, then Value/Integer/Real/Complex (Real first), then the
    interval (All first);
  - the form starts from the name's current declaration;
  - Value appends a definition `x := …`;
  - Nonscalar and Interval with bounds are not offered;
  - the form appends the entry as one undo step;
  - `EvalSettings::assumptions` comes from `Session::assumptions()`;
  - `LATER_PHASES` is removed, and the tests that assert greyed items change.
- **P9.8d `acas-app`:**
  - the row shows the declaration;
  - the scenarios:
    - declare `x` Positive, then Simplify `|x|` gives `x`;
    - declare it Negative, and it gives `-x`;
    - delete both declarations, and it stays `|x|`;
  - the owner's live check.

### P9.6 `acas-expr` + `acas-symplex`: Phase 4 follow-ups 4 and 5
- **Status:** done (2026-12-08): `9cd1255` (tests), `2baa5ef` (feat), `45f28e8` (rule 7),
  refactor `bde6fac`. No golden row and no saved-file text changed.
- **Spec:**
  - `Head::Transpose` replaces the function name `transpose` everywhere it is special-cased:
    the parser, the three printers, `level_of` and the matrix pass;
  - presentation rule 7 becomes a stable partition (numbers first, then names among the simple
    factors), and Factor's own "numbers first with several variables" branch goes.
- **Acceptance:**
  - no golden row changes;
  - the saved-file text of a transpose is unchanged;
  - `just test acas-expr` and `just test acas-symplex`.
- **Commits:** a `refactor(…)` for each item, after any test commit that pins today's output.

### P9.7 Follow-ups before the tag
- **Status:** done (2026-12-08). The owner's live check passed on Linux.
  - **Small bugs:** `dc83dac` (tests), then:
    - `359e44c`: huge rationals keep their value;
    - `38c1c87`: Solve checks the value count;
    - `0746639`: `write_atomic` creates its temporary file exclusively and keeps the
      permissions;
    - `0bbd6e9`: no duplicate parametric curve, no stale default;
    - owner-reported 2026-12-08: a menu clicked open from Help (or Palette or a form) clobbered
      the single `return_mode`, so Esc, Esc left the app stuck in Help with the menus greyed;
      `enter_mode`/`leave_mode` now keep a stack (`saved_return_modes`). `2640fe1` (tests),
      `aa4f6de` (fix); the owner's live check of F1 → menu click → Esc → Esc passed 2026-12-08.
  - **User-visible items:** `7d4033f` (tests), then:
    - `62066c9`: a `·` between word variables;
    - `04ae15a`: `Action::Highlight` and Edit ▸ Author expression;
    - `168db6d`: clicks, Ctrl+wheel zoom, the author hint only in Author mode, palette
      scrolling and greyed chosen rows.
  - **Idle CPU:** measured, and nothing repaints when idle. Every mode settles after one
    frame, a pointer move after three, and a frame costs about 0.4 ms of CPU in release. The
    CPU seen while the mouse moves is egui's repaint per pointer move. `7ccf908` pins it.
    - The same test found the form's text fields had no accessible name; fixed in
      `7cc50d3`.
  - Refactor `1ac080e`.
One sub-step per item, each with a red test first where a test can show it.
- **The Phase 6 user-visible items (acas-commands, acas-app, in series):**
  - a click on an entry highlights it;
  - a click on the author line enters Author mode;
  - `Ctrl` + mouse wheel zooms the math;
  - a visible multiplication between word variables (Word input mode);
  - Edit ▸ Author expression (`A`);
  - the author line's hint shows only in Author mode;
  - ~~the highlight after a command on a part~~: Derive highlights the whole new entry, as
    AkinoCAS does (derive-reference check 50), so this needs no change;
  - idle CPU: measure the frame cost first (as in `tests/frame_cost.rs`), then fix what asks for
    a repaint when idle;
  - the palette scrolls to keep the chosen row visible;
  - a chosen greyed palette row is drawn greyed.
- **The small bugs:**
  - `acas-plot`: `rational_to_f64` uses `BigRational::to_f64`;
  - `acas-commands`:
    - parametric curves are deduplicated in `finish_add`, comparing the expression and the
      range;
    - `restrict()` does not keep a default it removed;
  - `acas-engine`/`acas-symplex`: `solve.rs` checks the lengths before it zips;
  - `acas-session`: `write_atomic` creates its temporary file exclusively, syncs the directory
    after the rename on Unix and keeps the original file's permissions.

### P9.3 Windows packaging
- **P9.3a Spike `spikes/s9-package`** (Claude on the Windows VM):
  - **Status:** done (2026-12-08), in `research/spike-s9-package.md`:
    - the owner chose Inno Setup 7;
    - the GUI subsystem keeps the worker's pipes;
    - `+crt-static` drops `vcruntime140.dll`;
    - a silent per-user install and uninstall are clean.
  - **The candidates:** an MSI (WiX, `cargo-wix`), an Inno Setup `.exe`, and others found in
    current documentation. Use the docs at the time, not memory.
  - **Checks:**
    - the C runtime: a static CRT or the VC redistributable;
    - `#![windows_subsystem = "windows"]`, with the `--engine-worker` child still getting its
      piped stdio;
    - a Start menu shortcut, the `.acas` file association (P), and a clean uninstall;
    - the licence notices in the package.
  - **Results:** `research/spike-s9-package.md`, and the chosen tool in ADR 0031.
  - **Commit:** `docs: spike s9 windows packaging`.
- **P9.3b:**
  - **Status:** done (2026-12-08).
    - The owner chose clap for the command line, cargo-about for the third-party notices,
      and a simple placeholder icon.
    - Commits:
      - `621f19e`: the installer script; the `icon`, `notices`, `release` and `package`
        recipes; the static C runtime;
      - `d34cad0`: version 0.1.0;
      - `69717fd`, `4bcd05a`: the command line with clap, and opening a given file;
      - `7169191`, `a1d1a73`: the window icon.
    - On the VM at `a1d1a73`:
      - `just ci` is green;
      - `just package` builds `akinocas-0.1.0-setup.exe`, 12.5 MB, in about 10 minutes;
      - the exe uses the GUI subsystem and has no `vcruntime140.dll` import;
      - a silent per-user install puts the files, the shortcut, the `.acas` association and
        its icon in place, and the uninstall removes them.
  - `packaging/windows/akinocas.iss`, from the spike's script, with the version taken from the
    workspace and an app icon;
  - `akinocas.exe file.acas` opens the file, so the `.acas` association works. This is in
    `acas-app`, test first;
  - `+crt-static` for the MSVC target;
  - generated third-party notices for the Rust dependencies, with the tool chosen here
    (`cargo-about`, for example);
  - `#![windows_subsystem = "windows"]` in `main.rs`;
  - the `just release` and `just package` recipes, one command per line, both shells;
  - the workspace version goes to `0.1.0`;
  - the licence files (GPL-3, the font licences) go in the package.
- **P9.3c:** **Status:** done (2026-12-08): the owner's check on a clean Windows passed.
  The owner installs the package on a Windows **without Build Tools**, runs it,
  opens a `.acas` file and uninstalls.

### P9.4 README and screenshots
- **Executor:** Claude writes; the owner takes the screenshots. This comes after every behaviour
  change.
- **Spec:**
  - The root `README.md`:
    - what AkinoCAS is, and its Derive heritage;
    - the features of 0.1.0;
    - how to install (the Windows installer) and how to build (`just`);
    - the first keys, pointing to `F1` and `?`;
    - the licence;
    - the status.
  - The screenshots, in both themes, go in `docs/screenshots/` (P; `.screenshots/` is
    git-ignored).
- **Commit:** `docs: readme and screenshots`.

### P9.10 Solve cubics and quartics with symbolic coefficients (ADR 0032)
- **Status:** done 2026-12-08 (`6719d96` tests, `59f884e` feat, `674a1cd` simplify). The owner's
  live check passed for the general cubic (three roots, drawn cleanly, 0.1 s); the quartic was not
  tried. Factor raDical of a symbolic cubic is not
  covered (derive-reference §2i check 57; ADR 0032 Decision 3).
- **Why:** `a·x³ + b·x² + c·x + d = 0` is refused; Derive answers (derive-reference §2i).
- **Scope:** `crates/acas-symplex/src/ops/solve.rs` (or a new `ops/solve/` submodule) and
  `crates/acas-symplex/tests/solve_symbolic.rs`.
- **Spec (Proposed):**
  - Only for a single equation, and only when symplex's `solve` returns `ComputationFailed` and
    the expression is a polynomial in the unknown (`degree(&var)` is `Some`). Never match on the
    error text.
  - Factor in the unknown (`factor_list`). Each factor of degree ≤ 2 goes to symplex's `solve`;
    each factor of degree 3 or 4 goes to `eigenvalues` of its companion matrix, built from
    `coeffs(&var)` divided by the leading coefficient. The roots are the union, each distinct root
    once, in factor order.
  - If any factor of degree ≥ 5 is left, or any step fails, return the original error.
  - Numeric cubics and every equation symplex already solves keep today's answers.
- **Tests (Claude, first):** every root of `x³ + p·x + q`, the general cubic (Real and Complex
  domain), `x³ + x + π`, `x⁴ + p·x + q`, the general quartic and `(x − a)·(x³ + x + a)` is checked by
  substituting numbers, including the cases with b² − 3ac > 0 and one real root, and approximating
  the residual to 0. `x = a` is among the roots of the product. A symbolic quintic is still refused.
- **Executor:** vibe (implementation), Claude (tests, review).
- **Commits:** `test(symplex): …`, `feat(symplex): …`, then a vibe simplify pass.

### P9.11 Solve tries like Derive: xᵏ substitution, complete answers, echo
- **Status:** done (2026-12-08). P9.11a: the owner's decisions are in
  [ADR 0033](adr/0033-solve-echo-and-completeness.md) — echo when every strategy fails, but keep
  symplex's `RootOf` roots when they exist (a numeric quintic); distrust a successful symplex
  answer when it has fewer distinct roots than the sum of the degrees of the distinct
  irreducible factors. P9.11b (`f92a1fe`, xᵏ substitution), P9.11c (`2fc3064`, root-count rule,
  `x^6+p*x^3+q` gets 6 roots, `x^8+p*x^4+q` 8), P9.11d (`be60b6a`, the echo in Derive's shape),
  refactor `e1beea9` (shared `distinct_by_tree`).
- **Why:** P9.10 solves every factor of degree ≤ 4, but `x^6 + p*x^2 + q` is still refused,
  `x^6 + p*x^3 + q` gets only 2 of its 6 roots (symplex reports success, so the P9.10 fallback never
  runs), and an unsolvable equation is an error where Derive echoes it (derive-reference §2i
  checks 58–60). No method solves every polynomial: from degree 5 there is in general no formula
  in radicals (Abel–Ruffini). Derive "always tries" by a chain of strategies and an echo.
- **Scope:** `crates/acas-symplex/src/ops/poly_roots.rs`, `ops/solve.rs`, new tests in
  `crates/acas-symplex/tests/solve_symbolic.rs`; P9.11d also the app's display of the echo.
- **P9.11a Owner decisions:** done, ADR 0033:
  - echo instead of error (P9.11d), in Derive's shape — **but** keep symplex's `RootOf` roots
    for a numeric quintic (`x^5 - x - 1`), where Derive echoes;
  - distrust a successful symplex answer (P9.11c) when its distinct root count is below the sum
    of the degrees of the distinct irreducible factors.
- **P9.11b xᵏ substitution (Executor: Claude tests, vibe implementation):** in
  `symbolic_poly_roots`, a factor whose exponents with non-zero coefficients have a gcd k > 1 is
  solved for y = xᵏ (coefficients `c[0], c[k], c[2k], …`, recursively: factor, formulas up to
  degree 4, xᵏ again); each root r of the reduced polynomial gives the k roots
  `r^(1/k)·ωʲ`, ω = e^(2πi/k), j = 0…k−1. Tests (numeric residuals, as P9.10):
  `x^6 + p*x^2 + q` (6 roots), `x^8 + p*x^4 + q` (8), `x^4 + p*x^2 + q` unchanged (symplex solves
  it), `x^10 + p*x^2 + q` still unsolved (degree 5 in y).
- **P9.11c Complete answers (Executor: Claude tests, vibe implementation):** for a polynomial
  with symbolic coefficients, when symplex succeeds with fewer distinct roots than the sum of the
  degrees of its distinct irreducible factors (`factor_list`), use `symbolic_poly_roots` instead.
  Test: `x^6 + p*x^3 + q` has 6 roots, each with residual 0 (Derive gives 6, check 59).
- **P9.11d Echo (after ADR 0033; Executor: Claude tests, vibe implementation):** when every
  strategy fails, Solve returns the equation instead of an error, annotated `Solve(#n)` like a
  solution: a polynomial in the unknown as (terms with the unknown) = −(the other terms), in the
  unknown's descending powers (`x^5 + p*x = -q`, `x^5 + 3*x^2 + x = p + 1`); anything else as
  `left − right = 0` (`cos(x) - x = 0`). First check how the app shows a Solve result today and
  where the error text goes (status line). Golden rows from checks 58–60.
- **Out of scope:** equations that become a cubic after `t = sin x` or `t = eˣ` inside symplex
  (Derive's answer is unknown, check 60); functional decomposition beyond xᵏ.
- **Commits:** per substep, `test(symplex): …`, `feat(symplex): …`, then a vibe simplify pass;
  ADR 0033 as `docs: …` first.

### P9.9 Phase check
- **Executor:** Claude, with the owner for the live test.
- **Spec:**
  - `just ci` and `just test-slow` on Linux and on the Windows VM;
  - the owner's final live check, on Linux and on Windows from the installed package. It also
    covers the items left pending earlier:
    - Derive check 33 (plot) and check 38 (Quit and Load);
    - the plot GUI on Windows;
  - update the README status row, this section's statuses, ADR 0031 and **M3**.
- **Commit:** `docs: record phase 9 done`.

### P9.5 Tag `v0.1.0`
- **Executor:** the owner, after P9.9: `git tag -a v0.1.0`.

### P10.1 Welcome screen on a bare start (ADR 0036)
- **Status:** done (2026-12-09): `9591aae` (tests), `544cbf8` (feat). The owner's live check of a
  bare start is pending (GUI check, per the owner's rule).
- **Spec:** a Derive-style welcome text in the entry list's space when the app starts without a
  session file: name and version big and centered, copyright, the GitHub repository link, the
  license, the main libraries with their licenses (symplex first, no versions), the bundled fonts
  as a separate smaller list, and the dedication — all in the configured math font. Any first
  action (key, click, wheel) dismisses it and still runs; `akinocas file.acas` shows none.

### P10.2 Plot pane show/hide on F6, location switch separate (ADR 0037)
- **Status:** done (2026-12-09): `1526ca8` (tests), `22b86f7` (feat), docs `7e29743`. The owner's
  live check passed (2026-12-09): `P` opens, `F6` closes in one step and reopens where the pane
  was, View ▸ Plot pane location moves it right ↔ bottom, F1 lists F6.
- **Spec:** View ▸ Show/hide plot pane (`F6`, in Home/Select/Plot) toggles the pane hidden and
  back to its last visible place (persisted as the optional `last_pane` in the session file,
  read as "beside" when absent); View ▸ Plot pane location switches Beside ↔ Under and never
  hides; `P` reopens the pane at the last visible place; `F6` shows in the help key pages and
  next to the menu item.

### After 0.1.0 (moved at the Phase 9 mini-gate, ADR 0031 §1)
- **From Phase 6:**
  - the menu keys through the key machine;
  - the author line parsed twice on a failed accept;
  - a choice field's letters routed in the key adapter;
  - registry flags instead of id lists;
  - per-frame caches;
  - test-only state in the app.
- **From Phase 7:**
  - one place for the aspect-locked bounds (the cross step and Centre under the lock);
  - the stale legend `#n`;
  - implicit contouring misses small ovals and touching curves;
  - colours follow the curve's index;
  - the range form's pending curve;
  - `remove_curve`'s return;
  - key repeat by id prefix.
- **From Phase 8:**
  - SVG points near a pole;
  - SVG ticks differ from the pane's;
  - `FormPurpose`;
  - one spelling of the session settings;
  - background file I/O;
  - `Session::save_to`/`load_from` used by tests only.
- **From the code review:**
  - the god files;
  - public-API discipline;
  - Factor reorders an already-factored product.
- **From Phase 9 (owner, 2026-12-08):**
  - a designed app icon: the 0.1.0 one (`packaging/icon/akinocas.svg`) is a placeholder;
  - `i` as an ordinary name (an index) outside the complex domain: reserved in 0.1.0
    (input-syntax S3a).

---

## Phase 10 — LLM access: the MCP server and `--eval` (post-0.1.0, ADR 0038)

> P10.1/P10.2 above are the earlier post-0.1.0 follow-ups; this phase continues the numbering.
> Decided at the brainstorm on 2026-12-10 (ADR 0038): rmcp SDK; one stateful `Session` per server
> process; live-window mirror in scope; `plot` tool included (SVG); stdio-only transport; tool
> names as listed there; `save`/`open` restricted to `*.acas` under the CWD; default engine time
> limit 60 s; `akinocas --eval 'EXPR'` built first as a stepping stone. Approved by the owner on
> 2026-12-10 on branch `phase-10-mcp`: numbering P10.3–P10.11 kept; `--eval` exit codes 0/1/2;
> rmcp pinned to the newest 0.x at P10.4; new `just mcp-smoke` recipe (added with P10.4).
> Done 2026-12-10 on branch `phase-10-mcp`: P10.3–P10.11 all landed, M4 complete; the only open
> item is the owner's live check of the windowed `--mcp` mirror with a display.

### P10.3 `akinocas --eval 'EXPR'` one-shot
- **Executor:** Claude (tests) → vibe (impl).
- **Scope:** `crates/acas-app/src/args.rs`, `main.rs`, new `crates/acas-app/src/eval.rs` (or a small
  egui-free module in `acas-commands`); `justfile` if a recipe helps.
- **Spec:** new CLI flag `--eval <expr>`; when present, `main` does not start eframe: parse the
  expression with `acas-expr`'s parser, run `EngineOp::Simplify` with default options through a
  `ProcessRunner` on the hidden `--engine-worker` (same `WorkerCommand::current_exe` path the
  app uses), print the result as canonical text on stdout, exit 0. Parse error → message on
  stderr, exit 2; engine error/timeout (60 s) → stderr, exit 1. No window, no session file.
- **Acceptance:** `just test` (golden tests: `akinocas --eval '2x+3x'` prints `5x`, an
  unparseable expression exits 2, `--eval` combined with a file argument is a clap error);
  manual: `just run -- --eval 'sin(x)^2+cos(x)^2'` prints `1`.
- **Commits:** `test(app): --eval golden tests` → `feat(app): akinocas --eval one-shot`.

### P10.4 `acas-mcp` crate skeleton: stdio MCP server with `initialize`/`ping`/`tools/list`
- **Executor:** Claude (tests) → vibe (impl).
- **Scope:** new `crates/acas-mcp/` (`Cargo.toml`, `src/lib.rs`, `src/server.rs`, tests), root
  `Cargo.toml` members glob already covers it, `acas-app` depends on it, `Cargo.lock`,
  `crates/acas-app/src/args.rs` + `main.rs` (`--mcp`, `--headless`, optional file argument).
- **Spec:** add `rmcp` (newest 0.x at implementation time, exact pin, features `server`,
  `macros`, `transport-io`) + `tokio`; the server
  runs on a dedicated thread with its own runtime serving `(tokio::io::stdin(),
  tokio::io::stdout())`; tracing subscriber writes to stderr only. Handler implements
  `ServerHandler` via `#[tool_router]`; `initialize` returns `serverInfo` (akinocas, workspace
  version) and `instructions` (placeholder text now, full manual at P10.11); capabilities
  advertise tools (resources/prompts at P10.11). `main` branches `--mcp` before eframe; headless
  when `--headless` or no display (`WAYLAND_DISPLAY`/`DISPLAY` on Linux; Windows always has one) —
  at this step `--mcp` is always headless (window comes at P10.10).
- **Acceptance:** `just ci` (includes `just deny`); integration test spawning the built binary,
  sending `initialize`/`notifications/initialized`/`ping`/`tools/list` as newline-delimited JSON
  over pipes and asserting the replies (insta snapshot of `tools/list`); stdout purity test (no
  non-JSON line). Also adds the `just mcp-smoke` recipe, which runs the scripted smoke test
  against the built binary.
- **Commits:** `test(mcp): scripted JSON-RPC handshake` → `feat(mcp): acas-mcp stdio skeleton` →
  `feat(app): akinocas --mcp flag`.

### P10.5 Headless stateful core: engine tools over one `Session`
- **Executor:** Claude (tests) → vibe (impl).
- **Scope:** `crates/acas-mcp/src/` (state, tools, runtime), `acas-commands` only if a shared helper
  is missing.
- **Spec:** the MCP runtime owns an `AppState` (behind a state-task channel so concurrent tool
  calls serialize) and runs `update(state, action)` plus a thin effect executor:
  `Effect::EngineJob` → `ProcessRunner` on `spawn_blocking` with the request's `time_limit_ms`
  (default 60 s, per-call override) → `Action::EngineDone`. Tools: `simplify`, `expand`,
  `factor`, `approximate`, `solve`, `check` (mapping to `EngineOp`s, results as canonical text +
  LaTeX), `substitute` (tree substitution in `acas-expr`). MCP `notifications/cancelled` sets the
  job's `CancelToken`. Session tools come at P10.6; `append` behavior for engine results is decided
  there, so here engine tools return the result in the tool response only.
- **Acceptance:** `just test`; pipe-driven integration tests against the `FakeEngine`
  (`acas-engine`'s fake) covering every tool, the time-limit plumbing and mid-call cancellation.
- **Commits:** `test(mcp): tool calls over pipes with the fake engine` → `feat(mcp): stateful
  headless core and engine tools`.

### P10.6 Session tools: `define`, `declare`, `append`, `entries`, `entry`, `reset`
- **Executor:** Claude (tests) → vibe (impl).
- **Scope:** `crates/acas-mcp/src/tools.rs`, `acas-commands` `Action::Mcp…` variant(s) if the GUI
  mirror reuses them (P10.10).
- **Spec:** one stateful `Session` per server: `define(lhs, rhs)` and `declare(name, domain)`
  update the session's definitions/declarations; `append(expr)` parses and appends an entry (with
  provenance), engine results land as entries so `#n` references work in later calls; `entries`
  lists entries (position, input, result); `entry(n)` returns one entry's texts; `reset` clears
  the session. Parse errors come back as tool errors with the parser's message.
- **Acceptance:** `just test`; integration tests: define `f(x) := x^2`, then `simplify(f(3))` →
  `9`; `append('38*42')` then `check('#1 = 1596')` → true; `entry(1)`, `entries`, `reset`.
- **Commits:** `test(mcp): session tools` → `feat(mcp): define/declare/append/entries/entry/reset`.

### P10.7 Calculus wrappers: `derivative`, `integrate`, `limit`, `taylor`
- **Executor:** Claude (tests) → vibe (impl).
- **Scope:** `crates/acas-mcp/src/tools.rs`.
- **Spec:** convenience tools that build the same expressions the UI's `C D`/`C I`/`C L`/`C T`
  commands build (`derivative(expr, var, order?)`, `integrate(expr, var, lower?, upper?)`,
  `limit(expr, var, at, side?)`, `taylor(expr, var, at, degree)`) and run them via Simplify, so
  results match the GUI exactly.
- **Acceptance:** `just test`; pipe tests: `derivative('x^3', 'x')` → `3x^2`,
  `integrate('2x', 'x')` → `x^2`, `limit('sin x / x', 'x', 0)` → `1`.
- **Commits:** `test(mcp): calculus wrappers` → `feat(mcp): derivative/integrate/limit/taylor`.

### P10.8 `plot` tool: SVG out, curve into the session
- **Executor:** Claude (tests) → vibe (impl).
- **Scope:** `crates/acas-mcp/src/plot_tool.rs` (uses `acas-plot`, egui-free).
- **Spec:** `plot(expr, xmin?, xmax?, …)` samples the curve with `acas-plot`'s samplers, exports
  SVG (existing export), returns it as an MCP content block; also `Session::add_curve` so the
  mirrored window shows the plot.
- **Acceptance:** `just test`; pipe test: `plot('x^2')` returns well-formed SVG containing a
  polyline and the session's curve list grows.
- **Commits:** `test(mcp): plot tool` → `feat(mcp): plot tool with SVG and session curve`.

### P10.9 `save`/`open` restricted to `*.acas` under the CWD
- **Executor:** Claude (tests) → vibe (impl).
- **Scope:** `crates/acas-mcp/src/tools.rs`, `acas-session` file I/O.
- **Spec:** `save(path)` / `open(path)` accept only relative or absolute paths that resolve
  under the process CWD and end in `.acas`; anything else is a tool error. `open` replaces the
  session (like loading a file in the GUI).
- **Acceptance:** `just test`; pipe tests: save then open round-trips; `save('/tmp/x.acas')` and
  `save('notes.txt')` are refused when outside the CWD / wrong extension.
- **Commits:** `test(mcp): save/open path policy` → `feat(mcp): save/open under CWD only`.

### P10.10 Live-window mirror: `--mcp` with a display
- **Executor:** Claude (tests) → vibe (impl); owner live check.
- **Scope:** `crates/acas-app/src/` (new `mcp_bridge.rs`, `main.rs`, `app.rs`, `runtime.rs`),
  `crates/acas-commands/src/action.rs` + `update.rs` (the `Action::Mcp…` variant, handled
  egui-free), `crates/acas-mcp` (bridge client side).
- **Spec:** when `--mcp` runs with a display, eframe starts as today and owns the `AppState` on the
  main thread; the MCP thread sends `Action::Mcp…` over an mpsc channel the app drains each frame
  before rendering; engine effects flow through the existing `EngineHost`; a tool call parks its
  JSON-RPC request id against the `JobId`, and the runtime routes the `Action::EngineDone` response
  back to the waiting tool call; `EngineHost::set_waker` repaints so entries appear live. Display
  detection: `WAYLAND_DISPLAY`/`DISPLAY` on Linux, always on Windows; `--headless` forces
  headless. The human can keep typing in the window while the LLM works.
- **Acceptance:** `just ci`; `acas-commands` unit tests of the `Action::Mcp…` handling and JobId
  correlation; app-level test of the per-frame channel drain; the owner's live check: start
  `akinocas --mcp` in a terminal with a display, connect an MCP client, run `append('x^2')` and
  `derivative`, and watch the entries appear in the window.
- **Commits:** `test(commands): Action::Mcp handling` → `feat(app): mcp bridge and window mirror`.

### P10.11 Manual in `instructions`, resource, prompt, docs
- **Executor:** Claude.
- **Scope:** `crates/acas-mcp/src/server.rs` (instructions text), new resource/prompt handlers,
  `README.md`, `.docs/architecture.md` crate table.
- **Spec:** full usage text in `initialize`'s `instructions` (syntax cheat sheet, tool semantics,
  session rules, examples, 60 s limit, cancellation); resource `acas://syntax` (the input-syntax
  summary) and prompt `start_session`; README per-runner snippets (Claude Code
  `claude mcp add akinocas -- akinocas --mcp`, VS Code `.vscode/mcp.json`, Pi, Hermes);
  `architecture.md` gains the `acas-mcp` row.
- **Acceptance:** `just ci`; snapshot of `initialize` result and `tools/list`; README renders.
- **Commits:** `docs: MCP manual, runner snippets, architecture row`.

## Evaluation order (ADR 0041)

Decided 2026-12-13: a preference `[engine] evaluation_order = "whole" | "innermost_first"` (default
`whole`). Simplify and Expand can reduce every sub-expression before its parent and keep the last
good tree, with a partial-result note, when the time limit or an error stops the walk.

- **Executor (every step):** Claude (tests) → vibe (implementation) → vibe `simplify`, unless the
  step says otherwise.
- **S1** `EvalOrder` and `EngineRequest.order` (`acas-engine`, with the struct literals in the other
  crates; done). **S2** `run_ordered` in `acas-engine`. **S3** the app and MCP hosts call it.
  **S4** the preference and its form (`acas-commands`). **S5** the MCP `evaluation_order` argument.
- **Acceptance:** `just ci` green on Linux and the Windows VM; the `whole` goldens unchanged; the
  owner's live check of the preferences form and `9^9^9`.

## Code-review follow-ups (ADR 0042)

Decided to plan 2026-12-13, from [code_review_20261210.md](code_review_20261210.md). Details of the
choices are in [ADR 0042](adr/0042-code-review-follow-ups.md).

- **Executor (every step):** Claude writes the tests, vibe implements, then vibe `simplify`; the
  insta and docs steps are Claude's own.
- **Commits:** `test(<crate>): …`, then `fix(<crate>): …` or `feat(<crate>): …`, then optionally
  `refactor(<crate>): …`.
- **Acceptance:** `just ci`, `just doc` and `just mcp-smoke` green; the owner's live check.
- **A** Session replacement closes the overlays; entering Plot clears the selection
  (`acas-commands`).
- **B** `fold_diff` respects the derivative cap (`acas-symplex`); a request line cap
  (`acas-engine`).
- **C** `is_usable` span, `to_json` returns a `Result`, `Name` validation (`acas-session`,
  `acas-expr`, `acas-engine`). A second plot in a file stays ignored (forward-tolerant format).
- **D** Tracing: one stderr subscriber, `RUST_LOG`, events in the engine, app and MCP.
- **E** Insta snapshots in `acas-session`, `acas-symplex`, `acas-render`.
- **F** Architecture §2, §5 and §6 match the code.
- **Status:** A–F done 2026-12-13. Open: the owner's live check, `just ci` on the Windows VM (the
  render snapshot rounds to 0.1 px; confirm it is stable there).

## Phase 11 — Exploring Derive follow-ups (ADRs 0043–0044, Decided; tiers 2 and 1)

From [research/exploring-derive-ch1-2-gaps.md](research/exploring-derive-ch1-2-gaps.md): replaying
chapters 1–2 of *Exploring Derive* through `akinocas --mcp` left the gaps below. Scope decided by the
owner 2026-12-13: the small fixes and the whole exercises (P11.1–P11.10); radix (ADR 0045), the
step-by-step Build tool and the plot-window controls over MCP are a backlog. The Derive checks that decide
the forms are 61–70 of [research/derive-reference.md](research/derive-reference.md) §2j.

- **Executor (every step unless noted):** Claude writes the tests, vibe implements, then vibe
  `simplify` (a Claude-only step is marked). Vibe sees only the committed HEAD: name the base commit.
- **Commits:** `test(<crate>): …`, then `fix|feat(<crate>): …`, then optionally `refactor(<crate>): …`.
- **Acceptance (every step):** `just test <crate>`, `just lint`, and the step's own check; the phase
  ends with `just ci`, `just doc`, `just mcp-smoke`, the Windows VM and a replay of chapters 1–2 with
  no workaround left.
- **Regression baseline (S1):** `crates/acas-app/tests/exploring_derive.rs` replays the transcript over
  the headless MCP binary with the real engine (`acas-mcp` has no symplex dependency, so its tests cannot).
  A gap test asserts only "is an error" or "is not the book answer"; the step flips it to the book answer.
  No `#[ignore]`: `just test-slow` runs every ignored test.
- **Status (2026-12-14):** done: S0b, S0 (the owner confirmed ADRs 0043 and 0044), S1, P11.1, P11.2, P11.3
  and P11.7 a–d, each with its simplify pass. Open: P11.6, P11.8, P11.9, P11.10 (with P11.4), P11.5 and the
  phase check (`just ci`, `just doc`, `just mcp-smoke`, `just test-slow`, the Windows VM, the owner's live
  GUI checks). `every_gap_of_the_replay_still_fails` now holds only the open gaps (`deg`, word-mode solve,
  parametric plot, `lambertw`); flip each assertion with its step. The large-approximation printing gap
  (P11.6) has no assertion yet; add it with that step.
- **Open question for the owner:** an `inv(M)` function (today `M^-1` and `1/M` invert a matrix).
- **Order:** S0 docs → owner confirms ADRs 0043–0044 → S1 baseline → P11.1, P11.2, P11.3 (parallel vibe jobs,
  disjoint scopes) and P11.6 → P11.7 a–d → P11.8 → P11.9 → P11.10 (with P11.4) → P11.5 → phase check.

### Tier 2 — wrong or missing results (small, independent; do first)

### P11.1 Trailing `=` entries work in `append` (bug in the MCP path) — done
- **Scope:** `acas-commands` (`mcp.rs` `apply`, `run.rs`). The parser already has `parse_input` →
  `Input::Guess` and the GUI uses it; the MCP `append` calls plain `parse`.
- **Spec:** `38*42 =` (rule R1 in `input-syntax.md`) starts the Guess job and replies the new entry's `#n`
  line (`38*42 = 1596`) through both MCP backends; a failed job replies the error and appends nothing.
- **Acceptance:** `just test acas-commands`; `append("38*42 =")` over the real engine.

### P11.2 Simplify reduces complex powers and nested fractions — done
- **Executor:** Claude spike (which symplex call), then vibe. **Scope:** `acas-symplex` (`ops/simplify.rs`,
  `present.rs`).
- **Spec (Derive checks 67):** `simplify((1+i)^13)` → `-64 - 64i`; with `phi(x) := 1+1/x`,
  `simplify(phi(phi(x)))` → `2 - 1/(x+1)` (not a single fraction; `factor` gives `(2x+1)/(x+1)`).
- **Acceptance:** `just test acas-symplex` (goldens); book P11 and P25.

### P11.3 Matrix `1/p` inverts, `.` is the matrix product — done
- **Scope:** `acas-expr` (`lexer.rs`, `parser.rs`: `.` must not clash with decimals, `m.m` vs `1.5`),
  `acas-symplex` (`ops/matrix.rs`).
- **Acceptance (check 66):** `1/p` = `p^-1`; `m.m` = `m*m`.

### P11.6 Large approximations print as `1.024·10^13`
- **Scope:** `acas-expr` printers (canonical, LaTeX, MathML), `acas-render`. Canonical text is the serde
  format and every MCP reply shows it, so the invariant is **round trip**: a property test (any `Decimal`
  prints and lexes back to itself) comes first; the lexer already reads `1.024e13` as `{1024, 10}`.
- **Spec (check 68):** a mantissa with one digit before the point, no trailing zeros, switching at about 10^5
  (and below 10^-5); LaTeX `1.024\cdot 10^{13}`.
- **Acceptance:** `insta` snapshot of the P26 table; no `1024e10`; the owner's live check of the entries pane.

### Tier 1 — whole exercises (ADR 0043 first; the chain is sequential)

### P11.7 ADR 0043 steps: `vector`/`iterates` names → evaluation → element-wise commands → replies — done
- **P11.7a (`acas-expr`):** Claude spike on the representation (a name-aware binder test on `Head::Fn`, or
  two new heads: about 12 files in 4 crates), then tests and vibe; split into compile-fix and behaviour
  steps if new heads win. Parse, canonical round trip, free variables, substitution, printers.
- **P11.7b (`acas-symplex`, new `ops/lists.rs`):** evaluate both (checks 61–62), cap 1 000, empty range.
- **P11.7c (same module):** `derivative`, `integrate`, `limit`, `taylor`, `sum`/`prod` over a list body map
  element-wise (check 63); `solve` does not; a message that names the command and the element.
- **P11.7d (`acas-commands`, `acas-mcp`):** replies, tool descriptions, the `acas://syntax` manual.
- **Acceptance:** book P7, P25 (`iterates`), P26, P27 as typed; `derivative([x,x^2],x)` = `[1, 2x]`.
- **As built:** `Head::Fn("vector"|"iterates")` with a name-aware binder test; each `vector` element is
  simplified; an empty range, a zero step and a count above 1 000 are errors (the tree has no empty list);
  `iterates` gives n+1 terms; Simplify, Expand, Factor and Approximate evaluate the generators, Solve and
  Check do not; a failing element reports `diff: element N: …`.

### P11.8 Plot points, lists, parametric curves, Discrete mode and complex values (ADR 0049, Proposed)
- **Executor:** Claude (docs, tests, Derive checks) → vibe (one job per crate), then vibe `simplify`; commits as the rest of
  the phase. Plan of 2026-12-14, owner choices: `plot` expands `vector`; complex values last; Discrete mode.
- **P11.8a `acas-plot`:** `targets.rs` (`plot_targets`: `vector` expansion with exact bounds, point sets, parametric 2-lists,
  families), `CurveKind::Points`, a dots style in `svg.rs`/`png.rs`. **Acceptance:** `just test acas-plot`.
- **P11.8b `acas-plot` + `acas-session`:** discrete sampler; `Curve.discrete`, `Session::add_curves` (one undo step), file
  field written only when set. **Acceptance:** `just test acas-plot acas-session`, golden file unchanged.
- **P11.8c MCP:** `plot` gets `t_min`, `t_max`, `points`; `plot_add_svg` and `screenshot_reply` use the targets; manual text.
  **Acceptance:** `plot(["[cos(t),sin(t)]","[1,y]"])`; `plot(["vector(x^2-b*x+1,b,-3,3,.5)"])`; `plot(["[[2,3],[-1,1]]"])`;
  `[cos(x deg),sin(x deg)]` over 0..360 with `points` 13; the book's P22 picture.
- **P11.8d GUI:** `P` splits lists, one range form with a `points` field, dots in the pane. **Acceptance:** kittest scenarios;
  the owner's live check.
- **P11.8e complex values:** `acas-plot/complex.rs` over `num-complex` (ADR 0049 §6). **Acceptance:** `re(asin(x))`,
  `im(asin(x))`, `im(sin(x+k*i))`, `abs(x+i)`; chapter 8's plots as typed.
- **P11.8f phase check:** `just ci`, `just doc`, `just mcp-smoke`, `just test-slow`; replay of `r2-ch8b/8c/9*/11`.
- **Status (2026-12-14):** done: S0 (ADR 0049, check 88, this text), P11.8a (`acas-plot` targets, point sets, dots), P11.8b
  (discrete sampler, `Curve.discrete`, `Session::add_curves`), P11.8c (MCP `plot`: `t_min`, `t_max`, `points`, lists, families),
  P11.8d (`P` on lists with one range form that has a `points` field, dots in the pane), P11.8e (complex values in `re`, `im`,
  `phase`, `conj`, `abs`; `num-complex`), each test commit before its feat commit; the replay's chapter 8, 9 and 11 plots
  draw over MCP (`exploring_derive.rs`). The vibe `simplify` pass is applied, and P11.8f ran: `just ci`, `just doc` (no new warning), `just mcp-smoke` and
  `just test-slow` pass. Open: the Windows VM run of `just ci` and the owner's live GUI check (`P` on `[cos(t),sin(t)]` with the `points` field, on a
  `vector(…)` family and on `[[2,3],[-1,1]]`; dots in the pane and in the SVG export). Known: a bracket list that mixes lists
  and expressions (`[x, [cos t, sin t], x^3]`) does not parse (`BadMatrix`), so a mixed family cannot be typed; the
  Plot rules marked Unverified in ADR 0049 are not checked against Derive's own plot.

### P11.9 Trig expand and pi shifts (ADR 0051) — done 2026-12-15
- **Executor:** Claude (docs, tests) → vibe, one job per step, then vibe `simplify` after S2 and S3.
- **Steps:** S1 MCP `simplify` gets `trig` (`acas-mcp` `tools.rs`/`content.rs`, `acas-commands` `mcp.rs`); S2 fixed-point expander
  (`acas-symplex` `ops/trig.rs`, hooked into `simplify_one`: `tan`/`cot` to `sin/cos`, `expand_trig()` repeated, parity and constants
  folded, round and size caps); S3 `pi` shifts reduce in Auto (`sin(x+pi)` → `-sin(x)`); S4 replay tests in
  `acas-app/tests/exploring_derive.rs`. Trigonometry is a command option (ADR 0019) and the GUI form already has it: no menu entry and
  no `set_option`; `log` and `branch` on MCP `simplify` came with Phase 22.
- **Acceptance:** Derive's forms are not reproduced (checks 97–99; owner 2026-12-15): `sin(x+y)`, `sin(x-y)`, `sin(x+pi/6)`,
  `sin(2*x+y)`, `tan(x+y)`, `sin(2x)`, `cos(3x)`, `sin(6x)` expand to an expression equal to the input at fixed numeric points, with golden
  forms pinned; `sin(n*x)` and `tan(x)` stay; `sin(x+180deg)` → `-sin(x)`, `cos(x+pi)` → `-cos(x)`, `cot(x+pi)` → `cot(x)`.

### P11.10 ADR 0044: `set_option`/`get_options`, session `digits` (the `deg` item moved to P11.12)
- **Executor:** Claude (confirm ADR) → vibe, two commits.
- **Scope:** `acas-session` (`digits`, file), `acas-commands` and `acas-mcp` (the tools), `acas-expr` and
  `acas-symplex` (`deg`).
- **Acceptance:** book P15 end to end; options survive `save`/`open`; `undo` reverts an option; `sin(30°)` =
  `1/2` in radian and in degree mode (check 64); `30deg` parses as the unit, not 30·d·e·g.

### P11.12 Angle units `deg`, `°` and `rad` (ADR 0047; replaces the `deg` item of P11.10)
- **Executor:** Claude (docs, tests) → vibe, one job per crate, then vibe `simplify`.
- **Scope:** `acas-expr` (`names.rs`, `lexer.rs`, `print/latex.rs`, `print/mathml.rs`), `acas-symplex` (`context.rs`,
  `engine.rs`), `acas-plot` (`eval.rs`), `acas-commands` (`help.rs`), `acas-mcp` (`content.rs`).
- **Spec:** `deg` and `rad` are reserved constants, `°` lexes to `deg`; radian mode: `deg` = π/180, `rad` = 1; degree
  mode: `deg` = 1, `rad` = 180/π; resolved once at the engine boundary; displayed as `°` and `rad`.
- **Acceptance:** `just test acas-expr acas-symplex acas-plot`; book P7's trig table as typed (`30deg`) in the replay
  test; `sin(30deg)` = `1/2` in both modes; `just mcp-smoke`; the owner's GUI check of `30°` in the entries pane
  and the input preview.
- **Status (2026-12-14):** done: S0 (ADR 0047, Derive checks 78–80), S1 (`acas-expr`), S2 (`acas-symplex`, units
  resolved at the engine boundary), S3 (`acas-plot`), S4 (help rows, MCP manual, `exploring_derive.rs`: P7's table as
  typed with `30deg`, `sin(30deg)` and `30°` in both angle modes), each test commit before its feat commit, then a
  simplify pass. Open: the owner's live GUI check (`30°` and `1 rad` in the entries pane and the input preview; typing
  `°` in the Author field). Known and out of scope (ADR 0047): in degree mode symbolic trig arguments keep the π/180
  factor in the result and inverse functions answer in radians.

### P11.13 Complex-part functions and rectangular complex quotients (ADR 0048)
- **Executor:** Claude (docs, tests) → vibe, one job per crate, then vibe `simplify`.
- **Scope:** `acas-expr` (`names.rs`, `parser.rs`, `print/latex.rs`, `print/mathml.rs`), `acas-symplex` (`to_tree.rs`,
  `from_tree.rs`, new `ops/complex.rs`, `ops/simplify.rs`, `ops/expand.rs`), `acas-plot` (`eval.rs`), `acas-commands`
  (`help.rs`), `acas-mcp` (`content.rs`).
- **Spec:** `re`, `im`, `conj`, `phase` built-ins (aliases `conjugate`, `arg` normalized in the parser, all six reserved);
  mapped to the symplex `Re`/`Im`/`Conjugate`/`Arg` nodes both ways; a rectangular-form pass for quotients with a
  non-real denominator and for `abs` of a complex expression, in Simplify and Expand; the plot evaluator refuses the
  functions.
- **Acceptance:** `just test acas-expr acas-symplex acas-plot`, `just lint`; `simplify (3+4i)/(1-2i)` = `-1 + 2*i`,
  `simplify [re(i^n), im(i^n)]` = `[cos(n*pi/2), sin(n*pi/2)]`, book chapter 8 in the replay test; `just mcp-smoke`; the
  owner's GUI check of `conj(z)` (overline) and `Re`/`Im` in the entries pane and the input preview.
- **Status (2026-12-14):** done: S0 (ADR 0048), S1 (`acas-expr`), S2 (the symplex node mapping), S3 (the rectangular pass in
  `ops/complex.rs`), S4 (help rows, MCP manual, the plot refusal pinned, the chapter 8 replay test), each test commit before
  its feat commit. Open: the vibe `simplify` pass review and the owner's live GUI check. Out of scope (ADR 0048): `sqrt(i)`.

### P11.14 Rational pass in Simplify (ADR 0050 §1, Proposed)
- **Executor:** Claude (tests, Derive checks) → vibe (`acas-symplex/src/ops/rational.rs`, the hook in `ops/simplify.rs`), then vibe `simplify`.
- **Spec:** after `simplify()`, sum the fractions of a sum that share a denominator, cancel each fraction over all variables
  (`ratsimp`; a lone term only when its denominator changes), pull a common factor out of the numerator in our AST; fractions with
  different denominators stay apart; a failure or an oversized result keeps the term. Factor Rational inherits it.
- **Acceptance:** `just test acas-symplex`, `just lint`; golden rows for derive-reference checks 89–92 (`(x^2-y^2)/(x-y)` → `x+y`,
  `(a*c*g-b*c*d)/(a*g-b*d)` → `c`, `4*(3*x+2)/(4*(2*x+1))` → `(3*x+2)/(2*x+1)`, `(a*c*g-b*c*d)/(a*g-b*e)` →
  `c*(a*g-b*d)/(a*g-b*e)`, `1/x+1/y` unchanged); every existing golden still passes or its change is checked against Derive.
- **Status (2026-12-14):** done: tests (`tests/fixtures/simplify.txt`, `factor.txt`, `tests/rational.rs`) before the feat, the vibe `simplify` pass
  applied; Factor Rational also puts a combined quotient in lowest terms. Open: none.

### P11.15 Symbolic and dependent linear systems, `@n` names (ADR 0050 §2–§4, Proposed)
- **Executor:** Claude (tests) → vibe (`acas-expr/src/lexer.rs`; `acas-symplex/src/ops/solve.rs`; `acas-mcp` texts), then vibe `simplify`.
- **Spec:** `@` + digits is one name (input-syntax N8); `solve` of a system tries `symplex::polysys::linsolve` with the unknowns
  reversed (unique, parametric with `@1`, `@2`, … in the order of the unknowns, inconsistent → none), then falls back to
  `solve_system_ex`; the identity `3x+1=3x+1` gives `x = @1`; a system with more free names than equations and no `vars` answers a
  clear error; the values go through the P11.14 pass.
- **Acceptance:** `just test acas-expr acas-symplex acas-commands acas-mcp acas-app`, `just lint`, `just mcp-smoke`; derive-reference
  checks 93–95 as golden rows; chapter 6 in `exploring_derive.rs` (general 2×2 solution, its substituted check → `c = c`, `f = f`, the
  dependent system); numeric systems unchanged.
- **Order:** P11.14 and the `@n` lexer step first (independent), then the solve step, then the MCP texts and the replay test.
- **Status (2026-12-14):** done: `@n` names (input-syntax N8, `acas-expr`), `solve` with `linsolve` (`ops/solve.rs`), the MCP texts, the chapter 6
  replay tests in `exploring_derive.rs`; every step test-first with its vibe `simplify` pass; phase check green (`just ci`, `just doc`,
  `just mcp-smoke`, `just test-slow`) and a windowed replay of the 36 scenarios (only the expected lines changed). Open: the Windows VM run of `just ci`.

### P11.16 Exact trig values at rational multiples of pi (ADR 0052, Proposed) — done 2026-12-15
- **Executor:** Claude (Derive checks 100–102, ADR, tests, docs) → vibe (`acas-symplex` `ops/trig.rs`, the hook in `ops/simplify.rs`), then vibe `simplify`.
- **Spec:** `evaluate_special_angles` in `ops/trig.rs`: a trig call of a rational multiple of pi with reduced denominator in {5, 8, 10, 12}
  is replaced by `eval().simplify()` of the call alone (our AST, never `to_ex`); called from `simplify_one` after `reduce_half_turns`,
  then one more `simplify()` when it changed something; `call_value` of the Trigonometry Expand fold uses the same evaluation.
- **Acceptance:** `just test-file acas-symplex trig_special_angles` (Derive's forms for checks 100; `sin(pi/8)`-style forms by a numeric check over
  the whole set; `sin(pi/7)`, `sin(pi/16)`, `sin(1)` unchanged; degree and radian mode; `check`; Trigonometry Expand of `sin(x + pi/12)`),
  `just test acas-symplex`, `just lint`, `just ci`, `just doc`, `just mcp-smoke`, and a windowed replay of the chapter 9 unit-circle items.
- **Source of the gap:** [research/book-walkthrough-gaps.md](research/book-walkthrough-gaps.md) item 1.
- **Status (2026-12-15):** done: Derive checks 100–102 and the ADR, `tests/trig_special_angles.rs` (9 tests) before the feat, the vibe `simplify` pass applied
  (one shared bottom-up rewrite for `fold`, `reduce_shifts` and `evaluate_calls`); `just ci`, `just doc` and `just mcp-smoke` green and a windowed replay
  (`sin(15deg)`, `cos(pi/5)`, `vector(sin(15 k deg), k, 0, 6)`; `sin(pi/7)`, `sin(pi/16)`, `sin(pi/18)` unchanged). Open: the owner confirms ADR 0052.

### P11.17 MCP ergonomics (ADR 0053) — done 2026-12-15
- **Executor:** Claude (ADR, tests, docs, verification) → vibe, one job per step, then vibe `simplify` after each feat.
- **Steps:** A printer: a negative numeric literal prints as a negation (`acas-expr/src/print/`); B descriptive parse and declare errors, the
  trailing `=` pointer (`acas-commands` `mcp.rs`, `declare_form.rs`); C `InputText`, numbers accepted for input-syntax arguments
  (`acas-mcp`); E `compact` default reply format (`acas-mcp` `tools.rs`, `content.rs`, README, the tests that pin two blocks); D `transient`
  on the engine tools and `substitute` (`acas-commands` `mcp.rs`, `run.rs`; `acas-mcp`); F display-free investigation of the debug-build hang.
- **Acceptance:** each step test-first; `just ci`, `just doc`, `just mcp-smoke`; a windowed replay of the failing walkthrough calls (see
  ADR 0053 and the plan) shows one-line `plot` replies, one block per engine reply, numbers accepted, descriptive errors, no entry with
  `transient`, and `-(-5)` / ` - 547/39` from `substitute`.
- **Source:** [research/book-walkthrough-gaps.md](research/book-walkthrough-gaps.md), MCP ergonomics section.
- **Status (2026-12-15):** done, every step test-first with its vibe `simplify` pass (E and D share one): A (`acas-expr` printers: a sign after a sign is
  parenthesised; the parser's own `Neg[Neg[5]]` and `Div[Neg[547],39]` were the source, not negative literals as first assumed; no golden elsewhere
  changed, two `acas-expr` pins did), B (`describe_parse_error`, `NameError`), C (`InputText`), E (`compact` default; `exploring_derive.rs` asks `plot` for
  `format: "text"`), D (`transient`). F: the debug binary answers `settings` in 2 ms headless, so a slow debug build is not the cause; the windowed relay
  woke the window before the request was in its channel (egui runs the repaint callback synchronously), fixed in `acas-app/src/mcp.rs` (`relay_requests`)
  with a test that fails on the old order. That is a real lost wake-up, not proven to be the hang seen once on the debug build (no display in this
  session; not reproduced). Open: a windowed run of the replay and the Windows VM `just ci`.

### P11.5 Numeric roots and `LambertW`
- **Executor:** Claude spike (does `ops/approximate.rs` evaluate `RootOf`/`LambertW`?), then vibe.
- **Scope:** `acas-expr` (`lambertw(x, k)` round-trips), `acas-symplex`.
- **Acceptance:** `approximate(solve(x^10=2^x))` gives numbers; `approximate(LambertW(…))` works.

### P11.11 Undefined and infinite values: `zoo` and `nan` (ADR 0046)
- **Executor:** Claude (docs, tests, the `check` spike) → vibe, one job per crate, then vibe `simplify`.
- **Scope:** `acas-expr` (`names.rs`, `parser.rs`, `print/latex.rs`, `print/mathml.rs`), `acas-symplex`
  (`to_tree.rs`, `from_tree.rs`, `ops/approximate.rs`), `acas-engine` (`worker.rs`), `acas-commands` (`help.rs`),
  `acas-mcp` (`content.rs`).
- **Spec:** `1/0`, `tan(pi/2)`, `cot(0)` → `zoo`; `0/0`, `inf-inf` → `nan`; `ln(0)` → `-inf`; the aliases `uinf` and
  `undef` parse to the canonical names; replies show `zoo` and `nan`, the screen `±∞` and `?`; `approximate` keeps the
  values; a list with such an element evaluates; the worker's parse-back refusal has its own message.
- **Acceptance:** `just test acas-expr acas-symplex acas-engine`, `just lint`; book P7's trig table with
  `angle_unit=degree` (the table as typed needs `deg`, P11.10); `just mcp-smoke`; the owner's GUI check of `±∞` and `?`.
- **Status (2026-12-14):** done: S0 (ADR, checks 75–77), S1 (`acas-expr`), S2 (`acas-symplex`), S3 (`acas-engine`
  message), S4 (help rows, MCP manual, `exploring_derive.rs`: `1/0`, `0/0`, `uinf+1` and P7's table in degree mode),
  each test commit before its feat commit. Open: the owner's live GUI check (`±∞` and `?` in the entries pane and the
  input preview), the vibe `simplify` pass, (ADR 0046 Decided 2026-12-14, `undef` confirmed).

### Backlog (not in this phase)
- The other nullary engine constants (`EulerGamma`, `Catalan`, `GoldenRatio`, booleans), after P11.11.
- ADR 0045 radix (book P23); the step-by-step Build tool `apply_step(entry, op, operand)` (ADR 0013 defers
  step-by-step explanations); plot-window controls over MCP (cursor, per-axis scale and ticks).
- To reproduce before filing: the stray glyph above `x :∈ Real` (entry #62 of the replay), with a screenshot
  test. Closed: Solve under a Real declaration (Derive ignores it too, check 65).

## Phase 12 — Exploring Derive replay fixes (ADR 0054; plans A and B)

From [research/exploring-derive-ch1-14-fresh-replay-2026-12-15.md](research/exploring-derive-ch1-14-fresh-replay-2026-12-15.md).
Plan A ([plans/phase-12a-wrong-results.md](plans/phase-12a-wrong-results.md)) fixes the two silent wrong results; plan B
([plans/phase-12b-cheap-evaluations.md](plans/phase-12b-cheap-evaluations.md)) the cheap evaluation gaps and starts after A is
committed. The Derive checks are 103–105 of [research/derive-reference.md](research/derive-reference.md) §2j.

- **Executor (every step unless noted):** Claude writes the tests, vibe implements, then vibe `simplify`.
- **Acceptance (every step):** `just test <crate>`, `just lint`, and the step's own check; the phase ends with `just ci`,
  `just doc`, `just mcp-smoke` and the Windows VM.

### P12a.0 Docs
Derive checks 103–105, ADR 0054. Result: Derive does **not** evaluate `g(2)` for `g(x):=DIF(x^3,x)` (it gives `DIF(2^3,2)`), so
the user-function part of P12a.2 is not built; matching Derive or refusing is a follow-up decision.

### P12a.1 Reserved bound variable is an error
`acas-expr` (`names.rs`, `error.rs`, `parser.rs`), `acas-symplex` (`engine.rs`), `acas-commands` (`mcp.rs`): parser and MCP
refuse, the engine guards, old files still open.

### P12a.2 `vector`/`iterates` evaluate inner binders first
`acas-symplex` (`ops/lists.rs`).

### P12a.3 Phase check
Replay of the `r4-*` files and the old scenario files; `just ci`, `just doc`, `just mcp-smoke`; the owner's Windows VM run.

- **Status (2026-12-15):** P12a.0–P12a.3 done, each test commit before its fix commit and a vibe `simplify` pass after each fix;
  `just ci`, `just doc` (no new warning), `just mcp-smoke` green; the replay changed only the intended lines. Open: the owner's
  Windows VM `just ci`.

### P12a.4 A function call pastes its argument into binders (ADR 0054 §5)
`acas-expr` (`substitute_text`), `acas-engine` (`Env::expand`), `acas-symplex` (`to_tree`/`from_tree`: a `sum`/`prod` whose
index is not a name stays). Derive checks 105–106; the owner chose to match Derive (2026-12-15).

- **Status (2026-12-15):** done, tests before fixes and a vibe `simplify` pass; no existing test changed; `just ci`, `just doc`
  (no new warning), `just mcp-smoke` green; the replay of the 41 scenario files is unchanged by this step. Open: the owner's
  Windows VM `just ci`.

### P12b Cheap evaluation gaps (ADR 0055)
Plan B: `mod`/`gcd`/`lcm`/`comb` on exact numbers (`acas-symplex` `ops/integers.rs`), `factor` of a constant expression, `solve` of one absolute
value, the 14 special function names read back (`acas-expr` `names.rs`, `acas-symplex` `to_tree.rs`), a dot after a number and a space
(`lexer.rs`). Derive checks 107–110.

- **Status (2026-12-15):** P12b.0–P12b.6 done, each test commit before its fix commit and one vibe `simplify` pass over the feat commits;
  `just ci`, `just doc` (no new warning), `just mcp-smoke`, `just test-slow` green; the replay of the 45 scenario files changed only the
  intended lines. ADR 0055 is **Decided**. Open: the owner's Windows VM `just ci`.

## Phase 13 — Command-valued expression forms (ADR 0056)

`iterate(f,x,x0,n)`, `iterates(f,x,x0)` without a count, `solve(…)`, `factor(…)`, `expand(…)` and the empty list `[]` evaluate inside an expression, so chapters 7 and 11 of
*Exploring Derive* run as typed and `#n` references compose (Simplify, Expand, Factor and Approximate all see the evaluated value). Derive checks 111–115.

- **P13.0** ADR 0056 and the syntax rule F6a — done.
- **P13.1** `acas-expr`: the names and arities, the bound unknowns of `solve`, the empty vector in the parser, the printers and the normal form — done.
- **P13.2** `acas-symplex`: `ops/lists.rs` evaluates the forms bottom-up (`ops/iterates.rs`, `ops/commands.rs`); `EvalMode` carries the Approximate `digits` for the repeat test of a
  count-less `iterates`; Simplify runs the pass in two phases so a `factor` value survives the Simplify; the operations map over `[]` without building a symplex tree — done.
- **P13.3** MCP surface: the pointer for `solve`/`factor`/`expand` is gone (it stays for `simplify(…)`, `approximate(…)`, `approx(…)`), the instructions, the `acas://syntax` rows and the
  `solve` tool description list the forms, `plot` refuses `iterate`, `iterates` and `solve` — done.
- **P13.4** Replay of the ten chapter scenarios, Derive checks and docs — done.

- **Status (2026-12-16):** P13.0–P13.4 done, each test commit before its feat commit and one vibe `simplify` pass over the `acas-expr` and `acas-symplex` feats; `just ci` pieces
  (fmt, clippy, the workspace tests) green. A `vector` range that never reaches its bound is `[]` (ADR 0043 "as in Derive"), done as a follow-up on 2026-12-16. Follow-ups, not in
  this phase: `solve` with a second argument for `factor`/`expand`, and the open gaps of the walkthrough note.

## Phase 14 — A `piecewise` value for parametric sums and integrals (ADR 0057)

`sum(r^n,n,1,m)`, `integrate x^n` and every parametric integral whose answer has a special case (`e^(a*x)`, `sin(a*x)`, `cos(n*x)`, `1/(a*x+b)`, `a^x`, …) answered
`opaque node "Piecewise"` — the engine's case split, which the adapter kept as an opaque node and then refused. They now answer a `piecewise(v1, c1, …, else)` call, a built-in function
(no new head), and the logarithmic family is anchored at `x = 1` as in Derive, so `lim(int(x^n,x),n,-1)` is `ln(x)`. Derive checks 116–119.

- **P14.0** ADR 0057 and the syntax rule F6b — done.
- **P14.1** `acas-expr`: the name and its arity, relation-level argument parsing with a condition check, the canonical, LaTeX (`cases`) and MathML (braced table) printers — done.
- **P14.2** `acas-symplex`: `to_tree`/`from_tree` convert the call to and from `ExprTree::Piecewise` (an unprintable case stays opaque); Simplify picks a decided case and keeps an undecided one — done.
- **P14.3** calculus answers: with the conversion in place `sum` and `int` keep the case split; the tests check every answer by substituting parameter values — done.
- **P14.4** the anchoring at `x = 1` in `ops/calculus.rs::eval_integral` — done.
- **P14.5** `acas-render` lays the braced table out (display-list test); the owner confirmed the window on 2026-12-16 (braced table, `if` spacing, `#n` reference, copy as LaTeX, `cannot plot piecewise`).
- **P14.6** MCP instructions, `acas://syntax` text, tool descriptions, help rows `F6b`; `plot` refuses a `piecewise` — done.
- **P14.7** replay (`r6-piecewise.txt`; the ten chapter scenarios change only on the three former `Piecewise` errors), Derive checks and docs — done.

- **Status (2026-12-16):** P14.0–P14.7 done, each test commit before its feat commit; fmt, clippy and the workspace tests green. Known limits: the engine differentiates each case on its own
  (`diff(sum(r^n,n,1,m), r)` is `0` in the `r = 1` case); a `<` condition prints as `0 > x` (the engine has no `<`); `integrate(x^n, x, a, b)` with symbolic bounds echoed (closed in Phase 15); no plot of a `piecewise`; `and`/`or` conditions.

## Phase 15 — A definite integral with symbolic bounds is `F(b) - F(a)`, with a warning (ADR 0058)

`integrate(x^n, x, a, b)`, `1/x`, `1/(x^2+k)`, `x^n*ln(x)`, `1/(a*x+b)` and `(a*x+b)^n` between symbolic bounds echoed: symplex refuses a definite integral when it cannot decide the
sign of a bound or parameter. They now answer the antiderivative at the bounds, as Derive does (the `piecewise` case split stays), and the reply carries a **warning** — a new
`EngineOutput.warning`, shown in yellow in the status line and as a `warning:` line in the MCP reply — that names the fallback and hints `declare`. Derive checks 120–123.

- **P15.0** ADR 0058 and Derive checks 120–123 — done.
- **P15.1** the warning channel: `EngineOutput.warning`, `MessageKind::Warning`, `StatusLine.warning` painted with `warn_fg_color`, the Simplify chain carries the first warning, the MCP reply line and `"warning"` field, the CLI's stderr — done.
- **P15.2** `acas-symplex`: `ops/calculus.rs::fallback`/`definite_from` with structural guards (a bound at `inf`, `zoo`, `nan` or a power of `0` stays an echo; a purely numeric integral keeps the engine's verdict), warnings collected through `simplify::run` — done.
- **P15.3** MCP instructions and the `integrate` description name the warning and `declare`; end-to-end test through the tools — done.
- **P15.4** a vibe simplify pass over the feats — done.
- **P15.5** replay (`r7-definite.txt`; the ten chapter scenarios do not change), docs — done; the owner confirmed the yellow warning and the declared-symbols answer in the window on 2026-12-16.

- **Known limits:** an interval that crosses a singularity is answered like Derive does (the warning says so); `1/(x^2+k)` comes out as symplex's complex-logarithm form, not Derive's `atan`;
  `(a*x+b)^n` nests two case splits; improper integrals and Derive's `?` for a bound at a pole still echo; `ln(abs(b))` where Derive prints `LN(b)`; no numeric sample check.

## Phase 16 — Plot a `piecewise`, case by case (ADR 0059)

`plot` refused every `piecewise` (`cannot plot piecewise`). The f64 evaluator of `acas-plot` gets a piecewise node (first true case, `else`, or `NaN`), and the adaptive sampler cuts a line at a
jump, so the cases of the geometric-sum and integral answers draw, and `floor`/`sign` steps lose their vertical bars.

- **P16.0** ADR 0059, docs — done.
- **P16.1** `acas-plot`: `Op::Piecewise` (first true case, `else`, or `NaN`; only the chosen value is evaluated) and `piecewise` as its own plot target — done.
- **P16.2** the adaptive sampler cuts a line at the depth limit when the chord is still longer than a segment (a jump), so `floor`/`sign` steps lose their vertical bars too — done.
- **P16.3** MCP instructions and `plot` description, commands and end-to-end tests — done.
- **P16.4** a vibe simplify pass over the feats — done.
- **P16.5** replay (`r8-plot-piecewise.txt`: two paths for the jump, one for the sum answer, two around a gap; the ten chapter scenarios do not change), docs — done; the owner confirmed in the window on 2026-12-16 that `piecewise(x^2, x < 0, x + 1)` draws two pieces with no vertical bar, that the simplified sum plots, and that the piecewise sum answer is refused as a surface while `m` is free and plots once `m := 5` is defined (the `floor` steps were not shown).

- **Known limits:** a lone `r = 1` case is one sample and never shows by itself; no open/closed circles at a jump; an implicit curve with a `piecewise` can show a spurious contour at a jump;
  parameters must be defined.

## Phase 17 — a `<` condition keeps its direction when the engine returns it (ADR 0057)

symplex has only `>` and `>=`, so `Simplify` of `piecewise(1, x < 0, 2)` answered `piecewise(1, 0 > x, 2)`. The adapter's `from_tree` now turns a `>`/`>=` whose left side has no free symbol and
whose right side has one around (`x < 0`, `x <= 5`); a condition with symbols on both sides is unchanged.

- **P17.0** ADR 0057 amended — done.
- **P17.1** tests (`from_tree`, the `piecewise.txt` fixture, the tools end to end) — done.
- **P17.2** the flip in `acas-symplex/src/from_tree.rs` (`relation`) — done.
- **P17.3** replay (the ten chapter scenarios, `r6`, `r7` unchanged), docs — done; the owner confirmed in the window on 2026-12-16 that Simplify keeps `if x < 0` and `if x ≤ 3`, and that the simplified entry plots with the jump at `x = 3` cut.

- **Known limits:** `x < y + 1` still reads `y + 1 > x`; a typed `0 > x` reads `x < 0`.

## Phase 18 — a proven divergent integral is `inf` or `-inf` (ADR 0060)

`1/x` and `1/√x` over `(1,∞)`, `1/x` and `1/x²` over `(0,1)`, `x` over `(0,∞)` echoed; Derive answers `inf` (and `-inf` for a negative integrand). symplex proves these divergent
(`SymplexError::Divergent`), so the adapter answers `inf` / `-inf` when the integrand's sign is provable on bounds that do not cross 0 (the variable declared positive or negative, the other symbols
keeping their declarations). `1/x^(t+1)` with `t` positive, which echoed although `x^(-t-1)` integrates, now integrates: an unevaluated integral is retried once with its integrand simplified and denested.
Derive checks 124–126; Phase 19 adds `declare` with an interval.

- **P18.0** ADR 0060, Derive checks 124–126 — done.
- **P18.1/P18.2** `acas-symplex/src/ops/calculus.rs` (`integral_with_retry`, `divergent_answer`), tests `calculus_improper.rs` and the tools end to end — done.
- **P18.3** a vibe simplify pass — done.
- **P18.4** replay (`r9-improper.txt`; the ten chapter scenarios change only in the chapter 14 integrals — `1/x^b` over `(1,10)` now answers its `piecewise` through the retry —, `r7` only in `1/x` over `(0,1)`), docs — done; the owner confirmed in the window on 2026-12-16 that `int(1/x, x, 1, inf)` simplifies to `inf`, `int(1/x, x, -1, 1)` still echoes, and `int(1/x^(t + 1), x, 1, inf)` gives `1/t` after `t :∈ Real (0, ∞)`.

- **Known limits:** reversed bounds stay with symplex (`-int(…)`); bounds across 0, an integrand of unknown sign and `sin(x)` to `inf` echo; Derive's `?` rows echo.

## Phase 19 — `declare` with an interval (ADR 0061)

`b :∈ Real (1, ∞)` (and `[`, `-∞`, fractions, decimals) is a declaration; the engine gets the sign class it implies, and an integral that stays unevaluated is retried with the variable shifted by the bound, so the book's `int(1/x^b, x, 1, inf)` answers `1/(b - 1)` with `b > 1`.
The five old intervals, their `.acas` text and the Declare form's other choices do not change. Each step: test commit (Claude), feat commit (vibe, `time_limit` ≥ 2400 s), then a vibe `simplify` pass.

- **P19.0** ADR 0061, the S5 rule, the Declare form note, the ADR 0031 §7 note, the walkthrough gap — done (docs only).
- **P19.1** `acas-expr`: the `range` interval word, `open(v)`/`closed(v)` ends, the parser, the printers, rule 4, `Expr::declaration_interval()`, `exact_number`; tests `crates/acas-expr/tests/declare_interval.rs` (and `declare.rs`) — done.
- **P19.2** `acas-session` (`assumptions()` strings `b > 1`, `b >= 1/2`, `b < 5`, `b <= -2`; `declaration_expr`) and `acas-engine` (`Assumption::parse`, `VarDomain` non-`Copy` with `Above`/`Below`, serde); `acas-commands` (Declare form Range + Bounds, `current_declaration`; the request `DeclareInterval`) and `acas-mcp` (`declare` `interval`, tool text, instructions) — done.
- **P19.3** `acas-symplex`: `context.rs` sign class of a bound; `ops/calculus.rs` shifted retry (`shifted_answer`, accepted only without a calculus node); tests `calculus_interval.rs` (`b > 1`: `1/x^b` over `(1,inf)` → `1/(b - 1)`; `b > -1`: `x^b` over `(0,1)` → `1/(b + 1)`; `b < -1`: `x^b` over `(1,inf)` → `-1/(b + 1)`; `b ∈ (0,1)`: `1/x^b` over `(0,1)` → `1/(1 - b)`; echoes for `b > 0` only, undeclared `b`, a closed end that admits the divergent point) — done.
- **P19.4** a vibe simplify pass over P19.1–P19.3 — done.
- **P19.5** replay (`r10-declare-interval.txt`; the ten chapter scenarios and `r6`–`r9` unchanged), docs — done; the owner confirmed in the window on 2026-12-16 that Declare ▸ Variable… with Real, Range and Bounds `(1, ∞)` gives `b :∈ ℝ (1, ∞)`, that Simplify of `int(1/x^b, x, 1, inf)` gives `1/(b − 1)`, that the typed line is accepted, and that the form greys Bounds and Value until their Interval and Domain are picked and shows the domain as `ℝ`, `ℤ`, `ℂ` (the save and reload was not shown; a session test covers it).

- **Known limits:** the shift covers integrals only (limits, sums and Solve see the sign class); bounds are exact numbers; Complex takes no interval; symplex spells some quotients its own way (`1/(-b - 1)`, `-(1/(1 - b))`), equal in value.

## Phase 20 — Simplify evaluates functions of a complex constant (ADR 0062)

`simplify sin(3+4i)` → `sin(3)*cosh(4) + cos(3)*sinh(4)*i`, `ln(1+i)`, `i^i`, `sqrt(i)`, `(3+4i)^(1/2)`, `asin(2)`, `acos(2)`, `asin(i)`, `atan(i/2)` and `re(asin(2))` evaluate. One post-pass in `acas-symplex` (`ops/complex_args.rs`) after symplex's own simplification; nothing changes in the other crates.
Each step: test commit (Claude), feat commit (vibe, `time_limit` ≥ 2400 s, `scope` set), then a vibe `simplify` pass.

- **P20.0** ADR 0062, derive-reference checks 127–135, the gap 5 note — done (docs only).
- **P20.1** tests `crates/acas-symplex/tests/complex_arguments.rs` for the core: trigonometric and hyperbolic functions, `exp` (only with exact parts), `ln`, powers of a complex base (a real base with a complex exponent stays); guards (`sin^2+cos^2 = 1`, real arguments, a Complex variable, Degree mode, Branch, a vector) — done.
- **P20.2** feat: `ops/{complex_args.rs, complex.rs, mod.rs, simplify.rs}` (a post-pass after symplex's simplification) — done. **P20.3** a vibe simplify pass — done.
- **P20.4** tests for `asin`, `acos` of a rational beyond 1 and of a pure imaginary, and `atan` of a pure imaginary inside the unit disc; `re(asin(2))` → `pi/2` — done.
- **P20.5** feat: the inverse functions in `complex_args.rs`, odd for a negative argument — done. **P20.6** a vibe simplify pass — done.
- **P20.7** replay (`r11-complex-args.txt`; the ten chapter scenarios and `r6`–`r10` unchanged except chapter 8's `e^(i pi/3)`, `e^(i pi/4)` and `re(asin 2)`, which now evaluate), `just mcp-smoke`, docs — done; the owner confirmed in the window on 2026-12-16 that Simplify gives `sin(3)cosh(4) + cos(3)sinh(4)i` for `sin(3+4i)`, `π/2 − ln(√3 + 2)i` for `asin(2)` and `π/2` for `re(asin(2))`, and that the plots of that constant (the line at π/2) and of `re(asin x)` (−π/2 below −1, `asin x` between −1 and 1, π/2 above) draw.

- **Known limits:** `atan(2i)`, a Complex variable and a symbolic real `asin(x)` stay as typed; a complex quotient keeps the rectangular pass's nested spelling; `exp(1+i)` stays (Derive keeps it); the hyperbolics are `cosh`/`sinh`, not Derive's exponentials.

## Phase 21 — Solve inequalities (ADR 0063)

`solve` of `2x<12`, `x^2>4`, `abs(x)<3` answered "solving inequalities is not available yet". symplex's sign-chart solver (`Ex::solve_gt/ge/lt/le`, read with `SetEx::as_intervals`) gives the pieces; the adapter turns each into an
entry: a half line `x > a`, a bounded piece the new chained relation `a < x < b` (`Head::Chain`, ascending only, round-trips through `.acas`), a point `x = a`, every value `x = @1`, none no entry, and an unevaluated one echoed.
Derive checks 136–141; Derive's own `-1<=x<=1` for `(x-1)/(x+1)<=0` is wrong at the pole and AkinoCAS gives `-1 < x ≤ 1`.
Each step: test commit (Claude), feat commit (vibe, `time_limit` ≥ 2400 s, `scope` set), then a vibe `simplify` pass.

- **P21.0** ADR 0063, Derive checks 136–141, input-syntax R6, notes in ADR 0027 and 0012, the walkthrough gap 11 — done (docs only).
- **P21.1** `acas-expr` the chain: `Head::Chain(ChainKind)`, the parser (an ascending chain instead of `ChainedRelation`), the four printers, normal form, `relation.rs` refusal, `serde`, `acas-session` entry kind; tests `crates/acas-expr/tests/chain.rs` — done.
- **P21.2** `acas-symplex` numeric inequalities: new `ops/inequality.rs`, `ops/solve.rs` routes `<`, `≤`, `>`, `≥` (the unknown real); the chain maps over its parts in Simplify, Expand, Factor and Approximate; tests `tests/solve_inequality.rs` and the rewritten refusals — done.
- **P21.3** commands, MCP and help text; `exploring_derive.rs` `solve_inequalities_give_the_books_answers`, `scenarios.rs` — done.
- **P21.4** symbolic linear coefficients (`k*x<12` → `x*sign(k) < 12/abs(k)`, `2x+3y<6` for `x`); non-linear symbolic echoes — done.
- **P21.5** replay `r12-inequalities.txt` (the 63 older scenario files change only in their inequality lines), `just test`, `just lint`, `just fmt-check`, `just test-slow`, `just mcp-smoke` — done; the owner confirmed in the window on 2026-12-17 that Solve on `abs(x)<3` gives the chain entry `−3 < x < 3` and on `x^2>4` the two entries `x < −2` and `x > 2` (status `Solve(#3)`); a save and open through the MCP server keeps the chain (`kind: equation`, text `-3 < x < 3`) and it simplifies; open: the Windows VM `just ci`.

- **Known limits:** `and`/`or`, `≠`, systems of inequalities and periodic solutions are out; ascending order (Derive's varies).

## Phase 22 — `branch` and `log` arguments on the MCP tools

Branch Principal/Real/Any and Logarithm Auto/Expand/Collect are command options of Simplify (ADR 0019) that the engine and the GUI form already have, but the MCP tools
always ran the defaults: `McpOp::Simplify` carried only `trig` and the calculus wrappers built their node with `SimplifyOptions::default()`. *Exploring Derive* chapters 12 and 16 need
`Manage ▸ Branch ▸ Real` (`(-8)^(1/3)` → `-2`; `int(1/(x-1)^(2/3),x,0,3)` → `3*2^(1/3) + 3`, not `3*2^(1/3) - 3/2 - 3*sqrt(3)*i/2`). ADR 0051 §1 deferred `log` and `branch` to "the options work".
Derive checks 142–143; the engine already gives the same values, so the phase is plumbing, tests and docs. Owner decisions 2026-12-17: `branch` on `simplify` and on every calculus tool (`derivative`, `integrate`,
`limit`, `sum`, `prod`, `taylor`); `log` on `simplify`. `expand`, `factor`, `approximate`, `solve` get neither (Branch changes Simplify only).
Each step: test commit (Claude), feat commit (vibe, `time_limit` ≥ 2400 s, `scope` set), then a vibe `simplify` pass.

- **P22.0** Derive checks 142–143, this section — done (docs only).
- **P22.1** (done) tests: `acas-commands/tests/mcp.rs` (`McpOp::Simplify { options }`, `branch` on the calculus ops), `acas-mcp/tests/tools.rs` (arguments reach the engine options, unknown values are `invalid params`), `acas-app/tests/exploring_derive.rs` (the chapter 12 and 16 values on the real engine).
- **P22.2** (done) feat: `acas-mcp/src/tools.rs` (`BranchArg`, `LogArg`, the argument structs), `acas-commands/src/mcp.rs` (`McpOp`, `engine_op`, `node_op`), `acas-mcp/src/content.rs` (the manual).
- **P22.3** (done) a vibe simplify pass (the shared `branch` description and sentence, `bounded_children`). **P22.4** (done 2026-12-17) docs (ADR 0051 note, gap report), `just ci`, `just doc`, `just mcp-smoke` green; a live windowed session gives `-2` and `3*2^(1/3) + 3` under `branch: real`, the complex forms without it, and `invalid params` naming `principal, real, any` for a bad value.

- **Known limits:** Branch changes Simplify only, so `approximate` of a complex result stays principal; the calculus tools take `branch` but not `log`.

## Phase 23 — Reserved Derive built-ins and the cheap ones implemented (ADR 0064)

A Derive built-in AkinoCAS lacks (`asec`, `step`, `trace`, `sech`, …) parses as a product: `sech(0)` is `0`, `trace(M)` multiplies every cell by `trace`; in character mode `step(2)` is `2*e*p*s*t`. The phase
reserves every such name from Derive 3.14's function list (`DERIVE.HLP`; statistics, finance, Boolean and utility-file names stay out), so any use is the error "`name` is a Derive function that AkinoCAS does
not implement", then implements the cheap ones, each leaving the table in its own commit. Derive checks 144–148.
Each step: test commit (Claude), feat commit (vibe, `time_limit` ≥ 2400 s, `scope` set), then a vibe `simplify` pass. Vibe's specs carry the comment rules of `CLAUDE.md`.

- **P23.0** ADR 0064, input-syntax F7, Derive checks 144–148, this section — done (docs only).
- **P23.1** (done) reservation. Tests `crates/acas-expr/tests/reserved_names.rs` in both input modes (error, no silent product, no variable or definition, `chi` only before `(` in word mode, the three aliases, character-mode longest
  match), the guard test (table and built-ins disjoint; every Derive name is implemented, reserved or out of scope). Feat: `ParseErrorKind::NotImplemented`, `UNIMPLEMENTED_FUNCTIONS` and `is_unimplemented_function` in
  `acas-expr/src/names.rs`, `is_character_mode_name`, `name_operand`, the definition checks, `FUNCTION_ALIASES`. Then the replay of the 63 scenario files: only inputs that used a reserved name change.
- **P23.2** (done) `sech csch asec acsc acoth asech acsch`: register as built-ins (one argument), evaluate through symplex or a rewrite, plot evaluators (`acas-plot` `eval.rs`, `complex.rs`), the LaTeX and MathML names.
  Tests `acas-symplex/tests/` (Derive check 145 values) and `acas-expr/tests/`.
- **P23.3** (done) `trace dimension perm element identity_matrix cross`: `acas-symplex/src/ops/matrix.rs` and `ops/integers.rs`, `builtin_accepts` arities (`element` 2 or 3, `perm` 2, `cross` 2, `identity_matrix` 1). Check 148.
- **P23.4** (done) `if step chi`: `if(r,t,f)` → `piecewise(t, r, f)` with relation-level argument parsing, `step`, `chi` as `sign` rewrites, `chi` Greek rule, plots. Checks 146–147.
- **P23.5** (done 2026-12-17) replay scenario `r13-reserved-builtins.txt`, `just ci`, `just mcp-smoke`, help text and MCP manual, a gap-report note, the table of reserved names reduced to what is still open.

- **Window check (owner, 2026-12-17, screenshots):** the plot pane draws `step(x)` (0 left of the origin, 1 right of it), `chi(1,x,3)` (1 between 1 and 3), `sech(x)` (a bell of height 1) and `if(x>0,x,-1)` (the line for `x > 0`, -1 elsewhere; the legend and the entry show the `piecewise` it is); Simplify gives `π/3` for `asec(2)`, `sign(x)/2 + 1/2` for `step(x)`, `5` for the trace, `[−3, 6, −3]` for the cross product and a typeset 4×4 identity matrix; the author line underlines `charpoly` in red with the message "`charpoly` is a Derive function that AkinoCAS does not implement" and previews `stepx` as `step(x)`.
- **As built:** the reservation and the parser (P23.1) took one vibe job; the names were registered in `acas-expr/src/names.rs` by hand and the plot evaluators (`acas-plot`), the engine functions (`acas-symplex`) and
  `if` (`acas-expr` parser) were three parallel vibe jobs, each followed by a simplify pass; `just ci`, `just doc` and `just mcp-smoke` are green, the 63 scenario files replayed against the pre-phase binary differ only on the
  lines that used a reserved or new name.
- **Known limits:** `step(0)` is `1/2` where Derive leaves it undefined; the statistics, finance and Boolean names stay silent products; `charpoly`, the vector calculus names, `random`, `prime`, `next_prime`, the
  expression-decomposition group, the vector-editing group, `mods` and `approx` stay reserved, not implemented.

## Phase 24 — Session precision (digits and modes) and radix (ADR 0065)

Derive's `Options Precision` (digits, Exact/Mixed/Approximate) and `Options Radix` (input and output base) are session settings the book changes constantly; AkinoCAS has only a per-call `digits` and no radix. The phase adds `precision`, `digits`,
`radix_in` and `radix_out` to the session settings, with the window forms Session ▸ Precision… and Radix… and the MCP `set_setting`/`settings` tools (no new tool). Derive checks 149–154. The `digits` gap is P11.10.
Each step: test commit (Claude), feat commit (vibe, `time_limit` ≥ 2400 s, `scope` set), then a vibe `simplify` pass. Vibe's specs carry the comment rules of `CLAUDE.md` and the ADR's rules for the step.
Commits follow the project rule (`git add`, one-line message, stop) unless the owner allows otherwise for the session.

- **P24.0** (done) ADR 0065 (amends 0044, supersedes 0045), Derive checks 149–154, input-syntax L2c, this section — done (docs only; the help rows come with the steps that make them true).
- **P24.1** (done) `acas-session` (`settings.rs`, `file.rs` mirror: new fields read with defaults, written only when not default) and `acas-engine` (`settings.rs` `EvalSettings.precision`/`precision_digits`, serde defaults). Tests: round trip, old file and old request text, undo.
- **P24.2** (done) `acas-symplex` (`engine.rs`, `ops/approximate.rs`): the precision pass after Simplify, Expand, Factor and Solve (Approximate: every non-integer numeric subterm; Mixed: not exact rationals); `evaluate_lists` uses `EvalMode::Approx(digits)` for Simplify under
  Approximate. Tests: the rows of checks 149–151, integers stay, the `approximate` command ignores the mode.
- **P24.3** (done) `acas-commands` (`settings.rs` `eval_settings`, `mcp.rs`, `run.rs`) and `acas-mcp` (`tools.rs`, `content.rs`): digits resolution, `set_setting`/`settings` with `precision` and `digits`, optional `approximate.digits`; `just mcp-smoke` cases. Parallel with P24.2.
- **P24.4** (done) window: forms Session ▸ Precision… and Radix… (`precision_form.rs`, `radix_form.rs`, registry, menu), status-line text and status-bar indicator, the Approximate form's default digits. **Window check by the owner.**
- **P24.5** (done) `acas-expr` (`print/radix.rs`, `latex.rs`, `mathml.rs`, `NumberStyle`), `acas-render` (`render` takes the radix), `acas-app` (`entries.rs`, `layout_cache.rs` key), `acas-commands` (`update.rs`, `export.rs`): the output radix as ADR 0065 item 4. Independent of P24.2–P24.4.
- **P24.6** (done) `radix_out` over MCP: `set_setting`, the `base N:` reply line, the `json` `radix` object, the `approximate` digits scaling; the book's P23 end to end.
- **P24.7** (done) `radix_in`: `lex(input, radix)`, `ParseContext.radix_in`, `Session::parse_context` (`acas-expr` `lexer.rs`, `parser.rs`, `error.rs`); the base-10 behaviour is byte-identical.
- **P24.8** (done) replay scenario `r14-precision-radix.txt` (old binary against new on all scenarios), gap report, ADR "as built", help rows (`radix`, `precision`), this section marked done, `just ci`, `just mcp-smoke`, `just doc`, the owner's window check of P24.4–P24.7.

Milestones: **M0** spikes done (G0) · **M1** first light (P2.9) · **M2** v1 feature-complete
(Phase 8) · **M3** release 0.1.0 · **M4** LLM access (Phase 10).

- **Window check (owner, 2026-12-17, screenshot):** with Mixed precision and 12 digits and the input base 16 the status line reads `mixed 12 · base 16→10`; `π` and `√2` simplify to `3.14159` and `1.41421` (6 digits, then `3.14159265359` and `1.41421356237` after the digits were raised to 12), `32` stays exact, `x^4-1` factors, and the author line previews `0ff` as `255`.
- **As built (2026-12-17):** tests first for each step (`precision_radix_settings`, `precision_settings`, `precision_modes`, `precision_digits`, `radix_output`, `radix_display`, `radix_text`, `radix_input`, `precision_radix_forms`, MCP `precision_settings` and `radix_settings`), then vibe jobs — P24.2 (symplex), P24.3 (commands and MCP) and P24.5 (printers) in parallel, then P24.4, P24.6 and P24.7 in parallel — and one vibe `simplify` pass over all of it
  (shared form helpers, one settings commit path, one base-10 constant). Two vibe changes were refused and fixed by hand: a rule that a run on the same expression supersedes a pending MCP job (the test now answers its jobs) and reading `2e3` as the integer 2000 in character mode (the test was wrong). The precision pass rounds like the Approximate command (an earlier
  truncation was removed), Mixed approximates an irrational product whole, and a negative imaginary decimal prints as a subtraction (this also fixes the Approximate command). `just ci` is green; the 63 older replay scenarios differ from the Phase 23 binary only in the `settings` listing and in the settings that were errors (`digits`, `precision`, `radix`).
- **Known limits:** see "As built" in ADR 0065 (rounding where Derive truncates, no `Notation`, settings are not worksheet entries, an old entry follows the current base, Mixed and Approximate work on AkinoCAS's exact result).

Milestones: **M0** spikes done (G0) · **M1** first light (P2.9) · **M2** v1 feature-complete
(Phase 8) · **M3** release 0.1.0 · **M4** LLM access (Phase 10).
