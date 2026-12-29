//! What lies about and is taken up again as a weapon.

use gem_core::craft::Edge;
use gem_core::snaps::Broke;
use gem_core::takes::{Piece, wrought::body};
use gem_core::*;
use gem_matter::wrought::{LONG, Recipe, Side, Top};
use gem_matter::{Figure, Stuff, Zone};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
const DOWN: f32 = -UP;
const FOUND: usize = Weapon::Found as usize;
const WHOLE: (f32, f32) = (0., 1.);

fn place(w: &mut World, x: f32, y: f32) { (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y); }
fn step(w: &mut World, i: Input) { w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn take(w: &mut World) { step(w, Input { use_: true, ..Default::default() }); }
fn lay(w: &mut World) { step(w, Input { drop_key: true, ..Default::default() }); }
fn says(w: &World) -> &str { w.prompt.as_ref().map_or("", |p| &p.text) }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether + w.player.gear.worth() }
fn mine(w: &World) -> &Piece { w.player.gear.piece.as_ref().expect("something taken up") }
/// Which places of a body are filled, and with what.
fn grains(b: &ether::Body) -> Vec<Option<Stuff>> { b.skin.iter().map(|s| s.held.then_some(s.stuff)).collect() }
/// Open floor and nobody on it.
fn floor() -> World {
    let mut w = World::lab(5);
    w.floor.things.clear();
    w.mobs.clear();
    w.lost.clear();
    place(&mut w, 9.5, 7.2);
    w
}
/// With that before the player's feet, at rest.
fn before(f: Figure, part: (f32, f32)) -> World {
    let mut w = floor();
    w.lab_found(f, part, 9.5, 6.5);
    wait(&mut w, 1.);
    w
}
fn with(f: Figure, part: (f32, f32)) -> World {
    let mut w = before(f, part);
    take(&mut w);
    assert_eq!(w.player.weapon, Weapon::Found, "{f:?}: {}", says(&w));
    wait(&mut w, 0.6);
    w
}
/// One blow at a guard at arm's length, who stays where he is. What it cost him, and how long until the next.
fn blow(w: &mut World, clad: bool) -> (i32, f32) {
    if w.mobs.is_empty() { let (x, y) = (w.player.x, w.player.y - 1.1); w.lab_guard(x, y, clad); w.mobs[0].face = DOWN; }
    let (x, y) = (w.player.x, w.player.y - 1.1);
    (w.mobs[0].hp, w.mobs[0].max_hp, w.player.ready_at, w.player.safe_until) = (40, 40, 0., f32::MAX);
    let mut pace = 0.;
    for k in 0..120 {
        let m = &mut w.mobs[0];
        (m.x, m.y) = (x, y);
        if m.mode != Mode::Idle || m.t > 2. { m.set(Mode::Idle); }
        step(w, Input { attack: k == 0, ..Default::default() });
        if k == 0 { pace = w.player.ready_at - w.time; }
        // What has come off it must not lie about till the blow is over.
        if w.events.iter().any(|e| e.kind == Ev::Snaps) { break; }
    }
    (40 - w.mobs[0].hp, pace)
}

#[test]
fn what_it_is_good_for_comes_from_its_shape() {
    let mut of = vec![];
    for (what, f, part) in [("sword", Figure::WSword, WHOLE), ("blade", Figure::WSword, (0.5, 1.)), ("stump", Figure::WSword, (0., 0.5)), ("hilt", Figure::WSword, (0., 0.27)), ("spear", Figure::WSpear, WHOLE), ("shaft", Figure::WSpear, (0., 0.78)), ("axe", Figure::WAxe, WHOLE), ("haft", Figure::WAxe, (0., 0.58)), ("head", Figure::WAxe, (0.6, 1.)), ("Husk", Figure::Husk, WHOLE), ("Ironhand", Figure::Ironhand, WHOLE), ("Bonehand", Figure::Bonehand, WHOLE), ("Clockwork", Figure::Clockwork, WHOLE), ("Warden", Figure::Warden, WHOLE)] {
        let w = with(f, part);
        let (i, k) = (*w.player.holds(), w.wields());
        println!("{what:<10} {:<16} harm {} reach {:.2} swing {:.2}+{:.2} {k:.2?} {} grains", i.name, i.damage, i.reach, i.windup, i.recovery, mine(&w).body.left);
        of.push((what, i, k));
    }
    let get = |n: &str| { let k = of.iter().find(|k| k.0 == n).unwrap(); (k.1, k.2) };
    let (sword, blade, shaft, axe) = (get("sword"), get("blade"), get("shaft"), get("axe"));
    let slow = |i: &data::WeaponInfo| i.windup + i.recovery;
    // Short, quick and sharp.
    assert_eq!(blade.0.name, "A snapped blade");
    assert!(blade.0.reach < sword.0.reach - 0.3 && slow(&blade.0) < slow(&sword.0) * 0.75 && blade.1.edge + blade.1.point > 0.9, "{blade:?}");
    // A shaft is a stick: it reaches, it does not cut, and does the least harm there is.
    assert!(shaft.0.damage == 1 && shaft.1.blunt > 0.9 && shaft.0.reach > sword.0.reach && slow(&shaft.0) < slow(&axe.0), "{shaft:?}");
    assert_eq!(get("haft").0.name, "A stick");
    assert!(slow(&axe.0) > slow(&sword.0) && slow(&get("Warden").0) > slow(&axe.0));
    // The longest is a spear, and goes end first.
    assert!(get("spear").0.reach > axe.0.reach + 0.3 && get("spear").0.arc < 40. && get("spear").1.point > 0.9);
    // Nothing off the floor does more harm than the worst that is made for it.
    for (n, i, _) in &of { assert!((1..=4).contains(&i.damage) && i.reach < 3.2, "{n}: {i:?}"); }
}

