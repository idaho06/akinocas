# AkinoCAS — design documentation

Output of the founding brainstorm session on **2026-12-02** (owner + Claude). No code exists yet.

## Status labels (used in every document)

| Label | Meaning |
|---|---|
| **Decided** | confirmed by the owner |
| **Proposed** | suggested by Claude, not yet confirmed — confirm before relying on it |
| **Unverified** | factual claim that needs a check or a spike |

## Reading order

1. [`vision.md`](vision.md) — what AkinoCAS is, for whom, principles, Derive inspiration.
2. [`architecture.md`](architecture.md) — crates `acas-*`, rules, data flow, core types, testing.
3. [`input-syntax.md`](input-syntax.md) — parsing rules (character/word mode, implicit
   multiplication, precedence), written as numbered rules and test tables.
4. [`interaction.md`](interaction.md) — modes, key map, menus, forms, which-key.
5. [`document-model.md`](document-model.md) — entries, definitions, snapshots, undo, JSON/TOML formats.
6. [`rendering.md`](rendering.md) — MathML + `formulary` pipeline, highlight, fonts, glyph painting.
7. [`plotting.md`](plotting.md) — 2D plots, sampling, evaluator.
8. [`development-workflow.md`](development-workflow.md) — commit protocol, TDD loop with vibe, `just`.
9. [`implementation-plan.md`](implementation-plan.md) — phases, spikes, steps.

## Decisions (ADRs)

| ADR | Title | Status |
|---|---|---|
| [0001](adr/0001-platform-language-license.md) | Platform, language, license, audience | Decided |
| [0002](adr/0002-cas-engine-symplex.md) | CAS engine: symplex behind an adapter | Decided |
| [0003](adr/0003-own-ast-and-syntax.md) | We own the AST and the input syntax | Decided |
| [0004](adr/0004-math-rendering-pipeline.md) | Rendering via MathML + formulary; LaTeX for export | Decided (library final after spike S3) |
| [0005](adr/0005-interaction-model.md) | Keyboard-first, mixed modal; menus/forms for settings | Decided (key map Proposed) |
| [0006](adr/0006-command-registry.md) | One command registry for keys, menus, palette | Decided |
| [0007](adr/0007-document-model.md) | Numbered entries, snapshot results, whole-session undo | Decided |
| [0008](adr/0008-input-syntax-modes.md) | Input modes, implicit multiplication, precedence setting | Decided |
| [0009](adr/0009-file-formats.md) | JSON sessions, TOML preferences and key map | Decided |
| [0010](adr/0010-crate-architecture.md) | Layered `acas-*` crates, one-way data flow | Decided |
| [0011](adr/0011-engine-execution.md) | Engine in a killable child process, serializable, cancellable | Decided |
| [0012](adr/0012-v1-scope.md) | v1 scope | Decided |
| [0013](adr/0013-step-by-step-deferred.md) | Step-by-step explanations deferred | Decided |
| [0014](adr/0014-development-workflow.md) | TDD, just, manual commits, vibe | Decided |
| [0015](adr/0015-hosting-provider-neutral.md) | GitHub as plain remote, no hosted CI | Decided |
| 0016, 0017 | reserved: renderer (spike S3), egui version and keyboard (spike S5) | — |
| [0018](adr/0018-guess-and-check.md) | Guess and check in v1: `expr =`, Check, equation arithmetic | Decided (details Proposed) |
| [0019](adr/0019-command-options-not-global-settings.md) | Transformation choices are command options, not global settings | Decided (option lists Proposed) |

Research: [`research/2026-12-02-crate-evaluation.md`](research/2026-12-02-crate-evaluation.md)
(engines, layout libraries, egui ecosystem, with versions and dates);
[`research/spike-s1-symplex.md`](research/spike-s1-symplex.md) (spike S1: symplex round trip and
capabilities — **passed**);
[`research/spike-s2-cancel.md`](research/spike-s2-cancel.md) (spike S2: time limits and cancellation —
**passed**, recommends a child-process engine worker);
[`research/derive-reference.md`](research/derive-reference.md) (how Derive 3.14 worked and how
*Exploring Derive* used it, with the features AkinoCAS may adopt).

## Decision log of the brainstorm (chronological)

1. Docs in `.docs/`, written at the end of the session; Claude challenges assumptions.
2. Constraints: solo, Rust, Linux + Windows, mathematicians/data scientists, Claude Pro + Vibe, open source.
3. Idea: Derive-inspired CAS, `symrust` engine, `egui` frontend, LaTeX-like rendering, 2D/3D plots,
   modal keyboard workflow, mouse for configuration.
4. Contradictions raised: `A` used for both Author and Algebra; "mouse-only settings" vs "full
   keyboard workflow" → resolved by a prefix command tree and keyboard-reachable menus/forms.
5. Mixed modal style; subexpression selection wanted; primary audience math/students; GPL-3 fine.
6. `symrust` rejected after source inspection; **`symplex`** chosen.
7. Step-by-step explanations: later. Document model: Derive-like numbered list. Input: one-line + preview,
   rendering "rich like LaTeX".
8. Rendering: own pipeline via MathML + `formulary` (alternative allowed if the spike finds better).
9. Crates renamed `acas-*`; focus on extensible, maintainable architecture; structured standard
   formats (no Derive compatibility); definitions with `:=` in v1.
10. Snapshot results; Derive-like "variables are words" session option; `*`, `·`, space are
    multiplication; whole-session undo; plugins later.
11. Implicit multiplication precedence selectable, default normal (`1/2x` = ½·x); tight mode uses
    option (a) (space counts as implicit).
12. Implementation rules: TDD, `just`, manual commits with STOP, small commits, vibe for small
    implementation tasks.

