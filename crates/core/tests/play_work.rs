//! A player with one habit at a time, in the lab: the deed is done, through `Input` alone, and soon enough.

use gem_core::bot::Bot;
use gem_core::map::{Biome, DoorKind, MobKind, ThingKind};
use gem_core::play::{Piece, Style, check};
use gem_core::tuning::craft::*;
use gem_core::*;
use gem_matter::Stuff;

/// The lab with nobody in it, and a player with a sword.
fn empty() -> World { let mut w = World::lab(5); w.mobs.clear(); w.player.weapons = vec![Weapon::Sword]; w.player.weapon = Weapon::Sword; w.player.craft = Default::default(); at(&mut w, 9.5, 9.5); w }
fn at(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
/// Plays until it is done, and says after how many seconds; or fails.
fn plays(w: &mut World, b: &mut Bot, secs: f32, what: &str, done: impl Fn(&World) -> bool) -> f32 {
    let from = w.time;
    for n in 0..(secs * 60.) as u32 {
        if done(w) { return w.time - from; }
        let i = b.play(w);
        w.step(&i);
        check::step(w).unwrap();
        if n % 30 == 0 { w.audit().unwrap(); }
    }
    panic!("{what}: not in {secs} s. At {:.1},{:.1} with {:.0} of ether, {:?}, {}; it wants {}", w.player.x, w.player.y, w.player.ether, w.prompt, w.notice, b.goal_text(w));
}
fn does(w: &mut World, p: Piece, secs: f32, done: impl Fn(&World) -> bool) -> f32 { plays(w, &mut Bot::with(true, &[p]), secs, &format!("{p:?}"), done) }
fn edge(w: &World) -> Option<Stuff> { w.player.gear.bound.edges[w.player.weapon as usize].map(|e| e.stuff) }
fn heard(w: &World, e: Ev) -> usize { w.events.iter().filter(|x| x.kind == e).count() }
/// So many who stand about at the far end and do nothing.
fn idlers(w: &mut World, n: usize, clad: bool) { for k in 0..n { w.lab_guard(3.5 + k as f32 * 0.8, 2.6, clad); let m = w.mobs.last_mut().unwrap(); m.set(Mode::Stagger); m.timer = 999.; } }

// ---------------------------------------------------------------- edges
#[test]
fn it_binds_the_best_there_is_and_then_leaves_the_anvil_alone() {
    let mut w = empty();
    w.floor.add_thing(ThingKind::Anvil, 9.5, 5.5, 0);
    for s in [Stuff::Bone, Stuff::Stone, Stuff::Gem] { w.lab_store(s, EDGE_TAKES); }
    let mut b = Bot::with(true, &[Piece::Bind]);
    plays(&mut w, &mut b, 8., "bind", |w| edge(w) == Some(Stuff::Gem));
    w.events.clear();
    for _ in 0..1200 { let i = b.play(&w); w.step(&i); }
    assert_eq!((edge(&w), heard(&w, Ev::Bound)), (Some(Stuff::Gem), 0));
}
#[test]
fn among_plates_it_takes_what_breaks_plates() {
    let mut w = empty();
    w.floor.add_thing(ThingKind::Anvil, 9.5, 7.5, 0);
    idlers(&mut w, 4, true);
    for s in [Stuff::Bone, Stuff::Wood, Stuff::Stone] { w.lab_store(s, EDGE_TAKES); }
    does(&mut w, Piece::Bind, 6., |w| edge(w) == Some(Stuff::Stone));
}
#[test]
fn it_breaks_a_crate_for_its_wood_and_takes_that_to_the_coals() {
    let mut w = empty();
    idlers(&mut w, 9, false);
    let t = does(&mut w, Piece::Bind, 40., |w| edge(w).is_some());
    // It has what it needs before there is nothing left of the crate.
    let cut = |i: usize| w.floor.things[i].gone || w.prop(i).is_some_and(|p| (p.body.left as usize) < p.body.skin.len());
    assert!((0..w.floor.things.len()).any(|i| matches!(w.floor.things[i].kind, ThingKind::Crate | ThingKind::Table | ThingKind::Barrel) && cut(i)), "{t}");
}
#[test]
fn it_dips_the_blade_where_oil_lies_and_only_once() {
    let mut w = empty();
    w.lab_pour(Stuff::Oil, 9.5, 6.5);
    let mut b = Bot::with(true, &[Piece::Dip]);
    for _ in 0..300 { let i = b.play(&w); w.step(&i); }
    assert_eq!(w.player.gear.bound.coats[0], None, "nobody there has iron to strike a spark on");
    idlers(&mut w, 1, true);
    let mut b = Bot::with(true, &[Piece::Dip]);
    plays(&mut w, &mut b, 6., "dip", |w| w.player.gear.bound.coats[0].is_some_and(|c| c.stuff == Stuff::Oil));
    w.events.clear();
    for _ in 0..600 { let i = b.play(&w); w.step(&i); }
    assert_eq!(heard(&w, Ev::Bound) + heard(&w, Ev::Swing), 0);
}
#[test]
fn it_does_not_dip_iron_in_what_eats_it_for_nothing() {
    let mut w = empty();
    w.lab_pour(Stuff::Bile, 9.5, 7.);
    let mut b = Bot::with(true, &[Piece::Dip]);
    for _ in 0..300 { let i = b.play(&w); w.step(&i); }
    assert_eq!(w.player.gear.bound.coats[0], None);
}

// ---------------------------------------------------------------- iron and glass
#[test]
fn a_dull_blade_and_a_cracked_lantern_go_to_the_coals() {
    let mut w = empty();
    w.lab_gear(0.6, false, true);
    w.player.ether = 60.;
    let mut b = Bot::with(true, &[Piece::Whet]);
    plays(&mut w, &mut b, 8., "whet", |w| w.player.gear.dull[0] == 0. && !w.player.gear.cracked);
    for _ in 0..300 { let i = b.play(&w); w.step(&i); }
    assert_eq!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Brazier && t.on).count(), 2, "and it has not snuffed them");
}
#[test]
fn it_goes_for_plates_that_lie_about() {
    let mut w = empty();
    w.lab_gear(0., true, false);
    at(&mut w, 3.5, 3.5);
    w.step(&Input { drop_key: true, ..Default::default() });
    assert!(w.player.gear.plates.is_none());
    at(&mut w, 14.5, 10.5);
    does(&mut w, Piece::Suit, 12., |w| w.player.gear.armour() > 0.9);
}