#[test]
fn a_sword_off_the_floor_is_as_good_as_ones_own_and_no_better() {
    let (w, own) = (with(Figure::WSword, WHOLE), *Weapon::Sword.info());
    let i = *w.player.holds();
    assert_eq!(i.damage, own.damage);
    assert!((i.reach - own.reach).abs() < 0.15 && (i.windup + i.recovery) / (own.windup + own.recovery) > 0.85 && (i.windup + i.recovery) / (own.windup + own.recovery) < 1.15, "{i:?}");
}

#[test]
fn it_is_taken_up_and_laid_down_as_the_same_body() {
    for (f, part) in [(Figure::WSword, (0.5, 1.)), (Figure::WSpear, (0., 0.78)), (Figure::Husk, WHOLE), (Figure::WAxe, WHOLE)] {
        let mut w = before(f, part);
        let (worth, body) = (all(&w), grains(&w.lost[0].body));
        assert!(says(&w).starts_with("Take up "), "{f:?}: {:?}", w.prompt);
        take(&mut w);
        assert!(w.lost.is_empty() && w.player.weapon == Weapon::Found && w.player.weapons.contains(&Weapon::Found));
        assert_eq!(grains(&mine(&w).body), body);
        assert!((all(&w) - worth).abs() < 0.05, "{worth} {}", all(&w));
        lay(&mut w);
        assert!(w.player.gear.piece.is_none() && !w.player.weapons.contains(&Weapon::Found) && w.player.weapon != Weapon::Found);
        wait(&mut w, 1.);
        assert_eq!((w.lost.len(), grains(&w.lost[0].body)), (1, body));
        assert!((all(&w) - worth).abs() < 0.05, "{worth} {}", all(&w));
        // And up again.
        let at = w.lost[0].at;
        place(&mut w, at.0, at.1 + 0.7);
        step(&mut w, Input::default());
        take(&mut w);
        assert_eq!(w.player.weapon, Weapon::Found);
    }
}

/// Mostly cloth, it is no weapon, and does not stand before one that is.
#[test]
fn laid_down_in_the_middle_of_a_blow_it_is_out_of_the_hand() {
    for after in [0, 1, 4] {
        let mut w = with(Figure::WSpear, (0., 1.));
        w.player.ready_at = 0.;
        step(&mut w, Input { attack: true, drop_key: after == 0, ..Default::default() });
        for n in 1..=after { step(&mut w, Input { drop_key: n == after, ..Default::default() }); }
        assert!(w.player.weapon == Weapon::Sword && w.player.gear.piece.is_none(), "after {after}: {:?}", w.player.weapon);
        wait(&mut w, 1.);
    }
}

#[test]
fn a_rag_does_not_hide_the_weapon_behind_it() {
    let mut w = before(Figure::WAxe, WHOLE);
    w.lab_found(Figure::Husk, (0., 0.42), 9.5, 6.8);
    wait(&mut w, 1.);
    assert_eq!(w.lost.len(), 2);
    let rag = w.lost.iter().find(|l| l.figure == Figure::Husk).unwrap();
    assert!(rag.body.left as usize >= tuning::takes::LEAST && !w.would_do(rag), "{} grains", rag.body.left);
    assert_eq!(says(&w), "Take up an axe");
}

#[test]
fn whoever_has_one_leaves_it_where_the_next_was() {
    let mut w = with(Figure::WSpear, (0., 0.78));
    let shaft = grains(&mine(&w).body);
    w.lab_found(Figure::WAxe, WHOLE, 9.5, 6.5);
    wait(&mut w, 1.);
    assert_eq!(says(&w), "Take up an axe, and leave a bare shaft");
    let at = (w.lost[0].at.0, w.lost[0].at.1);
    take(&mut w);
    assert_eq!(mine(&w).is.name, "An axe");
    assert_eq!(w.player.weapons.iter().filter(|a| **a == Weapon::Found).count(), 1);
    assert_eq!((w.lost.len(), grains(&w.lost[0].body)), (1, shaft));
    assert!((w.lost[0].at.0 - at.0).hypot(w.lost[0].at.1 - at.1) < 0.3);
}

