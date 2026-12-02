# AkinoCAS — instructions for Claude

AkinoCAS is a keyboard-first computer algebra system inspired by Derive (MS-DOS), written in Rust with
egui, for Linux and Windows, GPL-3. Design docs live in `.docs/` — start with `.docs/README.md`.

## Rules (from the owner — mandatory)

- **No automatic commits.** Before every commit: (1) `git add` the files for that commit, (2) suggest a
  **one-line** commit message with **no Claude attribution** (no Co-Authored-By, no "Generated with"),
  (3) **STOP** and wait for the owner to run `git commit`.
- **Small, meaningful commits.** Many small commits beat few big ones.
- **TDD as much as possible:** tests first, then implementation. Claude writes the tests; each step
  gets separate test / feat / optional refactor commits (`.docs/development-workflow.md` §4).
- **Use `just`** for everything (build, test, fmt, lint, run, ci). Add recipes instead of ad-hoc
  commands.
- **Delegate implementation, refactoring and simplification to the vibe MCP in small tasks**; Claude
  orchestrates, plans, reasons, decides and reviews. Vibe sees only committed HEAD and no docs: write
  self-contained specs (template in `.docs/development-workflow.md` §5).
- **GUI checks:** ask the owner explicitly for a live test / screenshots in a session with a display.

## Where things are

- Vision and scope: `.docs/vision.md`, `.docs/adr/0012-v1-scope.md`
- Architecture (crates `acas-*`, data flow, types): `.docs/architecture.md`
- Input syntax (numbered rules → tests): `.docs/input-syntax.md`
- Interaction (modes, keys, menus): `.docs/interaction.md`
- Document model and file formats: `.docs/document-model.md`
- Rendering / plotting: `.docs/rendering.md`, `.docs/plotting.md`
- Workflow details: `.docs/development-workflow.md`
- Plan: `.docs/implementation-plan.md`
- Decisions: `.docs/adr/` · Research: `.docs/research/`

## Doc status labels

**Decided** (owner confirmed) · **Proposed** (Claude's suggestion, confirm before relying on it) ·
**Unverified** (needs a check/spike). Record new decisions as ADRs.
