# Spike S4 — build times and Windows

- **Date:** 2026-12-03
- **Toolchain:** Rust 1.100.1 on both systems; symplex `=0.60.1`, eframe 0.38.
- **Machines:**
  - **Linux:** the dev machine. Intel i7-9750H (6 cores, 12 threads), 62 GiB, CachyOS. Default
    linker; no mold, no sccache.
  - **Windows:** a VirtualBox VM **on the same host**. 4 vCPUs, 8 GiB, Windows 11 Pro, MSVC Build
    Tools 2022 (VC 14.44.35207), Windows SDK 10.0.26100.0. Defender real-time scanning is **on**,
    with `C:\Users\idaho` excluded; that covers the clone, the cargo registry and `target/`.
  - The Windows numbers are a 4-vCPU VM's, **not comparable to bare metal**. They are an upper
    bound for a typical Windows laptop.
- **Code:**
  - `spikes/s2-cancel/` is now cross-platform. Its Windows code uses `windows-sys` 0.61 and a
    little `unsafe`, which is fine in a throwaway spike.
  - New in S4: `just spike s2-cancel --orphan`, an automated check that workers exit when their
    parent dies.
  - Build times come from the recipes `just build`, `just test acas-expr` and `just spike-build`.
- **Verdict: PASS.**
  - A leaf crate rebuilds in **0.4 s** on the dev machine (target < 10 s).
  - symplex and the egui app build on Windows with plain MSVC.
  - Every Windows item S2 left open is measured: spawn cost, kill, cancel, children exiting when
    the parent dies, and a Job Object memory cap.

## 1. Method

- **Clean build:** `just clean` or `just spike-clean <name>`, then one build. Debug unless marked;
  each spike's debug build was run with `--timings`.
- **Incremental build:** a **real edit**. A script inserts `std::hint::black_box(<random>u32);` as
  the first line of a function, builds, then reverts with `git checkout`. This is repeated 3 times,
  plus one run that only touches the file (the relink floor).
  - Functions edited: `lex` in `crates/acas-expr/src/lexer.rs`, `main` in
    `spikes/s1-symplex/src/main.rs`, `ui` in `spikes/s3-render/src/app.rs`.
- **Timing:** cargo's own `Finished … in X` line. It works on both systems; no timer tool needed.
- **No overlap:** the Linux and VM runs never overlapped, because they share the host.
- **Scripts:** kept out of the repo, since they are one-off. Their logic is the method above.

## 2. Build times

### Clean builds

| target | Linux (12 threads) | Windows VM (4 vCPUs) |
|---|---|---|
| `acas-expr` library (`just build`) | 2.9 s | 30 s |
| `acas-expr` tests compile (after the library) | 6.3 s | 50 s |
| `s1-symplex` debug (a crate on symplex) | 45 s | 2 m 58 s |
| `s1-symplex` release | 1 m 50 s | 4 m 38 s |
| `s3-render` debug (egui app) | 57 s | 3 m 14 s |
| `s3-render` release | 2 m 20 s | 5 m 47 s |

Slowest units in the clean debug builds on Linux (`--timings`):
- **symplex: 38.8 s**, about 85 % of the `s1-symplex` build. The next slowest are `zerocopy`
  (3.2 s) and the `syn` versions (≤ 2.9 s).
- **`s3-render`:** `read-fonts` 26 s, `vello_cpu` 26 s, `x11rb-protocol` 24 s, `naga` 23 s,
  `zbus` 17 s, `ash` 16 s. These are the eframe/wgpu stack and run in parallel.

### Incremental builds (debug, real one-line edit)

Each Linux cell shows the 3 edits, then the touch-only run in brackets:

| target | Linux (3 edits) [touch] | Windows VM median (range) [touch] |
|---|---|---|
| `acas-expr` library | 0.57 / 0.38 / 0.38 s [0.38] | 1.5 s (0.7–2.7) [1.0] |
| `acas-expr` tests | 1.03 / 1.21 / 1.06 s [0.97] | 5.4 s (5.4–10.2) [5.4] |
| `s1-symplex` (on symplex) | 0.79 / 0.46 / 0.48 s [0.48] | 3.8 s (3.4–13.9) [3.0] |
| `s3-render` (egui app) | 2.22 / 1.88 / 2.61 s [2.29] | 9.2 s (8.8–33.7) [9.4] |

Observations:
- **Target met with a wide margin on Linux.** Even the egui app rebuilds in under 3 s. A real
  edit costs about the same as a touch, so **linking dominates** incremental builds.
- **Depending on symplex adds nothing to incremental builds**, but about 40 s to a clean build
  (symplex itself).
