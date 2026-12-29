//! The codex says a thing once it has been seen and not before, and what it says would work does.

use gem_core::appetite::{APPETITES, Food};
use gem_core::codex::{Done, Place, Trait, Would, makeup};
use gem_core::learn::Learnt;
use gem_core::map::{MobKind, ThingKind};
use gem_core::tries::MOBS;
use gem_core::*;
use gem_matter::{Can, Stuff, Zone};

const UP: Option<f32> = Some(-std::f32::consts::FRAC_PI_2);
fn room() -> World { let mut w = World::lab(5); w.mobs.clear(); w.player.safe_until = 0.; (w.player.x, w.player.y) = (9.5, 9.5); w }
fn play(w: &mut World, l: &mut Learnt, s: f32, i: Input) { for k in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { attack: i.attack && k == 0, ..i }); l.watch(w); w.events.clear(); } }
fn wait(w: &mut World, l: &mut Learnt, s: f32) { play(w, l, s, Input { aim: UP, ..Default::default() }); }
/// Stands still and takes it.
fn dummy(w: &mut World, x: f32, y: f32, clad: bool) { w.lab_guard(x, y, clad); let m = w.mobs.last_mut().unwrap(); m.set(Mode::Stagger); (m.timer, m.hp, m.max_hp) = (99., 90, 90); }

/// Looking at the floor so far off.
fn down(far: f32) -> f32 { -((tuning::EYE_H - 0.1) / far).atan() }
fn lay(w: &mut World, s: Stuff, x: f32, y: f32, worth: f32) { let mut g = w.grain_for_tools(s); (g.x, g.y, g.h, g.worth) = (x, y, 0.05, worth); w.grains.push(g); }

