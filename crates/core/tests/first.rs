//! What somebody who has never been down can meet within the first few rooms, over many seeds.

use gem_core::map::*;
use gem_core::*;
use gem_matter::Stuff;

const SEEDS: u32 = 200;
/// Doors from the way in.
const FEW: i32 = 2;

/// Something that spills, something that burns, armour, a place to forge, something to bind there, ether for a power.
fn meets(w: &World) -> [bool; 6] {
    let f = &w.floor;
    let near = |x: f32, y: f32| { let r = f.room_of(x, y); r >= 0 && f.rooms[r as usize].dist <= FEW };
    let things: Vec<&Thing> = f.things.iter().filter(|t| !t.gone && near(t.x, t.y)).collect();
    let holds: Vec<Stuff> = things.iter().filter_map(|t| props::holds(t)).collect();
    let lies = |is: fn(Stuff) -> bool| w.pools.cells.iter().chain(&w.growth.cells).any(|c| { let p = w.pools.spot(c.at); is(c.stuff) && near(p.0, p.1) });
    let burns: fn(Stuff) -> bool = |s| s.row().tinder >= 0.8;
    let mobs: Vec<&Mob> = w.mobs.iter().filter(|m| near(m.x, m.y) && ether::parts(m.kind) && m.kind != MobKind::Warden).collect();
    [
        !holds.is_empty() || lies(|s| s.row().flow.is_some()), holds.iter().any(|s| burns(*s)) || lies(burns) || things.iter().any(|t| t.kind == ThingKind::Web),
        mobs.iter().any(|m| m.armour() > 0. && m.clad) || w.lost.iter().any(|l| l.suit.is_some() && near(l.at.0, l.at.1)),
        things.iter().any(|t| matches!(t.kind, ThingKind::Brazier | ThingKind::Forge | ThingKind::Anvil)),
        things.iter().any(|t| matches!(t.kind, ThingKind::Crate | ThingKind::Table | ThingKind::Shelf | ThingKind::Barrel | ThingKind::Vein | ThingKind::Pillar)) || mobs.iter().any(|m| m.kind == MobKind::Bonehand),
        mobs.iter().map(|m| ether::weight(m)).sum::<f32>() >= powers::Power::ALL.iter().map(|p| p.cost()).fold(f32::MAX, f32::min),
    ]
}
const NAMES: [&str; 6] = ["spills", "burns", "armour", "forge", "edge stuff", "ether"];

#[test]
fn what_the_first_rooms_have() {
    let (mut n, mut bare) = ([0; 6], 0);
    let mut rooms = 0;
    if !gem_asked::all("shares of 200 seeds, and only told") { return; }
    for seed in 0..SEEDS {
        let mut w = World::new(seed, Delver::ALL[0]);
        rooms += w.floor.rooms.iter().filter(|r| r.dist <= FEW).count();
        for (n, has) in n.iter_mut().zip(meets(&w)) { *n += has as u32; }
        w.lost.retain(|l| l.suit.is_none());
        bare += meets(&w)[2] as u32;
    }
    println!("{SEEDS} seeds, {:.1} rooms within {FEW} doors", rooms as f32 / SEEDS as f32);
    for (k, n) in NAMES.iter().zip(n) { println!("{k:>10}: {:.0}%", n as f32 * 100. / SEEDS as f32); }
    println!("armour, had nothing been put there: {:.0}%", bare as f32 * 100. / SEEDS as f32);
}

