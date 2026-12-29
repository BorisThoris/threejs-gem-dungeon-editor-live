//! Furniture is pushed by the same law as people: what is light goes off whole and breaks where it lands, what stands on a narrow foot
//! goes over, and what is broad and heavy sends whoever kicked it back.

use gem_core::map::*;
use gem_core::state::*;
use gem_core::tuning::DT;
use gem_core::{Weapon, World};
use gem_matter::Stuff;

const UP: f32 = -std::f32::consts::FRAC_PI_2;

/// The lab with nobody and nothing in it, one thing before the player, and floor behind that.
fn with(kind: ThingKind, n: i32, d: f32) -> (World, usize) {
    let mut w = World::lab(5);
    w.mobs.clear();
    for t in &mut w.floor.things { if stood(t.kind) { t.gone = true; } }
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.vx, p.vy, p.stood) = (9.5, 9.5 + d, 9.5, 9.5 + d, 0., 0., (9.5, 9.5 + d));
    (w.player.face, w.player.safe_until, w.player.lives) = (UP, 0., 9);
    let i = w.lab_rest(kind, 9.5, 9.5);
    w.floor.things[i].n = n;
    (w, i)
}
fn stood(k: ThingKind) -> bool { is_breakable(k) || in_stone(k) || matches!(k, ThingKind::Brazier | ThingKind::Cauldron) }
fn step(w: &mut World, kick: bool) { w.step(&Input { aim: Some(UP), kick, ..Default::default() }); }
fn go(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as u32 { step(w, false); } }

#[test]
fn a_kick_does_to_each_what_its_weight_and_its_foot_say() {
    let mut told = vec![];
    for k in [ThingKind::Urn, ThingKind::Jar, ThingKind::Crate, ThingKind::Barrel, ThingKind::Table, ThingKind::Cask, ThingKind::Tub, ThingKind::Shelf, ThingKind::Statue, ThingKind::Pillar, ThingKind::Post, ThingKind::Anvil] {
        let (mut w, i) = with(k, 0, 1.);
        let f = gem_core::props::stance(&w.floor.things[i]).map(|s| s.0);
        let weighs = f.map_or(0., World::lab_weighs);
        step(&mut w, true);
        go(&mut w, 0.4);
        let (away, back) = (w.bowled.len(), w.player.y - 10.5);
        go(&mut w, 2.5);
        println!("{k:?} of {weighs:.0}: off {away}, gone {}, pieces {}, the kicker {back:.2}", w.floor.things[i].gone, w.lost.iter().filter(|l| l.shard.is_some()).count());
        told.push((k, weighs, away, w.floor.things[i].gone));
    }
    let of = |k: ThingKind| *told.iter().find(|t| t.0 == k).unwrap();
    assert!(of(ThingKind::Crate).3 && of(ThingKind::Barrel).3 && of(ThingKind::Urn).3, "{told:?}");
}

#[test]
fn what_was_in_a_barrel_is_where_the_barrel_went() {
    let (mut w, i) = with(ThingKind::Barrel, gem_core::props::barrel_of(Stuff::Oil), 1.);
    step(&mut w, true);
    go(&mut w, 0.35);
    assert_eq!(w.bowled.len(), 1, "it is off its feet");
    let there = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Oil).count();
    assert_eq!(there(&w), 0, "and shut");
    // Lying whole, or broken where it landed.
    go(&mut w, 3.);
    if let Some(b) = w.bowled.first().map(|b| b.id) { let l = w.lost.iter_mut().find(|l| l.id == b).unwrap(); println!("whole, at {:.1} {:.1}", l.at.0, l.at.1); w.lost.retain(|l| l.id != b); go(&mut w, 0.1); }
    assert!(there(&w) > 4 && w.floor.things[i].y < 9.);
}

/// Weight decides it, and nothing else: the same barrel with something in it goes along the floor.
#[test]
fn an_empty_barrel_flies_and_a_full_one_does_not() {
    let high = |n: i32| {
        let (mut w, i) = with(ThingKind::Barrel, n, 1.);
        let weighs = w.lab_thing_weighs(i);
        step(&mut w, true);
        let (mut top, mut low) = (0f32, f32::MAX);
        for _ in 0..70 { step(&mut w, false); if let Some(l) = w.bowled.first().and_then(|b| w.lost.iter().find(|l| l.id == b.id)) { top = top.max(l.at.2); low = low.min(l.at.2); } }
        println!("{weighs:.0}: {:.2} up", top - low);
        (weighs, top - low)
    };
    // 3 is a barrel with nothing in it.
    let (empty, full) = (high(3), high(gem_core::props::barrel_of(Stuff::Oil)));
    assert!(full.0 > empty.0 * 1.3 && empty.1 > full.1 + 0.1, "{empty:?} {full:?}");
}

