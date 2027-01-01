# AkinoCAS

A free computer algebra system for Linux and Windows that you drive from the keyboard. You type an
expression, press one key for what to do with it, and read the answer typeset like in a book. It is
inspired by Derive, the MS-DOS CAS of the 1990s.

![AkinoCAS in the light theme: a definition, its use, and a plot of the highlighted entry](docs/screenshots/light.png)

## What you can do

- **Algebra:** simplify, expand, factor, solve (equations, systems of equations and inequalities), linear optimization, substitute,
  approximate, and check a guess (`38*42 = 1596`, then `K`).
- **Calculus:** derivatives, integrals, limits, Taylor polynomials, sums and products.
- **Matrices, vectors and lists**, with determinants, inverses, row reduction, rank, null space, eigenvalues and eigenvectors.
- **Definitions and declarations:** `f(x) := x^2`, or `x :∈ Real (0, ∞)` so that `|x|` becomes `x` and
  `x^2 = 4` has the one solution `x = 2`. They apply to the entries below them; `Alt+↓` moves an entry
  below one.
- **Plots** of functions, parametric curves, implicit curves and regions of inequalities, with a keyboard cross, zoom and
  trace; export as SVG or PNG.
- **Parts:** select a piece of an expression with the arrows and a command rewrites only that piece.
- **Files:** sessions as `.acas` files, a LaTeX export, and copy as text, LaTeX, MathML,
  a LibreOffice formula or an image.
- **Library:** ready-made definitions by topic, from triangles to optics and finance. Pick one in
  the Library menu and its functions and constants are in your session; Help ▸ Library lists them.
- **Guided demos:** Help ▸ Demos lists seven bundled tours — Algebra, Arithmetic, Calculus,
  Comments, Functions, Matrix, Trigonometry — and plays the chosen one into the current session — `N` for
  the next step, `Tab` to choose a control, `Enter` to activate it, `A` for all, `S` or `Esc`
  to stop; what it enters stays in the session.

The mouse works, but everything has a key. `Ctrl+P` opens the command palette, `F1` shows the keys of
the mode you are in, `?` shows all of them, and Help ▸ Functions lists every built-in function with
an example. You can rebind keys in `keymap.toml`.

## First steps

| Key | Does |
|---|---|
| `A` | type a new entry; `Enter` adds it, `Ctrl+Enter` adds it simplified |
| `S`, `E`, `F`, `L`, `X` | Simplify, Expand, Factor, soLve, approXimate the highlighted entry |
| `G` | General solve: every solution of a periodic equation, or those in an interval |
| `C D`, `C I`, `C L`, `C T` | Differentiate, Integrate, Limit, Taylor |
| `↑` `↓` | highlight another entry; `→` selects inside it |
| `P` | plot the highlighted entry |
| `F3`, `F4` | copy the highlighted entry to the author line (`F4` in parentheses) |
| `Ctrl+C` | copy the highlighted entry in the format chosen in File ▸ Preferences |
| `Ctrl+P`, `F10` | the command palette, the menu bar |

Each command opens a form with its options, and `Enter` runs it with the defaults. What you can
type is described in Help ▸ Input syntax and in [docs/input-syntax.md](docs/input-syntax.md): implicit
multiplication (`2x`), `sin x`, `x²`, `#3` for entry 3, and so on.

The interface is in English or Spanish. It follows the system's language; File ▸ Preferences
chooses one. `Alt` with a menu's underlined letter opens it, so those letters differ between the
two. What you type, function and constant names and the names in the library are the same in both;
errors from the underlying maths library, the command line and the MCP server are in English.

![AkinoCAS in the dark theme, with the help pane](docs/screenshots/dark.png)

## Install

- **Windows 10 and 11 (x64):** run `akinocas-1.5.0-setup.exe`. It installs for your user without
  administrator rights, adds a Start menu entry and opens `.acas` files. The installer is not signed,
  so SmartScreen may ask you to confirm ("More info", then "Run anyway").
- **Linux (x86-64):** make `akinocas-1.5.0-x86_64.AppImage` executable and run it. It needs a
  desktop with Wayland or X11 and a Vulkan or OpenGL driver.

## Build from source

You need [Rust](https://rustup.rs) (`rust-toolchain.toml` pins the version) and
[just](https://github.com/casey/just). On Windows, also the MSVC Build Tools with the "Desktop
development with C++" workload.

```bash
just run     # build and start the app
just ci      # format, lint, tests and licence checks (needs cargo-deny)
just         # list every recipe
```

## Use it from an LLM

`akinocas --mcp` is an [MCP](https://modelcontextprotocol.io) server over stdio, so an assistant
can use AkinoCAS for exact algebra. For Claude Code: `claude mcp add akinocas -- akinocas --mcp`.
[docs/mcp.md](docs/mcp.md) has the tools and the other clients. That interface is frozen for 1.x.

## Where it is going

[ROADMAP.md](ROADMAP.md) lists what is missing, among it 3D plots and plots in the complex plane.

## Licence

AkinoCAS is free software under the [GNU General Public License, version 3 or later](LICENSE). The
bundled fonts are under the SIL Open Font License and the GUST Font License, and the installers
include the licences of every Rust crate the app is built from. The computer algebra itself is done
by [symplex](https://crates.io/crates/symplex).

AkinoCAS is not affiliated with Derive or its makers; it only borrows Derive's way of working.
