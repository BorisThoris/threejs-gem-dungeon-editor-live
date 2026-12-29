//! Whatever is carried can be thrown or laid down, lies there with its weight, and is there to be taken up again.

use gem_core::map::*;
use gem_core::*;
use gem_matter::Figure;

/// Where the trap is, and somebody in front of it who looks at it.
const AT: (f32, f32) = (9.5, 7.5);
fn lab(items: &[Item]) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.items, w.player.gaps, w.player.slots) = (items.to_vec(), 0, 16);
    w.player.safe_until = 0.;
    stand(&mut w, 3.5, 7.5);
    w.step(&Input::default());
    w.events.clear();
    w
}
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy, p.face) = (x, y, x, y, 0., 0., 0.); }
/// The eyes on the floor so far off.
fn eyes(far: f32) -> f32 { -(1.35f32 / far).atan() }
fn toss(w: &mut World, slot: u8, far: f32) { w.step(&Input { aim: Some(0.), pitch: eyes(far), slot, toss: true, ..Default::default() }); }
fn run(w: &mut World, s: f32) { for _ in 0..(s * 60.) as usize { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn lies(w: &World) -> Vec<&Thing> { w.floor.things.iter().filter(|t| !t.gone && t.kind == ThingKind::Drop).collect() }

#[test]
fn it_is_thrown_to_where_one_looks_and_is_not_used() {
    let mut wide = 0;
    for &item in Item::ALL.iter() { for far in [2., 3.5, 5.] {
        let mut w = lab(&[item, Item::Gloom]);
        let seen = w.knows(item);
        toss(&mut w, 1, far);
        assert_eq!((w.player.at(0), w.player.at(1)), (None, Some(Item::Gloom)), "{item:?} is out of the satchel and nothing else moved");
        assert!(w.events.iter().any(|e| e.kind == Ev::Thrown));
        run(&mut w, 4.);
        let all = lies(&w);
        assert!(all.len() == 1 && all[0].n == item as i32 && w.knows(item) == seen && w.lost.is_empty(), "{item:?} lies there and nobody has learnt what it is");
        let off = all[0].x - 3.5 - far;
        println!("{item:?} at {far}: {off:.2} further, {:.2} aside", all[0].y - 7.5);
        if off.abs() > 0.5 || (all[0].y - 7.5).abs() > 0.5 { wide += 1; }
        assert!(off.abs() < 1. && (all[0].y - 7.5).abs() < 0.8, "{item:?} thrown {far} ends {off} from there");
    } }
    assert!(wide < 8, "{wide} of 39 are off the tile they were meant for");
}

fn star_hits(w: &mut World, pitch: f32) -> usize {
    let north = Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch, ..Input::default() };
    w.step(&Input { slot: 1, toss: true, toss_force: 2, ..north });
    let mut hits = 0;
    for _ in 0..30 {
        hits += w.events.iter().filter(|e| e.kind == Ev::Hit && e.n == 2.).count();
        w.events.clear();
        w.step(&north);
    }
    hits
}

#[test]
fn the_thrower_gets_the_star_hit_through_a_party_save() {
    let mut w = lab(&[]);
    w.lab_stand(11.5, 9.);
    assert_eq!(w.joins(Delver::Courier), Some(1));
    w.by(1, |w| {
        w.lab_stand(9.5, 9.);
        (w.player.items, w.player.gaps) = (vec![Item::ThrowingStar], 0);
    });
    let target = w.lab_guard(9.5, 7.5, false);
    let guard = w.mobs.iter_mut().find(|m| m.id == target).unwrap();
    guard.set(Mode::Stagger);
    (guard.timer, guard.face) = (9., std::f32::consts::FRAC_PI_2);
    let north = Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -0.18, ..Default::default() };
    let idle = [Input::default(), north];
    w.step_party(&idle);
    assert!(w.by(1, |w| w.throw_item(0, 2)).is_empty());
    assert!(w.lost.iter().any(|l| l.figure == Figure::ThrowingStar && !l.rests));

    let mut restored = World::party_unpack(&w.party_pack()).expect("party checkpoint with a star in flight");
    let mut untagged = restored.clone();
    untagged.lost.iter_mut().find(|l| l.figure == Figure::ThrowingStar).unwrap().owner = u32::MAX;
    for (world, expected) in [(&mut w, Some(1)), (&mut restored, Some(1)), (&mut untagged, None)] {
        let mut hits = vec![];
        for _ in 0..30 {
            world.events.clear();
            world.step_party(&idle);
            hits.extend(world.events.iter().filter(|e| e.kind == Ev::Hit && e.n == 2.).map(|e| e.impact_seat()));
        }
        assert_eq!(hits, [expected]);
    }
}