#[test]
fn what_use_does_to_it_stays_on_it_and_off_the_one_at_the_belt() {
    let mut w = with(Figure::WSword, WHOLE);
    let g = &w.player.gear;
    let own = (g.dull[0], g.blades[0], g.bound.edges[0]);
    for _ in 0..4 { blow(&mut w, true); }
    let g = &w.player.gear;
    assert!(g.dull[FOUND] > 0., "iron on iron");
    assert_eq!((g.dull[0], g.blades[0], g.bound.edges[0]), own);
    // It has its notches on the floor and up again, and so it has what was bound to it.
    w.player.gear.bound.edges[FOUND] = Some(Edge { stuff: Stuff::Stone, ..w.player.gear.bound.edges[FOUND].unwrap_or(Edge { stuff: Stuff::Stone, left: 40 }) });
    let had = (w.player.gear.dull[FOUND], w.player.gear.bound.edges[FOUND]);
    w.mobs.clear();
    lay(&mut w);
    assert_eq!((w.player.gear.dull[FOUND], w.player.gear.bound.edges[FOUND]), (0., None));
    wait(&mut w, 1.);
    let at = w.lost[0].at;
    place(&mut w, at.0, at.1 + 0.7);
    step(&mut w, Input::default());
    take(&mut w);
    assert_eq!((w.player.gear.dull[FOUND], w.player.gear.bound.edges[FOUND]), had);
}

#[test]
fn it_strikes_as_far_and_as_often_as_it_is_long_and_heavy() {
    let (mut blade, mut stick, mut axe) = (with(Figure::WSword, (0.5, 1.)), with(Figure::WAxe, (0., 0.58)), with(Figure::WAxe, WHOLE));
    let (b, s, a) = (blow(&mut blade, false), blow(&mut stick, false), blow(&mut axe, false));
    println!("on bone, harm and seconds: a snapped blade {b:?}, a stick {s:?}, an axe {a:?}");
    assert!(b.0 > 0 && s.0 > 0 && a.0 > b.0, "{b:?} {s:?} {a:?}");
    assert!(b.1 < a.1 * 0.7 && s.1 < a.1 * 0.7);
    // Out of its reach nothing comes of it, where a sword still gets there.
    for (f, part, hits) in [(Figure::WSword, (0.5, 1.), false), (Figure::WSpear, WHOLE, true)] {
        let mut w = with(f, part);
        let (x, y) = (w.player.x, w.player.y);
        w.lab_guard(x, y - 2.3, false);
        w.player.safe_until = f32::MAX;
        for k in 0..60 { let m = &mut w.mobs[0]; (m.x, m.y) = (x, y - 2.3); m.set(Mode::Idle); step(&mut w, Input { attack: k == 0, ..Default::default() }); }
        assert_eq!(w.mobs[0].hp < w.mobs[0].max_hp, hits, "{f:?}");
    }
}

/// How well something works stone is its weight and what of it is no edge; whoever breaks walls asks this.
#[test]
fn iron_with_weight_and_no_edge_is_a_hammer_and_a_sword_is_none() {
    let sword = with(Figure::WSword, WHOLE).wields();
    let own = floor().wields();
    let stick = with(Figure::WAxe, (0., 0.58)).wields();
    let mut maul = with(Figure::Husk, WHOLE);
    maul.player.gear.bound.edges[FOUND] = Some(Edge { stuff: Stuff::Stone, left: 40 });
    let maul = maul.wields();
    println!("heft: own sword {:.2}, sword {:.2}, stick {:.2}, cleaver with stone bound on {:.2}", own.heft(), sword.heft(), stick.heft(), maul.heft());
    assert!(maul.heft() > sword.heft().max(own.heft()).max(stick.heft()) * 4., "{maul:?} {sword:?}");
}

#[test]
fn a_stick_does_little_to_plate() {
    let hurt = |f, part| { let mut w = with(f, part); let mut n = 0; for _ in 0..3 { n += blow(&mut w, true).0; } (n, w.mobs[0].armour()) };
    let (stick, axe) = (hurt(Figure::WAxe, (0., 0.58)), hurt(Figure::WAxe, WHOLE));
    println!("three blows on plate, harm and plate left: stick {stick:?}, axe {axe:?}");
    assert!(stick.0 <= axe.0 && stick.1 > axe.1, "{stick:?} {axe:?}");
}

#[test]
fn a_blade_of_ones_own_that_snaps_can_be_taken_up() {
    let mut w = floor();
    let (x, y) = (w.player.x, w.player.y);
    w.lab_worn_out();
    let mut n = 0;
    while w.player.gear.blades[0].broke == Broke::No {
        n += 1;
        assert!(n < 12);
        blow(&mut w, true);
    }
    w.mobs.clear();
    let k = w.lost.iter().position(|l| l.wear.is_some()).expect("the end of it lies there");
    w.lost = vec![w.lost[k].clone()];
    wait(&mut w, 1.);
    let (at, dull) = (w.lost[0].at, w.lost[0].wear.as_ref().unwrap().dull);
    place(&mut w, at.0, at.1 + 0.7);
    step(&mut w, Input::default());
    // It waits for as long as one looks down at it.
    for _ in 0..480 { step(&mut w, Input { pitch: -1.05, ..Default::default() }); }
    assert_eq!(says(&w), "Take up a snapped blade", "{x} {y} {at:?}");
    take(&mut w);
    assert_eq!(w.player.gear.dull[FOUND], dull);
    assert!(dull > 0.5, "it is as blunt as it was: {dull}");
    assert_eq!(w.player.gear.blades[0].broke, Broke::Snapped);
}

