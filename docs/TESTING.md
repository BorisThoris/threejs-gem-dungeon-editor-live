# Testing Ether

Protect a player's run first. A save must resume, a floor must have a way out, a replay must agree on every machine, and no grain may disappear. Write the smallest deterministic case that would have caught the bug. Keep the seed or tape that broke. A passing sample says nothing about the frequency of a rare event.

## Which command to use

Run from the workspace root with Python 3, Node 22 and Rust. In the shared Linux VM use your usual LANE. The launcher finds the shared heavy command, or uses GEM_RUN as a command prefix. Another checkout can run the same commands with Cargo alone as the build tool. Add `-- --dry` to an npm command without arguments to inspect it.

| Work | Command | What it proves |
|---|---|---|
| Prose only | No test job | Read the changed instructions and verify links |
| Small edit | `npm run test:case -- passage a_stair_walled_off_is_not_a_way_on` | One exact core case. Add `--full` for every seed in this case |
| Working tree | `npm run test:changed -- --base HEAD --dry` | Inspect uncommitted changes including new files. Drop --dry to run |
| Handoff | `npm run test:changed` | Since the merge base with join/train, or pass --base REF. Run known regressions too |
| Cross-system smoke | `npm test` | Five explicit cases for conservation, floor fingerprint, replay, save and a bot checkpoint |
| Red suite | `npm run test:red -- path/to/suite.log --dry` | Review recorded failures, then drop --dry. Replays exact core integration cases with all seeds |
| GPU admission | `npm run test:gpu -- --probe` | On the shared VM, check the VRAM guard, temperature, load and real headless WebGL renderer before navigation. No game build needed |
| Graphics change | `npm run test:gpu` | Play five seconds on the 3090 from fresh dist/. Use --phone or --yard for the relevant path |
| Framework edit | `npm run test:policy` | Scheduling, selection, timeouts, worker rules and harness failures without compiling the game |
| Integrated group | `LANE=merge npm run test:group` | Quick workspace suite once per combined revision |
| Release | `LANE=merge npm run test:release` | Manual full Rust suite. Separately verify web, device, graphics and paired bot comparisons |

For a separate browser play measurement, use the hardware-verified `scripts/check-web.mjs` command with `--yard --warmup 25 --seconds 20`. The clock starts on the first submitted frame after the shell enters play. The measurement skips the warmup and uses browser time between subsequent submissions. Capture follows the timed window. Keep the viewport, backend and seed fixed when comparing `--quality 1` (Full) with `--quality 3` (Coarse).

For manual startup, time the first window submission and first control separately. The `loaded` line can mark a title or a covered transition. The diagnostic tour waits for a submitted HUD frame with the transition clear, then checks movement after W. [Browser diagnostics](DIAGNOSTICS.md).

An exact run must print the expected pass. Zero matches, a missing binary, a deferred assertion and a crashed child cannot certify a case. In the quick suite a test that defers part of its work is listed as deferred. The full suite runs timing cases separately and fails on unexpected deferrals. Ignored research and report programs stay manual. Never set GEM_RENEW during verification.

The changed selector uses offline Cargo metadata. It maps integration files directly and checks the package for a changed source module. A same-named integration file is a starting point. Resolve other consumers explicitly, especially when touching a common type. Use `node scripts/check.mjs --base HEAD --dry` for dependency reach, shared files, script tests, clippy and web checks. Exit 3 means the selection is incomplete. Exit 75 from the VM means a lane is busy or a queued revision moved. A change to uncommitted files can still invalidate a result.

## How to write a test

Use the test-only workspace dependency `gem_asked` under `[dev-dependencies]`. Keep the simulation and shipped builds independent of the test framework.

- **Pinned regression** — Test the exact seed, save or tape every time. Include seed, depth and step in a failure. Never sample away a known failure.
- **Independent law** — Use `gem_asked::seeds(n)` or `among(start..end)`. Quick mode asks about one in twenty, with a minimum of four where available. Full mode visits the original range in order. Each selected input gets the same assertion.
- **Parallel inputs** — Use `gem_asked::map(inputs, check)`. It yields one result per input in order and propagates panics. The inputs decide the population. Never nest maps, create another pool or size work from machine core count.
- **Share or mean** — Require `gem_asked::all("specific population and reason")` for assertions needing the whole population. Keep per-input checks active in the quick pass. Do not loosen a release threshold or divide a sample by the full population.
- **Wall time** — Use `if !gem_asked::clock() { return; }` at the start. Keep a separate correctness case. The manual suite runs the timing case alone after other programs finish. Measure on a quiet machine before attributing a regression to code.

For example, the same test can cover a law on every sampled floor and a rate across the original population.

