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
| [0004](adr/0004-math-rendering-pipeline.md) | Rendering via MathML + formulary; LaTeX for export | Decided (library confirmed by S3, ADR 0016) |
| [0005](adr/0005-interaction-model.md) | Keyboard-first, mixed modal; menus/forms for settings | Decided (key map Decided at G0, ADR 0021) |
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
| [0016](adr/0016-math-renderer.md) | formulary + our glyph-texture painter, STIX Two Math default (spike S3) | Decided |
| [0017](adr/0017-egui-version-and-keyboard.md) | egui 0.38 and our own keyboard layer (spike S5) | Decided |
| [0018](adr/0018-guess-and-check.md) | Guess and check in v1: `expr =`, Check, equation arithmetic | Decided (some details Proposed) |
| [0019](adr/0019-command-options-not-global-settings.md) | Transformation choices are command options, not global settings | Decided (Factor and Branch 2026-12-03; Expand and Simplify layout 2026-12-04, ADR 0024) |
| [0020](adr/0020-derive-behaviour-by-default.md) | Derive's behaviour is the default for open choices | Decided |
| [0021](adr/0021-gate-g0-decisions.md) | Gate G0 decisions: commands on a part (rewrite vs build), keys `L`/`X`, 6 digits, radians, layout | Decided |
| [0022](adr/0022-ui-fonts.md) | UI fonts: bundled Noto Sans + Mono (OFL), not egui's default fonts (Ubuntu Font Licence) | Decided |
| [0023](adr/0023-nested-groups-in-canonical-text.md) | Nested groups in canonical text: parentheses keep a same-head group on load; round trip modulo C6 | Decided |
| [0024](adr/0024-phase-4-engine-decisions.md) | Phase 4 mini-gate: one entry per solution, Factor extensions from roots, `--engine-worker`, no memory cap, 30 s limit, Derive's option layout | Decided (step details Proposed) |
| [0025](adr/0025-relations-inside-vectors.md) | Relations inside vectors: systems for Solve, `EIGENVALUES` results (input-syntax R5) | Decided |
| [0026](adr/0026-phase-5-commands-and-keys.md) | Phase 5 mini-gate: key map modes from the registry, defaults until forms, sync engine until P6.7, `AppState` owns the mode, `Rewrite \| Build \| App` | Decided (step details Proposed) |
| [0027](adr/0027-phase-6-app-ux.md) | Phase 6 mini-gate: every math command opens a form (`S Enter`), `#n` field first, Enter runs, back to Home after a command on a part, refuse while busy, menus §4, inequalities after v1 | Decided (step details Proposed) |
| [0028](adr/0028-phase-7-plotting.md) | Phase 7 mini-gate: plot as written with definitions expanded (simplify-first preference), curves copy their expression, pane Beside first, no colours in the form, curves undoable and view not | Decided (step details Proposed) |
| [0029](adr/0029-phase-8-persistence.md) | Phase 8 mini-gate: native file dialog, whole-session LaTeX export, Save/Discard/Cancel on unsaved changes, more clipboard commands, Declare variable moved to Phase 9 | Decided (step details Proposed) |
| [0030](adr/0030-code-review-fixes.md) | Code-review fixes before Phase 9: mode gating in `update()`, caps on exponents, names and derivative orders, F10 through the key map, app state through actions | Decided (step details Proposed) |
| [0031](adr/0031-phase-9-polish-and-release.md) | Phase 9 mini-gate: user-visible follow-ups and small bugs before the tag (refactors after 0.1.0), Declare variable as a visible entry, Windows installer only, help in a side pane, Light/Dark/System themes | Decided (step details Proposed) |
| [0032](adr/0032-symbolic-cubic-quartic-solve.md) | Solve cubics and quartics with symbolic coefficients: when symplex refuses, factor and solve each degree-3/4 factor with symplex's parametric Cardano/Ferrari (via the companion matrix's eigenvalues); symplex's form, not Derive's, which is wrong under our branch conventions | Decided (helper details Proposed) |
| [0033](adr/0033-solve-echo-and-completeness.md) | Solve tries like Derive: xᵏ substitution, complete answers (root count vs. factor degrees), echo when every strategy fails but `RootOf` kept for a numeric quintic | Decided |
| [0034](adr/0034-author-from-select.md) | Author mode from Select: `A` keeps the selection so F3/F4 paste the selected part into the author line | Decided |
| [0035](adr/0035-choice-letter-on-last-field-submits.md) | An option letter on a form's last field submits the form at once (Quit's `D` discards and quits immediately) | Decided |
| [0036](adr/0036-welcome-screen-on-bare-start.md) | Welcome screen on a bare start: name, version, copyright, links, licenses, dedication; any first action dismisses it | Decided |
| [0037](adr/0037-plot-pane-show-hide.md) | Show/hide the plot pane on F6, location switch separate | Decided |
| [0038](adr/0038-mcp-server-and-eval.md) | LLM access: `akinocas --mcp` MCP server over stdio (rmcp) with one stateful session, live-window mirror, plot tool, 60 s limit; plus the `akinocas --eval` one-shot | Decided |
| [0039](adr/0039-mcp-llm-ergonomics.md) | MCP ergonomics for LLM runners, six self-contained items (P1 screenshot PNG, P2 plot multi/transient/set-view/raster-safe SVG, P4 structured replies, P6 `parse` dry-run, P7 `steps` show-work, P8 live `acas://entries` resource + `undo`/`redo`) | Decided |
| [0042](adr/0042-code-review-follow-ups.md) | Code-review follow-ups (2026-12-10): session replacement closes overlays, request-line cap, `fold_diff` within the derivative cap, tracing with `RUST_LOG`, insta snapshots | Proposed |
| [0043](adr/0043-list-generators-and-elementwise-commands.md) | `vector`/`iterates` list generators and commands applied to each list element (supersedes the ADR 0012 deferral) | Decided |
| [0044](adr/0044-word-input-mode-and-session-options.md) | `set_option`/`get_options` for MCP, a session `digits`, the `deg` unit | Decided |
| [0045](adr/0045-radix-options.md) | `Options Radix` for integer input and output, no literal base syntax (superseded by 0065) | Superseded |
| [0049](adr/0049-plot-points-lists-and-complex-values.md) | Plot: points, lists and `vector` families, Discrete mode, `t` range over MCP, complex values inside `re`/`im`/`conj`/`phase` (supersedes ADR 0048 §5 and ADR 0028 §6 for `i`) | Proposed |
| [0050](adr/0050-rational-cancellation-and-symbolic-linear-systems.md) | Rational pass in Simplify (cancel over all variables, sum fractions with one denominator, keep different ones apart), `solve` of symbolic and dependent linear systems with `linsolve` and `@n` arbitrary constants | Proposed |
| [0051](adr/0051-trigonometry-expand-to-a-fixed-point.md) | Trigonometry Expand to a fixed point (`trig` on MCP `simplify`, `tan`/`cot`, parity and constants folded), reduction of `pi` shifts in Auto, forms differ from Derive's by decision | Decided |
| [0052](adr/0052-trig-values-at-rational-multiples-of-pi.md) | Simplify evaluates `sin`/`cos`/`tan`/`cot`/`sec`/`csc` at rational multiples of pi with denominators 5, 8, 10, 12 (Derive's set), through symplex `eval`; forms accepted by equivalence | Proposed |
| [0053](adr/0053-mcp-reply-and-argument-ergonomics.md) | MCP: compact replies by default (`compact`/`text`/`json`), numbers accepted as expressions, descriptive parse and declare errors, `transient` engine calls, negative literals printed as negations | Decided |
| [0054](adr/0054-reserved-bound-variables-and-inner-binders.md) | Every binder refuses a reserved name (`i`, `e`, `pi`, …) as its variable; `vector`/`iterates` evaluate inner binders first | Proposed |
| [0055](adr/0055-integer-functions-abs-solve-and-readable-names.md) | `mod`/`gcd`/`lcm`/`comb` evaluate on exact numbers, `factor` of a constant expression, `solve` of one absolute value, the 14 printed names read back, a dot after a number and a space is the product | Decided |
| [0056](adr/0056-command-valued-expression-forms.md) | `iterate`, `iterates` without a count, `solve(…)`, `factor(…)`, `expand(…)` evaluate inside an expression; `[]` is a value; `approx` is not added (Derive 3.14 does not approximate) | Decided |
| [0057](adr/0057-piecewise-values.md) | `piecewise(v1, c1, …, else)` is a built-in function; parametric sums and integrals keep their case split; Derive's x = 1 anchoring for the logarithmic family | Decided |
| [0058](adr/0058-definite-integral-fallback.md) | A definite integral with symbolic bounds falls back to F(b) − F(a) like Derive, with a yellow status-bar warning that hints `declare` | Decided |
| [0059](adr/0059-plot-piecewise.md) | A `piecewise` plots pointwise (first true case, else, or a gap); a plot line is cut at a jump | Decided |
| [0060](adr/0060-improper-integrals.md) | A proven divergent definite integral is `inf` or `-inf` when its integrand's sign is provable; a shape retry for `1/x^(t+1)` | Decided |
| [0061](adr/0061-declare-with-an-interval.md) | `declare` with an interval `b :∈ Real (1, ∞)`: bounds in the declaration node, the sign class they imply for the engine, a shifted retry for integrals | Decided (engine approach), syntax and surfaces Proposed |
| [0062](adr/0062-complex-argument-evaluation.md) | Simplify splits a function of a complex constant (`sin(3+4i)`, `ln(1+i)`, `i^i`, `asin(2)`) into `re + im*i`, hyperbolic parts as `cosh`/`sinh`; one post-pass in the adapter | Decided |
| [0063](adr/0063-solve-inequalities.md) | Solve inequalities: one entry per piece, a chained relation `a < x < b` (`Head::Chain`) for a bounded piece, the correct boundary where Derive is wrong, a symbolic linear step | Decided |
| [0064](adr/0064-reserved-derive-built-ins.md) | Derive built-ins AkinoCAS lacks are reserved names with a "not implemented" error; the cheap ones (reciprocal functions, `trace`, `if`, `step`, …) are implemented | Decided |
| [0065](adr/0065-session-precision-and-radix.md) | Session precision (digits, Exact/Mixed/Approximate) and radix (output, then input) in the window and over MCP; amends 0044, supersedes 0045 | Decided |

Research: [`research/2026-12-02-crate-evaluation.md`](research/2026-12-02-crate-evaluation.md)
(engines, layout libraries, egui ecosystem, with versions and dates);
[`research/spike-s1-symplex.md`](research/spike-s1-symplex.md) (spike S1: symplex round trip and
capabilities — **passed**);
[`research/spike-s2-cancel.md`](research/spike-s2-cancel.md) (spike S2: time limits and cancellation —
**passed**, recommends a child-process engine worker);
[`research/spike-s3-render.md`](research/spike-s3-render.md) (spike S3: math renderer comparison —
**passed**, formulary + our glyph-texture painter);
[`research/derive-reference.md`](research/derive-reference.md) (how Derive 3.14 worked and how
*Exploring Derive* used it, with the features AkinoCAS may adopt);
[`research/phase4-probes.md`](research/phase4-probes.md) (symplex behaviour probed before Phase 4
steps).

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
22. Typed decimals are exact (input L2a); character mode knows Derive's 12 Greek names (N6); the
    LHS of `:=` is read in word mode (N7); Substitute leaves its result unsimplified (ADR 0018).
23. Mimic Derive's behaviour as much as possible (ADR 0020). After spike S6 (2026-12-03):
    - Simplify on a relation works side by side (`1596 = 1596`);
    - Check appends `true`, `false` or the echoed relation, with the reason in the status line;
    - Factor offers Derive's five amounts, default Rational;
    - the default branch is Principal (ADR 0018, 0019 amendments).

## Progress (where to continue)

| Step | Status |
|---|---|
| P0.0 repository init | done |
| P0.1 workspace + toolchain pin, P0.2 justfile, P0.3 license + cargo-deny | done (`just ci` green) |
| P0.4 hosted CI | dropped (ADR 0015) |
| S1 symplex round trip + capabilities | done, passed — [`research/spike-s1-symplex.md`](research/spike-s1-symplex.md) |
| S2 time limits + cancellation | done, passed — [`research/spike-s2-cancel.md`](research/spike-s2-cancel.md) |
| S3 renderer comparison | done, passed — [`research/spike-s3-render.md`](research/spike-s3-render.md) |
| S5 egui keyboard | done, passed — [`research/spike-s5-egui-keys.md`](research/spike-s5-egui-keys.md) |
| Windows VM setup | done: `ssh akinocas-win`, MSVC + Rust + just, `just ci` green on Windows — [`development-workflow.md`](development-workflow.md) §9 |
| S4 build times + Windows | done, passed — [`research/spike-s4-build.md`](research/spike-s4-build.md) |
| S6 symplex relations + command options | done, passed — [`research/spike-s6-relations.md`](research/spike-s6-relations.md) |
| Phase 1 | P1.1–P1.12 done (types, normal form, `Path`, lexer, parser: implicit multiplication, tight and character mode, functions, definitions, vectors, references, equation arithmetic, trailing `=`, error hints, nesting limit, canonical printer, serde, LaTeX printer, MathML printer, simplification pass) |
| Gate G0 | done 2026-12-03 (ADR 0021; re-plan approved) — milestone **M0** |
| Phase 2 | done 2026-12-04 (session, engine, symplex adapter, render, `acas-app` window, author line, entry list, `S` → Simplify) — milestone **M1** |
| Phase 3 | done 2026-12-04 (nested groups in canonical text, ADR 0023; settings, entry kinds and comments, provenance, definitions, borrowing parse context, editing, undo/redo, `.acas` save/load, golden files and round-trip properties) |
| Phase 4 | **done 2026-12-05.** Mini-gate done 2026-12-04 (ADR 0024; plan detailed to P4.1–P4.21); P4.1a done (engine options, settings, assumptions, cancel token, capabilities; `Name` serde); P4.1b done (six operations, `EngineOutput`, cancel token and capabilities on the trait, `ops/` module per operation, session settings sent from the app); P4.2 done (line protocol, `serve` loop with 64 MiB job threads, panic capture, size and nesting caps); P4.3 done (`ProcessRunner`: warm worker, timeout, cancel, crash respawn, capabilities in `Ready`; green on Linux and the Windows VM); P4.4 done (`acas-app --engine-worker` serves symplex; the app simplifies through the worker with a 30 s limit and opens without an engine if the worker cannot start; tests green on Linux and Windows, owner's live tests on Linux and Windows 2026-12-04: one worker process while the app runs, none after it closes); P4.5 done (symplex number caps lifted in one `new_context`: `1000!`, `2^1001`, `2000!` exact; `9^9^9` stopped by the time limit; research/phase4-probes.md); P4.6 done (`acas_expr::substitute`: simultaneous, top-down, unsimplified; calculus nodes bind their variable in the body); P4.7 done (`Env::expand`: variables and calls expanded until no defined name is left, parameters simultaneous, bound variables untouched, `recursive definition of <name>` on a cycle or past depth 64; the symplex engine expands before every operation; the app does not send the session's definitions yet, Phase 5); P4.8 done (every free variable declared before converting: real by default, complex in the complex domain, a variable's own assumptions win, contradictions are a math error; degrees convert trig arguments, Unverified against Derive); P4.9 done (Derive's term and factor order from checks 1 and 6, rational coefficients of quotients, folded derivatives; Simplify goldens regenerated and checked by hand); wave 1 done 2026-12-05 (every operation gets the settings; probes for Expand by variables, factor extensions and Branch Any in research/phase4-probes.md): P4.10 (Simplify Trigonometry and Logarithm Auto/Expand/Collect, Branch Principal and Real; numeric roots of negative numbers rewritten before simplifying, so the default Simplify now gives `(-8)^(1/3)` → `1 + sqrt(3)*i`), P4.11 (Expand: full expansion, partial fractions in the chosen or only variable; chosen variables do not limit the expansion), P4.12 (Factor Trivial/Squarefree/Rational, products built in our AST, Derive's factor order from check 7, integers into primes), P4.14 (Approximate: numeric subterms to correctly rounded decimals, symbols and order kept), P4.17a (Simplify evaluates `diff` and `int`, definite and infinite bounds; what symplex cannot do stays unevaluated); presentation rules from Derive checks 8, 11 and 13 (constants last in other sums, rational coefficients as quotients `x^3/3`, irrational constants before numbers `pi + 1`, `-1/2` as typed); waves 2–3 done 2026-12-05: P4.13 (Factor raDical/Complex from the roots' radicals, monic factors, Derive's factor order from check 10), P4.15 (Solve: one result per root, complex roots in either domain, "No solutions found"), P4.15b (relations inside vectors, ADR 0025; systems with one vector of equations per solution, nonlinear ones too, beyond Derive 3.14), P4.16 (Check: `true`/`false` or the relation echoed with "depends on …" / "could not decide"), P4.17b–c (limits two- and one-sided, Taylor, sums and products), P4.18a–b (matrix arithmetic with Derive's dot product and column vectors, `det`, transpose backquote, `row_reduce`, `eigenvalues` as one vector in `w`), P4.19 (Branch Any); Derive checks 7–13 run, most with the new `just derive` (tools/derive/README.md); P4.20 done (the capability table is every operation and option); P4.21 done (`just ci` and `just test-slow` green on Linux and the Windows VM); **Phase 4 done 2026-12-05.** Five follow-ups from the closing review (two possible bugs, three design changes) are listed under implementation-plan "Phase 4 follow-ups". Derive checks 1–13 done, check 5 optional (derive-reference §2b) |
| Phase 5 | Mini-gate done 2026-12-05 (ADR 0026). P5.0a–P5.6 done 2026-12-05: binder-aware free variables, relations in vectors side by side, Derive checks 14–17, `acas-commands` (registry of 50 commands, `AppState`/`update()`, engine and building commands, re-evaluate), `acas-keys` (key machine, TOML overrides), the egui adapter and effect runtime (the hard-wired `S` is gone). P5.7 done 2026-12-06: `just ci` green on Linux and the Windows VM, owner's live key test passed. **Phase 5 done 2026-12-06.** |
| Phase 6 | Mini-gate done 2026-12-06 (ADR 0027; plan detailed to P6.0–P6.11). Done: P6.0 (Derive checks 18–24), P6.1a–c (Select mode), P6.9 (layout cache, visible rows), P6.7a–b (busy state, Esc cancel, the engine on its own thread, lazy worker), P6.2a–c (forms: every math command opens a form, `#n` first, Enter runs, Ctrl+Enter runs and simplifies, F3/F4, Substitute; the form panel), P6.6 (which-key popup), P6.3 (three-part status line), P6.8 (error display: caret and underline, rows sized from the ink), P6.4 (menu bar with mnemonics and keys, Session submenus, zoom), P6.5 (command palette), P6.10 (10 *Exploring Derive* scenarios), P6.11 (`just ci` green on Linux and the Windows VM, owner's live test on both). **Phase 6 done 2026-12-07.** Open follow-ups are listed under implementation-plan "Phase 6 follow-ups". |
| Phase 7 | Mini-gate done 2026-12-07 (ADR 0028; plan detailed to P7.0–P7.12). Done: P7.0 (Derive checks 26–33), P7.1 (egui_plot spike), P7.2 (`+`, repeats), P7.3–P7.7 (`acas-plot`: f64 evaluator, curve kinds, explicit/parametric samplers, implicit contouring), P7.8 (plots in the session and file), P7.9 (plot commands, Plot mode, plot forms, simplify-first flag), P7.10 (plot pane with egui_plot), P7.11 (6 plot scenarios; `just ci` green on Linux and the Windows VM), P7.12 (live-check fixes: active-pane border, no duplicate curves, Plot-mode Ctrl keys). **Phase 7 done 2026-12-07.** Open follow-ups under implementation-plan "Phase 7 follow-ups". |
| Phase 8 | Mini-gate done 2026-12-07 (ADR 0029; plan detailed to P8.0–P8.6; Declare variable moved to P9.8). Done: P8.0 (Derive checks 34–38), P8.1a–e (atomic save and load, revision and dirty flag, the native dialog spike, file commands with the unsaved-changes form and recent files, the app's file runtime and close button; live-check fixes: arrows and underlined letters in choices), P8.2a–d (preferences model, config directory with `preferences.toml`, `keymap.toml` and `recent.toml`, preferences form, Reset preferences, clicking a form field), P8.3 (Export LaTeX), P8.4a–c (SVG and PNG plot export), P8.5 (Copy as MathML, Copy session as text, Copy plot as image, paste pinned), P8.6 (4 scenarios; `just ci` green on Linux and the Windows VM; owner's live checks on both). **Phase 8 done 2026-12-07 — milestone M2 (v1 feature-complete).** Open follow-ups under implementation-plan "Phase 8 follow-ups". **Next:** Phase 9 (polish and release 0.1.0) |
| Code-review fixes | Vibe's review of `c7a00cf` checked and planned (ADR 0030). Done 2026-12-08: R0–R12 (caps on exponents, names, derivative orders, entry ids and result depth; iterative name printing; factor-order keys from the base; ticks and pole cuts; bound variables through definitions and Derive's second pass; mode gating; plot guards; one file dialog at a time; F10 through the key map; app state through actions). 1757 tests; `just ci` green on Linux and the Windows VM; the owner's live check passed on Linux. Follow-ups under implementation-plan "Code-review follow-ups". |
| Phase 9 | Mini-gate done 2026-12-08 (ADR 0031; plan detailed to P9.00–P9.9, with an "After 0.1.0" list for the deferred refactors). Done: P9.0 (Derive checks 44–50), P9.3a (spike S9: Inno Setup 7, GUI subsystem, static CRT), P9.6 (`Head::Transpose`, rule 7 as a stable partition), P9.1 (help mode and pane: F1, `?`, Input syntax), P9.2 (Light/Dark/System theme), P9.8 (Declare variable: `x :∈ Real (0, ∞)` entries feed the engine's assumptions). P9.7 (follow-ups: clicks, Ctrl+wheel zoom, word-variable `·`, palette scrolling, small bugs; idle CPU measured). P9.3 (the Windows installer with Inno Setup 7: GUI subsystem, static C runtime, `.acas` association, third-party notices; the owner's check on a clean Windows passed). **Next:** P9.4 (README and screenshots) |

## Open questions (to confirm with the owner)

- None open. Inequalities and the `or`/`and` heads were decided at the Phase 6 mini-gate: after v1
  (ADR 0027 §1).

Earlier ones are closed. Gate G0 (2026-12-03) answered the remaining questions (1, 2, 6–9, 11, 19–23):
see [ADR 0021](adr/0021-gate-g0-decisions.md). Question 23 (a hands-on Derive 3.14 session) became
the source of research/derive-reference.md §2a. New questions are added here as they come up.
