# AkinoCAS — The library and its format

## 1. What the library is

- The **library** is a set of ready-made definitions by topic. The Library menu lists the topics
  by area; choosing one appends its entries to the **current session**: a header comment with the
  topic's title, then its comments and definitions in order. Help ▸ Library lists every
  definition with its meaning and an example, and the MCP tool `library` loads a topic too.
- The entries are ordinary authored entries, with no input text. A saved session does not depend
  on the library, and the user deletes the entries they do not want.
- A window in another language translates the titles, descriptions, comments and `doc` sentences
  (`locales/<lang>/library.ftl` in `acas-i18n`, keyed by the English); names, expressions and
  examples stay. The MCP tool loads the English.
- One load is one undo step. A definition the session already holds is skipped. A name that the
  session defines or declares differently adds nothing, and the message names the entry.
- The entries are canonical text, so the input mode, the input base and the names already defined
  do not change what is loaded.

## 2. Embedding

- Topic sources are versioned TOML files in `crates/acas-commands/library/`, **one file per topic,
  named `<id>.toml`**, embedded with `include_str!` in `crates/acas-commands/src/library.rs`. The
  compiled application reads no library file at run time.
- Every file in the directory is embedded, and a test compares the directory with the catalog.
  The menu's rows are written in `crates/acas-commands/src/menu.rs`, and a test keeps them equal
  to the catalog.

## 3. The format

```toml
[library]
format = 1                      # the only version the decoder reads
id = "triangles"                # the file name
area = "Geometry"               # the submenu
title = "Triangles"
description = "…"               # one line

[[library.entries]]
comment = "The sides are …"     # a comment, without its leading "

[[library.entries]]
entry = "heron(a, b, c) := …"   # canonical text: a definition or a declaration
doc = "The area of a triangle from its three sides."
example = "heron(3, 4, 5)"      # required for a function; typed text
approximate = true              # optional: run Approximate instead of Simplify
expected = "6"                  # canonical text; decimals have 6 digits
degree_example = "…"            # optional: simplified in degree mode
degree_expected = "…"
plot = "…"                      # optional: must plot, after Simplify if needed
```

## 4. Rules

The decoder refuses a topic that breaks one of these:

- An item has either `comment` or `entry` with `doc`. A function needs an `example`; a constant
  or a declaration does not. `example` and `expected` come together, as do the degree pair.
- `entry` equals its own canonical text and is a `:=` definition or a `:∈` declaration.
- A variable bound inside a definition is a parameter or ends in `_`. With an ordinary name the
  answer can be silently wrong for an argument of the same name.
- A definition has no free names apart from its parameters, constants (arbitrary ones such as
  `@1` included) and names of the same topic, and it calls only functions of the same topic.
- A defined name has at least three letters or contains `_`, and has at most one `_`, so character
  mode never takes a letter away from the student. Declared names are exempt.
- A name is defined once in a topic. Two topics that share a name share its definition.
- Ids are unique, and titles are unique within an area.

Tests run every `example`, `degree_example` and `plot` on the engine, and every example also has
to answer under Approximate.

## 5. Conventions for authors

- Put a value in for a variable with `iterate(u, x, a, 1)`, not `lim(u, x, a)`: a limit can give a
  piecewise result and cannot be approximated inside a sum.
- Add up a list with `v . vector(1, k_, 1, dimension(v))`; `sum(element(v, k_), …)` does not
  evaluate.
- An angle that a formula makes itself carries its unit (`180*deg/n`, `omega*t*rad`), so that both
  angle units work.
- Write constants as `5.670*10^-8`, not `5.670e-8`, which is shown with all its zeros.
- A definition cannot call itself.
