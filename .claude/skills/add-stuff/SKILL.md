---
name: add-stuff
description: Put a new stuff in Gem Dungeon (a fluid, a solid, something that grows), a new way two stuffs meet, or a new edge or number in the bank, so that fire, frost, charge, handbook, lab and pictures all know it. For the barrel that holds it use add-furniture, for what bleeds it add-creature.
---
# Add a stuff

Begin with `cargo run -p gem_core --example make -- stuff sea_brine like water` (`--dry` only says what it would write): it sets the new
one up in every place it has to be named in. What follows is what to decide then, and what it leaves out.

A stuff is a name in `Stuff` and a row in `crates/matter/src/bank.rs`. What a thing does follows from the grains in it and their
rows, never from which thing it is. So if yours must do something new, give the bank or `kin` a new column, or the laws a law, that any stuff
could have; do not name yours in a rule. This is the order, and what the compiler leaves out.

## 1. The row
1. `crates/matter/src/lib.rs`, `enum Stuff`: add it **last**. Its number goes to the graphics card and into the floor
   fingerprint.
2. The compiler asks for its row in `Stuff::written` (`bank.rs`), built with `dry(..)` or `wet(..)`; how it takes a hard fall in
   `bears` (`breaks.rs`); its row in `kin` (`kin.rs`): how sour it is, whether it mixes with water, rots, heals or poisons, what it sets as,
   whether a charge runs through it and how one stands on it; and its row in `goes` (`goes.rs`): whether it runs or heaps,
   what it does to hot iron and to a blow, whether it is a metal, whether it sets light to things. `runs`, `rests`, `sears` and
   the rest in `bank.rs` only read that row.
3. `bank.rs`, `Stuff::ALL`: add it, and the length. **Nobody asks.** Without it the lab and the handbook do not have it, and
   whatever counts by stuff (`[..; Stuff::ALL.len()]`) panics when it turns up.
4. **Write no meetings.** The laws (`laws.rs`) read those rows, and `MEETINGS` is filled from them while the game is compiled. Is one missing or
   wrong, look at the row first (`laws::why` says which law spoke), then at the law. Only where neither could say it, `laws.rs` has two short
   lists: `LATE` for two that do nothing whatever the laws say, and `OWN` for two that do something else. `make -- bank 'lab1 .. meet=a,b,how'`
   writes there what was tried in the lab. Something like wood, gold or a gem is kept out of what those are kept out of: `make` does that.
   A fluid's colour comes out much lighter than its `rgb`: water is `[38, 62, 74]`. Start from the row it should look most like.
5. By hand, for what differs from the default: `hone` (it can be an edge) in `bank.rs`; `weighs` in `breaks.rs`; `soaks` in `damp.rs`; `ring` in `ring.rs`, its sound when struck.
6. `crates/matter/tests/decided.rs`, `nothing`: a line with whatever the bank has no answer to for it (fire, cold, a blow ..).
   It does not compile without one, and the test prints the line. Read it before you paste it: each word there is something a
   player will try, and nothing will come of it.

The tests hold rows to this: a name of its own; gloss under 16, and 7 is iron's alone; fuel, tinder and `(it, Ember, Light)`
come together or not at all; what takes heat has no tinder; `melts` and `freezes` name each other; two stuffs meet in one way.

## 2. How it is told apart
- `crates/render/src/lens.rs`, `STUFFS`: a colour, at the same place as in `ALL`, 90 or more from every other (differences of
  red, green and blue added up). A test asks.
- `crates/render/src/pools.rs`, `weave`: the pattern on a fluid, worked out from the bank: sears, eats, slick, carries. One that
  mixes these as no other does fails a test. All seven numbers are taken (`* 36` in a byte): an eighth needs a smaller step, there and in
  `weave` of `shaders/level.wgsl`. Do not add a texture:
  all 16 a browser allows are used.
- `crates/audio/src/patches.rs`, `Pour`: names some stuffs; the rest pour like water.

## 3. What nobody asks for
- **A row in `MEETINGS` does only what some rule asks of it**, and this is most of the work. Look at each place:
  `git grep -n "Meet::Eat" -- crates/core/src` (or yours). Rules that ask of one stuff alone, as `eats_metal(s)`, know nothing of
  what eats flesh: make them ask for the stuff that is there, with `eats(by, stuff)` in `bank.rs`. `Sicken` and `Mend` hold for flesh only.
  Those questions are all in `crates/matter/src/laws.rs`: grep for the name of yours as well.
- **Is the other stuff there at all?** Little in the game is made of flesh, for one. `lens Stuff` in a picture shows what a thing is made of.
- **Who minds it**: what it does to the player, whether creatures go round it (`minds.rs`) and whether the bot does (`bot.rs`).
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
cargo test --release --no-fail-fast -p gem_matter -p gem_render --lib
cargo test --release --no-fail-fast -p gem_matter --test decided --test laws --test products
cargo test --release --no-fail-fast -p gem_core --test lab --test learn --test flow --test wet
```
`every_meeting_is_noticed_when_it_comes_about` (in `learn`) goes through `MEETINGS` and stops at the first that is not noticed.

Then see it, with `look-at-game`, in the lab. For a stuff called `Resin`, beside water (the first seconds are under a curtain,
so wait them out):
`clear; at 9.5 10; to 9.5 6; pitch -0.5; pour Resin 8.5 7.5; pour Water 10.5 7.5; wait 3; shot pools; light 8.5 7.5; wait 1.5; shot lit`
`learn` needs an arm of its own for what cannot be poured. Look for: it is there, it is not taken for its neighbour (put it beside whatever it is most like), and it does by the fire what its row says.