#[test]
fn a_throwing_star_passes_above_a_prone_body_and_hits_when_aimed_at_it() {
    let mut start = lab(&[Item::ThrowingStar]);
    start.lab_stand(9.5, 9.);
    let target = start.lab_beast(MobKind::Cutpurse, 9.5, 7.5);
    let thief = start.mobs.iter_mut().find(|m| m.id == target).unwrap();
    thief.gone = false;
    thief.set(Mode::Down);
    (thief.since, thief.t, thief.face) = (1., 1., 0.);
    for (pitch, expected) in [(-0.18, 0), (-0.62, 1)] {
        let mut w = start.clone();
        assert_eq!(star_hits(&mut w, pitch), expected, "pitch {pitch} against a prone Cutpurse");
        assert_eq!(lies(&w).iter().filter(|t| t.n == Item::ThrowingStar as i32).count(), 1);
    }
}

#[test]
fn a_throwing_star_can_hit_in_front_of_stone_but_cannot_reach_through_it() {
    let mut start = lab(&[Item::ThrowingStar]);
    start.lab_stand(9.5, 8.6);
    for (y, wall, expected) in [(7.21, true, 1), (5.8, false, 1), (5.8, true, 0)] {
        let mut w = start.clone();
        if wall {
            let at = w.floor.idx(9.5, 6.5);
            w.floor.tiles[at] = Tile::Wall;
            w.floor.flags[at] |= SOLID | OPAQUE;
            w.lab_relaid();
        }
        let target = w.lab_guard(9.5, y, false);
        let guard = w.mobs.iter_mut().find(|m| m.id == target).unwrap();
        guard.set(Mode::Stagger);
        (guard.since, guard.t, guard.timer, guard.face) = (1., 0.1, 9., 0.);
        assert_eq!(star_hits(&mut w, 0.1), expected, "guard at {y}, wall {wall}");
    }
}

