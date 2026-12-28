//! Poison and balm: who is made ill, how it goes on from one to the next, what ends it, and what somebody can do with it.

use gem_core::map::*;
use gem_core::*;
use gem_matter::Stuff;

/// Who fights without it does not come by it: nobody is ill, nothing of it lies about, and no blade is wet with it.
#[test]
fn a_fight_without_it_has_none_of_it() {
    use MobKind::*;
    let of: [(u32, &[MobKind]); 5] = [(1, &[]), (2, &[]), (3, &[Bonehand, Husk]), (4, &[Warden]), (5, &[Harrier, Rat, Cutpurse, Stoat])];
    for (seed, who) in of {
        let mut w = World::lab(seed);
        if !who.is_empty() { w.mobs.clear(); }
        for (k, kind) in who.iter().enumerate() { w.lab_beast(*kind, 7.5 + 2. * k as f32, 4.5); }
        for m in &mut w.mobs { if matches!(m.kind, Bonehand | Warden) { m.set(Mode::Chase); m.timer = 60.; } }
        (w.player.lives, w.player.max_lives) = (30, 30);
        let (all, mut hurt) = (w.mobs.iter().map(|m| m.hp).sum::<i32>(), 0);
        for k in 0..60 * 40 {
            let near = w.mobs.iter().filter(|m| m.fightable()).map(|m| (m.x - w.player.x, m.y - w.player.y)).min_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
            let aim = near.map(|d| d.1.atan2(d.0));
            let far = near.is_some_and(|d| d.0.hypot(d.1) > 1.2);
            let go = aim.filter(|_| far && k % 200 < 120).map_or((0., 0.), |a| (a.cos(), a.sin()));
            w.step(&Input { mx: go.0, my: go.1, aim, pitch: -0.15, attack: k % 50 == 10, kick: k % 230 == 100, ..Default::default() });
            assert!(w.player.ill == 0. && w.player.mends == 0. && w.mobs.iter().all(|m| m.body.ill == 0. && !m.body.drawn), "seed {seed}, step {k}");
            assert!(deep(&w, Stuff::Venom) == 0. && deep(&w, Stuff::Balm) == 0. && coat(&w).is_none(), "seed {seed}, step {k}");
            hurt = hurt.max(all - w.mobs.iter().map(|m| m.hp).sum::<i32>());
        }
        assert!(hurt > 0, "seed {seed}: that was no fight");
    }
}


/// Balm gives a little underfoot: one goes on further after letting go than on stone, and not nearly as far as on oil.
#[test]
fn balm_is_a_little_slick() {
    let coasts = |s: Option<Stuff>| {
        let mut w = lab();
        if let Some(s) = s { for i in 0..18 { w.lab_pour(s, 6.5 + i as f32 * 0.5, 7.); } }
        (w.player.x, w.player.y) = (7., 7.);
        for _ in 0..40 { w.step(&Input { mx: 1., sprint: true, aim: Some(0.), ..Default::default() }); }
        let from = w.player.x;
        for _ in 0..80 {
            w.step(&Input { aim: Some(0.), ..Default::default() });
            // One dry cell on the way stops them as stone does.
            assert_eq!(w.pools.at(w.player.x, w.player.y).map(|c| c.0), s, "underfoot at {}", w.player.x);
        }
        w.player.x - from
    };
    let (stone, balm, oil) = (coasts(None), coasts(Some(Stuff::Balm)), coasts(Some(Stuff::Oil)));
    println!("coasts {stone:.2} on stone, {balm:.2} on balm, {oil:.2} on oil");
    assert!(balm > stone * 1.2 && balm < oil * 0.6);
}


// ------------------------------------------------------------ helpers
fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y, w.player.safe_until) = (3.5, 10.5, 0.); w }
fn step(w: &mut World) { w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w); } }
/// The same with one of them kept where it is put.
fn keep(w: &mut World, id: u32, (x, y): (f32, f32), s: f32) { for _ in 0..(s * 60.) as u32 { if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id && m.mode != Mode::Dead) { (m.x, m.y) = (x, y); } step(w); } }
fn mob(w: &World, id: u32) -> &Mob { w.mobs.iter().find(|m| m.id == id).unwrap() }
/// The dead leave the list after a while, and nobody else does.
fn dead(w: &World, id: u32) -> bool { w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.mode == Mode::Dead) }
fn deep(w: &World, s: Stuff) -> f32 { w.pools.all_of(s) }
fn saw(w: &World, e: Ev) -> usize { w.events.iter().filter(|x| x.kind == e).count() }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
fn act(w: &mut World, weapon: Weapon, kick: bool, at: (f32, f32), pitch: f32) {
    w.equip(weapon);
    (w.player.ready_at, w.player.kick_at) = (0., 0.);
    let aim = Some((at.1 - w.player.y).atan2(at.0 - w.player.x));
    w.step(&Input { attack: !kick, kick, aim, pitch, ..Default::default() });
    for _ in 0..40 { w.step(&Input { aim, pitch, ..Default::default() }); }
}
/// Awake and alive, whatever it is, and nowhere near doing anything.
fn beast(w: &mut World, k: MobKind, x: f32, y: f32) -> u32 { let id = w.lab_beast(k, x, y); let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); m.gone = false; m.set(if k == MobKind::Harrier { Mode::Down } else { Mode::Wander }); id }