#[test]
fn a_dead_guards_weapon_waits_while_one_looks_down_at_it() {
    for looks in [true, false] {
        let mut w = floor();
        // One in plates has a sword; the plates are out of the way. A pick waits in any case: see `tests/picks.rs`.
        w.lab_guard(9.5, 6.1, true);
        w.player.safe_until = f32::MAX;
        let mut n = 0;
        while !w.lost.iter().any(|l| w.would_do(l)) { n += 1; assert!(n < 3600, "nothing fell from his hand"); w.mobs[0].hp = 1; step(&mut w, Input { attack: n % 60 == 1, ..Default::default() }); }
        // It lands, and one goes up to it.
        for _ in 0..50 { step(&mut w, Input::default()); }
        w.lost.retain(|l| l.suit.is_none());
        let at = w.lost.iter().find(|l| w.would_do(l)).expect("what he held").at;
        place(&mut w, at.0, at.1 + 1.);
        for _ in 0..360 { step(&mut w, Input { pitch: if looks { -0.9 } else { 0. }, ..Default::default() }); }
        assert_eq!(says(&w).starts_with("Take up"), looks, "{:?} {}", w.prompt, w.lost.len());
        if looks { take(&mut w); assert!(w.player.found().is_some()); }
    }
}

#[test]
fn it_stands_behind_whatever_else_there_is_to_do() {
    let mut w = floor();
    // A shield, and a sword nearer than that.
    w.lab_guard(9.5, 6., false);
    let id = w.mobs[0].id;
    w.lab_shield(Some(id));
    w.mobs[0].strip(&[Zone::ArmL]);
    wait(&mut w, 1.);
    w.mobs.clear();
    w.lost.retain(|l| l.figure == Figure::Shield);
    let at = w.lost[0].at;
    place(&mut w, at.0, at.1 + 0.9);
    w.lab_found(Figure::WSword, WHOLE, at.0, at.1 + 0.4);
    wait(&mut w, 1.);
    assert_eq!(says(&w), "Take up the shield");
    // Unless it is what one looks down at.
    let l = w.lost.iter().find(|l| l.figure == Figure::WSword).unwrap();
    let d = (l.at.0 - w.player.x).hypot(l.at.1 - w.player.y);
    let pitch = -(1.35f32).atan2(d);
    for _ in 0..3 { step(&mut w, Input { pitch, ..Default::default() }); }
    assert_eq!(says(&w), "Take up a sword");
}

#[test]
fn it_snaps_once_more_and_a_stick_burns_away() {
    let mut w = with(Figure::WSword, WHOLE);
    w.lab_worn_out();
    let had = mine(&w).body.left;
    let mut n = 0;
    while !w.lost.iter().any(|l| l.wear.is_some()) { blow(&mut w, true); n += 1; assert!(n < 12); }
    assert!(w.player.gear.piece.as_ref().is_none_or(|p| p.body.left < had && p.is.reach < 1.7), "{:?}", w.player.gear.piece.as_ref().map(|p| p.is));
    // Wood under fire.
    for (part, head) in [((0., 0.58), false), (WHOLE, true)] {
        let mut w = with(Figure::WAxe, part);
        for _ in 0..80 * 60 { if w.player.gear.piece.as_ref().is_none_or(|p| !p.edged() && head) { break; } w.player.blade_lit_until = w.time + 5.; step(&mut w, Input::default()); }
        assert!(w.player.weapon != Weapon::Found || !mine(&w).edged(), "{part:?} is still whole");
        assert_eq!(w.lost.iter().any(|l| l.body.skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron).count() > 60), head);
        assert!(w.player.weapons.contains(&w.player.weapon));
    }
}

