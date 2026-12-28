//! Snow is something to work with: it is waded through, dug, pressed, thrown and melted, and not a flake is made or lost by it.

use gem_core::map::*;
use gem_core::sky::Weather;
use gem_core::snow::Flakes;
use gem_core::tuning::drift::BALL;
use gem_core::*;
use gem_matter::{Figure, Stuff};

const COLD: Weather = Weather { hour: 12., cloud: 0.5, rain: 0., snow: 0., mist: 0., wind: 0., warm: -5. };
/// Open ground in the glade, with room to the east.
const OPEN: (f32, f32) = (18.5, 33.5);

fn glade(lying: f32) -> World {
    let mut w = World::lab_glade(3, COLD);
    w.mobs.clear();
    w.lab_snow(0., lying, lying);
    w.lab_stand(OPEN.0, OPEN.1);
    w.step(&Input { aim: Some(0.), ..Default::default() });
    w.player.lives = 9;
    w
}
fn go(w: &mut World, i: &Input, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(i); w.audit().unwrap(); } }
/// All there is of it, in depths of a cell: on the ground, in the air, in a ball, and as ice poured out.
fn all(w: &World) -> i64 {
    let balls = w.lost.iter().filter(|l| l.figure == Figure::Snowball).count() + w.player.found().is_some_and(|p| p.figure == Figure::Snowball) as usize;
    let on = w.snow.loads.iter().map(|l| l.much() as i64).sum::<i64>() + w.snow.roofs.all.iter().map(|r| r.deep() as i64).sum::<i64>();
    w.snow.all as i64 + on + 24 * (w.grains.iter().filter(|g| g.stuff == Stuff::Ice).count() + balls * BALL as usize) as i64
}
const DOWN: Input = Input { mx: 0., my: 0., pitch: -1., aim: Some(0.), sprint: false, attack: false, offhand: false, kick: false, use_: false, bag: false, lamp: false, bar: false, mark: false, drop_key: false, next: false, prev: false, slot: 0, toss: false, toss_force: 0, throw_arm: false, power: false, heavy: false, bench: 0, combat: false, offhand_draw: false, jump: false, low: false, use_held: false, loadout: 0 };

#[test]
fn a_ball_is_pressed_thrown_and_is_snow_again_and_none_is_lost() {
    let mut w = glade(0.7);
    let had = all(&w);
    go(&mut w, &DOWN, 0.2);
    assert_eq!(w.prompt.as_ref().map(|p| p.text.as_str()), Some("Press a snowball"));
    w.step(&Input { use_: true, ..DOWN });
    assert_eq!(w.player.found().map(|p| (p.figure, p.holds)), Some((Figure::Snowball, Some(Stuff::Ice))));
    assert_eq!(all(&w), had, "pressed");
    let back = World::save_unpack(&w.save_pack()).0.expect("a save that reads");
    assert!(w.save_differs(&back).is_none());
    go(&mut w, &Input { pitch: 0., ..DOWN }, 1.);
    w.step(&Input { attack: true, pitch: 0., ..DOWN });
    assert!(w.player.found().is_none());
    go(&mut w, &Input { pitch: 0., ..DOWN }, 0.2);
    assert!(w.lost.iter().any(|l| l.figure == Figure::Snowball && l.at.0 > OPEN.0 + 1.), "in the air");
    go(&mut w, &Input { pitch: 0., ..DOWN }, 6.);
    assert!(!w.lost.iter().any(|l| l.figure == Figure::Snowball));
    assert_eq!(all(&w), had, "thrown");
}

#[test]
fn whoever_a_ball_meets_stops_for_a_moment_and_is_not_hurt() {
    let mut w = glade(0.7);
    go(&mut w, &DOWN, 0.2);
    w.step(&Input { use_: true, ..DOWN });
    go(&mut w, &DOWN, 0.8);
    let id = w.lab_beast(MobKind::Bonehand, OPEN.0 + 2.5, OPEN.1);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.set(Mode::Wander);
    let hp = m.hp;
    w.step(&Input { attack: true, pitch: -0.1, ..DOWN });
    let mut reeled = false;
    for _ in 0..40 { w.step(&Input { pitch: -0.1, ..DOWN }); reeled |= w.mobs.iter().any(|m| m.id == id && m.mode == Mode::Stagger); }
    println!("{:?}", w.mobs.iter().map(|m| (m.x, m.y, m.mode, m.hp, m.girth())).collect::<Vec<_>>());
    assert!(reeled && w.mobs.iter().find(|m| m.id == id).unwrap().hp == hp);
}

/// A way that was trodden is as good as bare ground, and what lies loose is not.
#[test]
fn deep_snow_is_slow_and_a_trodden_way_is_not() {
    let far = |deep: u8, packed: u8| {
        let mut w = glade(0.);
        for c in &mut w.snow.cells { *c = Flakes { deep, packed, ..*c }; }
        for _ in 0..90 { w.step(&Input { mx: 1., aim: Some(0.), ..Default::default() }); }
        w.player.x - OPEN.0
    };
    let (bare, loose, trodden) = (far(0, 0), far(150, 0), far(60, 170));
    println!("bare {bare}, loose {loose}, trodden {trodden}");
    assert!(loose < bare * 0.75 && loose > bare * 0.4 && trodden > bare * 0.93);
}

