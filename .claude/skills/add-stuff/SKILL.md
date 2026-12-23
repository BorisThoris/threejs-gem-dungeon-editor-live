---
name: add-stuff
description: Put a new stuff in Gem Dungeon (a fluid, a solid, something that grows), a new way two stuffs meet, or a new edge or number in the bank, so that fire, frost, charge, handbook, lab and pictures all know it. For the barrel that holds it use add-furniture, for what bleeds it add-creature.
---
# Add a stuff

A stuff is a name in `Stuff` and a row in `crates/matter/src/bank.rs`. What a thing does follows from the grains in it and their
rows, never from which thing it is. So if yours must do something new, give the bank a new column or meeting that any stuff
could have; do not name yours in a rule. This is the order, and what the compiler leaves out.

## 1. The row
1. `crates/matter/src/lib.rs`, `enum Stuff`: add it **last**. Its number goes to the graphics card and into the floor
   fingerprint.
2. The compiler asks for two things: its row in `Stuff::written` (`bank.rs`), built with `dry(..)` or `wet(..)`, and how it
   takes a hard fall in `breaks` (`breaks.rs`).
3. `bank.rs`, `Stuff::ALL`: add it, and the length. **Nobody asks.** Without it the lab and the handbook do not have it, and
   whatever counts by stuff (`[..; Stuff::ALL.len()]`) panics when it turns up.
4. `bank.rs`, `MEETINGS`: a row for each thing it does with another, and the length. Open fire is `Ember`.
5. By hand, for what differs from the default: `runs` (**a fluid not named there lies where it is poured**), `carries` (a
   charge), `slick`, `sears` and `hone` (it can be an edge) in `bank.rs`; `weighs` in `breaks.rs`; `ring` in `ring.rs`, its
   sound when struck.

The tests hold rows to this: a name of its own; gloss under 16, and 7 is iron's alone; fuel, tinder and `(it, Ember, Light)`
come together or not at all; what takes heat has no tinder; `melts` and `freezes` name each other; two stuffs meet in one way.

## 2. How it is told apart
- `crates/render/src/lens.rs`, `STUFFS`: a colour, at the same place as in `ALL`, 90 or more from every other (differences of
  red, green and blue added up). A test asks.
- `crates/render/src/pools.rs`, `weave`: the pattern on a fluid, worked out from the bank: sears, eats, slick, carries. One that
  mixes these as no other does fails a test: give it a number there and a pattern in `shaders/level.wgsl`. Do not add a texture:
  all 16 a browser allows are used.
- `crates/audio/src/patches.rs`, `Pour`: names some stuffs; the rest pour like water.

## 3. What nobody asks for
- **Two fluids in one place** share it only if the bank has them meet: `Float` (it lies on the other) or `Foul` (it goes through
  it). Think of water at least.
- **In a figure** say it outright: `mat(..).of(Stuff::X)`. Otherwise `stuff_of` guesses from the colour.
- **Names that rules still use**: `grep -rn "Stuff::Oil" crates/*/src` (or the stuff most like yours). Where yours belongs too,
  make the rule ask the row instead of adding a second name.
- **It is nowhere yet.** Something has to hold it (add-furniture), bleed it (add-creature) or have it lying about (add-room).
- Never rename a stuff later: saves keep it by name.

## 4. A new way to meet (`Meet`)
Only if none of the present ones will do. The compiler asks `fact` (`crates/ui/src/handbook.rs`) for its sentence. It does not
ask for: the words in `crates/core/src/why.rs` (it would say "resin met ember: Soak"); the rule that makes it happen; and the
call to `came(a, b, x, y)` where it does, without which nobody ever learns it.

## 5. Prove it
```
cargo check --workspace --all-targets --release
cargo test -p gem_matter --release --lib
cargo test -p gem_render --release --lib
cargo test -p gem_core --release --test lab --test learn
```
`every_meeting_is_noticed_when_it_comes_about` (in `learn`) goes through `MEETINGS` and stops at the first that is not noticed.

Then see it, with `look-at-game`, in the lab. For a stuff called `Resin`, beside oil (the first seconds are under a curtain,
so wait them out):
`clear; at 9.5 10; to 9.5 6; pitch -0.5; pour Resin 8.5 7.5; pour Oil 10.5 7.5; wait 3; shot pools; light 8.5 7.5; wait 1.5; shot lit`
Look for: it is there, it is not taken for its neighbour, and it does by the fire what its row says.
