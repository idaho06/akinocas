# ADR 0022 — UI fonts: bundled Noto, not egui's default fonts

- **Status:** Decided (owner, 2026-12-04)
- **Date:** 2026-12-04
- **Amends:** [ADR 0016](0016-math-renderer.md) §4 (fonts), [ADR 0017](0017-egui-version-and-keyboard.md)
  (eframe features)
- **Background:** spike S5 finding #11 (egui's fonts lack `↑↓→`); implementation-plan P2.7b

## Context

Adding `eframe` to `acas-app` (P2.7b) made `just deny` fail: egui's default fonts
(`epaint_default_fonts`) embed Ubuntu-Light under the **Ubuntu Font Licence 1.0** in every binary.
Checked 2026-12-04: the FSF licence list has no entry for it, Fedora classifies it as non-free
("poorly written"), and Ubuntu's own FAQ calls it a short-term licence. Its GPL-3 compatibility is
therefore at best unclear. egui also lacks the arrows the UI uses (S5 #11).

## Decision

1. `acas-app` turns off eframe's default features and lists the ones it needs: `accesskit`,
   `clipboard`, `links`, `wayland`, `wgpu`, `x11`. Not `default_fonts`, `system_fonts` or
   `web_screen_reader`. `winit` becomes a direct dependency only to keep its default features
   (Wayland client-side decorations, `wayland-dlopen`), which eframe's `winit/default` feature
   enabled.
2. The UI fonts are **Noto Sans** (proportional) and **Noto Sans Mono** (monospace), SIL OFL 1.1,
   unmodified, in `crates/acas-app/assets/fonts/` with `Noto-OFL.txt` and `LICENSES.md`; tests tie
   each file to its licence (cargo-deny cannot check fonts).
3. **STIX Two Math** (already bundled by `acas-render`) is the last fallback of both families, so
   the arrows and other math symbols in UI text render.
4. `deny.toml` is unchanged: `Ubuntu-font-1.0` stays off the allow list.

## Consequences

- `epaint_default_fonts` is not in the dependency graph (`cargo tree -i epaint_default_fonts`
  finds nothing); egui has no fonts until `acas_app::fonts::install_fonts` runs, so every
  `egui_kittest` harness installs them (`with_context_setup`).
- About 1.2 MB of font data in the binary instead of egui's ~1 MB.
- No emoji font (egui's defaults had one); not needed in v1.

## Alternatives considered

- **Allow `Ubuntu-font-1.0` in deny.toml:** quickest, but brings a licence of unclear GPL-3
  compatibility into every release. Rejected.
- **STIX Two Math as the only UI font:** no extra files, but a math font's metrics (tall ascent)
  make poor UI line heights. Rejected.