// ------------------------------------------------------------ in a body
#[test]
fn only_the_living_sicken() {
    let mut ill = vec![];
    for k in tries::MOBS {
        let mut w = lab();
        let id = beast(&mut w, k, 9.5, 6.5);
        let mut most = 0f32;
        for _ in 0..8 { w.lab_pour(Stuff::Venom, 9.5, 6.5); if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) { m.h = 0.; } keep(&mut w, id, (9.5, 6.5), 0.25); most = most.max(mob(&w, id).body.ill); }
        assert!(most <= tuning::poison::MOST);
        if most > 0. { ill.push(k); assert!(saw(&w, Ev::Sicken) > 0, "{k:?}"); }
    }
    use MobKind::*;
    assert_eq!(ill, [Harrier, Rat, Toad, Cutpurse, Stoat, Olm, Smith, Lamplighter, Watcher, Mimic, Outfitter]);
}

#[test]
fn a_little_wears_off_and_a_lot_kills_and_neither_is_your_deed() {
    for (much, dies) in [(0.2, false), (0.9, true)] {
        let mut w = lab();
        let id = beast(&mut w, MobKind::Rat, 9.5, 6.5);
        w.lab_ill(much);
        let had = all(&w);
        let mut slow = f32::MAX;
        for _ in 0..60 * 40 { step(&mut w); if let Some(m) = w.mobs.iter().find(|m| m.id == id) { slow = slow.min(m.body.ill); } }
        assert_eq!(dead(&w, id), dies, "{much}");
        assert_eq!((slow, w.stats.kills), (0., 0));
        assert!((all(&w) - had).abs() < 0.01);
        assert!(saw(&w, Ev::Sicken) > 1, "it is seen to be ill");
    }
}

#[test]
fn whoever_is_cut_open_takes_more_of_it() {
    let took = |open: bool| { let mut w = lab(); let id = beast(&mut w, MobKind::Harrier, 9.5, 6.5); if open { w.mobs[0].strip(&[gem_matter::Zone::ArmL]); w.mobs[0].body.leak = 40.; } w.lab_pour(Stuff::Venom, 9.5, 6.5); keep(&mut w, id, (9.5, 6.5), 0.21); mob(&w, id).body.ill };
    let (whole, open) = (took(false), took(true));
    assert!(whole > 0. && open > whole * 1.8, "{whole} {open}");
}

/// It is not made: what is in somebody has come out of the pool.
#[test]
fn what_is_in_them_is_gone_from_the_floor() {
    let mut w = lab();
    w.lab_pour(Stuff::Venom, 9.5, 6.5);
    let had = deep(&w, Stuff::Venom);
    let id = beast(&mut w, MobKind::Rat, 9.5, 6.5);
    keep(&mut w, id, (9.5, 6.5), 0.5);
    let dried = had * 0.5 / 70. * 1.5;
    let (left, ill) = (deep(&w, Stuff::Venom), mob(&w, id).body.ill);
    assert!(ill > 0.3 && left + ill <= had + 1e-3 && left + ill > had - dried - 0.05, "{had}: {left} and {ill}");
}

// ------------------------------------------------------------ and on
#[test]
fn it_goes_from_a_wound_to_the_floor_and_into_the_next() {
    // Ten times as much bile comes after it, and now and then that covers all of it: in 2 of 40 labs, and then nobody gets any.
    let mut next = vec![];
    for seed in 1..=8 {
        let mut w = World::lab(seed);
        w.mobs.clear();
        (w.player.x, w.player.y, w.player.safe_until) = (3.5, 10.5, 0.);
        let id = beast(&mut w, MobKind::Harrier, 9.5, 6.5);
        w.lab_ill(1.);
        w.mobs[0].strip(&[gem_matter::Zone::ArmL]);
        w.mobs[0].body.leak = 150.;
        let mut on = 0f32;
        for _ in 0..12 { keep(&mut w, id, (9.5, 6.5), 0.25); on = on.max(deep(&w, Stuff::Venom)); }
        assert!(on > 0.3, "{seed}: {on} on the floor");
        assert!(mob(&w, id).body.ill < 1. - 3. * tuning::poison::WEARS - 0.3, "{seed}: bleeding cleans: {}", mob(&w, id).body.ill);
        w.mobs.retain(|m| m.id != id);
        let Some(c) = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Venom).max_by(|a, b| a.deep.total_cmp(&b.deep)) else { next.push(0.); continue };
        let at = w.pools.spot(c.at);
        let rat = beast(&mut w, MobKind::Rat, at.0, at.1);
        keep(&mut w, rat, at, 1.);
        next.push(mob(&w, rat).body.ill);
    }
    println!("{next:?}");
    assert!(next.iter().filter(|n| **n > 0.).count() >= 6, "{next:?}");
}

