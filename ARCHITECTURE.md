# Architecture

A Rust workspace. Rules know nothing of pictures, pictures know nothing of windows, and everything that exists down there
is made of grains.

```
gem_matter   blueprints: figures as shapes in code, sampled into places for grains, and posed at any moment. No dependencies.
gem_core     the rules: floors, creatures, grains, fire, noise. 60 steps a second, the same everywhere, no I/O.
gem_art      the pictures in the menus: taken of the figures, grain by grain, when the game starts. Nothing is drawn beforehand.
gem_render   wgpu 31: surfaces, light and shadow, grains, screen pours. Reads a World, changes nothing.
gem_ui       the HUD and every screen, as quads on the same virtual pixels. Returns actions.
gem_audio    sounds put together live out of short recordings and made notes, creatures that babble what they say, the rooms that answer, and music.
gem_link     up to four machines in one world: the line between them and who orders what. Knows the rules, not the picture.
gem_dungeon  the window, input, storage, Steam. The only crate that knows it is a program (crates/game).
```

## A frame

`shell` gathers input → `Game::frame` steps `World` zero or more times at 1/60 s, collecting its `events` → `gem_ui` lays
out the interface → `gem_audio` hears the events → `gem_render` draws the world part-way between two steps (`alpha`), the
interface over it, and enlarges both by a whole number to the window.

The player's head (`View`) belongs to the shell and moves at the speed of the screen; the rules only hear where a step or
a blow was aimed. Space: one unit is one tile, x east, y **south**, height up; angle 0 is east and grows clockwise.

## Grains (`gem_core::ether`, `gem_matter`)

A **grain** is one coloured pixel of some stuff (bone, iron, cloth, wood, gem...). It is either held in a place on a body, or free
with a position, a speed and a `Mind`.

- A figure is a `Plan`: places ("slots") on the surface of a model, each fixed to one part. `pose` gives the parts at any moment, so
  a grain is at `parts[slot.part].put(slot.at)`. There are no animation frames.
- `Mob.body` holds what is in each place. It stays empty until something touches the creature. `Body::changed` says which places
  are different since a revision, for whoever draws it.
- **A blow** (`cleave`) orders the held grains by how far beyond the blade's plane, or how near the ball's line, they are, and
  takes as many as the damage is worth. What then hangs on nothing (`Plan::near`, from the heart) goes with it. They leave as one
  tumbling piece (`Piece`) and come apart when it touches anything.
- **Free grains** (`minds`) fall, pile up (`heaps`), and then want something: the player's purse if looked at from close by, else
  the nearest creature with a gap (`join`, keeping their own colour), else each other, until there are enough to climb into a
  `Husk`. Lantern light holds them still.
- **Fire** goes from grain to neighbouring grain by what they are made of, and is the only thing that ends them.
  Flames, smoke, crumbs and most sparks decide nothing, so they are not grains here: the renderer makes them. Whether two stuffs
  spark is `matter/src/ring/clash.rs`, and up to four filings of a hard blow are grains, hot when they land (`World::clash_at`).
- **The glass**: `Ev::Grain` is one pixel crossing between the world and the HUD, either way.

The rule that keeps it honest: *a grain is worth the same whoever has it, and one of them has it.* `tests/ether.rs` holds it to that.
Limits are in `tuning::ether`; the floor holds 16,000 free grains, and after that two become one that is worth both.
`World::audit` checks all the books and is called throughout the played runs.

What the grains are made of, what that does, and what it may cost is in [docs/ETHER.md](docs/ETHER.md).

## Floors (`gem_core::delve`)

A mission first decides what leads where and where the keys go. Ground, purpose and the seed shape rooms and passages.
Dressing fits materials, furniture and hazards around the routes the mission needs. Relief and streams follow the terrain.
The generator scores the candidates, audits the routes and retries if none keep the mission's promises. The same seed gives
the same floor on every machine, pinned by a fingerprint in `tests/generation.rs`.

The generation rules live in `delve/`. Reusable material shapes live in `gem_matter` and `paving.rs`. The simulation can
break, burn and move what those rules put down. [ZERO.md](docs/ZERO.md) tracks which parts of the picture still need to
follow the physical world.

## Drawing

No compute shaders and no storage buffers: the web build must run on WebGL 2. The scene is drawn at about 640 x 360 and
scaled up whole. Grains are camera-facing squares from one instance buffer, snapped to that grid.
**Pours** move every pixel of one finished picture into the next with a motion that is a formula of time, so nothing is
simulated or read back; `Settings::calm` replaces them with short fades.

**No `discard` where blocks cover blocks.** A tablet's card seems to skip what is hidden only where no program may throw a pixel
away. On the RT7 one `discard` cost walls and floors 4 ms of 45 in the yard, and the waterfall 8 of 51 close by. Give a torn edge by
corners: whole blocks, together as large as the torn ones, cost next to nothing. What cannot do without, like ribs and bosses, gets a
program of its own.

Software rendering is refused in every tool that measures or captures.

## Where to change things

| To change | Go to |
| --- | --- |
| a number that decides play | `core/src/tuning.rs`, `core/src/data.rs` |
| what grains want and do | `core/src/ether.rs` |
| what a stuff is, and what two do when they meet | `matter/src/bank.rs` |
| what a creature can do, and with what | `matter/src/anatomy.rs` |
| pools; furniture in pieces; weapons on the floor | `core/src/wet.rs`, `props.rs`, `lost.rs` |
| a creature's behaviour | `core/src/mobs.rs` |
| what something looks like or how it moves | `crates/matter/src` (figures), `crates/art/src/taken.rs` (their pictures in the menus) |
| a sound | `crates/audio/src` |
| a screen or the words on it | `crates/ui/src` |
| a key | `crates/game/src/keys.rs`, `hands.rs` |
| whom something meets where several play | `party.rs`: who is seated, nearest, noticed, or everybody in turn; `node scripts/party.mjs --list` names every function that speaks of the player and has not been thought of |
| how somebody else looks, and what is heard of them | `core/src/seen.rs`, their poses in `crates/matter/src/moves.rs`, drawn in `crates/render/src/company.rs` |
| what travels between machines, or who is waited for | `crates/link/src` (`session.rs` says how; numbers in its `tuning.rs`) |

A new event is a variant of `Ev`; the compiler then asks sound what it is.
Tests play whole runs with `core::bot`, so a change to the rules is judged by whether the dungeon can still be finished.