/// Does the one thing that shows a stuff doing it, and says how long that takes to see.
fn show(w: &mut World, l: &mut Learnt, s: Stuff, t: Trait) {
    let still = Input { aim: UP, ..Default::default() };
    match (t, s) {
        (Trait::Fire, _) if s.row().flow.is_some() => { w.lab_light(9.5, 6.5); wait(w, l, 1.5); }
        (Trait::Fire, Stuff::Creeper | Stuff::Fungus) => { w.lab_light(9.5, 6.5); wait(w, l, 1.5); }
        // Loose, it lies under the roof and out of the fire. In its vein, once somebody has been at that, it stays where the fire is.
        (Trait::Fire, _) if s.rises() => {
            let i = w.floor.add_thing(ThingKind::Ore, 9.5, 6.5, 0).id;
            (w.floor.things[i].n, w.player.x, w.player.y, w.player.ready_at) = (3, 9.5, 7.6, 0.);
            play(w, l, 0.8, Input { attack: true, pitch: -0.2, ..still });
            wait(w, l, 1.);
            assert!(!l.knows(s, t), "{s:?} has not been near a fire");
            for _ in 0..20 { if l.knows(s, t) { break; } w.lab_pour(Stuff::Oil, 9.5, 6.5); w.lab_light(9.5, 6.5); wait(w, l, 2.); }
            println!("{s:?} in a fire: heat {:?}", w.props.iter().map(|p| p.body.skin.iter().map(|s| s.heat).max()).max());
        }
        // Whatever it is, as loose grains in a fire.
        (Trait::Fire, _) => {
            // There is no room for any in the bag, or it would go there.
            w.lab_store(s, 9999);
            for k in 0..40 { lay(w, s, 9.3 + k as f32 * 0.01, 6.5, 0.); }
            wait(w, l, 1.);
            assert!(!l.knows(s, t), "{s:?} has not been near a fire");
            w.lab_light(9.5, 6.5);
            wait(w, l, 3.);
        }
        (Trait::Sears, Stuff::Ember) => { w.lab_light(9.5, 6.5); wait(w, l, 1.); }
        (Trait::Sears, _) => { w.lab_pour(Stuff::Oil, 9.5, 6.5); w.lab_pour(s, 9.5, 6.5); wait(w, l, 1.); w.lab_pour(s, 10.5, 6.5); wait(w, l, 2.); }
        (Trait::Carries, _) => {
            w.equip(Weapon::Pistol);
            (w.player.x, w.player.y, w.player.charges, w.player.ether, w.player.ready_at) = (9.5, 9., 0, 60., 0.);
            play(w, l, 0.3, Input { attack: true, pitch: down(2.5), ..still });
        }
        (Trait::Slick, _) => { (w.player.x, w.player.y) = (9.5, 7.2); play(w, l, 0.6, Input { my: -1., ..still }); }
        (Trait::Hushes, _) => { (w.player.x, w.player.y) = (9.5, 7.2); play(w, l, 0.6, Input { my: -1., ..still }); }
        (Trait::Freezes, _) => { w.lab_wisp(9.5, 6.5); wait(w, l, 6.); }
        // Water enough about it and it would burst first; it has lain here dry.
        // It is only found where something slaked.
        (Trait::Bakes, Stuff::Lime) => {
            w.lab_pour(Stuff::Quicklime, 9.5, 6.5);
            wait(w, l, 1.);
            for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 6.5); wait(w, l, 4.); }
            // Slag would only set in what is left of the water.
            wait(w, l, 60.);
            // No fire on the floor is hot enough for it, but slag is that lies against it.
            for _ in 0..180 { if l.knows(s, t) { break; } w.lab_pour(Stuff::Slag, 9.5, 6.5); wait(w, l, 1.); }
        }
        (Trait::Bakes, Stuff::Limestone) => {
            // A kiln needs sustained heat. Keep slag against the stone until it calcines.
            for _ in 0..180 { if l.knows(s, t) { break; } w.lab_pour(Stuff::Slag, 9.5, 6.5); wait(w, l, 1.); }
        }
        (Trait::Bakes, _) => for _ in 0..40 { if l.knows(s, t) { break; } w.lab_pour(Stuff::Oil, 9.5, 5.3); w.lab_light(9.5, 5.5); wait(w, l, 2.); },
        (Trait::Melts, _) => { w.lab_light(9.5, 5.5); wait(w, l, 15.); }
        // Something it does not grow on, or it would be gone before it had lain.
        (Trait::Stills, _) => { w.lab_store(Stuff::Stone, 9999); for k in 0..60 { lay(w, Stuff::Stone, 9.4 + k as f32 * 0.003, 6.5, 0.); } wait(w, l, 4.); }
        (Trait::Shines | Trait::Runs | Trait::Heaps, _) => wait(w, l, 1.),
        // It has no air of its own: something has to burn over it.
        (Trait::Airs, Stuff::Quicksilver) => for _ in 0..20 { if l.knows(s, t) { break; } w.lab_pour(Stuff::Oil, 9.5, 6.5); w.lab_light(9.5, 6.5); wait(w, l, 1.); },
        (Trait::Airs, _) => { w.lab_gas(s, 9.5, 6.5, 1., 0.5); wait(w, l, 0.3); }
        (Trait::Cracks, _) => {
            let who = MOBS.into_iter().filter(|k| ether::parts(*k)).max_by_key(|k| gem_matter::plan(ether::figure(*k)).slots.iter().filter(|p| p.stuff == s).count()).unwrap();
            w.lab_beast(who, 9.5, 6.5);
            let m = w.mobs.last_mut().unwrap();
            m.set(Mode::Stagger);
            // Enough to live through all of it, and not so much that a blow takes four grains off the tip of an arm.
            (m.timer, m.hp, m.max_hp) = (99., 90, 90);
            let hold = |w: &mut World| if let Some(m) = w.mobs.last_mut() { m.set(Mode::Stagger); (m.timer, m.x, m.y) = (99., 9.5, 6.5); };
            // A light blow goes into it and cracks nothing.
            assert!(Weapon::Sword.info().damage < s.row().cracks && Weapon::Pistol.info().damage >= s.row().cracks);
            w.equip(Weapon::Sword);
            (w.player.x, w.player.y, w.player.ready_at) = (9.5, 7.7, 0.);
            // It may have it on in some places only: up and down until one is met.
            for k in 0..12 { if l.knows(s, Trait::Blade) { break; } hold(w); w.player.ready_at = 0.; play(w, l, 0.8, Input { attack: true, pitch: 0.2 - k as f32 * 0.1, ..still }); }
            assert!(l.knows(s, Trait::Blade) && !l.knows(s, t), "{s:?} on {who:?}: {:?}", l.did);
            w.equip(Weapon::Pistol);
            (w.player.x, w.player.y, w.player.charges, w.player.ready_at) = (9.5, 9., 9, 0.);
            for k in 0..12 { if l.knows(s, t) { break; } hold(w); (w.player.ready_at, w.player.charges) = (0., 9); play(w, l, 0.8, Input { attack: true, pitch: 0.1 - k as f32 * 0.05, ..still }); }
        }
        (Trait::Hones, _) => { w.equip(Weapon::Sword); w.lab_store(s, 900); w.floor.add_thing(ThingKind::Anvil, 9.5, 6.5, 0); w.player.x = 9.5; w.player.y = 7.4; for k in 0..60 { w.player.lives = 9; w.step(&Input { use_: k % 20 == 10, pitch: -0.4, ..still }); l.watch(w); w.events.clear(); } }
        (Trait::Blade | Trait::Ball, _) => {
            let ball = t == Trait::Ball;
            w.equip(if ball { Weapon::Pistol } else { Weapon::Sword });
            let far = if ball { 2.5 } else { 1.1 };
            // On somebody made of it, or in a piece of furniture, or a wall, or on what grows over that.
            match s {
                Stuff::Bark => {
                    *w = World::lab_roots(5);
                    w.player.safe_until = 0.;
                    w.equip(Weapon::Sword);
                    // One at the height of a chest, from its own side of the wall.
                    let b = w.roots.runs.iter().filter(|r| r.f == gem_matter::Figure::Root).flat_map(|r| r.way[1..7].iter()).find(|b| b.out.2.abs() < 0.5 && (0.8..1.5).contains(&b.at.2)).copied().expect("a root on a wall");
                    (w.player.x, w.player.y, w.player.ready_at) = (b.at.0 + b.out.0 * 0.8, b.at.1 + b.out.1 * 0.8, 0.);
                    play(w, l, 0.8, Input { attack: true, aim: Some((-b.out.1).atan2(-b.out.0)), pitch: ((b.at.2 - (tuning::EYE_H - 0.1)) / 0.8).atan(), ..still });
                    return;
                }
                // A wall of it, and of lime what lies between its stones: wherever along it, high or low, a blow comes down on some.
                Stuff::Brick | Stuff::Lime => {
                    *w = World::lab_walls(5, if s == Stuff::Brick { map::Biome::Cistern } else { map::Biome::Stone }, 1);
                    w.player.safe_until = 0.;
                    w.equip(if ball { Weapon::Pistol } else { Weapon::Sword });
                    let on = |k: usize| (8.1 + (k % 20) as f32 * 0.04, -((k / 20) as f32) * 0.05);
                    // A gun is lower than the eye that aims a blade.
                    let eye = tuning::EYE_H - if ball { 0.1 } else { 0. };
                    let k = (0..400).find(|k| { let (y, pitch) = on(*k); w.floor.shows_at(6.95, y, eye + pitch.tan() * 0.7, (-1, 0)) == s }).expect("there is some in reach");
                    let (y, pitch) = on(k);
                    (w.player.x, w.player.y, w.player.ready_at, w.player.charges) = (6.3, y, 0., 9);
                    play(w, l, 0.7, Input { attack: true, aim: Some(0.), pitch, ..still });
                    return;
                }
                // In a wall of timber some boards are gone, and it lies behind them: all along that wall, until a blow has met it.
                Stuff::Earth => {
                    *w = World::lab_walls(5, map::Biome::Timber, 1);
                    w.player.safe_until = 0.;
                    w.equip(if ball { Weapon::Pistol } else { Weapon::Sword });
                    let eye = tuning::EYE_H - if ball { 0.1 } else { 0. };
                    let spots: Vec<_> = (0..480).map(|k| (7.2 + (k % 48) as f32 * 0.1, 0.1 - (k / 48) as f32 * 0.08)).filter(|(y, pitch)| w.floor.shows_at(6.95, *y, eye + pitch.tan() * 0.7, (-1, 0)) == s).collect();
                    assert!(!spots.is_empty(), "there is some in reach");
                    for (y, pitch) in spots.into_iter().step_by(5) {
                        if l.knows(s, t) { break; }
                        (w.player.x, w.player.y, w.player.ready_at, w.player.charges) = (6.3, y, 0., 9);
                        play(w, l, 0.7, Input { attack: true, aim: Some(0.), pitch, ..still });
                    }
                    return;
                }
                // The rock of a cave, high and low, until a blow meets the bed that was asked for.
                Stuff::Flint | Stuff::Limestone | Stuff::Sandstone | Stuff::Slate | Stuff::Coal | Stuff::Granite => {
                    let x = { let (rock, x, _) = World::lab_rock(s).unwrap_or_else(|| panic!("no cave has a wall of {s:?}")); *w = rock; x };
                    if ball { w.equip(Weapon::Pistol); w.player.x = x as f32 - 1.5; }
                    for k in 0..30 { if l.knows(s, t) { break; } (w.player.ready_at, w.player.charges) = (0., 9); play(w, l, 0.8, Input { attack: true, aim: Some(0.), pitch: if k == 0 { if ball { -0.16 } else { -0.395 } } else { 0.3 - (k % 10) as f32 * 0.1 }, ..still }); }
                    return;
                }
                Stuff::Iron | Stuff::Bone => { dummy(w, 9.5, 6.5, s == Stuff::Iron); (w.player.x, w.player.y) = (9.5, 6.5 + far); }
                Stuff::Wood => { let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Table).unwrap(); let (x, y) = (w.floor.things[i].x, w.floor.things[i].y); (w.player.x, w.player.y) = (x, y + far); }
                Stuff::Stone => { w.lab_pillar(9.5, 6.5); (w.player.x, w.player.y) = (9.5, 6.5 + far); }
                // What is in a wall is hewn out of it, and what grows on a bush is cut: whatever stands there with this in it.
                _ if s.row().flow.is_none() && s.row().grows.is_none() => {
                    let has = |kind: ThingKind, n: i32| { let o = map::Thing { kind, n, face: -1.6, ..w.floor.things[0].clone() }; props::stance(&o).is_some_and(|f| gem_matter::plan(f.0).slots.iter().any(|p| p.stuff == s)) };
                    let (kind, n) = [(ThingKind::Ore, 0), (ThingKind::Ore, 1), (ThingKind::Ore, 2), (ThingKind::Ore, 3), (ThingKind::Bush, 0), (ThingKind::Lodestone, 0)].into_iter().find(|o| has(o.0, o.1)).unwrap_or_else(|| panic!("nothing stands there with {s:?} in it"));
                    let i = w.floor.add_thing(kind, 9.5, 6.5, 0).id;
                    (w.floor.things[i].n, w.player.x, w.player.y) = (n, 9.5, 6.5 + far);
                    for k in 0..40 { if l.knows(s, t) { break; } (w.player.ready_at, w.player.charges) = (0., 9); play(w, l, 0.7, Input { attack: true, pitch: 0.1 - (k % 20) as f32 * 0.04, ..still }); }
                }
                _ => (w.player.x, w.player.y) = (9.5, 6.5 + far),
            }
            // What it holds may be in the way of the first of them.
            for _ in 0..8 { if l.knows(s, t) { break; } w.player.ready_at = 0.; play(w, l, 0.8, Input { attack: true, pitch: if s == Stuff::Ice { -0.8 } else { -0.2 }, ..still }); }
        }
    }
}