#[test]
fn a_poisoned_rat_is_the_end_of_the_stoat_that_eats_it() {
    for much in [0., 0.8] {
        let mut w = lab();
        let rat = beast(&mut w, MobKind::Rat, 9.5, 6.5);
        w.lab_ill(much);
        let stoat = beast(&mut w, MobKind::Stoat, 10.6, 6.5);
        let had = all(&w);
        let mut ate = false;
        for _ in 0..60 * 40 { step(&mut w); ate |= dead(&w, rat); }
        assert!(ate);
        assert_eq!(dead(&w, stoat), much > 0., "{much}");
        assert!((all(&w) - had).abs() < 0.01 && w.stats.kills == 0);
    }
}

#[test]
fn what_lies_in_it_is_not_fit_to_eat() {
    for foul in [false, true] {
        let mut w = lab();
        for _ in 0..3 { w.lab_pour(Stuff::Flesh, 9.5, 6.5); }
        // A film of it, that nobody would notice.
        let at = w.pools.cells.len();
        if foul { w.lab_ill(0.); let id = beast(&mut w, MobKind::Louse, 9.5, 6.5); let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); m.face = 0.; stand(&mut w, 8.6, 6.5); act(&mut w, Weapon::Sword, false, (9.5, 6.5), -0.4); stand(&mut w, 3.5, 10.5); assert!(w.pools.cells.len() > at); w.mobs.clear(); }
        let rat = beast(&mut w, MobKind::Rat, 7.5, 5.);
        let mut ill = 0f32;
        for _ in 0..60 * 12 { step(&mut w); ill = ill.max(mob(&w, rat).body.ill); }
        assert_eq!(ill > 0., foul, "{ill}");
    }
}

#[test]
fn who_can_see_it_goes_round_and_the_dead_do_not() {
    let w = { let mut w = lab(); for _ in 0..3 { w.lab_pour(Stuff::Venom, 9.5, 6.5); } w };
    for (k, minds) in [(MobKind::Rat, true), (MobKind::Stoat, true), (MobKind::Cutpurse, true), (MobKind::Louse, false), (MobKind::Bonehand, false), (MobKind::Husk, false), (MobKind::Warden, false)] {
        let mut w = w.clone();
        let id = beast(&mut w, k, 5.5, 6.5);
        assert_eq!(w.dreads(mob(&w, id), 9.5, 6.5), minds, "{k:?}");
    }
}

/// The louse, that bleeds nothing else: what it leaves is there to be stepped in, or taken up. It is what runs in it and what its
/// gland held, each of them once.
#[test]
fn a_louse_leaves_poison_where_it_is_cut_down() {
    let mut w = lab();
    beast(&mut w, MobKind::Louse, 9.5, 6.5);
    stand(&mut w, 8.6, 6.5);
    act(&mut w, Weapon::Sword, false, (9.5, 6.5), -0.4);
    assert!(w.mobs[0].mode == Mode::Dead);
    let n = deep(&w, Stuff::Venom);
    let gland = gem_matter::gland(gem_matter::Figure::Louse).len() as f32 * tuning::glands::EACH;
    assert!(n > 0.15 && n < tuning::poison::CARRIES + gland + 0.1, "{n}, and {gland} in the gland");
}

#[test]
fn it_burns_and_it_carries_a_charge() {
    let pool = || { let mut w = lab(); for _ in 0..3 { w.lab_pour(Stuff::Venom, 9.5, 6.5); } let id = w.lab_guard(9.5, 6.5, false); (w, id) };
    let hurt = |w: &World, id: u32| w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < m.max_hp || m.body.hot > 0);
    let (mut w, id) = pool();
    keep(&mut w, id, (9.5, 6.5), 3.);
    assert!(!hurt(&w, id) && mob(&w, id).body.ill == 0., "in itself it is nothing to bones");
    w.lab_light(9.5, 6.5);
    keep(&mut w, id, (9.5, 6.5), 3.);
    assert!(hurt(&w, id));
    let (mut w, id) = pool();
    stand(&mut w, 5.5, 6.5);
    (w.player.charges, w.player.ether) = (0, 90.);
    // They lie there asleep, and a level shot goes over them.
    let (mut parts, mut spare) = (vec![], [vec![], vec![]]);
    let m = mob(&w, id);
    m.stand(1., &mut parts, &mut spare);
    let slots = &gem_matter::plan(m.figure()).slots;
    let high = slots.iter().map(|s| parts[s.part as usize].put(s.at).2).sum::<f32>() / slots.len() as f32;
    act(&mut w, Weapon::Pistol, false, (9.5, 6.5), (high + 0.1 - tuning::EYE_H).atan2(4.));
    assert!(saw(&w, Ev::Arc) > 0 && hurt(&w, id));
}