#[test]
fn a_save_brings_it_back() {
    let mut w = World::new(11, Delver::ALL[0]);
    let mut other = with(Figure::WSword, (0.5, 1.));
    for _ in 0..2 { blow(&mut other, true); }
    w.player.gear = other.player.gear.clone();
    (w.player.weapons, w.player.weapon) = (other.player.weapons.clone(), Weapon::Found);
    w.player.gems = 99;
    let stairs = w.floor.things.iter().find(|t| t.kind == map::ThingKind::Stairs).map(|t| (t.x, t.y)).unwrap();
    w.mobs.clear();
    place(&mut w, stairs.0, stairs.1 + 0.4);
    for _ in 0..5 { let a = (stairs.1 - w.player.y).atan2(stairs.0 - w.player.x); w.step(&Input { aim: Some(a), use_: w.prompt.as_ref().is_some_and(|p| p.text.starts_with("Pay")), ..Default::default() }); }
    assert_eq!(w.depth, 2);
    let text = w.checkpoint().to_string();
    let back = World::resume(&text).unwrap();
    back.audit().unwrap();
    assert_eq!(back.player.weapon, Weapon::Found);
    assert_eq!(grains(&mine(&back).body), grains(&mine(&w).body));
    assert_eq!((back.player.gear.dull[FOUND], mine(&back).is.name), (w.player.gear.dull[FOUND], "A snapped blade"));
    assert!((back.player.gear.worth() - w.player.gear.worth()).abs() < 0.05);
    assert_eq!(back.checkpoint(), text);
    // From before there was any of this, and with nonsense in it.
    let old: String = text.split(' ').filter(|p| !p.starts_with("piece=")).collect::<Vec<_>>().join(" ");
    let old = World::resume(&old).unwrap();
    old.audit().unwrap();
    assert!(old.player.gear.piece.is_none() && old.player.weapon != Weapon::Found);
    // Nor is there one because the list of weapons says so.
    let named: String = text.split(' ').filter(|p| !p.starts_with("piece=")).map(|p| if p.starts_with("weapons=") { "weapons=0,3,5" } else if p.starts_with("weapon=") { "weapon=5" } else { p }).collect::<Vec<_>>().join(" ");
    let mut named = World::resume(&named).unwrap();
    named.audit().unwrap();
    assert_eq!((named.player.weapon, &named.player.weapons[..]), (Weapon::Sword, &[Weapon::Sword, Weapon::Pistol][..]));
    assert_ne!(named.equip(Weapon::Found), "", "there is nothing to bring to hand");
    assert_eq!(named.player.weapon, Weapon::Sword);
    for (from, to) in [("piece=WSword", "piece=Rat"), ("piece=WSword", "piece=Shield"), ("piece=WSword:", "piece=WSword:NaN"), ("piece=", "piece=zz")] {
        assert!(text.contains(from));
        if let Some(w) = World::resume(&text.replace(from, to)) { w.audit().unwrap(); }
    }
}

#[test]
fn two_who_do_the_same_with_it_are_at_the_same_place() {
    let run = || { let mut w = with(Figure::Ironhand, WHOLE); blow(&mut w, false); lay(&mut w); wait(&mut w, 1.); tape::sums(&w) };
    assert_eq!(run(), run());
}

#[test]
fn a_rag_a_shield_and_what_still_has_an_arm_to_it_are_no_weapons() {
    let mut w = floor();
    w.lab_guard(9.5, 6., false);
    w.mobs[0].strip(&[Zone::ArmL, Zone::LegL]);
    wait(&mut w, 0.7);
    w.mobs.clear();
    for l in w.lost.clone() {
        place(&mut w, l.at.0, l.at.1 + 0.5);
        for _ in 0..2 { step(&mut w, Input { pitch: -1., ..Default::default() }); }
        assert!(!says(&w).starts_with("Take up"), "{:?}: {}", l.figure, says(&w));
    }
}

/// What a bath made of its iron goes with a weapon to the floor and back, and is not left to the next.
#[test]
fn its_temper_goes_with_it() {
    let mut w = World::lab(8);
    w.mobs.clear();
    let take = |w: &mut World| { for _ in 0..60 { w.step(&Input::default()); } w.step(&Input { use_: true, ..Default::default() }); };
    w.lab_found(Figure::WSword, (0., 1.), w.player.x, w.player.y - 0.6);
    take(&mut w);
    assert!(w.player.weapon == Weapon::Found && !w.player.gear.temper(Weapon::Found).any());
    let hard = gem_matter::temper::quenched(gem_matter::Stuff::Iron, 150, gem_matter::Stuff::Water).unwrap();
    w.player.gear.irons.temper[Weapon::Found as usize] = hard;
    w.lab_found(Figure::WAxe, (0., 1.), w.player.x, w.player.y - 0.6);
    take(&mut w);
    assert!(!w.player.gear.temper(Weapon::Found).any(), "the axe is as it was forged");
    assert!(w.lost.iter().any(|l| l.figure == Figure::WSword && l.wear.as_ref().is_some_and(|k| k.temper == hard)), "and the sword is not");
}

/// Other gear on, and what was taken up is not half gone: it lies on the floor.
#[test]
fn other_gear_leaves_it_on_the_floor() {
    let mut w = floor();
    w.lab_pick();
    w.audit().unwrap();
    let lay = w.lost.len();
    w.lab_gear(0.4, true, false);
    w.audit().unwrap();
    assert!(w.player.gear.piece.is_none() && !w.player.weapons.contains(&Weapon::Found) && w.player.weapon != Weapon::Found);
    assert_eq!(w.lost.len(), lay + 1);
}

#[test]
fn the_drop_control_sets_down_unstrappable_weapons_and_use_takes_them_back() {
    for arm in [Weapon::Spear, Weapon::Staff, Weapon::Bill] {
        let mut w = floor();
        w.player.weapons = vec![Weapon::Sword, arm];
        assert!(w.equip(arm).is_empty());
        wait(&mut w, 0.6);
        w.player.gear.dull[arm as usize] = 0.375;
        lay(&mut w);
        assert_eq!(w.player.weapon, Weapon::Sword, "{arm:?}");
        assert!(!w.player.weapons.contains(&arm), "{arm:?}");
        assert_eq!(w.lost.len(), 1, "{arm:?}");
        wait(&mut w, 0.65);
        assert!(says(&w).starts_with("Take up "), "{arm:?}: {}", says(&w));
        take(&mut w);
        assert_eq!(w.player.weapon, arm);
        assert_eq!(w.player.gear.dull[arm as usize], 0.375);
        assert!(w.lost.is_empty());
    }
}