```rust
let outcomes = gem_asked::map(gem_asked::seeds(200), |seed| {
    let floor = make_floor(seed);
    assert!(reachable(&floor), "seed {seed}");
    has_shortcut(&floor)
});
if gem_asked::all("shortcut frequency over 200 floors") {
    assert!(outcomes.iter().filter(|v| **v).count() >= required_shortcuts);
}
```

The example uses placeholder game functions. See `crates/core/tests/yard.rs` for runnable code. Reuse an existing integration file where possible. Each additional binary costs compilation and linking.

## Cost and reporting

- Aim for two minutes of service time while editing, five at handoff and ten per quick group. Report waiting and building separately. These are targets. Never report a timeout as a pass.
- A handoff selects at most eight integration files. Core files in `scripts/test-long.txt` or recorded at 60 seconds or more in `target/suite-times.json` require named cases. For a new slow file, split the cheap invariant from the population check and update the list if still needed.
- The quick suite caps the worker budget at four and full at eight. Both default to four. Set CARGO_BUILD_JOBS lower on a constrained host. Each program divides its allowance between harness cases and map workers. The map uses one worker by default and at most four. For a release on a machine kept free for it, the merge lane may say GEM_SUITE_WIDE=5: so many full programs of four workers run side by side, six at the most while four GB of memory stay free, with an hour each. What measures time still runs alone at the end. The repository audit rejects direct thread pools in integration sources. It is a source check, not an operating system limit.
- In the shared queue a team's test job is stopped after five minutes with exit 124, which is no pass. Longer work says SLOW=1 and names its cases. It waits in a line of its own and uses one of the two test places.
- Test programs have a three-minute quick timeout and a thirty-minute full timeout. Inspect the failed program before rerunning. The manual workflow stays dispatch-only. Do not launch another whole suite in a second checkout.
- Review the suite's slowest programs and the quick and full timing files separately. Only full runs update the bot baseline. In the shared queue, .tested/queue.tsv records epoch, team, phase, seconds waiting, seconds running and exit status. Report revision, dirty state, exact command, failures, passes, reused results, deferred and unrun work.
- Keep gameplay, save and tape checks on the real Rust simulation. Use gpuq for GPU work, verify the NVIDIA RTX 3090 before capture and abort on software rendering. Keep rendering and browser tests out of the default loop. Consider compute shaders for batches already resident on the GPU only after end-to-end measurement and exact comparison against a CPU reference.

## Spend less CPU per case

1. Reproduce the smallest failure first. Run `npm run test:repro -- Lab 41 60` for one mode, seed and step limit. The fuzzer replays the inputs, checks the marks, tries to shrink a reproducible fault and returns failure on a fault. Keep the printed operation sequence and seed. The time limit for shrinking starts at launch. A clean replay cannot clear a different mode or seed.
2. Keep independent assertions. When several laws read the same floors, use `gem_asked::inspect(worlds, [law_one, law_two])`. Each law returns `Result<(), String>` with seed and floor in the error. Cache only the small result array in a test-binary `OnceLock` and give each law a named test. The next floor replaces the previous one. See `crates/core/tests/secrets.rs`.
3. Give mutations private state. Clone a small, fixed fixture or reload a checkpoint. Bound every cache by construction. Never cache the generator output in a test that checks whether two independent generations agree. Compare old and new fixtures with tape sums and the actual observations, as in `nature.rs`. Preserve the summation order for floating-point populations.
4. Track only what can change. Reuse scratch vectors, index room membership once, compare iterators directly and reuse navigation fields only while both the destination and obstacle mask match. End an event wait as soon as the asserted outcome is irreversible. Keep the original duration when the assertion covers the whole interval.
5. Update `scripts/test-impact.json` with a mechanic's source or asset patterns and exact regression cases. Use `npm run test:changed -- --base HEAD --red-log path/to/suite.log --dry` to include relevant past failures. These run with all seeds. Resolve every unknown path, including consumers of shared code. Keep full suites manual.

### Measure and enforce a cost limit

On Linux with glibc, use one of these from the root. The first command makes a new report. Pass its path as the baseline for the same case after the edit.

```bash
npm run test:cost -- core/tape/every_part_of_the_world_is_counted --repeat 3
npm run test:cost -- core/tape/every_part_of_the_world_is_counted --baseline target/ether-costs/REPORT.json
npm run test:cost -- --new HEAD --dry
```