Later decisions (implementation session, 2026-12-02):

13. Hosting: GitHub as a plain remote, no provider CI or features; `just ci` locally (ADR 0015).
14. Spike S1 passed: symplex stays; the adapter converts our AST ↔ symplex's public `ExprTree`.
15. Spike S2 passed: the engine runs in a killable child process in v1 (ADR 0011, Decided).
16. When the owner works from the phone app, they may ask Claude to run the agreed `git commit`.

Derive research session (2026-12-02), from the Derive 3.14 manual and *Exploring Derive*:

17. Vision §2 rewritten from checked facts ([`research/derive-reference.md`](research/derive-reference.md)).
18. `e` always Euler's number, `i` the imaginary unit only in the complex domain (input Q3).
19. `sin x` without parentheses is accepted for one simple argument; ambiguous cases are errors with
    hints (input F2; ADR 0008 amended).
20. v1 gains guess and check (ADR 0018). Lists and tables, Build-style step tools and plot extras
    stay for later.
21. Transformation choices are command options; no global sticky settings (ADR 0019).

## Progress (where to continue)

| Step | Status |
|---|---|
| P0.0 repository init | done |
| P0.1 workspace + toolchain pin, P0.2 justfile, P0.3 license + cargo-deny | done (`just ci` green) |
| P0.4 hosted CI | dropped (ADR 0015) |
| S1 symplex round trip + capabilities | done, passed — [`research/spike-s1-symplex.md`](research/spike-s1-symplex.md) |
| S2 time limits + cancellation | done, passed — [`research/spike-s2-cancel.md`](research/spike-s2-cancel.md) |
| S3 renderer comparison | **next**; needs the owner at a display (screenshots) |
| S5 egui keyboard | needs the owner at a display |
| Windows VM setup | done: `ssh akinocas-win`, MSVC + Rust + just, `just ci` green on Windows — [`development-workflow.md`](development-workflow.md) §9 |
| S4 build times + Windows | can start (Windows VM ready) |
| S6 symplex relations + command options | can start (ADR 0018, 0019); must finish before Phase 4 |
| Phase 1 (P1.2 lexer, P1.6 character mode) | can start in parallel once input-syntax Q6–Q8 are answered; P1.1 can now use S1's findings |
| Gate G0 | after S3–S5: re-plan Phases 2–9 |

## Open questions (to confirm with the owner)

| # | Question | Proposal | Where |
|---|---|---|---|
| 1 | Proposed defaults: layout, domain real, radians, exact-first, plot features, help | as in table | interaction.md §7 |
| 2 | Draft key map and plot-mode keys | as drafted | interaction.md §3 |
| 3 | `2e3` scientific notation vs `2·e·3` | number 2000 | input-syntax.md Q1 |
| 4 | Character mode `x2` | `x·2`; `x_2` for subscripts | input-syntax.md Q2 |
| 6 | Command on a selection: replace in the entry, or output only the part? | replace in the entry (Derive-like), option for part only | document-model.md §2 |
| 7 | Re-evaluate: append a new entry or replace? | append | document-model.md §2 |
| 8 | GPL-3.0-or-later vs -only | or-later | ADR 0001 |
| 9 | Session file extension | `.acas` | ADR 0009 |
| 11 | Default math font | Latin Modern Math | rendering.md §4 |
| 12 | Character mode: short Greek names (`xi`, `mu`, `nu`, `eta`…) collide with letter pairs | match only longer Greek names + `pi`; short ones via word mode or Unicode | input-syntax.md Q6 |
| 13 | How to define multi-letter names in character mode | LHS of `:=` always read in word mode (Derive agrees: declared names are multi-letter in any mode) | input-syntax.md Q7 |
| 14 | Typed decimals exact or approximate (`1.5`) | exact (3/2) | input-syntax.md Q8 |
| 15 | Input rules presented but not explicitly confirmed: canonicalization on Enter, context-dependent `f(…)`, `^`/minus precedence | as written | ADR 0008 items 5, 6, 8, input-syntax.md (P rules) |
| 16 | Who writes the tests: Claude, or vibe from a Claude-written test list (cheaper)? | Claude for parser/semantics; vibe for repetitive table tests | development-workflow.md §2 |
| 17 | Commits per TDD step: separate test / feat / refactor commits (2–3 owner commits per step)? | yes | development-workflow.md §4 |
| 19 | Exact large integers beyond symplex's default caps (`2^1001`, `1000!` stay unevaluated) | find the symplex call/config; keep runaway cases killable | research/spike-s2-cancel.md §3 |
| 20 | Entry numbers: Derive's labels were stable (moving an entry kept its number; an explicit Renumber command). Keep our positional `#n` + hidden stable id? | keep positional | document-model.md §1; derive-reference.md D18 |
| 21 | Guess-and-check details: Check key `K`, verdicts true / false / unknown, equation-arithmetic rules for inequalities, Substitute not simplifying by default | as in ADR 0018 | ADR 0018; input-syntax.md R1–R4 |
| 22 | Use the *Exploring Derive* activities (factoring patterns, many ways to solve x²−5x+6=0, guess by substitution) as acceptance scenarios, and later as built-in tutorial sessions (Derive's demo files)? | yes as acceptance scenarios from Phase 6; tutorials later | derive-reference.md §9, D9 |
| 23 | Run the owner's Derive 3.14 copy in DOSBox for a hands-on session before the UX phases? | optional; useful before Phase 6 | derive-reference.md §0 |
| 24 | Should Substitute leave its result unsimplified (Derive; the book's "substitute the guess, then Simplify" idiom), with `Ctrl+Enter` to simplify? | yes; needs a tree substitution in `acas-expr` (symplex evaluates eagerly) | ADR 0018; interaction.md §3 |