#[test]
fn close_by_it_is_laid_down_without_a_sound_of_throwing() {
    for far in [0.4, 0.8, 1.2] {
        let mut w = lab(&[Item::Healing]);
        toss(&mut w, 1, far);
        assert!(w.events.iter().all(|e| e.kind != Ev::Thrown));
        run(&mut w, 2.);
        let x = lies(&w)[0].x - 3.5;
        assert!((x - far.max(0.35)).abs() < 0.25, "looked at {far} and laid at {x}");
    }
}
#[test]
fn it_is_taken_up_again_and_the_floor_keeps_no_list_of_it() {
    let mut w = lab(&[Item::Bomb]);
    let many = w.floor.things.len();
    for _ in 0..5 {
        toss(&mut w, 1, 1.);
        run(&mut w, 1.5);
        assert!(w.player.items.is_empty() && lies(&w).len() == 1);
        w.step(&Input { aim: Some(0.), pitch: eyes(1.), ..Default::default() });
        w.step(&Input { aim: Some(0.), pitch: eyes(1.), use_: true, ..Default::default() });
        assert_eq!((w.player.items.clone(), lies(&w).len()), (vec![Item::Bomb], 0));
        run(&mut w, 0.2);
    }
    assert_eq!(w.floor.things.len(), many + 1);
}
#[test]
fn nothing_is_thrown_through_a_wall_or_out_of_an_empty_place() {
    let mut w = lab(&[Item::Bomb]);
    toss(&mut w, 3, 2.);
    assert_eq!((w.player.items.len(), lies(&w).len()), (1, 0));
    // As near to the wall as one gets, looking up and at the floor beyond it.
    for pitch in [0.6, eyes(1.), eyes(4.)] {
        let mut w = lab(&[Item::Bomb]);
        let a = std::f32::consts::PI;
        for _ in 0..200 { w.step(&Input { aim: Some(a), mx: -1., ..Default::default() }); }
        w.step(&Input { aim: Some(a), pitch, slot: 1, toss: true, ..Default::default() });
        run(&mut w, 4.);
        let t = lies(&w)[0];
        let k = w.floor.idx(t.x, t.y);
        assert!(w.floor.tiles[k].open() && w.floor.flags[k] & SOLID == 0, "at {pitch} it ends at {} {}", t.x, t.y);
    }
}
/// Its colour is drawn anew for every run, and a heavy one would hold a plate on some runs and not on others.
#[test]
fn a_flask_weighs_the_same_in_every_colour() {
    let of = [Figure::Potion0, Figure::Potion1, Figure::Potion2, Figure::Potion3].map(gem_core::shards::whole);
    println!("flasks weigh {of:?}");
    assert!(of.iter().all(|w| (w - of[0]).abs() < of[0] * 0.05), "{of:?}");
}
/// What has been thrown on a trap keeps it from going off under whoever comes after. One light thing does not; several do.
#[test]
fn a_thing_thrown_on_a_plate_holds_it_down() {
    let holds = |items: &[Item], far: f32| {
        let mut w = lab(items);
        w.floor.add_thing(ThingKind::Spikes, AT.0, AT.1, 0);
        stand(&mut w, AT.0 - far, AT.1);
        for k in 0..items.len() { toss(&mut w, k as u8 + 1, far); run(&mut w, 0.7); }
        run(&mut w, 3.);
        let there = lies(&w).iter().filter(|t| t.x.floor() == AT.0.floor() && t.y.floor() == AT.1.floor()).count();
        let heavy = w.weight_lying(AT.0 as i32, AT.1 as i32, 0., true);
        w.lab_guard(AT.0, AT.1, false);
        let (mut jams, mut up) = (0, 0);
        for _ in 0..120 {
            for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = AT; }
            w.events.clear();
            run(&mut w, 1. / 60.);
            jams += w.events.iter().filter(|e| e.kind == Ev::TrapJams).count();
            up += w.events.iter().filter(|e| e.kind == Ev::SpikesUp).count();
        }
        println!("{items:?}: {there} on the plate, {heavy} grains of stone, jams {jams}, up {up}");
        (there, jams == 1 && up == 0)
    };
    assert!(holds(&[Item::Bomb], 3.).1, "thrown from three tiles off");
    assert!(holds(&[Item::Bomb], 1.).1, "a bomb is an iron ball and weighs what somebody does who treads on it");
    for one in [Item::Mapping, Item::Rattle, Item::Healing] { assert!(!holds(&[one], 1.).1, "{one:?} is too light"); }
    assert!(holds(&[Item::Rattle; 3], 1.).1, "and three of them are not");
}
#[test]
fn what_lies_loose_weighs_and_what_is_in_the_air_does_not() {
    let mut w = lab(&[Item::Bomb]);
    let on = |w: &World| (0..20).map(|x| w.weight_on(x, 7)).sum::<f32>();
    let was = on(&w);
    toss(&mut w, 1, 4.);
    run(&mut w, 0.1);
    assert_eq!(on(&w), was);
    let mut most: f32 = 0.;
    for _ in 0..300 { run(&mut w, 1. / 60.); most = most.max(on(&w) - was); }
    let now = on(&w) - was;
    println!("a bomb weighs {now}");
    assert!(now > 0. && (most - now).abs() < 1., "never twice at once: {most}");
}

