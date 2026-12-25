//! What a stuff in the player's own body does, and how it is lost.

use gem_core::ether::Body;
use gem_core::limbs::{Limbs, Place, casts, dress};
use gem_core::map::{MobKind, ThingKind};
use gem_core::tuning::limbs::*;
use gem_core::tuning::*;
use gem_core::wounds::{Ail, Bites};
use gem_core::*;
use gem_matter::{Figure, Stuff, Zone, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
/// The lab with nobody in it, and the player in the middle, looking up.
fn alone() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.set_bites(Bites::Full);
    (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 7.5, 9.5, 7.5);
    for _ in 0..100 { step(&mut w, Input::default()); }
    w.events.clear();
    w
}
fn step(w: &mut World, i: Input) { w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); if let Err(e) = w.audit() { panic!("{e}"); } }
fn stand(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as u32 { step(w, Input::default()); } }
fn arm(w: &World) -> Option<(Stuff, u16)> { of(w, Place::Hands) }
fn leg(w: &World) -> Option<(Stuff, u16)> { of(w, Place::Legs) }
fn of(w: &World, p: Place) -> Option<(Stuff, u16)> { w.player.limbs.of(p).map(|l| (l.stuff, l.left)) }
fn heard(w: &World, e: Ev) -> usize { w.events.iter().filter(|x| x.kind == e).count() }
/// Whoever is made to swing at the player from the left (-1), in front (0) or from the right (1).
fn swung(w: &mut World, side: f32) {
    let a = UP + side * 1.4;
    let (x, y) = (w.player.x + a.cos(), w.player.y + a.sin());
    let id = w.lab_guard(x, y, false);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.face = (w.player.y - y).atan2(w.player.x - x);
    m.set(Mode::Windup);
    for _ in 0..90 { step(w, Input::default()); if heard(w, Ev::Hurt) > 0 { w.mobs.clear(); return; } }
    panic!("it never hit");
}
fn kicked(w: &mut World) -> (i32, Mode) {
    let (x, y) = (w.player.x, w.player.y);
    let id = w.lab_guard(x, y - 1.1, false);
    { let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); m.set(Mode::Chase); m.face = -UP; }
    let hp = w.mobs[0].hp;
    step(w, Input { kick: true, ..Default::default() });
    for _ in 0..(gem_core::tuning::kick::WINDUP / DT) as u32 + 3 { step(w, Input::default()); }
    let m = &w.mobs[0];
    let out = (hp - m.hp, m.mode);
    w.mobs.clear();
    out
}
fn near(w: &mut World, k: ThingKind, on: bool) -> usize { let (x, y) = (w.player.x, w.player.y - 0.9); let t = w.floor.add_thing(k, x, y, 0); t.on = on; t.id }
fn give(w: &mut World, s: Stuff, n: u16) { w.lab_store(s, n); }

