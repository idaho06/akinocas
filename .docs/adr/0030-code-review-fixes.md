# ADR 0030 — Code-review fixes before Phase 9

- **Status:** Decided (owner, 2026-12-07). Done 2026-12-07 (implementation-plan "Code-review fixes"). Items 1–5 come from the owner's answers when the fix
  round was planned. Items 6–10 are Claude's proposals, accepted with the plan; each is confirmed
  again in its step's test commit. The step details in implementation-plan "Code-review fixes"
  are Proposed.
- **Date:** 2026-12-07
- **Amends:**
  - [input-syntax.md](../input-syntax.md) (the lexer refuses a huge exponent and a long name);
  - [interaction.md](../interaction.md) §2 (commands are gated by mode in `update()`) and §4
    (`F10` opens the menu bar through the key map);
  - [ADR 0017](0017-egui-version-and-keyboard.md) (our menu layer no longer handles `F10`; `Alt` alone and
    `Alt+letter` stay in it);
  - [document-model.md](../document-model.md) (an entry id bound when a file is loaded; an
    unusable plot view is reset).
- **Background:** [code_review20261207.md](../code_review20261207.md),
  [ADR 0026](0026-phase-5-commands-and-keys.md), [ADR 0027](0027-phase-6-app-ux.md) §8,
  [ADR 0028](0028-phase-7-plotting.md), [ADR 0029](0029-phase-8-persistence.md).

## Context

Vibe reviewed the workspace at `c7a00cf`, after milestone M2. Claude checked every finding against
the code:

- **Most findings hold.** Several inputs can freeze the app or abort it:
  - a typed `1e-2147483648`;
  - a name with 10⁵ underscores;
  - `simplify 1e2147483647`;
  - a derivative of order 4·10⁹;
  - an SVG export of the x-range [1e16, 1e16+2];
  - a crafted entry id in a `.acas` file.

  Other findings give wrong behaviour in specific conditions.
- **One finding is refuted:** provenance ids are counted by `entry_max_id`.
- **Some findings are worse than the review says:**
  - `factor((x+1)^30, x)` builds about 2³⁰ nodes when it orders the factors;
  - the factor-order keys lose a sign;
  - a function call inside a binder expands the bound variable;
  - a second file dialog request leaves a stale save continuation that can quit the app or wipe
    the session.

## Decision

1. **Commands are gated by mode in `update()`.**
   - `run_id` refuses a command whose registered modes do not include the current mode.
   - In Select mode, a Home command first leaves Select and then runs, as interaction.md §2
     says: "any command → back to Home".
   - The palette lists the commands that can run in its return mode, and the menus grey the
     others.
2. **These commands also work in Plot mode:**
   - File: New, Open, Open recent, Save, Save as, the exports, Preferences, Reset preferences;
   - View;
   - Copy session as text and Copy plot as image.

   The math, author, entry and Select commands stay in Home and Select.
3. **Caps.**
   - The lexer refuses a number with `|exp10| > 100 000`.
   - The lexer refuses a name longer than 255 characters, which bounds the subscript depth.
   - The engine refuses a derivative order above 1000.
   - Session files go through the same lexer, so these caps hold for them too.
4. **Architecture items in this round:**
   - the crate table in architecture.md is corrected;
   - `F10` opens the menu bar through the key map, so `keymap.toml` can rebind it;
   - `acas-expr` owns the value of a `Decimal`. The engine and the plot evaluator use its
     helpers;
   - the app's status messages and author-line edits go through `update()` as actions. The
     author line's text field dispatches an edit action, as the palette's field does.
5. **A file whose plot view is not usable** loads with the default view, and the status line says
   so. A view is not usable when a bound is not finite, `min ≥ max`, or the span is too narrow
   to draw.
6. **Entry ids above 2⁵³ are refused** when a file is loaded (P), so the id counter cannot
   overflow.
7. **The factor-order keys are computed in linear time (P).** A factor `base^k` is sorted by
   total degree, then the base's degree, then the base's next coefficient. That is Derive's
   order (derive-reference check 43). The keys come from the base alone, so no power is
   expanded and the 64 limit on powers is no longer needed.
8. **The engine checks a result's depth before printing it (P),** so a very deep result is
   refused as too large instead of overflowing the worker's stack.
9. **Only one file dialog at a time (P).** `update()` refuses a second request while a dialog
   is open, and the waiting save continuation stays untouched.
10. **Defined names follow Derive (derive-reference checks 39–41; owner, 2026-12-07).**
    - A binder's own variable stays symbolic, also when a defined value or a function body
      reaches it.
    - A free name in a function body is captured by an enclosing binder (dynamic scope, as in
      Derive).
    - After the operation, the engine expands the result with the definitions again: with
      `x:=3`, `INT(x,x)` gives `9/2`, as in Derive.

These LOW findings are not fixed in this round and are recorded as follow-ups:
- the stale default of `restrict()`;
- the length of the `solve` tuple;
- `write_atomic`'s temporary file and directory sync.

The god files and the public-API discipline are also left for later.

## Amendments

- **2026-12-07 (while the fixes were made):**
  - **The factor-order key (§7)** is taken from the base of a power. Derive check 43 showed
    that a power sorts by its total degree, then by its base's degree, then by its base's next
    coefficient. Expanding the power would have given the wrong order.
  - **Approximate** reports a result whose power of ten is past the cap as too large, not as an
    internal error.
  - **A view change in Plot mode** (pan, wheel zoom, the zoom keys, centre, the options form)
    is stored only when the view stays usable. The span must also be at least 1e-12 in
    absolute terms, so a zoom around 0 cannot collapse the view.
  - **A click on the menu bar** is `Action::OpenMenu`, which is not gated (§1).
  - **Insert entry** runs in Home and Select too, so `F3`/`F4` work there.
  - **A math command run while a form is open** is refused.
  - **A hidden-pane screenshot** is dropped: Copy plot says so, and Export plot fails.

## Consequences

- `acas-expr` gains:
  - `Decimal::MAX_EXP10`, `Decimal::value`, `Decimal::to_f64` and `Expr::depth`;
  - the name-length cap and two `LexErrorKind` variants.

  Its LaTeX and MathML printers no longer recurse once per `_`.
- `acas-symplex` refuses decimals past the cap and derivative orders above 1000. The
  factor-order keys no longer expand powers.
- `acas-plot`:
  - the SVG ticks always end;
  - a second pole in one seed interval is cut;
  - the evaluator uses `Decimal::to_f64`.
- `acas-session` refuses oversized ids and gains `PlotView::is_usable`.
- `acas-engine` fixes the expansion of bound variables and checks the result depth before
  printing.
- `acas-commands`:
  - gains mode gating, plot-view and pane guards, the single-dialog rule, `Action::Notice` and
    `Action::AuthorEdit`;
  - Delete leaves Select.
- `acas-app`:
  - resets the key prefix when the mode changes outside the key machine;
  - re-measures rows after a font switch;
  - drops a screenshot when the pane is hidden;
  - no longer hard-codes `F10`;
  - routes its own state changes through actions.
