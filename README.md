# AkinoCAS

A free, keyboard-first **computer algebra system** for Linux and Windows, inspired by Derive, the
MS-DOS CAS of the 1990s. Type an expression, press one key for what to do with it, and read the
answer typeset as in a book.

![AkinoCAS in the light theme: a definition, its use, and a plot of the highlighted entry](docs/screenshots/light.png)

## What it does (0.1.0)

- **Algebra:** Simplify, Expand, Factor (trivial, square-free, rational, radical, complex), Solve
  (one entry per solution; systems too), Substitute, Approximate, and Check for guess-and-check
  (`38*42 = 1596`, then `K`).
- **Calculus:** derivatives, integrals (definite and indefinite), limits (one- and two-sided),
  Taylor polynomials, sums and products.
- **Matrices:** determinant, inverse, transpose, row reduction, eigenvalues.
- **Definitions and declarations:** `f(x) := x^2`, and `x :∈ Real (0, ∞)` so that `|x|` simplifies
  to `x`.
- **Commands on a part:** select a subexpression with the arrows, and a command rewrites only that
  part, as in Derive.
- **Plots:** explicit, parametric and implicit curves in a pane beside or under the entries, with a
  keyboard cross, zoom and trace; export as SVG or PNG.
- **Files and the clipboard:** sessions as `*.acas`, LaTeX export of the whole session, copy as
  text, LaTeX, MathML or an image.
- **Everything from the keyboard**, with menus, a command palette (`Ctrl+P`), forms with Derive's
  option letters, context help (`F1`) and a key reference (`?`). The mouse works too.
- **Typesetting** with STIX Two Math (or Latin Modern, or New Computer Modern), light and dark
  themes, and keys you can rebind in `keymap.toml`.

The computer algebra itself is done by [symplex](https://crates.io/crates/symplex), in a separate
worker process, so a runaway computation can be cancelled with `Esc` without freezing the window.

## First steps

| Key | Does |
|---|---|
| `A` | type a new entry on the author line; `Enter` appends it, `Ctrl+Enter` appends it simplified |
| `S`, `E`, `F`, `L`, `X` | Simplify, Expand, Factor, soLve, approXimate the highlighted entry |
| `C D`, `C I`, `C L`, `C T` | Differentiate, Integrate, Limit, Taylor |
| `↑`/`↓` | highlight another entry; `→` selects inside it |
| `P` | plot the highlighted entry |
| `F3`, `F4` | copy the highlighted entry into the author line (`F4` in parentheses) |
| `Ctrl+P`, `F10` | the command palette, the menu bar |
| `F1`, `?` | the keys of the current mode, every key |

Each command opens a form with its options; `Enter` runs it with Derive's defaults. Help ▸ Input
syntax lists what you can type: implicit multiplication (`2x`), `sin x`, `x²`, `#3` for entry 3,
and more.

![AkinoCAS in the dark theme, with the F1 help pane](docs/screenshots/dark.png)

## Install

- **Windows 10 and 11 (x64):** run `akinocas-0.1.0-setup.exe`. It installs for your user without
  administrator rights (or for all users, if you choose), adds a Start menu entry and opens
  `.acas` files. The installer is not signed, so SmartScreen may ask you to confirm ("More info",
  then "Run anyway").
- **Linux:** build from source (below).

## Build from source

You need [Rust](https://rustup.rs) (the version is pinned in `rust-toolchain.toml`; rustup picks it
up) and [just](https://github.com/casey/just). On Windows, also the MSVC Build Tools with the
"Desktop development with C++" workload.

```bash
just run      # build and start the app
just ci       # format check, lint, tests, licence and advisory checks (needs cargo-deny)
just          # list every recipe
```

`just package` builds the Windows installer on Windows (needs Inno Setup 7 and cargo-about).

The design documents are in [`.docs/`](.docs/README.md): the vision, the architecture, the input
syntax, the interaction model and every decision (ADRs).

## MCP server (LLM access)

`akinocas --mcp` serves the [Model Context Protocol](https://modelcontextprotocol.io) on stdio:
one stateful CAS session per server process, with tools for the engine operations (`simplify`,
`expand`, `factor`, `approximate`, `solve`, `check`), the calculus wrappers (`derivative`,
`integrate`, `limit`, `taylor`, `sum`, `prod`), `substitute`, `parse` (validates an expression
and returns its canonical, LaTeX and MathML forms without changing the session), `plot` (plots
the `exprs` list
into one SVG, with optional `transient` — curves but no entries — and `set_view` — point the
window's plot pane at the same region), `screenshot` (a PNG picture of the `window`, the
`entries` pane or the `plot` pane — headless only `plot`, the session's curves rasterized), and
the session itself
(`append`, `entry`, `entries`, `define`, `declare`, `reset`, `undo`, `redo`, `steps`, `save`,
`open`, `settings`, `set_setting`). `steps(n)` shows how entry `#n` was obtained — its `#n`
line and a `from: …` line naming the tool and the `#k` entries it referenced, or `from:
typed` for a typed entry. The
engine tools
and `plot` take an optional `format` argument: `"compact"` (the default) replies the canonical
text — for `plot` the `curves #n: …` line only; `"text"` adds the LaTeX block (for `plot` the SVG
picture); `"json"` adds a machine-readable `structuredContent` object — `{entry, canonical, latex,
mathml, note}` for an engine result, `{curves, exprs, svg}` for `plot` — next to the compact text.
The engine tools and `substitute` also take `transient`: the reply is the same, but no entry is
appended, so a scratch question leaves the session as it was. Arguments that hold an expression
(`expr`, `lower`, `upper`, `at`, `t_min`, …) accept a JSON number as well as a string. A trailing
`=` (`38*42=`, an Author guess) works in `append` only. With a display the
window opens too and mirrors the session as the tools work; `--mcp --headless` (or no display)
serves windowless. `akinocas --mcp FILE.acas` starts from a session file.

Any MCP client that launches a stdio server can use it — command `akinocas`, args `["--mcp"]`:

- **Claude Code:** `claude mcp add akinocas -- akinocas --mcp`
- **VS Code:** `.vscode/mcp.json`:

  ```json
  {"mcpServers": {"akinocas": {"command": "akinocas", "args": ["--mcp"]}}}
  ```

- **Pi** and **Hermes:** the same `command`/`args` pair in their MCP server config (`mcpServers`
  in `~/.pi/agent/settings.json`, `mcp_servers` in `~/.hermes/config.yaml`).

The server sends its usage manual in the `initialize` instructions, the input syntax as the
`acas://syntax` resource, the live session entries as the `acas://entries` resource (a JSON array
of the `#n` lines; `resources/subscribe` to it sends `notifications/resources/updated` on every
change, including typing in the mirrored window), and a `start_session` prompt.

## Status

0.1.0 is the first release: everything above works and is tested on Linux and Windows. Not yet
there: 3D plots, inequalities as solutions, step-by-step derivations, and a designed icon.

## Licence

AkinoCAS is free software under the [GNU General Public License, version 3 or later](LICENSE). The
bundled fonts are under the SIL Open Font License and the GUST Font License (see
`crates/acas-app/assets/fonts` and `crates/acas-render/assets/fonts`); the Windows installer
includes the licences of every Rust crate it is built from.

AkinoCAS is not affiliated with Derive or its makers; it only borrows Derive's way of working.