#[test]
fn the_arm_that_is_hit_is_the_arm_that_is_iron() {
    let (mut left, mut right, mut flesh) = (alone(), alone(), alone());
    for w in [&mut left, &mut right] { w.lab_limb(Place::Hands, Stuff::Iron, 1.); }
    swung(&mut left, -1.); swung(&mut right, 1.); swung(&mut flesh, -1.);
    // The heart is gone all the same; but iron neither bleeds nor is shaken, and pays with itself.
    assert_eq!((left.player.lives, right.player.lives, flesh.player.lives), (8, 8, 8));
    assert_eq!((left.player.wounds.of(Ail::Bleed), left.player.wounds.of(Ail::Arm)), (0., 0.));
    assert!(arm(&left).unwrap().1 < TAKES && left.grains.iter().any(|g| g.stuff == Stuff::Iron));
    assert_eq!(arm(&right), Some((Stuff::Iron, TAKES)));
    for w in [&right, &flesh] { assert!(w.player.wounds.of(Ail::Bleed) > 0.); }
}
#[test]
fn a_heavier_foot_hits_harder_and_pushes_as_before() {
    let with = |s: Option<Stuff>| { let mut w = alone(); if let Some(s) = s { w.lab_limb(Place::Legs, s, 1.); } kicked(&mut w) };
    let (flesh, wood, stone, iron) = (with(None), with(Some(Stuff::Wood)), with(Some(Stuff::Stone)), with(Some(Stuff::Iron)));
    assert_eq!((flesh.0, wood.0), (0, 0));
    assert!(stone.0 > 0 && iron.0 > stone.0, "stone {stone:?}, iron {iron:?}");
    assert!(iron.1 == Mode::Dead || iron.1 == flesh.1, "{iron:?} {flesh:?}");
    // With a shield up it is the foot that lands all the same, and no harder for it.
    let mut w = alone();
    w.lab_limb(Place::Legs, Stuff::Iron, 1.);
    w.lab_shield(None);
    assert_eq!(kicked(&mut w).0, iron.0);
}
#[test]
fn the_mould_takes_what_it_says_and_gives_a_leg() {
    let mut w = alone();
    let i = near(&mut w, ThingKind::Forge, true);
    give(&mut w, Stuff::Iron, TAKES + 50);
    w.player.ether = 10.;
    step(&mut w, Input::default());
    assert!(w.moulds().is_some_and(|m| !m.3), "too little ether");
    w.player.ether = 50.;
    step(&mut w, Input::default());
    let p = w.prompt.clone().unwrap();
    assert!(p.ok && p.text.contains("left leg"), "{}", p.text);
    step(&mut w, Input { use_: true, ..Default::default() });
    assert_eq!((leg(&w), w.player.craft.store.of(Stuff::Iron)), (Some((Stuff::Iron, TAKES)), 50));
    assert!(w.player.ether <= 50. - ETHER + 0.01);
    assert!(w.player.limbs.loud() > 1.2 && w.moulds().is_none());
    // What cracks, burns or runs is not cast.
    assert!(w.floor.things[i].on && casts(Stuff::Iron) && ![Stuff::Wood, Stuff::Stone, Stuff::Ice, Stuff::Bone, Stuff::Gem].into_iter().any(casts));
}
/// With an edge to be had as well there is something to choose, and what is chosen there goes on the tape.
#[test]
fn the_table_at_the_forge_lists_the_leg() {
    use gem_core::craft::Work;
    let can = |w: &World, k: Work| w.bench().and_then(|b| b.jobs.into_iter().find(|j| j.work == k)).map(|j| j.can.is_ok());
    let mut w = alone();
    let i = near(&mut w, ThingKind::Anvil, false);
    give(&mut w, Stuff::Iron, TAKES);
    give(&mut w, Stuff::Bone, 200);
    step(&mut w, Input::default());
    assert_eq!(can(&w, Work::Mould(Stuff::Iron)), None, "an anvil is no mould");
    w.floor.things[i].gone = true;
    near(&mut w, ThingKind::Forge, true);
    step(&mut w, Input::default());
    assert_eq!(can(&w, Work::Mould(Stuff::Iron)), Some(false), "there is no ether for it");
    assert!(w.work_bench(Work::Mould(Stuff::Iron)).is_err() && leg(&w).is_none());
    w.player.ether = 50.;
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_some() && can(&w, Work::Heat).is_none(), "a foot of flesh is not held in there");
    tape::Between::Mould(Stuff::Iron).on(&mut w);
    assert_eq!(leg(&w), Some((Stuff::Iron, TAKES)));
    w.lab_limb_is(Place::Legs, 0., 0.);
    step(&mut w, Input::default());
    tape::Between::Heat.on(&mut w);
    assert!(w.player.limbs.of(Place::Legs).unwrap().sears());
    w.audit().unwrap();
}
/// Poison goes round with the blood.
#[test]
fn poison_finds_nothing_in_veins_full_of_oil() {
    let ill = |s: Option<Stuff>| {
        let mut w = alone();
        if let Some(s) = s { w.lab_limb(Place::Blood, s, 1.); }
        let (x, y) = (w.player.x, w.player.y);
        for _ in 0..200 { w.lab_pour(Stuff::Venom, x, y); }
        stand(&mut w, 2.);
        w.player.ill
    };
    assert!(ill(None) > 0.);
    assert_eq!(ill(Some(Stuff::Oil)), 0.);
}
#[test]
fn hot_iron_is_stood_on_and_water_makes_it_brittle() {
    let mut w = alone();
    w.lab_limb(Place::Legs, Stuff::Iron, 1.);
    near(&mut w, ThingKind::Brazier, true);
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().unwrap().text.contains("in the coals"), "{:?}", w.prompt);
    let lives = w.player.lives;
    step(&mut w, Input { use_: true, ..Default::default() });
    assert!(w.player.limbs.of(Place::Legs).unwrap().sears() && w.player.lives == lives);
    stand(&mut w, 20.);
    assert!(!w.player.limbs.of(Place::Legs).unwrap().sears(), "it cools by itself");
    assert_eq!(w.player.limbs.of(Place::Legs).unwrap().frail, 0.);
    // The same into water.
    let mut w = alone();
    w.lab_limb(Place::Legs, Stuff::Iron, 1.);
    w.lab_limb_is(Place::Legs, 200., 0.);
    let (x, y) = (w.player.x, w.player.y);
    for k in 0..6 { w.lab_pour(Stuff::Water, x, y - 0.5 - 0.15 * k as f32); }
    step(&mut w, Input { kick: true, pitch: -0.9, ..Default::default() });
    for _ in 0..40 { step(&mut w, Input { pitch: -0.9, ..Default::default() }); }
    let l = *w.player.limbs.of(Place::Legs).unwrap();
    assert!(l.heat == 0. && l.frail > 0., "{l:?}");
}
/// Legs that do not burn walk through a fire until they glow: iron for a moment, stone for longer, and wood, flesh or what is left of a
/// thin shell not at all. It is said before it hurts.
#[test]
fn legs_of_stone_stand_in_a_fire_longer_than_legs_of_iron() {
    let bears = |s: Option<(Stuff, f32)>| {
        let mut w = alone();
        if let Some((s, share)) = s { w.lab_limb(Place::Legs, s, share); }
        let (lives, mut warned) = (w.player.lives, None);
        for k in 0..60 * 12 {
            let (x, y) = (w.player.x, w.player.y);
            w.lab_light(x, y);
            step(&mut w, Input::default());
            if w.notice.contains("has come through") && warned.is_none() { warned = Some(k as f32 * DT); }
            if w.player.lives < lives { return (k as f32 * DT, warned); }
        }
        (12., warned)
    };
    let (flesh, wood, iron, stone, gem) = (bears(None).0, bears(Some((Stuff::Wood, 1.))).0, bears(Some((Stuff::Iron, 1.))), bears(Some((Stuff::Stone, 1.))), bears(Some((Stuff::Gem, 1.))));
    assert!((wood - flesh).abs() < 0.1 && (bears(Some((Stuff::Iron, 0.4))).0 - flesh).abs() < 0.1, "flesh {flesh}, wood {wood}");
    assert!(iron.0 > flesh + 0.8 && iron.0 < 3. && stone.0 > iron.0 * 2. && gem.0 > stone.0, "flesh {flesh}, iron {iron:?}, stone {stone:?}, gem {gem:?}");
    assert!(iron.1.unwrap() < iron.0 - 0.4 && stone.1.unwrap() < stone.0 - 1., "iron {iron:?}, stone {stone:?}");
}

