# Spike S2 — engine execution: time limits and cancellation

- **Date:** 2026-12-02
- **symplex:** `=0.60.1`; toolchain 1.100.0; Linux, 12 CPUs, 62 GiB RAM; release build.
- **Code:** `spikes/s2-cancel/`. `just spike s2-cancel` (default: worker basics + thread vs process
  scenarios, ~3 min), `just spike s2-cancel --ladder` (slow inputs), `just spike s2-cancel
  --pathological` (huge numbers, deep nesting). Full outputs in the appendix.
- **Verdict: PASS** — in every scenario and run the requester got `Timeout`/`Cancelled` within 100 ms
  (worst ~5 ms). **Recommendation (Proposed): run the engine in a child process in v1** (§6), because
  a runaway job's memory cannot be stopped on a thread.
- Numbers in the body are from the final run (appendix) unless a range over runs is given; timings
  vary between runs by up to ~3×.

## 1. What was already known

- symplex calls take no `Budget` and have no cancellation (spike S1). `recv_timeout` therefore gives
  the 100 ms criterion almost by construction; the informative numbers are what stopping costs and
  which failures the app survives.
- symplex global state shared between an abandoned job and the next one: `BERNOULLI_CACHE` and the
  modular-gcd prime cache, both `parking_lot::Mutex` (no poisoning).

## 2. Child-process worker (section 1)

The spike binary re-executes itself with `--worker` (optionally behind `prlimit --as=<bytes>`), JSON
lines over stdin/stdout, a reader thread on each side, each job on its own thread inside the child.

| measurement | result |
|---|---|
| cold start: spawn + first job | 1.8 ms (1.8–5.8 ms over three runs) |
| warm request overhead | 0.12 ms per small request vs 0.05 ms in-process (0.12–0.76 vs 0.05–0.09 over runs) |
| deadline 300 ms on a 10 s job | `Timeout` 0.1 ms late; kill + reap ≤ 0.5 ms; process gone |
| cancel at 300 ms | `Cancelled` ~2.4 ms late |
| allocate 2 GiB under a 1 GiB cap | child aborts (SIGABRT) → `Crashed`; parent unaffected |
| panic in a job | caught in the child (`Err "panic: …"`), worker keeps running |
| parent killed with SIGKILL mid-run (final binary, 4 tries) | children exit on stdin EOF: immediately, or after ~1.2 s for one busy child (delay not investigated); none left over |

## 3. Slow and dangerous inputs (sections 2–3)

| input | outcome (2 GiB cap, 10 s deadline) | memory |
|---|---|---|
| `expand((x+y+z+w+1)^40)` | 0.8 s op, 2.4 s incl. display; 5 MB text, 56 MB JSON (serialize 0.3 s) | 272 MiB |
| `expand((x+y+z+w+1)^60)` | **still running at 10 s** | **1.27 GiB at 10 s** (final size not measured) |
| expand `((x+1)^2+1)^2…` nested 10 / 12 | 1.7 s / **aborted by the 2 GiB cap at ~6 s** | 686 MiB / 1.9 GiB |
| cyclic-5 polynomial system | **still running at 10 s** | ~270 MiB at 10 s |
| `simplify(sin(…x))` depth 1000 / 3000 / 8000 / 10000 | 0.3 s / 1 s / ~7 s / > 10 s | flat, 10–15 MiB |
| `to_tree` of `sin(…x)` depth 100 000 (8 MiB job stack) | process abort (SIGABRT), most likely stack overflow — cause not isolated (stderr discarded; the job also drops a 100 000-deep tree) | — |
| same with a 512 MiB job stack | ok, 12 ms | — |
| `9^9^9`, `2^(10^8)`, `10^(10^6)`, `100000!`, `(10^6)!` | stay symbolic, ~0.1 ms; `eval_decimal(30)` ≤ 3 ms (`4.28…e369693099`) | 0 |
| `eval_decimal(pi, 5000)` | fast error: "requested 5000 digits, achieved 2935" (only `pi` tried) | 0 |
| text nested deeper than 128 levels | symplex `parse` refuses ("nesting too deep (max 128)") | 0 |
| `ExprTree` JSON nested deeper than 128 | `serde_json` refuses (recursion limit) | 0 |

