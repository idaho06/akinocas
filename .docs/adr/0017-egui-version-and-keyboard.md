# ADR 0017 — egui 0.38 and our own keyboard layer

- **Status:** Decided (the owner accepted it as written, 2026-12-03), including points 8 and 9.
- **Date:** 2026-12-03
- **Background:** [research/spike-s5-egui-keys.md](../research/spike-s5-egui-keys.md); ADR 0005
  (interaction model), ADR 0010 (crate architecture).

## Context

ADR 0005 asks for a keyboard-first, mixed-modal UI: one-key commands in Home mode, prefixes with a
which-key popup, an author line, keyboard forms and fully keyboard-operable menus. Whether egui
supports this was Unverified. Spike S5 probed egui 0.38 on Linux (GNOME on Wayland) and Windows 11
(VM), with the owner's Spanish keyboard.

## Decision

1. **egui/eframe 0.38**, pinned exactly (`=0.38.x`) in `acas-app` only (ADR 0010). Docking crates
   still need 0.37 (v1 uses plain panels, ADR 0012).
2. **A keyboard layer of our own** runs at the start of every frame, before any widget:
   - `acas-app` takes `InputState::events`, hands them **in order** to `acas-keys`, and puts back
     only the events it did not handle; it also applies the focus requests `acas-keys` returns;
   - `acas-keys` (egui-free, unit-tested) holds the mode machine (Home, Author, Prefix, Form, Menu,
     Plot) and the key map.
3. **Chord matching is exact:** plain (no modifier or Shift only), Ctrl, Alt; Ctrl+Alt chords are
   never shortcuts. *Amended by [ADR 0027](0027-phase-6-app-ux.md) §11: Shift is its own class for
   named keys (`Shift+Tab`, `Shift+F7`); a letter with Shift still matches as plain.* egui's `consume_key` is not used for bindings, because it ignores extra Alt.
4. **What a binding matches:** letters, digits, F-keys and navigation keys by **logical key**;
   punctuation (`?`, …) by the **text** it produces, so it works on every layout.
5. **A key that ran a command swallows its own text** (the next `Text` event, unless another key
   press comes first). Keys that did nothing pass their text on.
6. **Menus:** egui's built-in navigation inside an open menu (`↑`/`↓`, `Enter`, `→`/`←` for
   submenus). Our layer adds `F10` and `Alt` alone (open/close the bar), `Alt+letter`, `←`/`→`
   between top menus, letter mnemonics inside a menu, and `Esc` back one level (Derive).
7. **Focus:** the layer keeps requesting the focus of the current mode's field until it holds (a
   request in the frame a widget or `Modal` first appears may be lost).
8. **Key repeat:** repeated presses run only navigation commands (`↑`/`↓`, Select-mode keys,
   plot crosshair); other commands ignore repeats.
9. **Windows renderer:** `acas-app` selects wgpu's DX12 backend on Windows (the default choice
   drew a black window in the VM; OpenGL black, Vulkan crashed). Revisit after S4 on real hardware.
10. **Text input:** egui's `TextEdit` handles dead keys and input methods on both platforms (Linux
    composes through the IME, Windows through key events); we add nothing. The parser reads `²`
    and `³` as powers (input-syntax L3a) because Linux turns `^2` into `²`.

## Consequences

- The open "egui menus by keyboard" question (ADR 0005, interaction.md §4) is closed.
- `acas-keys` needs events in a small egui-free form (key, text, modifiers, repeat).
- The UI's fonts must contain every symbol the UI shows (egui's default fonts lack arrows).
- An egui upgrade touches only the adapter in `acas-app` and re-runs the S5 checks
  (`spikes/s5-egui-keys` keeps them as kittest tests).

## Amendment (2026-12-07, ADR 0030 §4)

- Our menu layer no longer handles `F10`.
- `F10` is the key map's `menu.open` command, bound in Home and Select. `keymap.toml` can move
  it, and `F10` can be bound to another command.
- The layer keeps `Alt` alone, `Alt+letter`, the Menu-mode keys and `Esc`.
