---
name: add-room
description: Put a new kind of made room in Gem Dungeon, one with a trick in it such as the oil store, the smithy or the kitchen, so that it is filled, turns up on floors, stays fair and can be the lab. For a new room shape use the seeded builders in delve; for the furniture in it use add-furniture.
---
# Add a made room

Begin with `cargo run -p gem_core --example make -- room wash_house` (`--dry` only says what it would write): it sets the new
one up in every place it has to be named in. What follows is what to decide then, and what it leaves out.

A made room is a `Made` (`crates/core/src/made.rs`): an ordinary room that the generator then fills
(`crates/core/src/delve/dress/stock.rs`). It adds nobody; it uses who sleeps there. The trick is what lies and stands in it,
doing what the bank has it do; a rule for this room alone is the wrong way. See first, in
the lab, that the things do it: a shove moves only some of them (`heaves` in `secrets.rs`) and knocks over what burns. If the trick needs more, that
is a rule for every thing of its sort, and work of its own before the room. For a floor plan, use the seeded builders in `delve/needs.rs` and the shared shape rules.
Keep routes open after placing hazards and furniture. Check variety, reachability and repeatability in `tests/generation.rs`.
Never paste a room drawing into the generator.

## 1. In this order
1. `made.rs`, `enum Made`: add it **last**. The compiler asks for `name`, `line` (said on walking in), `suits` (the biomes it
   leans to; it turns up in the others too, so it must work and look right in any) and, in `stock.rs`, `fill`.
2. `stock.rs`: write what `fill` calls. Start from `kitchen` or `nest`, or `gated` for something held back behind a gate. Inside
   `attempt`, so that a room that does not work out is left as it was: `spots` (where, by a score), `stand` (a thing), `lie` (a
   stuff on the floor), `grow`, `abed` (how near the sleepers). Give back at most three lies, and at least one: the lab finds
   the room by the first.
3. How much of everything: `tuning::made`, not in the code.
4. Only when `fill` places it: `Made::ALL`, and its length. Nobody asks for this. Before then the lab panics with "does its room
   ever get filled?", and `every_kind_turns_up_and_never_too_many` fails.
5. `crates/core/src/scene.rs`, `Place::ALL`, beside the other made rooms, and its length. **Nobody asks at all**: without it
   the room is not on the lab's list and `--lab-room` does not know it.
6. The rooms named at the top of `crates/game/examples/capture.rs`.
7. `made.rs`, `rare`, if few rooms can hold it: a higher number has it tried **sooner**, so it turns up more often. `sinks`, if
   its floor should go down in the middle for what is let in. What runs, runs downhill (`flow.rs`): look where yours will go. Standing water
   swallows what is poured into it: `fill` should refuse a room with `Tile::Water` in it if the trick is on the floor. Water by itself hurts nobody; it
   carries a charge. A lie that comes `from` a thing is topped up as long as that thing stands, so measure depth without it.

## 2. The seeds change
A new room in `Made::ALL` takes rooms from the others, so floors come out differently, and
`the_same_seed_is_the_same_floor_everywhere` in `crates/core/tests/generation.rs` fails. That is a change to every seed anyone
has shared. It is the price of a new room and paid once: last of all, for every change to `fill` moves it, write down the number the failing test
prints, run `generation` once more, and say so in the commit. If it fails for any other reason, dice are drawn where they should not be: `stock` puts the
floor's dice back when it is done.

## 3. What makes it fair (tests ask)
- Dry floor from every door to every other and to every gem, key and chest; nothing on a doorstep.
- It does not grow while somebody waits in it, and does not set itself alight.
- It turns up: at least once in 20 seeds. If not, `fill` gives up too often (`spots`, `stand`), or it needs a `rare`.

Nobody asks whether it is any use. Add a test to `crates/core/tests/made.rs` that wins with what is in the room, by the player's
own inputs, as `one_push_in_the_kitchen_or_the_oil_store_reaches_who_sleeps_there` does.

## 4. Prove it
```
cargo check --workspace --all-targets --release
cargo test --release --no-fail-fast -p gem_core --test made --test generation --test lab
```
If you changed a thing that other rooms have, add `--test store --test wet`. `every_kind_turns_up_and_never_too_many` prints how many there were of each (`-- --nocapture`).

Then see it, with `look-at-game`: `capture lab DIR --lab-room NAME --do "wait 3; shot door"` starts at its way in and prints
where everything in it stands, to walk by. NAME is what `name` gives, without spaces. The biome it
shows may be one it does not lean to. How strong it makes the player is for
`judge-balance`.