// ------------------------------------------------------------ the blade
/// How many cuts it is good for, and of what.
fn coat(w: &World) -> Option<(Stuff, u8)> { w.player.gear.bound.coats[Weapon::Sword as usize].map(|c| (c.stuff, c.left)) }
fn coated() -> World { let mut w = lab(); w.equip(Weapon::Sword); w.lab_coat(); assert!(coat(&w).is_some()); stand(&mut w, 8.6, 6.5); w }
const EACH: f32 = tuning::poison::COAT / tuning::craft::COAT_LASTS as f32;
#[test]
fn the_blade_takes_it_up_and_gives_it_away_and_is_washed() {
    let mut w = lab();
    for _ in 0..2 { w.lab_pour(Stuff::Venom, 9.5, 6.5); }
    stand(&mut w, 8.6, 6.5);
    let had = deep(&w, Stuff::Venom);
    act(&mut w, Weapon::Sword, false, (9.5, 6.5), -0.9);
    let (_, left) = coat(&w).filter(|c| c.0 == Stuff::Venom).unwrap();
    assert!(left >= 2 && deep(&w, Stuff::Venom) <= had - EACH * left as f32 + 1e-3);
    // Into whoever lives, a cut at a time.
    let mut w = coated();
    let id = beast(&mut w, MobKind::Harrier, 9.5, 6.5);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (60, 60);
    let (mut cuts, mut ill) = (0, 0f32);
    while coat(&w).is_some() && cuts < 9 { let m = &mut w.mobs[0]; m.set(Mode::Down); (m.x, m.y, m.h) = (9.5, 6.5, 0.); act(&mut w, Weapon::Sword, false, (9.5, 6.5), 0.); cuts += 1; ill = ill.max(mob(&w, id).body.ill); }
    assert!(cuts == tuning::craft::COAT_LASTS && ill > 0.25, "{cuts} {ill}");
    // The dead take it off as well, and take no harm of it.
    let mut w = coated();
    let id = w.lab_guard(9.5, 6.5, false);
    act(&mut w, Weapon::Sword, false, (9.5, 6.5), 0.);
    assert!(coat(&w).is_none_or(|c| c.1 < tuning::craft::COAT_LASTS) && mob(&w, id).body.ill == 0.);
    // Water has it from then on.
    let mut w = coated();
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 6.5); }
    act(&mut w, Weapon::Sword, false, (9.5, 6.5), -0.9);
    let there = deep(&w, Stuff::Venom);
    assert!(coat(&w).is_none() && there > EACH * 2. && there <= tuning::poison::COAT + 1e-3, "{there}");
    // Balm is spent on it.
    let mut w = coated();
    for _ in 0..2 { w.lab_pour(Stuff::Balm, 9.5, 6.5); }
    act(&mut w, Weapon::Sword, false, (9.5, 6.5), -0.9);
    assert!(coat(&w).is_none() && deep(&w, Stuff::Venom) == 0.);
    // And with fire on it, it burns in the first it meets, and nobody is poisoned.
    let mut w = coated();
    let id = beast(&mut w, MobKind::Harrier, 9.5, 6.5);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (60, 60);
    w.lab_blade();
    // It bleeds bile, and that puts it out again as soon as there is enough of it underfoot.
    let mut burnt = 0;
    (w.player.ready_at, w.player.kick_at) = (0., 0.);
    for k in 0..41 {
        w.step(&Input { attack: k == 0, aim: Some(0.), ..Default::default() });
        burnt += mob(&w, id).burning() as u32;
        assert_eq!(mob(&w, id).body.ill, 0., "after {k} steps");
    }
    assert!(coat(&w).is_none() && burnt > 0, "it burnt in {burnt} of the steps, and on the blade is {:?}", coat(&w));
}
/// It is taken up from the floor in front of a wall as anywhere else.
#[test]
fn a_blade_is_dipped_beside_a_wall() {
    let mut w = lab();
    // The nearest wall to the west along that line, and a pool at its foot.
    let wall = (0..9).rev().find(|x| !w.floor.tile(*x as f32 + 0.5, 6.5).open()).unwrap() as f32 + 1.;
    stand(&mut w, wall + 1.5, 6.5);
    for _ in 0..2 { w.lab_pour(Stuff::Venom, wall + 0.5, 6.5); }
    act(&mut w, Weapon::Sword, false, (wall + 0.5, 6.5), -0.85);
    assert!(coat(&w).is_some_and(|c| c.0 == Stuff::Venom));
}
/// A light cut stops at the first it meets: that one gets a cut's worth, the rest nothing, and what was for them is still on the blade.
#[test]
fn a_swing_through_a_crowd_gives_no_more_than_the_blade_held() {
    let mut w = coated();
    for k in 0..5 { beast(&mut w, MobKind::Rat, 9.5, 6.1 + 0.2 * k as f32); }
    for m in &mut w.mobs { (m.hp, m.max_hp) = (60, 60); }
    w.equip(Weapon::Sword);
    (w.player.ready_at, w.player.kick_at) = (0., 0.);
    // The most each had in it at any time: it begins to bleed out of them at once, and a drop may be gone in the same step.
    let mut most = [0f32; 5];
    for k in 0..30 {
        for (i, m) in w.mobs.iter_mut().enumerate() { (m.x, m.y) = (9.5, 6.1 + 0.2 * i as f32); }
        w.step(&Input { attack: k == 0, aim: Some(0.), ..Default::default() });
        for (m, most) in w.mobs.iter().zip(&mut most) { *most = most.max(m.body.ill); }
    }
    println!("{most:?}");
    assert_eq!(coat(&w), Some((Stuff::Venom, tuning::craft::COAT_LASTS - 1)), "{most:?}");
    assert_eq!(most.iter().filter(|n| **n > 0.).count(), 1, "{most:?}");
    assert!(most.iter().all(|n| *n == 0. || *n > EACH - tuning::wet::DROP - 0.01 && *n <= EACH + 1e-4), "{most:?}");
}
/// Poison goes through the water it gets into, on whoever stands in it; balm takes it out, and the water stays.
#[test]
fn fouled_water_is_as_bad_until_it_is_cured() {
    let fouled = || { let mut w = lab(); for _ in 0..2 { w.lab_pour(Stuff::Water, 9.5, 6.5); } w.lab_pour(Stuff::Venom, 9.5, 6.5); w };
    let w = fouled();
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Venom && c.under.is_some_and(|u| u.0 == Stuff::Water)));
    assert!(w.poison_at(9.5, 6.5, false) > 0. && w.poison_at(9.5, 6.5, true) > 0.);
    for clean in [false, true] {
        let mut w = if clean { let mut w = lab(); w.lab_pour(Stuff::Water, 9.5, 6.5); w } else { fouled() };
        let id = beast(&mut w, MobKind::Rat, 9.5, 6.5);
        stand(&mut w, 9.5, 6.5);
        let mut ill = 0f32;
        for _ in 0..60 { keep(&mut w, id, (9.5, 6.5), 1. / 59.); stand(&mut w, 9.5, 6.5); ill = ill.max(mob(&w, id).body.ill); }
        assert_eq!((ill > 0., w.player.ill > 0.), (!clean, !clean));
    }
    let mut w = fouled();
    let water = deep(&w, Stuff::Water);
    for _ in 0..3 { w.lab_pour(Stuff::Balm, 9.5, 6.5); }
    assert_eq!(w.poison_at(9.5, 6.5, true), 0.);
    assert!(deep(&w, Stuff::Water) > water * 0.95);
    // And a wound over water does the same as a jar.
    let mut w = lab();
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 6.5); }
    let id = beast(&mut w, MobKind::Harrier, 9.5, 6.5);
    w.mobs[0].strip(&[gem_matter::Zone::ArmL]);
    w.mobs[0].body.leak = 150.;
    w.lab_ill(1.);
    keep(&mut w, id, (9.5, 6.5), 2.);
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Venom && c.under.is_some()));
}