/// Every property that anything down there has is found out by having it happen, and by nothing less.
#[test]
fn a_property_is_known_once_it_has_been_seen_and_not_before() {
    let mut never = vec![];
    for s in Stuff::ALL { for t in Trait::ALL {
        if !t.of(s) { continue; }
        if !t.shows(s) { never.push((s, t)); continue; }
        let (mut w, mut l) = (room(), Learnt::default());
        if s.row().flow.is_some() || s.row().grows.is_some() { w.lab_pour(s, 9.5, 6.5); }
        // Light is seen as soon as it is, and so is a pool.
        if !matches!(t, Trait::Shines | Trait::Runs | Trait::Heaps) { wait(&mut w, &mut l, 0.4); }
        assert!(!l.knows(s, t), "{s:?} {t:?}, and nothing has happened");
        show(&mut w, &mut l, s, t);
        assert!(l.knows(s, t), "{s:?} {t:?}: {:?}", l.did);
        for (s, t) in &l.did { assert!(t.of(*s), "{s:?} does not {t:?}"); }
    } }
    println!("nobody can see: {never:?}");
    // Nothing but what runs, what cracks where no body has it, and how a blow goes into fireglass: that is only ever picked up.
    assert!(never.iter().all(|n| n.1 == Trait::Cracks || n.0 == Stuff::Fireglass && matches!(n.1, Trait::Blade | Trait::Ball) || n.0.row().flow.is_some() || !codex::there(n.0)), "{never:?}");
}

