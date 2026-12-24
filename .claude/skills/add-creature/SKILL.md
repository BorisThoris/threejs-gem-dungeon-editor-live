---
name: add-creature
description: Put a new creature or enemy in Gem Dungeon, or any new sound or event (Ev), so that it moves, fights, bleeds, comes apart, is heard, turns up on floors and can be set down in the lab. For how hard it should be use judge-balance; for a stuff it bleeds, add-stuff.
---
# Add a creature

Begin with `cargo run -p gem_core --example make -- creature lamp_man like Golem` (`--dry` only says what it would write): it sets the new
one up in every place it has to be named in. What follows is what to decide then, and what it leaves out.

The common way is a row, as `Golem`, `Clockwork` and `Slime` are: `nature` in `crates/core/src/beings.rs` says how it lives,
`anatomy` in `crates/matter/src/anatomy.rs` what it can lose, and it thinks with `bonehand` in `mobs.rs`. Write a mind of its
own only if a row will not do. What it weighs, how it sounds, what burns, cracks or conducts on it follows from its grains and
what they are made of: choose the stuffs, and add no rule for the kind. A new ability is a new field in `Anatomy` or `Nature`
that any creature could have.

A small animal is the other way, as `Olm` and `Chiton` are: no `nature`, but rows in `APPETITES` (`appetite.rs`) and
`small_life` in `mobs.rs`. Then name it also in `parts` (`ether.rs`), `fightable`, `walks` and the first `mode` in `spawn`
(`sim.rs`), and among the claws in `crates/audio/src/scene.rs`; a creature with a `nature` needs none of these.

## 1. The figure (`crates/matter`)
1. `lib.rs`, the list in `figures!`: add it **last**.
2. `lib.rs`, `figure()`: **two** matches, and neither is asked for. Its builder: left out, it falls through to the furniture,
   and panics when first drawn. And the one that turns it (`R::ID`, with the other creatures): left out, it stands turned as
   furniture is.
3. The builder: say the stuff where the colour does not, `mat(..).of(Stuff::X)`. The same shapes in the same order whatever it
   is doing, and one part that is `Zone::Heart`. Tests ask for both.
4. `anatomy.rs`, `anatomy`: left out it is `PLAIN`, and cannot be lamed, blinded or disarmed, and does not bleed. What an organ
   hangs on must be in the figure: a test says "Snail is to See with a Head it has not got".
5. On four legs: the hind ones are `LegL` and `LegR`, the only ones the gait and the limp know (`tread.rs`); the forelegs are `ArmL` and `ArmR`.
   A bite is `organ(Can::Strike, &[Zone::Head], ..)`. Without a `Walk` organ losing legs does not slow it.
6. `span`, `scale` and `strike` in `lib.rs`, if the usual timings are wrong for it.

## 2. The kind (`crates/core`)
1. `map.rs`, `MobKind`: add it **last**; its number is in the floor fingerprint.
2. The compiler asks for `figure` (`ether.rs`), the step in `mobs.rs`, `listed` (`tries.rs`) and `creature`
   (`crates/render/src/scene.rs`, its shadow: how wide, how tall).
3. `listed` is there to remind you of `MOBS` above it: add it there too, and the length. Otherwise the lab does not have it.

## 3. What nobody asks for
| Where | Without it |
|---|---|
| `nature`, `beings.rs` | one life, cannot be fought or taken apart |
| the list in `being_settle`, `beings.rs`; add it last | it is on no floor |
| `worth`, `ether.rs` | gives no ether |
| the list of near ones in `bot.rs` | the bot never fights it, and balance runs lie |
| `HABITS`, `crates/core/src/life/kinds.rs`, and its length | no senses of its own and nothing it cares for |
| `MOBS`, `crates/core/examples/floors/plan.rs`, with a letter of its own | a loud mark on the plan of a floor; `floors_plan` fails |
| `Lesson`, `crates/ui/src/lessons.rs` | nobody is told of a new oddity in its anatomy; one that others have is told already |
| the lists in `crates/core/tests/beings.rs` and in the tests of `crates/matter/src/beings.rs` | no test knows it |
| its kin's paragraph in `docs/ETHER.md` | nobody reads of it |

`grep -rn "MobKind::Slime\|Slime" crates --include=*.rs` shows every place its nearest kin is named.

**Dice.** Whatever puts it down draws from its own (`Rng::named`) and leaves the run's dice and the order of `mobs` as they
were; `being_settle` does. Placed in the generator instead, it changes every floor anyone has shared.

## 4. A new sound or event (`Ev`)
- `crates/core/src/state.rs`, `Ev`: **just before `Notice`**, never after it. The mixer counts its sounds up to `Notice`, and
  one after that is outside its lists.
- The compiler asks for the sound (`play` in `crates/audio/src/patches.rs`). It does not ask for `manner` above it, which says
  how soon it gives way to others and from how far it is heard; nor for `caption` in `hud.rs`.
- Nor for what is seen of it, a burst or a shake (`crates/render/src/fx.rs`), nor for the list in `crates/audio/examples/render.rs`, by which
  sounds are listened to without speakers.
- The voices there are fit stone, clockwork and what is wet, and their captions say so; anything else needs its own. A voice is told what it is for by number: `WAKES`, `STRIKES`, `FALLS`, `OWN`, `TREADS` in `beings.rs`.

## 5. Prove it
```
cargo check --workspace --all-targets --release
cargo test --release --no-fail-fast -p gem_matter --lib
cargo test --release --no-fail-fast -p gem_audio --test sound
cargo test --release --no-fail-fast -p gem_core --test beings --test lab --test floors_plan
```
Add it to the lists in `tests/beings.rs` first (in `they_are_few_and_never_in_the_way` the last place of `n` counts floors: make `n` longer and
move that on): `each_of_them_comes_and_strikes_and_can_be_seen_to` then says whether it lands a
blow and warns before it, `the_run_goes_on_as_if_they_had_not_been_drawn` whether the dice held, and
`they_are_few_and_never_in_the_way` whether it turns up, more than 15 times on 180 floors. If it does not, raise `most` and widen
`homes` in `nature`, not the test: `being_settle` leaves out every room with a Warden, a Keeper, a sentry or a made room's
sleepers in it, so most tries find none free. Six homes and `most: [2, 2, 3]` gave 24.

Then see it, with `look-at-game`, in the lab. For one called `Snail` (the way in covers the first seconds, so wait them
out; a quick one is under your feet at once, so `hold` it, which also wakes it; for a low one look down, or `hit` goes over it):
`clear; at 9.5 9.5; to 9.5 6; pitch -0.35; wait 3; beast Snail 9.5 7.9; hold; wait 0.3; shot front; hit; shot struck; hit; hit; wait 0.5; shot down`
One as big as the Golem fills the picture there: set it at 9.5 6.9 for `front`. And one of it walking, from the side, without `hold`. Look for: it faces you, stands on the floor with a shadow under it, and pieces of it are gone after the blows.
