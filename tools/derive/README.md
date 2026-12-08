# `just derive`: Derive 3.14, headless

`tools/derive/derive.sh` runs Derive 3.14 in DOSBox-X (flatpak) under Xvfb. It:

1. loads an `.MTH` file;
2. types keys;
3. saves the algebra window as text and prints it.

Use it to check Derive's behaviour before writing a golden row (ADR 0020, "mimic Derive"). Record
every finding in `.docs/research/derive-reference.md` §2b as a numbered check.

```bash
just derive [-k KEYS] [-s shot.png] [-w SECONDS] [-n] input.mth
```

- **`-n` (no save):** types only KEYS, waits SECONDS (default 60) and takes the `-s` screenshot.
  Use it to see a prompt or a form in the middle of a command, for example
  `just derive -n -w 12 -k "d v x enter" -s shot.png in.mth`.

- **Input:** `input.mth` holds one Derive expression per line, in Derive's linear syntax: `SQRT(x)`,
  `INT(x^2,x)`, `TAYLOR(SIN(x),x,0,5)`, `[[1,2],[3,4]]`. Entries are numbered `#1`, `#2`, … in file
  order.
- **Output:** the whole algebra window, one entry per block. Each result has its annotation
  (`;Simp(#1)`, `;Fctr(#1)`, `;Expd(#1)`, `;Approx(#1)`) on the line before it. `î` prints as
  `#i`; a long line wraps with `~`.
- **Timing:** about 13 s per run, most of it DOSBox start-up. A long computation takes longer:
  give it `-w`, e.g. `-w 600`. The emulator runs the dynamic core at a fixed 300000 cycles, with
  sound off (no beeps). `cycles=max`, `turbo=true` and `background throttle=false` made headless
  runs hang or crawl (2026-12-08).

## Key sequences that work (2026-12-05)

Keys are DOSBox-X AUTOTYPE names separated by spaces (`a`..`z`, `0`..`9`, `enter`, `esc`,
`space`, …). The command letter opens the command, the entry number answers its "expression:"
prompt, and every further prompt needs its own `enter`.

| Goal | Keys |
|---|---|
| Simplify the last entry | `s enter` (the default) |
| Simplify entry n | `s n enter` |
| approXimate entry n | `x n enter` |
| Expand entry n | not run with the tool yet: start from `e n enter enter` and check with `-s` |
| soLve entry n (an equation or a system; no variable prompt for these) | `l n enter` |
| Calculus Differentiate, every default | `c d enter enter enter` |
| Calculus Integrate/Limit/Sum/Product/Taylor, every default | `c i` / `c l` / `c s` / `c p` / `c t`, then `enter` five times |
| soLve an entry with several variables | `l enter enter` (expression, variable) |
| Manage Substitute on the whole entry | `m s enter`, then one `enter` (or a value) per variable |
| A command on the entry's first operand (a part) | `right` first, e.g. `right c i enter enter enter enter enter`; Substitute on a part: `right m s enter VALUE enter` |
| Factor entry n, amount A | `f n enter A enter enter`, with A = `t` Trivial, `s` Squarefree, `r` Rational, `d` raDical, `c` Complex |

## Pitfalls

- **One command per run is the safe default.** A long chain of commands in one run fell out of
  step: one prompt too few or too many, and the remaining keys were typed into a new entry.
  Several Simplify commands chain well (`s 1 enter s 2 enter …`). For Factor, Expand and other
  commands with more prompts, use one run per entry, from a small shell loop:

  ```bash
  run() { printf '%s\n' "$1" > /tmp/one.mth; just derive -k "$2" /tmp/one.mth | sed -n '/^;/,$p'; }
  run 'x^2-x-1' "f 1 enter d enter enter"
  ```

- **When a run prints "Derive produced no OUT.MTH"**, the key sequence is out of step. Rerun with
  `-s shot.png` and look at the prompt line at the bottom: it shows the prompt Derive is waiting
  at. Usually one `enter` is missing.
- **Results come back in Derive's linear syntax** (`SQRT(2)`, `#i`, `x^2/2`). Translate them into
  our canonical text by hand, and check the canonical form of the expected value with our parser
  and printer before writing a golden row.
- **Settings:** a run starts from Derive's defaults (Branch Principal; variables real, so
  `SQRT(x^2)` simplifies to `|x|`, derive-reference §2b check 4). To test another setting, put
  the assignment in the file as an entry before the expression, e.g. `Branch:=Real`.
