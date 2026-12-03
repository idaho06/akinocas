# ADR 0019 — Transformation choices are command options, not global settings

- **Status:** Decided (the owner chose "Options per command", 2026-12-02). The option lists below
  are **Proposed**.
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
