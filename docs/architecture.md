# AkinoCAS — Architecture

> Status labels: **Decided**, **Proposed**, **Unverified** (see [README](README.md)). The crate layout
> and the five rules are Decided (ADR 0010); type sketches are **Proposed** and will be refined test
> by test.

## 1. Five rules

1. **We own the core data.** Our AST (`acas-expr`) is the lingua franca. The engine is an adapter.
   (ADR 0003)
2. **We own the input syntax.** Our parser, our error messages, our canonical text format. (ADR 0003,
   ADR 0008)
3. **One-way data flow.** egui only renders `AppState` and emits `Action`s;
   `update(&mut state, action) -> Vec<Effect>` lives in egui-free crates and is unit-tested. Effects
   (run an engine job, read a file, …) are executed by a thin runtime in `acas-app`, and their results
   come back as actions.
4. **Everything is a command.** One registry drives keys, menus, palette, which-key and help.
   (ADR 0006)
5. **No upward dependencies.** Only `acas-app` knows egui; only `acas-symplex` knows symplex.

## 2. Crates and dependency graph

```
                     acas-app  (eframe/egui: windows, menus, forms, painting, glyph raster, runtime)
                    /         |          |                \
            acas-keys    acas-symplex   acas-mcp         acas-render (AST → MathML → layout)
                |       (impl Engine) (MCP server      |
          acas-commands                on stdio)       |
         /      |      \      |                         |
  acas-session acas-plot acas-engine                    |
         \      |      /                                |
               acas-expr  (AST, paths, parser, printers) ◄┘
```

An arrow means "depends on"; `acas-app` also depends on every crate directly.

| Crate | Responsibility | Depends on | Must not depend on |
|---|---|---|---|
| `acas-expr` | AST, `Path` (subexpression address), lexer, parser (+ `ParseContext`), canonical printer, LaTeX printer, MathML printer (structure only, no layout); optional `serde` feature that (de)serializes `Expr` **as canonical text** | `num-bigint`, `num-rational`, `thiserror`, `serde` (optional) | egui, symplex, serde_json |
| `acas-session` | `Session`, entries, definitions environment, provenance, settings, undo/redo, JSON (de)serialization with migrations | expr, `serde`, `serde_json` | egui, symplex |
| `acas-engine` | `Engine` trait, `EngineRequest`/`EngineResponse`, errors, job runner (child-process worker, ids, cancel, timeout, kill/respawn), a `FakeEngine` for tests | expr, `serde`, `serde_json`, `thiserror`, `tracing` | egui, symplex |
| `acas-symplex` | `SymplexEngine: Engine`; AST ⇄ `symplex::Ex` conversion; capability table | engine, expr, `num-bigint`, `num-rational`, `symplex` (exact pin) | egui |
| `acas-commands` | Command registry and metadata, argument schemas, applicability, `AppState` (egui-free), `Action`, `Effect`, `update()` | session, engine, expr, plot, `serde`, `toml` | egui, symplex |
| `acas-keys` | Key-sequence state machine (modes, prefixes, which-key data), TOML key map load/merge | commands, `toml` | egui (uses its own `KeyChord` type) |
| `acas-render` | AST + selection → MathML → `formulary` → `DisplayList` (glyph ids, positions, rules, highlight rects); layout only | expr, `formulary`, `thiserror` | egui |
| `acas-plot` | `PlotSpec`, f64 evaluator over AST, adaptive sampling, discontinuity detection, implicit-curve contouring, SVG export; output = polylines | expr, `num-bigint`, `num-rational`, `num-traits`, `thiserror`, `tiny-skia` | egui, symplex |
| `acas-app` | eframe app, painting display lists, glyph outline extraction and raster atlas (`skrifa`, `raster.rs`, `atlas.rs`), plot view (`egui_plot`), menus, forms, palette, config directory, file dialogs (`rfd`), effect runtime, glyph pixel snapping (`snap.rs`), the main-thread stack size (`stack.rs`), the welcome screen (`welcome.rs`), logging init (`logging.rs`) | everything above, `eframe`, `egui_plot`, `skrifa`, `rfd`, `directories`, `toml`, `tiny-skia`, `clap`, `winit`, `tracing`, `tracing-subscriber` | — |
| `acas-mcp` | MCP server (`akinocas --mcp`, rmcp on stdio): 20 tools over one session — headless in-process via `update()`, or windowed, forwarding `McpRequest`s to the app's frame loop; `initialize` manual, `acas://syntax` resource, `start_session` prompt | commands, engine, expr, session, plot, `rmcp`, `tokio`, `tracing` | acas-app |

