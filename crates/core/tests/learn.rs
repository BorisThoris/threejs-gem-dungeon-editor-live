//! What the player has found out, and what they are told they died of.

use gem_core::learn::Learnt;
use gem_core::*;
use gem_matter::{Meet, Stuff, bank::MEETINGS};

fn room() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (9.5, 9.5); w }
fn wait(w: &mut World, l: &mut Learnt, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); l.watch(w); } }

/// Every row of the bank can be found out, by nothing but having it happen in front of you.
#[test]
fn every_meeting_is_noticed_when_it_comes_about() {
    for (a, b, how) in MEETINGS {
        let (mut w, mut l) = (room(), Learnt::default());
        if how == Meet::Temper {
            // Neither is poured: somebody wears iron or is made of stone, and stands in a fire, and then in water.
            match a {
                Stuff::Stone => { w.lab_beast(map::MobKind::Golem, 9.5, 6.5); }
                Stuff::Iron => { w.lab_guard(9.5, 6.5, true); }
                // Nobody is made of the rest: a crate of it stands there.
                _ => { w.lab_rest(map::ThingKind::Crate, 9.5, 6.5); let i = w.floor.things.len() - 1; w.lab_made_of(i, a); }
            }
            let hold = |w: &mut World| for m in &mut w.mobs { m.set(Mode::Stagger); (m.timer, m.hp, m.max_hp, m.x, m.y) = (9., 900, 900, 9.5, 6.5); };
            w.lab_light(9.5, 6.5);
            // What takes warmth slowly stands in it for longer, and the fire lasts until there is water.
            for _ in 0..(1.5 / a.row().warmth.takes).max(12.) as u32 { for f in &mut w.fires { f.fuel = f.fuel.max(2.); } hold(&mut w); wait(&mut w, &mut l, 0.25); }
            assert!(!l.met.contains(&(a, b)), "before there is any: {l:?}");
            for _ in 0..8 { hold(&mut w); w.lab_pour(b, 9.5, 6.5); wait(&mut w, &mut l, 0.25); }
            assert!(l.met.contains(&(a, b)), "{a:?} and {b:?}: {l:?}");
            continue;
        }
        if how == Meet::Toughen {
            // Nobody but the player tempers anything.
            w.lab_pour(b, 9.5, 8.3);
            w.lab_heat(70.);
            assert!(l.met.is_empty());
            for k in 0..60 { w.player.lives = 9; w.step(&Input { attack: k == 0, aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -((tuning::EYE_H - 0.1) / 1.2).atan(), ..Default::default() }); l.watch(&w); }
            assert!(l.met.contains(&(a, b)), "{a:?} and {b:?}: {l:?}");
            continue;
        }
        if b == Stuff::Gold {
            // Nobody who walks about has gold as low as a pool is: it is in a wall.
            let (mut w, at) = World::lab_secret(2, "gold");
            let i = w.secrets.seams.iter().map(|s| s.thing).find(|i| (w.floor.things[*i].x, w.floor.things[*i].y) == at).unwrap();
            let o = w.floor.things[i].out();
            wait(&mut w, &mut l, 0.5);
            assert!(!l.met.contains(&(a, b)), "before there is any: {l:?}");
            for _ in 0..6 { w.lab_pour(a, at.0 + o.0 * 0.3, at.1 + o.1 * 0.3); wait(&mut w, &mut l, 1.); }
            assert!(l.met.contains(&(a, b)), "{a:?} and {b:?}: {l:?}");
            continue;
        }
        // Loose chips of what takes a while to catch would be gathered up before they burn: these are worth nothing to anybody.
        let lays = |w: &mut World| {
            w.lab_pour(a, 9.5, 6.5);
            if (b, how) == (Stuff::Ember, Meet::Light) { for g in w.grains.iter_mut().filter(|g| g.stuff == a) { g.worth = -1.; } }
        };
        lays(&mut w);
        wait(&mut w, &mut l, 0.5);
        assert!(l.stuffs.contains(&a) && l.met.is_empty(), "{a:?} by itself: {l:?}");
        match (b, how) {
            (Stuff::Ember, Meet::Quench) => { w.lab_light(9.5, 5.5); w.lab_light(9.5, 6.5); }
            (Stuff::Ember, _) => w.lab_light(9.5, 6.5),
            // What is worth something is not eaten, and a heap of it cannot be poured: chips of it lie there.
            (Stuff::Lime, Meet::Eat) => for k in 0..12 { let mut g = w.grain_for_tools(b); (g.x, g.y, g.h, g.worth) = (9.4 + k as f32 * 0.015, 6.5, 0.1, -1.); w.grains.push(g); },
            (Stuff::Iron, _) => { w.lab_guard(9.5, 6.5, true); w.mobs[0].set(Mode::Stagger); }
            // Flesh is not poured either: somebody lives in it, and lacks some, and what they lack lies about.
            (Stuff::Flesh, Meet::Sicken | Meet::Mend) => { w.lab_pour(b, 9.5, 5.5); w.lab_beast(map::MobKind::Harrier, 9.5, 6.5); let m = &mut w.mobs[0]; m.gone = false; m.set(Mode::Stagger); (m.hp, m.max_hp) = (900, 900); m.strip(&[gem_matter::Zone::ArmL]); }
            // Of two that undo each other it takes the more to be seen.
            (_, Meet::Cure) => for _ in 0..3 { w.lab_pour(b, 9.5, 6.5) },
            _ => w.lab_pour(b, 9.5, 6.5),
        }
        // It takes a fire a while to get through ice.
        if how == Meet::Melt { wait(&mut w, &mut l, 15.); }
        for _ in 0..8 { wait(&mut w, &mut l, 0.25); lays(&mut w); for m in &mut w.mobs { m.set(Mode::Stagger); (m.x, m.y) = (9.5, 6.5); } }
        assert!(l.met.contains(&(a, b)), "{a:?} and {b:?}: {l:?}");
        assert!(l.stuffs.contains(&b));
    }
}