/// What is shown before it is thrown is what it then does, up to where it first touches something.
#[test]
fn the_way_that_is_shown_is_the_way_it_flies() {
    for item in [Item::Bomb, Item::Healing, Item::Mapping] { for (far, pitch) in [(2., 0.), (3.5, 0.), (5., 0.), (0., 0.1), (0., 0.4)] {
        let mut w = lab(&[item]);
        let pitch = if far > 0. { eyes(far) } else { pitch };
        w.step(&Input { aim: Some(0.), pitch, ..Default::default() });
        let before = gem_core::tape::sums(&w);
        let shown = w.toss_shown(0);
        assert!(gem_core::tape::sums(&w) == before && shown.len() > 5, "{item:?} at {far}: {} grains", shown.len());
        w.step(&Input { aim: Some(0.), pitch, slot: 1, toss: true, ..Default::default() });
        let mut way = vec![];
        for _ in 0..180 { way.extend(w.lost.iter().map(|l| l.at)); w.step(&Input { aim: Some(0.), pitch, ..Default::default() }); }
        let (ring, dust): (Vec<&ether::Grain>, Vec<&ether::Grain>) = shown.iter().partition(|g| g.h < gem_matter::GRAIN);
        let off = |x: f32, y: f32, h: Option<f32>| way.iter().map(|p| (p.0 - x).hypot(p.1 - y).hypot(h.map_or(0., |h| p.2 - h))).fold(9., f32::min);
        let worst = dust.iter().map(|g| off(g.x, g.y, Some(g.h))).fold(0., f32::max);
        println!("{item:?} at {far} {pitch:.2}: {} grains, {worst:.3} off at the worst, a ring of {}", dust.len(), ring.len());
        // Between two steps it is a tenth of a tile along at the most.
        assert!(worst < 0.11, "{item:?} at {far}: {worst} off");
        if far > 0. { let n = ring.len() as f32; let at = (ring.iter().map(|g| g.x).sum::<f32>() / n, ring.iter().map(|g| g.y).sum::<f32>() / n); assert!(off(at.0, at.1, None) < 0.15, "it never comes over the ring"); }
    } }
}
/// A room to count in: two plates, and what they say so far.
fn counting(items: &[Item]) -> World {
    let mut w = lab(items);
    for (k, y) in [(0, 7.5), (1, 4.5)] {
        let i = w.floor.add_thing(ThingKind::Plate, AT.0, y, 0).id;
        (w.floor.things[i].puzzle, w.floor.things[i].n) = (Puzzle::Ledger, k + 3);
    }
    run(&mut w, 0.5);
    w
}
fn down(w: &World) -> Vec<bool> { w.floor.things.iter().filter(|t| t.kind == ThingKind::Plate).map(|t| t.on).collect() }
#[test]
fn a_plate_that_counts_feels_what_is_thrown_on_it_and_feet_still_have_the_last_word() {
    for (items, heavy) in [(vec![Item::Bomb], true), (vec![Item::Rattle; 3], true), (vec![Item::Rattle], false), (vec![Item::Healing], false)] {
        let mut w = counting(&items);
        stand(&mut w, AT.0 - 1., AT.1);
        for k in 0..items.len() { toss(&mut w, k as u8 + 1, 1.); run(&mut w, 0.7); }
        run(&mut w, 2.);
        assert_eq!(down(&w), [heavy, false], "{items:?}");
        run(&mut w, 2.);
        assert_eq!(down(&w), [heavy, false], "by lying there it says nothing more");
        // Whoever steps on it turns it over, with all that lies there, and so any count can be reached.
        for k in 0..3 {
            stand(&mut w, AT.0, AT.1);
            run(&mut w, 0.3);
            assert_eq!(down(&w)[0], heavy ^ (k % 2 == 0), "{items:?}, step {k}");
            stand(&mut w, AT.0 - 2., AT.1);
            run(&mut w, 0.3);
        }
    }
}
/// The lectern has shown the order. One of the plates is trodden on by a bomb.
#[test]
fn a_plate_that_remembers_feels_it_too() {
    for (first, right) in [(3, true), (4, false)] {
        let mut w = counting(&[Item::Bomb]);
        for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Plate) { t.puzzle = Puzzle::Memory; }
        stand(&mut w, AT.0 - 1., AT.1);
        run(&mut w, 0.1);
        w.memory = Some(Memory { room: w.player.room, show: -1, playing: false, expect: 0, order: vec![first, 7 - first, first], t: 0. });
        toss(&mut w, 1, 1.);
        run(&mut w, 2.);
        assert_eq!(w.memory.as_ref().map(|m| m.expect), right.then_some(1), "shown {first} first");
    }
}
/// Weapons, shields and stones that lie about weigh there like anything else.
#[test]
fn whatever_lies_loose_presses_a_plate_down_if_it_is_heavy_enough() {
    let (mut held, mut free) = (0, 0);
    for f in [Figure::WSword, Figure::WSpear, Figure::WAxe, Figure::WPistol, Figure::WBlunderbuss, Figure::WPick, Figure::Shield] {
        let mut w = counting(&[]);
        w.lab_piece(f, AT.0, AT.1, 0.6);
        run(&mut w, 4.);
        let weighs = w.weight_lying(AT.0 as i32, AT.1 as i32, 0., true);
        println!("{f:?}: {weighs}, down {:?}", down(&w));
        assert_eq!(down(&w)[0], weighs >= 950., "{f:?} of {weighs}");
        if down(&w)[0] { held += 1; } else { free += 1; }
    }
    assert!(held > 0 && free > 0, "{held} hold it and {free} do not");
}