/// Plates lie near the way in of every first floor, the same ones in the same place every time, on nothing and in nobody's way.
#[test]
fn a_dead_mans_plates_are_near_the_way_in_and_block_nothing() {
    let mut none = 0;
    // Every twentieth is also put on.
    for (k, seed) in gem_asked::seeds(SEEDS).enumerate() {
        let w = World::new(seed, Delver::ALL[0]);
        w.audit().unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        let suits: Vec<&lost::Lost> = w.lost.iter().filter(|l| l.suit.is_some()).collect();
        if suits.is_empty() { none += !meets(&w)[2] as u32; continue; }
        let l = suits[0];
        assert!(suits.len() == 1 && l.rests && w.floor.flags[w.floor.idx(l.at.0, l.at.1)] & SOLID == 0, "seed {seed}");
        assert!(w.floor.steps(w.floor.start)[w.floor.idx(l.at.0, l.at.1)] < u16::MAX, "seed {seed}");
        let lair = w.floor.spawns.iter().find(|s| s.kind == MobKind::Warden).map(|s| s.room as i32);
        assert!(Some(w.floor.room_of(l.at.0, l.at.1)) != lair, "seed {seed}: they lie with the Warden");
        let again = World::new(seed, Delver::ALL[0]);
        let b = again.lost.iter().find(|l| l.suit.is_some()).unwrap();
        assert_eq!((b.at.0, b.at.1, b.body.worn), (l.at.0, l.at.1, l.body.worn));
        // It can be put on, and stops a blow.
        if if gem_asked::full() { seed % 20 == 0 } else { k % 5 == 0 } {
            let mut w = w;
            for _ in 0..240 { w.step(&Input::default()); }
            assert_eq!(w.phase, Phase::Play);
            (w.player.x, w.player.y) = { let l = w.lost.iter().find(|l| l.suit.is_some()).expect("they are waited for"); (l.at.0, l.at.1) };
            w.step(&Input::default());
            w.step(&Input { use_: true, ..Default::default() });
            assert!(w.player.gear.armour() > 0., "seed {seed}: {:?}", w.prompt);
            assert!(w.player.gear.armour() < 0.5);
        }
    }
    println!("{none} of {SEEDS} seeds have no armour near the way in");
    if gem_asked::all("a share of 200 seeds") { assert!(none * 20 <= SEEDS, "{none}"); }
}
/// Further down, and the second time round, it is as it always was.
#[test]
fn nothing_is_put_down_further_in() { for seed in gem_asked::seeds(20) { assert!(World::lab_on(Floor::generate(seed, 2, Options::default())).lost.iter().all(|l| l.suit.is_none())); } }

/// Most rooms with a writing have something to say of themselves, and it stands to reason: the same room says the same thing.
#[test]
fn walls_speak_of_their_own_rooms() {
    let (mut own, mut all, mut heard) = (0, 0, std::collections::BTreeMap::new());
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let w = World::lab_on(Floor::generate(seed, depth, Options::default()));
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Writing) {
            let says = w.scrawl(t.id);
            assert_eq!(says, w.scrawl(t.id));
            assert!(says.len() < 170, "{says}");
            all += 1;
            if !data::WRITINGS.contains(&says.as_str()) { own += 1; *heard.entry(says).or_insert(0) += 1; }
        }
    } }
    println!("{own} of {all} writings speak of their room, {} different lines", heard.len());
    for (l, n) in heard.iter().take(12) { println!("{n:>4}  {l}"); }
    if gem_asked::all("how many there are of all the seeds") { assert!(own * 5 > all && own < all && heard.len() >= 6, "{own} of {all}, {}", heard.len()); }
}

/// On every wall there is something new until all of it has been read: the old lines by floor and in their order, and then it begins
/// again. A wall that has been read stays as it was, and what was read is still known in another dive.
#[test]
fn nothing_is_read_twice_before_everything_was_read_once() {
    use gem_core::home::Home;
    let mut home = Home::default();
    let (mut heard, mut old) = (vec![], vec![]);
    'dives: for seed in 0..400u32 { for depth in 1..=3 {
        let mut w = World::lab_on(Floor::generate(seed, depth, Options::default()));
        // Nobody is about who would mind.
        w.mobs.clear();
        w.home = Home::from_text(&home.to_text());
        for i in (0..w.floor.things.len()).filter(|i| w.floor.things[*i].kind == ThingKind::Writing).collect::<Vec<_>>() {
            let had = w.home.read.lines.count_ones();
            let says = w.scrawl(i);
            w.lab_use(i);
            assert_eq!(w.scrawl(i), says, "the wall has changed its mind");
            assert!(w.notice.contains(&says));
            if had == data::WRITINGS.len() as u32 && w.home.read.lines.count_ones() == 1 { break 'dives; }
            assert!(!heard.contains(&says), "twice, and only {had} of the old ones read: {says}");
            if let Some(k) = data::WRITINGS.iter().position(|l| *l == says) { old.push((depth, k)); }
            heard.push(says);
        }
        home = w.home.clone();
    } }
    assert_eq!(old.len(), data::WRITINGS.len(), "{} read", heard.len());
    // Each floor in its order, for as long as it has any of its own.
    for d in 0..3 {
        let own = |k: usize| data::WRITTEN.iter().rposition(|f| *f <= k) == Some(d);
        let mine: Vec<usize> = old.iter().filter(|o| o.0 == d as u32 + 1).map(|o| o.1).collect();
        let first = mine.iter().take_while(|k| own(**k)).count();
        assert!(mine[..first].windows(2).all(|k| k[0] < k[1]) && first > 2, "floor {}: {mine:?}", d + 1);
    }
    println!("{} lines before one came again, {} of them old", heard.len(), old.len());
}
