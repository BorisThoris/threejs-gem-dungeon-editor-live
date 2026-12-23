# Working on Gem Dungeon

Read `ARCHITECTURE.md` first. The rule that matters most is **one owner per fact**: numbers live in
`crates/core/src/tuning.rs`, content in `data.rs`, figures in `crates/matter`, surface
and icon names in `crates/art/src/lib.rs`. The
renderer, sound and interface read the `World`; only the simulation writes it.

- `cargo test --workspace --release` runs everything that needs no graphics card. Playthroughs in
  `crates/core/tests/playthrough.rs` have a bot finish whole runs through the same inputs a person has: if a rule change
  makes the dungeon impossible, that is where it shows.
- To look at a change, never open a window. `cargo run -p gem_dungeon --release --example capture -- shot out.png --seed 7
  --at 12` draws the real game headless; `film` and `bench` are beside it. It refuses to run on a software renderer.
- `cargo run -p gem_core --release --example trace SEED` prints what happens in a run and the floor it happened on.
- The native window, if it must be tested, goes through `D:\gha-runners\headless-tools\Start-IsolatedProcess.ps1` with
  `--autoplay SECONDS`, which plays by itself, reports its timings and closes. Browser checks go the same way and use
  `?autoplay=SECONDS&seed=N`; scripts must import Playwright through `scripts/browser-safety.mjs`.
- `--release` is quick to rebuild. `--profile ship` and `--profile web` are what players get, and take minutes.
- Do not commit captures. Bulky output goes to `D:\agent-work\gem-dungeon\`.

When fixing a bug, add the smallest check that would have caught it, and prefer an invariant to a picture.

## Skills

What is done here again and again is written down step by step, with what goes wrong, in `.claude/skills/<name>/SKILL.md`. Claude and
Codex list them by themselves (Codex through the link `.agents/skills`); anybody else reads the one that fits before starting.

- Making: `add-stuff`, `add-creature`, `add-furniture`, `add-room`; `house-style` for how code, words and commits are written.
- Finding out: `look-at-game`, `why-in-lab`, `judge-balance`, `check-web`.
- Joining: `merge-branch`.

A skill says how and in what order; the rules stay here. When a step in one is wrong, mend the skill in the same commit.