// ---------------------------------------------------------------- powers
#[test]
fn it_stills_fire_at_its_feet() {
    let mut w = empty();
    for x in [8.5, 9.5, 10.5] { w.lab_light(x, 8.5); }
    for _ in 0..20 { w.step(&Input::default()); }
    w.player.ether = 50.;
    does(&mut w, Piece::Set, 1., |w| w.fires.iter().all(|f| f.fuel <= 0.));
    assert!(w.player.ether < 40.);
}
#[test]
fn it_stills_slag() {
    let mut w = empty();
    w.lab_pour(Stuff::Slag, 9.5, 8.6);
    w.player.ether = 50.;
    does(&mut w, Piece::Set, 1., |w| !w.pools.cells.iter().any(|c| c.stuff == Stuff::Slag));
}
#[test]
fn it_stops_a_fuse_it_cannot_outrun() {
    let mut w = empty();
    w.player.ether = 50.;
    w.lab_bomb(9.5, 7.5);
    does(&mut w, Piece::Set, 0.3, |w| w.floor.things.iter().any(|t| t.kind == ThingKind::Bomb && !t.on));
    assert_eq!(heard(&w, Ev::Boom), 0);
}
#[test]
fn it_makes_his_iron_brittle_and_has_it_off_him() {
    let mut w = empty();
    let id = w.lab_guard(9.5, 5., true);
    { let m = w.mobs.last_mut().unwrap(); m.set(Mode::Chase); (m.hp, m.max_hp) = (12, 12); }
    w.player.ether = 60.;
    let clad = w.mobs[0].armour();
    plays(&mut w, &mut Bot::with(true, &[Piece::Set, Piece::Draw]), 5., "set and draw", |w| w.events.iter().filter(|e| e.kind == Ev::Worked).any(|e| e.n == 1.));
    assert!(w.events.iter().any(|e| e.kind == Ev::Worked && e.n == 0.));
    assert!(w.mobs.iter().find(|m| m.id == id).unwrap().armour() < clad - 0.3);
}
#[test]
fn it_freezes_a_door_on_who_comes_after_it() {
    let mut w = World::lab_door(1, Biome::Timber);
    let a = w.player.face;
    w.player.weapons = vec![Weapon::Sword];
    w.player.weapon = Weapon::Sword;
    w.player.ether = 60.;
    let c = w.floor.doors.iter().filter(|d| d.kind == DoorKind::Door).map(|d| d.center()).min_by(|p, q| (p.0 - w.player.x).hypot(p.1 - w.player.y).total_cmp(&(q.0 - w.player.x).hypot(q.1 - w.player.y))).unwrap();
    w.lab_beast(MobKind::Warden, c.0 + a.cos() * 2.5, c.1 + a.sin() * 2.5);
    w.mobs.last_mut().unwrap().set(Mode::Chase);
    does(&mut w, Piece::Set, 1.5, |w| (0..w.floor.doors.len()).any(|k| w.iced(k)));
}
#[test]
fn it_calls_a_gem_across_spikes() {
    let mut w = empty();
    let i = w.floor.add_thing(ThingKind::Gem, 9.5, 5., 0).id;
    for x in 3..16 { w.floor.add_thing(ThingKind::Spikes, x as f32 + 0.5, 7.5, 0); }
    w.player.ether = 40.;
    does(&mut w, Piece::Draw, 5., |w| w.floor.things[i].gone);
    assert!(w.player.y > 8. && heard(&w, Ev::SpikesArm) == 0 && w.player.ether < 33.);
}
#[test]
fn it_mends_its_plates_and_its_lantern_and_nothing_else() {
    let mut w = empty();
    w.lab_gear(0., true, true);
    w.lab_guard(9.5, 8.5, false);
    for _ in 0..600 { let y = w.player.y; let m = &mut w.mobs[0]; (m.x, m.y, m.face) = (9.5, y - 1., 1.57); if m.mode != Mode::Windup && m.mode != Mode::Attack { m.set(Mode::Windup); } w.step(&Input { aim: Some(-1.57), ..Default::default() }); if w.player.gear.armour() < 0.5 { break; } }
    w.mobs.clear();
    let left = w.player.gear.armour();
    assert!(left > 0. && left < 0.67, "{left}");
    for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Brazier) { t.on = false; }
    w.lab_store(Stuff::Iron, STORE_HOLDS);
    w.player.ether = 60.;
    does(&mut w, Piece::Mend, 8., |w| !w.player.gear.cracked && w.player.gear.armour() > left + 0.2);
    assert!(w.player.ether < 30.);
}
/// A power that finds nothing is a wasted second, and one that is not needed is wasted ether.
#[test]
fn with_nothing_to_do_it_does_nothing() {
    let mut w = empty();
    w.player.ether = 90.;
    let mut b = Style::Tinkerer.player();
    b.habits.has.retain(|p| *p != Piece::Break);
    w.player.items.clear();
    for _ in 0..1200 { let i = b.play(&w); w.step(&i); }
    assert_eq!((heard(&w, Ev::Worked), heard(&w, Ev::Deny), heard(&w, Ev::Swing)), (0, 0, 0));
    assert!(w.player.ether >= 90.);
}