#[test]
fn the_plate_that_was_pressed_keeps_its_identity_when_taken_up_again() {
    for kind in [RoomKind::Memory, RoomKind::Ledger] {
        let mut w = World::lab_kind(2, kind);
        let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Plate && w.floor.rooms[t.room].kind == kind).unwrap().clone();
        if kind == RoomKind::Memory {
            w.memory = Some(Memory { room: t.room as i32, show: -1, playing: false, expect: 0, order: vec![t.n, (t.n + 1) % 4, t.n, (t.n + 2) % 4], t: 0. });
        }
        stand(&mut w, t.x, t.y);
        run(&mut w, 0.1);
        let plate = |w: &World| w.floor.things.iter().find(|p| p.id == t.id).map(|p| (p.kind, p.puzzle, p.n, p.on));
        assert_eq!(plate(&w), Some((ThingKind::Plate, t.puzzle, t.n, true)));
        let mut back = World::save_unpack(&w.save_pack()).0.expect("a room with a plate down");
        assert_eq!(plate(&w), plate(&back));
        run(&mut back, 0.1);
        assert_eq!(plate(&w), plate(&back), "standing still is not a second step");
        if kind == RoomKind::Memory { assert_eq!(back.memory.as_ref().unwrap().expect, 1); }
    }
}

/// That weapon in hand, and somebody who cannot get out of its way so far off, if anybody.
fn armed(arm: Weapon, far: Option<f32>) -> World {
    let mut w = lab(&[]);
    // The sword is there from the start.
    if arm != Weapon::Sword {
        w.player.weapons = vec![Weapon::Sword, arm];
        let said = w.equip(arm);
        assert!(said.is_empty(), "{arm:?}: {said}");
    }
    if let Some(far) = far { guard(&mut w, far); }
    w
}
fn guard(w: &mut World, far: f32) {
    w.lab_guard(3.5 + far, 7.5, false);
    let m = w.mobs.last_mut().unwrap();
    m.set(Mode::Stagger);
    (m.timer, m.hp, m.max_hp) = (9., 40, 40);
}
fn thrown(w: &World) -> &lost::Lost { w.lost.iter().find(|l| l.wear.as_ref().is_some_and(|wear| wear.laid)).expect("it has left the hand") }
/// Throws it that way, and how fast it leaves the hand.
fn throw(w: &mut World, pitch: f32) -> f32 {
    w.events.clear();
    w.step(&Input { throw_arm: true, aim: Some(0.), pitch, ..Default::default() });
    thrown(w).v.len()
}
/// What it does to whoever it meets in so many seconds: the harm in every blow that somebody is thanked for.
fn blows(w: &mut World, s: f32) -> Vec<f32> {
    let mut all = vec![];
    for _ in 0..(s * 60.) as usize {
        all.extend(w.events.iter().filter(|e| e.kind == Ev::Hit && e.impact_seat() == Some(0)).map(|e| e.n));
        w.events.clear();
        w.player.lives = 9;
        w.step(&Input { aim: Some(0.), ..Default::default() });
    }
    all
}

#[test]
fn every_weapon_that_is_thrown_hurts_whoever_it_meets() {
    let few = [Weapon::Knife, Weapon::Spear, Weapon::Axe, Weapon::Pistol, Weapon::Staff];
    let every = gem_asked::all("every weapon there is");
    for &arm in Weapon::ALL.iter().filter(|&&arm| arm != Weapon::Found && (every || few.contains(&arm))) {
        let mut w = armed(arm, Some(1.6));
        throw(&mut w, -0.1);
        let all = blows(&mut w, 1.);
        println!("{arm:?}: {all:?}");
        assert!(all.len() == 1 && all[0] >= 1., "{arm:?} lands once and does harm: {all:?}");
    }
}

