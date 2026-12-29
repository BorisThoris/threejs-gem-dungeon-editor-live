---
name: weapon-feel
description: Measure, film and change how a weapon of Gem Dungeon feels and what it does - a blow, a throw, a push, a hold, damage to doors, crates, pillars and walls - for all weapons at once and in minutes, with the difference before and after. Load it before touching strokes, blows, throws, shoves or the numbers of an arm. For fairness over whole runs use judge-balance, for one picture look-at-game.
---

# How a weapon feels

One question sheet for everything, `npm run rig`, and two tools beside each other: a table of what every weapon does to everything, in seconds and without a picture, and the same blow by several
weapons side by side, in slow motion. Go round them until the difference is the one you wanted. These commands are for the Linux VM.

## 0. Ask everything at once
```bash
npm run rig -- --keep before              # about a minute with nothing to build: 40 plain questions put to the real rules, and a page of answers
npm run rig -- --against before           # after the change: which answers turned
npm run rig -- --no-build --only cuts     # one part: hits, world, collisions, cuts, handling, elements
```
`yes` holds, `no` is a fault, `not yet` was asked for and is not built. What turns from yes to no stops the command with a 1. `--film` adds clips, `--play` says how
to try the same room by hand. What it asks of a hit comes from `crates/core/examples/swings.rs`, which lays the drawn weapon over the body and asks whether the rules
struck; of a collision, a cut and a grip from `rig.rs`; of the elements from `reacts.rs`, which gives the game the pairs that the laws in `crates/matter/examples/elements.rs` work
out from numbers. A new wish goes in `scripts/weapon-rig.mjs` as a question that is `not yet`, before anybody builds it.

## 1. Say what should differ
One sentence, before any number: *a charged maul sends a guard further than a boot, and a sword does not*. Name the weapon that should change
and one that should not. A change nobody could put so is not worth making.

## 2. Measure
```bash
scripts/ether-build exec cargo build --release -p gem_core --example weapons
B=target/release/examples/weapons
O=/mnt/d/agent-work/gem-dungeon/<date>-<task>; mkdir -p $O
$B --out $O/before.tsv > /dev/null                      # everything but walls: about three seconds
$B --weapon Maul,Knife --on wall --out $O/wall.tsv      # laid stone on a real floor: some seconds a weapon
```
Each line is one weapon, one blow (`light`, `charged`, `special`, `throw`, and `kick` once) and one target (`guard`, `clad`, `shield`, `gob`, `golem`, `pair`, `crate`,
`barrel`, `web`, `pillar`, `door`, `wall`, `air`). The head of `crates/core/examples/weapons.rs` says what the columns are.
- `harm` is whole hearts and stops at what the body had: a guard has four. For a difference between two strong blows look at `golem` or `clad`.
- `shoved` is 0 for whoever died of it. `leaves` and `travels` say how fast and how far the body went; under nothing is towards the player.
- `second` is what a blow did to the guard behind a gob. That is the carry through.
- `-` under `meets` is a blow that met nothing. For `throw` it is so for every weapon until thrown weapons strike.
- What a stab does to plate hangs on where it lands: `--pitch -0.25` finds a gap that `-0.15` does not. Try three before you say an arm is bad at it.
- Guns are not charged, so their `light` and `charged` are the same. Their `special` is the butt.
- One staging, one pitch, one seed. It shows how a rule behaves, never whether it is fair.

## 3. Change one thing, and ask what moved
```bash
scripts/ether-build exec cargo build --release -p gem_core --example weapons && $B --against $O/before.tsv
```
It prints only what is no longer the same: `Maul light clad: shoved 1.25 -> 2.50`. Read the **names** first. A weapon you did not mean is on the list
because it shares a row, a list of kinds or a shape with yours; the blunt shove, for one, is also that of the staff and of every gun butt.
`0 of 876` after a change of rules means the bench does not reach it: stage it in the lab (`why-in-lab`) or add a target.

## 4. Look
```bash
scripts/ether-build exec cargo build --release -p gem_dungeon --example capture
node scripts/weapon-film.mjs $O/after --on crate --blow charged --weapons Knife,Sword,Axe,Maul
```
About ten seconds a weapon. It leaves each film, all of them in one at a fifth of the speed, and a sheet with a row for each weapon. Look at the sheet first:
- Cover the names. If you cannot tell the maul's row from the sword's, neither can the player.
- The blow should be about in the middle of the row. If the last pictures are still the wind-up, raise `--from`.
- `--on` takes `guard`, `clad`, `gob`, `golem`, `pair`, `crate`, `barrel`, `pillar`, `door` and `wall`. Keep the folder of before, and lay the two sheets under each other.

Sound is in neither. `crates/audio/examples/render.rs` writes sounds to files; how loud a hit is says nothing about how heavy it seems, so ask somebody to listen.

## 5. Then
1. Leave the smallest test that holds the sentence of step 1, both halves of it: the weapon that should, and the one that should not.
2. `judge-balance`, when harm, reach, time or a push of the living changed.
3. A number that anybody feels goes in `tuning.rs` or the weapon's row in `data.rs`. No weapon is named in a rule: ask its `Force`, its weight, its length.

**It works when** the names that moved are the ones in your sentence, and somebody who has not seen the change can point at the right row of the sheet.
