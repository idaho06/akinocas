# ADR 0018 — Guess and check: `expr =`, a Check command and equation arithmetic in v1

- **Status:** Decided (scope: the owner chose "Guess & check" for v1 on 2026-12-02; the details
  below were accepted at gate G0, 2026-12-03, ADR 0021, Check key `K`); engine support was **checked by spike S6** (2026-12-03, passed:
  [research/spike-s6-relations.md](../research/spike-s6-relations.md)).
- **Date:** 2026-12-02
- **Amends:** [ADR 0012](0012-v1-scope.md) (v1 scope)
- **Background:** [research/derive-reference.md](../research/derive-reference.md) §9 items 2–6 and
  D4–D6.

## Context

In *Exploring Derive*, the central teaching move is to **record a guess and let the system check it,
without judging the user**:

- the learner types `38·42 = 1596`, and Simplify shows `1596 = 1596`;
- a guess substituted into an equation shows `175 = 615`, so the next guess should be bigger or
  smaller;
- an equation is solved by hand by doing the same thing to both sides.

Derive supported this through three features: `expr =` display, Simplify on a relation (each side
separately), and equation arithmetic (`#3 - 6`, `ln(#3)`). The owner wants this feeling in v1. Other
Derive teaching features (lists and tables, Build-style step tools, plot extras) were **not** chosen
for v1 and stay as later ideas.

## Decision

Add to v1:

1. **`expr =` on the author line.** When the input ends in `=` with nothing on the right, the entry
   is stored as the equation `expr = value`, where `value` is the simplified `expr`. The provenance
   records the simplification. (P)
2. **Simplify on a relation simplifies each side separately**; it never moves terms across, so
   `38·42 = 1596` becomes `1596 = 1596`. (Decided by the owner on 2026-12-03, after S6.)
3. **A Check command** (`algebra.check`, proposed key `K`). On a relation it appends a verdict entry
   and leaves the user's entry untouched. (P) The verdicts:
   - **true**: the difference of the sides simplifies to 0 (for free variables: "true for all
     values");
   - **false**: the difference simplifies to a non-zero constant, and the entry shows both
     simplified sides;
   - **unknown**: anything else, together with the reason, for example "depends on x" or "could not
     decide".

   The engine never claims *true* or *false* without proof; that is the "honest results" principle.
4. **Equation arithmetic.** Arithmetic with a relation operand applies to both sides:
   - `eq ± expr`, `eq · expr`, `eq / expr`, `expr / eq` and `eq ^ expr`;
   - `eq ± eq` side by side;
   - `f(eq)` for a one-argument function f.

   The rewrite is a purely syntactic AST transform in `acas-expr`, applied when the input is
   accepted, and the preview shows the result. Inequalities in v1 (P):
   - `±` with any expression is allowed;
   - multiplying or dividing by a positive **number** keeps the sign, and by a negative **number**
     flips it;
   - multiplying or dividing by anything else is an error: "sign of k unknown".

5. **Substitute does not simplify its result** (Decided by the owner on 2026-12-02, README Q24),
   as in Derive, so "substitute the guess, then look" works: `Sub(#1)` shows the substituted
   expression and `S` simplifies it. `Ctrl+Enter` in the form substitutes and simplifies at once.
   The substitution is a **tree substitution in `acas-expr`** (simultaneous, all free occurrences;
   on a selection, every structurally equal subtree), because symplex evaluates eagerly on the way
   in (spike S1 §2).

## Amendments

- **2026-12-02 (owner).** Items 1 and 4 confirmed as written in input-syntax.md R1–R4. R1 is
  returned by a separate `parse_input` as `Input::Guess(expr)`, not as a placeholder node; the
  session computes the right side. Decided.

- **2026-12-03 (owner, after spike S6).**
  - Item 2 is Decided. The adapter splits the relation in our AST, simplifies each side and
    rebuilds it with the typed relation.
  - Item 3 follows Derive's style (ADR 0020). Check appends an ordinary entry:
    - `true` when `Ex::equals` or `Equation::is_identity` proves the sides equal;
    - `false` when `equals` proves them different;
    - otherwise the relation echoed unchanged, as Derive echoes what it cannot transform.

    The reason ("depends on x" when `is_identity` finds a failing value, otherwise "could not
    decide") shows in the status line, not in the document. The verdict list in item 3 above is
    replaced by this. Decided.

## Consequences

- Parser: relations may appear as operands of arithmetic and of one-argument functions. Rule set:
  input-syntax.md R1–R4.
- Engine: needs a reliable zero test and per-side simplification of relations. Spike **S6**
  (2026-12-03) found both in symplex 0.60.1, with one workaround (P):
  - symplex decides a whole relation (`38*42 = 1596` → `True`), so `acas-symplex` splits the
    relation in our AST, simplifies each side and rebuilds it with the typed head;
  - Check uses `Ex::equals` and `Equation::is_identity` (both three-valued): true / false /
    "depends on x" / "could not decide". 37 test pairs, no unsound answer.
- Documents: the new entries are ordinary equations and expressions; the `check` provenance is a
  command id. No schema change.