Build-time note: symplex is ~425k lines; isolating it in `acas-symplex` means it only recompiles when
that crate's dependencies change. Spike S4 measured it: a one-line edit rebuilds `acas-expr` in
0.4 s, and symplex costs about 40 s on a clean build only ([research/spike-s4-build.md](research/spike-s4-build.md)).

The table was checked against the Cargo.toml files on 2026-12-13 (ADR 0042). Test-only crates (`insta`, `proptest`, `skrifa` in `acas-render`) are listed in §6.

Merge plan if nine crates feel heavy: `acas-keys` → `acas-commands`; `acas-session` → `acas-expr`.

## 3. Data flow

```
 key / mouse / menu ─▶ acas-app translates to Action ─▶ update(state, action)
                                                         │
                                       ┌─────────────────┴──────────────────┐
                                  state changes                     Vec<Effect>
                                       │                    (EngineJob, SaveFile, …)
                               egui renders state                      │
                                       ▲                  runtime (acas-app) executes
                                       │                               │
                                       └──── Action::EngineDone{job_id, response} ◀─┘
```

- `update()` is pure apart from `state`; effects are values → easy tests: "given state S, action A ⇒
  state S' and effects [E]".
- Keys go through `acas-keys`: `KeyChord` sequence → `KeyOutcome::{Command(id), Pending(prefix),
  Unbound, Swallowed}` → `Action::Run(command_id)`. `AppState` owns the mode; `acas-keys` reads it
  before each event and keeps only the pending prefix, the text swallow and Alt-alone (ADR 0026).
- Phase 6 (ADR 0027): `AppState` gains `selection: Option<Path>`, `form: Option<FormState>`,
  `return_mode` and a busy state derived from the pending job. The runtime runs engine jobs on a
  thread and drains the replies each frame; `Esc` cancels through `Effect::CancelEngine`.

## 4. Core types (Proposed sketches)

### 4.1 `acas-expr`

Decided 2026-12-02 by the owner (subtraction, decimals); the rest follows spike S1 §6.

```rust
pub enum Expr {
    Int(BigInt),                 // ≥ 0 in normal form
    Rational(BigRational),       // > 0, denominator > 1; produced by the engine, never by the parser
    Decimal(Decimal),            // exact decimal: typed (1.5, 2e3) or an Approximate result
    Sym(Name),                   // variable or constant (pi, e, i, inf)
    Node(Head, Vec<Expr>),       // generic head + children
}

pub struct Decimal { pub mantissa: BigInt, pub exp10: i32 }  // value = mantissa · 10^exp10
pub struct Name(String);         // non-empty

pub enum Head {
    // arithmetic — there is no Sub: a − b is Add[a, Neg(b)]
    Add, Neg, Mul, Div, Pow, Factorial,
    // relations and definitions
    Eq, Ne, Lt, Le, Gt, Ge, Define,
    // calls
    Fn(Name),                    // built-in or engine function, any arity (sin, erf, RootOf, …)
    Call(Name),                  // user-defined function application f(x)
    // structure
    Vector, Matrix,              // Matrix children are equal-length Vector rows
    // calculus / big operators (unevaluated forms; commands create them, the engine evaluates them)
    Diff, Integral, Limit, Sum, Product, Taylor,
    // an engine node we cannot classify: printed, never evaluated by us; children kept
    Opaque(String),
}

pub struct Path(Vec<usize>);     // child indices from the root; [] = whole expression
```

A typed decimal keeps what the user typed (`1.50` is `Decimal { 150, -2 }`, structurally different
from `1.5`); its value is exact (input-syntax L2a), and the engine adapter converts it to a rational.
`Fn` is open (a name, not a closed enum) because engine results contain functions we never type
(`erf`, `Si`, `RootOf(p, k)`, `LambertW`); the parser's known built-ins are a table in `names.rs`.
`Lt`/`Le` stay ours although symplex has only `Gt`/`Ge`.

#### Normal form

The normal form is what the parser produces (input-syntax C3). `is_normal_form(&Expr) -> bool`
checks it, and the canonical round-trip property holds only for it:

1. **No negative literals.** `Int` and `Decimal` mantissas are ≥ 0; a negative value is
   `Neg(x)`: `-3` = `Neg(Int 3)`.
2. **Flat n-ary sums and products.** `Add` and `Mul` have ≥ 2 children, and no child of an `Add` is
   an `Add` (likewise `Mul`): `a+(b+c)` = `Add[a, b, c]`.
3. **Subtraction is a negated term.** `a - b + c` = `Add[a, Neg b, c]`; `a - 2x` =
   `Add[a, Neg(Mul[2, x])]`; prefix minus binds tighter than `·`, so `-2x^2` =
   `Mul[Neg 2, Pow(x, 2)]` and `-x^2` = `Neg(Pow(x, 2))` (input-syntax §6, P1).
