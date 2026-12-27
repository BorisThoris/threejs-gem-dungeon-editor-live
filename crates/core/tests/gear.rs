//! What the player carries wears out, does its work until it has, and can be put right.

use gem_core::map::{Goods, ThingKind};
use gem_core::tuning::gear::*;
use gem_core::*;
use gem_matter::{Figure, Stuff, Zone};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
/// The lab, with the player `d` in front of the guard, who is up.
fn meet(clad: bool, d: f32) -> World {
    let mut w = World::lab(5);
    let m = &mut w.mobs[0];
    (m.clad, m.y, m.py) = (clad, 6., 6.);
    m.set(Mode::Stagger);
    (w.player.x, w.player.y, w.player.px, w.player.py) = (m.x, 6. + d, m.x, 6. + d);
    for _ in 0..40 { w.mobs[0].set(Mode::Stagger); w.step(&Input { aim: Some(UP), ..Default::default() }); }
    w.events.clear();
    w
}
fn step(w: &mut World, i: Input) { w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn heard(w: &World, e: Ev) -> usize { w.events.iter().filter(|x| x.kind == e).count() }
/// One blow, from close by; the guard stands still for it.
fn blow(w: &mut World) {
    if let Some(m) = w.mobs.iter().find(|m| m.mode != Mode::Dead) { w.player.y = m.y + 1.2; }
    for k in 0..75 { if let Some(m) = w.mobs.iter_mut().find(|m| m.mode != Mode::Dead) { m.set(Mode::Stagger); } step(w, Input { attack: k == 0, ..Default::default() }); }
}
/// Everything there is that is worth anything, wherever it is.
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether + w.player.gear.worth() }
/// The guard is dead in one blow, and what he wore is on the floor between him and the player.
fn suit() -> World {
    let mut w = meet(true, 1.2);
    w.mobs[0].hp = 1;
    w.player.weapon = Weapon::Axe;
    blow(&mut w);
    // Turned to the wall, so that no grain is on its way to the purse.
    wait(&mut w, 1.);
    assert_eq!(w.mobs[0].mode, Mode::Dead);
    let l = w.lost.iter().find(|l| l.suit.is_some()).expect("what he wore");
    assert!(l.rests);
    (w.player.x, w.player.y) = (l.at.0, l.at.1 + 0.8);
    step(&mut w, Input::default());
    w
}
fn dressed() -> World {
    let mut w = suit();
    let p = w.prompt.clone().expect("something to use");
    assert!(p.text.starts_with("Put on"), "{}", p.text);
    step(&mut w, Input { use_: true, ..Default::default() });
    assert!(w.player.gear.armour() > SUIT_LEAST, "{}", w.player.gear.armour());
    w
}
/// The Bonehand's own blow, from the side `a` radians round from where the player looks.
fn struck(w: &mut World, a: f32) {
    w.mobs.clear();
    w.events.clear();
    let (x, y) = (w.player.x + (UP + a).cos(), w.player.y + (UP + a).sin());
    let id = w.lab_guard(x, y, false);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.face = (w.player.y - y).atan2(w.player.x - x);
    m.set(Mode::Windup);
    for _ in 0..90 { step(w, Input::default()); if saw(w, Ev::Hurt) || saw(w, Ev::Plated) { break; } }
    assert!(saw(w, Ev::Hurt) || saw(w, Ev::Plated), "it hit");
    w.mobs.clear();
}

#[test]
fn iron_takes_the_edge_off_and_bone_does_not() {
    let (mut bare, mut clad) = (meet(false, 1.3), meet(true, 1.3));
    // His pick and his hat are iron too, and a blade may meet those.
    bare.mobs[0].strip(&[Zone::Held, Zone::Head]);
    for w in [&mut bare, &mut clad] { (w.mobs[0].max_hp, w.mobs[0].hp) = (40, 40); for _ in 0..4 { blow(w); } }
    assert_eq!(bare.player.gear.dull[0], 0.);
    assert!(clad.player.gear.dull[0] > 0.05 && saw(&clad, Ev::Nick), "{}", clad.player.gear.dull[0]);
    // And it can be seen: what is gone from the edge is gone from the hand.
    let left = |w: &World| gear::hand(Figure::ArmSword, Some(Weapon::Sword), &w.player.gear, 0).left;
    assert!(left(&clad) < left(&bare), "{} of {}", left(&clad), left(&bare));
}

