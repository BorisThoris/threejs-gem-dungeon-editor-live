//! The Cinder: hot, an edge goes through it and comes out hot; wet, it sets from the feet up, is slow and breaks; in a fire it
//! runs again. Every way of beating it stands beside the same without the cause.

use gem_core::beings::{OWN, nature};
use gem_core::blame::Spark;
use gem_core::map::{MobKind, Tile};
use gem_core::*;
use gem_matter::bank::sears;
use gem_matter::{Meet, Stuff, Zone, meet, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
const AT: (f32, f32) = (9.5, 6.);

fn with(kind: MobKind) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(kind, AT.0, AT.1);
    (w.player.x, w.player.y) = (3.5, 11.);
    w
}
fn cinder() -> World { with(MobKind::Cinder) }
fn step(w: &mut World, i: Input) { w.player.lives = 9; w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); w.audit().unwrap(); }
/// It stands where it is put, and can do nothing about it.
fn pin(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { for m in &mut w.mobs { if m.mode != Mode::Dead { (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; } } step(w, Input::default()); } }
/// After somebody, wherever the player is.
fn hunts(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { for m in &mut w.mobs { if m.mode == Mode::Idle { m.set(Mode::Chase); } m.timer = 9.; } step(w, Input::default()); } }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
fn set(w: &World) -> f32 { 1. - w.mobs[0].molten().unwrap() }
/// How much of a zone has set.
fn hard(w: &World, z: Zone) -> f32 {
    let of: Vec<bool> = plan(w.mobs[0].figure()).slots.iter().zip(&w.mobs[0].body.skin).filter(|(s, k)| s.zone == z && k.held).map(|(_, k)| !sears(k.stuff)).collect();
    of.iter().filter(|h| **h).count() as f32 / of.len().max(1) as f32
}
fn own(w: &World) -> usize { w.events.iter().filter(|x| x.kind == Ev::Seethe && x.n == OWN).count() }
fn wield(w: &mut World, a: Weapon) { w.equip(a); for _ in 0..60 { step(w, Input::default()); } }
fn blow(w: &mut World, d: f32, pitch: f32) -> i32 { blow_on(w, d, pitch, false) }
/// The same. What has set is as long cold as anything gets until it is struck, also what sets while the blow is on its way.
fn blow_on(w: &mut World, d: f32, pitch: f32, cold: bool) -> i32 {
    (w.player.x, w.player.y, w.player.ready_at) = (AT.0, AT.1 + d, 0.);
    let had = w.mobs[0].hp;
    for k in 0..60 { for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead).take(1) { (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; if cold { for s in &mut m.body.skin { s.frail = 0; } } } step(w, Input { attack: k == 0, pitch, ..Default::default() }); }
    had - w.mobs.first().map_or(0, |m| m.hp)
}
fn blows(a: Weapon, d: f32, pitch: Option<f32>, ready: impl Fn(&mut World)) -> u32 {
    let mut w = cinder();
    pin(&mut w, 0.1);
    wield(&mut w, a);
    ready(&mut w);
    for n in 1..=60 { w.player.charges = 9; blow(&mut w, d, pitch.unwrap_or([-0.12, 0., -0.25][n as usize % 3])); if w.mobs.iter().all(|m| m.mode == Mode::Dead || m.gone) { return n; } }
    60
}
fn wet(w: &mut World, s: f32) { w.lab_pour(Stuff::Water, AT.0, AT.1); pin(w, s); }
/// A tile of standing water under it.
fn pond(w: &mut World, at: (f32, f32)) { let i = w.floor.idx(at.0, at.1); w.floor.tiles[i] = Tile::Water; }
fn unpond(w: &mut World, at: (f32, f32)) { let i = w.floor.idx(at.0, at.1); w.floor.tiles[i] = Tile::Floor; }

#[test]
#[ignore = "a measurement"]
fn how_many_blows() {
    for a in Weapon::MADE {
        let d = if a.info().balls > 0 { 3. } else { 1.2 };
        println!("{a:?}: hot {}, legs set and struck there {}, half set {}, a statue {}", blows(*a, d, None, |_| {}), blows(*a, d, Some(if d > 2. { -0.4 } else { -0.85 }), |w| wet(w, 0.7)), blows(*a, d, None, |w| wet(w, 1.2)), blows(*a, d, None, |w| { pond(w, AT); pin(w, 3.); }));
    }
}
#[test]
#[ignore = "a measurement"]
fn how_long_it_is_stiff() {
    let mut w = cinder();
    pond(&mut w, AT);
    for k in 0..12 { pin(&mut w, 0.25); println!("in water {:.2}s: {:.2} legs {:.2} arms {:.2}", (k + 1) as f32 * 0.25, set(&w), w.mobs[0].legs(), w.mobs[0].tell()); }
    unpond(&mut w, AT);
    for k in 0..30 { pin(&mut w, 1.); println!("out of it {}s: {:.2}{} legs {:.2} tell {:.2}", k + 1, set(&w), if w.mobs[0].stiff() { " a statue" } else { "" }, w.mobs[0].legs(), w.mobs[0].tell()); if set(&w) == 0. { break; } }
}

// ------------------------------------------------------------ hot
#[test]
fn an_edge_goes_through_it_and_comes_out_hot() {
    let cut = |k: MobKind| {
        let mut w = with(k);
        pin(&mut w, 0.1);
        wield(&mut w, Weapon::Sword);
        let (worth, hurt) = (all(&w), blow(&mut w, 1.2, -0.12));
        assert!((all(&w) - worth).abs() < 0.5);
        let b = &w.mobs[0].body;
        (hurt, 1. - b.left as f32 / b.skin.len() as f32, w.player.blade_heat(w.time) > 0.)
    };
    let (it, bones) = (cut(MobKind::Cinder), cut(MobKind::Bonehand));
    assert!(it.0 == 2 && it.1 > 0.005 && it.1 < 0.07 && it.2, "{it:?}");
    assert!(bones.1 > it.1 * 2. && !bones.2, "{bones:?}");
    // The spear is iron as well; a set one does not heat it.
    let mut w = cinder();
    pin(&mut w, 0.1);
    wield(&mut w, Weapon::Spear);
    blow(&mut w, 1.4, -0.1);
    assert!(w.player.blade_heat(w.time) > 0.);
    let mut w = cinder();
    pond(&mut w, AT);
    pin(&mut w, 3.);
    wield(&mut w, Weapon::Sword);
    blow(&mut w, 1.2, -0.1);
    assert!(w.player.blade_heat(w.time) == 0.);
}

#[test]
fn plain_steel_does_it_too() {
    let n = blows(Weapon::Sword, 1.2, None, |_| {});
    assert!((4..=9).contains(&n), "{n}");
}

#[test]
fn it_lights_what_it_walks_over_and_that_is_put_down_to_slag() {
    let lit = |k: MobKind, s: Stuff, first: bool| {
        let mut w = with(k);
        if first { pond(&mut w, AT); pin(&mut w, 3.); unpond(&mut w, AT); }
        w.lab_pour(s, AT.0, AT.1);
        pin(&mut w, 0.5);
        w.fires.iter().find(|f| (f.x, f.y) == (AT.0 as i32, AT.1 as i32)).map(|f| w.lit_by(f.x, f.y))
    };
    for s in [Stuff::Oil, Stuff::Tallow, Stuff::Creeper] { assert_eq!(lit(MobKind::Cinder, s, false), Some(Spark::Slag), "{s:?}"); }
    assert_eq!(lit(MobKind::Golem, Stuff::Oil, false), None);
    assert_eq!(lit(MobKind::Cinder, Stuff::Oil, true), None, "set feet are only stone");
}

/// Step back from the blow, so that one of its friends is where it falls. Nobody stands closer to the player's face than that.
#[test]
fn its_blow_sets_fire_to_its_friends() {
    let falls = nature(MobKind::Cinder).unwrap().reach + 0.2;
    let burns = |there: bool| {
        let mut w = cinder();
        w.lab_guard(AT.0, AT.1 + falls, false);
        for k in 0..240 {
            let m = &mut w.mobs[1];
            (m.x, m.y) = if there { (AT.0, AT.1 + falls) } else { (AT.0 + 3., AT.1) };
            m.set(Mode::Stagger); m.timer = 9.;
            let m = &mut w.mobs[0];
            if m.mode == Mode::Idle || k == 0 { m.set(Mode::Chase); }
            (m.x, m.y, m.timer) = (AT.0, AT.1, 9.);
            let back = if m.mode == Mode::Windup { falls + 0.8 } else { 1.1 };
            (w.player.x, w.player.y) = (AT.0, AT.1 + back);
            step(&mut w, Input::default());
            if w.mobs[1].burning() { return true; }
        }
        false
    };
    assert!(burns(true) && !burns(false));
}

#[test]
fn being_beside_it_does_no_harm() {
    let mut w = cinder();
    for _ in 0..180 { (w.player.x, w.player.y) = (AT.0, AT.1 + 0.6); let m = &mut w.mobs[0]; (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; step(&mut w, Input::default()); assert_eq!(w.player.lives, 9); }
}

// ------------------------------------------------------------ wet
#[test]
fn water_sets_it_from_the_feet_up_and_slows_it() {
    let mut w = cinder();
    pin(&mut w, 0.1);
    let (legs, tell, worth) = (w.mobs[0].legs(), w.mobs[0].tell(), all(&w));
    wet(&mut w, 0.7);
    assert!(hard(&w, Zone::LegL) > 0.7 && hard(&w, Zone::Head) == 0., "{} {}", hard(&w, Zone::LegL), hard(&w, Zone::Head));
    assert!(w.mobs[0].legs() < legs * 0.6 && !w.mobs[0].stiff());
    assert!(w.events.iter().any(|e| e.kind == Ev::Quench), "it steams");
    let Some((Meet::Set(into), true)) = meet(Stuff::Slag, Stuff::Water) else { panic!() };
    assert!(w.mobs[0].body.skin.iter().any(|s| s.stuff == into && s.glow == 0 && s.frail > 0));
    for _ in 0..3 { wet(&mut w, 1.); }
    assert!(w.mobs[0].tell() > tell * 1.3 && w.mobs[0].stiff(), "{}", set(&w));
    assert!((all(&w) - worth).abs() < 0.5);
    // Dry, nothing of the kind.
    let mut dry = cinder();
    pin(&mut dry, 3.);
    assert_eq!((set(&dry), dry.mobs[0].legs()), (0., legs));
}

#[test]
fn the_water_is_used_up() {
    let left = |k: MobKind| { let mut w = with(k); w.lab_pour(Stuff::Water, AT.0, AT.1); pin(&mut w, 2.); w.pools.on(AT.0 as i32, AT.1 as i32, |s| s == Stuff::Water) };
    let (it, golem) = (left(MobKind::Cinder), left(MobKind::Golem));
    assert!(it < golem * 0.6, "{it} {golem}");
}

#[test]
fn blood_ice_and_cold_do_it_as_well() {
    for s in [Stuff::Blood, Stuff::Ice] { let mut w = cinder(); w.lab_pour(s, AT.0, AT.1); pin(&mut w, 1.); assert!(set(&w) > 0.1, "{s:?} {}", set(&w)); }
    let mut w = cinder();
    w.lab_wisp(AT.0, AT.1);
    pin(&mut w, 2.);
    assert!(set(&w) > 0.3, "a wisp: {}", set(&w));
    let mut w = cinder();
    (w.player.x, w.player.y, w.player.ether, w.player.craft.power) = (AT.0, AT.1 + 3., 60., powers::Power::Set);
    pin(&mut w, 0.1);
    for k in 0..12 { step(&mut w, Input { power: k == 0, ..Default::default() }); }
    assert!(set(&w) > 0.3, "the power: {}", set(&w));
}

#[test]
fn set_through_it_is_a_statue_and_one_blow_is_enough() {
    let mut w = cinder();
    pond(&mut w, AT);
    pin(&mut w, 3.);
    assert!(w.mobs[0].stiff() && own(&w) == 1);
    let at = (w.mobs[0].x, w.mobs[0].y);
    (w.player.x, w.player.y) = (AT.0, AT.1 + 1.);
    w.mobs[0].set(Mode::Chase);
    hunts(&mut w, 2.);
    assert_eq!((w.mobs[0].x, w.mobs[0].y, w.player.lives), (at.0, at.1, 9), "it cannot bend");
    wield(&mut w, Weapon::Sword);
    let worth = all(&w);
    blow(&mut w, 1.2, -0.1);
    assert!(w.mobs.iter().all(|m| m.mode == Mode::Dead) && (all(&w) - worth).abs() < 0.5);
    assert!(blows(Weapon::Sword, 1.2, None, |_| {}) >= 4);
}

#[test]
fn what_has_set_breaks_off_in_lumps() {
    let legs = |wetted: bool, a: Weapon, old: bool| {
        let mut w = cinder();
        // Nothing is new to them, or slag in water would pay for itself.
        w.fate.tried = gem_matter::bank::Pair::all().collect();
        pin(&mut w, 0.1);
        wield(&mut w, a);
        if wetted { wet(&mut w, 0.7); }
        let (left, worth) = (w.mobs[0].body.left, all(&w));
        let hurt = blow_on(&mut w, 1.2, -0.85, old);
        // Nobody counts the grains of a body before something happens to it.
        let left = if left == 0 { w.mobs[0].body.skin.len() as _ } else { left };
        assert!((all(&w) - worth).abs() < 0.5, "{} of {worth}", all(&w));
        (hurt, (left as f32 - w.mobs[0].body.left as f32) / w.mobs[0].body.skin.len() as f32)
    };
    let (set, runs) = (legs(true, Weapon::Sword, false), legs(false, Weapon::Sword, false));
    assert!(set.0 == 2 * runs.0 && set.1 > runs.1 * 2., "{set:?} {runs:?}");
    // Long cold, it takes something heavy.
    let (axe, sword) = (legs(true, Weapon::Axe, true), legs(true, Weapon::Sword, true));
    assert!(axe.0 == 8 && sword.0 == 2 && axe.1 > sword.1 * 2., "{axe:?} {sword:?}");
}

// ------------------------------------------------------------ and hot again
#[test]
fn a_fire_makes_it_run_again_sooner_than_its_heart_does() {
    let after = |fire: bool| {
        let mut w = cinder();
        pond(&mut w, AT);
        pin(&mut w, 3.);
        unpond(&mut w, AT);
        if fire { w.lab_light(AT.0, AT.1); }
        pin(&mut w, 2.5);
        (set(&w), w)
    };
    let (hot, mut cold) = (after(true).0, after(false));
    assert!(hot < 0.45 && cold.0 > 0.7, "{hot} {}", cold.0);
    // Left alone it gets there too, and is as it was: colour, light and all.
    pin(&mut cold.1, 40.);
    assert_eq!(set(&cold.1), 0.);
    assert!(plan(cold.1.mobs[0].figure()).slots.iter().zip(&cold.1.mobs[0].body.skin).all(|(s, k)| (k.stuff, k.rgb, k.glow) == (s.stuff, s.rgb, s.glow)));
}

#[test]
fn stiff_it_goes_to_a_fire_unless_you_are_at_its_throat() {
    let goes = |wetted: bool, near: bool| {
        let mut w = cinder();
        if wetted { pond(&mut w, AT); pin(&mut w, 1.1); unpond(&mut w, AT); }
        w.lab_light(13.5, 6.5);
        pin(&mut w, 0.5);
        (w.player.x, w.player.y) = if near { (AT.0 - 0.9, AT.1) } else { (4.5, 6.) };
        w.mobs[0].set(Mode::Chase);
        let mut most: f32 = 0.;
        for _ in 0..180 { w.mobs[0].timer = 9.; step(&mut w, Input::default()); most = most.max(w.mobs[0].x); }
        most - AT.0
    };
    let (stiff, hot, busy) = (goes(true, false), goes(false, false), goes(true, true));
    assert!(stiff > 1.5 && hot < 0.5 && busy < 0.5, "{stiff} {hot} {busy}");
}

/// It goes round water, and through it when there is no other way or it has waited long enough.
#[test]
fn it_shuns_water_and_can_be_drawn_through_it() {
    let mut w = cinder();
    (w.floor.things, w.floor.made) = Default::default();
    for x in 2..17 { let i = w.floor.idx(x as f32 + 0.5, 8.5); w.floor.tiles[i] = Tile::Water; }
    (w.player.x, w.player.y) = (9.5, 11.);
    assert!(w.dreads(&w.mobs[0], 9.5, 8.5) && !w.dreads(&w.mobs[0], 9.5, 7.5));
    w.mobs[0].set(Mode::Chase);
    let mut crossed = None;
    for k in 0..60 * 12 { w.mobs[0].timer = 9.; step(&mut w, Input::default()); if w.wades(w.mobs[0].x, w.mobs[0].y) { crossed = Some(k); break; } }
    let k = crossed.expect("it comes in the end");
    assert!(k > 120, "after {k} steps");
    hunts(&mut w, 0.6);
    assert!(set(&w) > 0.05, "{}", set(&w));
    // Golems do not care.
    let g = with(MobKind::Golem);
    assert!(!w.dreads(&g.mobs[0], 9.5, 8.5));
}

// ------------------------------------------------------------ what it leaves
#[test]
fn a_dead_one_lies_as_slag_for_a_while_and_a_broken_statue_does_not() {
    let pool = |statue: bool| {
        let mut w = cinder();
        pin(&mut w, 0.1);
        if statue { pond(&mut w, AT); pin(&mut w, 3.); unpond(&mut w, AT); }
        wield(&mut w, Weapon::Sword);
        for _ in 0..9 { if w.mobs[0].mode != Mode::Dead { blow(&mut w, 1.2, -0.1); } }
        let n = |w: &World| w.pools.cells.iter().filter(|c| sears(c.stuff)).count();
        let had = n(&w);
        for _ in 0..60 * 11 { step(&mut w, Input::default()); }
        (had, n(&w))
    };
    let (runs, stone) = (pool(false), pool(true));
    assert!(runs.0 >= 5 && runs.1 == 0 && stone.0 <= 2, "{runs:?} {stone:?}");
}

/// However long it goes on, and on the worst of floors, there is somewhere to stand, and a way there.
#[test]
fn it_never_makes_a_floor_that_cannot_be_left() {
    let mut w = cinder();
    for k in 0..4 { w.lab_pour(Stuff::Oil, 6.5 + 2. * k as f32, 8.); }
    wield(&mut w, Weapon::Sword);
    (w.player.x, w.player.y) = (9.5, 8.5);
    w.mobs[0].set(Mode::Chase);
    let mut worst = 0;
    for k in 0..60 * 40 {
        let m = &mut w.mobs[0];
        if m.mode != Mode::Dead { (m.hp, m.timer) = (9, 9.); }
        let to = (w.mobs[0].x - w.player.x, w.mobs[0].y - w.player.y);
        step(&mut w, Input { attack: k % 45 == 0, aim: Some(to.1.atan2(to.0)), ..Default::default() });
        if k % 10 != 0 { continue; }
        let slag = w.pools.cells.iter().filter(|c| sears(c.stuff)).count();
        worst = worst.max(slag);
        // Out of what is under one's feet in a second's walk.
        let hot = |x: f32, y: f32| w.pools.at(x, y).is_some_and(|(s, d)| sears(s) && d > 0.35) || w.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == (x as i32, y as i32));
        let free = (0..16).any(|a| { let a = a as f32 * std::f32::consts::FRAC_PI_8; [1., 1.8, 2.6].iter().any(|r| { let (x, y) = (w.player.x + a.cos() * r, w.player.y + a.sin() * r); w.floor.tile(x, y) == Tile::Floor && !hot(x, y) }) });
        assert!(free, "at {k}");
    }
    println!("{worst} cells of slag at worst");
    assert!(worst < 48, "three tiles of it at the very most: {worst}");
}

// ------------------------------------------------------------ and like the others
#[test]
fn it_comes_and_strikes_and_can_be_seen_to() {
    let mut w = cinder();
    (w.player.x, w.player.y) = (AT.0, AT.1 + 4.);
    w.mobs[0].set(Mode::Chase); w.mobs[0].timer = 9.;
    let (mut drawn, mut hurt) = (0, false);
    for _ in 0..60 * 12 { step(&mut w, Input::default()); if !hurt && w.mobs[0].mode == Mode::Windup { drawn += 1; } hurt |= w.player.lives < 9; }
    assert!(hurt && drawn > 24, "{hurt} {drawn}");
    assert_eq!(w.events.iter().find(|e| e.kind == nature(MobKind::Cinder).unwrap().voice).map(|e| e.mob), Some(Some(MobKind::Cinder)));
}

#[test]
fn it_does_the_same_twice() {
    let go = || {
        let mut w = cinder();
        w.lab_pour(Stuff::Water, 8.5, 8.);
        w.lab_pour(Stuff::Oil, 11.5, 8.);
        (w.player.x, w.player.y) = (9.5, 9.);
        for k in 0..60 * 12 { for m in &mut w.mobs { if m.mode == Mode::Idle { m.set(Mode::Chase); } m.timer = 9.; } step(&mut w, Input { attack: k % 50 == 0, mx: ((k / 90) as f32).sin(), my: ((k / 70) as f32).cos(), ..Default::default() }); }
        (w.mobs.iter().map(|m| (m.x.to_bits(), m.y.to_bits(), m.hp, m.body.left)).collect::<Vec<_>>(), w.grains.len(), w.pools.cells.len())
    };
    assert_eq!(go(), go());
}