Each sample gets its own libtest process and one worker. Reports contain medians for elapsed time, child CPU time, peak RSS and glibc malloc, calloc and realloc calls. Those include process startup and instrumentation. Compile and queue time are separate. The optional `gem_core/test-costs` feature counts world arrivals, floor generation requests and simulation steps. Clones do not count as arrivals. The first instrumented build can be expensive. Use `--basic` to reuse regular builds and omit simulation counters. Compare like modes on the same host. An isolated measurement pays for its own cold fixtures, so also time normally grouped cases before changing the suite.

The changed command runs the basic gate for newly detected non-ignored integration functions. Discovery scans literal Rust test attributes in top-level integration files. Name macro-generated cases explicitly. Unit tests, ignored reports and removed or renamed modules need separate review. Select up to twelve cases at a time. Reports go to `target/ether-costs` unless given a new `--out` path. Copy a baseline worth keeping outside target before cleanup.

The initial ceilings and noise allowances live in `scripts/test-cost.json`. A metric fails if it exceeds its ceiling or the matching baseline times 1.35 plus its allowance. A new case without a baseline gets the ceiling only. These are review limits for focused tests. Split a costly sample or move population work behind an explicit full check. Keep its original assertions. A timeout, missing measurement, changed checkout or partial result cannot establish a baseline. Use `--full` for all seeds in a named case. Timing-only cases belong in the manual suite.

### Compare captured images

Use `npm run test:pixels:simd -- before after output` on Linux x86-64 with g++ and Node headers. This compares existing RGBA data. All rendering still requires the approved GPU. For CUDA use `npm run test:pixels -- before after output` through the VM guard. It requires the RTX 3090 and WSL CUDA driver. Both commands return 1 for a difference. Omit the directories for equivalence checks and two timing passes. The portable picture comparator remains available.

The CUDA kernel processes at most 4,194,304 pixels at once. Transfers and context startup cost time. In two local batches of 3,686,400 pixels, SIMD took 2.53 and 2.07 ms and CUDA took 5.29 and 3.61 ms including copies, before image decoding or reports. CUDA startup and small checks took another 332 ms. Prefer SIMD for host buffers. Keep the simulation, save and replay oracle on the CPU.

### Evidence and limits

On the shared VM, two runs per version of the same quick cases against base `2dfd8d3c7` gave these mean wall times. Each program ran with one harness thread and one seed worker. The two versions ran consecutively under changing host load. These measurements exclude compilation and waiting.

| Cases | Before | After |
|---|---:|---:|
| Three read-only secrets laws together | 8.70 s | 2.54 s |
| Tape world coverage | 0.92 s | 0.24 s |
| Save with effects in flight | 0.39 s | 0.28 s |
| No wreck is a dead end | 72.44 s | 57.19 s |
| Combined | 82.45 s | 60.25 s |

Combined child CPU time fell from 84.17 to 61.45 seconds. Passage accounts for most remaining time in this sample. Measure the exact case before changing gameplay. The sample does not predict full-suite speed.

Keep the shared incremental release profile. On the same gem_core objects, two relocatable links with two threads took 0.32 and 0.24 s with LLD and 0.47 and 0.50 s with mold. This only tests partial linking. Avoid a second daily profile for PGO or non-incremental compiler caching. Use the existing grouped harness to share setup. Reserve Linux perf sampling and Valgrind DHAT for a single reproducible case. DHAT distorts elapsed time, so never use it to set wall-time budgets.

## Installing a shared Linux queue

The owner's VM already has a queue. Leave it running. The files in scripts/queue are the source for a new Linux host with Bash, GNU coreutils, flock and Git. All worktrees must use the same directory. From the repository root, initialize an **empty** location once.

```bash
(
  set -e
  q="$HOME/repos/gem-dungeon-wt"
  mkdir -p "$HOME/repos"
  mkdir "$q"
  mkdir "$q/.tested" "$q/.queued"
  install -m 755 scripts/queue/{heavy,run-test} "$q/"
  install -m 644 scripts/queue/test-policy "$q/"
  install -m 755 scripts/queue/cargo "$q/.queued/cargo"
  install -m 755 scripts/test-ether.py "$q/test-ether"
  install -m 644 scripts/test-long.txt "$q/.long"
  echo 24 > "$q/.cap"
)
```

Run `npm run test:policy` from the repository. Set LANE to a stable team name. Use the npm commands above or prefix Cargo with `~/repos/gem-dungeon-wt/heavy`. The queue also reads the checkout's test-long.txt. Its fallback list protects older branches. The host can supply optional say, sweep and agent-wt tools. Queue state, locks and logs stay outside Git. Adjust .cap and the disk check in heavy for a different machine. The defaults assume the owner's 32 threads, 24 GiB VM and a disk usage ceiling of 750 GiB. Keep updates coordinated with other worktrees and never replace a live lock directory.