#[test]
fn two_players_reaching_for_one_laid_spear_only_recover_one() {
    let mut w = floor();
    assert_eq!(w.joins(Delver::ALL[0]), Some(1));
    for (seat, x) in [(0, 9.5), (1, 9.9)] {
        w.by(seat, |w| {
            place(w, x, 7.2);
            w.player.weapons = if seat == 0 { vec![Weapon::Sword, Weapon::Spear] } else { vec![Weapon::Sword] };
            assert!(w.equip(if seat == 0 { Weapon::Spear } else { Weapon::Sword }).is_empty());
        });
    }
    let rest = Input { aim: Some(UP), ..Default::default() };
    w.step_party(&[Input { drop_key: true, ..rest }, rest]);
    assert_eq!(w.lost.len(), 1);
    for _ in 0..60 { w.step_party(&[rest; 2]); }
    w.step_party(&[Input { use_: true, ..rest }; 2]);
    let arms = (0..2).flat_map(|seat| &w.seat(seat).weapons).filter(|&&arm| arm == Weapon::Spear).count();
    assert_eq!(arms, 1);
    assert!(w.lost.is_empty());
    assert!((0..2).all(|seat| !w.seat(seat).weapons.contains(&Weapon::Found)));
    w.audit().unwrap();
}

/// Broken short, it goes over less of what stands before it than the whole blade does, though the hand moves as before.
#[test]
fn a_stub_strikes_only_where_the_stub_is_seen_to_go() {
    let struck = |part: (f32, f32)| {
        let held = with(Figure::WSword, part);
        let mut hits = 0;
        for turned in -12..=12 { for up in -5..=5 {
            let mut w = held.clone();
            // Small, and within what either is long enough for, so that only the line of it tells them apart.
            let id = w.lab_beast(gem_core::map::MobKind::Rat, w.player.x, w.player.y - 0.8);
            let (x, y) = (w.mobs[0].x, w.mobs[0].y);
            (w.mobs[0].hp, w.mobs[0].max_hp, w.player.safe_until) = (40, 40, f32::MAX);
            let aim = Some(UP + turned as f32 * 0.12);
            for k in 0..60 {
                if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) { (m.x, m.y) = (x, y); if m.mode != Mode::Idle { m.set(Mode::Idle); } }
                w.step(&Input { attack: k == 0, aim, pitch: up as f32 * 0.25, ..Input::default() });
            }
            hits += w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < 40) as u32;
        } }
        hits
    };
    let (whole, stub) = (struck(WHOLE), struck((0., 0.45)));
    assert!(stub > 0, "the stub strikes nobody");
    // With the whole blade's line it would still be three quarters of it, by its shorter reach alone.
    assert!(stub * 3 < whole * 2, "the stub goes over as much as the whole blade: {stub} and {whole} of 275");
}

/// A haft of wood of that length and nothing on it yet.
fn haft(long: usize) -> Recipe { Recipe { haft: Stuff::Wood, long, top: None, front: None, back: None, pommel: None } }
/// Every way to put heads of that stuff on a haft.
fn headed(of: Stuff) -> Vec<Recipe> {
    let sides = || std::iter::once(None).chain(Side::ALL.map(|k| Some((k, of))));
    let mut all = vec![];
    for top in std::iter::once(None).chain(Top::ALL.map(|k| Some((k, of)))) { for front in sides() { for back in sides() {
        if top.is_none() && front.is_none() && back.is_none() { continue; }
        for pommel in [None, Some(Stuff::Iron), Some(Stuff::Gold)] { all.push(Recipe { top, front, back, pommel, ..haft(0) }); }
    } } }
    all
}

#[test]
fn any_head_on_any_haft_makes_a_weapon_that_holds_together() {
    let every = gem_asked::all("every head on every haft");
    let (p, mut parts) = (gem_matter::plan(Figure::Wrought), vec![]);
    gem_matter::pose(Figure::Wrought, gem_matter::Act::Idle, 0., &mut parts);
    for of in [Stuff::Iron, Stuff::Stone] { for (n, r) in headed(of).into_iter().enumerate() { for long in 0..LONG.len() {
        // A few of them: every head comes up, and every length.
        if !every && (n * 3 + long) % 11 != 0 { continue; }
        let r = Recipe { long, ..r };
        let b = body(&r);
        let mut left: Vec<bool> = b.skin.iter().map(|s| s.held).collect();
        let mut todo = vec![left.iter().position(|h| *h).unwrap()];
        left[todo[0]] = false;
        while let Some(i) = todo.pop() { for j in p.near[i] { if j != gem_matter::NONE && std::mem::take(&mut left[j as usize]) { todo.push(j as usize); } } }
        assert!(!left.contains(&true), "{r:?} comes apart by itself");
        let k = Piece::of(Figure::Wrought, b).unwrap_or_else(|| panic!("{r:?} is nothing to hold"));
        assert!((1..=4).contains(&k.is.damage) && k.is.reach > 1.2 && k.is.reach < 3.2, "{r:?}: {:?}", k.is);
        // It is held by the haft, with its heads away from the hand.
        assert!(k.grip.1.2.dot(parts[0].turn.2) < 0., "{r:?} is the wrong way round in the hand");
    } } }
}

