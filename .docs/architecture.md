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
                         acas-app  (eframe/egui: windows, menus, forms, painting, runtime)
                        /    |      \            \
               acas-keys  acas-render  acas-plot   acas-symplex (impl Engine)
                   \          |          /            /
                    acas-commands  (registry, update(), actions, effects)
                      |         \
               acas-session     acas-engine (Engine trait, requests, job runner)
                      |         /
                     acas-expr  (AST, paths, parser, printers)
```

| Crate | Responsibility | Depends on | Must not depend on |
|---|---|---|---|
| `acas-expr` | AST, `Path` (subexpression address), lexer, parser (+ `ParseContext`), canonical printer, LaTeX printer, MathML printer (structure only, no layout); optional `serde` feature that (de)serializes `Expr` **as canonical text** | `num-bigint`, `num-rational`, `thiserror`, `serde` (optional) | egui, symplex, serde_json |
| `acas-session` | `Session`, entries, definitions environment, provenance, settings, undo/redo, JSON (de)serialization with migrations | expr, `serde`, `serde_json` | egui, symplex |
| `acas-engine` | `Engine` trait, `EngineRequest`/`EngineResponse`, errors, job runner (child-process worker, ids, cancel, timeout, kill/respawn), a `FakeEngine` for tests | expr, `serde` | egui, symplex |
| `acas-symplex` | `SymplexEngine: Engine`; AST ⇄ `symplex::Ex` conversion; capability table | engine, expr, `symplex` (exact pin) | egui |
| `acas-commands` | Command registry and metadata, argument schemas, applicability, `AppState` (egui-free), `Action`, `Effect`, `update()` | session, engine, expr | egui, symplex |
| `acas-keys` | Key-sequence state machine (modes, prefixes, which-key data), TOML key map load/merge | commands | egui (uses its own `KeyChord` type) |
| `acas-render` | AST + selection → MathML → `formulary` → `DisplayList` (glyph ids, positions, rules, highlight rects); glyph outline extraction | expr, `formulary`, `skrifa`/`read-fonts` | egui |
| `acas-plot` | `PlotSpec`, f64 evaluator over AST, adaptive sampling, discontinuity detection, implicit-curve contouring; output = polylines | expr | egui, symplex |
| `acas-app` | eframe app, painting display lists, plot view (`egui_plot`), menus, forms, palette, preferences (TOML), file dialogs, effect runtime | everything above | — |

Build-time note: symplex is ~425k lines; isolating it in `acas-symplex` means it only recompiles when
that crate's dependencies change. Measure clean/incremental builds in Phase 0 (**Unverified**).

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
  ModeChange, Unbound}` → `Action::Run(command_id)`.

## 4. Core types (Proposed sketches)

### 4.1 `acas-expr`

```rust
pub enum Expr {
    Int(BigInt),
    Rational(BigRational),
    Decimal(Decimal),            // exact decimal literal as typed / approximation result (digits + exponent)
    Sym(Name),                   // variable or constant name (constants resolved by Head/Name tables)
    Node(Head, Vec<Expr>),       // generic head + args
}

pub enum Head {
    // arithmetic (presentation-friendly)
    Add, Sub, Neg, Mul, Div, Pow, Factorial,
    // relations and definitions
    Eq, Ne, Lt, Le, Gt, Ge, Define,
    // calls
    Builtin(BuiltinFn),          // sin, cos, ln, sqrt, abs, …
    Call(Name),                  // user-defined function application f(x)
    // structure
    Vector, Matrix,
    // calculus / big operators (unevaluated forms; commands create them, the engine evaluates them)
    Diff, Integral, Limit, Sum, Product, Taylor,
    // anything the engine returns that we cannot classify (printed, never evaluated by us)
    Opaque(String),
}

pub struct Path(Vec<usize>);     // child indices from the root; [] = whole expression
```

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

```rust
pub trait Engine: Send {
    fn capabilities(&self) -> Capabilities;
    fn run(&mut self, req: &EngineRequest, cancel: &CancelToken) -> EngineResponse;
}
#[derive(Serialize, Deserialize)]
pub struct EngineRequest { op: EngineOp, env: Definitions, settings: EvalSettings, time_limit_ms: u64 }
#[derive(Serialize, Deserialize)]
pub enum EngineOp {
    Simplify(Expr), Expand(Expr), Factor(Expr), Approximate { expr: Expr, digits: u32 },
    // ADR 0019: ops gain option fields (e.g. Factor { expr, level }, Expand { expr, what });
    // ADR 0018: Simplify of a relation works per side; Check(Expr) → verdict true/false/unknown
    Solve { equations: Vec<Expr>, vars: Vec<Name> },
    Evaluate(Expr),          // evaluate Diff/Integral/Limit/Sum/Product/Taylor nodes inside
    Substitute { expr: Expr, var: Name, value: Expr },
    // matrices: Det, Inverse, Transpose, Eigen, Rref, …
}
pub enum EngineResponse { Ok(Vec<Expr>), Err(EngineError) }
pub enum EngineError { Unsupported(String), Timeout, Cancelled, Math(String), Internal(String) }
```

Job runner: one **child-process worker** (killed and respawned on timeout/cancel/crash), requests and
responses as canonical text over stdin/stdout, job ids, per
[ADR 0011](adr/0011-engine-execution.md) (Decided after spike S2); an in-process runner for tests. `FakeEngine` (scripted responses) is used by
`acas-commands` tests.

### 4.4 `acas-commands`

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
- **Logging:** `tracing`; `tracing-subscriber` in `acas-app`; `RUST_LOG` honored.
- **Numbers:** `num-bigint` / `num-rational` (already in symplex's tree → no duplicate dependency).
- **Serialization:** `serde` derives on session, settings, engine requests; `serde_json`, `toml`.
- **Config paths:** `directories` crate.
- **Unicode:** input accepts `·`, `−`, `×`? (Proposed: `×` also accepted), Greek letters typed
  directly.
- **Lints:** `cargo clippy --all-targets -- -D warnings`; `rustfmt` default config.
- **Licenses:** `cargo deny check licenses` with a GPL-3-compatible allow list.

## 6. Testing strategy (TDD)

| Layer | Test style | Tooling |
|---|---|---|
| `acas-expr` | table-driven parser tests from [`input-syntax.md`](input-syntax.md); printer snapshots; **property test: parse(print(e)) == e** | `insta`, `proptest` |
| `acas-session` | unit tests for entries, definitions, undo; JSON round-trip; migration fixtures | `insta` |
| `acas-engine` | runner tests with a `SlowEngine` (timeout, cancel, abandon) | std |
| `acas-symplex` | **golden math tests**: input → expected result checked independently (by hand or another CAS); AST round-trip corpus | `insta` |
| `acas-commands` | `update()` tests with `FakeEngine`: state + action ⇒ state + effects | std |
| `acas-keys` | key sequences ⇒ outcomes; TOML override merge | std |
| `acas-render` | MathML snapshots; layout snapshots as SVG (`formulary` `svg` feature) | `insta` |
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
