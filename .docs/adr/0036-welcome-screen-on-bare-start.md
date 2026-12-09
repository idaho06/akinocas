# ADR 0036 — welcome screen on a bare start

- **Status:** Decided (owner, 2026-12-09, approving the plan in session, with tweaks: the GitHub
  link after the copyright, smaller list fonts, the bundled fonts as their own list, no version
  numbers in the libraries list).
- **Date:** 2026-12-09

## Context

Derive 3.14 opens with a title screen in the algebra window's space — name and version, copyright,
licensing terms, "Press H for help" — while its command line stays visible. The owner wants the
same for AkinoCAS: starting the application without opening a session file shows a welcome text
in the same space where the expressions are, and it disappears after the first user action.

## Decision

1. A bare `akinocas` (no file argument) shows the welcome screen in the entry list's central
   panel (`acas-app/src/welcome.rs`); `akinocas file.acas` shows none (the file opens on the
   first frame, as before). The menu bar, the author line and the status line stay visible, as
   Derive's command line does.
2. The content, in order: `AkinoCAS` (the biggest line, 2.5× the math size) and
   `Version <CARGO_PKG_VERSION>` (1.6×), the copyright `Copyright (C) 2026 César (Idaho06)
   Rodríguez Moreno`, a hyperlink to `https://github.com/idaho06/akinocas`, the license
   `GPL-3.0-or-later`, a "Built with:" list of the main libraries with their licenses — symplex
   (the CAS engine) first, no version numbers, and without rfd, clap, winit, toml, directories —
   then a blank line and a "Bundled fonts:" list of the bundled fonts with their licenses, and
   finally the dedication `To my lovely daughters, Raquel and Ester`.
3. All text is set in the **configured math font** (`preferences.toml` `[appearance] math_font`),
   at multiples of the configured math size: the body at 1.0×, the two list sections' entries at
   0.75×. Each bundled math font is registered in egui under its own `FontFamily::Name`
   (`acas-app/src/fonts.rs`), so the screen follows the preference for every choice.
4. Any first user action dismisses the screen: a key, a pointer click or a mouse-wheel step, seen
   in `AkinoApp::keyboard`. The event itself is processed as usual, so the first key both
   dismisses the screen and runs its command. Pointer moves do not dismiss.
5. The flag is app-side only (`AkinoApp::welcome`, set by `AkinoApp::with_welcome()`, which
   `main.rs` calls when there is no file argument); the egui-free `AppState` in `acas-commands`
   does not know it.

## Consequences

- `main.rs` branches on `cli.file`: `Some` → `with_open`, `None` → `with_welcome`.
- `AkinoApp::show` draws `welcome::show` in the `CentralPanel` while the flag is set, instead of
  `entries::show`.
- `install_fonts` registers every bundled math font as a named family, not only as the fallback
  of the UI families.

## Tests

`acas-app/tests/welcome.rs`: the content (name, version, copyright, repository link between the
copyright and the license, license, libraries with symplex first and no versions, bundled fonts
as a separate smaller list, dedication), showing in the entry area only with `with_welcome`,
dismissal by a key (which still runs its command), `Esc`, a click and a wheel step — but not by a
pointer move —, no welcome when a session file is given on the command line, and the configured
math font at math-size scales (default and via `preferences.toml`).
