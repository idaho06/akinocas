# ADR 0020 — Derive's behaviour is the default

- **Status:** Decided (owner, 2026-12-03)
- **Date:** 2026-12-03
- **Amends:** [vision.md](../vision.md) §2 ("Derive is used only as inspiration")

## Context

Many small choices are open: what a command returns, which option is the default, and how an
undecided result looks. Until now, Derive was only an inspiration, so each choice was argued afresh.
While reviewing spike S6, the owner set a general rule for these choices.

## Decision

1. **Mimic Derive's behaviour as much as possible.** When a choice is open, do what Derive did:
   - results and their exact form (for example, `(-8)^(1/3)` simplifies to `1 + √3·î`);
   - option values and their defaults;
   - echo: what is left unchanged when Derive could not or would not transform it;
   - the one-key flow.

   Before proposing something else, check [research/derive-reference.md](../research/derive-reference.md),
   or ask the owner (screenshots of a real Derive are the best evidence).
2. **Earlier deliberate departures stand.** Each is its own Decided ADR or doc:
   - command options instead of global settings (ADR 0019);
   - LaTeX-quality rendering and ordinary menus (vision);
   - additions Derive lacked, such as Check (ADR 0018).

   Within an addition, follow Derive's style (Check returns `true`, `false` or the echoed relation).
3. **Compatibility is still not required**: files, key bindings and syntax may differ (vision §2).
4. Where symplex cannot do what Derive did, record the gap as **Unverified** or as Phase 4 work. Do
   not quietly drop the Derive feature.

## Consequences

- Proposals in the docs cite the Derive behaviour they follow, or say why they depart from it.
- Open defaults that were argued on other grounds should be checked against Derive at gate G0.
  First case: README question 1's "domain real". Settled by the owner on 2026-12-03: variables stay
  real by default, but results are not restricted to it, so `x^3 = −8` solves to all three roots,
  as in Derive (interaction.md §7).