- **Windows: the first edit after a clean build is 2–4× slower** than the next ones (s3: 34 s,
  then 9 s). This was not investigated; first-use costs of the incremental cache or of the
  linker are likely.
  - After that first edit, every Windows incremental build is under 10 s, even on the VM.
  - The egui app (9 s) sits right at the edge. `link.exe` is the likely cost, since edit ≈ touch.
    Options if it bites later: `rust-lld` for MSVC, or a smaller debug-info setting. Not
    measured.
- Disk: `target/` (workspace) 0.7 GiB; `s1-symplex` 1.2–1.4 GiB; `s3-render` 4.2–4.4 GiB, debug
  plus release. Similar on both systems.

## 3. Windows toolchain requirements

- **MSVC Build Tools 2022**, with the "Desktop development with C++" VC tools and the Windows SDK.
- rustup with the target `x86_64-pc-windows-msvc`; the version is pinned by `rust-toolchain.toml`.
- `just`. Recipes run in Windows PowerShell (`windows-shell`); Git's bash is not used.
- Nothing else. symplex (it has a build script) and the eframe/wgpu stack build with plain MSVC.
  No C dependencies, no CMake, no extra system libraries.
- **From Linux:** `rustup target add x86_64-pc-windows-msvc` allows a **type-check**
  (`just spike-check-win <name>`), including symplex's build script. Linking needs Windows.
- **PowerShell note:** over SSH, cargo's progress lines on stderr become `NativeCommandError`
  records, and the command exits with code 1 even when the build succeeds. Redirect output
  (`*> log`) and read cargo's `Finished` line, not the exit code.

## 4. Engine worker on Windows (S2 follow-up)

Run: `just spike s2-cancel` and `just spike s2-cancel --orphan`, on the VM. Linux values are from
the S2 report, except the `--orphan` rows, which are new in S4.

| measurement | Windows VM | Linux |
|---|---|---|
| cold start: spawn + first job, median of 5 | 11.0 ms (min 9.2) | 1.8 ms |
| warm, per small request (child) | 1.66 ms | 0.12 ms |
| same request in-process | 0.17 ms | 0.05 ms |
| timeout on a 10 s job (deadline 300 ms): late / kill + reap | 0.5 ms / 6.0 ms, process gone | 0.1 ms / 0.5 ms |
| cancel at 300 ms: late / kill + reap | 12.7 ms / 5.4 ms, process gone | 2.4 ms / 0.3 ms |
| allocate 2 GiB under a 1 GiB cap | **Crashed, exit code `0xC0000409`** (Job Object) | `SIGABRT` (`prlimit --as`) |
| panic in a job | caught in the child; worker keeps running | same |
| memory-growing job (cyclic-5) stopped at 1 s: thread model | 47 → 163 → 264 MiB (at stop, +5 s, +10 s) | 78 → 251 → 281 MiB |
| same, process model | killed, memory released | same |

Notes on the table:
- `0xC0000409` is `STATUS_STACK_BUFFER_OVERRUN`. It is how an aborting Rust process exits on
  Windows (`__fastfail`), here after an allocation failed against the job's limit.
- Thread vs process scenarios (A, B, E) gave the same picture as on Linux:
  - The requester always got control back within 21 ms; the criterion is 100 ms.
  - Quick jobs after a stop took 1–6 ms, respawn included.
- **The "UI ticker" in the thread scenarios overslept 10–17 ms on Windows** (≤ 0.5 ms on Linux).
  This is probably Windows' default 15.6 ms timer tick, not real UI lag; not proven.
- Abandoned threads (D): with 8 jobs on 4 vCPUs the CPU was saturated (378 %), and quick jobs
  slowed to 9–15 ms.

### Parent death (`--orphan`, new in S4)

How the test works:
- A middle process spawns a worker and is then killed hard: `SIGKILL` on Linux,
  `TerminateProcess` on Windows.
- The worker is polled every 10 ms for up to 5 s.
- 5 tries for each combination of idle/busy worker and with/without a memory cap.

| worker | cap | Linux: exited, median (max) | Windows VM: exited, median (max) |
|---|---|---|---|
| idle | none | 5/5, 11.0 ms (11.0) | 5/5, 5.6 ms (7.8) |
| idle | `prlimit` / Job Object kill-on-close | 5/5, 10.9 ms (11.0) | 5/5, 5.4 ms (7.6) |
| busy | none | 5/5, 10.4 ms (10.6) | 5/5, 5.6 ms (6.1) |
| busy | `prlimit` / Job Object kill-on-close | 5/5, 10.5 ms (10.5) | 5/5, 5.2 ms (6.0) |

Notes:
- The Windows values are from the run in the pushed clone. An earlier scratch run gave medians of
  1.6–6.5 ms.
- **No worker was ever left over.**
- The worker exits because its stdin reaches EOF; the reader thread then exits the process. That
  is enough on both systems, idle or busy.
- The Linux times are bounded by the 10 ms poll: workers were gone at the first check after the
  kill.
- The ~1.2 s delay for one busy child in the manual S2 test did not occur again.

