# ADR 0014 — Development workflow: TDD, `just`, manual commits, vibe for implementation

- **Status:** Decided (owner's implementation rules, 2026-12-02)
- **Date:** 2026-12-02
- **Details:** [`development-workflow.md`](../development-workflow.md)

## Decision

- **TDD as much as possible.** Tests first, then implementation.
- **`just`** automates everything (build, test, format, lint, run, …) via a root `justfile`.
- **No automatic commits.** Before a commit: (1) `git add` the files, (2) suggest a one-line commit
  message **without any Claude attribution**, (3) **STOP**. The owner runs `git commit`, then work
  continues.
- **Small, meaningful commits.** Many small commits beat few large ones.
- **vibe MCP** does implementation, refactoring and simplification in **small tasks** (it is slow and
  chokes on large inputs). **Claude** orchestrates, plans, reasons and decides.
- **Claude writes the tests** that serve as specifications; each TDD step yields **separate test /
  implementation / optional refactor commits** (2–3 owner commits per step). Confirmed by the owner
  on 2026-12-02.
- **GUI testing:** the owner can run live tests and take screenshots from a session with a display;
  Claude asks for it explicitly when needed.
