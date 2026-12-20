# AkinoCAS — Demo capability gaps

What the demo format cannot represent yet, found while authoring the bundled demos. Each entry
names the missing capability and the demo idea it blocks; the format itself is described in
[demo-format.md](demo-format.md).

## Steps act on their own input

A step appends its `input` and runs its `action` on that new entry; it cannot run a command on
an earlier step's result entry. The build-then-evaluate flow — a menu command appends an
unevaluated form such as `diff(x^3, x)` and Simplify evaluates it later — therefore appears in
the bundled demos as a typed form plus Simplify rather than as two steps. A future step kind
that targets the highlighted entry would show the flow as the menu commands build it.

## App commands are not demo actions

A step's action is `append` or a math command; App commands are rejected at decode. A plotting
demo, a tour of the declare forms, or a demo that switches the angle unit to degrees cannot be
written yet — no step changes session settings or opens a form. The `deg` and `rad` angle
constants do work in steps, so degree angles appear in the trigonometry demo without switching
settings.

## Substitute's bindings

Substitute's `Bindings` argument has no demo value — the form builds its fields when it opens —
so a substitution step cannot be authored (see demo-format.md).

## No shipped expected-error step

The format supports `expected_error` steps that demonstrate an ordinary error, and playback
waits at them so the message can be read. No bundled demo uses one yet; an error demonstration
is future content.
