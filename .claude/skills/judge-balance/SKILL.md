---
name: judge-balance
description: Find out whether Gem Dungeon is still fair, and still fast enough, after a rule, number, creature or room has changed, or two branches were joined. Bots play the same runs before and after; this says which program answers what, what difference is more than chance, and what bots cannot tell. Not for one odd event in the lab.
---

# Judge the balance

A green test is not an answer. `the_dungeon_can_be_finished` fails only under 18 escapes of 60, and `the_crown_can_be_taken` only under 4
of 12: half the runs can be lost without a word.

| To know | Ask |
|---|---|
| whether a change made it harder, what kills, what is used, what a habit is worth | `--example sweep` |
| whether it can still be finished at all, and the Crown taken | `--test playthrough` |
| what the made rooms kill | `--example made -- 0 600` |
| what goes on in one run | `sweep --tell`, for one seed |
| what a step costs | `--example cost` |

## 1. The same measure on both sides

Compare with the commit you started from, never with a number somebody wrote down: **the bot changes too**. One mend to it, with no rule
touched, took 235 escapes of 400 to 262. So both sides need the same `bot.rs` and `play/`. Keep the program from before:

```bash
OUT=$(mktemp -d)
cargo build -p gem_core --release --example sweep --example cost && cp target/release/examples/{sweep,cost} $OUT/
# .. the change ..
cargo build -p gem_core --release --example sweep --example cost
$OUT/sweep --runs 200 --styles plain --threads 2 --out $OUT/base.tsv
target/release/examples/sweep --runs 200 --styles plain --threads 2 --out $OUT/new.tsv
```

A seed gives the same run on any machine and under any load. `--from 200` plays the next ones. It will not begin while the load is 40 or
more (exit 3). A line `BROKEN` is a rule that was broken or a panic, with its seed, and goes before all balance. If you do keep the
base in a second checkout, give it **its own `target/`**: two that share one run each other's rules without a word.

## 2. Is it more than chance?

Both sides play the same seeds, so count the runs that changed sides, and not only the sums:

```bash
awk -F'\t' 'FNR==1{next} NR==FNR{was[$1,$2]=$4;next} {s[$1];a=was[$1,$2]=="Won";b=$4=="Won";l[$1]+=a&&!b;g[$1]+=b&&!a} END{for(k in s)print k,l[k],"lost,",g[k],"gained; more than chance if they differ by more than",2*sqrt(l[k]+g[k])}' $OUT/base.tsv $OUT/new.tsv
```

By reckoning, for bots that get out of two runs in three: without looking at the pairs, two sums of 200 have to be 19 apart, of 600 33, and of 60
ten. So 60 runs find only what is broken. Nothing to see in 200 is not "no difference": say how large a one you would have missed.
Decide on the number of runs before you look, not after.

## 3. What kills, and what is used

`sweep` says it under every style. `killed by` is who ended a run, `hurt by` who took each life, and `done` how often a thing was done, in how
many runs it was done, and in how many it could have been: `whet 0.3 (128/244)` is every other one who could. The columns `f1 f2 f3` of the
file are seconds on each floor, `stuck` where time ran out. Then look at one run that turned, by its seed:
`$OUT/sweep --runs 1 --from 12 --styles plain --tell`.

## 4. Who plays, and what no bot can tell you

`plain` only wants to get through: it binds nothing, works no power, bars no door, keeps its lamp. So a new tool, stuff or trap is no
matter to it, unless it kills. The others have habits (`Style::pieces` in `play/mod.rs`): `careful` goes round everybody and mends itself,
`brawler` hunts with a bound edge, `tinkerer` uses all three powers, edges and walls, `arsonist` fire and water, `thief` darkness and
bars. Take the one that would use what you changed. What a habit is worth, on the same seeds:

```bash
target/release/examples/sweep --runs 200 --styles tinkerer --threads 2 --without mend --out $OUT/new.tsv
```

against the same without `--without`; `--with torch` gives one. None of them marks a wall or drops a key, and all of them know the floor
plan. What nobody has a habit for shows up as nothing: that is no sign that it is balanced. And a new danger kills bots more often than people, until they are told to fear it: look at what kills before you make it weaker.

## 5. What a step costs

`$OUT/cost` and `target/release/examples/cost`, twice each, 20 s a time. It counts the time the thread worked, not the time that passed.
Still the same program twice differed by a quarter in the 99th of some scenes, once by 39 in a hundred, and the worst step is chance: believe what
shows in both pairs and is more than that. The columns behind (grains, pools, fires, bodies) must be the same on both sides, or the
scene has changed and not the speed. The budget is in `docs/ETHER.md`.

## 6. Prove that it measures

The same file from both sides (`cmp $OUT/base.tsv $OUT/new.tsv`) means that your change was not in what ran, more often than that it does
nothing. So harm the game on purpose, in `tuning.rs`: `HURT_GRACE` from 1.5 to 0.5. The file must change, and fewer get out.
Then `git checkout -- crates/core/src/tuning.rs`, build again, and `cmp` must say nothing.