4. **Fixed arities.** `Div`, `Pow`, the relations and `Define` are binary; `Neg` and `Factorial` are
   unary; `Vector` has ≥ 1 child; `Matrix` has ≥ 1 child, all `Vector`s of equal length.
5. **Calculus nodes:** `Diff [f, x, n]`, `Integral [f, x]` or `[f, x, a, b]`, `Limit [f, x, p]` or
   `[f, x, p, dir]` (`dir` = `Sym("left" | "right")`), `Sum`/`Product [f, k, a, b]`,
   `Taylor [f, x, p, n]` (degree n).
6. **Parser output never contains** `Rational` or `Opaque`. These appear only in engine results.
   They are valid trees, but not normal form.

Still open: how R1's pending right side (`expr =`) is represented is decided in P1.7b.

Calculus commands build unevaluated nodes (`Node(Diff, [f, x, 1])`) and then ask the engine to
evaluate them; the same nodes can be typed as functions (`diff(x^2, x)`). If the engine cannot
evaluate, the unevaluated node is the honest result.

`ParseContext { input_mode, implicit_mul, functions: &dyn KnownNames }` — see
[`input-syntax.md`](input-syntax.md).

### 4.2 `acas-session`

```rust
pub struct Session { settings: SessionSettings, entries: Vec<Entry>, next_id: u64, undo: UndoStack }
pub struct Entry   { id: EntryId, kind: EntryKind, expr: Expr, input: Option<String>,
                     provenance: Provenance, label: Option<String> }
pub enum EntryKind { Expression, Equation, Definition, Comment }
pub struct Provenance { command: CommandId, inputs: Vec<EntryId>, selection: Option<Path>,
                        settings: SessionSettings }
```

Details: [`document-model.md`](document-model.md).

### 4.3 `acas-engine`

Phase 4 types (ADR 0024; full field lists in implementation-plan P4.1a–P4.1b):

```rust
pub trait Engine: Send {
    fn capabilities(&self) -> Capabilities;
    fn run(&mut self, req: &EngineRequest, cancel: &CancelToken) -> EngineResponse;
}
#[derive(Serialize, Deserialize)]
pub struct EngineRequest { op: EngineOp, env: Env, settings: EvalSettings, time_limit_ms: u64 }
#[derive(Serialize, Deserialize)]
pub enum EngineOp {
    Simplify { expr: Expr, options: SimplifyOptions },   // trig, log, branch (Derive's settings)
    Expand { expr: Expr, vars: Vec<Name> },              // empty = all; rational → partial fractions
    Factor { expr: Expr, amount: FactorAmount, vars: Vec<Name> },
    Approximate { expr: Expr, digits: u32 },
    Solve { expr: Expr, vars: Vec<Name> },              // one result per solution, every root
    Check(Expr),                                         // true / false / echo + note
}
pub type EngineResponse = Result<EngineOutput, EngineError>;
pub struct EngineOutput { results: Vec<Expr>, note: Option<String> }
pub enum EngineError { Unsupported(String), Timeout, Cancelled, Math(String), TooLarge(String), Internal(String) }
```

- Simplify, Expand, Factor and Approximate work side by side on a relation (ADR 0018).
- Calculus nodes (`Diff`, `Integral`, `Limit`, `Sum`, `Product`, `Taylor`) and matrix
  expressions are evaluated by Simplify, as in Derive (D20).
- Substitute is a tree substitution in `acas-expr`, not an engine operation (ADR 0018 item 5).
- `Env` holds the session's definitions. The engine expands them in our AST before converting.
- `EvalSettings` holds the domain, the angle unit and the assumptions. They are acas-engine's own
  serde types, and the caller converts the session's.

Job runner: `ProcessRunner` (ADR 0011, ADR 0024):
- one warm child-process worker, `acas-app --engine-worker`;
- one JSON line per message, with expressions as canonical text;
- job ids;
- the worker is killed and respawned on a timeout, cancel or crash;
- results are capped in size and depth (`TooLarge`).

`SyncRunner` runs in process, for tests. `FakeEngine` (scripted responses) is used by
`acas-commands` tests.

### 4.4 `acas-commands`

