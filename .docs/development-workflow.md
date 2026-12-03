# AkinoCAS — Development workflow

> Rules in §1–§3 are the owner's (Decided, ADR 0014). The commit cadence of §4 is Decided; the
> other mechanics in §4–§7 are Proposed.

## 1. Commit protocol (Decided — mandatory)

**Never commit automatically.** For every commit:

1. `git add` exactly the files that belong to this commit (show `git status --short` / the staged
   diff summary).
2. Suggest **one line** for the commit message. **No Claude attribution**, no `Co-Authored-By`
   trailer, no "Generated with" line.
3. **STOP** and wait. The owner runs `git commit`. Continue only after they say so.

Commit size: **as small and meaningful as possible**. Lots of small commits are better than few big
ones. One logical change per commit (tests for one rule; the implementation that makes them pass; a
refactor; a doc update).

Message style (Proposed): Conventional-Commits-like, lowercase, imperative, ≤ 72 chars:
`test(expr): add lexer cases for numbers and names`,
`feat(expr): lex numbers, names and operators`,
`refactor(expr): extract precedence table`, `docs: record renderer spike result (ADR 0016)`,
`chore: add justfile`.

## 2. Roles (Decided)

| Who | Does |
|---|---|
| **Claude** | orchestration, planning, design decisions, reasoning, reviewing diffs, tiny edits, running `just` recipes, staging and proposing commit messages; **writing the tests that specify behaviour** (Decided 2026-12-02) |
| **vibe (MCP)** | implementation, refactoring and simplification in **small** tasks (it is slow and chokes on big inputs) |
| **Owner** | decisions, `git commit`, live GUI testing and screenshots in a session with a display (also on Windows); Claude runs Windows builds and tests over SSH (§9) |

## 3. TDD (Decided: "as much as possible")

Red → green → refactor, with commits at each stable point.

## 4. The TDD loop with vibe

vibe only sees **committed `HEAD`** (it works in a git worktree), and only the owner commits, so the
loop is:

```
 1. Claude: write failing tests (+ compilable stubs with todo!() where signatures are new)
 2. Claude: `just test <crate>` → confirm RED for the right reason
 3. Claude: stage, suggest "test(<scope>): …"                         ── STOP (owner commits)
 4. Claude: vibe_submit(spec, scope)  — spec is self-contained (template §5)
 5. Claude: vibe_wait → vibe_result(diff=true) → review the diff
 6. Claude: vibe_apply (stages, never commits) → `just test <crate>` + `just lint`
 7. If red or the diff is poor: small fix by Claude, or a follow-up vibe job (base_job=…)
 8. Claude: stage, suggest "feat(<scope>): …"                         ── STOP (owner commits)
 9. Optional: vibe skill="simplify" on the new code → review → apply → test
10. Claude: stage, suggest "refactor(<scope>): …"                     ── STOP (owner commits)
```

Notes:

- This loop means **two or three owner commits per TDD step** (test, feat, optional refactor). It
  follows from "small commits" + "vibe sees only HEAD". Decided by the owner on 2026-12-02.
- Red test commits exist only locally; push (if a remote is used) only from green commits (P).
- vibe must **not edit test files** unless the task is explicitly "write tests".
- Independent tasks with disjoint scopes may be submitted together and waited for once.
- If a task is smaller than writing its spec, Claude does it directly.
- Uncommitted changes are invisible to vibe: name the base commit, or chain with `base_job`.

## 5. vibe spec template

vibe sees neither the conversation nor `.docs/`. Every spec must be self-contained:

```
GOAL: <one sentence>
CONTEXT: Rust 2024 workspace "akinocas". Crate <crate> (<path>). <2–5 lines of what exists:
         types and signatures it must use — paste them>.
RULES TO IMPLEMENT: <paste the numbered rules / table rows from .docs (e.g. input-syntax.md M1–M3)>
TESTS: make all tests in <path/to/tests.rs> pass. Do NOT modify any test file.
CONVENTIONS: no unwrap()/expect() outside tests; errors via thiserror; no new dependencies unless
             listed here: <…>; keep functions small; rustfmt default.
SCOPE (only touch): <files>
DO NOT TOUCH: tests, Cargo.lock (unless adding a listed dependency), other crates, .docs/
DONE WHEN: `cargo test -p <crate>` and `cargo clippy -p <crate> --all-targets -- -D warnings` pass.
```

