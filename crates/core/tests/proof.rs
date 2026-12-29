//! What a second reading found wrong: one check for each, the smallest that would have caught it.

use gem_core::map::{Biome, DoorKind, MobKind, Room, RoomKind, SOLID, ThingKind};
use gem_core::powers::Power;
use gem_core::*;
use gem_matter::Stuff;

const UP: f32 = -std::f32::consts::FRAC_PI_2;
fn step(w: &mut World, i: Input) { w.player.lives = 9; let aim = i.aim.or(Some(w.player.face)); w.step(&Input { aim, ..i }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn at(w: &mut World, x: f32, y: f32, face: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.face) = (x, y, x, y, face); }
fn empty() -> World { let mut w = World::lab(5); w.mobs.clear(); at(&mut w, 9.5, 8.5, UP); w }
fn swing(w: &mut World) { for k in 0..80 { step(w, Input { attack: k == 0, ..Default::default() }); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
/// A tap on the button; `then` happens just before it comes up.
fn cast(w: &mut World, p: Power, then: impl FnOnce(&mut World)) {
    w.player.craft.power = p;
    w.player.ether = 50.;
    for _ in 0..3 { step(w, Input { power: true, ..Default::default() }); }
    then(w);
    w.events.clear();
    step(w, Input::default());
}
fn gems(w: &World) -> usize { w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem && !t.gone).count() }

#[test]
fn a_frozen_door_that_is_blown_in_can_be_walked_through() {
    let mut w = World::lab_door(1, Biome::Timber);
    cast(&mut w, Power::Set, |_| {});
    let i = (0..w.floor.doors.len()).find(|i| w.iced(*i)).expect("it is frozen");
    let ((cx, cy), (x, y, face)) = (w.floor.doors[i].center(), (w.player.x, w.player.y, w.player.face));
    // Out of the way of it, back along the line.
    w.lab_bomb(x * 0.25 + cx * 0.75, y * 0.25 + cy * 0.75);
    wait(&mut w, 0.6);
    assert!(w.floor.doors[i].broken && !w.iced(i));
    at(&mut w, x, y, face);
    let (s, c) = face.sin_cos();
    for _ in 0..90 { step(&mut w, Input { mx: c, my: s, ..Default::default() }); }
    assert!((w.player.x - x) * c + (w.player.y - y) * s > 2.4, "stopped by nothing at {} {}", w.player.x, w.player.y);
}

/// A slime full of bile, struck once with something on the edge.
fn cuts_bile(on: Stuff) -> World {
    let mut w = empty();
    w.lab_pour(Stuff::Bile, 9.5, 7.3);
    w.lab_beast(MobKind::Slime, 9.5, 7.3);
    wait(&mut w, 1.);
    let m = &mut w.mobs[0];
    (m.x, m.y, m.hp, m.max_hp) = (9.5, 7.3, 40, 40);
    w.lab_edge(on);
    at(&mut w, 9.5, 8.5, UP);
    let sap = w.mobs[0].sap();
    assert_eq!(sap, Some(Stuff::Bile));
    swing(&mut w);
    assert!(saw(&w, Ev::Shed), "it was cut");
    w
}
#[test]
fn bile_eats_iron_and_not_what_is_over_it() {
    assert!(cuts_bile(Stuff::Gem).player.gear.bound.edges[0].is_some(), "jelly is not as hard as iron");
    assert!(cuts_bile(Stuff::Oil).player.blade_lit_until == 0., "nor does it strike sparks");
}

#[test]
fn hot_iron_that_is_struck_off_is_still_hot() {
    let mut w = empty();
    w.lab_guard(9.5, 7.3, true);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (40, 40);
    w.lab_light(9.5, 7.3);
    at(&mut w, 3.5, 10.5, UP);
    for _ in 0..240 { let m = &mut w.mobs[0]; (m.x, m.y) = (9.5, 7.3); m.set(Mode::Stagger); m.timer = 9.; step(&mut w, Input::default()); }
    w.fires.clear();
    at(&mut w, 9.5, 8.5, UP);
    for k in 0..40 {
        let m = &mut w.mobs[0];
        (m.x, m.y) = (9.5, 7.3);
        m.set(Mode::Stagger);
        m.timer = 9.;
        step(&mut w, Input { attack: k == 0, ..Default::default() });
        if !saw(&w, Ev::Shed) { continue; }
        // What came off in this very step, which is not what fell off somewhere else because its strap burnt.
        let off: Vec<f32> = w.grains.iter().filter(|g| g.stuff == Stuff::Iron && g.t < 0.02).map(|g| g.heat).collect();
        let hot = off.iter().filter(|h| (0.1..0.8).contains(*h)).count();
        assert!(off.len() > 20 && hot * 2 > off.len(), "{hot} of {}", off.len());
        return;
    }
    panic!("it was struck");
}

#[test]
fn a_banner_burns_and_the_pillar_under_it_stands_in_the_way() {
    let mut w = empty();
    let i = w.lab_pillar(8.5, 7.5);
    w.floor.add_thing(ThingKind::Banner, 8.5, 7.02, 0);
    let on = w.floor.idx(8.5, 7.5);
    w.floor.flags[on] |= SOLID;
    at(&mut w, 3.5, 10.5, UP);
    w.lab_light(8.5, 7.5);
    wait(&mut w, 12.);
    assert!(w.floor.things.iter().any(|t| t.kind == ThingKind::Banner && t.gone), "it burnt");
    assert!(!w.floor.things[i].gone && w.floor.flags[on] & SOLID != 0);
}

#[test]
fn a_burning_blade_breaks_an_urn() {
    let mut w = empty();
    let i = w.floor.add_thing(ThingKind::Urn, 9.5, 7.6, 0).id;
    for _ in 0..4 { w.lab_blade(); at(&mut w, 9.5, 8.5, UP); swing(&mut w); }
    assert!(w.floor.things[i].gone);
}

#[test]
fn a_fire_lit_with_the_blade_is_the_players_own() {
    let mut w = empty();
    w.lab_pour(Stuff::Oil, 9.5, 7.5);
    w.lab_blade();
    for k in 0..60 { step(&mut w, Input { attack: k == 0, pitch: -0.9, ..Default::default() }); if !w.fires.is_empty() { break; } }
    let f = w.fires.first().expect("the oil is lit");
    assert_eq!(w.lit_by(f.x, f.y), blame::Spark::You);
}

#[test]
fn a_thief_that_is_shaken_drops_what_it_took() {
    let mut w = empty();
    w.lab_beast(MobKind::Cutpurse, 9.5, 6.8);
    let (had, id) = (gems(&w), w.mobs[0].id);
    cast(&mut w, Power::Set, |w| { let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); (m.gone, m.x, m.y) = (false, 9.5, 6.8); m.set(Mode::Carry); });
    assert_eq!(gems(&w), had + 1);
    assert_eq!(w.mobs.iter().find(|m| m.id == id).unwrap().mode, Mode::Stagger, "it needs a moment");
}

#[test]
fn what_set_does_to_growth_is_paid_for() {
    let mut w = empty();
    for x in [9.3, 9.5, 9.7] { w.lab_pour(Stuff::Creeper, x, 7.); }
    let grown = w.growth.cells.len();
    assert!(grown > 0);
    cast(&mut w, Power::Set, |_| {});
    assert!(w.growth.cells.len() < grown);
    assert!(saw(&w, Ev::Worked) && w.player.ether < 50.);
}

#[test]
fn nothing_small_sets_off_a_snare() {
    for k in [MobKind::Rat, MobKind::Louse, MobKind::Stoat, MobKind::Bonehand] {
        let mut w = empty();
        at(&mut w, 3.5, 10.5, UP);
        let i = w.floor.add_thing(ThingKind::Snare, 9.5, 5.5, 0).id;
        w.lab_beast(k, 9.5, 5.5);
        w.mobs[0].set(Mode::Wander);
        step(&mut w, Input::default());
        assert_eq!(w.floor.things[i].gone, k == MobKind::Bonehand, "{k:?}");
    }
}

#[test]
fn a_mended_door_that_is_struck_again_is_seen_to_be() {
    let mut w = World::lab_door(1, Biome::Timber);
    for _ in 0..3 { swing(&mut w); if !w.building.leaves.is_empty() { break; } let (s, c) = w.player.face.sin_cos(); w.player.x += c * 0.5; w.player.y += s * 0.5; }
    swing(&mut w);
    let old = w.building.leaves.first().expect("it was struck").body.rev;
    for s in [Stuff::Wood, Stuff::Iron, Stuff::Bone] { w.lab_store(s, 600); }
    cast(&mut w, Power::Mend, |_| {});
    assert!(saw(&w, Ev::Worked), "{}", w.notice);
    swing(&mut w);
    let l = w.building.leaves.first().expect("and again");
    assert!(l.body.rev > old && l.body.changed(old).next().is_some(), "{} after {old}", l.body.rev);
}

#[test]
fn what_was_on_its_way_to_the_store_arrives_on_the_next_floor() {
    let mut w = World::new(3, data::Delver::ALL[0]);
    w.player.gems = 90;
    let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).unwrap().clone();
    // From its front, looking at it: from beside it something else may be nearer to the hand.
    let (px, py) = (s.x + s.out().0 * 0.85, s.y + s.out().1 * 0.85);
    at(&mut w, px, py, (s.y - py).atan2(s.x - px));
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.to_lowercase().contains("go down")), "{:?}", w.prompt);
    let mut g = w.grain_for_tools(Stuff::Wood);
    (g.x, g.y, g.mind) = (px + 3., py, ether::Mind::Reel);
    w.grains.push(g);
    step(&mut w, Input { use_: true, ..Default::default() });
    assert_eq!(w.depth, 2, "{:?}", w.prompt);
    assert_eq!(w.player.craft.store.of(Stuff::Wood), 1);
}