#[test]
fn a_thrown_weapon_strikes_once_and_lies_down_flat() {
    for arm in [Weapon::Spear, Weapon::Bill, Weapon::Maul, Weapon::Greatsword, Weapon::Staff] { for far in [None, Some(1.6)] {
        let mut w = armed(arm, far);
        throw(&mut w, if far.is_some() { -0.1 } else { -0.3 });
        let mut all = blows(&mut w, 4.);
        let l = thrown(&w);
        println!("{arm:?} at {far:?}: {:.2} high, {all:?}", l.at.2);
        assert!(l.rests && l.at.2 < 0.45, "{arm:?} at {far:?} stands on its end: {} high", l.at.2);
        assert_eq!(l.owner, u32::MAX, "nobody is thanked for what lies there");
        // Whoever stands over it now takes no harm from it.
        let at = l.at;
        w.lab_guard(at.0, at.1, false);
        all.extend(blows(&mut w, 0.5));
        assert_eq!(all.len(), usize::from(far.is_some()), "{arm:?} at {far:?}: {all:?}");
    } }
}

#[test]
fn a_heavier_weapon_flies_slower_and_strikes_harder() {
    let [(staff, light), (sword, _), (maul, heavy)] = [Weapon::Staff, Weapon::Sword, Weapon::Maul].map(|arm| {
        let mut w = armed(arm, Some(1.6));
        let fast = throw(&mut w, -0.1);
        (fast, blows(&mut w, 1.).iter().sum::<f32>())
    });
    println!("{staff:.1}, {sword:.1} and {maul:.1} tiles a second, {light} and {heavy} of harm");
    assert!(staff > sword + 0.5 && sword > maul + 0.5, "{staff}, {sword}, {maul}");
    assert!(heavy > light && light >= 1., "{light}, {heavy}");
}

#[test]
fn what_a_thrown_blade_was_dipped_in_goes_in_with_it() {
    let mut w = armed(Weapon::Spear, Some(1.6));
    w.lab_edge(gem_matter::Stuff::Venom);
    let left = |w: &World| thrown(w).wear.as_ref().and_then(|wear| wear.coat).map(|c| c.left);
    throw(&mut w, -0.1);
    let was = left(&w).expect("it takes what it is wet with along");
    assert_eq!(blows(&mut w, 1.).len(), 1);
    assert_eq!(left(&w), Some(was - 1));
}

#[test]
fn a_thrown_blade_there_is_no_other_of_does_what_it_is_and_not_what_is_in_the_hand() {
    use gem_core::uniques::Unique;
    let drops = |w: &World| thrown(w).wear.as_ref().and_then(|wear| wear.coat).map_or(0, |c| c.left);
    for one in [Unique::Lodger, Unique::Pick] {
        let mut bit = 0;
        for far in [1.6, 2., 2.4, 2.8] {
            let mut w = armed(Weapon::Sword, Some(far));
            w.lab_unique(one, 0.3);
            throw(&mut w, -0.1);
            let was = drops(&w);
            if blows(&mut w, 1.).len() != 1 { continue; }
            let m = w.mobs.last().unwrap();
            let rime = (0..m.body.skin.len()).any(|i| m.body.stain(i).rime > 0);
            println!("{one:?} from {far}: {was} drops, then {}, rime {rime}", drops(&w));
            // It turns over on its way. With the flat or the butt it only knocks, as any other does.
            bit += if one == Unique::Pick { rime } else { drops(&w) > was } as u32;
            assert!(!rime || one == Unique::Pick && drops(&w) < was, "whoever is cold of it has some of it");
            assert!(thrown(&w).wear.as_ref().unwrap().made.is_some_and(|m| !matches!(m.grade(), gem_core::make::Grade::Tier(_))), "{one:?} is itself still");
            assert!(w.player.loot.get(Weapon::Sword).is_none() && w.player.gear.bound.coats[Weapon::Sword as usize].is_none(), "and the sword in the hand is a sword");
            w.audit().unwrap();
        }
        assert!(bit > 0, "{one:?} never goes in");
    }
}
