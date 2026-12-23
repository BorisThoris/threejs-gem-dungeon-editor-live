---
name: add-furniture
description: Put a new thing in Gem Dungeon's rooms (furniture, a vessel, a lamp, a fixture) so that it is drawn, stands in the way, breaks, burns, holds something, can be used and can be set down in the lab. For a whole new kind of room use add-room, for something alive add-creature.
---
# Add a thing

A thing is a `ThingKind` in `crates/core/src/map.rs` and, nearly always, a `Figure` in `crates/matter`. **The compiler asks for
nothing**: every list below has a "none of these" at its end. A thing with only its name compiles, stands nowhere and is not
drawn.

What it does follows from its grains, what they are made of, how they are joined and what they carry, not from which thing it
is. How it breaks, what a piece weighs and how it sounds come from the bank (`breaks`, `weighs`, `ring`) through its figure. So
build it of the right stuffs first. If it should do something new, add a row or a column that any thing could have (add-stuff),
or ask the figure, as `mostly` and `hollow` in `crates/core/src/groan.rs` do. The lists below still go by kind: add to them,
make no new one.

## 1. The figure (`crates/matter/src`)
1. `lib.rs`, the list in `figures!`: add it **last**; what furniture looks like goes by its number.
2. A builder in `works.rs` or `props.rs`, built with its front along +y, and its line in `figure()` in `lib.rs`. Without that
   line it panics when first drawn or struck.
3. Say what it is made of where the colour does not: `mat(..).of(Stuff::X)`. That decides how it breaks, weighs, rings and is
   salvaged. What touches the floor is its foot: whatever is no longer joined to that comes off as a piece.

## 2. The kind (`crates/core/src/map.rs`)
Add it **last** to `ThingKind`; its number is in the floor fingerprint. Then go through the lists under it: `is_solid`,
`is_round` (which gives it a height for shadows in `crates/render/src/level.rs`), `is_hung`, `is_breakable`, `is_alight`,
`matters`.

## 3. What nobody asks for
| Where | Without it |
|---|---|
| `dress`, `crates/render/src/scene.rs` | **it is not drawn** |
| `furniture`, same file | no shadow under it |
| `stance`, `crates/core/src/props.rs` | nothing can be chipped off it, and it is gone in one blow without a piece |
| the figures in `smash`, `sim.rs`, if it has no `stance` | it is heard, and told of, as an urn |
| `holds`, `props.rs` | nothing runs out of it; no test asks, so write one in `tests/wet.rs` |
| `flammable`, `ether.rs` | does not catch |
| `THINGS`, `tries.rs`, and its length | not in the lab, and a kept lab scene with one in it does not come back |
| `light_up`, `sim.rs` | gives no light |
| the offer and the use in `sim.rs` | cannot be used; both, or neither |
| `holds_roof`, `map.rs`; `holds_up` and `rests`, `support.rs` | what stands or hangs on it stays up without it |
| `THINGS`, `crates/core/examples/floors/plan.rs` | a loud mark with its name on the plan of a floor (`--test floors_plan` fails) |
| "inside" in `crates/game/src/tools.rs` | the lab does not say what is in it |

`grep -rn "Cask" crates --include=*.rs` shows every place a barrel of oil is named. Take the thing most like yours and read each
hit. `stance` and `dress` must turn it the same way, or the pieces fly off a thing that stands otherwise than it is drawn.

## 4. Where it stands
- **In a made room**: `stand` in `crates/core/src/delve/dress/stock.rs`; see add-room. In a room there is already, put it in last,
  inside `attempt`, and let the room do without it if there is no place. The floor's dice are put back afterwards, but the number below changes
  all the same, for the room has one thing more.
- **Anywhere else**: `crates/core/src/delve/dress.rs`, through `try_put`, which keeps doors and ways clear. This draws from the
  floor's own dice, so every floor after it comes out differently, and `the_same_seed_is_the_same_floor_everywhere`
  (`tests/generation.rs`) fails. That is a change to every seed anyone has shared: be sure it is wanted, and write down the
  new number the test prints last of all.

## 5. Prove it
```
cargo check --workspace --all-targets --release
cargo test --release --no-fail-fast -p gem_matter --lib
cargo test --release --no-fail-fast -p gem_core --test lab --test generation --test floors_plan --test made --test wet
```
`everything_can_be_set_down_and_lived_with` (in `lab`) goes through `THINGS`: it knows yours only once it is in there. No test
sees that a thing is not drawn. So look, with `look-at-game`, in the lab. `page SetDown` picks a row of the lab's page and turns
it to a value, with `_` for a space. For one called `Trough`, set down where you look (the first seconds are under a curtain,
so wait them out):
`clear; at 9.5 9.5; to 9.5 6; pitch -0.35; wait 3; page SetDown what Trough; do; panel off; wait 0.3; shot whole; at 9.5 7.9; pitch -0.5; wield Sword; shot near; hit; shot struck; hit; hit; hit; wait 0.5; shot gone`
Look for: it is there, right way round, with a shadow; then a hole, pieces of the right colour, and what it held on the floor.
Use the sword: `hit` with the axe does not land.
