---
name: why-in-lab
description: Find out why something happened in Gem Dungeon, or why it did not - a creature died, limps or went blind, oil burnt, armour gave way, a bot's run went wrong - by staging it in the lab without a window, reading the Why log, and leaving a test behind. For just seeing it use look-at-game.
---
# Why did that happen?

The lab is an ordinary floor under the ordinary rules, so what happens there is what happens in the dungeon. While it is watched it
writes down what each step did and by which rule (`core/src/why.rs`). A run writes nothing down.

## 1. Say it as one small set-up
One creature or one puddle, and the thing you suspect beside it. Where the lab's furniture stands is at the top of `core/src/lab.rs`.
Look first whether a test does it already: `git grep -n "fn .*burn" -- crates/core/tests` (or your word).

**Then the same without the thing you suspect.** For "why did it *not* happen" this is the only way: the answer is a line that is missing, and
only the other run shows which. `pour` lays 6 cells' worth, and `light` brings four seconds of fuel of its own, so it burns on bare floor
too; `lab_light_only` brings none.

## 2. Read the log
Quickest is a picture (`look-at-game` says how to build and run `capture`): put `page Why; shot why` at the end of a script.
```
clear; at 14.5 10; to 14.5 6.5; pitch -0.3; wait 2; pour Oil 14.5 7.3; pour Slag 14.5 7.5; wait 0.7; page Why; shot why
```
The page has only the last few lines, newest first, so a line that is not on it proves nothing. Several scripts like this, each without one thing,
are cheaper than a compile; run them in the background, for one can take half a minute. For all lines, as text, put a test at the end of `crates/core/tests/lab.rs`, whose
helpers (`bare`, `guard`, `run`, `aim`, `onto`, `said`) are there for it:
```rust
#[test]
fn oil_burns_where_slag_runs_into_it() {
    let mut w = bare(); // the lab, nobody in it, watched
    w.lab_do(|w| { w.lab_pour(Stuff::Oil, 14.5, 7.3); w.lab_pour(Stuff::Slag, 14.5, 7.5); });
    run(&mut w, 40);
    for l in &w.why().unwrap().lines { println!("{:.2}s x{} {}", l.at, l.times, l.says); }
    assert!(said(&w, "ember lit lamp oil"), "{:?}", w.why().unwrap().lines);
}
```
```bash
cargo test -p gem_core --release --test lab -- oil_burns --nocapture
```
What the lines mean:
- `ember lit lamp oil: MEETINGS row N`, `lamp oil met water: Float`: that row of `MEETINGS` in `matter/src/bank.rs`, counted from one. Find it by its two stuffs.
  The row says what the two do; when, how much and how far is in the rule that asks it: `wet.rs` (pools, putting out), `flow.rs` (what lies on what,
  setting), `ether.rs` and `heat.rs` (fire, warmth), `growth.rs`, `poison.rs`; the numbers are in `tuning.rs`.
- `fire at X, Y: fuel for N s`: how long it has yet to burn.
- `Bonehand head 39%: is blind`: too little is left of what the anatomy does it with (`matter/src/anatomy.rs`).
- `Bonehand ends: ..`: no life left, too little heart, or too little of it altogether. Three different faults.
- `came loose: N grains had no way to the heart`: nothing struck those; what they hung on is gone.
- `nothing has happened yet`: **no rule did anything.** That is an answer. A lit brazier, for one, warms what lies by it but never lights oil,
  under it or beside it.

## 3. What the log does not say
- Who lit a fire: `World::lit_by`. What one grain is, how hot, and what holds it: `World::look`, or `page Look` in a script.
- Anything done to the world from outside a step, unless it goes through `World::lab_do`.
- The same thing again within two seconds: that is one line, with `x N`. And only the last 60 lines are kept.

For what no line can say, colour the picture: `lens Bonds` (red is about to come off), `Hangs` (how far from the heart), `Heat`, `Wet`,
`Carries` (what a charge runs through), `Zone`, `Worn`, `Stuff`, `Owner`.

## 4. Find the moment, and keep it
- `stop` holds time, and `wait` then waits for nothing. `go` lets it on. `back` goes back about a second, more each time, **and leaves
  time held**: say `go` after it.
- `page Scene do keep_it; do` prints the whole set-up as one line, `lab1 at=.. seed=.. ..`. In a test `World::lab_read(line)` gives it
  back, with the seed and the place; then `watch(None)`, for it does not come watched. Not in it: marks on walls, doors, what the player carries.
- Step by step, in a test: `run(&mut w, 1)` in a loop, and stop or print when the thing is there.

## 5. Something that went wrong in a run
```bash
cargo run -p gem_core --release --example trace -- 7
```
Two minutes of a bot's run: every five seconds where it was, what it had and what it wanted, the events between, and the floor as it was left.
The number picks the run; its seed is `number * 7919 + 5`. When you know the place and the moment, stage that in the lab.

## 6. Leave a test
Turn the answer into the smallest test that would have caught it: what should happen, and in the same test the same without the cause, where it
must not. It goes beside the tests of that rule (`tests/wet.rs`, `flow.rs`, ..); `tests/lab.rs` is for the lab itself. Ask what became of the world (`w.fires.is_empty()`), and use the log's words only to say which rule. Take the `println!` out.

**It works when** you have seen it fail too: with the fix taken out, or, if the game was right all along, in a copy without the cause that you delete again. If it says `running 0 tests`,
the name you gave matches none, or this checkout shares its `target` folder with another and cargo ran that one's program: give it a folder of its own.