#[test]
fn a_creature_is_known_by_what_was_done_with_it() {
    let (mut w, mut l) = (room(), Learnt::default());
    wait(&mut w, &mut l, 0.2);
    assert!(l.beasts.is_empty() && l.lost.is_empty());
    dummy(&mut w, 9.5, 6.5, false);
    let k = MobKind::Bonehand;
    wait(&mut w, &mut l, 0.2);
    assert_eq!(l.beasts, [(k, Done::Seen)]);
    w.equip(Weapon::Sword);
    (w.player.x, w.player.y, w.player.ready_at) = (9.5, 7.6, 0.);
    play(&mut w, &mut l, 0.5, Input { attack: true, aim: UP, ..Default::default() });
    assert_eq!(l.beasts, [(k, Done::Seen), (k, Done::Struck), (k, Done::Cut)]);
    assert!(l.lost.is_empty(), "a scratch: {:?}", l.lost);
    w.mobs[0].strip(&[Zone::LegL, Zone::LegR]);
    wait(&mut w, &mut l, 0.1);
    assert_eq!(l.lost, [(k, Can::Walk)]);
    let m = &mut w.mobs[0];
    (m.hp, m.max_hp) = (1, 1);
    w.player.ready_at = 0.;
    play(&mut w, &mut l, 0.5, Input { attack: true, aim: UP, ..Default::default() });
    assert!(l.did(k, Done::Killed));
    assert!(!l.did(k, Done::Clad));
    dummy(&mut w, 9.5, 5.5, true);
    wait(&mut w, &mut l, 0.1);
    assert!(l.did(k, Done::Clad));
}

/// What eats what is seen by watching it eat: whoever wants anything that can be laid down for it gets some.
#[test]
fn a_dinner_is_seen_by_whoever_is_there() {
    for a in APPETITES {
        let (mut w, mut l) = (room(), Learnt::default());
        w.player.lamp_up = false;
        w.lab_beast(a.who, 9.5, 4.5);
        match a.food {
            Food::Pooled(s) | Food::Growing(s) => w.lab_pour(s, 9.5, 5.),
            Food::Lying(s) => for k in 0..80 { lay(&mut w, s, 9.4 + (k % 9) as f32 * 0.02, 5. + (k / 9) as f32 * 0.02, 0.1); },
            // Somebody who cannot run: whether it is caught is not asked here.
            Food::Beast(k) => { w.lab_beast(k, 9.5, 5.); let m = w.mobs.last_mut().unwrap(); m.set(Mode::Stagger); m.timer = 99.; }
        }
        (w.player.x, w.player.y) = (9.5, 9.5);
        assert!(l.ate.is_empty());
        for _ in 0..12 { if l.ate.contains(&(a.who, a.food)) { break; } wait(&mut w, &mut l, 1.); }
        assert!(l.ate.contains(&(a.who, a.food)), "{a:?}: {:?}", l.ate);
    }
}

#[test]
fn nothing_is_found_out_behind_a_wall() {
    let (mut w, mut l) = (room(), Learnt::default());
    (w.player.x, w.player.y) = (2.5, 11.4);
    for y in 2..12 { let i = (y * w.floor.w + 4) as usize; w.floor.tiles[i] = map::Tile::Wall; w.floor.flags[i] = map::SOLID | map::OPAQUE; }
    dummy(&mut w, 9.5, 6.5, true);
    w.lab_pour(Stuff::Oil, 9.5, 6.5);
    w.lab_light(9.5, 6.5);
    wait(&mut w, &mut l, 3.);
    assert_eq!(l, Learnt::default());
}

