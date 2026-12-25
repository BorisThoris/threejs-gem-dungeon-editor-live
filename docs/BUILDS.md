# Consecutive Ether builds

Run from the checkout root in the VM with your usual LANE. The checkout name is the default.
Use Python 3.11+, Git, Cargo, Node 22 and npm. No install step or background service is needed.

| Task | Command |
| --- | --- |
| Check the latest edit while saving often | `npm run build:preview -- gem_core` |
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