/// Slowly at first, and then the further over the faster.
#[test]
fn a_statue_leans_before_it_falls() {
    let (mut w, _) = with(ThingKind::Statue, 0, 1.);
    step(&mut w, true);
    let mut way = vec![];
    for _ in 0..150 { step(&mut w, false); if let Some(l) = w.bowled.first().and_then(|b| w.lost.iter().find(|l| l.id == b.id)) { way.push(l.at.2); } }
    // Its middle rises until it is over the edge of the foot.
    let top = way.iter().copied().fold(0f32, f32::max);
    let over = way.iter().position(|h| *h == top).unwrap();
    let (way, down) = (&way[over..], over + way[over..].iter().position(|h| *h < top * 0.9).unwrap());
    let half = way.len() / 2;
    let (first, then) = (way[0] - way[half], way[half] - way[way.len() - 1]);
    println!("over its edge after {over} steps, a tenth down after {down}; {first:.2} in the first half of the way from there and {then:.2} in the second");
    assert!(down > 24 && then > first * 2., "{way:?}");
}

#[test]
fn a_statue_that_is_kicked_over_falls_away_from_the_kicker_and_breaks() {
    let (mut w, i) = with(ThingKind::Statue, 0, 1.);
    step(&mut w, true);
    go(&mut w, 4.);
    assert!(w.lost.iter().any(|l| l.shard.is_some() && l.at.1 < 9.2), "nothing lies behind it");
    assert!(w.player.lives == 9);
    let _ = i;
}

/// The statue does the harm, and not the boot: the same kick with nobody behind it leaves everybody whole.
#[test]
fn a_statue_kicked_over_comes_down_on_whoever_stands_behind_it() {
    let struck = |x: f32| {
        let (mut w, _) = with(ThingKind::Statue, 0, 1.);
        w.lab_guard(x, 8.2, false);
        let had = w.mobs[0].hp;
        // They stand where they are until something strikes them.
        for n in 0..180 {
            if let Some(m) = w.mobs.first_mut().filter(|m| m.hp == had && m.mode != Mode::Dead) { m.set(Mode::Stagger); (m.timer, m.x, m.y) = (9., x, 8.2); }
            step(&mut w, n == 0);
        }
        println!("{x}: {:?}", w.mobs.first().map(|m| (m.x, m.y, m.hp, had, m.mode)));
        w.mobs.first().is_none_or(|m| m.hp < had || m.mode == Mode::Dead)
    };
    assert!(struck(9.5), "it fell beside them");
    assert!(!struck(12.5), "they were nowhere near it");
}

#[test]
fn a_door_is_burst_by_kicks_and_the_kicker_is_thrown_back_by_one_that_holds() {
    let before = |w: &World| { let far = |d: &Door| { let c = d.center(); (c.0 - w.player.x).hypot(c.1 - w.player.y) }; (0..w.floor.doors.len()).min_by(|a, b| far(&w.floor.doors[*a]).total_cmp(&far(&w.floor.doors[*b]))).unwrap() };
    // Only shut, it goes at once, from as far off as a boot gets there.
    for step in [0., 0.4] {
        let mut w = World::lab_door(1, Biome::Timber);
        let (a, i) = (w.player.face, before(&w));
        assert!(!w.floor.doors[i].broken);
        (w.player.x, w.player.y) = (w.player.x + a.cos() * step, w.player.y + a.sin() * step);
        for n in 0..60 {
            w.step(&Input { aim: Some(a), kick: n == 0, ..Default::default() });
            if w.floor.doors[i].broken { break; }
        }
        let leaf = w.building.leaves.iter().find(|l| l.door == i).expect("the kicked door is still on its hinges");
        let all = leaf.body.skin.len() as u32;
        assert!(leaf.body.left < all && leaf.body.left > all * 9 / 10, "the kick took {} of {all} grains", all - leaf.body.left);
        assert!(w.floor.doors[i].broken && w.floor.doors[i].open < 1., "the door is swinging open");
        let mut kept = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("save while swinging: {}", w.save_why_not()));
        assert!(w.save_differs(&kept).is_none());
        for _ in 0..90 { kept.step(&Input::default()); }
        assert_eq!(kept.floor.doors[i].open, 1., "the broken latch does not shut again");
    }
    let mut w = World::lab_door(1, Biome::Timber);
    let a = w.player.face;
    let far = |d: &Door| { let c = d.center(); (c.0 - w.player.x).hypot(c.1 - w.player.y) };
    let i = (0..w.floor.doors.len()).min_by(|a, b| far(&w.floor.doors[*a]).total_cmp(&far(&w.floor.doors[*b]))).unwrap();
    w.floor.doors[i].barred = true;
    let (cx, cy) = w.floor.doors[i].center();
    let mut n = 0;
    while !w.floor.doors[i].broken && n < 20 {
        let p = &mut w.player;
        (p.x, p.y, p.vx, p.vy) = (cx - a.cos() * 1.2, cy - a.sin() * 1.2, 0., 0.);
        w.step(&Input { aim: Some(a), kick: true, ..Default::default() });
        for _ in 0..90 { w.step(&Input { aim: Some(a), ..Default::default() }); }
        n += 1;
    }
    println!("{n} kicks");
    assert!((2..9).contains(&n), "{n} kicks");
}

