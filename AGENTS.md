# Working on Gem Dungeon

Read `ARCHITECTURE.md` first. The rule that matters most is **one owner per fact**: numbers live in
`crates/core/src/tuning.rs`, content in `data.rs`, figures in `crates/matter`, surface
and icon names in `crates/art/src/lib.rs`. The
renderer, sound and interface read the `World`; only the simulation writes it.

- **The material system does it.** What a thing does follows from its grains, their stuffs, how they are joined and what they
  carry: ask the bank (`matter/src/bank.rs`) and the anatomy, never which kind of thing it is.
- The rules are deterministic: no clocks, no order of a `HashMap`, no dice but the seeded `Rng`. What is new draws from dice of
  its own, or every floor and run comes out differently.
- And the same on every machine, or two who play together part. In `matter` and `core`: no `sin`, `atan2`, `hypot` or `powi` of the machine's own, no `max`
  or `min` of two fractions, no unstable sort where two may be equal, no `HashMap` that somebody goes through. `python3 scripts/same.py` puts what `gem_matter::same` has in their place.
- Every intact generated floor must have a way through. Deliberate destruction can seal a route or strand the player.
- Nothing ornamental: a stuff, creature or room is there because it does something. Finish a small thing rather than sketch a large one.
- Never run `cargo fmt`; the code is set by hand.
- Each checkout builds in its own `target/`. Two that share a `CARGO_TARGET_DIR` run each other's rules without a word.

Working with it:

- Read [the testing rules](docs/TESTING.md) before writing or running any test: they are the rule for everybody who works here. Start with `npm run test:changed -- --dry`
  or a single `npm run test:case -- <target> <case>`. `npm test` asks five named questions. Report held,
  deferred and filtered cases separately. Only the merge lane runs the group and manual release suites.
- Use `gem_asked::seeds` for independent laws, `all` for whole populations, `clock` for timings and `map`
  for bounded workers. Never add an independent worker pool to an integration test. Run `npm run test:policy`
  after changing the framework. Keep assertions, known regression seeds and release populations intact.
- To look at a change, never open a window. `cargo run -p gem_dungeon --release --example capture -- shot out.png --seed 7
  --at 20` draws the real game headless; `film` and `bench` are beside it. It refuses to run on a software renderer.
- `cargo run -p gem_core --release --example trace SEED` prints what happens in a run and the floor it happened on.
- The native window, if it must be tested, goes through `D:\gha-runners\headless-tools\Start-IsolatedProcess.ps1` with
  `--autoplay SECONDS`, which plays by itself, reports its timings and closes. Browser checks go the same way and use
  `?autoplay=SECONDS&seed=N`; scripts must import Playwright through `scripts/browser-safety.mjs`.
- `--release` is quick to rebuild. `--profile ship` and `--profile web` are what players get, and take minutes.
- A push of `main` goes online, and the title page names the version from `package.json`. `npm run version:next` raises it once for all that
  goes online together. `scripts/merge.mjs` does so by itself on `main`; after a fast-forward or a commit made there, run it before you push.
- Do not commit captures. Bulky output goes to `D:\agent-work\gem-dungeon\`.

When fixing a bug, add the smallest check that would have caught it, and prefer an invariant to a picture.

## Consecutive Ether builds

Read [the build rules](docs/BUILDS.md) before any build: they are the rule for everybody who works here. In the VM use `npm run build:preview -- gem_core` for repeated
editor checks or `npm run build:package -- gem_core` to compile. Substitute the affected package.
Use `scripts/ether-build exec cargo` for targeted native commands in place of bare Cargo builds.
Keep the shared queue, isolated targets and the incremental release profile. Exit 75 means replan.
Run `npm run build:policy` after changing build tooling. Keep verification manual.

## Generated Ether world

Read the [Ether world master prompt](docs/ETHER-WORLD-MASTER-PROMPT.md) before changing world generation, terrain structure, or material interactions that cross systems.

## What is to be done

`npm run tasks -- next` names the best open tasks that touch none of the files somebody is working on. `show ID` is the whole brief, `take ID --owner NAME` holds it,
`done ID` closes it. The tasks are `docs/tasks/*.json`. `npm run test:compare` runs the same tests in two checkouts and says only what differs.

## Skills

What is done here again and again is written down step by step, with what goes wrong, in `.claude/skills/<name>/SKILL.md`. Claude and
Codex list them by themselves (Codex through the link `.agents/skills`); anybody else reads the one that fits before starting.

- `house-style`: how code, words, tests and commits are written.
- `look-at-game`: seeing something without a window, before and after, and reporting in pictures.
- `add-stuff`, `add-furniture`, `add-creature`, `add-room`: putting something new in, and what the compiler does not ask for.
- `why-in-lab`: finding out why something happened, or did not.
- `weapon-feel`: measuring, filming and changing what a weapon does, all of them side by side. `npm run rig` asks everything at once.
- `judge-balance`: whether the game is still fair and fast enough after a change.
- `merge-branch`: joining a long-lived branch, and what goes wrong without a word.
- `check-web`: proving that the web version builds and plays, and how big it is.

A skill says how and in what order; the rules stay here. When a step in one is wrong, mend the skill in the same commit.