#[test]
fn nobody_hunts_in_any_room_of_the_lab() {
    let mut w = World::lab_room(5, made::Made::Cistern);
    w.alarm = tuning::ALARM_MAX;
    wait(&mut w, 1.);
    assert_eq!(w.heat, 0.);
}

#[test]
fn a_mended_clockwork_guard_is_wound_up_again() {
    let mut w = empty();
    w.lab_beast(MobKind::Clockwork, 9.5, 7.2);
    let m = &mut w.mobs[0];
    m.strip(&[gem_matter::Zone::ArmL]);
    m.body.spent = 1e6;
    let id = m.id;
    assert_eq!(m.filled(), 0.);
    cast(&mut w, Power::Mend, |w| { let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); (m.x, m.y) = (9.5, 7.2); });
    assert!(saw(&w, Ev::Worked), "{}", w.notice);
    assert!(w.mobs.iter().find(|m| m.id == id).unwrap().filled() > 0.9);
}

#[test]
fn set_stops_a_rat_for_a_moment() {
    let mut w = empty();
    w.lab_beast(MobKind::Rat, 9.5, 7.);
    cast(&mut w, Power::Set, |w| (w.mobs[0].x, w.mobs[0].y) = (9.5, 7.));
    let at = (w.mobs[0].x, w.mobs[0].y);
    for _ in 0..20 { step(&mut w, Input { mx: 0., my: 0.2, ..Default::default() }); }
    assert_eq!((w.mobs[0].x, w.mobs[0].y), at);
    wait(&mut w, 5.);
    assert_ne!(w.mobs[0].mode, Mode::Stagger);
}

