# ADR 0019 — Transformation choices are command options, not global settings

- **Status:** Decided (the owner chose "Options per command", 2026-12-02). The option lists below
  were **Proposed**; Factor and Branch were decided on 2026-12-03, and the Expand and Simplify
  layout on 2026-12-04 (ADR 0024).
- **Date:** 2026-12-02
- **Background:** [research/derive-reference.md](../research/derive-reference.md) §5 and D10–D12.

## Context

Derive controlled transformation direction with global, sticky settings:

- Trigonometry Expand / Collect;
- Branch Real;
- Factor amount, Precision and digits.

Each setting change was recorded as an entry in the worksheet. Users (and the book, repeatedly)
then had to remember to "reset precision to 6" or "return trig to Auto". The owner also remembers
Derive's configuration as disliked.

## Decision

1. **Direction and level choices are fields in the command's form**, each with a default:
   - Factor: level (P: rational / radical / complex);
   - Expand: what to expand (P: all / trig / log / exp);
   - Simplify: trig form (P: auto / expand / collect);
   - Approximate: digits;
   - Solve and roots: branch (P: principal / real).

   Enter accepts the defaults, so the one-key flow stays the same.
2. **Only a few session settings remain:** input mode, implicit-multiplication precedence, domain
   (real / complex) and angle unit. Variable declarations (assumptions) stay as they are now. The
   `digits` session setting is **removed**; the default number of digits is a preference.
3. **Provenance records the options used** for every result (it already records the command
   arguments), so a document still shows how each result was produced.
4. A user who wants different defaults changes them in Preferences. Changing a preference never
   changes existing entries (snapshot principle, ADR 0007).

## Amendments

- **2026-12-03 (gate G0, ADR 0021):** Approximate's default is **6** significant digits, as in
  Derive (was proposed as 10).

- **2026-12-03 (owner, after spike S6; general rule ADR 0020: mimic Derive).**
  - **Factor amounts** are Derive's five: Trivial, Squarefree, Rational, raDical, Complex. The
    default is **Rational**. Decided. symplex backs Trivial (`factor_terms`), Squarefree
    (`sqf_list`) and Rational (`factor`). raDical and Complex need the adapter to find the
    extension (`factor_extension` with `√2`, `i·√2`, …), which is Phase 4 work. They are not
    dropped (ADR 0020 item 4).
  - **Branch** values are Derive's Principal, Real and Any. The default is **Principal**, as in
    Derive. Decided. A real Derive screenshot shows `(-8)^(1/3)` → `1 + √3·î`, and `x^3 = −8`
    solving to `−2, 1 ± √3·î`. symplex gives the exact principal value through
    `expand_complex()`, since `simplify()` leaves `cbrt(-8)`. It gives Real through `real_root`,
    `real_roots` or solving with a real symbol. Any is Unverified.

- **2026-12-04 (owner, Phase 4 mini-gate, [ADR 0024](0024-phase-4-engine-decisions.md)).**
  - Option layout as in Derive:
    - Expand asks for variables only (Enter = all), and a rational expression gives partial
      fractions;
    - Simplify has Trigonometry (Auto / Collect / Expand), Logarithm (Auto / Collect / Expand)
      and Branch (Principal / Real / Any), defaults Auto, Auto and Principal.

    Decision item 1's "Expand: what" and "Simplify: trig form" lists are replaced by this.
  - Factor raDical and Complex find their extension from the roots of each irreducible factor,
    after a probe (P4.13).
  - Branch Any waits for the owner's Derive check (derive-reference §2b).

- **2026-12-04 (owner's Derive check 4, derive-reference §2b).**
  - Branch changes Simplify only.
  - soLve gives every root, complex ones included, under every branch, so Solve has no branch
    option. This replaces Decision item 1's "Solve and roots: branch".
  - Any gives the real root and `√(x²)` → `x` (P4.19).

## Consequences

- No "settings as entries" in the document.
- `document-model.md` §3 loses `digits`. The forms in `interaction.md` §5 gain option fields.
- The engine adapter must map each option to a symplex call. An unsupported option is not offered.
  Spike S6 (2026-12-03, [research/spike-s6-relations.md](../research/spike-s6-relations.md) §4)
  found:
  - supported: Expand all / trig / log (log only with positive symbols, or forced); Simplify trig
    form auto / expand / collect; Approximate digits; branch principal / real (Solve and odd roots);
  - **not yet**: Factor levels radical and complex: symplex factors over an extension only when
    the adapter names it (`sqrt 2`, `i·sqrt 2`). Until Phase 4 probes an adapter that finds it from
    the roots, Factor offers **rational** only (P).