#[test]
fn where_a_thing_was_found_is_where_it_was() {
    let mut w = World::lab_room(3, made::Made::Oilstore);
    let mut l = Learnt::default();
    let r = w.player.room as usize;
    let here = Place::of(&w.floor, w.floor.room_of(w.player.x, w.player.y).max(0) as usize);
    wait(&mut w, &mut l, 1.);
    assert!(!l.found.is_empty(), "room {r}");
    for (s, p) in &l.found { assert!(here.contains(p), "{s:?} in {p:?}, and it is {here:?}"); assert!(l.stuffs.contains(s), "{s:?}"); }
}

#[test]
fn the_records_keep_all_of_it_and_old_ones_load() {
    let mut l = Learnt { told: vec!["page_lamp_oil".into()], ..Learnt::everything() };
    // A stuff is the same dinner however it is served.
    let mut once = vec![];
    for a in &l.ate { if !once.contains(a) { once.push(*a); } }
    l.ate = once;
    let r = Records { runs: 3, learnt: l, ..Default::default() };
    let text = r.to_text();
    assert_eq!(Records::from_text(&text), r, "{text}");
    assert!(!text.contains('\n'));
    // Before there was any of this. What two stuffs were seen to do to each other counts as having seen that they do.
    let old = Records::from_text("rec1 runs=3 stuffs=lamp_oil,ice,iron met=lamp_oil+ember,ice+ember told=pieces").learnt;
    assert_eq!((old.stuffs.len(), old.met.len(), old.did.len(), old.beasts.len()), (3, 2, 0, 0));
    assert!(old.knows(Stuff::Oil, Trait::Fire) && old.knows(Stuff::Ice, Trait::Melts));
    assert!(!old.knows(Stuff::Oil, Trait::Slick) && !old.knows(Stuff::Iron, Trait::Blade));
    // What makes no sense is left out, and so is what a row does not say.
    let odd = Records::from_text("rec1 runs=1 did=cheese+fire,lamp_oil,lamp_oil+blade,lamp_oil+slick,lamp_oil+slick found=lamp_oil+moon beasts=dragon+seen,rat+seen lost=rat+hope ate=rat+wood").learnt;
    assert_eq!(odd, Learnt { did: vec![(Stuff::Oil, Trait::Slick)], beasts: vec![(MobKind::Rat, Done::Seen)], ..Default::default() });
}

/// A blueprint is all there is to say of what somebody is made of, and there is something to say of everybody.
#[test]
fn everybody_is_made_of_something() {
    for k in MOBS {
        let m = makeup(k, true);
        assert!(!m.of.is_empty(), "{k:?}");
        assert!((m.of.iter().map(|s| s.1).sum::<f32>() - 1.).abs() < 1e-3, "{k:?}: {m:?}");
        assert!(!m.wears.is_empty());
    }
    let b = makeup(MobKind::Bonehand, false);
    assert!(b.of[0].0 == Stuff::Bone && b.wears.len() < makeup(MobKind::Bonehand, true).wears.len() + 1 && b.worth > 5., "{b:?}");
}

// ------------------------------------------------------------ what it says would work, does
fn looks(w: &mut World, pitch: f32) { w.step(&Input { aim: UP, pitch, ..Default::default() }); }

#[test]
fn a_charge_goes_where_it_said_it_would() {
    let shoot = |w: &mut World, pitch: f32| { let hp: Vec<i32> = w.mobs.iter().map(|m| m.hp).collect(); let lives = w.player.lives; w.player.ready_at = 0.; w.events.clear(); for k in 0..12 { w.step(&Input { attack: k == 0, aim: UP, pitch, ..Default::default() }); } (w.events.iter().any(|e| e.kind == Ev::Arc), w.mobs.iter().zip(hp).filter(|(m, h)| m.hp < *h).count(), w.player.lives < lives) };
    for s in Stuff::ALL.into_iter().filter(|s| s.row().flow.is_some() && !gem_matter::bank::sears(*s)) { for (wet, near) in [(false, false), (true, false), (true, true)] {
        let mut w = room();
        w.equip(Weapon::Pistol);
        (w.player.charges, w.player.ether) = (0, 90.);
        for x in [8.8, 10.2] { dummy(&mut w, x, 5.5, true); }
        if wet { for x in [8.8, 9.5, 10.2] { w.lab_pour(s, x, 5.5); } }
        if near { for y in [6.2, 7., 7.8] { w.lab_pour(s, 9.5, y); } (w.player.x, w.player.y) = (9.5, 7.8); }
        let pitch = down(w.player.y - 5.5);
        looks(&mut w, pitch);
        let said = w.codex_here().into_iter().find_map(|h| match h { Would::Runs { through, hits, you } => Some((through, hits, you)), _ => None });
        let (arcs, hits, me) = shoot(&mut w, pitch);
        match said { Some((through, n, you)) => { assert_eq!((through, n, you), (s, hits, me), "{s:?} {near}"); assert!(arcs); } None => assert!(hits == 0 && !me, "{s:?} {near}: {hits} {me}, and not a word") }
        assert_eq!(said.is_some(), wet && gem_matter::bank::carries(s), "{s:?}");
    } }
    // With powder in it there is no charge to speak of.
    let mut w = room();
    w.equip(Weapon::Pistol);
    dummy(&mut w, 9.5, 5.5, true);
    w.lab_pour(Stuff::Water, 9.5, 5.5);
    looks(&mut w, -0.2);
    assert!(!w.codex_here().iter().any(|h| matches!(h, Would::Runs { .. })));
}

