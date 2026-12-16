# ADR 0031 — Phase 9 mini-gate: polish and release 0.1.0

- **Status:** Decided (owner, 2026-12-08). Items 1–4 come from the owner's answers at the
  mini-gate. Items 5–10 are Claude's proposals, accepted with the plan; each is confirmed again
  in its step's test commit. The step details in implementation-plan Phase 9 are Proposed.
- **Date:** 2026-12-08
- **Amends:**
  - [interaction.md](../interaction.md) §2 (a Help mode) and §4 (the Help and Theme items become
    available);
  - [document-model.md](../document-model.md) §2 and §4 (a declaration entry kind) and §5 (the
    `theme` preference);
  - [ADR 0028](0028-phase-7-plotting.md) and [ADR 0027](0027-phase-6-app-ux.md) §3 (which
    follow-ups Phase 9 fixes: the refactors move to after 0.1.0);
  - [ADR 0029](0029-phase-8-persistence.md) §5 (Declare variable is P9.8, not P9.7).
- **Background:** [ADR 0012](0012-v1-scope.md), [ADR 0020](0020-derive-behaviour-by-default.md),
  [ADR 0021](0021-gate-g0-decisions.md) §9, [ADR 0030](0030-code-review-fixes.md),
  [research/derive-reference.md](../research/derive-reference.md) §6.

## Context

Phase 8 made v1 feature-complete (milestone M2), and the code-review fixes are done. Phase 9
polishes the app and releases 0.1.0 (milestone M3). Its steps were only named (P9.1–P9.8).

The code before Phase 9:

- `help.context` (`F1`), `help.keys` (`?`), `help.syntax`, `view.theme` and `session.declare` are
  registered but greyed through `LATER_PHASES`. `help.about` works.
- The app sets no egui theme, so egui's default applies.
- The engine already reads per-variable assumptions (`EvalSettings::assumptions`). The session
  keeps them as strings in its settings, which no command writes.
- `EntryKind` is Expression, Equation, Definition or Comment.
- The release exe opens a console window on Windows (no `windows_subsystem`).
- The workspace version is `0.0.0`, and there is no root `README.md`.
- Open follow-ups from Phases 4, 6, 7 and 8 and the code review are listed in the plan. Only
  Phase 4 follow-ups 4–5 (P9.6) and the Phase 6 ones (P9.7) were placed in Phase 9.

## Decision

1. **Follow-ups fixed before the tag:**
   - the user-visible Phase 6 items (P9.7);
   - Phase 4 follow-ups 4 (`Head::Transpose`) and 5 (rule 7 as a stable partition) (P9.6);
   - these small bugs, each with a red test first:
     - huge rationals give NaN in the plot evaluator;
     - parametric curves are not deduplicated;
     - `restrict()` keeps a stale default;
     - `solve.rs` zips without a length check;
     - `write_atomic` follows symlinks, skips the directory sync and drops the permissions.

   **After 0.1.0** (the refactors):
   - the menu keys through the key machine;
   - the per-frame caches;
   - the parse-twice on a failed accept, and the choice letters routed in the key adapter;
   - registry flags instead of id lists (the palette, the engine commands, key repeats);
   - the test-only state in the app;
   - `FormPurpose`;
   - one spelling of the session settings;
   - background file I/O;
   - the god files and public-API discipline;
   - the plot follow-ups that change behaviour or representation: the aspect-locked bounds, a
     stale legend `#n`, missed small ovals, colours by index, the range form's pending curve,
     `remove_curve`'s return, and the SVG's poles and ticks;
   - `Session::save_to`/`load_from` used by tests only.
2. **Declare variable makes a visible entry**, as in Derive (`x :∈ Real (0, ∞)`,
   derive-reference §6).
   - It is a new entry kind, so the session file changes.
   - The declaration entries are where the engine's assumptions come from.
3. **Packaging: a Windows installer only**, built with **Inno Setup 7** (owner, 2026-12-08,
   after spike S9, [research/spike-s9-package.md](../research/spike-s9-package.md)). Linux users
   build from source.
   - The installer installs per user by default, without admin rights, and lets the user choose
     all users.
   - It adds a Start menu entry and the `.acas` association, and its uninstaller removes them.