#[test]
fn a_jar_broken_over_vermin_is_the_end_of_them() {
    let mut w = lab();
    let i = w.lab_jar(Stuff::Venom, 9.5, 6.5);
    let rats: Vec<u32> = (0..3).map(|k| { let a = k as f32 * 2.1; beast(&mut w, MobKind::Rat, 9.5 + a.cos() * 0.5, 6.5 + a.sin() * 0.5) }).collect();
    stand(&mut w, 6., 6.5);
    act(&mut w, Weapon::Pistol, false, (9.5, 6.5), -0.15);
    assert!(w.floor.things[i].gone);
    wait(&mut w, 30.);
    assert!(rats.iter().filter(|r| dead(&w, **r)).count() >= 2);
}

// ------------------------------------------------------------ balm
#[test]
fn balm_mends_the_living_and_is_used_up() {
    let mut w = lab();
    let id = beast(&mut w, MobKind::Harrier, 9.5, 6.5);
    w.mobs[0].strip(&[gem_matter::Zone::ArmL]);
    (w.mobs[0].hp, w.mobs[0].body.leak) = (3, 20.);
    let (gone, had) = (w.mobs[0].body.skin.len() as u32 - w.mobs[0].body.left, all(&w));
    assert!(gone > 100);
    let mut used = 0.;
    for _ in 0..40 { w.lab_pour(Stuff::Balm, 9.5, 6.5); (w.mobs[0].mode, w.mobs[0].t, w.mobs[0].h) = (Mode::Down, 0., 0.); let on = deep(&w, Stuff::Balm); keep(&mut w, id, (9.5, 6.5), 0.25); used += on - deep(&w, Stuff::Balm); }
    let m = mob(&w, id);
    assert!(m.whole() && m.hp == m.max_hp && m.body.leak == 0., "{} of {}, {} hp", m.body.left, m.body.skin.len(), m.hp);
    assert!(used > 3. && saw(&w, Ev::Soothe) > 1);
    assert!((all(&w) - had).abs() < 0.01, "what grew again is worth nothing: {had} then {}", all(&w));
    // To bones it is only wet.
    let mut w = lab();
    let id = w.lab_guard(9.5, 6.5, false);
    w.mobs[0].strip(&[gem_matter::Zone::ArmL]);
    w.lab_pour(Stuff::Balm, 9.5, 6.5);
    let left = w.mobs[0].body.left;
    keep(&mut w, id, (9.5, 6.5), 2.);
    assert_eq!(mob(&w, id).body.left, left);
}