/// Whatever has been done to a floor before anybody comes down to it.
#[test]
fn what_is_solid_stands_in_the_way_on_every_floor() {
    for s in gem_asked::seeds(60) { for d in 1..=3 {
        let w = World::lab_on(map::Floor::generate(s.wrapping_mul(0x9e37_79b1), d, map::Options::default()));
        for t in w.floor.things.iter().filter(|t| t.solid && !t.gone) { assert!(w.floor.flags[w.floor.idx(t.x, t.y)] & SOLID != 0, "seed {s} floor {d}: {:?} at {} {}", t.kind, t.x, t.y); }
    } }
}

#[test]
fn what_came_down_before_a_scene_was_kept_does_not_come_down_again() {
    let normal = gem_core::scene::Place::Kind(gem_core::map::RoomKind::Normal);
    let has = |w: &World, k: ThingKind| w.floor.things.iter().any(|t| t.kind == k);
    let (seed, mut w) = (1..40).map(|s| (s, World::lab_at(s, normal))).find(|(_, w)| has(w, ThingKind::Boards) && has(w, ThingKind::Post) && has(w, ThingKind::Cleat)).expect("a floor with one of each");
    for t in &mut w.floor.things { if matches!(t.kind, ThingKind::Boards | ThingKind::Post | ThingKind::Cleat) { t.gone = true; } }
    // Beside a pillar that still stands one slab goes after the other: so long as one is on its way it is not over.
    for _ in 0..20 { wait(&mut w, 1.); if saw(&w, Ev::RoofFall) && w.building.falls.is_empty() { break; } }
    assert!(saw(&w, Ev::RoofFall) && w.building.falls.is_empty(), "it all came down once");
    let down = w.floor.opened.len();
    wait(&mut w, 6.);
    assert!(w.building.falls.is_empty() && w.floor.opened.len() == down, "and that was all of it");
    let text = w.lab_text(seed, normal);
    let (mut v, ..) = World::lab_read(&text).unwrap();
    let ground = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Boards).map(|t| w.floor.ground[w.floor.idx(t.x, t.y)]).collect::<Vec<_>>();
    assert_eq!((ground(&v), &v.floor.opened), (ground(&w), &w.floor.opened));
    wait(&mut v, 6.);
    assert!(!saw(&v, Ev::RoofFall) && !saw(&v, Ev::Creak) && ground(&v) == ground(&w));
}

