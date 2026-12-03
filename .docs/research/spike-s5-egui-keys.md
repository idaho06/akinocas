# Spike S5 — egui keyboard capabilities

- **Date:** 2026-12-03
- **Versions:** `eframe`/`egui`/`egui_kittest` `=0.38.0` (MSRV 1.95), winit 0.30.13; toolchain 1.100.1.
- **Code:** `spikes/s5-egui-keys/` — run with `just spike s5-egui-keys`; automated checks with
  `just spike-test s5-egui-keys` (26 `egui_kittest` tests, green on Linux and Windows).
- **Live checks:** the owner, on Linux (GNOME on Wayland, CachyOS) and on the Windows 11 VM,
  both with the **Spanish (es)** keyboard layout. Event logs in the appendix.
- **Verdict: PASS.** Every item has a documented approach. egui 0.38 gives menu navigation inside
  an open menu; everything else is a thin keyboard layer of our own, which the probe implements and
  both platforms confirm. Decisions in [ADR 0017](../adr/0017-egui-version-and-keyboard.md) (Decided 2026-12-03).

## Method

The probe is a small Derive-like screen: menu bar, a fake algebra window, the author line, a status
bar, a Factor form (`Modal`), the which-key popup and a raw event log. A **keyboard layer** runs at
the start of every frame, before any widget: it takes `InputState::events` out, feeds each event in
order to the handler of the current mode (`Home`, `Author`, `Prefix`, `Form`, `Menu`; a key may
change the mode for the events after it), and puts back only the events it did not handle. Widgets
never see a handled key.

## Results per item

| # | Item | egui 0.38 | Our layer | Linux (Wayland) | Windows (VM) |
|---|---|---|---|---|---|
| K1 | Open the menu bar: `F10`, `Alt` alone, `Alt+letter` | — | `Popup::open_id` on the bar menu's popup id, then focus its first item | ok | ok, Windows' system menu does not open |
| K2 | In menus: `↑`/`↓`, `Enter`, `→` into a submenu, `←` back | **built in** | — | ok | ok |
| K2 | `←`/`→` between top menus, letter mnemonics, `Esc` one level back (Derive) | `Esc` closes the whole menu | custom (submenu: `MenuState::open_item = None`, refocus its button) | ok | ok |
| K3 | Home keys run commands and never reach the author line | — | the layer drops handled keys | ok | ok |
| K4 | `A` focuses the author line without typing "a"; `Enter`, `Ctrl+Enter`, `Esc`, `Tab` kept, `F3`/`F4` insert at the cursor | `TextEdit` alone would take them | custom | ok | ok |
| K5 | Event order, layout | see below | — | ok | ok |
| K6 | Which-key popup after 300 ms | `request_repaint_after_secs` | custom `Area` | ok | ok |
| K7 | Form: `Tab`/`Shift+Tab`, selection field by first letter, `Enter`, `Ctrl+Enter`, `Esc` | `Modal` | custom field focus | ok | ok |
| K8 | AltGr must not trigger shortcuts | AltGr is its own key `AltRight` | ignore `Ctrl+Alt` chords anyway | ok | ok |

## Findings

1. **Shortcut matching needs exact modifiers.** `InputState::consume_key(NONE, S)` ignores extra
   Shift *and Alt* (`Modifiers::matches_logically`), so it would also fire on `Alt+S`. The layer
   classifies each chord as plain (none or Shift only), Ctrl, Alt or Ctrl+Alt, and matches exactly.
2. **A handled key must swallow its own `Text` event.** Each key press arrives as `Key` then `Text`
   (same frame in every log). Without care, `F` opening the form typed "f" into its first field.
   The layer drops the first `Text` after a key it acted on, unless another key press comes first;
   the text may also arrive one frame later (tested). Only keys that *did* something swallow: an
   unbound `Shift+'` must still deliver its `?`.
3. **Letters by logical key, punctuation by key or text.** With the Spanish layout, letters have the
   expected logical key (`A`…`Z`); `?` arrives as `Shift+Questionmark` with physical key `Minus` and
   text `"?"`; `ñ` arrives as key `Semicolon` (egui falls back to the physical key for non-Latin
   letters) with text `"ñ"`. Bindings for letters, F-keys and arrows use the logical key; bindings
   for punctuation match the `Text` (as the probe does for `?`).