#[test]
fn what_happens_behind_a_wall_teaches_nobody() {
    let (mut w, mut l) = (room(), Learnt::default());
    for y in 2..12 { let i = w.floor.idx(8.5, y as f32 + 0.5); w.floor.tiles[i] = map::Tile::Wall; w.floor.flags[i] |= map::SOLID | map::OPAQUE; }
    w.lab_pour(Stuff::Oil, 6.5, 9.5);
    w.lab_light(6.5, 9.5);
    assert_eq!(w.fires.len(), 1);
    wait(&mut w, &mut l, 1.);
    assert_eq!((l.stuffs, l.met), (vec![], vec![]));
}

#[test]
fn what_was_learnt_outlives_the_run() {
    let l = Learnt { stuffs: vec![Stuff::Oil, Stuff::Bile], met: vec![(Stuff::Bile, Stuff::Iron)], told: vec!["armour".into(), "bile+iron".into()], gods: vec![gem_core::gods::God::Hestia], ..Default::default() };
    let r = Records { runs: 3, learnt: l, ..Default::default() };
    assert_eq!(Records::from_text(&r.to_text()), r);
    // From before there was any of this, and from a bank that is not this one.
    assert_eq!(Records::from_text("rec1 runs=3 last=0").learnt, Learnt::default());
    assert_eq!(Records::from_text("rec1 runs=3 stuffs=lamp_oil,cheese,lamp_oil met=water+water,oil,bile+iron told=").learnt, Learnt { stuffs: vec![Stuff::Oil], met: vec![(Stuff::Bile, Stuff::Iron)], ..Default::default() });
}

#[track_caller]
fn die(w: &mut World) -> &'static str { w.player.lives = 1; for _ in 0..600 { w.step(&Input::default()); if w.phase == Phase::Lost { return w.ended_by; } } panic!("still here: {:?} {:?}", w.fires, (w.player.x, w.player.y)) }

#[test]
fn the_last_line_says_whose_fire_it_was() {
    // Set down by something else.
    let mut w = room();
    w.lab_light(9.5, 9.5);
    assert_eq!(die(&mut w), blame::Spark::Stray.says());
    // Slag runs into oil, and the oil brings it here.
    let mut w = room();
    for y in [7.5, 8.5, 9.5, 7.5, 8.5, 9.5] { w.lab_pour(Stuff::Oil, 9.5, y); }
    w.lab_pour(Stuff::Slag, 9.5, 7.5);
    assert_eq!(die(&mut w), blame::Spark::Slag.says());
    // A brazier kicked over onto what was spilt.
    let mut w = room();
    let (x, y) = lab::FIRE;
    (w.player.x, w.player.y) = (x - 1., y);
    w.lab_pour(Stuff::Oil, x - 1., y);
    w.lab_pour(Stuff::Oil, x, y);
    w.step(&Input { kick: true, aim: Some(0.), ..Default::default() });
    assert_eq!(die(&mut w), blame::Spark::You.says());
}

/// Standing in the pool the shot goes into, with nobody else about.
#[test]
fn the_last_line_owns_up_to_a_shot_through_the_wet() {
    let mut w = room();
    for y in [7.5, 8.5, 9.5, 7.5, 8.5, 9.5] { w.lab_pour(Stuff::Water, 9.5, y); }
    // Past the grace that whoever has just come in is given.
    (w.player.lives, w.player.charges, w.player.ether, w.player.safe_until) = (1, 0, 90., 0.);
    w.equip(Weapon::Pistol);
    let north = Some(-std::f32::consts::FRAC_PI_2);
    for k in 0..120 { w.step(&Input { aim: north, pitch: -0.6, attack: k == 60, ..Default::default() }); if w.phase == Phase::Lost { break; } }
    assert_eq!((w.phase, w.ended_by), (Phase::Lost, "your own shot, through the wet"));
}
