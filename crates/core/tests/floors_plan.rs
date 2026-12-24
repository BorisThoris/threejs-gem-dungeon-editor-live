//! The drawing of a floor from above (`examples/floors`) leaves nothing out without saying so.
use gem_core::map::*;
use gem_core::{Delver, World, tries};

#[path = "../examples/floors/plan.rs"]
#[allow(dead_code)]
mod plan;
use plan::*;

/// The kinds in an enum of `map.rs`, as they are written there: nothing else lists every kind of thing.
fn written(name: &str) -> Vec<String> {
    let src = include_str!("../src/map.rs");
    let from = src.find(&format!("pub enum {name} {{")).expect("it is in map.rs");
    let body = &src[src[from..].find('{').unwrap() + from + 1..];
    let bare: String = body[..body.find('}').unwrap()].lines().map(|l| l.split("//").next().unwrap()).collect::<Vec<_>>().join(" ");
    bare.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// Fails when a kind is new: give it a row in `THINGS` or `MOBS` in `examples/floors/plan.rs`. Until then it is a loud mark.
#[test]
fn every_kind_has_a_look() {
    let (things, mobs): (Vec<String>, Vec<String>) = (THINGS.iter().map(|t| format!("{:?}", t.0)).collect(), MOBS.iter().map(|m| format!("{:?}", m.0)).collect());
    let (all, foes) = (written("ThingKind"), written("MobKind"));
    assert!(all.len() > 40 && foes.len() >= tries::MOBS.len(), "map.rs is not read right: {all:?} {foes:?}");
    let not = |all: &[String], has: &[String]| all.iter().filter(|k| !has.contains(k)).cloned().collect::<Vec<_>>();
    assert_eq!((not(&all, &things), not(&foes, &mobs)), (vec![], vec![]), "no look in examples/floors/plan.rs");
    for (k, l) in THINGS.iter().map(|t| (format!("{:?}", t.0), t.1)).chain(MOBS.iter().map(|m| (format!("{:?}", m.0), m.1))) {
        assert!(l.art.split('|').count() == 7 && l.art.split('|').all(|r| r.len() == 7 && r.bytes().all(|b| b"x.o+".contains(&b))), "{k} is not seven by seven");
        assert_ne!(l.rgb, LOUD, "{k} looks like something nobody knows");
    }
    for (i, a) in THINGS.iter().enumerate() { for b in &THINGS[..i] { assert!(a.1.art != b.1.art && a.0 != b.0, "{:?} and {:?} look the same", a.0, b.0); } }
    // Every letter can be drawn: one that is in neither table stops here.
    for (_, l) in MOBS { Page::new(9, 9, LOUD).mark(l, 4, 4, 1); }
    for (i, a) in MOBS.iter().enumerate() { for b in &MOBS[..i] { assert!(a.1.letter != b.1.letter && a.0 != b.0, "{:?} and {:?} have one letter", a.0, b.0); } }
}

/// What the plan has is what the world has, counted here in another way.
#[test]
fn a_plan_has_what_the_world_has() {
    for (seed, depth) in (1..=4).flat_map(|s| (1..=3).map(move |d| (s, d))) {
        let w = if depth == 1 { World::new(seed, Delver::ALL[0]) } else { World::lab_on(Floor::generate(seed, depth, Options::default())) };
        let p = Plan::of(&w, vec![], (0, 0));
        assert_eq!(p.strangers(), Vec::<String>::new(), "seed {seed} depth {depth}");
        let n = |sort: &str, away: bool| p.count().iter().filter(|(s, _)| s.sort == sort && s.away == away).map(|c| c.1).sum::<usize>();
        let still = w.floor.tiles.iter().filter(|t| **t == Tile::Water).count();
        let gone = w.floor.things.iter().filter(|t| t.gone).count();
        assert_eq!((n("thing", false), n("thing", true)), (w.floor.things.len() - gone, gone));
        assert_eq!(n("mob", false) + n("mob", true), w.mobs.len());
        assert_eq!(n("stuff", false), w.pools.cells.len() + w.growth.cells.len() + still);
        assert_eq!((n("room", false), n("made", false), n("door", false), n("wall", false), n("fire", false)), (w.floor.rooms.len(), w.floor.made.len(), w.floor.doors.len(), w.building.weak.len(), w.fires.len()));
        assert_eq!(n("secret", false), w.secrets.hollows.len() + w.secrets.stowed.len() + w.secrets.frozen.len());
        // The way drawn is as long as the one the score goes by.
        let far = w.floor.steps(w.floor.start)[w.floor.idx(w.floor.exit.0, w.floor.exit.1)];
        assert_eq!(p.walk, far as i32, "seed {seed} depth {depth}");
        assert!(w.floor.made.iter().all(|m| p.line(&[]).contains(&format!("{}:{}", m.room, m.what.name()))));
    }
}