#[test]
fn what_would_eat_at_it_does() {
    let mut w = room();
    dummy(&mut w, 9.5, 6.5, true);
    looks(&mut w, -0.1);
    let eats = |w: &World| w.codex_here().into_iter().find_map(|h| match h { Would::Eats { by, what } => Some((by, what)), _ => None });
    assert_eq!(eats(&w), None, "there is none about");
    w.lab_pour(Stuff::Bile, 11.5, 6.5);
    looks(&mut w, -0.1);
    let (by, what) = eats(&w).expect("iron, and bile by it");
    assert_eq!((by, what), (Stuff::Bile, Stuff::Iron));
    let had = w.mobs[0].armour();
    w.lab_pour(by, 9.5, 6.5);
    for _ in 0..240 { w.step(&Input { aim: UP, ..Default::default() }); }
    assert!(w.mobs[0].armour() < had);
    // Nothing on it that bile would touch.
    let mut w = room();
    dummy(&mut w, 9.5, 6.5, false);
    w.lab_pour(Stuff::Bile, 10.5, 6.5);
    looks(&mut w, -0.1);
    let bare = w.codex_here();
    assert!(!bare.iter().any(|h| matches!(h, Would::Eats { what: Stuff::Bone | Stuff::Cloth, .. })), "{bare:?}");
}

#[test]
fn what_would_take_the_flame_takes_it() {
    let takes = |w: &World| w.codex_here().into_iter().find_map(|h| match h { Would::Takes(s) => Some(s), _ => None });
    for s in Stuff::ALL.into_iter().filter(|s| s.row().flow.is_some()) {
        let mut w = room();
        w.equip(Weapon::Sword);
        w.lab_pour(s, 9.5, 8.6);
        let pitch = down(0.9);
        looks(&mut w, pitch);
        assert_eq!(takes(&w), None, "a cold blade lights nothing");
        w.lab_blade();
        looks(&mut w, pitch);
        let said = takes(&w);
        assert_eq!(said.is_some(), s.row().tinder > 0., "{s:?}");
        w.player.ready_at = 0.;
        w.step(&Input { attack: true, aim: UP, pitch, ..Default::default() });
        for _ in 0..30 { w.step(&Input { aim: UP, pitch, ..Default::default() }); }
        assert_eq!(!w.fires.is_empty(), said.is_some() || gem_matter::bank::sears(s) && !w.fires.is_empty(), "{s:?}");
    }
    let mut w = room();
    dummy(&mut w, 9.5, 8.3, false);
    w.equip(Weapon::Sword);
    w.lab_blade();
    looks(&mut w, -0.1);
    assert!(takes(&w).is_some(), "{:?} {:?}", w.codex_here(), w.look_from(-0.1));
    w.player.ready_at = 0.;
    for k in 0..40 { w.step(&Input { attack: k == 0, aim: UP, pitch: -0.1, ..Default::default() }); }
    assert!(w.mobs[0].burning());
}

#[test]
fn a_barrel_keeps_its_secret_until_it_leaks() {
    let holds = |w: &World| w.codex_here().into_iter().find_map(|h| match h { Would::Holds(s) => Some(s), _ => None });
    let mut w = room();
    (w.player.x, w.player.y) = (lab::OIL.0, lab::OIL.1 + 1.5);
    w.equip(Weapon::Sword);
    looks(&mut w, down(1.9));
    assert!(matches!(w.look_from(down(1.9)).unwrap().what, inspect::What::Prop(_)));
    assert_eq!(holds(&w), None);
    w.player.ready_at = 0.;
    for k in 0..30 { w.step(&Input { attack: k == 0, aim: UP, pitch: down(1.9), ..Default::default() }); }
    // Beside the hole, for through it there is nothing to look at.
    let seen: Vec<_> = (0..8).filter_map(|k| { looks(&mut w, down(1.7 + k as f32 * 0.1)); holds(&w) }).collect();
    assert!(!seen.is_empty() && seen.iter().all(|s| *s == Stuff::Oil), "{seen:?}");
}