Other ladder families stayed fast: `integrate(1/(x^n+x+1))` up to n = 21 (≤ 0.5 s, `RootSum`
results), `solve` of degree-20 polynomials (`RootOf`, < 1 ms), `simplify(((x+y)^n−(x−y)^n)/y)` up to
n = 120 (10 ms, but it does not simplify it), `expand+factor_all` of degree-80 products (< 1 s).

Consequences:

- **Large, fast memory growth is reachable from ordinary input** (`expand (a+b+c+d+1)^60`: 1.27 GiB
  within 10 s; nested squares: 1.9 GiB in 6 s). Whether it would end, and where, was not measured.
- Huge numbers are harmless **at symplex's default caps** (`max_pow_exponent = 1000`,
  `max_result_digits = 5000`) and for the calls tried (convert, simplify, `eval_decimal`). The same
  caps are a **gap for a CAS**: `2^1001`, `1000!`, `100000!` stay unevaluated where a user expects
  the digits. Open: which call/config gives exact large integers; raising the caps turns `9^9^9`
  into a runaway job — another case for a killable worker.
- Deep trees: symplex's text parser stops at 128 levels and `serde_json` at 128, but our own parser
  hands symplex trees directly. **Every recursive tree walk (ours and symplex's) needs a depth
  limit**: our parser should limit nesting (e.g. 1000); this is needed in either worker model.
- The `ExprTree` JSON wire format has a nesting limit of 128 by default; a child worker should use
  canonical text (ADR 0011's plan) or `serde_json`'s `unbounded_depth` plus a stack guard.
- Huge results are expensive to move: 56 MB JSON for a 5 MB result. The adapter should cap result
  size (and display size) and say so.

## 4. Thread worker vs child process (sections 4–5)

Slow job: `simplify(sin(…x))` depth 8000 (CPU-bound, memory-flat, ~7 s). "Quick jobs" = a
Bernoulli-cache job, a modular-gcd job and a small expand, run right after stopping (thread: new job
thread while the abandoned one still runs; process: respawned child).

| scenario | thread | process |
|---|---|---|
| A deadline 1 s | `Timeout` 0.1 ms late | `Timeout` 0.1 ms late, kill 0.5 ms |
| B cancel at 300 ms | `Cancelled` 4.5 ms late | `Cancelled` 0.8 ms late |
| quick jobs after the stop | 0.5–1.1 ms each | 0.5–1.9 ms each incl. respawn |
| UI ticker (16 ms) worst oversleep | ≤ 0.1 ms | ≤ 0.4 ms |
| E panic | caught (`Disconnected`); next jobs using the shared caches work | caught in the child, same worker reused |

Abandoned threads (D), k slow jobs abandoned after 200 ms each:

| k | abandoned jobs lived | CPU while running | peak RSS | quick jobs / UI ticker meanwhile |
|---|---|---|---|---|
| 1 | 7.1 s | 1 core | 18 MiB | ≤ 4.6 ms / 0.5 ms |
| 2 | 6.6 s | 2 cores | 23 MiB | ≤ 1.0 ms / 0.5 ms |
| 4 | 7.0 s | 3.8 cores | 32 MiB | ≤ 1.0 ms / 0.5 ms |
| 8 | 10.4 s | 6.5 cores | 53 MiB | ≤ 1.7 ms / 0.5 ms |

Memory-growing job (cyclic-5) stopped after 1 s:

| model | at stop | +5 s | +10 s |
|---|---|---|---|
| thread (abandoned; app process) | 78 MiB | 251 MiB | 281 MiB (growth slowing) |
| process (killed) | 68 MiB peak | released | released |

Limits of these results: the machine has 12 cores and at most 8 jobs were abandoned, so the UI
ticker never competed for a core (a 4-core laptop would show real UI lag). The abandoned slow job
does not itself use the Bernoulli or modular-gcd caches, so the "quick jobs" show no interference
from an *unrelated* job only. Whether an abandoned thread's memory is returned to the OS when it
finishes was not measured.

## 5. What this means

- **Threads** are fine for CPU-bound runaway jobs: the UI stays responsive, the abandoned job burns a
  core until it finishes. They cannot stop **memory**: an abandoned job keeps allocating inside the
  app (78 → 281 MiB in 10 s here; 1.27 GiB in 10 s for `expand(…^60)`). Inferred, not measured: such
  a job can push the system into swapping or get the app OOM-killed, losing the unsaved session.
- **Child process** gives a real kill (kill-on-cancel alone already bounds memory to what the job
  used until the user gives up), an optional hard memory cap, crash isolation, and released memory,
  for a few ms per spawn and < 1 ms per request.
- **Costs of the child process beyond runtime:**
  - packaging: a worker binary or a self re-exec flag in the app binary;
  - every engine request and response (all result shapes, the definitions environment, settings)
    must be serializable — ADR 0011 already requires this;
  - a hard memory cap needs `prlimit` (Linux) or a Job Object (Windows): a dependency or `unsafe`,
    which the workspace forbids — or no hard cap, relying on kill-on-cancel/timeout;
  - Windows spawn cost and kill behaviour are unmeasured (S4).

## 6. Recommendation for ADR 0011 (Proposed — owner to confirm)

By the decision rule fixed before the spike ran ("if a stack overflow, abort or unbounded memory
growth is reachable from plausible typed input → child-process worker in v1"): the **memory**
findings meet it (the stack overflow does not count: depth 100 000 is not plausible typed input, and
a depth limit removes it in either model).

1. **v1 runs symplex in a child process** (the app binary with an `--engine-worker` flag, or a
   separate worker binary), one warm worker kept ready; on timeout/cancel/crash it is killed and
   respawned.
2. Memory: kill on timeout/cancel in v1; a hard per-worker cap (Linux `prlimit`/`setrlimit`, Windows
   Job Object) as an optional later step, to be decided with its dependency cost.
3. Wire format: canonical text (as ADR 0011 already planned), which also avoids the JSON depth limit.
4. Depth limit in our parser (e.g. 1000 levels) and large-stack job threads in the worker.
5. The adapter caps result size (characters/terms) before sending and displaying.
6. Windows: spawn cost, kill, and memory-cap options measured in S4.
7. Keep an in-process runner for tests (`FakeEngine`, fast unit tests).
8. Open: exact large integers beyond symplex's default caps (§3).

## Appendix — spike output

### Output: Spike S2 — symplex 0.60.1 (release build, 12 CPUs)

#### 1. Child-process worker basics

| measurement | value |
|---|---|
| process behind `prlimit` wrapper after first job (/proc/pid/comm) | `s2-cancel` |
| cold: spawn + first job, median of 5 | 1.8 ms (min 1.7) |
| warm: per small request, child (avg of 200) | 0.120 ms |
| same request in-process (avg of 200) | 0.050 ms |

| scenario | outcome | requester late by | kill+reap | process gone after? |
|---|---|---|---|---|
| spin 10 s, deadline 300 ms | Timeout | 0.1 ms | 0.5 ms | true |
| spin 10 s, cancel at 300 ms | Cancelled | 2.4 ms (returned at 303 ms) | 0.3 ms | true |
| allocate 2 GiB under a 1 GiB cap | Crashed (signal 6 (SIGABRT)) | - | - | - |
| panic in job (job thread inside the child) | Err `panic: deliberate panic in job 1` | - | - | - |

#### 4–5. Thread worker vs child-process worker

Slow job: `simplify(sin(…x))` depth 8000 (CPU-bound, memory-flat). Quick jobs after the stop:
Bernoulli-cache job (`tan` series), modular-gcd job (`factor x^24-1`), small expand.

| scenario | model | outcome | requester late by | quick jobs right after (replacement worker) | UI ticker worst oversleep |
|---|---|---|---|---|---|
| A deadline 1 s | thread | Timeout | 0.1 ms | bernoulli 0.9 ms, modgcd 1.1 ms, expand 0.5 ms | 0.1 ms |
| A deadline 1 s | process | Timeout | 0.1 ms (+ kill 0.5 ms) | bernoulli 1.6 ms, modgcd 1.0 ms, expand 0.5 ms (incl. respawn) | 0.1 ms |
| B cancel at 300 ms | thread | Cancelled | 4.5 ms | bernoulli 0.8 ms, modgcd 1.0 ms, expand 0.5 ms | 0.1 ms |
| B cancel at 300 ms | process | Cancelled | 0.8 ms | bernoulli 1.9 ms, modgcd 1.2 ms, expand 0.5 ms (incl. respawn) | 0.4 ms |
| E panic in job | thread | Panicked | - | bernoulli 0.8 ms, modgcd 1.0 ms, expand 0.4 ms (Bernoulli cache not poisoned?) | - |
| E panic in job | process | Err `panic: deliberate panic in job 1` | - | bernoulli 0.9 ms, modgcd 1.1 ms, expand 0.4 ms (same worker) | - |

##### D. Abandoned threads (k slow jobs abandoned after 200 ms each)

| k | abandoned jobs lived (after abandon) | process CPU while they ran | peak RSS MiB | quick jobs meanwhile | UI ticker worst oversleep |
|---|---|---|---|---|---|
| 1 | 7.1 s | 99 % of one core (7.1 s CPU in 7.1 s) | 18 | bernoulli 3.5 ms, modgcd 4.6 ms, expand 1.8 ms | 0.5 ms |
| 2 | 6.6 s | 199 % of one core (13.1 s CPU in 6.6 s) | 23 | bernoulli 0.8 ms, modgcd 1.0 ms, expand 0.4 ms | 0.5 ms |
| 4 | 7.0 s | 380 % of one core (26.6 s CPU in 7.0 s) | 32 | bernoulli 0.9 ms, modgcd 1.0 ms, expand 0.4 ms | 0.5 ms |
| 8 | 10.4 s | 651 % of one core (67.8 s CPU in 10.4 s) | 53 | bernoulli 1.6 ms, modgcd 1.7 ms, expand 0.7 ms | 0.5 ms |

##### Memory-growing job (cyclic-5 system) stopped after 1 s

| model | RSS at stop | RSS 5 s after stop | RSS 10 s after stop |
|---|---|---|---|
| thread (abandoned, app process) | 78 MiB | 251 MiB | 281 MiB |
| process (killed) | 68 MiB peak | process gone | process gone |


### Output: Spike S2 — symplex 0.60.1 (release build, 12 CPUs)

#### 2. Slow-input ladder (each rung: fresh child, 2 GiB cap, 10 s deadline; family stops at first rung > 3 s)

| input | result | convert ms | op ms | wall ms | peak RSS MiB | result size |
|---|---|---|---|---|---|---|
| expand: `(x+y+z+w+1)^10` | Ok `w^10 + 10*w*x^9 + 10*w*y^9 + 10*w*z^9 + 120*w^3*x^7 + 120*w^3*y^7 + 120*w^3*z^7 + 120*w^7*x^3 + 120*…` | 0.2 | 14.9 | 54 | 11 | 16647 chars / 284373 B json (8.4 ms) |
| expand: `(x+y+z+w+1)^20` | Ok `w^20 + 1007760*w*x^12*y^7 + 1007760*w*x^12*z^7 + 1007760*w*x^7*y^12 + 1007760*w*x^7*z^12 + 1007760*w…` | 0.2 | 186.2 | 338 | 24 | 259563 chars / 3776359 B json (68.0 ms) |
| expand: `(x+y+z+w+1)^30` | Ok `w^30 + 102753951300*w*x^10*y^17*z^2 + 102753951300*w*x^10*y^2*z^17 + 102753951300*w*x^17*y^10*z^2 + …` | 0.0 | 307.1 | 772 | 78 | 1451680 chars / 18095696 B json (98.2 ms) |
| expand: `(x+y+z+w+1)^40` | Ok `w^40 + 1005633626400*w*x^15*y^24 + 1005633626400*w*x^15*z^24 + 1005633626400*w*x^24*y^15 + 100563362…` | 0.0 | 776.7 | 2444 | 261 | 5114516 chars / 55960902 B json (429.2 ms) |
| expand: `(x+y+z+w+1)^60` | **Timeout** | - | - | 10024 | 1244 | - |
| expand_factor: `(x+y+1)^5*(x-y+2)^5*(x*y+3)` | Ok `(x + y + 1)^5*(x - y + 2)^5*(x*y + 3)` | 0.1 | 2.3 | 4 | 0 | 37 chars / 620 B json (0.0 ms) |
| expand_factor: `(x+y+1)^10*(x-y+2)^10*(x*y+3)` | Ok `(x + y + 1)^10*(x - y + 2)^10*(x*y + 3)` | 0.0 | 16.5 | 18 | 0 | 39 chars / 622 B json (0.0 ms) |
| expand_factor: `(x+y+1)^15*(x-y+2)^15*(x*y+3)` | Ok `(x + y + 1)^15*(x - y + 2)^15*(x*y + 3)` | 0.1 | 114.6 | 117 | 18 | 39 chars / 622 B json (0.0 ms) |
| expand_factor: `(x+y+1)^20*(x-y+2)^20*(x*y+3)` | Ok `(x + y + 1)^20*(x - y + 2)^20*(x*y + 3)` | 0.1 | 369.1 | 373 | 30 | 39 chars / 622 B json (0.0 ms) |
| expand_factor: `(x+y+1)^30*(x-y+2)^30*(x*y+3)` | Ok `(x + y + 1)^30*(x - y + 2)^30*(x*y + 3)` | 0.1 | 996.7 | 1003 | 122 | 39 chars / 622 B json (0.0 ms) |
| expand_factor: `(x+y+1)^40*(x-y+2)^40*(x*y+3)` | Ok `(x + y + 1)^40*(x - y + 2)^40*(x*y + 3)` | 0.1 | 616.4 | 618 | 25 | 39 chars / 622 B json (0.0 ms) |
| integrate: `1/(x^5+x+1)` | Ok `5/21*sqrt(3)*atan(1/3*sqrt(3)*(2*x + 1)) - 1/14*ln(x^2 + x + 1) + 2*(-1/2*sqrt(3)*cbrt(-125/466578*s…` | 0.0 | 15.3 | 17 | 0 | 2243 chars / 18753 B json (0.1 ms) |
| integrate: `1/(x^7+x+1)` | Ok `RootSum(870199*__rs_t^7 - 27216*__rs_t^5 - 15120*__rs_t^4 - 3780*__rs_t^3 - 504*__rs_t^2 - 35*__rs_t…` | 0.0 | 9.6 | 11 | 0 | 309 chars / 2294 B json (0.0 ms) |
| integrate: `1/(x^9+x+1)` | Ok `RootSum(404197705*__rs_t^9 - 9437184*__rs_t^7 - 5505024*__rs_t^6 - 1548288*__rs_t^5 - 258048*__rs_t^…` | 0.0 | 18.5 | 20 | 0 | 465 chars / 3064 B json (0.0 ms) |
| integrate: `1/(x^11+x+1)` | Ok `11/111*sqrt(3)*atan(1/3*sqrt(3)*(2*x + 1)) - 3/74*ln(x^2 + x + 1) + RootSum(2660465501*__rs_t^9 - 21…` | 0.0 | 100.8 | 103 | 14 | 576 chars / 4092 B json (0.1 ms) |
| integrate: `1/(x^13+x+1)` | Ok `RootSum(311791207040509*__rs_t^13 - 4829554409472*__rs_t^11 - 2951394361344*__rs_t^10 - 922310737920…` | 0.1 | 131.8 | 135 | 13 | 917 chars / 4744 B json (0.1 ms) |
| integrate: `1/(x^17+x+1)` | Ok `17/273*sqrt(3)*atan(1/3*sqrt(3)*(2*x + 1)) - 5/182*ln(x^2 + x + 1) + RootSum(3097754600586250241*__r…` | 0.1 | 400.8 | 405 | 15 | 1354 chars / 6712 B json (0.0 ms) |
| integrate: `1/(x^21+x+1)` | Ok `RootSum(5947444618385982521381124421*__rs_t^21 - 55050240000000000000000000*__rs_t^19 - 348651520000…` | 0.0 | 158.8 | 160 | 13 | 2357 chars / 8640 B json (0.1 ms) |
| simplify: `((x+y)^10-(x-y)^10)/y` | Ok `((x + y)^10 - (x - y)^10)/y` | 0.0 | 0.9 | 2 | 0 | 27 chars / 584 B json (0.0 ms) |
| simplify: `((x+y)^20-(x-y)^20)/y` | Ok `((x + y)^20 - (x - y)^20)/y` | 0.0 | 1.2 | 2 | 0 | 27 chars / 584 B json (0.0 ms) |
| simplify: `((x+y)^40-(x-y)^40)/y` | Ok `((x + y)^40 - (x - y)^40)/y` | 0.0 | 1.7 | 3 | 0 | 27 chars / 584 B json (0.0 ms) |
| simplify: `((x+y)^60-(x-y)^60)/y` | Ok `((x + y)^60 - (x - y)^60)/y` | 0.0 | 2.4 | 3 | 0 | 27 chars / 584 B json (0.0 ms) |
| simplify: `((x+y)^80-(x-y)^80)/y` | Ok `((x + y)^80 - (x - y)^80)/y` | 0.0 | 3.1 | 4 | 0 | 27 chars / 584 B json (0.0 ms) |
| simplify: `((x+y)^120-(x-y)^120)/y` | Ok `((x + y)^120 - (x - y)^120)/y` | 0.0 | 4.5 | 6 | 0 | 29 chars / 586 B json (0.0 ms) |
| system: `x1+x2+x3;x1*x2+x2*x3+x3*x1;x1*x2*x3-1` | Ok `-1/2*sqrt(3)*I - 1/2, 1/2*sqrt(3)*I - 1/2, 1, 1/2*sqrt(3)*I - 1/2, -1/2*sqrt(3)*I - 1/2, 1, -1/2*sqr…` | 0.0 | 48.8 | 50 | 0 | 610 chars / 7412 B json (0.1 ms) |
| system: `x1+x2+x3+x4;x1*x2+x2*x3+x3*x4+x4*x1;x1*x2*x3+x2*x3*x4+x3*x4*x1+x4*x1*x2;x1*x2*x3*x4-1` | Err `solve_system_ex: infinitely many solutions (ideal is positive-dimensional: infinitely many solutions…` | 0.0 | 0.4 | 2 | 0 | - |
| system: `x1+x2+x3+x4+x5;x1*x2+x2*x3+x3*x4+x4*x5+x5*x1;x1*x2*x3+x2*x3*x4+x3*x4*x5+x4*x5*x1+x5*x1*x2;x1*x2*x3*x4+x2*x3*x4*x5+x3*x4*x5*x1+x4*x5*x1*x2+x5*x1*x2*x3;x1*x2*x3*x4*x5-1` | **Timeout** | - | - | 10005 | 269 | - |
| eval_decimal pi: `pi` n=1000 | Ok `3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706…` | 0.0 | 0.4 | 2 | 0 | 1001 chars / 1028 B json (0.0 ms) |
| eval_decimal pi: `pi` n=5000 | Err `precision exhausted: requested 5000 digits, achieved 2935` | 0.0 | 0.0 | 1 | 0 | - |
| eval_decimal pi: `pi` n=10000 | Err `precision exhausted: requested 10000 digits, achieved 2935` | 0.0 | 0.0 | 1 | 0 | - |
| eval_decimal pi: `pi` n=20000 | Err `precision exhausted: requested 20000 digits, achieved 2935` | 0.0 | 0.0 | 1 | 0 | - |
| solve: `x^8-8*x^3+x-7` | Ok `RootOf(x^8 - 8*x^3 + x - 7, 0), RootOf(x^8 - 8*x^3 + x - 7, 1), RootOf(x^8 - 8*x^3 + x - 7, 2), Root…` | 0.1 | 0.2 | 1 | 0 | 254 chars / 3392 B json (0.0 ms) |
| solve: `x^12-12*x^3+x-7` | Ok `RootOf(x^12 - 12*x^3 + x - 7, 0), RootOf(x^12 - 12*x^3 + x - 7, 1), RootOf(x^12 - 12*x^3 + x - 7, 2)…` | 0.0 | 0.2 | 1 | 0 | 408 chars / 5114 B json (0.0 ms) |
| solve: `x^16-16*x^3+x-7` | Ok `RootOf(x^16 - 16*x^3 + x - 7, 0), RootOf(x^16 - 16*x^3 + x - 7, 1), RootOf(x^16 - 16*x^3 + x - 7, 2)…` | 0.0 | 0.5 | 2 | 0 | 548 chars / 6822 B json (0.0 ms) |
| solve: `x^20-20*x^3+x-7` | Ok `RootOf(x^20 - 20*x^3 + x - 7, 0), RootOf(x^20 - 20*x^3 + x - 7, 1), RootOf(x^20 - 20*x^3 + x - 7, 2)…` | 0.0 | 0.3 | 1 | 0 | 688 chars / 8530 B json (0.0 ms) |


### Output: Spike S2 — symplex 0.60.1 (release build, 12 CPUs)

#### 3. Pathological typed inputs (fresh child each, 2 GiB cap, 10 s deadline)

##### 3a. Huge numbers — `convert` = parse/from_tree only (symplex evaluates eagerly)

| input | result | convert ms | op ms | wall ms | peak RSS MiB | result size |
|---|---|---|---|---|---|---|
| convert `9^9^9` | Ok `9^387420489` | 0.0 | 0.0 | 2 | 0 | 11 chars / 113 B json (0.0 ms) |
| convert `2^(10^8)` | Ok `2^100000000` | 0.0 | 0.0 | 2 | 0 | 11 chars / 113 B json (0.0 ms) |
| convert `10^(10^6)` | Ok `10^1000000` | 0.0 | 0.0 | 2 | 0 | 10 chars / 112 B json (0.0 ms) |
| convert `2^1000` | Ok `1071508607186267320948425049060001810561404811705533607443750388370351051124936122493198378815695858…` | 0.0 | 0.0 | 2 | 0 | 302 chars / 339 B json (0.0 ms) |
| convert `2^1001` | Ok `2^1001` | 0.0 | 0.0 | 2 | 0 | 6 chars / 108 B json (0.0 ms) |
| convert `100000!` | Ok `100000!` | 0.0 | 0.0 | 2 | 0 | 7 chars / 88 B json (0.0 ms) |
| convert `1000!` | Ok `1000!` | 0.0 | 0.0 | 2 | 0 | 5 chars / 86 B json (0.0 ms) |
| convert `(10^6)!` | Ok `1000000!` | 0.0 | 0.0 | 2 | 0 | 8 chars / 89 B json (0.0 ms) |
| simplify `9^9^9` | Ok `9^387420489` | 0.1 | 0.4 | 3 | 0 | 11 chars / 113 B json (0.0 ms) |
| eval_decimal(30) `9^9^9` | Ok `4.28124773175747048036987115931e369693099` | 0.1 | 0.3 | 3 | 0 | 41 chars / 68 B json (0.0 ms) |
| simplify `100000!` | Ok `100000!` | 0.0 | 0.3 | 3 | 0 | 7 chars / 88 B json (0.0 ms) |
| eval_decimal(30) `100000!` | Ok `2.82422940796034787429342157802e456573` | 0.0 | 1.8 | 5 | 0 | 38 chars / 65 B json (0.0 ms) |
| simplify `2^(10^8)` | Ok `2^100000000` | 0.1 | 0.4 | 3 | 0 | 11 chars / 113 B json (0.0 ms) |
| eval_decimal(30) `2^(10^8)` | Ok `3.68466593698045876320909239098e30102999` | 0.1 | 0.4 | 4 | 0 | 40 chars / 67 B json (0.0 ms) |
| expand `(x+y+z+1)^30` (huge but fast result) | Ok `x^30 + 1037918700*x*y^11*z^18 + 1037918700*x*y^18*z^11 + 109620*x*y^26*z^3 + 109620*x*y^3*z^26 + 116…` | 0.1 | 64.7 | 217 | 16 | 144906 chars / 1761271 B json (35.1 ms) |

##### 3b. Deep nesting (default 8 MiB job stack unless stated)

| input | result | convert ms | op ms | wall ms | peak RSS MiB | result size |
|---|---|---|---|---|---|---|
| parse+convert `sin(sin(…x))` depth 1000 | Err `parse: parse error at position 515: expression nesting too deep (max 128 levels)` | 0.2 | 0.0 | 3 | 0 | - |
| parse+convert `sin(sin(…x))` depth 10000 | Err `parse: parse error at position 515: expression nesting too deep (max 128 levels)` | 0.2 | 0.0 | 3 | 1 | - |
| parse+convert `sin(sin(…x))` depth 100000 | Err `parse: parse error at position 515: expression nesting too deep (max 128 levels)` | 0.2 | 0.0 | 2 | 4 | - |
| JSON tree → from_tree, depth 100 | Ok `sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(sin(…` | 0.1 | 0.0 | 4 | 0 | 501 chars / 2128 B json (0.0 ms) |
| JSON tree → from_tree, depth 1000 | Err `bad request: recursion limit exceeded at line 1 column 2563` | 0.0 | 0.0 | 3 | 0 | - |
| JSON tree → from_tree, depth 10000 | Err `bad request: recursion limit exceeded at line 1 column 2563` | 0.0 | 0.0 | 0 | 4 | - |
| JSON tree → from_tree, depth 100000 | Err `bad request: recursion limit exceeded at line 1 column 2563` | 0.0 | 0.0 | 1 | 6 | - |
| in-job tree `sin(…x)` depth 1000: deep_convert | Ok `1` | 1.4 | 0.0 | 5 | 0 | 1 chars / 38 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 1000: deep_totree | Ok `1000` | 1.4 | 0.4 | 5 | 0 | 4 chars / 41 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 1000: deep_display | Ok `5001` | 1.3 | 0.2 | 5 | 0 | 4 chars / 41 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 1000: deep_simplify | Ok `1000` | 1.4 | 323.8 | 329 | 10 | 4 chars / 41 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 1000: deep_diff | Ok `2504499` | 0.4 | 299.8 | 302 | 13 | 7 chars / 44 B json (0.0 ms) |
| in-job tree depth 1000: deep_simplify, 512 MiB stack | Ok `1000` | 0.5 | 318.2 | 320 | 10 | 4 chars / 41 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 10000: deep_convert | Ok `1` | 3.5 | 0.0 | 5 | 1 | 1 chars / 38 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 10000: deep_totree | Ok `10000` | 3.6 | 1.2 | 6 | 0 | 5 chars / 42 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 10000: deep_display | Ok `50001` | 3.5 | 0.7 | 6 | 1 | 5 chars / 42 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 10000: deep_simplify | **Timeout** | - | - | 10001 | 14 | - |
| in-job tree `sin(…x)` depth 10000: deep_diff | **Timeout** | - | - | 10008 | 171 | - |
| in-job tree depth 10000: deep_simplify, 512 MiB stack | **Timeout** | - | - | 10001 | 14 | - |
| in-job tree `sin(…x)` depth 100000: deep_convert | Ok `1` | 32.0 | 0.0 | 34 | 0 | 1 chars / 38 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 100000: deep_totree | **Crashed** (signal 6 (SIGABRT)) | - | - | 565 | 60 | - |
| in-job tree `sin(…x)` depth 100000: deep_display | Ok `500001` | 112.0 | 22.1 | 140 | 48 | 6 chars / 43 B json (0.0 ms) |
| in-job tree `sin(…x)` depth 100000: deep_simplify | **Timeout** | - | - | 10002 | 56 | - |
| in-job tree `sin(…x)` depth 100000: deep_diff | **Timeout** | - | - | 10009 | 218 | - |
| in-job tree depth 100000: deep_simplify, 512 MiB stack | **Timeout** | - | - | 10002 | 56 | - |
| in-job tree depth 100000: deep_totree, 512 MiB stack | Ok `100000` | 34.6 | 17.8 | 57 | 79 | 6 chars / 43 B json (0.0 ms) |
| in-job tree depth 1500: deep_simplify (memory-flat candidate) | Ok `1500` | 0.9 | 413.2 | 416 | 10 | 4 chars / 41 B json (0.0 ms) |
| in-job tree depth 2000: deep_simplify (memory-flat candidate) | Ok `2000` | 0.8 | 430.4 | 433 | 10 | 4 chars / 41 B json (0.0 ms) |
| in-job tree depth 3000: deep_simplify (memory-flat candidate) | Ok `3000` | 1.2 | 1070.0 | 1072 | 11 | 4 chars / 41 B json (0.0 ms) |
| expand `((x+1)^2+1)^2…` depth 5 | Ok `x^32 + 32*x^31 + 512*x^30 + 5440*x^29 + 43048*x^28 + 269920*x^27 + 1393728*x^26 + 6082752*x^25 + 228…` | 0.0 | 0.4 | 2 | 0 | 520 chars / 5381 B json (0.0 ms) |
| expand `((x+1)^2+1)^2…` depth 8 | Ok `x^256 + 256*x^255 + 32768*x^254 + 2796032*x^253 + 178913600*x^252 + 9157085952*x^251 + 390470631936*…` | 0.0 | 28.6 | 32 | 0 | 20030 chars / 59387 B json (0.3 ms) |
| expand `((x+1)^2+1)^2…` depth 10 | Ok `x^1024 + 1024*x^1023 + 524288*x^1022 + 178956288*x^1021 + 45812286720*x^1020 + 9382142618624*x^1019 …` | 0.0 | 1158.3 | 1178 | 685 | 296210 chars / 453839 B json (4.1 ms) |
| expand `((x+1)^2+1)^2…` depth 12 | **Crashed** (signal 6 (SIGABRT)) | - | - | 5399 | 1898 | - |


