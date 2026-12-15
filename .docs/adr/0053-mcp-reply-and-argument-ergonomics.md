# ADR 0053 — MCP: compact replies by default, numbers as expressions, descriptive errors, `transient` calls, a sign after a sign

- **Status:** Decided (owner, 2026-12-15: the compact default, the append-only trailing `=` and the `transient` flag were chosen from the
  options below; the rest follows from the walkthrough findings). Amends the reply shape of
  [ADR 0038](0038-mcp-server-and-eval.md) and [ADR 0039](0039-mcp-llm-ergonomics.md).
- **Date:** 2026-12-15
- **Implementation:** done 2026-12-15 (plan P11.17): `just ci`, `just doc` and `just mcp-smoke` are green and a headless replay of the failing walkthrough calls shows the new replies and errors. The reply of the windowed server is the same code (`engine_reply`, `plot_reply`).

## Context

A walkthrough of *Exploring Derive* through `akinocas --mcp` (about 450 calls, [research/book-walkthrough-gaps.md](../research/book-walkthrough-gaps.md))
found these problems, each verified in the code:

1. `plot` always returns the whole SVG (about 48 KB for five curves).
2. Every engine reply is two text blocks, the canonical text and the same results as LaTeX.
3. `t_min: 4` is rejected (`expected a string`) while `xmin: -5` is a number: input-syntax arguments are strings, view bounds are numbers.
4. `simplify "38*42="` is a parse error; the trailing `=` (an Author guess) is handled by `append` only.
5. Parse errors read `unexpected token at bytes 14..15`: the error's own hint and the offending text are dropped; `declare_function`
   with the parameter `i` says "distinct variable names as parameters" for three different reasons.
6. Every engine call appends an entry, so a one-off question leaves a trace and a `declare` leaks into later results.
7. `substitute` prints `--5` and `x + -547/39`: the printers write a sign straight after another sign. The trees are the parser's own (`Neg[Neg[5]]`, `Div[Neg[547], 39]`), so the text was valid and read back as the same tree, but ugly.

## Decision

1. **Replies are compact by default.** `format` is `compact` (the default), `text` or `json`. Compact: an engine tool replies one block, the
   canonical text; `plot` replies the `curves #n: …` line only (the curves are still drawn in a mirrored window). `text` is the former default
   (canonical block plus LaTeX block; `plot` with the SVG). `json` is unchanged: its `structuredContent` still holds the LaTeX and the SVG,
   and its text blocks follow compact. `parse` states its forms in its name and keeps its three blocks.
2. **An input-syntax argument accepts a JSON number** as well as a string (`lower`, `upper`, `at`, `t_min`, `t_max`, `expr`, `exprs`,
   `pairs`, `lhs`, `rhs`, `body`, `values`, `rows`). Names (`var`, `name`, `vars`) stay strings.
3. **The trailing `=` stays an `append` feature.** The MCP instructions and the `simplify` and `append` descriptions say so, and a parse error
   of a text ending in `=` points at `append`.
4. **A parse error says what and where:** the kind, the byte range, the offending text, the error's hint, and a pointer when the input is
   a command written as a function (`solve(…)`, `factor(…)`, `expand(…)`, `simplify(…)`, `approximate(…)`) to the tool of that name.
   The declare tools name the rejected text and the reason (reserved constant, built-in function, repeated, not a name).
5. **Engine tools and `substitute` take `transient`** (default false): the call replies as usual and appends no entry (`entry` is null in
   the JSON). `declare`, `define` and `append` stay deliberate session steps. A per-call `assume` was considered and left out.
6. **A sign never follows a sign:** the printers (canonical text, LaTeX, MathML) parenthesise a minus operand that starts with a minus (`-(-5)`) and a
   later sum term that starts with a minus (`x + (-547/39)`, `x + (-2*y)`), and print a negative numeric literal handed over by the engine like the negation
   it stands for (`x - 3`, `2*(-3)`, `(-2)^2`). Parentheses are transparent to the parser, so a tree the parser produced still reads back as itself.

## Consequences

- Clients that read the second block of a reply must pass `format: "text"`; the tests, the README and the instructions that expected it are updated.
- Two `acas-expr` pins of the old text changed (`a + -2*x` is `a + (-2*x)`, `a - -b` is `a - (-b)`, and the matching MathML snapshot); no other golden in the workspace did.
- The hint about `solve(…)` goes away when expression functions arrive (gap-report item 4).
