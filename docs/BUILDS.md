# Consecutive Ether builds

Run from the checkout root in the VM with your usual LANE. The checkout name is the default.
Use Python 3.11+, Git, Cargo, Node 22 and npm. No install step or background service is needed.

| Task | Command |
| --- | --- |
| Check the latest edit while saving often | `npm run build:preview -- gem_core` |
| Check selected tests and the capture example together, without linking | `npm run build:preview -- gem_core beds generation --capture` |
| Check this particular revision | `npm run build:check -- gem_matter` |
| Compile one package | `npm run build:package -- gem_render` |
| Compile a named viewer | `scripts/ether-build exec cargo build -p gem_dungeon --example capture --features look` |
| Exercise one test | `scripts/ether-build exec cargo test -p gem_core --test generation -- the_same_seed_is_the_same_floor_everywhere --exact` |
| Inspect the shared queue | `npm run build:stats` |
| Exercise the build rules without a real queue slot | `npm run build:policy` |

Skip a separate check if the next step already compiles the package. Check for an actual named pass.
Held, filtered, cached and unrun tests are distinct. Reserve full suites and ship/web packaging for their gates.
For shader or loose asset changes, reuse the matching look viewer with `--from .`. Rebuild on Rust changes.
Use the isolated headless capture procedure, gpuq and a verified RTX 3090 for rendering only.

## What runs

The daily commands use locked release builds. The Linux VM shares the existing
`~/repos/gem-dungeon-wt/heavy` queue, including its warming, load, memory, disk, lane and test limits.
Do not wrap these commands in heavy again. The change checker and web build discover that same gate.
An explicit GEM_RUN remains authoritative. Outside the VM the standalone daily commands use at most
four Cargo workers. The repository Cargo default is four jobs. The shared queue may set its own budget.

Preview is for a save loop. One request at a time per checkout, lane and package can enter the queue.
An identical pending preview keeps its queue position. New edits replace waiting previews. An admitted compiler is allowed to finish. Explicit checks, builds
and tests never replace one another. The wrapper validates HEAD and changed inputs before Cargo starts
and before reporting success. Inputs include the workspace manifests, lock, toolchain, .cargo, crates,
assets and scripts. Ignored files, external tools and environment changes require a fresh request.
Cargo decides which artifacts can be reused. No second compiler cache or copy of the game is created.

Exit 75 means a duplicate or superseded preview, changed inputs or busy lane. Use the newest result or replan.
Exit 2 from the guard means an invalid configuration or request. Keep each target and build directory
under its own checkout. Avoid extra profiles and Rust flags. Real compiler failures retain their status.
The guard covers these entry points. Bare Cargo and other direct calls to heavy bypass the guard.
A pre-existing suite or script running inside the queue keeps its own admission.

## Measure before tuning

Compare the same edit and profile at least twice per variant with similar machine load. Check an unchanged
repeat, one small source edit and a quick series of saves. For a compile breakdown add `--timings` to
a guarded Cargo build. For unexpected rebuilds set `CARGO_LOG=cargo::compiler::fingerprint=info`.
Keep the master warm through agent-wt at integration. Never share writable targets or clean another job.

The wrapper reports elapsed time including admission, child CPU seconds and largest child RSS on Linux.
RSS is not simultaneous memory use. Stats summarize completed phases in the live queue log, separating
success counts from total attempts. A test can have two phases. Queue medians and run medians are
independent. Include failures, disk growth and game behavior when deciding whether to keep a change.

## Find the slow step

Start with `npm run build:stats -- --minutes 30`. Add `--lane NAME` to isolate your jobs.
The numbers describe completed phases. If waiting dominates, combine related targets into one
request and use preview for edits still in progress. Do not start a copy in another checkout.
A slow compile and a slow test need different fixes.

* **Compiler.** Add `--timings` to the build or test command. Read the timestamped
  report linked by the **first** Cargo invocation. The queue first compiles with
  `--no-run`, then starts tests. The second report can be empty because all targets are fresh.
  Inspect the longest dependency chain before changing the compiler profile. For an unexpected
  rebuild, set `CARGO_LOG=cargo::compiler::fingerprint=info` on that command.
* **Test execution.** A named case using `gem_asked::map` can now use up to four workers
  via the wrapper. The normal shared runner runs one such case at a time. An explicit
  `--test-threads=N` reduces the available workers per case. Set `GEM_TEST_WORKERS=1`
  for a serial comparison, or lower `CARGO_BUILD_JOBS` to cap the total. Group and release
  keep their own budgets. Each input must be independent. Collect in seed order, then
  sum and check thresholds in that same order. Keep all original seeds.
* **Repeated work.** Count generated candidates, accepted floors and initialized worlds separately.
  Reject an impossible footprint before furnishing it. Reuse an immutable start only after
  checking it against independently opened worlds. A raw generated floor can differ from the
  opened one. Compare exact state and check the same save after a step.
* **Tool choices.** The daily profile already uses incremental compilation. sccache cannot
  cache those invocations or final links. Keep the warmed checkout and inspect actual Cargo
  invalidations before adding another cache. Use the GPU for the game's rendered checks.
  The simulation, compiler and seed loops run on the CPU.

### Reproduce a worker comparison

Use one unchanged checkout, a warmed target and the same machine load. The following
runs one named population test four times. Compare libtest time separately from the
wrapper's total elapsed and child CPU time. Require one actual pass each time.

```bash
for n in 1 4 4 1; do
  GEM_FULL=1 AGAIN=1 RUST_TEST_THREADS=1 GEM_TEST_WORKERS="$n" \
    scripts/ether-build exec cargo test -p gem_core --test nature \
    a_floor_is_wet_here_and_hot_there -- --exact --nocapture || break
done
```

On the Ryzen 9950X3D in WSL, revision `ecdfee7ee`, the 900-floor test took 11.10 and
10.60 seconds with one worker, 2.67 and 2.86 with four. Mean child CPU time including Cargo
was 11.20 and 10.95 CPU seconds respectively. The 3.9× ratio applies to that test.
On a separate integration build, Cargo recorded 71.8 seconds for gem_core, 4.7 seconds
for the slowest integration test binary and 0.06 seconds for the warm second invocation.
A faster seed loop does not shorten that compiler step.

References include [Cargo timings](https://doc.rust-lang.org/cargo/reference/timings.html),
[Cargo integration test targets](https://doc.rust-lang.org/cargo/reference/cargo-targets.html#integration-tests),
[Rust test threads](https://doc.rust-lang.org/book/ch11-02-running-tests.html),
[Cargo profiles](https://doc.rust-lang.org/cargo/reference/profiles.html#incremental)
and [sccache Rust limitations](https://github.com/mozilla/sccache/blob/main/docs/Rust.md#known-caveats).