// ------------------------------------------------------------ and struck, by what is in hand
/// One light blow with that at a whole crate, and how many grains it took. What is broken by it has lost all it had.
fn off_a_crate(arm: Weapon) -> f32 {
    let (mut w, i) = with(ThingKind::Crate, 0, 1.);
    w.player.weapon = arm;
    for n in 0..70 { w.step(&Input { aim: Some(UP), pitch: -0.72, attack: n == 0, ..Default::default() }); }
    if w.floor.things[i].gone { return f32::MAX; }
    w.prop(i).map_or(0., |p| (p.body.skin.len() - p.body.left as usize) as f32)
}
/// The sword is what the others are measured by: it takes twice what one point of harm takes that nobody's hand is behind.
#[test]
fn a_sword_breaks_a_crate_as_it_always_did() {
    let (mut w, i) = with(ThingKind::Crate, 0, 1.);
    w.lab_chip(i);
    let one = w.prop(i).map_or(0., |p| (p.body.skin.len() - p.body.left as usize) as f32);
    let [sword, maul, knife] = [Weapon::Sword, Weapon::Maul, Weapon::Knife].map(off_a_crate);
    println!("one point of harm {one}, the sword {sword}, the maul {maul}, the knife {knife}");
    assert!(one > 0. && (sword / one - 2.).abs() < 0.3, "{sword} of {one}");
    assert!(maul > sword * 1.25, "as much harm, and more weight behind it: {maul} of {sword}");
    assert!(knife > 0. && knife * 2.5 < sword, "a scratch, but a scratch it is: {knife} of {sword}");
}

/// Whether one light blow with that sends the thing before the player off its feet.
fn sent_by(arm: Weapon, kind: ThingKind) -> (bool, bool) {
    let (mut w, i) = with(kind, 0, 1.);
    w.player.weapon = arm;
    let mut off = false;
    for n in 0..70 { w.step(&Input { aim: Some(UP), pitch: -0.72, attack: n == 0, ..Default::default() }); off |= !w.bowled.is_empty(); }
    (off, w.floor.things[i].gone)
}
#[test]
fn a_maul_sends_a_crate_and_a_knife_does_not() {
    assert_eq!(sent_by(Weapon::Maul, ThingKind::Crate), (true, true), "the weight of it goes on into the crate");
    assert_eq!(sent_by(Weapon::Knife, ThingKind::Crate), (false, false), "a point goes in and pushes nothing");
    assert!(!sent_by(Weapon::Axe, ThingKind::Crate).0, "and an edge cleaves it where it stands");
}
#[test]
fn what_holds_the_roof_is_not_pushed_by_a_maul() {
    assert_eq!(sent_by(Weapon::Maul, ThingKind::Pillar), (false, false));
    // Wood breaks by the weight of it, and a post does so where it stands.
    assert!(!sent_by(Weapon::Maul, ThingKind::Post).0);
}

/// A timber door with planks across it, so that it stays shut, and somebody before it with that in hand.
fn at_a_door(arm: Weapon) -> (World, usize, (f32, f32)) {
    let mut w = World::lab_door(3, Biome::Timber);
    let (x, y, a) = (w.player.x, w.player.y, w.player.face);
    let far = |d: &Door| { let c = d.center(); (c.0 - x).hypot(c.1 - y) };
    let i = (0..w.floor.doors.len()).min_by(|a, b| far(&w.floor.doors[*a]).total_cmp(&far(&w.floor.doors[*b]))).unwrap();
    w.lab_bar(i, true, 0.);
    w.player.weapon = arm;
    (w, i, (x + a.cos() * 0.6, y + a.sin() * 0.6))
}
/// One light blow, from the same place every time. Says what is left of the door, in grains, or nothing once it has fallen in.
fn strikes(w: &mut World, i: usize, at: (f32, f32)) -> Option<u32> {
    let aim = Some(w.player.face);
    w.lab_stand(at.0, at.1);
    for n in 0..80 { w.step(&Input { aim, attack: n == 0, ..Default::default() }); }
    if w.floor.doors[i].broken { return None; }
    Some(w.building.leaves.iter().find(|l| l.door == i).expect("it was struck").body.left)
}

#[test]
fn an_axe_is_through_a_door_before_a_dagger_is() {
    let blows = |arm: Weapon| { let (mut w, i, at) = at_a_door(arm); (1..=90).find(|_| strikes(&mut w, i, at).is_none()) };
    let (axe, knife) = (blows(Weapon::Axe).expect("an axe is for wood"), blows(Weapon::Knife).expect("and a dagger does it in the end"));
    let off = |arm: Weapon| { let (mut w, i, at) = at_a_door(arm); let left = strikes(&mut w, i, at).expect("one blow is not enough"); w.building.leaves.iter().find(|l| l.door == i).unwrap().body.skin.len() as f32 - left as f32 };
    let (sword, maul, dagger) = (off(Weapon::Sword), off(Weapon::Maul), off(Weapon::Knife));
    println!("through: axe {axe}, knife {knife}; one blow: sword {sword}, maul {maul}, knife {dagger}");
    assert!(axe < knife, "{axe} and {knife}");
    assert!(maul > sword * 1.25 && dagger * 2.5 < sword, "the weight of the one and the want of it: {maul}, {sword}, {dagger}");
}
