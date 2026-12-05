# ADR 0005 — Interaction: keyboard-first, mixed modal; settings in menus and forms

- **Status:** Decided (principles). Concrete key map: Decided at gate G0 ([ADR 0021](0021-gate-g0-decisions.md), [`interaction.md`](../interaction.md) §3).
- **Date:** 2026-12-02

## Context

What the owner likes about Derive (their recollection): no mouse needed for math; single keystrokes
choose an action. What they dislike: Derive's configuration system. (The description of Derive's
options as "prompt-line options" is Claude's recollection, unverified.) They want the mouse "where it makes
sense", with a full keyboard workflow as a main feature.

Contradiction found during the brainstorm: "options only by mouse and menus" vs "full keyboard
workflow" — a keyboard user would have to reach for the mouse to save a session. Resolution below.

## Decision

- **Mixed modal**, "the best style for the situation":
  - **One-shot command tree** from the Home state for actions (e.g. `S` simplify; `C` then `D`
    differentiate), returning to Home afterwards. A which-key hint popup shows the available next
    keys.
  - **Persistent modes** where you navigate: Author (input line), Select (subexpression selection),
    Plot (crosshair, zoom, trace).
- **Settings, files, plot ranges and preferences** are presented as classic menus and forms that work
  well with the mouse, **and every menu and form is fully reachable by keyboard** (menu bar
  mnemonics, a command palette, Tab-navigable forms).
- Command arguments (variable to solve for, integration bounds, Taylor order…) are asked for in small
  keyboard-first forms with sensible defaults — the replacement for Derive's prompt-line options.

## Consequences

- All actions must be commands in one registry (ADR 0006) so keys, menus and palette never drift
  apart.
- egui's built-in keyboard support for menus covers navigation inside an open menu only; opening
  the bar, mnemonics and the rest are our own keyboard layer (spike S5, ADR 0017).
