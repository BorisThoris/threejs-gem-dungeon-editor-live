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
- The quick suite caps the worker budget at four and full at eight. Both default to four. Set CARGO_BUILD_JOBS lower on a constrained host. Each program divides its allowance between harness cases and map workers. The map uses one worker by default and at most four. The repository audit rejects direct thread pools in integration sources. It is a source check, not an operating system limit.
- In the shared queue a team's test job is stopped after five minutes with exit 124, which is no pass. Longer work says SLOW=1 and names its cases. It waits in a line of its own and uses one of the two test places.
- Test programs have a three-minute quick timeout and a thirty-minute full timeout. Inspect the failed program before rerunning. The manual workflow stays dispatch-only. Do not launch another whole suite in a second checkout.
- Review the suite's slowest programs and the quick and full timing files separately. Only full runs update the bot baseline. In the shared queue, .tested/queue.tsv records epoch, team, phase, seconds waiting, seconds running and exit status. Report revision, dirty state, exact command, failures, passes, reused results, deferred and unrun work.
- Keep gameplay, save and tape checks on the real Rust simulation. Use gpuq for GPU work, verify the NVIDIA RTX 3090 before capture and abort on software rendering. Keep rendering and browser tests out of the default loop. Consider compute shaders for batches already resident on the GPU only after end-to-end measurement and exact comparison against a CPU reference.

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
