//! Rooms that were for something without belonging to a wing: what is in them follows from it.

use gem_core::map::*;
use gem_core::place::Purpose;
use gem_core::state::World;
use gem_core::tuning::FLOORS;

const SINGLE: [Purpose; 5] = [Purpose::Workshop, Purpose::Nursery, Purpose::Archive, Purpose::Haven, Purpose::Mine];
/// Keep only what these two read-only tests ask of each floor, in seed order.
struct House { rooms: [Vec<RoomKind>; 5], havens: Vec<(Vec<MobKind>, &'static str, bool, bool)> }
fn houses() -> &'static [House] {
    static HOMES: std::sync::OnceLock<Vec<House>> = std::sync::OnceLock::new();
    HOMES.get_or_init(|| first(60).map(|w| {
        let mut rooms: [Vec<RoomKind>; 5] = Default::default();
        let mut havens = vec![];
        for (r, room) in w.floor.rooms.iter().enumerate() {
            let purpose = w.floor.site(r).purpose;
            if let Some(k) = SINGLE.iter().position(|p| *p == purpose) { rooms[k].push(room.kind); }
            if purpose == Purpose::Haven {
                let who = w.mobs.iter().filter(|m| m.room == r as i32).map(|m| m.kind).collect();
                let fire = w.floor.things.iter().any(|t| t.room == r && t.kind == ThingKind::Brazier);
                let trap = w.floor.things.iter().any(|t| t.room == r && is_trap(t.kind));
                havens.push((who, room.name, fire, trap));
            }
        }
        House { rooms, havens }
    }).collect())
}
fn first(n: u32) -> impl Iterator<Item = World> {
    gem_asked::seeds(n).flat_map(|s| (1..=FLOORS).map(move |d| World::lab_on(Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Default::default()))))
}

#[test]
fn what_a_house_leaves_over_was_for_something_and_nothing_twice() {
    let (mut n, mut with, mut floors) = ([0; 5], 0, 0);
    for house in houses() {
        let mut here = 0;
        for (k, p) in SINGLE.iter().enumerate() {
            let of = &house.rooms[k];
            assert!(of.len() <= 1 && of.iter().all(|kind| *kind == RoomKind::Normal), "{p:?} in {of:?}");
            assert!(!p.line().is_empty());
            n[k] += of.len();
            here += of.len();
        }
        (with, floors) = (with + (here > 0) as usize, floors + 1);
    }
    println!("{with} of {floors} floors have one: {n:?} of {SINGLE:?}");
    if gem_asked::all("shares of 60 seeds") { assert!(with * 3 > floors && n.iter().all(|k| *k >= 5), "{with} of {floors}: {n:?}"); }
}

#[test]
fn nobody_lies_in_wait_in_a_haven() {
    let mut n = 0;
    for (who, name, fire, trap) in houses().iter().flat_map(|h| &h.havens) {
        n += 1;
        assert!(who.is_empty(), "{who:?} in {name}");
        assert!(*fire, "no fire to sit by");
        assert!(!*trap, "a trap where people sleep");
    }
    if gem_asked::all("how many there are in 60 seeds") { assert!(n > 4, "{n}"); }
}

#[test]
fn a_mine_has_what_was_dug_for_and_an_archive_knows_what_is_walled_up() {
    let (mut mines, mut ore, mut rooms, mut other, mut told) = (0, 0, 0, 0, 0);
    // One floor in ten has a mine: in sixty runs that is ten of them or twenty.
    for w in first(400) {
        // How much ore there is goes by the floor, so a mine is held against the other rooms of its own.
        let dug = w.floor.rooms.iter().any(|r| w.floor.site(r.id).purpose == Purpose::Mine);
        let mut seams = vec![0usize; w.floor.rooms.len()];
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Ore) {
            if let Some(n) = seams.get_mut(t.room) { *n += 1; }
        }
        for r in w.floor.rooms.iter().filter(|r| r.kind == RoomKind::Normal) {
            let n = seams[r.id];
            match w.floor.site(r.id).purpose {
                Purpose::Mine => {
                    // Only a room that tells what happened in it has nothing else to say.
                    assert!(n > 0 || w.secrets.scenes.iter().any(|s| s.room == r.id), "nothing to dig for in {}, seed {} depth {}", r.name, w.seed, w.depth);
                    (mines, ore) = (mines + 1, ore + n);
                }
                p => {
                    if dug { (rooms, other) = (rooms + 1, other + n); }
                    if p == Purpose::Archive && !w.secrets.hollows.is_empty() { told += 1; assert!(w.floor.things.iter().any(|t| t.room == r.id && t.kind == ThingKind::Slip), "nothing written down in {}", r.name); }
                }
            }
        }
    }
    println!("{ore} seams in {mines} mines, {other} in {rooms} other rooms beside them; {told} archives that know of a hollow");
    if gem_asked::all("shares of 400 seeds") { assert!(ore * rooms > other * mines * 3 && told > 3, "{ore} in {mines}, {other} in {rooms}, {told}"); }
}

/// Where the ground is narrow the shelter still has a fire, two bunks,
/// a clear way to each and a choice of doors when the passage is laid.
#[test]
fn a_small_shelter_keeps_the_aisles_by_the_bunks() {
    use gem_core::delve::{house, shapes::{is_wall, stands}};
    use gem_core::place::Shape;
    use gem_core::rng::Rng;
    let mut rng = Rng::named(7, "shelter");
    for most in [(14, 9), (9, 14)] {
        let g = house::fit(&mut rng, Purpose::Haven, Biome::Stone, most, false, &[]).unwrap();
        assert_eq!(g.shape, Shape::Cell);
        assert!(g.w <= most.0 && g.h <= most.1 && g.whole());
        assert_eq!((g.count(b'F'), g.count(b'T'), g.count(b'$')), (1, 2, 1));
        for y in 1..g.h - 1 { for x in 1..g.w - 1 {
            if !matches!(g.at(x, y), b'F' | b'T') { continue; }
            for c in [g.at(x - 1, y), g.at(x + 1, y), g.at(x, y - 1), g.at(x, y + 1)] {
                assert!(!stands(c) && !is_wall(c), "blocked at {x},{y} in {most:?}");
            }
        } }
        let slots = g.slots();
        for side in 0..4 { assert!(slots.iter().filter(|s| s.side == side).count() >= 2, "side {side} in {most:?}"); }
    }
}

#[test]
fn a_plate_in_search_of_a_lamp_stays_out_of_shelters() {
    // At both depths a plate without a clear shot found a lamp over a haven.
    for (seed, depth) in [(46u32, 1), (56, 3)] {
        let w = World::lab_on(Floor::generate(seed.wrapping_mul(0x9e37_79b1), depth, Default::default()));
        let f = &w.floor;
        assert!(f.rooms.iter().any(|r| f.haven(r.id)), "no shelter at {seed}/{depth}");
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Dart) {
            let room = f.room_of(t.x, t.y);
            assert!(room < 0 || !f.haven(room as usize), "plate in shelter at {seed}/{depth}");
        }
    }
}