Keep tasks to roughly one module / one function family; split anything bigger.

## 6. `justfile` (Proposed recipes)

| Recipe | Does |
|---|---|
| `just` | list recipes |
| `just build` | `cargo build --workspace` |
| `just check` | `cargo check --workspace --all-targets` |
| `just test [crate]` | `cargo test --workspace` or `-p <crate>` |
| `just fmt` / `just fmt-check` | `cargo fmt --all` / `cargo fmt --all -- --check` |
| `just lint` | `cargo clippy --workspace --all-targets -- -D warnings` |
| `just deny` | `cargo deny check` (licenses, advisories, bans) |
| `just snap` | `cargo insta review` |
| `just run` | `cargo run -p acas-app` |
| `just ci` | `fmt-check` + `lint` + `test` + `deny` |
| `just doc` | `cargo doc --workspace --no-deps` |
| `just spike <name>` | run a spike under `spikes/<name>` |
| `just spike-test <name>` | run a spike's tests |
| `just spike-build <name> [args]` | build a spike without running it (args go to cargo) |
| `just spike-lint <name>` | clippy on a spike, warnings as errors |
| `just spike-check-win <name>` | type-check a spike for Windows from Linux (needs the MSVC target) |
| `just spike-clean <name>` | remove a spike's build output |
| `just clean` | `cargo clean` |

Tools to install once (Proposed): `cargo-deny`, `cargo-insta`; `proptest` is a dev-dependency.

Recipes run in `bash` on Linux and in Windows PowerShell on Windows (`windows-shell`; Git's bash is
not used, because it does not get the Windows PATH and breaks MSVC builds). So every recipe line must
be a single command with no shell-specific syntax (no `if`, `command -v`, `[ … ]`, pipes or `&&`).

## 7. Live GUI testing with the owner

The development sessions may run without a display. When a step needs eyes on the GUI (renderer
quality, layout, keyboard flow), Claude says so explicitly and asks the owner to continue in a session
with a display, giving:

1. the exact command (`just run`, or a spike command),
2. what to do (keys to press, formulas to enter),
3. what to capture (screenshot of which window/state) and where to save it
   (Proposed: `.screenshots/<step>-<n>.png`, git-ignored),
4. what to look for (the acceptance criterion).

Claude reads the screenshots and records findings in the step's notes or an ADR.

## 8. Definition of done (per step)

- Tests written first and passing; `just ci` green.
- No new `unwrap()` in library code; public items documented.
- Docs updated if a decision changed (ADR) or a spec changed (`input-syntax.md`, …).
- Staged + one-line message proposed + STOP.

## 9. Windows test machine (VirtualBox VM)

A Windows 11 VirtualBox VM on the dev machine, reachable by SSH (key login, no password).

| Item | Value |
|---|---|
| SSH | `ssh akinocas-win` (alias `win11`): NAT port forward host `127.0.0.1:2222` → guest `22`, user `idaho` |
| Remote shell | Windows PowerShell 5.1 (use `;`, not `&&`) |
| Toolchain | MSVC Build Tools 2022 (VC tools + Windows SDK), rustup (Rust pinned by `rust-toolchain.toml`, target `x86_64-pc-windows-msvc`), `just`, Git, `cargo-deny` |
| Code | clone at `C:\Users\idaho\akinocas`, pulling from the private GitHub repo with a **read-only deploy key** (`akinocas_deploy`) |

The VM only sees **pushed** commits. Check a change on Windows:

```
ssh akinocas-win "cd akinocas; git pull; just ci"
```

GUI checks on Windows still need the owner at the VM's display (§7).