## 5. What this means

- **Build times are not a risk** for the planned crate layout on Linux. Keep symplex in one crate
  (`acas-symplex`) so the 40 s it costs is paid only on clean builds.
- **Windows needs only MSVC**; no extra build system. A Windows debug cycle is around 2–10 s on a
  small VM. If the app's link time grows, `rust-lld` is the first thing to try.
- **For ADR 0011** (no decision change; owner to confirm):
  1. **The child-process worker works on Windows.** Spawn costs about 10 ms and a request about
     1.7 ms (VM), and a kill takes about 6 ms. These figures are ≈ 5–10× Linux but still tiny.
     A warm worker kept ready, as already planned, hides the spawn.
  2. **Children exit with the parent on both systems** through stdin EOF alone. A Job Object is
     **not needed** for this.
  3. **A hard memory cap is possible on Windows** with a Job Object (`JOB_OBJECT_LIMIT_PROCESS_MEMORY`).
     It costs a `windows-sys` dependency and about 50 lines of `unsafe` FFI. The workspace forbids
     `unsafe`, so that code would need an exception or a small audited crate. It caps
     **committed memory**, whereas Linux `prlimit --as` caps **address space**. Both end the
     worker with an abort that the app sees as a crash.
     Recommendation (Proposed): keep the cap optional and out of v1, as ADR 0011 says. Kill on
     timeout/cancel already bounds memory.
  4. The spike assigns the job to the child right after spawning it, so there is a short window
     in which the child runs uncapped. A product version should create the child suspended, or
     have the worker apply the cap to itself at startup.

## Appendix — Windows run of `just spike s2-cancel` (VM, scratch copy, 2026-12-03)

Release build: 4 m 55 s.

```
# Spike S2 — symplex 0.60.1 (release build, 4 CPUs)

## 1. Child-process worker basics
| process behind `prlimit` wrapper after first job (/proc/pid/comm) | `n/a` |
| cold: spawn + first job, median of 5 | 11.0 ms (min 9.2) |
| warm: per small request, child (avg of 200) | 1.661 ms |
| same request in-process (avg of 200) | 0.169 ms |

| spin 10 s, deadline 300 ms | Timeout | 0.5 ms | 6.0 ms | true |
| spin 10 s, cancel at 300 ms | Cancelled | 12.7 ms (returned at 318 ms) | 5.4 ms | true |
| allocate 2 GiB under a 1 GiB cap | Crashed (exit code 0xC0000409) | - | - | - |
| panic in job (job thread inside the child) | Err `panic: deliberate panic in job 1` | - | - | - |

## 4–5. Thread worker vs child-process worker
| A deadline 1 s | thread | Timeout | 9.7 ms | bernoulli 1.5 ms, modgcd 1.6 ms, expand 0.6 ms | 15.5 ms |
| A deadline 1 s | process | Timeout | 8.6 ms (+ kill 1.8 ms) | bernoulli 6.1 ms, modgcd 2.8 ms, expand 1.2 ms (incl. respawn) | 1.5 ms |
| B cancel at 300 ms | thread | Cancelled | 16.5 ms | bernoulli 3.2 ms, modgcd 5.0 ms, expand 1.4 ms | 1.0 ms |
| B cancel at 300 ms | process | Cancelled | 20.9 ms | bernoulli 5.6 ms, modgcd 1.9 ms, expand 0.9 ms (incl. respawn) | 2.4 ms |
| E panic in job | thread | Panicked | - | bernoulli 1.1 ms, modgcd 1.5 ms, expand 0.7 ms | - |
| E panic in job | process | Err `panic: deliberate panic in job 1` | - | bernoulli 1.6 ms, modgcd 1.8 ms, expand 0.7 ms (same worker) | - |

### D. Abandoned threads
| 1 | 10.2 s | 118 % of one core (12.1 s CPU in 10.2 s) | 14 | bernoulli 7.7 ms, modgcd 10.3 ms, expand 3.8 ms | 14.9 ms |
| 2 | 8.9 s | 211 % of one core (18.7 s CPU in 8.9 s) | 19 | bernoulli 2.0 ms, modgcd 2.6 ms, expand 1.1 ms | 12.0 ms |
| 4 | 10.1 s | 381 % of one core (38.6 s CPU in 10.1 s) | 28 | bernoulli 3.9 ms, modgcd 5.5 ms, expand 3.0 ms | 10.0 ms |
| 8 | 21.7 s | 378 % of one core (82.3 s CPU in 21.8 s) | 45 | bernoulli 14.0 ms, modgcd 15.2 ms, expand 9.5 ms | 16.9 ms |

### Memory-growing job (cyclic-5 system) stopped after 1 s
| thread (abandoned, app process) | 47 MiB | 163 MiB | 264 MiB |
| process (killed) | 54 MiB peak | process gone | process gone |
```