4. **AltGr.** egui 0.38 reports `AltLeft`/`AltRight` as separate keys. On both platforms AltGr
   combinations (`| @ [ ] { }`) carry **no** Ctrl or Alt modifier, only their text; the feared
   Windows "AltGr = Ctrl+Alt" did not appear with winit 0.30. Ignoring Ctrl+Alt chords stays as a
   cheap guard.
5. **`Alt` alone** = `AltLeft` pressed and released with no other key in between. When the desktop
   takes the release (Alt+Tab on Linux), the next key press resets the state; no harm.
6. **Dead keys differ per platform; text input copes with both.**
   - Linux/Wayland: composition goes through the input method. The dead key sends no key press,
     only `Ime::Preedit`, and the result comes as `Ime::Commit`: `´a` → `á`, `` `a `` → `à`,
     `^` + space → `^`, and **`^2` → `²`**.
   - Windows: no IME events; the dead key is an ordinary key press and the next key carries the
     composed text (`´a` → `á`). A dead key followed by a character it cannot combine with gives
     both: `^2` → `^2`.

   egui's `TextEdit` accepted both without help. Because of the Linux case the parser now reads `²`
   and `³` as powers (input-syntax L3a, decided 2026-12-03).
7. **Focus requests can be lost** when the target appears in the same frame (the form's first field
   inside a `Modal`; cause not confirmed, possibly the modal's sizing pass). The layer re-requests
   the focus of the current mode's field until it holds.
8. **Menus opened from code:** the first item's id is only known after the menu has been drawn
   once, so the layer opens the popup, then focuses the first item in a later frame.
9. **Key repeat** is flagged (`repeat: true`), with one `Text` per repeat. Holding `S` in Home
   would run Simplify many times; ADR 0017 ignores repeats for commands except navigation.
10. **Windows rendering in the VM:** the default wgpu backend draws a **black window** in VirtualBox.
    `WGPU_BACKEND=dx12` works, `opengl` is black, `vulkan` crashes. The app should pick DX12 on
    Windows itself (ADR 0017); S4 should check a real Windows machine too.
11. **egui's default fonts lack arrows** (`↑↓→`) and show a box; `egui_kittest` panics on a
    missing glyph by default, which caught it. The real app's fonts must cover the symbols the UI
    uses (also a rendering concern, S3).
12. **Build time:** a clean release build of the probe on the Windows VM took 5 min 05 s (S4 will
    measure properly).

## Effect on the plan

- `acas-keys` (egui-free) owns the mode machine and chord matching; `acas-app` owns the thin egui
  adapter: take the events, call `acas-keys`, put back the unhandled ones, apply focus requests.
- ADR 0005's "egui's built-in keyboard support for menus is Unverified" and interaction.md §4's
  note are resolved: built in inside menus, our layer for the rest.

## Appendix — event logs (excerpts)

Linux, Wayland, `?`, dead keys and AltGr:

```
f204   KEY  Shift+Questionmark phys=Some(Minus) down
f204   TEXT "?"
f204     -> cmd help.keys
f541   IME  Preedit { text: "^", active_range_chars: Some(1..1) }
f550   IME  Commit("²")
f654   KEY  Semicolon phys=Some(Semicolon) down
f654   TEXT "ñ"
f688   KEY  AltRight phys=Some(AltRight) down
f692   KEY  Num2 phys=Some(Num2) down
f692   TEXT "@"
f684   IME  Commit("á")
```

Windows, AltGr, `Alt` alone and dead keys:

```
f7     KEY  AltRight phys=Some(AltRight) down
f14    KEY  Pipe phys=Some(Num1) down
f14    TEXT "|"
f14      · text "|" dropped in Home
f67    KEY  Alt+AltLeft phys=Some(AltLeft) down
f70    KEY  AltLeft phys=Some(AltLeft) up
f70      -> menu File
f279   KEY  OpenBracket phys=Some(OpenBracket) down
f282   KEY  A phys=Some(A) down
f282   TEXT "à"
```
