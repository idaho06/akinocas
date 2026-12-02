# ADR 0013 — Step-by-step explanations: deferred

- **Status:** Decided (option b: "nice to have later")
- **Date:** 2026-12-02

## Context

symrust offered narrated solutions; symplex (as far as inspected) does not.

## Decision

Not in v1. Entries record provenance (ADR 0007), which gives a coarse "how was this obtained" trail
for free. Possible later routes: our own explanation layer for the most common operations
(derivative rules, polynomial factoring), or a second engine used only for explanations.
