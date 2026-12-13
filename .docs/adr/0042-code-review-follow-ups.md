# ADR 0042 — Code-review follow-ups (2026-12-10)

- **Status:** Proposed (Claude, 2026-12-13); the owner chose to implement tracing and insta. Done
  2026-12-13: steps A–F below. The choices marked **(P)** wait for the owner's confirmation.
- **Date:** 2026-12-13
- **Amends:** [architecture.md](../architecture.md) §2, §5, §6
- **Background:** [code_review_20261210.md](../code_review_20261210.md),
  [ADR 0030](0030-code-review-fixes.md)

## Context

The 2026-12-10 review found no HIGH issue. Checked against HEAD `186c95e`, these findings are
still open:

- two mode invariants broken in `acas-commands`: `PlotSetCross` keeps the selection, and
  replacing the session keeps an open form, palette or help and a stale return mode;
- a worker request line has no size cap;
- `fold_diff` can produce an order above the engine's own cap, which the next engine command then
  refuses;
- a batch of small session, expression and engine checks;
- `architecture.md` promises `tracing` with `RUST_LOG` and `insta` snapshots in `acas-session`,
  `acas-symplex` and `acas-render`, and none exists.

## Decision

1. **Replacing the session closes the overlays.** `files::reset_view`, the shared path of Open,
   New and the MCP open, closes the form, palette and help, empties the saved return modes and
   returns to Home.
2. **Entering Plot mode clears the selection.** `PlotSetCross` and `show_curve` share one function.
   The `selection` doc says what holds: `Some` in Select, in Author from Select and in an overlay
   opened from Select.
3. **`fold_diff` folds only when the summed order stays within the engine cap.** Otherwise the
   nesting stays. Clamping would change the value.
4. **A request line has a cap, checked by the sender (P).** `MAX_REQUEST_CHARS` is 64 times
   the result cap (64 million characters). `ProcessRunner::run` refuses a larger request as
   `TooLarge` before sending, and the worker stays alive.
5. **`PlotView::is_usable` also needs a span of at least `1e-12` (P).** A file with a narrower
   view loads with the default view, as any unusable view does.
6. **A file with more than one plot keeps loading the first.** The format is forward-tolerant on
   purpose (the `plots` array is kept for later), and a test pins it; the review's "silently drops
   the rest" is accepted behaviour, not a bug.
7. **`Session::to_json` returns a `Result`,** so a failed serialization cannot replace the saved
   file with `null`.
8. **A `Name` is checked when deserialized (P):** the lexer's charset and its 255-character
   limit. `Assumption::parse` uses the same check.
9. **Tracing.**
   - One subscriber, installed first in `acas-app`'s `main`, before the worker and MCP branches.
   - It writes to stderr only, because stdout carries the protocol of the worker and of MCP.
   - `RUST_LOG` is honoured, and the default level is `warn` (P).
   - `tracing-log` bridges the `log` records of eframe and wgpu (P).
   - Events (P): worker spawn, kill and respawn, each job's id, kind and time, a worker panic or
     unreadable request, effect kinds, file and configuration failures, MCP tool calls.
   - The fatal messages of the command line stay on `eprintln!`.
10. **Insta snapshots follow `acas-expr`'s style:** inline, one line per case, no `snapshots/`
    directory.
    - `acas-session`: the file format of a sample session.
    - `acas-symplex`: the capability table and a presentation corpus. The golden fixtures stay.
    - `acas-render`: a text dump of a display list with coordinates rounded to 0.1 px.

## Deferred

- The `F10` close path in `menu.rs` (needs the owner's live check).
- The canonical round trip of engine-only nodes (`Opaque`, a negative `Rational`).
- A status note when a file's extra plots are dropped (the load has no notes channel).
- `distinct_by_tree` is O(n²), the matrix `powi` and `taylor` order have no cap before the work,
  implicit contouring memory is unbounded, and `svg.rs` can overflow on a denormal span in debug
  builds.
- The god files and the public-API discipline.
- A review of the changes after `ebdbbb9` (the MCP crate, the evaluation order).
