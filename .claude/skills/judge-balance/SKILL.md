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
OUT=<a folder outside the repository, not in /tmp>
cargo build -p gem_core --release --example sweep --example cost && cp target/release/examples/{sweep,cost} $OUT/
# .. the change ..
cargo build -p gem_core --release --example sweep --example cost && cp target/release/examples/sweep $OUT/sweep-new && cp target/release/examples/cost $OUT/cost-new
$OUT/sweep --runs 200 --styles plain --threads 2 --out $OUT/base.tsv | tee $OUT/base.txt
$OUT/sweep-new --runs 200 --styles plain --threads 2 --out $OUT/new.tsv | tee $OUT/new.txt
```
Four minutes a side. What kills is only in the text, not in the file. For a number that holds for everybody take `plain,brawler`; for anything else see section 4.
`cost` is only for what can make a step slower.

A seed gives the same run on any machine and under any load. `--from 200` plays the next ones. It will not begin while the load is 40 or
more (exit 3): let one command in the background try again every few minutes, and if it stays shut say that it was not measured. A line `BROKEN` is a rule that was broken or a panic, with its seed, and goes before all balance. If you do keep the
base in a second checkout, give it **its own `target/`**: two that share one run each other's rules without a word.

## 2. Is it more than chance?

Both sides play the same seeds, so count the runs that changed sides, and not only the sums:

```bash
awk -F'\t' 'FNR==1{next} NR==FNR{was[$1,$2]=$4;next} {s[$1];a=was[$1,$2]=="Won";b=$4=="Won";l[$1]+=a&&!b;g[$1]+=b&&!a} END{for(k in s)print k,l[k],"lost,",g[k],"gained; more than chance if they differ by more than",2*sqrt(l[k]+g[k])}' $OUT/base.tsv $OUT/new.tsv
```

By reckoning, for bots that get out of two or three runs in four, and only if you have no pairs: two sums of 200 have to be 19 apart, of 600 33, and of 60
ten. So 60 runs find only what is broken. Nothing to see in 200 is not "no difference": say how large a one you would have missed.
Decide on the number of runs before you look, not after.

This count of pairs decides. Which seeds turned, and who ended them:

```bash
awk -F'\t' 'FNR==1{for(i=1;i<=NF;i++)c[$i]=i;next} NR==FNR{was[$1,$2]=$4;next} was[$1,$2]!=$4{print $1,$2,was[$1,$2],"->",$4,$c["by"]}' $OUT/base.tsv $OUT/new.tsv
```

**Whether it is fair is not a matter of chance.** No number is written down for it. Give the escapes before and after, how sure the direction is, and what
kills now that did not; whoever wants the change decides. A cause picked out of fifteen because it grew is a lead, not a finding: play other seeds for it.

## 3. What kills, and what is used

`sweep` says it under every style. `killed by` is who ended a run, `hurt by` who landed each blow (`dives` are Harriers coming down, hit or not), and `done` how often a thing was done, in how
many runs it was done, and in how many it could have been: `whet 0.3 (128/244)` is every other one who could. The columns `f1 f2 f3` of the
file are seconds on each floor, `stuck` where time ran out. Then look at one run that turned, by its seed:
`$OUT/sweep --runs 1 --from 12 --styles plain --tell`.

## 4. Who plays, and what no bot can tell you

`plain` only wants to get through: it binds nothing, works no power, bars no door, keeps its lamp. So a new tool, stuff or trap is no
matter to it, unless it kills. The others have habits (`Style::pieces` in `play/mod.rs`): `careful` goes round everybody and mends itself,
`brawler` hunts with a bound edge, `tinkerer` uses all three powers, edges and walls, `arsonist` fire and water, `thief` darkness and
bars. Take the one that would use what you changed. What a habit is worth, on the same seeds:

```bash
$OUT/sweep-new --runs 200 --styles tinkerer --threads 2 --without mend --out $OUT/less.tsv
```

against the same without `--without`; `--with torch` gives one. None of them marks a wall or drops a key, and all of them know the floor
plan. What nobody has a habit for shows up as nothing: that is no sign that it is balanced. And a new danger kills bots more often than people, until they are told to fear it: look at what kills before you make it weaker.

## 5. What a step costs

`$OUT/cost` and `$OUT/cost-new`, twice each, 20 s a time. It counts the time the thread worked, not the time that passed.
Still the same program twice differed by a quarter in the 99th of some scenes, once by 39 in a hundred, and the worst step is chance: believe what
shows in both pairs and is more than that. The columns behind (grains, pools, fires, bodies) must be the same on both sides, or the
scene has changed and not the speed. The budget is in `docs/ETHER.md`.

## 6. Prove that it measures

The same file from both sides (`cmp $OUT/base.tsv $OUT/new.tsv`) means that your change was not in what ran, more often than that it does
nothing. So harm the game on purpose, in `tuning.rs`: `HURT_GRACE` from 1.5 to 0.5. Build, copy the program as `sweep-harm`, and
`$OUT/sweep-harm --runs 60 --styles plain --threads 2 --out $OUT/harm.tsv`; the awk above takes the first 60 of the base with it. The file must differ, and more runs be lost than gained.
Then `git checkout -- crates/core/src/tuning.rs` and build again: a program that is the same as before to the byte (`cmp`) needs no sweep.
