# ADR 0065 — Session precision (digits and modes) and radix, in the window and over MCP

- **Status:** **Decided** (owner, 2026-12-17: the plan of Phase 24 — digits and the precision modes, radix output first and input second, window and MCP). **Amends** [ADR 0044](0044-word-input-mode-and-session-options.md) (modes added, tool names as built, digits resolution) and **supersedes** [ADR 0045](0045-radix-options.md) (radix, now decided with Derive's behaviour).
- **Date:** 2026-12-17
- **Source:** *Exploring Derive* ch1 P23, ch1–2 and ch4 (`Options Precision`, `Options Radix`); Derive 3.14 checks 149–154 in [research/derive-reference.md](../research/derive-reference.md); [research/exploring-derive-gap-report.md](../research/exploring-derive-gap-report.md) (P11.10).

## Context

The book changes `Options Precision` all the time: the digits (6 → 33 → 80 → 12, "don't forget to change it back to 6"), and the mode (Exact, Approximate, Mixed) for factoring `x^2-5x+7`. `Options Radix` is used once (P23: output base 2 of `32` and the factors of `x^4-1`).
AkinoCAS has a per-call `digits` argument (MCP 10, window form 6) and no precision mode and no radix, so ch1 #23 and the ch4 exercises cannot be followed.
The MCP already has the `settings` and `set_setting` tools; ADR 0044 named them `get_options`/`set_option`, which were never built.

## Decision

1. **Four session settings** in `acas_session::SessionSettings`:
   - `precision`: `exact` (default), `mixed`, `approximate`;
   - `digits`: an optional integer 1–100; absent means the surface's own default (the window's preference, 6; the MCP, 10), so no existing result changes;
   - `radix_in`, `radix_out`: integers 2–36, default 10.
   A change is one undo step (`Session::set_settings`), is saved in the `.acas` file only when it differs from the default (`FORMAT_VERSION` stays 1; older files read as the defaults), and is recorded in each command entry's provenance like the other settings.
   Preferences keep their own `approximate_digits` as the window's default and gain nothing.
2. **Digits resolution:** an explicit `digits` argument wins, then the session `digits`, then the surface default. The window's Approximate form starts at the session value. The engine only ever sees one number.
3. **Precision modes** (checks 149–151) apply to the results of Simplify, Expand, Factor and Solve, as a pass over the exact result:
   - Approximate replaces every numeric subterm that is not an integer by its decimal value at `digits` significant digits;
   - Mixed does the same except that an exact rational stays (`x/3 + sqrt(2)` → `x/3 + 1.41421`);
   - integers stay exact in both; the `approximate` command itself ignores the mode and always approximates;
   - under Approximate the evaluation of `iterates` compares terms at the working precision, so it stops on a repeated value as Derive's does.
   The engine request carries `precision` and `precision_digits` (`EvalSettings`, serde defaults so older request text reads).
4. **Radix output is a display option.** Canonical text, `.acas` files, `copy as text`, the plot legends and the `print_canonical` replies stay base 10 and keep round-tripping (Derive also saves decimal). The typeset forms follow `radix_out`: the entries pane, `copy as LaTeX`, `copy as MathML`, the LaTeX export, and the MCP LaTeX and MathML.
   - Every integer prints in the base, including exponents and the numerator and denominator of a fraction (check 152): `x^4-1` factors as `(x+1)(x-1)(x^10+1)` in base 2.
   - Digits above 9 are upper-case letters `A`–`Z`, and a number whose first digit is a letter gets a leading `0` (`255` → `0FF`, check 153), so every printed number reads back under the input rule of item 5.
   - A decimal prints in the base with `digits` significant digits counted in that base (check 152: `sqrt(2)` approximated in base 2 is `1.01101`). So that the printer has enough digits, `approximate` works at `ceil(digits·log10(radix_out)) + 1` decimal digits when `radix_out` is not 10.
   - The entries pane shows every entry in the current base; Derive keeps the base in which an old entry was shown. A deliberate difference, because the display here is a function of the tree and the setting.
5. **Radix input** (the last stage of the phase) follows check 154: with `radix_in = b`, a token that starts with a digit that is valid in `b` is a number and continues over the characters that are digits in `b` (letters in either case) and one `.` for a fraction; a token that starts with a letter is a name (`ff` stays `f·f`, `0ff` is 255, `1a` is 26).
   - A decimal digit the base does not have is the lex error `InvalidDigit` (`12` in base 2; Derive: syntax error); a letter that is not a digit of the base ends the number, so `1g` in hex is `1·g` (check 154).
   - Exponent notation (`2e3`) is read only in base 10; in the other bases `e` follows the digit rule.
   - A fraction is a decimal when its value is a finite decimal (`10.8` in hex is `16.5`), else the exact quotient of two integers.
   - So that a number may be followed by a name, in a base of 11 or more a number glued to letters that are digits is one number (`2a` in hex is 42, not 2·a).
   - The canonical parse (`.acas` files, `parse_canonical`) is always base 10, and `entry.reevaluate` reads typed text with the current radix, the contract it already has for character and word mode.
6. **MCP:** no new tool. `set_setting` accepts `precision` (`exact|mixed|approximate`), `digits` (`1`–`100` or `default`), `radix_in` and `radix_out` (`2`–`36`); `settings` lists them (`digits = default` when unset) and says when typed numbers are read in another base.
   `approximate`'s `digits` is optional over the session value. With `radix_out` not 10, an engine or entry reply keeps the base-10 canonical text and adds a line `base 2: <text>`; the `json` format gains a `radix` object.
7. **Window:** Session ▸ Precision… (`session.precision`: Mode Exact/Mixed/Approximate, Digits) and Session ▸ Radix… (`session.radix`: Input base, Output base, integers 2–36), two App forms like the Declare and Preferences forms; submit is one undo step and says what changed on the status line.
   The status bar shows `Approx 6`, `Mixed 6` or `base 2` only while the setting is not the default. No default key chord (`O` belongs to Plot options); the commands are in the menu and the palette, and key overrides apply.
8. **Not copied from Derive:** the settings as assignment entries in the worksheet (`PrecisionDigits := 10`; settings stay off the worksheet, [document model](../document-model.md)); Derive's separate `Notation` and its digits; the base an old entry was displayed in (item 4); a base per entry.

## Consequences

- A user who sets Mixed or Approximate sees decimals where Exact would give exact values. Setting Exact and running Reevaluate recovers the exact value; the mode is shown in the status bar.
- With `radix_in` different from `radix_out`, what the screen shows reads back wrongly; Derive does the same. The status bar shows both bases and `copy as text` stays base 10.
- MCP agents keep a base-10 canonical reply to feed back. An agent that sets `radix_in` changes what its own typed numbers mean; the `settings` reply says so.

## Tests

`acas-session`: round trip, absence of defaults in the file, an old file; `acas-symplex`: the golden rows of checks 149–151 in each mode; `acas-expr`: radix round trips against `BigInt::to_str_radix` for 2, 8, 16, 36 and the printed forms of checks 152–153, the lexer rules of check 154, canonical text unchanged;
`acas-commands` and `acas-mcp`: forms, `set_setting` and `settings` with good and bad values, undo, digits resolution, the `base N:` line; `just mcp-smoke`; a replay scenario for the book's P23.