#[test]
fn brittle_it_comes_off_whole_and_nothing_is_made_of_it() {
    let mut w = alone();
    w.lab_limb(Place::Hands, Stuff::Iron, 1.);
    w.lab_limb_is(Place::Hands, 0., 9.);
    let had = w.player.craft.store.of(Stuff::Iron) as u32;
    let (x, y) = (w.player.x - 0.9, w.player.y);
    let id = w.lab_beast(MobKind::Warden, x, y);
    { let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); m.face = 0.; m.set(Mode::Windup); }
    for _ in 0..120 { step(&mut w, Input::default()); if heard(&w, Ev::LimbGoes) > 0 { break; } }
    assert_eq!(arm(&w), None);
    let l = w.lost.last().expect("it lies there");
    assert!(l.body.left > 100 && l.body.skin.iter().filter(|s| s.held).all(|s| s.stuff == Stuff::Iron), "{}", l.body.left);
    // Gathered up again, it is no more than it was.
    w.mobs.clear();
    for k in 0..(20. / DT) as u32 { let at = w.lost.first().map_or((w.player.x, w.player.y - 1.), |l| (l.at.0, l.at.1)); let a = (at.1 - w.player.y).atan2(at.0 - w.player.x); step(&mut w, Input { aim: Some(a), mx: a.cos() * 0.3 * (k % 2) as f32, my: a.sin() * 0.3 * (k % 2) as f32, ..Default::default() }); }
    let has = w.player.craft.store.of(Stuff::Iron) as u32;
    assert!(has > had && has <= had + TAKES as u32, "{had} and then {has}");
}
#[test]
fn bile_pits_it_and_there_is_flesh_beneath() {
    let mut w = alone();
    w.lab_limb(Place::Legs, Stuff::Iron, 0.3);
    let (x, y) = (w.player.x, w.player.y);
    for _ in 0..60 { w.lab_pour(Stuff::Bile, x, y); stand(&mut w, 0.2); if w.player.limbs.of(Place::Legs).is_none() { break; } }
    assert!(w.player.limbs.of(Place::Legs).is_none() && heard(&w, Ev::LimbGoes) == 1);
    assert_eq!(w.player.limbs, Limbs::default());
}
#[test]
fn it_is_in_the_save_and_nonsense_is_flesh() {
    let mut w = World::new(9, Delver::ALL[0]);
    w.lab_limb(Place::Hands, Stuff::Iron, 0.5);
    w.lab_limb_is(Place::Hands, 40., 3.);
    w.lab_checkpoint();
    let r = World::resume(w.checkpoint()).unwrap();
    assert_eq!((r.player.limbs.clone(), r.checkpoint()), (w.player.limbs.clone(), w.checkpoint()));
    let bad = w.checkpoint().replace("Hands:Iron:200", "Hands:Iron:9999");
    assert!(bad != w.checkpoint());
    assert_eq!(World::resume(&bad).unwrap().player.limbs, Limbs::default());
    let old: String = w.checkpoint().split(' ').filter(|p| !p.starts_with("limbs=")).collect::<Vec<_>>().join(" ");
    assert_eq!(World::resume(&old).unwrap().player.limbs, Limbs::default());
}
#[test]
fn it_is_on_the_tape() {
    let mut w = alone();
    let was = tape::sums(&w);
    w.lab_limb(Place::Hands, Stuff::Iron, 0.5);
    assert_ne!(was, tape::sums(&w));
}
#[test]
fn one_sees_as_much_of_it_as_there_is_and_only_on_that_arm() {
    let made = |share: f32, f: Figure| {
        let mut w = alone();
        let (place, zones) = if f == Figure::LegKick { (Place::Legs, [Zone::LegL, Zone::LegR]) } else { (Place::Hands, [Zone::ArmL; 2]) };
        w.lab_limb(place, Stuff::Iron, share);
        let mut b: Body = gem_core::gear::hand(f, None, &w.player.gear, 0);
        let before = b.skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron).count();
        dress(&mut b, f, &w.player.limbs);
        (b.skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron).count() - before, plan(f).slots.iter().filter(|s| zones.contains(&s.zone) && !s.worn && s.stuff != Stuff::Iron).count())
    };
    for f in [Figure::LegKick, Figure::ArmLantern] {
        let (whole, half, all) = (made(1., f).0, made(0.5, f).0, made(1., f).1);
        assert!(all > 500 && whole == all && half > all / 3 && half < all * 2 / 3, "{f:?}: {half} of {whole} of {all}");
    }
    assert_eq!(made(1., Figure::ArmSword).0, 0);
}
/// Whoever looks at the player sees legs of iron and a skin of bone on all of them, and nothing of what is in the veins.
#[test]
fn others_see_it_on_the_whole_figure() {
    let f = Figure::Bonehand;
    let on = |place: Place, s: Stuff| {
        let mut w = alone();
        w.lab_limb(place, s, 1.);
        let mut b = Body::whole(f);
        let was: Vec<Stuff> = b.skin.iter().map(|g| g.stuff).collect();
        dress(&mut b, f, &w.player.limbs);
        let mut zones: Vec<Zone> = b.skin.iter().zip(was).zip(&plan(f).slots).filter(|((g, was), _)| g.stuff == s && *was != s).map(|(_, s)| s.zone).collect();
        zones.sort_by_key(|z| *z as u8);
        zones.dedup();
        zones
    };
    assert_eq!(on(Place::Legs, Stuff::Iron), [Zone::LegL, Zone::LegR]);
    assert_eq!(on(Place::Hands, Stuff::Iron), [Zone::ArmL]);
    assert_eq!(on(Place::Skin, Stuff::Creeper), [Zone::Head, Zone::Heart, Zone::Torso, Zone::ArmL, Zone::ArmR, Zone::LegL, Zone::LegR]);
    assert_eq!(on(Place::Blood, Stuff::Oil), []);
    // One's own hands have neither.
    for f in [Figure::LegKick, Figure::ArmLantern, Figure::ArmSword] { assert!(plan(f).slots.iter().all(|s| !matches!(s.zone, Zone::Head | Zone::Torso) && (f == Figure::LegKick || !matches!(s.zone, Zone::LegL | Zone::LegR))), "{f:?}"); }
}

