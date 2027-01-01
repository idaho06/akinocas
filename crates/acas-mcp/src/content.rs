//! The server's static content: the `initialize` instructions (the usage manual; a windowed
//! session adds a paragraph about comments), the `acas://syntax` resource — the app's own
//! input-syntax help page rendered as markdown plus the arbitrary-constants and piecewise
//! paragraphs, so the syntax rows cannot drift from the in-app help — and the `start_session`
//! prompt (a windowed session adds a sentence about comments).

use std::sync::LazyLock;

/// The URI of the input-syntax resource.
pub(crate) const SYNTAX_URI: &str = "acas://syntax";

/// The URI of the live session-entries resource.
pub(crate) const ENTRIES_URI: &str = "acas://entries";

/// The name of the start prompt.
pub(crate) const START_SESSION: &str = "start_session";

/// The usage manual served as `initialize`'s `instructions`: the text both modes share;
/// `instructions()` appends `WINDOWED_INSTRUCTIONS` when the user watches the AkinoCAS window.
pub(crate) const INSTRUCTIONS: &str = "\
AkinoCAS MCP server: one stateful computer-algebra session per server process.

Session model: every tool works on the one session. `entries` lists it as `#1`, `#2`, … lines,
and `#n` in any expression refers to entry n. `append` adds a typed expression, `define` adds a
definition (`lhs`/`rhs` become `lhs := rhs`), `declare` adds a domain assumption (with the
domain real or integer and an `interval` such as `(1, inf)` it declares a bounded range, which
lets integrals such as `int(1/x^b, x, 1, inf)` answer), `declare_function`/`declare_vector`/
`declare_matrix` add a function, vector or matrix definition, `reset` clears the session, and
`save`/`open` persist it as `*.acas` files under the server's working directory only.
`settings` lists the session's settings — input_mode, implicit_mul, domain, angle_unit,
precision, digits, radix_in, radix_out and assumptions, one `name = value` line each — and
`set_setting` changes one
of them (one undo step, saved with the session): `precision` takes `exact`, `mixed` or
`approximate`, `digits` a whole number from 1 to 100 or `default` (back to the surface's
own default, 10 here), and `radix_in`/`radix_out` a whole number from 2 to 36 — `radix_in` is
the base typed numbers are read in, `radix_out` the base results are shown in: with an output
base other than 10, every engine reply keeps its base-10 canonical text and adds one
`base N: …` line per result (the `json` reply's `radix` object carries the same texts), while
canonical text itself stays base 10.

Engine tools run a job and land each result as a new session entry; their reply carries the
canonical text: `simplify`, `expand`, `factor`, `approximate` (`digits`, the session's `digits`
setting when set, else 10), `solve`, `solve_general` (`var` optional, plus `lower`/`upper` —
give both or neither), `check`, and the calculus wrappers `derivative` (`var`, `order`),
`integrate`
(`var`, plus `lower`/`upper` — give both or neither), `limit` (`var`, `at`, optional `side`
left/right), `taylor` (`var`, `at`, `degree`), and `sum`/`prod` (`var`, plus `lower`/`upper` —
both required). Note that an engine tool replies only the canonical text of its result,
not the entry's number (`append` replies with the new `#n` line): results land at the end of
the session in order, so call `entries` (or `entry`) to read the `#n` of a result before you
refer to it, or ask for `format` `json`, whose `structuredContent` `entry` field
names the first entry of the result (a reply with several results, such as `solve`,
lands them as consecutive entries from there).
The `solve` tool replies one result per solution, and each lands as its own entry:
a single solution is the bare equation `x = 25`, not a one-element list, while `solve(eq, x)`
inside an expression evaluates to the list of solutions. `solve_general` (`var` optional,
`lower`/`upper` both or neither) gives every solution of a periodic equation as families in
the integer parameter `@n1`, or the solutions in an interval; `solve` lists only the principal
solutions of such an equation and says so in a `warning:` line. The solutions of an equation
come in the engine's order, not sorted (`x = 3` can come before `x = -1`); only the pieces of
an inequality are ascending. `solve` leaves out the solutions outside what `declare` says of the
unknown and tells how many in a `warning:` or `note:` line; one it cannot decide stays, with a
warning. An unknown with no declaration keeps every solution, complex ones included. When a name is
declared or defined more than once, the last one is used by every call, also for an expression
that refers to an older entry with `#n`. `simplify` of a
numeric relation gives the reduced relation (`0 = 0`), not a verdict; `check` replies `true` or
`false` with its reason. Whole-number arguments (`degree`, `order`, `digits`, `time_limit_ms`, …)
are JSON numbers: `4`, not `\"4\"`; the expression arguments (`expr`, `lower`, `upper`, `at`, …)
take a string or a number. Every engine tool takes `expr` in the
input syntax and an optional `time_limit_ms` (60 s by default); a `notifications/cancelled` for the call stops the
running job. `simplify` and `expand` also take `evaluation_order`: `innermost_first` (the preference's default),
which reduces sub-expressions before their parents and, when the time limit or an error stops it,
replies with the tree so far and a `partial result` note, or `whole`, which sends the expression at
once. With angles in degrees the expression always goes whole. `simplify` also takes
`trig` (`auto`, `expand` or `collect`): `expand` turns `sin(x+y)` and `sin(2x)` into sines and
cosines of the single variables. `simplify` also takes `log` (`auto`, `expand` or `collect`)
and `branch` (`principal`, `real` or `any`), and the calculus tools `derivative`, `integrate`,
`limit`, `taylor`, `sum` and `prod` take `branch`: the real branch is
`branch: \"real\"`, so `integrate` of `1/(x-1)^(2/3)` from 0 to 3 gives `3*2^(1/3) + 3`
instead of a complex value. Each also takes `format`: `compact` (the default: the
canonical text block only), `text` (adds the LaTeX block) or `json` (adds a
machine-readable `structuredContent` object to the reply — `{entry, canonical, latex, mathml,
note, radix}` for an engine result, and `plot` with `json` replies `{curves, exprs, svg}`).
Every engine tool and `substitute` also take `transient`: the reply is the same, but no entry
is appended — use it for scratch questions, so the session reads as the solution.
`substitute` rewrites `[from, to]` pairs in the expression tree without an engine
job and evaluates nothing (`simplify` its result for a value); like `append`, it replies with
the new entry's `#n` line. `parse` checks an expression's syntax and replies with its canonical, LaTeX and MathML
forms — no entry is added and no engine job runs. A trailing `=` (an Author guess such as
`38*42=`) is accepted by `append` only, not by the engine tools or `parse`. `plot` samples the
expressions in `exprs`
over the view (`xmin`/`xmax`/`ymin`/`ymax`, default −10..10, picture `width`/`height` 600×400 px)
into one picture and replies with its `curve #n` line — `curves #1, #2: …` for several, or
`transient plot: …` when `transient` is true — (`format` `text` adds the SVG picture, `json`
puts it in the `structuredContent`); each expression also lands as an
entry and a curve unless `transient` is set, and `set_view` points the window's plot pane at
the same region. A curve is drawn only where its variables are in their declared ranges. The
`curves #n` numbers `plot` replies count curves, not entries: call
`entries` for the `#n` of the expressions it appended. One expression may give several curves: a `vector(..)` family or any list of
three or more expressions is one curve per element. A 2-element list in one variable is a
parametric curve, drawn over `t_min..t_max` (default -pi..pi), and `points` draws it as that
many dots. A numeric pair, or a list of pairs, is drawn as dots.
`screenshot` takes `target` (`window`, `entries` or `plot`) and replies a
PNG image of it — headless only `plot` works (the session's curves at 1200x800); windowed the
app captures its own pixels.

Lists: `vector(k^2, k, 1, 5)` builds `[1, 4, 9, 16, 25]` (`vector(e, k, n)` counts 1 to n, `vector(e, k, a, b, step)` takes a
step, at most 1000 elements) and `iterates(f, x, x0, n)` the start value and n applications of f; the engine tools
evaluate them, and `derivative`, `integrate`, `limit` and `taylor` apply to each element of a list. `[]` is the empty
list. The command-valued forms work inside any expression, so every engine tool evaluates them: `iterate(f, x, x0, n)`
is the n-th term (n = 0 is x0), and `iterates(f, x, x0)` without a count lists the terms up to the first value that
repeats an earlier one, the repeat included — `iterates(5-6/x, x, 2)` is `[2, 2]` — while no repeat within 1000
terms is an error that asks for a count. `solve(eq, x)` — also `solve(eq, [x, y])` and `solve([e1, e2], [x, y])` — is
the list of solutions as equations; a system gives its solution vector (a list of vectors when there are several), and
no solution gives the empty list `[]`. `factor(u)` and `expand(u)` give the factored or expanded form of `u`.
`piecewise(v1, c1, v2, c2, …)` is the value of the first pair whose condition — a relation such as `r = 1` or
`x < 0`, a chain such as `0 < x < 1`, or conditions joined with `and` and `or` — holds, and an odd argument count adds a final `else` value used when no condition holds; `sum` and
`integrate` answer it when the parameter has a special case — `sum(r^n, n, 1, m)` is
`piecewise(m, r = 1, (r - r^(m+1))/(1 - r), r /= 1)` — and `plot` draws it case by case. A definite integral the engine
cannot decide, because the sign of a symbol is unknown, is answered as the antiderivative at the bounds; the reply then has a last line `warning: …`, and `declare` of the symbols (for example positive) gives
the checked answer without it. So
`simplify solve(sin(x) = 1/2, x)` gives `[x = pi/6, x = 5*pi/6]`, and `approximate #n` of a stored `solve(…)` entry
gives its decimals.

Inequalities: `solve` of `<`, `<=`, `>` or `>=` in one unknown answers one result per piece of the solution set, ascending.
A bounded piece is one chained relation `a < x < b` (also `a <= x < b`, `a < x <= b`, `a <= x <= b`: only ascending
chains exist) — `solve abs(x) < 3` is `-3 < x < 3` — a half line is `x > a`, a point `x = a`, every value `x = @1`, and no
value is `No solutions found`. `simplify solve(x^2 > 4, x)` is the list `[x < -2, x > 2]`. An inequality the engine cannot
solve (`sin(x) > 1/2`) comes back as typed. A list of relations or a chain answers where all of them hold: in one unknown
piece by piece (`solve 1 < x^2 < 4`), and a linear system in several unknowns with one result per corner point,
`[x = 0, y = 4]`, and a note saying whether the region is bounded, which corners a strict inequality leaves out and which
inequalities are superfluous. `A . [x, y] <= b` holds element by element.

Conditions join with `and` and `or` (`and` binds tighter); they are reserved words. `check` decides them, and `solve`
answers `and` as a list and `or` as the union of the solution sets, in one unknown only (`x^2 > 4 or x = 0`). In one
unknown `/=` solves inside a list or a condition (`abs(x) <= 1 and x /= 1`); a lone `/=` is refused.

`maximize(f, constraints)` and `minimize(f, constraints)` optimize a linear `f` under linear constraints:
`simplify maximize(3x + 2y, [x + y <= 4, x >= 0, y >= 0])` is `[[x = 4, y = 0], 12]`, the optimal corner points then
the value. No unknown is taken as non-negative. Every free name is an unknown: a parameter such as `k` in `x <= k` is
optimized over too, so give it a number.

`plot` shades the region of an inequality, a chain, an `and` or a list of them in the plane, with strict boundaries
dashed; a list with one equation draws that curve where the inequalities hold. A region with `or` is refused.

A result can also be `zoo`, the undirected infinity (what `1/0` or `tan(pi/2)` gives), or `nan`,
undefined (what `0/0` gives); the input accepts both as constants, also typed `uinf` and `undef`,
and `approximate` keeps them. The angle units `deg` (also typed `°`) and `rad` are input constants
used like `pi` (`30deg`, `pi/6 rad`): `sin(30deg)` is `1/2` in radian mode and in degree mode, and
results never contain them. With angles in degrees every result is written in degrees: `asin(1/2)`
is `30` and `diff(sin(x), x)` is `pi*cos(x)/180`; `phase` stays in radians. `re`, `im`, `conj` and `phase` take the real part, the imaginary part, the
conjugate and the argument of a complex expression (also typed `conjugate` and `arg`); `simplify` and
`expand` give a quotient with a complex denominator as `re + im*i`.

The reciprocal functions `sech`, `csch`, `asec`, `acsc`, `acoth`, `asech` and `acsch`, the vector and
matrix functions `trace`, `charpoly(A)` or `charpoly(A, x)` (`det(A - x*I)`, `x` is `w` when left out), `dimension` (a matrix's row count), `element`, `identity_matrix`, `cross`, `rank`, `nullspace`, `adjugate`, `minor(m, i, j)`, `cofactor(m, i, j)` and `eigenvectors` (`[w = λ, v]` pairs), `perm`,
the unit step `step(x)` (`sign(x)/2 + 1/2`), `chi(a, x, b)` (1 between `a` and `b`, 0 outside) and the conditional
`if(r, t, f)` (`piecewise(t, r, f)`; `if(r)` is 1 or 0) are built in. Other common functions that
the engine lacks (`grad`, `div`, `curl`, `random`, `prime`, `numerator`, `lhs`, `append`, `select`, …) are
reserved: using one is an error that names it, never a product of letters. `dif`, `product` and `erfc` are accepted
spellings of `diff`, `prod` and `Erfc`.

Read the `acas://syntax` resource for the input syntax (implicit multiplication `2x`, `sin x`,
`x^2`, `#n` for entry n, `:=` to define), and fetch the `start_session` prompt for a guided
start. The session entries are also served as the subscribable resource `acas://entries` — a
JSON array of the `#n` lines; `resources/subscribe` to it sends
`notifications/resources/updated` on every change — and `undo`/`redo` undo/redo the last session
change and return the new entries list. `steps` shows how an entry was obtained: `steps(n)`
returns entry `#n`'s `#n` line and a `from: …` line naming the command and the `#k` entries it
referenced, or `from: typed` for a typed entry. Example: `append` \"x^2\", then `simplify`
\"#1 + 2x\" — the result lands as `#2`.

Comments: `append` a text that starts with `\"` adds a comment — a paragraph that explains the
work — instead of an expression, and its reply is the new `#n` line. The markup is `**bold**`,
`*italic*`, `# ` or `## ` at the start for a large or medium comment, `->text<-` around the
whole text to center it, a backslash before a character to keep it plain (a `*` or `**` formats
only where it touches the word it marks, like `*this*` or `**that**`; `6*x` and `2 * 3` stay plain
text, and `\\*` forces a plain `*`), and `#n` to link to
entry n (stored as the entry's id, so the link follows the entry when others are inserted, moved
or deleted; `entries` and `entry` show the current `#n`). A comment is an entry, so it counts in
the `#n` numbers; an empty one (`\"` alone) and a link to a missing entry are errors. No tool
edits a comment: `undo`, then `append` it again.

Library: `library` lists ready-made definitions by topic and, given a topic's id, loads them into
the session (one undo step). Prefer them to formulas written from memory: each is tested on this
engine. `simplify` a library call before you `plot` it.

How to solve a problem — step by step, one entry per step, so the session reads as the solution:
1. `declare` the variables' domains and `define` the given quantities as named constants (`a := 2`).
2. `append` the governing equation or relation.
3. Work with `solve`, `simplify`, `expand`, …, referencing earlier entries as `#n`.
4. For calculus, write the setup as its own entry before evaluating: `int(f, x, a, b)`,
   `diff(f, x, n)`, `lim(f, x, p)`, `sum(f, x, a, b)`.
5. Evaluate (`simplify`, `integrate`, `derivative`, …), then `check` the result against a known
   formula; `approximate` for a decimal.
6. `plot` the geometry or the result.
Worked pattern — the area of an ellipse with horizontal diameter 4 and vertical diameter 3:
`declare` x and y real, `define` `a := 2`, `define` `b := 3/2`, `append` `x^2/a^2 + y^2/b^2 = 1`,
`solve` it for `y`, `append` the upper half `3/4*sqrt(4-x^2)`, `append` the integral
`int(2*#8, x, -2, 2)`, `simplify` that entry (→ `3*pi`), `check` it equals `pi*a*b`, `approximate`
it, and `plot` both halves. (`#n` numbers are illustrative.)";

/// The extra instructions paragraph of a windowed session, appended after `INSTRUCTIONS`: the
/// user watches the entries and plots appear in the AkinoCAS window, so the text asks for
/// comments that narrate the work.
pub(crate) const WINDOWED_INSTRUCTIONS: &str = "\
This session is windowed: the user watches the entries and plots appear in the AkinoCAS window, so
use comments to help them make sense of your work. Put a short heading comment before each stage
(`\"## Setting up the integral`), say in a sentence what a result means after it, say what a plot
shows next to the `plot` call (comments are entries, so they sit between the expressions and the
curves), and link the entries you talk about with `#n`. Keep each comment to one short paragraph,
comment where it adds understanding, and do not comment every entry. The user can edit, move and
delete comments like any entry, and they are saved with the session.";

/// The `start_session` prompt's message text: the text both modes share; `start_session_text()`
/// appends `WINDOWED_START_SESSION` when the user watches the AkinoCAS window.
pub(crate) const START_SESSION_TEXT: &str = "\
You are connected to AkinoCAS, a computer algebra system, through its MCP server. One stateful
session lives in this server: `entries` lists it (`#1`, `#2`, …), `append` adds a typed
expression, `define` and `declare` add definitions and assumptions, and `simplify`, `expand`,
`factor`, `approximate`, `solve`, `solve_general`, `check`, `derivative`, `integrate`, `limit`,
`taylor` run engine jobs whose results land as new entries you can reference as `#n`.
`substitute` rewrites pairs in the expression tree, `parse` validates an expression and shows its
canonical, LaTeX and MathML forms without changing the session, `plot` draws a curve and returns
SVG, `screenshot` takes `target` (`window`, `entries` or `plot`) and replies a PNG image of it —
headless only `plot` works (the session's curves at 1200x800), windowed the app captures its
own pixels — and `save`/`open`
persist the session under the server's working directory. The entries are also served as the
subscribable `acas://entries` resource — a JSON array of the `#n` lines, with
`notifications/resources/updated` on every change after `resources/subscribe` — and
`undo`/`redo` undo/redo the last session change and return the new entries list. `steps` shows
how an entry was obtained: `steps(n)` returns its `#n` line and a `from: …` origin line, or
`from: typed` for a typed entry. The engine
tools and `plot` take `format: \"json\"` for a machine-readable `structuredContent` reply —
`{entry, canonical, latex, mathml, note, radix}` for an engine result, `{curves, exprs, svg}` for
`plot` — alongside the text blocks. With the session's `radix_out` other than 10 an engine
reply keeps its base-10 canonical text and adds one `base N:` line per result, the LaTeX and
MathML forms are written in that base, and `radix_in` says the base typed numbers are read in. `plot` draws the expressions in `exprs` into one SVG and
takes `transient` (add the curves but no entries) and `set_view` (point the window's plot pane
at the same region). Expressions use the input syntax in the
`acas://syntax` resource (implicit multiplication `2x`, `sin x`, `x^2`, `#3` for entry 3, `:=`
to define); engine jobs default to a 60 s time limit per call. Start by calling `entries` to see
the session, then work entry by entry. `append` a text that starts with `\"` adds a comment (see
the initialize instructions for the markup). Solve step by step, one entry per step — declare,
define, equation, derive, set up, evaluate, check, approximate, plot; see the initialize
instructions for a worked example.";

/// The extra `start_session` sentence of a windowed session, appended after `START_SESSION_TEXT`:
/// the user watches the window, so the text asks for comments as the work proceeds.
pub(crate) const WINDOWED_START_SESSION: &str = "\
This session is windowed: the user watches the window — comment as you work so they can follow.";

/// The `initialize` instructions of a session: `INSTRUCTIONS`, plus `WINDOWED_INSTRUCTIONS` after
/// a blank line when `windowed` holds — the user watches the AkinoCAS window.
pub(crate) fn instructions(windowed: bool) -> String {
    if windowed {
        format!("{INSTRUCTIONS}\n\n{WINDOWED_INSTRUCTIONS}")
    } else {
        INSTRUCTIONS.to_owned()
    }
}

/// The `start_session` prompt text of a session: `START_SESSION_TEXT`, plus
/// `WINDOWED_START_SESSION` after a blank line when `windowed` holds.
pub(crate) fn start_session_text(windowed: bool) -> String {
    if windowed {
        format!("{START_SESSION_TEXT}\n\n{WINDOWED_START_SESSION}")
    } else {
        START_SESSION_TEXT.to_owned()
    }
}

/// The `acas://syntax` resource body, rendered once on first read: the app's syntax help page —
/// title, section headings and rows of example, meaning and rule id — as markdown.
pub(crate) static SYNTAX_TEXT: LazyLock<String> = LazyLock::new(render_syntax_text);

/// The paragraph the `acas://syntax` resource renders after the names section's rows. The
/// arbitrary constants are ordinary names, so the names section is where they belong; the
/// app's help page has no row for them, so the resource carries the text itself.
const ARBITRARY_CONSTANTS: &str = "\
`@1` is an arbitrary constant: `@` followed by digits is one ordinary name, so it can be typed
back (`@1`, `@007`) and never splits in character mode. Solving names the free unknowns of a
dependent system or an identity with `@1`, `@2`, … in the order of the unknowns:
`[x + y = 27, 2*x + 2*y = 54]` gives `[x = @1, y = 27 - @1]`; `3*x + 1 = 3*x + 1` gives `x = @1`.
An inconsistent system answers `No solutions found`.";

/// The paragraph the `acas://syntax` resource renders after the Lists section's rows: the
/// piecewise form in full, which the app's help page shows only through its examples.
const PIECEWISE_FORM: &str = "\
`piecewise(v1, c1, v2, c2, …)` is the value of the first pair whose condition — a relation such
as `r = 1`, `n /= -1` or `x < 0` — holds; an odd argument count adds a final `else` value used
when no condition holds. `sum` and `integrate` answer it when the parameter has a special case:
`sum(r^n, n, 1, m)` is `piecewise(m, r = 1, (r - r^(m+1))/(1 - r), r /= 1)`. `plot` draws it case by
case, cutting the line at a jump; its parameters must be defined.";

/// Renders the app's syntax help page as markdown.
fn render_syntax_text() -> String {
    use std::fmt::Write as _;

    let page = acas_commands::syntax_page();
    let mut out = String::new();
    writeln!(out, "# {}", page.title).unwrap();
    for section in &page.sections {
        writeln!(out, "\n## {}", section.heading).unwrap();
        for row in &section.rows {
            write!(out, "\n- `{}` — {}", row.keys, row.label).unwrap();
            if !row.detail.is_empty() {
                write!(out, " ({})", row.detail).unwrap();
            }
        }
        if section.heading == "Numbers and names" {
            write!(out, "\n\n{ARBITRARY_CONSTANTS}").unwrap();
        }
        if section.heading == "Lists" {
            write!(out, "\n\n{PIECEWISE_FORM}").unwrap();
        }
    }
    out.push('\n');
    out
}