4. **Help shows in a side pane**, placed like the plot pane, with its own Help mode. `Esc` (and
   `F1`) closes it. `F1` shows the current mode's keys, `?` every key, and Help ▸ Input syntax
   the syntax page.
5. **Help content is generated (P).**
   - The key pages are built from the registry and the effective key map, so `keymap.toml`
     rebinds show in them.
   - The syntax page is static text compiled into the binary. A test checks that every rule id
     the page names exists in `input-syntax.md`.
6. **Themes (P).**
   - There are three themes: Light, Dark and System. System, the default, follows the OS.
   - The theme is stored as `[appearance] theme` in `preferences.toml`. View ▸ Theme cycles
     through the three, and the preferences form has a theme field.
   - An unknown value gives System, with a message.
   - The math ink, the highlight and the plot colours follow the egui visuals.
   - A theme switch resets the entry rows and the layout cache, as a font switch does.
   - PNG export and Copy plot are screenshots (ADR 0029 §14), so a dark pane gives a dark
     picture.
7. **The declaration entry** (derive-reference checks 44–48; the owner decided the delete rule
   on 2026-12-08, and the rest is (P)):
   - `EntryKind::Declaration` holds a name, a domain (Real, Integer or Complex) and an interval
     (All, Positive, Negative, non-positive or non-negative). It prints as Derive's
     `x :∈ Real (0, ∞)`, and All shows no interval (`x :∈ Integer`).
   - **The form follows Derive:**
     - it asks for the name, then the value or domain, then the interval;
     - it starts from the name's current declaration;
     - Value appends a definition `x := …`.

     Nonscalar is not offered in 0.1.0, because the engine has no such assumption. Interval with
     bounds, not offered in 0.1.0 for the same reason, is [ADR 0061](0061-declare-with-an-interval.md).
   - The form appends the entry as one undo step.
   - A later declaration of the same name wins (check 45).
   - **The entries are the only source of declarations, so deleting the entry drops the
     declaration** (owner). Derive keeps it until the file is loaded again (check 47), and a
     reload drops it anyway.
   - A declaration can be typed in Author as `x :∈ Real (0, ∞)`, with `:epsilon` as the ASCII
     spelling, because Derive reads its own linear form back (check 48).
   - The session file stays at version 1 under its tolerance rules, or moves to version 2 with
     a migration. This is decided in P9.8a's test commit.
8. **The Windows exe uses the GUI subsystem and a static C runtime** (spike S9).
   - The `--engine-worker` child still gets its piped stdio, and a panic in it does not hang the
     app.
   - `+crt-static` drops the `vcruntime140.dll` import, so the installer needs no VC++
     redistributable.
   - `akinocas.exe file.acas` opens the file, so the association works (P).
9. **Release mechanics (P):**
   - the workspace version goes to `0.1.0`;
   - `just release` and `just package` run in both shells;
   - the package carries the licence notices: GPL-3, the font licences, and generated
     third-party notices for the Rust dependencies (P; the tool is chosen in P9.3b);
   - the installer is checked on a Windows without Build Tools;
   - the owner makes the `v0.1.0` tag.
10. **README screenshots are committed** under `docs/screenshots/` (P), because `.screenshots/`
    is git-ignored.

## Amendments

- **2026-12-08 (P9.8):**
  - A declaration is an expression node, `Head::Declare`, instead of a separate session body:
    the session derives an entry's kind from its expression, so the file stays at version 1.
  - The owner reserved `i` with `pi`, `e` and `inf` for `:=` and `:∈`, for 0.1.0
    (input-syntax S3a).
  - The owner kept the greying mechanism with an empty `LATER_PHASES`;
    `Registry::with_unavailable` greys a command for tests and later features.

## Consequences

- **`acas-keys` and `acas-commands`:**
  - gain `Mode::Help`, a help-page model, the theme preference and the declare form;
  - `LATER_PHASES` goes, and the tests that assert greyed items change.
- **`acas-session`:**
  - gains the declaration entry kind and its file form;
  - the `assumptions` strings in the settings are superseded by the entries.
- **`acas-expr`:**
  - prints declarations;
  - gains `Head::Transpose`.
- **`acas-app`:**
  - gains the help pane and the theme switch;
  - the exe uses the GUI subsystem.
- **New files:**
  - `packaging/windows/`;
  - a root `README.md`;
  - `research/spike-s9-package.md`.