#[test]
fn a_low_blow_digs_and_heaps_it_beside() {
    let mut w = glade(0.8);
    let had = all(&w);
    let i = Input { pitch: -0.9, ..DOWN };
    let ahead = |w: &World| (0..6).map(|k| w.snow_at(OPEN.0 + 0.6 + k as f32 * 0.15, OPEN.1)).fold(1f32, f32::min);
    let was = ahead(&w);
    for _ in 0..4 { w.player.ready_at = 0.; w.step(&Input { attack: true, ..i }); go(&mut w, &i, 1.); }
    println!("{was} deep, then {}", ahead(&w));
    assert!(ahead(&w) < was * 0.4);
    go(&mut w, &i, 4.);
    assert_eq!(all(&w), had);
}

#[test]
fn where_a_ball_was_taken_out_one_can_dig_on() {
    let mut w = glade(0.8);
    go(&mut w, &DOWN, 0.2);
    w.step(&Input { use_: true, ..DOWN });
    assert!(w.player.found().is_some());
    go(&mut w, &Input { pitch: 0., ..DOWN }, 0.8);
    w.step(&Input { attack: true, pitch: 0., ..DOWN });
    go(&mut w, &DOWN, 3.);
    let bare = |w: &World| (0..81).filter(|k| w.snow_at(OPEN.0 + 0.5 + (k % 9) as f32 * 0.1, OPEN.1 - 0.4 + (k / 9) as f32 * 0.1) < 0.2).count();
    let was = bare(&w);
    for _ in 0..4 { w.player.ready_at = 0.; w.step(&Input { attack: true, ..DOWN }); go(&mut w, &DOWN, 1.); }
    println!("{was} places bare where the ball was, then {}", bare(&w));
    assert!(bare(&w) > was * 2);
}

#[test]
fn it_is_dug_on_the_land_as_in_the_glade() {
    let mut w = World::lab_land(7);
    w.mobs.clear();
    w.sky.fix(Some(COLD));
    w.lab_snow(0., 0.8, 0.8);
    w.lab_stand(70.5, 58.5);
    let i = Input { pitch: -1., ..DOWN };
    go(&mut w, &i, 0.2);
    let ahead = |w: &World| (0..8).map(|k| w.snow_at(w.player.x + 0.5 + k as f32 * 0.1, w.player.y)).fold(1f32, f32::min);
    let was = ahead(&w);
    for _ in 0..4 { w.player.ready_at = 0.; w.step(&Input { attack: true, ..i }); go(&mut w, &i, 1.); }
    println!("on the land {was} deep, then {}", ahead(&w));
    assert!(ahead(&w) < was * 0.4);
}

#[test]
fn in_a_tub_that_is_not_full_it_turns_to_water() {
    let mut w = glade(0.7);
    let t = w.lab_rest(ThingKind::Tub, OPEN.0 + 1.2, OPEN.1);
    go(&mut w, &DOWN, 0.2);
    let holds = |w: &World| w.prop(t).map(|p| (p.holds, p.left));
    w.lab_drains(t, 10.);
    w.step(&Input { use_: true, ..DOWN });
    assert!(w.player.found().is_some());
    go(&mut w, &DOWN, 0.8);
    w.step(&Input { attack: true, pitch: -0.75, ..DOWN });
    go(&mut w, &Input { pitch: -0.75, ..DOWN }, 1.5);
    let (s, left) = holds(&w).unwrap();
    assert!(s == Some(Stuff::Water) && (left - 10. - BALL as f32 * 0.1).abs() < 1e-3, "{left}");
}

/// Under the eaves of a steep roof one is under it when it goes, and is out again by oneself.
#[test]
fn a_roof_lets_go_on_whoever_stands_below_and_holds_nobody() {
    let s = glade::SHED;
    let start = |at: Option<(f32, f32)>| {
        let mut w = glade(1.);
        w.lab_stand(4., 40.);
        if let Some(p) = at { w.lab_stand(p.0, p.1); }
        w.step(&Input::default());
        w.lab_leans(s.0, s.1, 0.8);
        w
    };
    let tiles = |w: &World| -> Vec<u32> { (0..w.floor.tiles.len()).map(|i| { let (x, y) = ((i as i32 % w.floor.w) as f32, (i as i32 / w.floor.w) as f32); (0..16).map(|k| w.snow.at(x + (k % 4) as f32 / 4. + 0.1, y + (k / 4) as f32 / 4. + 0.1).deep as u32).sum() }).collect() };
    let mut w = start(None);
    let was = tiles(&w);
    go(&mut w, &Input::default(), 10.);
    let (at, more) = tiles(&w).iter().zip(&was).map(|(a, b)| a.saturating_sub(*b)).enumerate().filter(|(i, _)| w.floor.flags[*i] & SOLID == 0 && w.floor.tiles[*i].open()).max_by_key(|a| a.1).unwrap();
    println!("tile {at} has {more} more");
    let p = ((at as i32 % w.floor.w) as f32 + 0.5, (at as i32 / w.floor.w) as f32 + 0.5);
    let mut w = start(Some(p));
    let (lives, mut under) = (w.player.lives, None);
    for k in 0..600 { w.step(&Input::default()); if w.notice.contains("under it") { under = Some(k); break; } }
    assert!(under.is_some(), "it came down beside them, at {p:?}");
    // Any way that is open will do.
    let out = [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)].iter().any(|d| { let mut v = World::save_unpack(&w.save_pack()).0.unwrap(); for _ in 0..360 { v.step(&Input { mx: d.0, my: d.1, ..Default::default() }); } (v.player.x - p.0).hypot(v.player.y - p.1) > 3. });
    assert!(out && w.player.lives == lives);
}
