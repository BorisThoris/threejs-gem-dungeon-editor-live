---
name: look-at-game
description: See something in Gem Dungeon without a window - screenshots or film of a creature whole or hurt, a room, fire and water, a real floor, a menu, a phone's shape - before and after a change, and report progress in pictures. Load it whenever a change can be seen. For why something happened use why-in-lab, for the browser check-web.
---
# Look at the game

`crates/game/examples/capture.rs` runs the real game and draws it on the graphics card without a window. Its head lists the commands, and
the comment above `fn lab` lists every word a script knows; read that before you guess one. These commands are for the Linux VM.

## 1. Build it, and keep the old one
```bash
cargo build -p gem_dungeon --example capture --release
C=${CARGO_TARGET_DIR:-target}/release/examples/capture
O=/mnt/d/agent-work/gem-dungeon/<date>-<task>; mkdir -p $O; cp $C $O/capture-before
```
Do this before you change anything: the copy is your "before". It knows only the words its own `capture.rs` had. If the change is already committed, `git switch --detach <base>`, build,
copy, and `git switch -`. Two checkouts must not share a `target` folder: cargo then takes one's program for the other's.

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
| a menu | `shot OUT.png --screen title`, or `--seed 7 --at 12 --screen pause` |
| a phone's shape | `lab DIR --size 844x390 --do "set touch; wait 3; shot phone"` |
| something that moves | `film OUT.mp4 --seed 7 --from 4 --seconds 3`; in the lab `roll NAME; move 9.5 9 to 9.5 5 -0.05 1; wait 1` |

A few seconds each. Scripts for `--do` that work as they are:
- Two guards in armour, whole, then cut by one swing, then coloured by part:
  `clear; wait 2; at 9.5 8.6; to 9.5 6; pitch -0.12; guard 9 6 clad; guard 10.2 6 clad; hold; wait 1.6; shot whole; at 9.6 7.4; hit; wait 0.6; at 9.5 8.6; shot hurt; lens Zone; shot parts`
- Any other creature: `clear; wait 2; at 9.5 9; to 9.5 6; pitch 0; beast Warden 9.5 6; hold; wait 1; shot warden`. The Crown, in its own chamber: `crown 7; wait 7; shot crown`
- Fire, then water on it: `clear; at 12.5 8.6; to 12.5 5; pitch -0.3; wait 2; pour Oil 12.5 5.8; light 12.5 5.8; wait 1.5; shot fire; pour Water 12.5 5.8; pour Water 12 5.8; wait 1; shot doused`

## 3. Stand where it can be seen
The lab is 15 by 10 tiles from 2 2, x east, y south; you start at 9.5 9.5 looking north. `core/src/lab.rs` says where its furniture is.
- 2.5 to 3 tiles from a creature shows all of it; 1.2 to 1.5 is a sword's reach. So step in, `hit`, step back, `shot`.
- What lies on the floor wants `pitch -0.3`. `--no-hud` takes the interface away, `panel off` the workbench.

## 4. LOOK at every picture
Open the file and look. That the command ended well says nothing about what is in it. What goes wrong:
- **Black specks or a half-dissolved picture:** the way in was still pouring. `wait 2` first (3 in a `--lab-room`).
- **A heap of bones:** a guard has not got up yet. `wait 1.6`. Without `hold` it walks at you meanwhile.
- **Nobody there:** a bare guard dies of two blows. Give it armour, or strike once.
- **A door or a wall, close up:** the bot was going through it. Another `--at`; the last line says room and state.
- **A black card with a title, or a cloud of dots:** the stairs, and the way in after them. `wait 7` after `crown`, `--at 6` or later with `--depth 4`.
- **`not the graphics card`:** it refused a software renderer. Never pass `--any-gpu`. The last line of `shot` and `lab` names the card: it
  must say `NVIDIA GeForce RTX 3090`. The `dzn is not a conformant` lines are noise.

## 5. Before and after
The same script gives the same picture to the pixel, so run it with both programs, each into a folder of its own, and compare:
```bash
gpuq timeout 400 gpu-vulkan $O/capture-before lab $O/before --do "<the same words>"
compare -metric AE $O/before/hurt.png $O/after/hurt.png null:
montage $O/before/hurt.png $O/after/hurt.png -tile 2x1 -geometry +8+0 $O/hurt-before-after.png
```
`0` is no difference at all: right for a change that should not show, and a fault for one that should. An open panel
shows the milliseconds of a step, which are never the same: `panel off` before a shot that is to be compared.

## 6. Report in pictures
The user wants to see progress, not read of it. When something can first be seen, and again when it is done, show one to three pictures:
- From the running game at its own size, 1920x1080 as it comes, in real play or on a real floor where it can be.
- Nothing touched up, and nothing staged that the game does not do. Before and after side by side where something changed.
- With each, one plain sentence, in a `.txt` of the same name: what the player sees, and what is new about it.
  `node scripts/report-sheets.mjs $O` then puts those not shown yet on sheets to read on a phone, and prints where they are.
- Look first. If the new thing is not plain to see, take it again: closer, lower, a better moment.
- A rule that does not show: a lens, the Why page, or the table a tool printed.

They stay in the task's folder under `D:\agent-work\gem-dungeon\` (`/mnt/d/...`) with a `SAFE_TO_DELETE` file, never in the repository.

**It works when** the last line names the RTX 3090, you have looked at the picture, and somebody who knows nothing of the change could point at it.