#[test]
fn a_wall_is_as_hard_as_a_blade() {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (9.5, 2.6);
    blow(&mut w);
    assert!(saw(&w, Ev::Clang) && w.player.gear.dull[0] > 0.);
    (w.player.y, w.player.gear.dull[0]) = (5.5, 0.);
    w.events.clear();
    blow(&mut w);
    assert!(!saw(&w, Ev::Clang) && w.player.gear.dull[0] == 0., "and the air is not");
}

#[test]
fn a_blunt_blade_is_slower_through_armour_and_still_gets_there() {
    let from = |dull: f32, clad: bool, arm: Weapon, aside: f32| {
        let mut w = meet(clad, 1.2);
        w.player.x += aside;
        (w.player.weapon, w.player.gear.dull) = (arm, [dull; Weapon::ALL.len()].into());
        (1..40).find(|_| { blow(&mut w); w.mobs[0].mode == Mode::Dead }).expect("it can always be done")
    };
    // From five places side by side: whoever has been struck stands a little otherwise for the next blow, and a point that finds a gap once is luck.
    let blows = |dull: f32, clad: bool, arm: Weapon| [-0.1, -0.05, 0., 0.05, 0.1].map(|aside| from(dull, clad, arm, aside)).iter().sum::<i32>();
    for arm in [Weapon::Sword, Weapon::Spear, Weapon::Axe] {
        let (keen, blunt) = (blows(0., true, arm), blows(1., true, arm));
        println!("{arm:?}: {keen} blows keen, {blunt} blunt, {} on bone", blows(1., false, arm));
        assert!(blunt >= keen && blunt <= keen * 2 + 5, "{arm:?}: {keen} and {blunt}");
        // An axe has weight enough not to care.
        assert!(arm == Weapon::Axe || blunt > keen, "{arm:?} is no worse for it");
        assert_eq!(blows(0., false, arm), blows(1., false, arm), "bone does not ask how sharp it is");
    }
    // The first blow shows it best: how much iron it takes off.
    let bite = |dull: f32| { let mut w = meet(true, 1.2); (w.mobs[0].max_hp, w.mobs[0].hp) = (40, 40); w.player.gear.dull = [dull; Weapon::ALL.len()].into(); blow(&mut w); 1. - w.mobs[0].armour() };
    assert!(bite(1.) < bite(0.) * 0.85, "{} against {}", bite(1.), bite(0.));
}

#[test]
fn coals_and_ether_mend_it_and_so_does_the_man_with_the_counter() {
    let ruined = || { let mut w = World::lab(5); w.mobs.clear(); w.player.gear.dull[0] = 0.8; w.player.gear.cracked = true; w.player.lamp_up = false; w };
    let mut w = ruined();
    (w.player.x, w.player.y) = (lab::FIRE.0, lab::FIRE.1 + 1.);
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().unwrap().text.starts_with("Snuff"), "an empty purse mends nothing");
    w.player.ether = 30.;
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().unwrap().text.starts_with("Mend"));
    step(&mut w, Input { use_: true, ..Default::default() });
    assert!(saw(&w, Ev::Whet) && w.player.gear.dull[0] == 0. && !w.player.gear.cracked);
    assert_eq!(w.player.ether, 30. - (0.8 * EDGE_ETHER + GLASS_ETHER).ceil());
    assert!(w.prompt.as_ref().unwrap().text.starts_with("Snuff"), "and then it is a brazier again");

    let mut w = ruined();
    let (x, y) = (w.player.x, w.player.y);
    w.floor.add_thing(ThingKind::Shopkeeper, x, y - 1., 0);
    w.player.items.clear();
    w.player.gems = 3;
    step(&mut w, Input::default());
    step(&mut w, Input { use_: true, ..Default::default() });
    assert_eq!((w.player.gems, w.player.gear.dull[0], w.player.gear.cracked), (3 - MEND_PRICE, 0., false));

    // Oil comes with a glass to put it in.
    let mut w = ruined();
    let i = w.floor.add_thing(ThingKind::Stand, x, y - 1., 0).id;
    w.floor.things[i].goods = Goods::Oil;
    (w.player.gems, w.player.oil) = (3, 10.);
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().unwrap().text.contains("a new glass"));
    step(&mut w, Input { use_: true, ..Default::default() });
    assert!(!w.player.gear.cracked && w.player.oil > 10. && w.player.gear.dull[0] == 0.8);
}

