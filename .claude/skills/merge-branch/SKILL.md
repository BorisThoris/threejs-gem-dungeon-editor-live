---
name: merge-branch
description: Merge a long-lived branch of Gem Dungeon into the branch everything comes together on, after others have changed the same files. Load it before a git merge, for conflicts, for code that was right on each branch and is wrong once joined, or when the pinned floor fingerprint in tests/generation.rs differs. Not for a rebase or a push.
---

# Merge a branch

The conflicts git shows are the easy half, and a script settles most of them. What costs a day merges without a word: one side changes
a function that the other has moved, or makes a rule that the other's new creature ought to obey.

## 1. Look, and merge

```bash
B=the-branch                                         # what comes in; you stand on the branch it goes into
BASE=$(git merge-base HEAD $B)
git log --oneline --no-merges $BASE..$B; git diff --stat $BASE $B
node scripts/merge.mjs $B -m "Merge $B: <what it brings, for a player>"
```

It wants a clean tree, files that git does not know included. It settles Rust word by word, keeps both where the order says nothing, ours
first, and commits if nothing is left (`Merged as ..`, exit 0). What it will not guess it names as `REFUSED file:line why`; then the
merge stays open (exit 1). It compiles nothing.

## 2. Settle what it refused

`git diff` shows those places alone, with what was there before both between the two. `git diff $BASE HEAD -- file` is what ours did.
Keep what **both** do:

| It says | Do |
|---|---|
| statements at one place | they go in turn, and may draw from one rng: ours first, theirs after, unless one needs what the other makes |
| changed one number alike | `[Stuff; 21]` on both sides, one new stuff each: it is 22. Count, or let the compiler say it |
| both changed the same words; the same round brackets | take the longer change, and put the other's into it by hand |
| one side took out what the other changed | deleted, or **moved**: `git grep -n 'fn name'`. Drop the old one, and carry what the other had changed over to the new place |
| both added a name | rename the newer one, to say whose it is. Methods on `World` share one namespace across files |
| the common ancestor is itself in conflict | the two have been merged into each other before. Read both sides whole |
| not Rust text | shaders, documents: by hand. `cargo check` reads no shader: `cargo test -p gem_render --release --lib shaders_translate` does |

Never `git checkout --ours` or `--theirs` on a whole file: it throws the other side's quiet changes away too.

```bash
git grep -nE '^(<<<<<<<|\|\|\|\|\|\|\||=======|>>>>>>>)' -- crates docs scripts       # must print nothing
git add -u && git commit -m "Merge $B: .."
cargo check --workspace --all-targets --release --keep-going
```

Expect two rounds all the same: a new stuff that a new table has no row for, a field that a struct has got (look for every place that
writes one out: `git grep -n 'Name {'`), a function that theirs calls and ours has done away with. Do not bring that one back. Read what
it really did and find what took its place; if nothing did, write what theirs meant by it. Mend, and `git commit --amend`.

## 3. What neither script nor compiler asks

This is nearly all the work, and it is reading. Go through theirs first, then the same with `HEAD^1` for `$B`.

```bash
git diff $BASE $B -- crates | grep -E '^\+ *(pub )?(const|fn|enum|struct) '            # what theirs brought
git diff $BASE $B -- crates | grep -E '^-.*const [A-Z]'                               # numbers it changed
```
Look each of those up with `git grep -nw NAME` in what is joined now, and read the places that the other side wrote. What to look for:

- **A byte or number that both gave a meaning.** What goes to the shaders is packed (`meta_.w`, `& 7u`, `> 127u` in `level.wgsl`, and who fills
  it in `render/src/level.rs`). One side marked a fallen roof with 255 where the other took all above 127 for wild ground: holes were ploughed earth.
- **A number that the other tuned against.** One side made slopes steeper, the other weighed a slope against a blow.
- **A rule and a newcomer.** New stuffs, creatures and things against the other's new rules: does a tree's way of falling hold for a
  flower bed? And the lists by name: `is_solid`, `flammable`, `dress`, `THINGS` and `MOBS` in `tries.rs` and in `examples/floors/plan.rs`; the add-*
  skills say what each is for. Better that the rule asks the bank than that the list gets longer.
- **A table that ends in `_ =>`.** A new stuff gets what is left over, and nobody says so: in `bank::runs` a new fluid runs at 0,
  which `flow.rs` takes for solid.
- **One event, two owners.** Both sides wear the blade, ring the bell or call `World::came` for the same blow: it happens twice.
- **New ground.** What grows, freezes or runs by itself now does so in rooms the other side promised to leave as they were.
- **What is shown and kept.** Lab words, scenes (`scene.rs`), saves (`save.rs`) and captions know only their own side's things.

## 4. The floors

`the_same_seed_is_the_same_floor_everywhere` pins a fingerprint. If one side changed it, that one is right, as long as the other did not
touch the floors. If both did, **neither** is: `cargo test -p gem_core --release --test generation the_same_seed` prints the new one.
Write it down only if a side meant to change floors, or the test reads more than before. Otherwise something new draws from the
floor's dice and should have its own: mend that, and leave the number.

## 5. Prove it

`node scripts/check.mjs --base HEAD^1` runs clippy, the web build and the tests of all that the merge can reach, mostly the whole suite
(`scripts/suite.mjs`), and stops at the first failure; `--dry` says what it would do. What passed on both sides and fails now is one of
section 3: mend it in the merge, not in the test. What fails on theirs alone too was never finished: the merge does not go in until whoever wrote it has mended that. It measures no balance and draws no picture: for the first `judge-balance`, before and after, since two fair
changes can be unfair together. `docs/ETHER.md` tells of what came in; if it stood in the list of what is being built, take it out there.

On `main` the script has raised the version on the title page as well, once for everything since the last push. If the merge stayed open, or
the branch came in by a fast-forward, run `npm run version:next` when it is committed. `npm run version:check` says whether it is right.

Then `git show --remerge-diff` shows what the script and you did, and nothing that git did. A line taken out there and found nowhere
else is somebody's work that you have lost; in a function that moved, look twice.
