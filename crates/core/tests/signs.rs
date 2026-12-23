//! What lies at the mouth of a way down is true of what is under it, and stays there to be seen.

use gem_core::map::*;
use gem_core::signs::sign_at;
use gem_core::ways::UP;
use gem_core::*;
use gem_matter::Stuff;
use std::collections::BTreeMap;

/// What most of what lies there is.
fn lies(w: &World, by: usize) -> Option<Stuff> {
    let (x, y) = sign_at(by);
    let mut n: BTreeMap<String, (u32, Stuff)> = BTreeMap::new();
    let mut see = |s: Stuff| n.entry(format!("{s:?}")).or_insert((0, s)).0 += 1;
    for g in w.grains.iter().filter(|g| (g.x - x).hypot(g.y - y) < 0.9) { see(g.stuff); }
    for k in 0..64 {
        let (x, y) = (x + (k % 8) as f32 * 0.15 - 0.5, y + (k / 8) as f32 * 0.15 - 0.5);
        for p in [&w.pools, &w.growth] { if let Some((s, _)) = p.at(x, y) { see(s); } }
    }
    n.into_values().max_by_key(|v| v.0).filter(|v| v.0 > 5).map(|v| v.1)
}
fn take(w: &mut World, n: i32) {
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == n).expect("a stair").clone();
    let (o, depth) = (t.out(), w.depth);
    let p = &mut w.player;
    (p.x, p.y) = (t.x + o.0 * 1.2, t.y + o.1 * 1.2);
    (p.px, p.py, p.face) = (p.x, p.y, (-o.1).atan2(-o.0));
    for k in 0..240 { w.step(&Input { aim: Some(w.player.face), use_: k % 6 == 3, ..Default::default() }); if w.depth != depth { return; } }
    panic!("stair {n} on {depth} of {} does nothing", w.seed);
}
fn rest(w: &mut World, secs: u32) { for _ in 0..secs * 60 { w.step(&Input::default()); w.events.clear(); } }

#[test]
fn a_sign_is_true() {
    let mut told: BTreeMap<String, [u32; 3]> = BTreeMap::new();
    for seed in 1..=30 { for by in 0..3 {
        let mut w = World::above(seed, Delver::ALL[seed as usize % Delver::ALL.len()]);
        // Twice: the run's own dungeon, and the one after it.
        for dive in 0..2 {
            rest(&mut w, 2);
            let s = lies(&w, by).unwrap_or_else(|| panic!("seed {seed} way {by} dive {dive}: nothing lies there"));
            told.entry(format!("{s:?}")).or_default()[by] += 1;
            take(&mut w, by as i32);
            let f = &w.floor;
            let steps = f.steps(f.start);
            let about = |is: &dyn Fn(Stuff) -> bool| f.made.iter().flat_map(|m| &m.lies).any(|l| is(l.stuff) && steps[f.idx(l.x, l.y)] < 20);
            let water = s == Stuff::Water && (0..f.tiles.len()).any(|i| f.tiles[i] == Tile::Water && steps[i] < 20);
            let own = w.underfoot(f.start.0, f.start.1);
            assert!(about(&|k| k == s) || water || own.stuff == s || s == Stuff::Ash && about(&gem_matter::bank::sears), "seed {seed} way {by} dive {dive}: {s:?} at the mouth, and none of it below");
            if dive == 0 { take(&mut w, UP + by as i32); }
        }
    } }
    println!("what lay at the gate, the cave and the cellar, of 60 each: {told:#?}");
    for by in 0..3 { assert!(told.values().filter(|n| n[by] > 0).count() > 1, "way {by} always says the same"); }
}

#[test]
fn a_sign_stays_and_does_no_harm() {
    for seed in 1..=12 {
        let mut w = World::above(seed, Delver::ALL[0]);
        rest(&mut w, 2);
        let was: Vec<_> = (0..3).map(|by| lies(&w, by)).collect();
        rest(&mut w, 120);
        assert_eq!(was, (0..3).map(|by| lies(&w, by)).collect::<Vec<_>>(), "seed {seed}");
        assert!(w.fires.is_empty() && w.stats.lives_lost == 0, "seed {seed}: it burns");
    }
}

/// Two floors are drawn to know what to lay there: that is what a place above costs to come into.
#[test]
fn coming_up_does_not_take_long() {
    let mut all: Vec<_> = (1..=20).map(|seed| { let t = std::time::Instant::now(); let w = World::above(seed, Delver::ALL[0]); assert!(w.is_above()); t.elapsed().as_secs_f32() * 1000. }).collect();
    all.sort_by(f32::total_cmp);
    println!("a world above is made in {:.1} ms, at worst {:.1}", all[10], all[19]);
    assert!(all[10] < 400.);
}