#[test]
fn plates_off_the_dead_stand_in_for_hearts_until_they_are_gone() {
    let mut w = dressed();
    w.player.lamp_up = false;
    w.player.lives = 3;
    w.player.max_lives = 3;
    assert!(w.lost.iter().all(|l| l.suit.is_none()) && saw(&w, Ev::Rearm));
    let hand = |w: &World| gear::hand(Figure::LegKick, None, &w.player.gear, 0);
    let on = hand(&w).worn;
    assert!(on > 0, "and they are seen on the arms");
    let mut stopped = 0;
    while w.player.gear.plates.is_some() {
        let had = w.player.gear.armour();
        wait(&mut w, 1.6);
        let worth = all(&w);
        struck(&mut w, 0.);
        assert!((all(&w) - worth).abs() < 0.02, "a grain is worth the same whoever has it: {} {worth}", all(&w));
        assert_eq!(w.player.lives, 3);
        assert!(w.player.gear.armour() < had && !saw(&w, Ev::Hurt));
        stopped += 1;
    }
    assert!((1..=3).contains(&stopped), "{stopped}");
    assert!(hand(&w).worn == 0 && on > 0);
    wait(&mut w, 1.6);
    struck(&mut w, 0.);
    assert_eq!(w.player.lives, 2, "and then it is you");
}

#[test]
fn iron_does_not_keep_fire_out() {
    let mut w = dressed();
    let (had, lives) = (w.player.gear.armour(), w.player.lives);
    wait(&mut w, 1.6);
    let (x, y) = (w.player.x, w.player.y);
    w.lab_light(x, y);
    wait(&mut w, 1.);
    assert_eq!((w.player.gear.armour(), w.player.lives), (had, lives - 1));
}

#[test]
fn plates_are_heard() {
    // How far off a sleeper can be and still be woken by somebody running past.
    let wakes = |on: bool| (3..14).filter(|d| {
        let mut w = World::lab(5);
        if on { w.player.gear = dressed().player.gear.clone(); }
        (w.floor.things, w.floor.made) = Default::default();
        w.mobs.clear();
        w.player.lamp_up = false;
        (w.player.x, w.player.y) = (2.6, 10.5);
        w.lab_guard(2.6 + *d as f32, 5.5, false);
        for k in 0..40 { step(&mut w, Input { mx: if k / 10 % 2 == 0 { 1. } else { -1. }, sprint: true, ..Default::default() }); }
        assert_eq!(heard(&w, Ev::Clink) > 0, on);
        w.mobs[0].mode != Mode::Sleep
    }).count();
    let (light, heavy) = (wakes(false), wakes(true));
    assert!(heavy > light, "{light} and {heavy}");
}

#[test]
fn they_can_be_taken_off_and_put_on_again() {
    let mut w = dressed();
    let (on, worth) = (w.player.gear.armour(), all(&w));
    step(&mut w, Input { drop_key: true, ..Default::default() });
    assert_eq!(w.player.gear.armour(), 0.);
    assert!((all(&w) - worth).abs() < 0.01);
    step(&mut w, Input::default());
    step(&mut w, Input { use_: true, ..Default::default() });
    assert_eq!(w.player.gear.armour(), on);
    // A key goes first: it is what the button has always been for.
    w.player.keys = 1;
    step(&mut w, Input { drop_key: true, ..Default::default() });
    assert_eq!((w.player.keys, w.player.gear.armour()), (0, on));
}

