# Bundled UI fonts

Unmodified copies, taken 2026-12-04 from the Arch Linux package `noto-fonts` 1:2026.12.01-1
(upstream: <https://github.com/notofonts/latin-greek-cyrillic>), embedded by `acas-app` as the
UI's proportional and monospace fonts and the bold face of formatted comments. egui's own default fonts are turned off because they include
Ubuntu-Light under the Ubuntu Font Licence, which is not known to be GPL-3-compatible.
Neither font has the arrows `←↑→↓` in its proportional form, so STIX Two Math (from `acas-render`)
is the fallback.

| File | Font | Version | Source | License | SHA-256 |
|---|---|---|---|---|---|
| `NotoSans-Regular.ttf` | Noto Sans | 2.015 | Arch `noto-fonts` 1:2026.12.01-1, `/usr/share/fonts/noto/NotoSans-Regular.ttf` | SIL Open Font License 1.1, see `Noto-OFL.txt` | `478c558ea716033cd60c03438f628dfa75694dcf6b5f6d505a2f05fd2b4f3823` |
| `NotoSans-Bold.ttf` | Noto Sans Bold | 2.015 | Arch `noto-fonts` 1:2026.12.01-1, `/usr/share/fonts/noto/NotoSans-Bold.ttf` | SIL Open Font License 1.1, see `Noto-OFL.txt` | `1df075a380fc7cb898acf64c1f7b3b4dd780de3caa860178bf929de35817a913` |
| `NotoSansMono-Regular.ttf` | Noto Sans Mono | 2.014 | Arch `noto-fonts` 1:2026.12.01-1, `/usr/share/fonts/noto/NotoSansMono-Regular.ttf` | SIL Open Font License 1.1, see `Noto-OFL.txt` | `65b5e2b2c4a1fba9ae8be1f026cb35b03dcb8886d9b2a4147054fde12f7e767d` |

`Noto-OFL.txt` is the OFL 1.1 text with the fonts' own copyright line (name table id 0); the
Arch package ships an Apache-2.0 file for its build tooling, not for the fonts.