#[test]
fn a_short_haft_makes_a_quicker_weapon() {
    for head in [Recipe { top: Some((Top::Blade, Stuff::Iron)), ..haft(0) }, Recipe { front: Some((Side::Bit, Stuff::Iron)), ..haft(0) }, Recipe { front: Some((Side::Block, Stuff::Iron)), back: Some((Side::Hook, Stuff::Iron)), ..haft(0) }] {
        let all: Vec<data::WeaponInfo> = (0..LONG.len()).map(|long| Piece::of(Figure::Wrought, body(&Recipe { long, ..head })).unwrap().is).collect();
        for k in 1..all.len() { assert!(all[k].recovery > all[k - 1].recovery && all[k].reach > all[k - 1].reach, "{head:?} at {k}: {:?} {:?}", all[k - 1], all[k]); }
    }
}

/// An axe is an axe on a long haft too, and only what is narrow at its end is thrust.
#[test]
fn what_it_is_called_comes_from_its_heads() {
    let name = |r: Recipe| Piece::of(Figure::Wrought, body(&r)).unwrap().is.name;
    let last = LONG.len() - 1;
    let bit = Some((Side::Bit, Stuff::Iron));
    for long in [2, last] { assert_eq!(name(Recipe { front: bit, ..haft(long) }), "An axe"); }
    assert_eq!(name(Recipe { front: Some((Side::Block, Stuff::Iron)), ..haft(3) }), "A maul");
    assert_eq!(name(Recipe { top: Some((Top::Blade, Stuff::Iron)), ..haft(last) }), "A spear");
    assert_eq!(name(Recipe { top: Some((Top::Spike, Stuff::Iron)), back: Some((Side::Hook, Stuff::Iron)), ..haft(last) }), "A bill");
}

#[test]
fn a_wrought_weapon_is_the_same_after_a_save() {
    let r = Recipe { top: Some((Top::Spike, Stuff::Iron)), front: Some((Side::Bit, Stuff::Stone)), pommel: Some(Stuff::Gold), ..haft(3) };
    let mut w = floor();
    w.lab_wrought(&r, 9.5, 6.5).expect("a weapon");
    wait(&mut w, 1.);
    let back = |w: &World| World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    let lies = back(&w);
    assert_eq!((lies.lost[0].figure, grains(&lies.lost[0].body)), (Figure::Wrought, grains(&body(&r))));
    take(&mut w);
    assert_eq!(w.player.weapon, Weapon::Found, "{}", says(&w));
    let (was, again) = (mine(&w).clone(), back(&w));
    let is = mine(&again);
    assert_eq!((is.is.name, is.is.reach, is.is.recovery, is.force()), (was.is.name, was.is.reach, was.is.recovery, was.force()));
    assert_eq!((is.figure, grains(&is.body)), (was.figure, grains(&body(&r))));
}

/// That one in the hand, from open floor.
fn holding(r: &Recipe) -> World {
    let mut w = floor();
    w.lab_wrought(r, 9.5, 6.5).expect("a weapon");
    wait(&mut w, 1.);
    take(&mut w);
    assert_eq!(w.player.weapon, Weapon::Found, "{r:?}: {}", says(&w));
    wait(&mut w, 0.6);
    w
}
/// A blade on a haft of that length, to be thrust.
fn pike(long: usize) -> Recipe { Recipe { top: Some((Top::Blade, Stuff::Iron)), ..haft(long) } }

#[test]
fn what_is_taken_up_strikes_where_it_is_seen() {
    use gem_core::tuning::contact::{END, NEARER};
    use gem_matter::{Act, V, hands};
    for w in [with(Figure::WSpear, WHOLE), holding(&pike(3)), holding(&pike(LONG.len() - 1))] {
        let k = mine(&w);
        let tip = w.player.thrust_tip(hands::BLOW_LANDS).unwrap_or_else(|| panic!("{} has no point to thrust with", k.is.name));
        // As the renderer puts it into the fist.
        let (hand, turn) = hands::grip(Figure::ArmSpear, Act::Attack, hands::BLOW_LANDS);
        let parts = gem_core::takes::in_grip(k.figure, k.grip, hand, turn, NEARER);
        let seen: Vec<V> = gem_matter::plan(k.figure).slots.iter().zip(&k.body.skin).filter(|(_, s)| s.held).map(|(s, _)| parts[s.part as usize].put(s.at)).collect();
        let along = |v: &V| (*v - hand).dot(turn.2);
        let far = seen.iter().map(along).fold(0., f32::max);
        let end: Vec<V> = seen.into_iter().filter(|v| along(v) > far - END).collect();
        let mean = end.iter().fold(V::default(), |a, v| a + *v) * (1. / end.len() as f32);
        assert!((mean - tip).len() < 0.02, "{} is seen to end at {mean:?} and strikes at {tip:?}", k.is.name);
    }
}

