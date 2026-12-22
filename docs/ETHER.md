# Ether: what everything is made of

The living design of the matter in this game. It says what is there, why it is that way, what it costs, and what comes
next. Change it in the same commit as the rules it describes. Numbers are in the code it names, not here.

The brief it answers asks for a Three.js engine. The game was rebuilt in Rust and wgpu before the brief was taken up, so its
principles are applied here and its engine advice is not. Everything runs in the browser too, down to WebGL 2.

## 1. What there was, and what was missing

Kept as it was, because it works:

- Creatures are blueprints of grains 1/24 of a tile wide (`gem_matter`), and a body is which of them are still there.
- A cut goes along the real swing, a ball bores a hole, and what loses its hold on the heart falls off (`Body::loose`).
- Loose grains are worth something, fly, lie in heaps, creep home, burn, and can be taken into the purse. Worth is conserved.
- The simulation is 60 steps a second, deterministic and without graphics, so bots can play whole runs as a test.

Missing: a grain's stuff was only a colour and a yes or no to fire. Every blow took the same number of grains whatever it
met. A missing limb was known to the rules by its zone, creature by creature. Furniture had one hit in it. Nothing ran.

## 2. The parts

| part | owns | file |
|---|---|---|
| Bank | every stuff: hardness, tinder, gloss, glow, how it runs; what two do when they meet | `matter/src/bank.rs` |
| Anatomy | what each figure can do, which places it does it with, and what runs in it | `matter/src/anatomy.rs` |
| Blueprint | where grains are, their stuff, zone, neighbours, and whether they are worn | `matter/src/grain.rs`, `foes.rs`, ... |
| Body | which grains are left, how hot, how much is still to leak out | `core/src/ether.rs` |
| Blow | `carve`: the one way anything is cut, creature or furniture | `core/src/ether.rs` |
| Pools | what lies on the floor, how it spreads, dries, burns, sets, carries a charge | `core/src/wet.rs` |
| Props | furniture that has been hit or is burning; what was in it | `core/src/props.rs` |
| Lost | a weapon out of its owner's hand, still whole | `core/src/lost.rs` |
| Inspector | what is under a line of sight, and the colours the lens shows | `core/src/inspect.rs` |
| Assay Room | one of everything, to try it on | `core/src/lab.rs` |

**A stuff** is one byte on a grain and one row in the bank. What can change about a grain is kept apart from what it is:
whether it is held, its heat, its worth. Who it belongs to is a third thing, and is only ever its place in a blueprint.

**A blow** has a budget: a share of the grains it meets. A grain of the body itself costs one, because the balance of the
whole game was made in those. What is worn, and what somebody built, costs its row's `edge` or `ball`. So armour is not a
number on a creature: it is iron in the way. When it is gone it is gone, on that side.

**An ability** is a share of some places: `Mob::can(Can::Walk)`. The rules and the creatures' minds ask only that. Nothing
in `mobs.rs` names a leg.

**A meeting** is one row in `MEETINGS`: two stuffs and one of quench, light, set, eat. A new stuff with a `flow` and a row
there works in barrels, wounds, pools and fire at once, and that is the test of any further rule: it goes in the bank or
it says why not.

## 3. What comes of it

None of these were written as such:

- Cut a guard and its tallow lies about its feet. Knock a torch into it and the guard burns from the ground up.
- Bile from a Harrier eats the plate off a guard who follows you through it.
- A holed barrel of water puts out the fire you started with the one beside it. If you have ether for powder, the same
  water strikes everyone who stands in it, you among them.
- A guard who has lost its falchion goes back for it. Stand on the oil between them.

## 4. What protects the run

- Doors, stairs, chests, keys and everything a floor needs are not made of anything a blow can take (`flammable`,
  `is_breakable`, `props::stance`). A chest is wood and does not burn.
- Grains of furniture and drops of fluid are worth nothing, so nothing can be farmed.
- The floors themselves are drawn exactly as before; armour is put on after (`World::enter`).
- `tests/playthrough.rs` finishes whole runs by bot after every change.

## 5. What it may cost

A step of the rules has 16.7 ms, and on the web shares it with the picture on one thread. `cargo run -p gem_core --release
--example cost` fills the Assay Room until nothing more fits and prints this; `--slow` names the worst steps.

| scene (22 December 2026, i7-10700, native) | median ms | 99th | worst |
|---|---|---|---|
| eight guards in armour, being cut | 0.19 | 1.3 | 3.5 |
| 2,400 wet cells | 0.002 | 0.003 | 0.2 |
| a floor of burning oil, 40 fires | 0.03 | 0.3 | 0.7 |
| 14,000 loose grains | 0.14 | 3.4 | 4.8 |
| all of it at once | 1.0 | 5.7 | 15.2 |

In a real run (five minutes played by the bot, seed 9) the middle step is as it was, 0.04 ms; the 99th went from 0.55 to
1.9 ms, because more grains come loose than before: armour is made of them too. Of 60 runs the bot now gets out of 37,
and before of 41; it takes the Crown 12 times in 12, as before.

What keeps it there, and must go on doing so:

- Nothing has a body until something touches it. A room of whole furniture and guards costs nothing.
- Nothing moves that lies. Pools are looked at a sixteenth at a time, loose grains an eighth.
- There are ends: 16,000 grains, 4,096 wet cells, 420 cells looked at by one pour. Past them the oldest dust makes room.
- The card is told only which blocks of a body changed.

Budget: all of it at once stays under 2 ms in the middle and 8 ms at the 99th, native. A phase that breaks this is not done.

## 6. What comes next

Each is playable by itself. The first is this branch.

1. **The slice** (done): bank, anatomy, armour, lost weapons, limping, leaking, furniture, water, oil, fire, charge,
   inspector, Assay Room.
2. **The building.** Pillars that hold something up, plain doors in pieces, walls that chip and stay chipped. *Needs* a
   way to tell the map, light and sound that a tile changed. *Risk:* the way on must never be lost, nor a way made past a
   lock. Boundaries are marked, not guessed.
3. **Heat.** Temperature as a thing that moves: hot iron, a blade that stays hot, ice. *Needs* phase 1's `heat` byte to
   mean degrees. *Risk:* cost; only what is near a fire is asked.
4. **The player as matter.** Their own armour, sword and lantern from the bank, chipped and mended. *Risk:* a worn sword
   must never mean a run that cannot be won.
5. **Rooms made of something.** Flooded, burning, frozen and overgrown rooms, whose stuff is the danger and the way out.
   Secrets behind what can be seen to be weaker. *Needs* 2 and 3.
6. **Creatures that rebuild.** Husks that take armour off the floor and wear it; a boss that is fought by what the room is
   made of. *Needs* 2.

## 7. How the old was moved

By extending it, one crate at a time, and never two of anything. `cleave` became `carve` and serves both creatures and
furniture; `tinder()` and `gloss()` went, and the bank answers; `Zone::Legs` became a left and a right. Bare Bonehands take
the same harm as before, to the grain, and the older tests were not changed to pass. Saves hold no bodies, so old ones load.

## 8. Adding to it

- *A stuff:* a name in `Stuff`, a row in `bank.rs`, and a line in `MEETINGS` for each thing it does. The tests there check it.
- *A creature:* a figure, and a line in `anatomy.rs`. It can then be disarmed, lamed, blinded, burnt and bled.
- *Armour:* `Model::wear(|m| ..)` round the parts that are put on.
- *Looking at it:* start the game with `--lab`, or draw it with `capture lab` (see `examples/capture.rs`).
