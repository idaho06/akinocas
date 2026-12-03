# ADR 0004 — Math rendering: own layout pipeline via MathML + `formulary`; LaTeX for export only

- **Status:** Decided (direction). Library choice: `formulary`, confirmed by spike S3 (ADR 0016,
  Decided) — "if you find a better alternative when evaluating the crates, go for it" (owner).
- **Date:** 2026-12-02

## Context

The owner wants "rich" rendering, like LaTeX output, and Derive-style **keyboard subexpression
selection**. An image pipeline (LaTeX → SVG → texture) cannot show a selection unless the selection is
part of the input, and egui has no math typesetting.

## Decision

- Pipeline: `AST + selection path` → **Presentation MathML** (every node in its own `<mrow>`; the
  selected one gets `mathbackground=…`) → **`formulary`** layout with an OpenType MATH font → egui-free
  **display list** (`acas-render`) → painted in `acas-app` (glyph outlines or cached glyph textures).
- LaTeX is produced only for **export** (copy as LaTeX, save as `.tex`).
- Default font: a Computer-Modern-style math font (Latin Modern Math or New Computer Modern Math) for
  the "looks like LaTeX" goal; user-selectable later. *Superseded by ADR 0016:* STIX Two Math is the
  default (owner's choice after S3), the math font is user-selectable.
- `acas-render` sits behind its own interface so `latex-rust` (or another layout engine) can replace
  `formulary`.

## Consequences

- Highlighting is a property of the generated MathML; arrow-key navigation runs on our AST.
- **Mouse click-to-select** needs a box → node map that neither library provides; deferred (fork to
  carry node ids, or our own layout later).
- We must paint glyphs by glyph id ourselves (egui 0.38's text API cannot — checked in S3; ADR 0016,
  painter B).
- The highlight wrapper must **not change the layout geometry** (otherwise formulas jitter while the
  selection moves) — an acceptance criterion of the spike.

## Alternatives considered

- `latex-rust`: LaTeX in, egui shapes out; but pinned to egui 0.36 and needs Rust ≥ 1.99. Fallback.
- Writing our own TeX-style layout engine: maximum control (incl. hit-testing) but large; later option.
- LaTeX → SVG → texture: no selection, slow on every edit. Rejected.