/// Whatever is missing of them, coat or hand or wing, they stand in balm for as long as it does them good, and then go their way.
#[test]
fn nobody_stands_in_balm_for_what_it_cannot_mend() {
    use MobKind::*;
    let (mut told, mut bare) = (0, 0f32);
    for k in [Cutpurse, Harrier, Rat, Stoat, Toad, Moth] {
        for z in std::iter::once(None).chain(gem_matter::Zone::ALL.into_iter().map(Some)) {
            // How far it gets, with balm there and without.
            let far = |balm: bool| {
                let mut w = lab();
                let id = beast(&mut w, k, 9.5, 6.5);
                if !mob(&w, id).quick() { return None; }
                w.lab_undress();
                if let Some(z) = z { w.mobs[0].strip(&[z]); }
                let lacks = 1. - w.mobs[0].body.left as f32 / w.mobs[0].body.skin.len() as f32;
                w.mobs[0].body.leak = 0.;
                stand(&mut w, 9.5, 10.);
                // It has all it can use, and is kept at it until then.
                if balm { for _ in 0..40 { w.lab_pour(Stuff::Balm, 9.5, 6.5); keep(&mut w, id, (9.5, 6.5), 0.25); } }
                let m = w.mobs.iter_mut().find(|m| m.id == id)?;
                m.set(Mode::Chase);
                (m.x, m.y, m.h) = (9.5, 6.5, 0.);
                let mut far = 0f32;
                for _ in 0..300 {
                    if balm && deep(&w, Stuff::Balm) < 4. { w.lab_pour(Stuff::Balm, 9.5, 6.5); }
                    w.player.lives = 3;
                    step(&mut w);
                    let Some(m) = w.mobs.iter().find(|m| m.id == id) else { break };
                    far = far.max((m.x - 9.5).hypot(m.y - 6.5));
                    if matches!(m.mode, Mode::Windup | Mode::Attack) { far = 9.; }
                }
                Some((lacks, far))
            };
            let Some((lacks, dry)) = far(false) else { continue };
            if z.is_none() { bare = bare.max(lacks); }
            // Without a leg to stand on it goes nowhere in any case.
            if dry < 0.8 { continue; }
            told += (lacks > 0.05) as i32;
            let (_, wet) = far(true).unwrap();
            assert!(wet > 0.8, "{k:?} without {z:?} ({lacks:.2} of it) stands in it for good");
        }
    }
    println!("{told} kinds of loss over a twentieth; what they wear and hold is {bare:.3} of them at the most");
    assert!(told > 5);
}

#[test]
fn balm_and_poison_undo_each_other() {
    // On the floor.
    let mut w = lab();
    w.lab_pour(Stuff::Venom, 9.5, 6.5);
    let had = deep(&w, Stuff::Venom);
    w.lab_pour(Stuff::Balm, 9.5, 6.5);
    assert!(deep(&w, Stuff::Venom) < had * 0.2 && deep(&w, Stuff::Balm) < 6. - had * 0.8 + 1e-3, "{} {}", deep(&w, Stuff::Venom), deep(&w, Stuff::Balm));
    // In somebody, who knows where to go.
    let mut w = lab();
    let id = beast(&mut w, MobKind::Rat, 7.5, 5.5);
    w.lab_ill(0.9);
    w.lab_pour(Stuff::Balm, 10.5, 6.5);
    let had = deep(&w, Stuff::Balm);
    wait(&mut w, 20.);
    assert!(mob(&w, id).mode != Mode::Dead && mob(&w, id).body.ill == 0. && deep(&w, Stuff::Balm) < had - 0.3);
}