/// Holds the player still for so long, and says everything that was said to them.
fn told(w: &mut World, s: f32) -> Vec<String> {
    let (x, y, mut all) = (w.player.x, w.player.y, vec![w.notice.clone()]);
    for _ in 0..(s * 60.) as u32 { (w.player.safe_until, w.player.x, w.player.y) = (f32::MAX, x, y); step(w, Input::default()); if all.last() != Some(&w.notice) { all.push(w.notice.clone()); } }
    all
}
/// Puts the player at a place, or in a room that has nothing to do with it.
fn hears_of(w: &mut World, near: bool, (x, y): (f32, f32)) {
    w.mobs.clear();
    let f = &w.floor;
    let far = |r: &Room| (r.x as f32 + r.w as f32 / 2. - x).hypot(r.y as f32 + r.h as f32 / 2. - y);
    let r = f.rooms.iter().filter(|r| !matches!(r.kind, RoomKind::Secret | RoomKind::Vault | RoomKind::Arena | RoomKind::Trap)).max_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    assert!(far(r) > 18., "nothing on this floor is far off");
    let r = r.id;
    let i = (0..f.tiles.len()).find(|i| f.room_at[*i] == r as i16 && f.tiles[*i].open() && f.flags[*i] & SOLID == 0).unwrap() as i32;
    let to = if near { (x, y) } else { ((i % f.w) as f32 + 0.5, (i / f.w) as f32 + 0.5) };
    at(w, to.0, to.1, 0.);
    w.player.room = w.floor.room_of(to.0, to.1);
    w.notice.clear();
}