#[test]
fn a_longer_piece_meets_a_guard_that_a_shorter_one_misses() {
    let hurts = |held: &World, far: f32, pitch: f32| {
        let mut w = held.clone();
        let (x, y) = (w.player.x, w.player.y - far);
        w.lab_guard(x, y, false);
        (w.mobs[0].hp, w.mobs[0].max_hp, w.player.safe_until) = (40, 40, f32::MAX);
        for k in 0..90 {
            let m = &mut w.mobs[0];
            (m.x, m.y) = (x, y);
            m.set(Mode::Idle);
            step(&mut w, Input { attack: k == 0, pitch, ..Default::default() });
        }
        w.mobs[0].hp < 40
    };
    let (short, long) = (holding(&pike(3)), holding(&pike(LONG.len() - 1)));
    let furthest = |w: &World| (10..34).map(|k| k as f32 * 0.1).filter(|far| hurts(w, *far, 0.)).fold(0., f32::max);
    let (a, b) = (furthest(&short), furthest(&long));
    assert!(a > 1. && b > a + 0.15, "the short one gets as far as {a}, the long one {b}");
    // It goes where it is pointed: over his head it meets nobody.
    assert!(hurts(&long, 1.6, 0.) && !hurts(&long, 1.6, 0.9), "a thrust over his head");
}

#[test]
fn a_heavy_piece_comes_round_sooner_with_both_hands_on_it() {
    let block = Some((Side::Block, Stuff::Iron));
    let times = |r: &Recipe| {
        let mut w = holding(r);
        w.player.gear.shield = None;
        [true, false].map(|lamp| { w.player.lamp_up = lamp; let (a, b) = w.player.swing_times(); a + b })
    };
    let heavy = Recipe { top: Some((Top::Ball, Stuff::Gold)), front: block, back: block, ..haft(LONG.len() - 1) };
    let [one, both] = times(&heavy);
    assert!(both < one * 0.95 && both > one * 0.5, "with a lamp in the other hand {one}, with both on it {both}");
    let [one, both] = times(&pike(0));
    assert_eq!(one, both, "a light one needs no second hand");
}

/// What some seeds make, of the stuffs of every kind of place.
fn rolled(n: u32) -> Vec<Recipe> {
    gem_asked::seeds(n).flat_map(|s| map::Biome::ALL.into_iter().map(move |b| gem_core::takes::wrought::roll(s, 1 + s % 3, b))).collect()
}

#[test]
fn what_a_seed_makes_is_always_fit_to_use() {
    use gem_core::tuning::takes::{HARMS, HEAVIEST};
    let all = rolled(200);
    for r in &all {
        assert!(gem_core::takes::wrought::fit(r), "{r:?}");
        let k = Piece::of(Figure::Wrought, body(r)).unwrap();
        assert!(k.is.damage >= HARMS && k.swings <= HEAVIEST && k.is.reach > 1.2, "{r:?}: {:?}, {} swords", k.is, k.swings);
    }
    assert!(all == rolled(200), "the same seed makes another one");
    // It is not the plain one every time, and what the place is made of is in some of them.
    assert!(all.iter().filter(|r| **r == all[0]).count() * 2 < all.len(), "they are all alike");
    let has = |of: Stuff| all.iter().any(|r| [r.top.map(|h| h.1), r.front.map(|h| h.1), r.back.map(|h| h.1)].contains(&Some(of)));
    assert!(has(Stuff::Stone) && has(Stuff::Iron));
}

/// A name says what it is made of, and iron goes without saying.
#[test]
fn a_wrought_weapon_is_called_by_its_shape_and_its_stuff() {
    let name = |of| Piece::of(Figure::Wrought, body(&Recipe { front: Some((Side::Block, of)), ..haft(3) })).unwrap().is.name;
    assert_eq!((name(Stuff::Iron), name(Stuff::Stone)), ("A maul", "A stone maul"));
}

#[test]
fn no_wrought_weapon_beats_every_other_at_everything() {
    let named: Vec<&data::WeaponInfo> = Weapon::ALL.iter().filter(|w| **w != Weapon::Found && !w.uses_shafts()).map(|w| w.info()).filter(|i| i.balls == 0).collect();
    let often = |i: &data::WeaponInfo| i.damage as f32 / (i.windup + i.recovery);
    for r in rolled(1000) {
        let i = Piece::of(Figure::Wrought, body(&r)).unwrap().is;
        // There is one that reaches further, or does more harm in the same time.
        assert!(named.iter().any(|o| o.reach > i.reach || often(o) > often(&i)), "{r:?}: {i:?}");
    }
}

/// Whatever is made for a hand and falls flat lies there at once, to be taken up again.
#[test]
fn what_is_long_does_not_rock_on_the_floor() {
    for f in [Figure::WSpear, Figure::WSword, Figure::WAxe, Figure::WStaff, Figure::WBill, Figure::WMaul] {
        let w = before(f, WHOLE);
        assert!(w.lost.iter().all(|l| l.rests), "{f:?} still moves after a second: {:?}", w.lost[0].at);
    }
}
