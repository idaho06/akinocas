# ADR 0008 — Input: one-line author line, input modes, implicit multiplication

- **Status:** Decided (items 1–6 and 8; item 7 replaced by an amendment)
- **Date:** 2026-12-02
- **Specification:** [`input-syntax.md`](../input-syntax.md)

## Decision

1. Input is typed in a **one-line author line** with a **live 2D preview**. (Direct editing in the 2D
   display is out of scope.)
2. **Input mode**, per session, imitating Derive's option as the owner remembers it:
   - **Character mode (default):** every letter is a variable: `2xy` = 2·x·y. Known multi-letter names
     (built-in functions, constants, Greek letter names, user-defined names) are matched first,
     longest match wins.
   - **Word mode (opt-in per session):** names are words: `2xy` = 2·(variable `xy`).
3. **Multiplication synonyms:** `*`, `·` and space (juxtaposition) all mean multiplication.
4. **Implicit multiplication precedence** is a setting:
   - **Normal (default):** implicit multiplication binds exactly like `*`: `1/2x` = (1/2)·x.
   - **Tight:** implicit multiplication (juxtaposition, **with or without a space** — option (a))
     binds more strongly than `*` and `/`: `1/2x` = `1/2 x` = 1/(2x), while `1/2*x` = (1/2)·x.
     In tight mode the space is therefore no longer an exact synonym of `*` (accepted trade-off).
   - Default in preferences; each session can override; stored in the session file.
Items 1–4 were confirmed by the owner. Items 5–8 were presented by Claude in the same discussion
and not objected to; the owner confirmed items 5, 6 and 8 on 2026-12-02 (see Amendments).

5. Input is **canonicalized on Enter**: the stored text is unambiguous (explicit `*`, word-style
   names, explicit function application), so later changes of mode, precedence or definitions never
   change the meaning of existing entries.
6. The parser takes a **parse context** (input mode, precedence setting, known function names from the
   session's definitions) — function call vs multiplication (`f(x+1)`) depends on whether `f` is a
   defined function.
7. ~~Built-in functions require parentheses~~ **Superseded on 2026-12-02** (see Amendments).
8. In both precedence settings: `^` binds tightest (right-associative), and prefix minus applies after
   powers: `-x^2` = −(x²).

## Amendments

- **2026-12-02 (owner).** Item 7 is replaced: a function name followed by **one simple argument**
  (a number literal or a name) is applied without parentheses, as in Derive: `sin x` =
  `sin(x)`. An ambiguous continuation such as `sin 2x` is an error with a hint. Rules:
  input-syntax.md F2, F2a. Decided.
- **2026-12-02 (owner).** `e` is always Euler's number; `i` is the imaginary unit only in the
  complex domain (input-syntax.md N5, Q3). Decided.
- **2026-12-02 (owner).** Items 5, 6 and 8 confirmed as written, together with the detailed rules
  they imply (input-syntax.md C1–C4, F1, P1–P3, §6 precedence levels). Also decided: `2e3` is
  scientific notation (L2, Q1) and character-mode `x2` is `x·2` (N4, Q2). Decided.

## Consequences

- The live preview is the safety net for every ambiguity.
- The parser lives in `acas-expr` but is fed a context from `acas-session`.
