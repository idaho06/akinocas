# AkinoCAS — instructions for Claude

AkinoCAS is a keyboard-first computer algebra system, written in Rust with egui, for Linux and
Windows, GPL-3. Start with `README.md`; the reference documents are in `docs/`.

## Rules (from the owner — mandatory)

- **No automatic commits.** Before every commit: (1) `git add` the files for that commit, (2) suggest a
  **one-line** commit message with **no Claude attribution** (no Co-Authored-By, no "Generated with"),
  (3) **STOP** and wait for the owner to run `git commit`. The owner can lift this for one session.
- **Small, meaningful commits.** Many small commits beat few big ones.
- **TDD as much as possible:** tests first, then implementation. Claude writes the tests; each step
  gets separate test / feat / optional refactor commits.
- **Use `just`** for everything (build, test, fmt, lint, run, ci). Add recipes instead of ad-hoc
  commands.
- **Delegate implementation, refactoring and simplification to the vibe MCP in small tasks**; Claude
  orchestrates, plans, reasons, decides and reviews. Vibe sees only committed HEAD and no docs: write
  self-contained specs (goal, conventions, the files it may touch, the test command, what not to
  touch, done-when).
- **GUI checks:** ask the owner explicitly for a live test / screenshots in a session with a display.
- **The MCP interface is frozen** (`docs/mcp.md`): the snapshot test in `crates/acas-mcp` fails on any
  change to a tool, argument, resource or prompt. Never accept that snapshot to make a test pass.
- **Derive is mentioned only in `README.md` and in the About page.** Nowhere else: not in code,
  comments, tests, fixtures, docs or messages that users see.

## Comment and rustdoc rules (from the owner — mandatory)

Applies to every comment and doc comment in the workspace: `crates/**/*.rs`, the `Cargo.toml`s,
`.cargo/config.toml`, `justfile`, `packaging/`.

- **Comments describe the code, never the project's development.** No references to plans, decision
  records, research or spike files, rule/check IDs, dated decisions, "ported from", "replaces", or to
  repo files (`LICENSES.md`, `preferences.toml`, `tests/foo.rs`). Links to documentation on the
  Internet are fine, and so are code paths (`crate::x`, [`Item`]).
- **Present tense, current code only.** No "used to", "previously", "no longer", "before …",
  "as before", "will", "for now", "So far", "Phase N". Rewrite as what the code does now, or delete
  the sentence when the history was its only content.
- **Why, not what.** Comment only when necessary and assume basic Rust knowledge: explain the
  why (invariants, non-obvious rationale), not the what. Module `//!` docs state what the module
  is plus its key invariants; `///` on public items stays concise and present-tense — every public
  item keeps one (`missing_docs`) and intra-doc links must resolve (`just doc`). A test file's
  `//!` header says what the file exercises; inline comments describe the scenario.

## Where things are

- Overview, install and first steps: `README.md`; where the project may go: `ROADMAP.md`
- Input syntax (numbered rules, each one has a row on the in-app syntax page): `docs/input-syntax.md`
- Session and preferences file formats: `docs/file-format.md`
- Crates `acas-*`, data flow, types: `docs/architecture.md`
- The MCP server and its frozen interface: `docs/mcp.md`