// ------------------------------------------------------------ the player
#[test]
fn it_never_takes_the_last_life_and_is_told_of_before_it_takes_one() {
    let mut w = lab();
    (w.player.lives, w.player.max_lives) = (3, 3);
    let mut warned = None;
    let mut lost = None;
    for k in 0..60 * 120 {
        if k % 30 == 0 { w.lab_pour(Stuff::Venom, 3.5, 10.5); }
        step(&mut w);
        if warned.is_none() && w.events.iter().any(|e| e.kind == Ev::Sicken && e.n == 1.) { warned = Some(k); }
        if lost.is_none() && w.player.lives < 3 { lost = Some(k); }
    }
    assert!(lost.unwrap() > warned.unwrap() + 120, "{warned:?} {lost:?}");
    assert_eq!((w.player.lives, w.phase), (1, Phase::Play));
    // Time is enough, and clean water is quicker.
    w.pools = { let mut o = lab(); o.pools.rev = w.pools.rev; o.pools };
    let time = |mut w: World, wet: bool| { let mut n = 0; while w.player.ill > 0. { if wet && n % 30 == 0 { w.lab_pour(Stuff::Water, 3.5, 10.5); } step(&mut w); n += 1; assert!(n < 60 * 60); } n };
    let (dry, wet) = (time(w.clone(), false), time(w, true));
    assert!(wet * 3 < dry, "{wet} {dry}");
}

#[test]
fn a_jar_of_balm_is_one_life_and_nothing_to_whoever_is_whole() {
    let mut w = lab();
    let jar = |w: &mut World| { let i = w.lab_jar(Stuff::Balm, 4.5, 10.5); stand(w, 3.6, 10.5); for _ in 0..4 { if !w.floor.things[i].gone { act(w, Weapon::Sword, false, (4.5, 10.5), 0.); } } assert!(w.floor.things[i].gone); stand(w, 4.5, 10.5); };
    (w.player.lives, w.player.max_lives) = (5, 5);
    jar(&mut w);
    let had = deep(&w, Stuff::Balm);
    wait(&mut w, 1.);
    assert!(had > 8. && deep(&w, Stuff::Balm) > had * 0.95 && w.player.mends == 0.);
    w.player.lives = 1;
    wait(&mut w, 20.);
    assert_eq!(w.player.lives, 2);
    for n in 3..5 { jar(&mut w); wait(&mut w, 20.); assert!(w.player.lives <= n, "never more than one to a jar"); }
    // And against poison first.
    let mut w = lab();
    w.player.ill = 0.8;
    w.lab_pour(Stuff::Balm, 3.5, 10.5);
    wait(&mut w, 1.);
    assert_eq!(w.player.ill, 0.);
    assert_eq!(w.player.lives, 9);
}

// ------------------------------------------------------------ the room
/// How many sleepers a still had, and how many of them came to harm from one deed done in it.
fn still(seed: u32, deed: impl Fn(&mut World, (f32, f32)) -> bool) -> Option<(usize, usize)> {
    let mut w = World::lab_room(seed, made::Made::Still);
    w.mobs.retain(|m| m.kind == MobKind::Bonehand);
    let had: Vec<(u32, i32)> = w.mobs.iter().map(|m| (m.id, m.hp)).collect();
    let l = w.floor.made.iter().find(|m| m.what == made::Made::Still).unwrap().lies[0];
    if !deed(&mut w, (l.x, l.y)) { return None; }
    let mut hurt = vec![false; had.len()];
    for _ in 0..720 { w.player.lives = 9; w.step(&Input::default()); for (h, (id, hp)) in hurt.iter_mut().zip(&had) { *h |= w.mobs.iter().find(|m| m.id == *id).is_none_or(|m| m.hp < *hp || m.body.hot > 0); } }
    Some((had.len(), hurt.iter().filter(|h| **h).count()))
}
/// Somewhere dry in that room, `d` from there, with nothing between.
fn before(w: &World, (x, y): (f32, f32), d: f32, ok: impl Fn(f32, f32) -> bool) -> Option<(f32, f32)> {
    (0..32).map(|k| k as f32 * 0.19635).map(|a| (x + a.cos() * d, y + a.sin() * d)).find(|&(a, b)| { let i = w.floor.idx(a, b); w.floor.room_of(a, b) == w.floor.room_of(x, y) && w.floor.flags[i] & SOLID == 0 && w.pools.at(a, b).is_none() && nav::clear(&w.floor, a, b, x, y, false) && ok(a, b) })
}
#[test]
fn the_still_is_won_with_a_push_and_with_a_shot() {
    let push: Vec<_> = (0..40).filter_map(|s| still(s * 100, |w, l| {
        let far = |w: &World, i: usize| (w.floor.things[i].x - l.0).hypot(w.floor.things[i].y - l.1);
        let i = (0..w.floor.things.len()).filter(|&i| w.floor.things[i].kind == ThingKind::Brazier && w.floor.things[i].on).min_by(|a, b| far(w, *a).total_cmp(&far(w, *b))).unwrap();
        let t = (w.floor.things[i].x, w.floor.things[i].y);
        let a = (l.1 - t.1).atan2(l.0 - t.0);
        let Some(p) = [-1.02, -0.95, -0.8].into_iter().find_map(|k| before(w, t, 1.05, |x, y| (x - t.0) * a.cos() + (y - t.1) * a.sin() < k)) else { return false };
        stand(w, p.0, p.1);
        act(w, Weapon::Sword, true, t, 0.);
        true
    })).collect();
    let shot: Vec<_> = (0..40).filter_map(|s| still(s * 100, |w, l| {
        let Some(p) = (3..8).rev().find_map(|d| before(w, l, d as f32 * 0.7, |_, _| true)) else { return false };
        stand(w, p.0, p.1);
        (w.player.charges, w.player.ether) = (0, 90.);
        let far = (l.0 - p.0).hypot(l.1 - p.1);
        act(w, Weapon::Pistol, false, l, -(1.4f32 / far).atan());
        true
    })).collect();
    println!("push {push:?}\nshot {shot:?}");
    for of in [push, shot] { assert!(of.len() >= 27 && of.iter().filter(|h| h.1 > 0).count() * 2 > of.len(), "{of:?}"); }
}
/// Jars of both, the balm where it can be reached, and nobody there who was not there before.
#[test]
fn the_still_has_both_kinds() {
    for s in gem_asked::seeds(40) {
        let w = World::lab_room(s * 100, made::Made::Still);
        let r = w.floor.made.iter().find(|m| m.what == made::Made::Still).unwrap().room;
        let n = |s: Stuff| w.floor.things.iter().filter(|t| t.room == r && t.kind == ThingKind::Jar && t.n == s as i32).count();
        assert!((2..=3).contains(&n(Stuff::Venom)) && (1..=2).contains(&n(Stuff::Balm)));
    }
}