#[test]
fn a_second_suit_fills_the_gaps_in_the_first_and_nothing_goes_missing() {
    let mut w = dressed();
    w.player.lamp_up = false;
    wait(&mut w, 1.6);
    struck(&mut w, 0.);
    let had = w.player.gear.armour();
    let mut other = suit();
    let l = other.lost.iter().position(|l| l.suit.is_some()).unwrap();
    let mut l = other.lost.swap_remove(l);
    (l.id, l.at.0, l.at.1) = (9999, w.player.x, w.player.y - 0.5);
    w.lost.push(l);
    let worth = all(&w);
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().unwrap().text.starts_with("Patch"));
    step(&mut w, Input { use_: true, ..Default::default() });
    assert!(w.player.gear.armour() > had, "{} from {had}", w.player.gear.armour());
    assert!((all(&w) - worth).abs() < 0.02, "{} {worth}", all(&w));
}

#[test]
fn a_blow_from_the_left_finds_the_lantern() {
    let at = |a: f32, up: bool| { let mut w = World::lab(5); w.mobs.clear(); wait(&mut w, 1.6); (w.player.lamp_up, w.player.raise) = (up, up as u8 as f32); struck(&mut w, a); w };
    assert!(!at(1.2, true).player.gear.cracked, "the other side");
    assert!(!at(-1.2, false).player.gear.cracked, "put away");
    let mut w = at(-1.2, true);
    assert!(w.player.gear.cracked && saw(&w, Ev::Crack));
    let whole = gear::Gear::default();
    assert!(gear::hand(Figure::ArmLantern, None, &w.player.gear, 0).left < gear::hand(Figure::ArmLantern, None, &whole, 0).left, "and it shows");
    let oil = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Oil).map(|c| c.deep).sum::<f32>();
    let (first, had) = (oil(&w), w.player.oil);
    assert!(first > 1., "{first}");
    wait(&mut w, 5.);
    assert!(w.player.oil < had - 2. && oil(&w) > first, "it drips");
    // Lowered it keeps what it has, and raised it never runs quite dry.
    w.player.lamp_up = false;
    let had = w.player.oil;
    wait(&mut w, 2.);
    assert_eq!(w.player.oil, had);
    w.player.lamp_up = true;
    wait(&mut w, 120.);
    assert!((w.player.oil - LEAKS_TO).abs() < 0.01, "{}", w.player.oil);
}

#[test]
fn a_checkpoint_keeps_what_is_worn_and_an_old_one_has_none() {
    let mut w = World::new(11, Delver::ALL[0]);
    w.player.gear = dressed().player.gear.clone();
    w.player.gear.dull[..6].copy_from_slice(&[0.31, 0., 1., 0., 0., 0.]);
    w.player.gear.dull[Weapon::Greatsword as usize] = 0.7;
    w.player.gear.cracked = true;
    w.player.gems = 99;
    // The next floor's checkpoint is written with all of it on.
    let stairs = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).map(|t| (t.x, t.y)).unwrap();
    w.mobs.clear();
    (w.player.x, w.player.y) = (stairs.0, stairs.1 + 0.4);
    for _ in 0..5 { let a = (stairs.1 - w.player.y).atan2(stairs.0 - w.player.x); w.step(&Input { aim: Some(a), use_: w.prompt.as_ref().is_some_and(|p| p.text.starts_with("Pay")), ..Default::default() }); }
    assert_eq!(w.depth, 2, "{:?}", w.prompt);
    let text = w.checkpoint().to_string();
    let back = World::resume(&text).unwrap();
    back.audit().unwrap();
    assert_eq!((back.player.gear.dull, back.player.gear.cracked, back.player.gear.armour()), (w.player.gear.dull, true, w.player.gear.armour()));
    assert_eq!(back.checkpoint(), text);
    let old: String = text.split(' ').filter(|p| !["dull=", "plates=", "cracked="].iter().any(|k| p.starts_with(k))).collect::<Vec<_>>().join(" ");
    let old = World::resume(&old).expect("a save from before there was any of this");
    assert_eq!((*old.player.gear.dull, old.player.gear.armour(), old.player.gear.cracked), ([0.; Weapon::ALL.len()], 0., false));
    // And one that somebody has been at.
    for (from, to) in [("cracked=1", "cracked=x"), ("plates=Ironhand:", "plates=Nobody:"), ("dull=0.31", "dull=NaN")] { assert!(text.contains(from)); World::resume(&text.replace(from, to)).unwrap().audit().unwrap(); }
}