ADR 0026 amends this sketch: `CommandSpec` is owned, serializable data with `kind: Rewrite | Build |
App` and `modes`; implementation-plan P5.2 has the current shape. ADR 0027 adds
`Action::FormEdit(field, text)`, `Effect::CancelEngine(job)` and `Effect::InsertText(text)`, and
`ArgKind::Bindings` (Substitute's one field per variable).

```rust
pub struct CommandSpec {
    id: CommandId,               // "calculus.diff"
    name: &'static str,          // "Differentiate"
    description: &'static str,
    default_keys: &'static [&'static str],   // ["C", "D"]
    menu: Option<&'static str>,  // "Calculus/Differentiate"
    args: Vec<ArgSpec>,          // variable (default: the only free variable), order (default 1)
    applies_to: Applicability,   // NeedsEntry, NeedsSelection, NeedsEquation, Always
}
pub enum Action { Run(CommandId), ArgsSubmitted(..), AuthorChanged(String), AuthorSubmit,
                  MoveSelection(Dir), EngineDone(JobId, EngineResponse), … }
pub enum Effect { RunEngine(JobId, EngineRequest), SaveSession(PathBuf), LoadSession(PathBuf),
                  CopyToClipboard(String), … }
```

### 4.5 `acas-render`

```rust
pub struct DisplayList { width: f32, ascent: f32, descent: f32, items: Vec<DisplayItem> }
pub enum DisplayItem { Glyph { glyph: GlyphId, x: f32, y: f32, size: f32, color: Option<Rgba> },
                       Rule { x: f32, y: f32, w: f32, h: f32 },
                       Highlight { rect: Rect } }
pub fn render(expr: &Expr, selection: Option<&Path>, font: &MathFont, opts: &RenderOptions)
    -> DisplayList;
```

The app keeps a cache `(entry id, selection, font size) → DisplayList` and a glyph cache.

### 4.6 `acas-plot`

```rust
pub struct PlotSpec { curves: Vec<CurveSpec>, view: View }
pub enum CurveSpec { Explicit { expr: Expr, var: Name },
                     Parametric { x: Expr, y: Expr, param: Name, range: (f64, f64) },
                     Implicit { f: Expr, x: Name, y: Name } }
pub fn sample(curve: &CurveSpec, view: &View, px_size: (u32, u32)) -> Vec<Polyline>;
```

Details: [`plotting.md`](plotting.md).

## 5. Cross-cutting conventions

- **Errors:** `thiserror` enums in libraries; `anyhow` only in `acas-app`. No `unwrap()` in library
  code outside tests (clippy `unwrap_used` = warn in libs, Proposed).
- **Logging:** `tracing`. `acas_app::logging::init` installs the one subscriber first in `main`, before
  the worker and MCP branches; it writes to stderr only (stdout is the protocol of the worker and
  of MCP), honours `RUST_LOG` and defaults to `warn`. The `log` records of eframe and wgpu are
  bridged. The worker inherits stderr and `RUST_LOG`. Events carry ids, kinds and durations,
  never expressions or file contents.
- **Numbers:** `num-bigint` / `num-rational` (already in symplex's tree → no duplicate dependency).
- **Serialization:** `serde` derives on session, settings, engine requests; `serde_json`, `toml`.
- **Config paths:** `directories` crate.
- **Unicode:** input accepts `·`, `−` and `×` (Decided, ADR 0021), Greek letters typed
  directly.
- **Lints:** `cargo clippy --all-targets -- -D warnings`; `rustfmt` default config.
- **Licenses:** `cargo deny check licenses` with a GPL-3-compatible allow list.

## 6. Testing strategy (TDD)

| Layer | Test style | Tooling |
|---|---|---|
| `acas-expr` | table-driven parser tests from [`input-syntax.md`](input-syntax.md); printer snapshots; **property test: parse(print(e)) == e** | `insta`, `proptest` |
| `acas-session` | unit tests for entries, definitions, undo; JSON round-trip; migration fixtures; the file format as an inline snapshot | `insta` |
| `acas-engine` | runner tests with a `SlowEngine` (timeout, cancel, abandon) | std |
| `acas-symplex` | **golden math tests**: input → expected result checked independently (by hand or another CAS); AST round-trip corpus; the capability table and a presentation corpus as inline snapshots | `insta` |
| `acas-commands` | `update()` tests with `FakeEngine`: state + action ⇒ state + effects | std |
| `acas-keys` | key sequences ⇒ outcomes; TOML override merge | std |
| `acas-render` | layout of a formula corpus as an inline text snapshot (lengths rounded to 0.1 px) | `insta` |
| `acas-plot` | sampling on known functions (poles, oscillation, implicit circles) | std |
| `acas-app` | a few smoke tests; live screenshots by the owner on request | `egui_kittest` |

CI is local (ADR 0015): `just ci` (fmt check, clippy, tests, deny) on Linux before pushing; Windows checked manually.

## 7. Extension points (designed now, built later)

- **Second engine:** another `Engine` impl (alkahest, child-process wrapper).
- **Scripting/plugins:** commands are data (`CommandSpec`); a script host can register commands that
  emit `EngineRequest`s.
- **3D plots:** `acas-plot3d` crate (mesh generation) + a wgpu paint callback in `acas-app`.
- **Mouse selection:** a `DisplayList` variant with node ids once the layout engine can provide them.
- **Live recalculation:** provenance in every entry.
