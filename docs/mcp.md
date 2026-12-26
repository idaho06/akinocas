# The MCP server

`akinocas --mcp` serves the [Model Context Protocol](https://modelcontextprotocol.io) on stdio, so
an LLM client can use AkinoCAS as a calculator and algebra tool. There is one stateful session per
server process: the tools work on its entries, like the keys of the window do.

With a display, the window opens too and mirrors the session as the tools work. `--mcp --headless`,
or no display, serves without a window. `akinocas --mcp FILE.acas` starts from a session file.

## Interface stability

The interface is frozen for the 1.x releases: no tool, argument, resource or prompt is renamed or
removed, and results keep their shape. A new tool or a new optional argument arrives only in a
minor release. The wording of the descriptions can improve at any time. The test
`the_tool_resource_and_prompt_contract_is_frozen` in `crates/acas-mcp` holds the contract.

## Connecting a client

Any client that launches a stdio server works, with the command `akinocas` and the arguments
`["--mcp"]`:

- **Claude Code:** `claude mcp add akinocas -- akinocas --mcp`
- **VS Code:** in `.vscode/mcp.json`:

  ```json
  {"mcpServers": {"akinocas": {"command": "akinocas", "args": ["--mcp"]}}}
  ```

- **Other clients:** the same `command` and `args` pair in their MCP server configuration.

Clients that install MCP bundles (`.mcpb`) can use the `akinocas-<version>.mcpb` file of a
[release](https://github.com/idaho06/akinocas/releases): it holds the Windows and Linux (x86-64)
executables and needs no separate install. The server is listed in the
[MCP Registry](https://registry.modelcontextprotocol.io) as `io.github.idaho06/akinocas`.

The server sends its usage manual in the `initialize` instructions. They describe comments (a
leading `"` in `append`, and the markup), and when the window is open they also encourage the
client to comment its work, so the person watching can follow the expressions and plots.

## Tools

| Group | Tools |
|---|---|
| Algebra | `simplify`, `expand`, `factor`, `approximate`, `solve`, `solve_general`, `check`, `substitute` |
| Calculus | `derivative`, `integrate`, `limit`, `taylor`, `sum`, `prod` |
| Entries | `append`, `entry`, `entries`, `define`, `steps`, `undo`, `redo`, `reset` |
| Library | `library` |
| Declarations | `declare`, `declare_function`, `declare_vector`, `declare_matrix` |
| Settings | `settings`, `set_setting` |
| Files | `save`, `open` |
| Output | `parse`, `plot`, `screenshot` |

- **`parse`** validates an expression and returns its canonical, LaTeX and MathML forms without
  changing the session.
- **`plot`** draws the `exprs` list into one SVG. `transient` adds the curves without entries;
  `set_view` points the window's plot pane at the same region. An inequality or a list of them is
  one curve: the shaded region where all hold.
- **`solve`** also takes systems of inequalities. `maximize(f, constraints)` and
  `minimize(f, constraints)` are functions, evaluated by `simplify` like any expression.
- **`screenshot`** returns a PNG of the `window`, the `entries` pane or the `plot` pane. Without a
  window only `plot` works: the session's curves, rasterized.
- **`library`** without `topic` lists the ready-made topics, one line each. With a topic's id it
  appends that topic's definitions (see [library-format.md](library-format.md)) as one undo step
  and replies one `#n: signature — meaning` line per definition added. `plot` runs no engine job,
  so `simplify` a library call first.
- **`steps(n)`** shows how entry `#n` was obtained: its `#n` line and a `from: …` line naming the
  tool and the `#k` entries it used, or `from: typed` for a typed entry.

### Conventions

- The engine tools and `plot` take an optional `format`: `"compact"` (the default) replies the
  canonical text, and for `plot` the `curves #n: …` line only; `"text"` adds the LaTeX block, and
  for `plot` the SVG; `"json"` adds a `structuredContent` object next to the compact text:
  `{entry, canonical, latex, mathml, note}` for an engine result, `{curves, exprs, svg}` for `plot`.
- The engine tools and `substitute` take `transient`: no entry is appended, so a scratch question
  leaves the session as it was. An engine tool replies the same text; `substitute` replies the
  result's canonical text instead of the new entry's `#n` line.
- An engine tool replies only the canonical text of its result, without the entry's number: read it
  with `entries`, or ask for `"json"`, whose `entry` field names the first entry of the result (a
  reply with several results lands them as consecutive entries). `substitute` evaluates
  nothing and, like `append`, replies with the new `#n` line.
- An argument that holds an expression (`expr`, `lower`, `upper`, `at`, `t_min`, …) accepts a JSON
  number as well as a string.
- A trailing `=` (`38*42=`, a guess to check) works in `append` only.
- A leading `"` in `append` makes a comment instead of an expression (`"see #1`); `entry` and
  `entries` show its links as the current `#n`.

## Resources and prompt

- `acas://syntax`: the input syntax.
- `acas://entries`: the session's entries as a JSON array of `#n` lines. `resources/subscribe` to it
  sends `notifications/resources/updated` on every change, including typing in the mirrored
  window.
- The `start_session` prompt starts a working session.