/// It can be stood in for a minute and is no worse for it, and it can be written down and read again.
#[test]
fn the_still_keeps() {
    use made::Made::Still;
    for s in gem_asked::seeds(6) {
        let mut w = World::lab_room(s * 100, Still);
        w.mobs.clear();
        let had = w.pools.cells.len();
        for _ in 0..60 * 60 { w.player.lives = 9; w.step(&Input::default()); }
        assert!(w.fires.is_empty() && w.pools.cells.len() <= had + had / 2 + 40, "{s}: {had} cells, then {}", w.pools.cells.len());
        w.audit().unwrap();
        // With everybody up and about there is blood and worse as well, but no more poison than there was.
        let mut o = World::lab_room(s * 100, Still);
        let cells = |w: &World, k: Stuff| w.pools.cells.iter().filter(|c| c.stuff == k || c.under.is_some_and(|u| u.0 == k)).count();
        let was = Stuff::ALL.map(|k| cells(&o, k));
        for _ in 0..60 * 60 { o.player.lives = 9; o.step(&Input::default()); }
        println!("{s}: {:?}", Stuff::ALL.into_iter().zip(was).map(|(k, n)| (k, n, cells(&o, k))).filter(|c| c.1 + c.2 > 0).collect::<Vec<_>>());
        let had = was[Stuff::ALL.iter().position(|k| *k == Stuff::Venom).unwrap()];
        assert!(cells(&o, Stuff::Venom) <= had + had / 2 + 40, "{s}");
        assert!(World::lab_read(&w.lab_text(s * 100, scene::Place::Made(Still))).is_some());
    }
}

#[test]
fn a_scene_keeps_who_is_ill() {
    let mut w = World::lab(5);
    w.mobs.clear();
    beast(&mut w, MobKind::Rat, 9.5, 6.5);
    w.lab_ill(0.5);
    w.player.ill = 0.25;
    w.equip(Weapon::Sword);
    w.lab_coat();
    w.mobs[0].body.drawn = true;
    let text = w.lab_text(5, scene::Place::Own);
    let o = World::lab_read(&text).unwrap().0;
    assert!((o.mobs[0].body.ill - 0.5).abs() < 0.01 && o.player.ill == 0.25 && o.mobs[0].body.drawn && o.player.gear.bound == w.player.gear.bound, "{text}");
}

/// Now and then one stands about by itself, and mostly it is not the good kind.
#[test]
fn odd_jars_turn_up_and_are_few() {
    let (mut venom, mut balm, mut floors) = (0, 0, 0);
    for s in gem_asked::seeds(150) { for d in 1..=tuning::FLOORS {
        let f = Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Options::default());
        floors += 1;
        let of = |k: Stuff| f.things.iter().filter(|t| t.kind == ThingKind::Jar && t.n == k as i32 && f.made_of(t.room) != Some(made::Made::Still)).count();
        let (v, b) = (of(Stuff::Venom), of(Stuff::Balm));
        assert!(b <= 2 && v <= 5, "seed {s} depth {d}: {v} and {b}");
        (venom, balm) = (venom + v, balm + b);
    } }
    println!("{venom} of poison and {balm} of balm on {floors} floors");
    if gem_asked::all("how many there are of all the seeds") { assert!(venom > floors / 20 && balm > 0 && balm < floors / 4 && venom > balm); }
}
