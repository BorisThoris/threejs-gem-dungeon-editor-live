---
name: look-at-game
description: See something in Gem Dungeon without a window - screenshots or film of a creature whole or hurt, a room, fire and water, a real floor, a menu, a phone's shape - compare it before and after a change, and report progress in pictures. Load it whenever a change can be seen. For why something happened use why-in-lab, for the browser check-web. Not for cutting trailers.
---
# Look at the game

`crates/game/examples/capture.rs` runs the real game and draws it on the graphics card without a window. Its head lists the commands, and
the comment above `fn lab` lists every word a script knows; read that before you guess one. These commands are for the Linux VM.

## 1. Build it once
```bash
cargo build -p gem_dungeon --example capture --release --features look
C=target/release/examples/capture
O=/mnt/d/agent-work/gem-dungeon/<date>-<task>; mkdir -p $O
```
A change to a shader or to what is under `assets/` needs no second build: put `--from .` after the command, and it reads them from
this checkout. `$C check --from .` says in a moment whether the shaders are right. A change to Rust needs the build.
`$C list` has every room, biome, creature and thing there is a name for.

## 2. Draw
```bash
unset DISPLAY WAYLAND_DISPLAY PULSE_SERVER
gpuq timeout 400 gpu-vulkan $C lab $O/after --do "clear; wait 2; shot room"
```
| to see | use |
|---|---|
| one thing, staged | `lab DIR --do "words; words"`, or `--script FILE` with a line for each step |
| one of the dungeon's own rooms | `lab DIR --lab-room smithy --do "wait 3; shot smithy"` (names: `Place::ALL` in `scene.rs`) |
| real play on a real floor | `shot OUT.png --seed 7 --at 20`; `--depth 2 --at 40` for a deeper floor |
| the land above, by hour and weather | `lab DIR --do "above 7; sky 21 0.6 0.7 0 0 0.5 0.6; wait 3; shot rain"` (hour, cloud, rain, snow, mist, wind, warmth) |
| a menu | `shot OUT.png --screen title`, or `--seed 7 --at 12 --screen pause` |
| a phone's shape | `lab DIR --size 844x390 --do "set touch; wait 3; shot phone"` |
| something that moves | `film OUT.mp4 --seed 7 --from 4 --seconds 3`; in the lab `roll NAME; move 9.5 9 to 9.5 5 -0.05 1; wait 1` |

A few seconds each. Scripts for `--do` that work as they are:
- Two guards in armour, whole, then cut by one swing, then coloured by part:
  `clear; wait 2; at 9.5 8.6; to 9.5 6; pitch -0.12; guard 9 6 clad; guard 10.2 6 clad; hold; wait 1.6; shot whole; at 9.6 7.4; hit; wait 0.6; at 9.5 8.6; shot hurt; lens Zone; shot parts`
- Any other creature: `clear; wait 2; at 9.5 9; to 9.5 6; pitch 0; beast Warden 9.5 6; hold; wait 1; shot warden`
- The Crown, before and after a blow: `crown 7; hold; wait 7; at 13.5 16.2; pitch 0.08; wait 0.3; shot before; at 13.5 14.3; pitch 0; wait 0.2; hit; at 13.5 16.2; pitch 0.08; wait 0.6; shot after`
- Oil on fire: `clear; wait 3; at 9.5 9; to 9.5 5; pitch -0.25; pour Oil 9 6; pour Oil 9.6 6.2; light 9 6; light 9.6 6.2; wait 2; shot fire`.
  It is sparks over a stain that turns black, not a sheet of flame.

## 3. Stand where it can be seen
The lab is 15 by 10 tiles from 2 2, x east, y south; you start at 9.5 9.5 looking north. `core/src/lab.rs` says where its furniture is.
- 2.5 to 3 tiles from a creature shows all of it, 3.7 for the Crown; 1.2 to 1.5 is a sword's reach (1.8 for the Crown). So step in, `hit`,
  step back, `shot`. A blow that misses says nothing: see that a wound or a shorter bar came of it.
- `hold` stops everything that lives. Say it before a long `wait`, or you are struck meanwhile.
- The hand covers the lower left and the sword the right: put the thing between, around 9.5 6. In another room, a first run with
  `--lab-room NAME` prints where you and everything else stand.
- What lies on the floor wants `pitch -0.3`. `--no-hud` takes the interface away, `panel off` the workbench.

## 4. LOOK at every picture
Open the file and look. That the command ended well says nothing about what is in it. What goes wrong:
- **Black specks or a half-dissolved picture:** the way in was still pouring. `wait 2` first (3 in a `--lab-room`).
- **A heap of bones:** a guard has not got up yet. `wait 1.6`. Without `hold` it walks at you meanwhile.
- **Nobody there:** a bare guard dies of two blows. Give it armour, or strike once.
- **A door or a wall, close up:** the bot was going through it. Another `--at`; the last line says room and state.
- **A line of advice across the picture:** the game teaching. `wait 6` lets it pass, or `--no-hud`.
- **A black card with a title, or a cloud of dots:** the stairs, and the way in after them. `wait 7` after `crown`, `--at 6` or later with `--depth 4`.
- **`not the graphics card`:** it refused a software renderer. Never pass `--any-gpu`. The last line of `shot` and `lab` names the card: it
  must say `NVIDIA GeForce RTX 3090`. The lines with `dzn is not a conformant` and `Dropped Escape call` are noise.

## 5. Before and after
The same program gives the same picture to the byte, so every difference is real:
```bash
node scripts/eyes.mjs --only creature         # against where this branch left ether-engine; --base COMMIT for another
```
It photographs what `scripts/scenes.txt` stages and every creature, stuff and room, now and then, and builds the program of the base
itself, once. `--only` takes part of a name, as `$C names` spells it (`--only Golem`); without it that is everything. The program here is built too, unless you say `--as-built`. `All N are the same` is right for a change that should not show, and a fault for one that should.
What differs comes with its size and place, and side by side on the sheets it names at the end. Look at them: a difference in the picture
of a golem may lie on the barrel behind it. Something you did not mean to change is as likely to be there as what you did. `eyes.mjs sheet creatures` (or `stuffs`, `rooms`) puts them all on one page.

For a scene of your own, give it a file of them with `--scenes FILE`; `scenes.txt` shows how one is written. Shoot with `panel off`: an open panel
shows the milliseconds of a step, which are never the same.

## 6. Report in pictures
The user wants to see progress, not read of it. When something can first be seen, and again when it is done, show one to three pictures:
- From the running game at its own size, 1920x1080 as it comes, in real play or on a real floor where it can be.
- Nothing touched up, and nothing staged that the game does not do. Where something changed, before and after in **one** picture:
  `montage before.png after.png -tile 2x1 -geometry +8+0 crown-1-one-blow.png`.
- With each, one plain sentence, in a `.txt` of the same name: what the player sees, and what is new about it.
  `node scripts/report-sheets.mjs $O` then puts those not shown yet on sheets to read on a phone, and prints where they are.
- Look first. If the new thing is not plain to see, take it again: closer, lower, a better moment.
- A rule that does not show: a lens, the Why page, or the table a tool printed.

They stay in the task's folder under `D:\agent-work\gem-dungeon\` (`/mnt/d/...`) with a `SAFE_TO_DELETE` file, never in the repository.

**It works when** the last line names the RTX 3090, you have looked at the picture, and somebody who knows nothing of the change could point at it.