/// What it is worth to know. A guard in armour is on somebody who stands in the same pool as he does, with a gun loaded with
/// ether. Both hands aim alike and fire as soon as they can; the one who knows what water does heeds the mark that says the shot
/// would run to them as well, and backs out of the wet first.
#[test]
fn whoever_knows_keeps_out_of_their_own_shot() {
    let water = Learnt { did: vec![(Stuff::Water, Trait::Carries)], ..Default::default() };
    let fight = |known: &Learnt, seed: usize| {
        let mut w = room();
        let (x, far) = (7.5 + (seed % 5) as f32, 1.6 + (seed / 5) as f32 * 0.5);
        w.lab_guard(x, 8.5 - far, true);
        w.mobs[0].set(Mode::Chase);
        // One pool, from behind the one to behind the other.
        for k in 0..50 { w.lab_pour(Stuff::Water, x - 1. + (k % 5) as f32 * 0.5, 8.8 - (k / 5) as f32 * 0.5); }
        (w.player.x, w.player.y) = (x, 8.5);
        w.equip(Weapon::Pistol);
        (w.player.charges, w.player.ether) = (0, 400.);
        // The gun is up and pointing his way before either of them decides anything.
        w.step(&Input { aim: UP, pitch: -0.2, ..Default::default() });
        w.player.ready_at = 0.;
        let (mut shots, mut lives, mut t) = (0, 0, 0);
        while t < 60 * 40 && w.mobs.iter().any(|m| m.fightable()) {
            let (p, m) = ((w.player.x, w.player.y), w.mobs.iter().find(|m| m.fightable()).unwrap());
            let (a, d) = ((m.y - p.1).atan2(m.x - p.0), (m.x - p.0).hypot(m.y - p.1));
            let you = w.codex_here().iter().any(|h| matches!(h, Would::Runs { through, you: true, .. } if known.knows(*through, Trait::Carries)));
            w.step(&Input { aim: Some(a), attack: !you && t % 2 == 0, my: if you { 1. } else { 0. }, pitch: -(0.4 / d.max(0.5)).atan(), ..Default::default() });
            shots += w.events.iter().filter(|e| e.kind == Ev::EtherShot).count();
            // The lab gives a life back as soon as it is lost.
            lives += w.events.iter().filter(|e| e.kind == Ev::Hurt).count();
            w.events.clear();
            t += 1;
        }
        (shots, lives, t)
    };
    let sum = |l: &Learnt| (0..15).map(|k| fight(l, k)).fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
    let (new, old) = (sum(&Learnt::default()), sum(&water));
    println!("fifteen guards in the same pool: not knowing {new:?} (shots, lives, steps), knowing {old:?}");
    assert!(old.1 < new.1, "{new:?} {old:?}");
}

/// Nothing down there goes by what has been seen: the same run with all of it forgotten at every step is the same run.
#[test]
fn a_seed_plays_the_same_whatever_is_known() {
    let run = |forget: bool| {
        let (mut w, mut bot, mut l, mut trail) = (World::new(77, Delver::Vagrant), bot::Bot::new(true), Learnt::default(), vec![]);
        for t in 0..60 * 90 {
            let i = bot.play(&w);
            w.step(&i);
            if forget { w.codex = Default::default(); } else { l.watch(&w); w.codex_here(); }
            if t % 60 == 0 { trail.push((w.player.x.to_bits(), w.player.y.to_bits(), w.player.lives, w.mobs.len(), w.grains.len(), w.mobs.iter().map(|m| m.x.to_bits() as u64).sum::<u64>())); }
        }
        (trail, l)
    };
    let ((a, l), (b, _)) = (run(false), run(true));
    assert_eq!(a, b);
    assert!(l.size().iter().sum::<usize>() > 10, "a run that shows something: {:?}", l.size());
}

/// What the looking costs with the lab as full as it goes, with nothing known, which is when there is most to look for.
#[test]
fn looking_is_cheap() {
    if !gem_asked::clock() { return; }
    let mut w = World::lab(5);
    w.lab_load(stress::Load::All);
    w.equip(Weapon::Pistol);
    (w.player.charges, w.player.ether) = (0, 90.);
    for _ in 0..60 { w.player.lives = 9; w.step(&Input { aim: UP, pitch: -0.1, ..Default::default() }); w.events.clear(); }
    let ms = |f: &mut dyn FnMut()| { let t = std::time::Instant::now(); for _ in 0..200 { f(); } t.elapsed().as_secs_f32() * 5. };
    let (mut l, all) = (Learnt::default(), Learnt::everything());
    let new = ms(&mut || { l = Learnt::default(); l.watch(&w); });
    let old = ms(&mut || { l = all.clone(); l.watch(&w); });
    let here = ms(&mut || { std::hint::black_box(w.codex_here()); });
    println!("{} grains, {} cells: watching {new:.3} ms with nothing known, {old:.3} ms with everything, the crosshair {here:.3} ms", w.grains.len(), w.pools.cells.len());
    assert!(new < 2. && old < 2. && here < 4.);
}

/// Nobody is spoken of who is too far off or too well hidden to have been noticed, wherever the wet runs.
#[test]
fn it_does_not_tell_who_is_out_of_sight() {
    let far = tuning::learn::NOTICES;
    for (back, said) in [(far - 1., true), (far + 1., false)] {
        let mut w = room();
        w.player.y = 11.5;
        w.equip(Weapon::Pistol);
        (w.player.charges, w.player.ether) = (0, 90.);
        dummy(&mut w, 9.5, 11.5 - back, true);
        for k in -2..3 { w.lab_pour(Stuff::Water, 9.5 + k as f32 * 0.3, 11.5 - back); }
        looks(&mut w, -0.02);
        assert_eq!(w.codex_here().iter().any(|h| matches!(h, Would::Runs { hits: 1.., .. })), said, "{back}: {:?}", w.codex_here());
    }
}

