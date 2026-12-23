---
name: house-style
description: How rules, comments, names, tests, docs and commit messages are written in Gem Dungeon, so that a change looks as if it had always been there. Load it before writing or reviewing Rust, a test, a document or a commit message in this repository. The rules themselves are in AGENTS.md; this is how they look in code and prose.
---

# House style

`AGENTS.md` owns the rules. Read the file you are changing and one test file beside it: they are the style guide; this names what goes wrong.

## Is it there already?

Look before you write, and before you polish what somebody left: `git grep -niE 'slip|slick|grip' -- crates` for the **subject**, not for
the name you would give it, and the same in `tuning.rs` and `bank.rs`. Many rules exist, and a second one makes everything happen twice. Then
the right change is to extend the old one, or to delete the new one.

## Rules

**The material system does it.** What a thing does follows from its grains, their stuffs, how they are joined and what they carry, never
from which kind of thing it is. Before you write `if kind == ..`, or a threshold for one object, find the row in the bank (`Stuff::row`)
or the anatomy (`gem_matter::anatomy`) that should say it, or add one.

```rust
// before: a golem would have burnt
pub fn burnable(kind: MobKind) -> bool { parts(kind) && kind != MobKind::Warden }
// after: not `kind != MobKind::Golem`, but what is true of it and of the next one like it
pub fn burnable(kind: MobKind) -> bool { parts(kind) && kind != MobKind::Warden && !anatomy(figure(kind)).hard }
```
Questions asked of a stuff beside its row (`carries`, `slick`, `sears` in `bank.rs`) are the bank as well: ask those. Other lists of names
are still about; do not make them longer.

- A number goes in `tuning.rs`, in the module of its subject, with its unit in the comment.
- Chance comes from the seeded `Rng`. What is new and draws lots uses dice of its own (`Rng::named`), or every seed plays differently.
- No clock and no walk over a `HashMap` in `crates/core/src`.

## Layout

- **Never run `cargo fmt`.** The code is set by hand, lines are long, small things stay on one line; fmt would rewrite thousands of places.
- Touch only the lines you need. A new variant, entry or arm goes at the end, on a line of its own: branches add to the same lists,
  and saves and floors count some of them by place.
- In enums and structs a `///` after a comma belongs to the **next** item: `Step, /// The lab as it was a moment ago.` documents what
  follows `Step`. Add below such a pair, not between.

## Comments and names

- Plain English, a whole sentence with a full stop, no dashes, no jargon. Say why, or what is seen in the game; the code says what.
  `// Leaves of it, a hand across, thicker here and there, and never in rows.`
- What is, not what it was: no history, no TODO, no name of a task. History is for the commit.
- A module opens with `//!`: what it does, and what it leaves to whom. `core/src/beings.rs` is a good one.
- Names are short everyday words: `rang`, `wear`, `sears`, `mislaid`. Methods on `World` share one namespace across all files, so
  `git grep -n 'fn yourname'` first.

## Tests

- The name is a sentence that is true of the game: `a_holed_barrel_runs_out_where_the_hole_is`.
- It goes in the file in `tests/` that has the subject already; the helpers at the top of that file set the lab up.
- What the player does goes through `Input`; a creature may be put where it matters (`World::lab_beast`, its `mode`). Look at what came
  of it in the game, not at which function ran.
- Say what was measured when it fails, and hold on to the thing that could go wrong, not only to the one that went right:

```rust
// before
assert!(cast(&mut w, Power::Mend, UP, 0.) && !holed(&w));
// after
let had = left(&w);
assert!(had > 0. && cast(&mut w, Power::Mend, UP, 0.) && !holed(&w));
assert!(left(&w) <= had && had - left(&w) < 0.5, "what ran out of it is out: {had} then {}", left(&w));
```

## Commits and docs

- The subject is a sentence about the game, in at most about 90 letters, with a capital, no prefix and no full stop:
  `A door that has thawed looks it`, `Keep the power's tab clear of the face`. A body only for what the diff does not show, or why something was taken out.
- `docs/ETHER.md` says what is there and why, in the present tense, each thing in one place. A finished phase moves from the list to
  the text. Measured numbers say when and on what.

## Look at it once more

Before the commit, read the whole diff, and then this. The first line lets git see new files (`git reset -q` takes it back). The second
shows, outside tests, what asks for a name: each must be a row, or a list that has to have it. The third should print nothing. The fourth
shows bare numbers, which belong in `tuning.rs`, and throws of the run's own dice. In the last, only files you meant to change, and no
more lines taken out than you know of. No grep finds a comment that tells history: read them.

```bash
git add -N crates
git diff HEAD -- 'crates/*/src/*' | grep -nE '^\+.*(MobKind|ThingKind|Stuff|Figure)::[A-Z]'
git diff HEAD -- crates docs | grep -nE '^\+.*(TODO|FIXME|HashMap|SystemTime|Instant::now|thread_rng|—)'
git diff HEAD -- 'crates/core/src' ':!*/tuning.rs' | grep -nE '^\+.*([^.0-9][0-9]*\.[0-9]*[1-9][0-9]*|self\.rng\(\))'
git diff HEAD --stat
```