#[test]
fn nobody_is_told_of_what_happens_far_off() {
    use gem_core::made::Made;
    for near in [true, false] {
        let mut w = World::lab_room(5, Made::Sluice);
        let g = w.floor.things.iter().find(|t| gem_core::store::behind(t) == Some(Stuff::Water)).unwrap().clone();
        let o = g.out();
        hears_of(&mut w, near, (g.x + o.0 * 0.8, g.y + o.1 * 0.8));
        w.lab_open(g.id);
        let all = told(&mut w, 20.);
        assert!(w.stores.iter().any(|s| s.gate == g.id && s.left < 100.), "it ran");
        assert_eq!(all.iter().any(|l| l.starts_with("The wall shudders")), near, "{all:?}");
        assert!(near || !all.iter().any(|l| l.contains("has got as far as")), "{all:?}");

        let mut w = World::lab_room(5, Made::Smithy);
        let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Forge && t.on).unwrap().clone();
        let r = w.floor.room_of(t.x, t.y);
        let by = (0..w.floor.tiles.len()).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).find(|p| w.floor.room_of(p.0, p.1) == r && w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0 && (p.0 - t.x).hypot(p.1 - t.y) > 2.).unwrap();
        hears_of(&mut w, near, by);
        w.floor.rooms[t.room].visited = true;
        for _ in 0..60 { w.lab_pour(Stuff::Water, t.x, t.y); }
        let all = told(&mut w, 8.);
        assert!(!w.floor.things[t.id].on, "it is out");
        assert_eq!(all.iter().any(|l| l.starts_with("The forge goes out")), near, "{all:?}");
    }
    let mut lines = [0; 2];
    for seed in gem_asked::among(1..12) { for near in [true, false] {
        let mut w = World::new(seed, data::Delver::ALL[0]);
        let Some(d) = w.floor.doors.iter().find(|d| d.kind == DoorKind::Door && !d.locked && !d.barred).cloned() else { continue };
        let (x, y) = d.center();
        hears_of(&mut w, near, (x, y));
        for k in -3..=3 { for _ in 0..3 { w.lab_pour(Stuff::Oil, x + k as f32, y); w.lab_pour(Stuff::Oil, x, y + k as f32); } }
        for p in [(2., 0.), (0., 2.)] { w.lab_light(x + p.0, y + p.1); }
        lines[near as usize] += told(&mut w, 15.).iter().filter(|l| l.starts_with("The door is alight") || l.starts_with("The fire is through")).count();
    } }
    assert!(lines[0] == 0, "{lines:?}");
    if gem_asked::all("how many there are of all the seeds") { assert!(lines[1] > 0, "{lines:?}"); }
}

/// What a bomb makes of a thing is that thing, once: not a grain more lies there than it was made of.
#[test]
fn a_bomb_makes_nothing_out_of_nothing() {
    use gem_matter::Figure;
    // The lab has things of its own that the bomb reaches, so it is asked with and without one more.
    let pieces = |thing: Option<ThingKind>| {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.step(&Input::default());
        // A barrel has nothing in it that runs, or that would be asked about too; and a gem that was in it is no piece of it.
        if let Some(k) = thing { w.floor.add_thing(k, 8.5, 7.5, 0).n = 3; }
        (w.player.x, w.player.y) = (3.5, 10.5);
        w.lab_bomb(7.5, 7.5);
        (0..60).map(|_| { w.player.lives = 9; w.step(&Input::default()); w.lost.iter().filter(|l| l.shard.is_some() && l.goods().is_none()).map(|l| l.body.left).sum::<u32>() }).max().unwrap()
    };
    let alone = pieces(None);
    for (kind, of) in [(ThingKind::Barrel, Figure::Barrel), (ThingKind::Crate, Figure::Crate), (ThingKind::Table, Figure::Table), (ThingKind::Urn, Figure::Urn)] {
        let (more, made) = (pieces(Some(kind)) - alone, gem_matter::plan(of).slots.len() as u32);
        assert!(more > 0 && more <= made, "{kind:?}: {more} grains in pieces of a thing of {made}");
    }
}
