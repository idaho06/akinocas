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

Nothing below was checked against Derive documentation; it is used only as inspiration. No
compatibility with Derive (files, key bindings, syntax) is required. The source of each memory is
noted, because neither was verified.

**The owner's recollection:**

- Mouse-free mathematics; a keystroke chooses the mode/action (the owner's example letters: `A`
  author, `P` plot, `S` simplify).
- A session option where "variables are words" must be enabled explicitly; otherwise every letter is
  a variable.
- The configuration system was disliked.

**Claude's recollection (presented during the brainstorm; the owner agreed with the resulting
designs, not necessarily with the history):**

- A numbered list of expressions (`#1`, `#2`, …); commands act on the highlighted expression and
  append the result.
- Highlighting a **subexpression** with the arrow keys and applying an operation to just that part.
- Plot windows driven by the keyboard (crosshair cursor, zoom keys).
- Options set through prompts on a status/prompt line.

What to change:

- The configuration experience. AkinoCAS uses menus and forms that work with the mouse **and** the
  keyboard.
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