/// Names every variant there is: a new one does not compile until it stands here, and then has to have a page.
macro_rules! all { ($of:ident: $($k:ident)*) => { { let _asks = |k: $of| match k { $($of::$k => (),)* }; [$($of::$k),*] } } }
/// Whoever is new to the dungeon is in the book by being there.
#[test]
fn everybody_and_everything_there_is_has_a_page() {
    let all = Learnt::everything();
    for k in all!(MobKind: Warden Harrier Bonehand Rat Moth Bats Toad Cutpurse Sentry Keeper Reaper Crown Wisp Husk Louse Stoat Golem Clockwork Slime Gob Olm Chiton Smith Lamplighter Watcher Cinder Prism Briar Mimic Draft Wick Outfitter) {
        // One that nobody can meet yet.
        if !changes::about(k) { println!("no page yet: {k:?}"); continue; }
        assert_eq!(codex::has_page(k), !folk::is(k) && k != MobKind::Draft, "{k:?}");
        if k == MobKind::Draft { continue; }
        if folk::is(k) { assert!(MOBS.contains(&k) && !all.did(k, Done::Seen), "{k:?} is somebody, and in the book"); continue; }
        assert!(MOBS.contains(&k) && all.did(k, Done::Seen) && !makeup(k, false).of.is_empty(), "{k:?}");
        // Whoever can lose something or bleed comes apart, or their page would keep quiet about it.
        let a = gem_matter::anatomy(ether::figure(k));
        assert!(ether::parts(k) || a.organs.is_empty() && a.bleeds.is_none() && !a.hard, "{k:?} is missing from `parts`");
        for o in a.organs { assert!(all.lost.contains(&(k, o.can)), "{k:?} {:?}", o.can); }
    }
    for s in all!(Stuff: Bone Iron Flesh Cloth Wood Stone Gold Gem Ember Ether Ash Water Blood Oil Tallow Slag Bile Ice Creeper Fungus Clinker Leaf Venom Balm Damp Wilful Lode Void Glimmer Lightstone Bark Sap Sand Gravel Earth Clay Brick Lime Quicklime Quicksilver Flint Limestone Sandstone Slate Coal Granite Fireglass Petal) {
        assert!(all.stuffs.contains(&s), "{s:?}");
        // A row of the bank that nothing is made of yet.
        if !codex::there(s) { println!("no page yet: {s:?}"); continue; }
        assert!(Trait::ALL.into_iter().any(|t| t.shows(s)) || gem_matter::bank::MEETINGS.iter().any(|m| codex::concerns(s, m)), "{s:?} does nothing that can be seen");
    }
}

/// Whoever stands before one of the people, and strikes them, has nothing of it in the book.
#[test]
fn people_are_not_in_the_book() {
    let mut w = World::above(3, Delver::ALL[0]);
    let mut l = Learnt::default();
    let i = w.mobs.iter().position(|m| m.kind == MobKind::Smith).expect("somebody at the anvil");
    let (x, y) = (w.mobs[i].x, w.mobs[i].y);
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face) = (x - 1., y, x - 1., y, 0.);
    for k in 0..240 { w.step(&Input { attack: k > 60 && k % 20 == 0, aim: Some(0.), ..Default::default() }); l.watch(&w); w.events.clear(); }
    assert!(w.mobs[i].body.left < gem_matter::plan(ether::figure(MobKind::Smith)).slots.len() as u32, "no blow landed");
    assert!(l.beasts.iter().all(|b| !folk::is(b.0)) && l.lost.iter().all(|b| !folk::is(b.0)), "{:?} {:?}", l.beasts, l.lost);
}

/// The last of them is one of them: what is found out in a real fight with it goes on its page by the same marks.
#[test]
fn the_crown_fills_its_page_like_anybody() {
    let k = MobKind::Crown;
    let mut best = Learnt::default();
    for seed in gem_asked::seeds(12) {
        let (mut w, mut bot, mut l) = (World::lab_crown(seed, 0), bot::Bot::new(true), Learnt::default());
        assert!(!l.did(k, Done::Seen));
        while w.phase != Phase::Won && w.phase != Phase::Lost && w.time < 240. { let i = bot.play(&w); w.step(&i); l.watch(&w); w.events.clear(); }
        if w.phase == Phase::Won { best = l; break; }
    }
    if gem_asked::all("how many there are of all the seeds") { for d in [Done::Seen, Done::Struck, Done::Cut, Done::Killed] { assert!(best.did(k, d), "{d:?}: {:?}", best.beasts); } }
}

/// Over the dungeon a place has its own name, and is no room of timber or moss.
#[test]
fn what_lies_in_the_country_was_found_there() {
    let mut w = World::lab_land(3);
    let mut l = Learnt::default();
    let (x, y) = (w.player.x, w.player.y);
    w.lab_pour(Stuff::Oil, x + 0.8, y);
    wait(&mut w, &mut l, 1.);
    assert!(l.found.contains(&(Stuff::Oil, Place::Above(land::Spot::Yard))), "{:?}", l.found);
    assert!(l.found.iter().all(|f| matches!(f.1, Place::Above(_))), "{:?}", l.found);
    // Any place at all has words of its own in the records.
    let r = Records { learnt: Learnt::everything(), ..Default::default() };
    assert_eq!(Records::from_text(&r.to_text()).learnt.found, r.learnt.found);
}
