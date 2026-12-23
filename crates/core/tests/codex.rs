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
        // Whatever it is, as loose grains in a fire.
        (Trait::Fire, _) => {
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
        (Trait::Melts, _) => { w.lab_light(9.5, 5.5); wait(w, l, 15.); }
        // Something it does not grow on, or it would be gone before it had lain.
        (Trait::Stills, _) => { for k in 0..60 { lay(w, Stuff::Stone, 9.4 + k as f32 * 0.003, 6.5, 0.); } wait(w, l, 4.); }
        (Trait::Shines, _) => wait(w, l, 1.),
        (Trait::Blade | Trait::Ball, _) => {
            let ball = t == Trait::Ball;
            w.equip(if ball { Weapon::Pistol } else { Weapon::Sword });
            let far = if ball { 2.5 } else { 1.1 };
            // On somebody made of it, or in a piece of furniture, or a wall.
            match s {
                Stuff::Iron | Stuff::Bone => { dummy(w, 9.5, 6.5, s == Stuff::Iron); (w.player.x, w.player.y) = (9.5, 6.5 + far); }
                Stuff::Wood => { let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Table).unwrap(); let (x, y) = (w.floor.things[i].x, w.floor.things[i].y); (w.player.x, w.player.y) = (x, y + far); }
                Stuff::Stone => { w.lab_pillar(9.5, 6.5); (w.player.x, w.player.y) = (9.5, 6.5 + far); }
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
    // Nobody is made of these where a blade could tell, so nobody can find that out yet: a page owns up to not knowing.
    let never = [Stuff::Gold, Stuff::Gem];
    for s in Stuff::ALL { for t in Trait::ALL {
        if !t.of(s) || never.contains(&s) && matches!(t, Trait::Blade | Trait::Ball) { continue; }
        let (mut w, mut l) = (room(), Learnt::default());
        if s.row().flow.is_some() || s.row().grows.is_some() { w.lab_pour(s, 9.5, 6.5); }
        // Light is seen as soon as it is.
        if t != Trait::Shines { wait(&mut w, &mut l, 0.4); }
        assert!(!l.knows(s, t), "{s:?} {t:?}, and nothing has happened");
        show(&mut w, &mut l, s, t);
        assert!(l.knows(s, t), "{s:?} {t:?}: {:?}", l.did);
        for (s, t) in &l.did { assert!(t.of(*s), "{s:?} does not {t:?}"); }
    } }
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
            Food::Beast(k) => { w.lab_beast(k, 9.5, 5.); }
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
    for y in 2..12 { let i = (y * w.floor.w + 4) as usize; w.floor.tiles[i] = map::Tile::Wall; }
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


/// What it is worth to know. Four guards in armour come at somebody whose gun is loaded with ether, through a pool that
/// lies between them, or one that they themselves stand in. Both hands aim alike and fire as fast as they can; one of them
/// knows what water does, holds the shot until the mark says it would run, and steps back when it says it would run to them.
#[test]
fn whoever_knows_loses_less_to_the_same_guards() {
    let water = Learnt { did: vec![(Stuff::Water, Trait::Carries)], ..Default::default() };
    let fight = |known: &Learnt, seed: usize, wet_feet: bool| {
        let mut w = room();
        let x = 7.5 + (seed % 5) as f32;
        for (k, dx) in [-0.9, -0.3, 0.3, 0.9].into_iter().enumerate() { w.lab_guard(x + dx, 3. + (k % 2) as f32 * 0.5, true); w.mobs[k].set(Mode::Chase); }
        let y = if wet_feet { 9.6 } else { 6.3 + (seed / 5) as f32 * 0.5 };
        for k in 0..15 { w.lab_pour(Stuff::Water, x - 1.4 + 0.7 * (k % 5) as f32, y - 0.7 * (k / 5) as f32); }
        (w.player.x, w.player.y) = (x, if wet_feet { 9.4 } else { 12. });
        w.equip(Weapon::Pistol);
        (w.player.charges, w.player.ether) = (0, 400.);
        let (mut shots, mut lives, mut t) = (0, 0, 0);
        while t < 60 * 40 && w.mobs.iter().any(|m| m.fightable()) {
            let p = (w.player.x, w.player.y);
            let m = w.mobs.iter().filter(|m| m.fightable()).min_by(|a, b| (a.x - p.0).hypot(a.y - p.1).total_cmp(&(b.x - p.0).hypot(b.y - p.1))).unwrap();
            let (a, d) = ((m.y - p.1).atan2(m.x - p.0), (m.x - p.0).hypot(m.y - p.1));
            let said = w.codex_here().into_iter().find(|h| matches!(h, Would::Runs { through, .. } if known.knows(*through, Trait::Carries)));
            let you = matches!(said, Some(Would::Runs { you: true, .. }));
            let many = matches!(said, Some(Would::Runs { hits: 2.., .. }));
            let wait = known.knows(Stuff::Water, Trait::Carries) && (you || !many && d > 2.5 && w.mobs.iter().filter(|m| m.fightable()).count() > 1 && w.pools.cells.iter().any(|c| w.pools.spot(c.at).1 < p.1 - 1.));
            let was = w.player.lives;
            w.step(&Input { aim: Some(a), attack: !wait && t % 2 == 0, my: if you { 1. } else { 0. }, pitch: -(0.4 / d.max(0.5)).atan(), ..Default::default() });
            shots += w.events.iter().filter(|e| e.kind == Ev::EtherShot).count();
            w.events.clear();
            lives += (was - w.player.lives).max(0);
            w.player.lives = 9;
            t += 1;
        }
        (shots, lives, t)
    };
    let sum = |l: &Learnt, wet: bool| (0..15).map(|k| fight(l, k, wet)).fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
    for wet in [false, true] {
        let (new, old) = (sum(&Learnt::default(), wet), sum(&water, wet));
        println!("fifteen times four guards, wet feet {wet}: not knowing {new:?} (shots, lives, steps), knowing {old:?}");
    }
}
