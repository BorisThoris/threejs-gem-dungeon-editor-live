//! Rooms that were for something without belonging to a wing: what is in them follows from it.

use gem_core::map::*;
use gem_core::place::Purpose;
use gem_core::state::World;
use gem_core::tuning::FLOORS;

const SINGLE: [Purpose; 5] = [Purpose::Workshop, Purpose::Nursery, Purpose::Archive, Purpose::Haven, Purpose::Mine];
fn worlds() -> impl Iterator<Item = World> { first(60) }
fn first(n: u32) -> impl Iterator<Item = World> {
    gem_asked::seeds(n).flat_map(|s| (1..=FLOORS).map(move |d| World::lab_on(Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Default::default()))))
}

#[test]
fn what_a_house_leaves_over_was_for_something_and_nothing_twice() {
    let (mut n, mut with, mut floors) = ([0; 5], 0, 0);
    for w in worlds() {
        let mut here = 0;
        for (k, p) in SINGLE.iter().enumerate() {
            let of: Vec<usize> = (0..w.floor.rooms.len()).filter(|r| w.floor.site(*r).purpose == *p).collect();
            assert!(of.len() <= 1 && of.iter().all(|r| w.floor.rooms[*r].kind == RoomKind::Normal), "{p:?} in {of:?}");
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
    for w in worlds() { for r in (0..w.floor.rooms.len()).filter(|r| w.floor.site(*r).purpose == Purpose::Haven) {
        n += 1;
        let who: Vec<_> = w.mobs.iter().filter(|m| m.room == r as i32).map(|m| m.kind).collect();
        assert!(who.is_empty(), "{who:?} in {}", w.floor.rooms[r].name);
        assert!(w.floor.things.iter().any(|t| t.room == r && t.kind == ThingKind::Brazier), "no fire to sit by");
        assert!(!w.floor.things.iter().any(|t| t.room == r && is_trap(t.kind)), "a trap where people sleep");
    } }
    if gem_asked::all("how many there are in 60 seeds") { assert!(n > 4, "{n}"); }
}

#[test]
fn a_mine_has_what_was_dug_for_and_an_archive_knows_what_is_walled_up() {
    let (mut mines, mut ore, mut rooms, mut other, mut told) = (0, 0, 0, 0, 0);
    // One floor in ten has a mine: in sixty runs that is ten of them or twenty.
    for w in first(400) {
        // How much ore there is goes by the floor, so a mine is held against the other rooms of its own.
        let dug = w.floor.rooms.iter().any(|r| w.floor.site(r.id).purpose == Purpose::Mine);
        for r in w.floor.rooms.iter().filter(|r| r.kind == RoomKind::Normal) {
            let n = w.floor.things.iter().filter(|t| t.room == r.id && t.kind == ThingKind::Ore).count();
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