/// Whoever is overgrown and keeps still is hardly lit by a fire next to them. Moving, or with the lamp up, they are seen as anybody is,
/// and a skin of iron hides nobody.
#[test]
fn a_skin_that_grows_hides_whoever_stands_still() {
    let lit = |skin: Option<Stuff>, lamp: bool, mx: f32| {
        let mut w = alone();
        near(&mut w, ThingKind::Brazier, true);
        if let Some(s) = skin { w.lab_limb(Place::Skin, s, 1.); }
        w.player.lamp_up = lamp;
        for _ in 0..90 { step(&mut w, Input::default()); }
        for _ in 0..6 { step(&mut w, Input { mx, ..Default::default() }); }
        w.player.exposure
    };
    let (bare, moss, walks, lamp, iron) = (lit(None, false, 0.), lit(Some(Stuff::Creeper), false, 0.), lit(Some(Stuff::Creeper), false, 1.), lit(Some(Stuff::Creeper), true, 0.), lit(Some(Stuff::Iron), false, 0.));
    println!("bare {bare}, creeper {moss}, walking {walks}, lamp up {lamp}, iron {iron}");
    assert!(bare > 0.5 && moss < 0.28 && moss < bare * 0.5, "{bare} and {moss}");
    assert!(walks > bare * 0.7 && lamp > 0.62 && iron == bare);
    // And that is what creatures go by.
    let sees = |skin: bool| {
        let mut w = alone();
        near(&mut w, ThingKind::Brazier, true);
        if skin { w.lab_limb(Place::Skin, Stuff::Fungus, 1.); }
        w.player.lamp_up = false;
        for _ in 0..90 { step(&mut w, Input::default()); }
        let q = w.as_quarry();
        let far = |d: f32| { let mut m = World::lab(5).mobs[0].clone(); (m.kind, m.x, m.y, m.face, m.h) = (MobKind::Bonehand, w.player.x - d, w.player.y, 0., 0.); w.notices(&m, &q).is_some() };
        (1..60).map(|k| k as f32 * 0.1 + 0.7).take_while(|d| w.floor.tile(w.player.x - d, w.player.y).open() && far(*d)).count()
    };
    let (open, hidden) = (sees(false), sees(true));
    assert!(hidden < open, "seen from {hidden} steps off, and without it from {open}");
}
/// What is heavy enough goes down as far as the floor gives: spikes cannot spring for as long as they are stood on, and thin ground wears out
/// sooner. The plate of a machine only pulls, and that it does under anybody: once, and not again while they stand there.
#[test]
fn heavy_legs_hold_a_trap_down_and_wear_thin_ground() {
    let trodden = |legs: Option<Stuff>| {
        let mut w = alone();
        if let Some(s) = legs { w.lab_limb(Place::Legs, s, 1.); }
        let (x, y) = (w.player.x, w.player.y);
        let i = w.floor.add_thing(ThingKind::Spikes, x, y, 0).id;
        stand(&mut w, 3.);
        (w.player.lives, w.floor.things[i].state, w.floor.things[i].on)
    };
    let (flesh, wood, iron) = (trodden(None), trodden(Some(Stuff::Wood)), trodden(Some(Stuff::Iron)));
    assert!(flesh.0 < 9 && wood.0 < 9, "{flesh:?} {wood:?}");
    assert_eq!(iron, (9, 1, true));
    for legs in [None, Some(Stuff::Iron)] {
        let mut w = alone();
        if let Some(s) = legs { w.lab_limb(Place::Legs, s, 1.); }
        let (x, y) = (w.player.x, w.player.y);
        let i = w.floor.add_thing(ThingKind::Dart, x, y, 0).id;
        assert!(w.machine_for(i), "no wall to shoot from");
        let darts = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Wallbow).map(|t| t.v as i32).sum::<i32>();
        let had = darts(&w);
        stand(&mut w, 9.);
        assert_eq!(had - darts(&w), 1, "{legs:?}");
    }
    let weighs = |s: Option<Stuff>| { let mut w = alone(); if let Some(s) = s { w.lab_limb(Place::Legs, s, 1.); } w.weight_on(w.player.x.floor() as i32, w.player.y.floor() as i32) };
    let (flesh, wood, stone, iron) = (weighs(None), weighs(Some(Stuff::Wood)), weighs(Some(Stuff::Stone)), weighs(Some(Stuff::Iron)));
    assert!(wood < flesh && flesh < stone && stone < iron, "{wood} {flesh} {stone} {iron}");
}
