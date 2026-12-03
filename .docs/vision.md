# AkinoCAS — Vision

> Status labels: **Decided** (confirmed by the owner), **Proposed** (Claude's suggestion, not yet
> confirmed), **Unverified** (needs a check or spike). In this file: §1, §3, §6 and §7 are Decided;
> §4 principles are Decided in spirit, with principle 5's "always cancellable" depending on spike S2
> (Unverified); §5 is Proposed.

## 1. One-paragraph pitch

AkinoCAS is a free (GPL-3), native desktop **computer algebra system** for Linux and Windows, written
in Rust. It takes its inspiration from **Derive**, the MS-DOS CAS of the 1990s: you can do all of your
mathematics without touching the mouse, by typing expressions and pressing single keys for actions.
Unlike Derive, it renders mathematics with **LaTeX-quality typesetting**, uses ordinary menus and
forms for settings, files and plot configuration, and keeps the mouse available wherever it makes
sense.

## 2. Inspiration: Derive

Derive is used only as inspiration: no compatibility with it (files, key bindings, syntax) is
required. The recollections first noted here were checked on 2026-12-02 against the Derive 3.14
manual and Glynn's *Exploring Math from Algebra to Calculus with Derive* (1992). See
[research/derive-reference.md](research/derive-reference.md) for the facts and sources.
Since 2026-12-03 Derive's **behaviour** is the default for every open choice (results, defaults,
echo, one-key flow), unless a decision departs from it on purpose ([ADR 0020](adr/0020-derive-behaviour-by-default.md)).

**Confirmed:**

- Mouse-free mathematics. Every command has a one-letter hotkey on a menu line (`A` Author, `S`
  Simplify, `P` Plot, so`L`ve, appro`X`…), and it acts on the highlighted entry, so Enter accepts
  the default.
- A numbered list of entries (`#1`, `#2`, …). Results are appended, and the status line shows where
  each entry came from (`Simp(#3)`, `Sub(#1)`).
- Arrow-key highlighting of a **subexpression**. A command on it returns a copy of the whole entry
  with only that part transformed.
- Keyboard-driven plot windows: a cross cursor whose coordinates appear on the status line, zoom
  keys, trace, and a plot list.
- Options set through one-line dialogs on the prompt line.
- Every letter is a variable by default ("character mode"). A setting switches to multi-letter names
  ("word mode"); names that have a value or a declared domain may always be multi-letter.

**What it felt like** (from the book, §9 of the reference): typing a guess and letting Derive check
it without judging; predicting before computing; exploring patterns with lists of cases; choosing
"slow motion" (step by step) or "fast" (one command); graph and algebra side by side.

**What to change:**

- The configuration experience. Derive's settings were global and sticky, and users had to remember
  to reset them. AkinoCAS uses menus and forms that work with the mouse **and** the keyboard (see
  also reference §10, D10 and D12).
- Character-cell, plain-text math display. AkinoCAS typesets like LaTeX.

## 3. Audience

- **Primary (v1): mathematicians and math students** — exact symbolic work: algebra, calculus,
  equations, matrices, function plots.
- Secondary (later): data scientists — would need numerics, data import, statistics; not a v1 goal.

## 4. Product principles

1. **Keyboard-complete, mouse-friendly.** Everything can be done from the keyboard; the mouse is
   welcome where it is natural (menus, forms, plot panning).
2. **Exact first.** Results are exact (rationals, radicals, π) unless the user asks for a numeric
   approximation.
3. **What you see is what was understood.** The live 2D preview shows how the input was parsed before
   it is accepted.
4. **Predictable documents.** Results are snapshots; nothing changes behind the user's back.
5. **Honest results.** Unevaluated results (an integral the engine cannot do) are shown as such, never
   guessed. Long computations can always be cancelled.
6. **Maintainable by one person.** Clear layers, small crates, tests first, standard file formats.

## 5. What makes it different (Proposed positioning)

| Alternative | AkinoCAS differs by |
|---|---|
| wxMaxima / Maxima | keyboard-first command model, native Rust app, LaTeX-quality rendering without a TeX install |
| Jupyter + SymPy | no programming required; a CAS application rather than a notebook of code |
| GeoGebra CAS, Xcas | Derive-style one-key workflow and subexpression selection |
| Mathematica | free and open source; far smaller scope by design |

## 6. Scope

v1 scope and non-goals: see [ADR 0012](adr/0012-v1-scope.md). Longer-term ideas, unordered:
3D plots, step-by-step explanations, mouse click-to-select, scripting/plugins, docking layouts, ODEs,
statistics and data import, a second engine, child-process engine isolation.

## 7. Constraints

- Solo developer; no timeline; tools: Claude (Pro) for planning, reasoning and tests; Mistral Vibe for
  implementation tasks.
- Rust, egui/eframe, Linux and Windows, GPL-3.
- Engine: `symplex` (ADR 0002). Rendering: MathML + `formulary` (ADR 0004).