#[test]
fn every_blade_shows_its_notches() {
    for (f, w) in [(Figure::ArmSword, Weapon::Sword), (Figure::ArmSpear, Weapon::Spear), (Figure::ArmAxe, Weapon::Axe)] {
        let (p, mut g) = (gem_matter::plan(f), gem_core::gear::Gear::default());
        let new = gem_core::gear::hand(f, Some(w), &g, 0);
        g.dull[w as usize] = 1.;
        let old = gem_core::gear::hand(f, Some(w), &g, 0);
        let gone: Vec<_> = (0..p.slots.len()).filter(|i| new.skin[*i].held && !old.skin[*i].held).map(|i| p.slots[i].at).collect();
        let iron = p.slots.iter().filter(|s| s.zone == Zone::Held && s.stuff == Stuff::Iron).count();
        // Enough to be seen from behind it, spread along it, and still a blade.
        let along = gone.iter().fold((9f32, -9f32), |a, v| (a.0.min(v.2), a.1.max(v.2)));
        println!("{f:?}: {} of {iron} grains gone, over {:.2}", gone.len(), along.1 - along.0);
        assert!(gone.len() * 9 > iron && gone.len() * 2 < iron, "{f:?}: {} of {iron}", gone.len());
        assert!(along.1 - along.0 > 0.25, "{f:?}: {along:?}");
    }
}

#[test]
fn it_says_whether_anothers_plates_patch_or_replace() {
    let mut said = vec![];
    for f in Figure::ALL.iter().copied() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_gear(0., true, false);
        w.player.gear.plates.as_mut().unwrap().1.plated /= 2;
        if !w.lab_suit(f, 1., w.player.x, w.player.y - 0.7) { continue; }
        for _ in 0..90 { w.step(&Input { aim: Some(UP), ..Default::default() }); }
        let mine = w.player.gear.plates.as_ref().unwrap().0 == f;
        let text = w.prompt.as_ref().map(|p| p.text.to_string()).unwrap_or_default();
        assert!(text.starts_with(if mine { "Patch" } else { "Change" }), "{f:?}: {text}");
        said.push(mine);
    }
    assert!(said.contains(&true) && said.contains(&false), "{said:?}");
}

#[test]
fn iron_plates_slow_a_delver_and_can_be_changed_while_whole() {
    use gem_core::gear::ArmourWeight;
    let mut light = World::lab(7);
    light.mobs.clear();
    light.lab_stand(6.5, 7.5);
    let mut heavy = light.clone();
    heavy.lab_gear(0., true, false);
    assert_eq!(light.player.gear.armour_weight(), ArmourWeight::Light);
    assert_eq!(heavy.player.gear.armour_weight(), ArmourWeight::Heavy);
    let sprint = Input { mx: 1., aim: Some(0.), sprint: true, ..Default::default() };
    for _ in 0..15 { light.step(&sprint); heavy.step(&sprint); }
    assert!(heavy.player.x < light.player.x - 0.05);
    heavy.lab_stand(6.5, 7.5);
    let f = heavy.player.gear.plates.as_ref().unwrap().0;
    assert!(heavy.lab_suit(f, 1., 7.25, 7.5));
    for _ in 0..90 { heavy.step(&Input { aim: Some(0.), ..Default::default() }); }
    assert!(heavy.prompt.as_ref().is_some_and(|p| p.text.starts_with("Change plates")), "{:?}", heavy.prompt);
    heavy.step(&Input { aim: Some(0.), use_: true, ..Default::default() });
    assert!(heavy.player.gear.plates.is_some());
    assert!(heavy.lost.iter().any(|l| l.suit.is_some()));
}
