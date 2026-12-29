//! Creatures that are only rows: that each of them can be beaten by what it is made of, and does what its anatomy says.

use gem_core::beings::nature;
use gem_core::map::{Floor, MobKind, Options, RoomKind, SOLID, ThingKind};
use gem_core::tries::{Aim, Harm};
use gem_core::*;
use gem_matter::bank::ALIGHT;
use gem_matter::{Stuff, V, Zone, anatomy, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
const AT: (f32, f32) = (9.5, 6.);

/// One of them in the lab and nobody else, the player far off in a corner.
fn with(kind: MobKind) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(kind, AT.0, AT.1);
    (w.player.x, w.player.y) = (3.5, 11.);
    w
}
fn step(w: &mut World, i: Input) { w.player.lives = 9; w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); w.audit().unwrap(); }
/// It stands where it is put, and can do nothing about it.
fn pin(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { for m in &mut w.mobs { if m.mode != Mode::Dead { (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; } } step(w, Input::default()); } }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
/// The same one, in a room where nothing has been spilt.
fn elsewhere(mut w: World) -> World { let mut to = with(MobKind::Slime); std::mem::swap(&mut to.mobs, &mut w.mobs); to }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
fn of(m: &Mob, s: Stuff) -> f32 { let n = m.body.skin.iter().filter(|k| k.held).count().max(1); m.body.skin.iter().filter(|k| k.held && k.stuff == s).count() as f32 / n as f32 }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn own(w: &World, e: Ev) -> usize { w.events.iter().filter(|x| x.kind == e && x.n == beings::OWN).count() }
fn wield(w: &mut World, a: Weapon) { w.equip(a); for _ in 0..60 { step(w, Input::default()); } }
/// One blow at it from `d` away, with whatever is in the hand; it stands still for it. What that did to it.
fn blow(w: &mut World, d: f32, pitch: f32) -> i32 {
    (w.player.x, w.player.y, w.player.ready_at) = (AT.0, AT.1 + d, 0.);
    let had = w.mobs[0].hp;
    for k in 0..60 { for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead).take(1) { (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; } step(w, Input { attack: k == 0, pitch, ..Default::default() }); }
    had - w.mobs.first().map_or(0, |m| m.hp)
}
/// Where each grain is that one of them still has.
fn held(w: &World, id: u32) -> Vec<V> {
    let m = w.mobs.iter().find(|m| m.id == id).unwrap();
    let mut at = vec![];
    m.stand(1., &mut at, &mut Default::default());
    plan(m.figure()).slots.iter().enumerate().filter(|(i, _)| m.body.skin.get(*i).is_none_or(|k| k.held)).map(|(_, s)| at[s.part as usize].put(s.at)).collect()
}
/// The middle of all that.
fn middle(w: &World, id: u32) -> V { let at = held(w, id); at.iter().fold(V::default(), |a, q| a + *q) * (1. / at.len() as f32) }
/// An upright edge through one of them, by somebody who looks from the side `from`, and `aside` tiles from its middle.
fn sliced(w: &mut World, id: u32, from: f32, aside: f32) {
    let (s, c) = from.sin_cos();
    let mid = middle(w, id) + V(-s * aside, c * aside, 0.);
    let eye = V(mid.0 + c * 1.5, mid.1 + s * 1.5, tuning::EYE_H);
    // Between the lumps of a small piece there may be nothing just there: then at the grain that is nearest to it.
    let near = held(w, id).into_iter().min_by(|a, b| (*a - mid).len().total_cmp(&(*b - mid).len())).unwrap();
    let mut cut = |at: V| w.lab_harm(Harm::Cut, 1, std::f32::consts::FRAC_PI_2, None, &Aim { eye, dir: (at - eye).norm(), spot: (at.0, at.1), room: None });
    if cut(mid).is_err() { cut(near).unwrap(); }
    w.audit().unwrap();
}
fn living(w: &World) -> Vec<&Mob> { w.mobs.iter().filter(|m| m.mode != Mode::Dead && !m.gone).collect() }
/// Blows until it lies down, 60 at most.
fn blows(kind: MobKind, a: Weapon, d: f32, ready: impl Fn(&mut World)) -> u32 {
    let mut w = with(kind);
    pin(&mut w, 0.1);
    ready(&mut w);
    wield(&mut w, a);
    for n in 1..=60 { w.player.charges = 9; blow(&mut w, d, [-0.12, 0., -0.25][n as usize % 3]); if w.mobs.iter().all(|m| m.mode == Mode::Dead || m.gone) { return n; } }
    60
}
/// In a fire until the outside of it is past boiling, and then into the water.
fn quenched(w: &mut World) {
    w.lab_light(AT.0, AT.1);
    pin(w, 5.);
    w.fires.clear();
    for _ in 0..3 { w.lab_pour(Stuff::Water, AT.0, AT.1); }
    pin(w, 0.6);
}

#[test]
#[ignore = "a measurement"]
fn how_many_blows() {
    for k in [MobKind::Bonehand, MobKind::Golem, MobKind::Clockwork, MobKind::Slime, MobKind::Gob] {
        for a in Weapon::MADE { println!("{k:?} {a:?} {}", blows(k, *a, if a.info().balls > 0 { 3. } else { 1.2 }, |_| {})); }
    }
    println!("brittle golem, sword {}", blows(MobKind::Golem, Weapon::Sword, 1.2, quenched));
}

// ------------------------------------------------------------ the golem
#[test]
fn an_edge_is_wasted_on_stone_and_a_ball_or_an_axe_cracks_it() {
    let n = |a: Weapon, d: f32| blows(MobKind::Golem, a, d, |_| {});
    let (sword, axe, ball) = (n(Weapon::Sword, 1.2), n(Weapon::Axe, 1.2), n(Weapon::Pistol, 3.));
    assert!(sword >= 14, "a sword takes {sword}");
    assert!(axe <= 8 && ball <= 5, "an axe {axe}, a pistol {ball}");
}

#[test]
fn fire_and_then_water_make_it_brittle() {
    let mut w = with(MobKind::Golem);
    quenched(&mut w);
    assert!(saw(&w, Ev::Quench), "it steams");
    let frail = w.mobs[0].body.skin.iter().filter(|s| s.frail > 0).count();
    assert!(frail > 1000, "{frail}");
    let (sound, brittle) = (blows(MobKind::Golem, Weapon::Sword, 1.2, |_| {}), blows(MobKind::Golem, Weapon::Sword, 1.2, quenched));
    assert!(brittle * 3 <= sound * 2, "{brittle} against {sound}");
}

#[test]
fn it_puts_rubble_where_a_limb_was_and_only_where_there_is_rubble() {
    let mends = |rubble: bool| {
        let mut w = with(MobKind::Golem);
        w.mobs[0].strip(&[Zone::ArmL, Zone::ArmR]);
        let heap = rubble.then(|| w.floor.add_thing(ThingKind::Rubble, 13.5, 6., 0).id);
        w.mobs[0].set(Mode::Chase);
        w.mobs[0].timer = 60.;
        (w.player.x, w.player.y) = (3.5, 11.);
        let had = all(&w);
        for _ in 0..60 * 8 { w.mobs[0].timer = 9.; step(&mut w, Input::default()); }
        assert!((all(&w) - had).abs() < 0.5, "nothing is made out of nothing: {had} {}", all(&w));
        (w.mobs[0].body.share(Zone::ArmL).max(w.mobs[0].body.share(Zone::ArmR)), heap.is_some_and(|i| w.floor.things[i].gone), own(&w, Ev::Grind))
    };
    let (with, without) = (mends(true), mends(false));
    assert!(with.0 > 0.95 && with.1 && with.2 == 1, "one arm for one heap, and the heap is gone: {with:?}");
    assert!(without.0 < 0.5 && without.2 == 0, "{without:?}");
}

/// Bring a pillar down near it, and it has something to mend with that was not there before.
#[test]
fn what_a_fallen_pillar_leaves_is_a_limb_to_it() {
    let mends = |fell: bool| {
        let mut w = with(MobKind::Golem);
        w.lab_pillar(13.5, 6.5);
        if fell {
            (w.player.x, w.player.y) = (12.3, 6.5);
            for _ in 0..40 {
                for k in 0..60 { let m = &mut w.mobs[0]; (m.x, m.y) = (5.5, 6.5); m.set(Mode::Sleep); w.player.lives = 9; w.step(&Input { aim: Some(0.), attack: k == 0, ..Default::default() }); if saw(&w, Ev::PillarGives) { w.player.x = 9.5; } }
                if saw(&w, Ev::RoofFall) { break; }
            }
            assert!(saw(&w, Ev::RoofFall), "it comes down");
        }
        w.mobs[0].hp = w.mobs[0].max_hp;
        w.mobs[0].strip(&[Zone::ArmL, Zone::ArmR]);
        (w.mobs[0].x, w.mobs[0].y) = (10.5, 5.);
        (w.player.x, w.player.y) = (3.5, 11.);
        w.mobs[0].set(Mode::Chase);
        for _ in 0..60 * 8 { w.mobs[0].timer = 9.; step(&mut w, Input::default()); }
        w.mobs[0].body.share(Zone::ArmL).max(w.mobs[0].body.share(Zone::ArmR))
    };
    let (fell, stands) = (mends(true), mends(false));
    assert!(fell > 0.95 && stands < 0.5, "{fell} {stands}");
}

#[test]
fn it_does_not_mind_a_fire() {
    let mut w = with(MobKind::Golem);
    w.lab_light(AT.0, AT.1);
    let hp = w.mobs[0].hp;
    pin(&mut w, 1.5);
    assert_eq!((w.mobs[0].hp, w.mobs[0].burning()), (hp, false));
}

// ------------------------------------------------------------ the clockwork guard
#[test]
fn a_hole_in_it_runs_it_down_and_a_pool_of_oil_winds_it_up() {
    let mut w = with(MobKind::Clockwork);
    let (legs, tell) = (w.mobs[0].legs(), w.mobs[0].tell());
    // Through the plates first, with a ball: iron on iron throws sparks, and they light what runs out.
    wield(&mut w, Weapon::Pistol);
    for _ in 0..5 { if blow(&mut w, 1.2, 0.) > 0 { break; } }
    (w.player.x, w.player.y) = (3.5, 11.);
    pin(&mut w, 2.);
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Oil && c.deep > 0.), "what it loses is on the floor");
    pin(&mut w, 8.);
    let m = &w.mobs[0];
    assert!(m.mode != Mode::Dead && m.filled() < 0.8, "{}", m.filled());
    assert!(m.legs() < legs && m.tell() > tell, "slower on its feet and with its arm");
    let low = m.filled();
    w.mobs[0].body.leak = 0.;
    for _ in 0..4 { w.lab_pour(Stuff::Oil, AT.0, AT.1); pin(&mut w, 1.5); }
    assert!(w.mobs[0].filled() > low + 0.1, "{low} {}", w.mobs[0].filled());
}

#[test]
fn it_burns_when_lit_and_that_does_it_harm() {
    let mut w = with(MobKind::Clockwork);
    let hp = w.mobs[0].hp;
    w.lab_light(AT.0, AT.1);
    pin(&mut w, 4.);
    let m = &w.mobs[0];
    assert!((m.burning() || m.mode == Mode::Dead) && m.hp < hp && m.filled() < 0.9, "{} {}", m.hp, m.filled());
}

#[test]
fn a_charge_stops_it_for_a_while() {
    let mut w = with(MobKind::Clockwork);
    (w.player.x, w.player.y, w.player.charges, w.player.ether) = (AT.0, AT.1 + 4., 0, 90.);
    wield(&mut w, Weapon::Pistol);
    let pinned = blow(&mut w, 4., 0.);
    assert!(own(&w, Ev::Ratchet) == 1, "it says so");
    let m = &mut w.mobs[0];
    m.set(Mode::Chase);
    m.timer = 9.;
    let at = (m.x, m.y);
    wait(&mut w, 1.5);
    assert!((w.mobs[0].x - at.0).hypot(w.mobs[0].y - at.1) < 0.05, "it stands ({pinned})");
    wait(&mut w, 4.);
    assert!((w.mobs[0].x - at.0).hypot(w.mobs[0].y - at.1) > 0.3 || matches!(w.mobs[0].mode, Mode::Windup | Mode::Attack), "and then it goes on");
}

#[test]
fn it_seizes_in_the_cold() {
    let moved = |cold: bool| {
        let mut w = with(MobKind::Clockwork);
        if cold { w.lab_wisp(AT.0, AT.1); }
        let mut late = 0.;
        for k in 0..100 {
            let m = &mut w.mobs[0];
            let from = (m.x, m.y);
            m.set(Mode::Chase); m.timer = 9.;
            if let Some(l) = w.mobs.iter_mut().find(|m| m.kind == MobKind::Wisp) { (l.x, l.y) = from; }
            step(&mut w, Input::default());
            if k > 80 { late += (w.mobs[0].x - from.0).hypot(w.mobs[0].y - from.1); }
        }
        (late, own(&w, Ev::Ratchet))
    };
    let (cold, warm) = (moved(true), moved(false));
    assert!(cold.1 == 1 && cold.0 == 0. && warm.0 > 0.5, "{cold:?} {warm:?}");
}

// ------------------------------------------------------------ the slime
#[test]
fn it_becomes_what_it_crosses() {
    for s in [Stuff::Oil, Stuff::Bile, Stuff::Blood] {
        let mut w = with(MobKind::Slime);
        pin(&mut w, 0.1);
        let had = all(&w);
        for _ in 0..4 { w.lab_pour(s, AT.0, AT.1); pin(&mut w, 1.); }
        let m = &w.mobs[0];
        assert!(m.sap() == Some(s) && of(m, s) > 0.6, "{s:?}: {:?} {}", m.sap(), of(m, s));
        assert!((all(&w) - had).abs() < 0.5, "and is worth what it was");
    }
}

#[test]
fn full_of_oil_it_burns_and_full_of_water_it_puts_a_fire_out() {
    let lit = |s: Stuff| {
        let mut w = with(MobKind::Slime);
        for _ in 0..4 { w.lab_pour(s, AT.0, AT.1); pin(&mut w, 1.); }
        let mut w2 = elsewhere(w);
        let hp = w2.mobs[0].hp;
        w2.lab_light(AT.0, AT.1);
        pin(&mut w2, 3.);
        (w2.mobs[0].body.skin.iter().filter(|k| k.held && k.heat > ALIGHT).count(), hp - w2.mobs[0].hp.max(0), w2.fires.iter().filter(|f| f.fuel > 0.).count())
    };
    let (oil, water) = (lit(Stuff::Oil), lit(Stuff::Water));
    assert!(oil.1 > 1, "{oil:?}");
    assert!(water.0 == 0 && water.1 == 0 && water.2 == 0, "{water:?}");
}

#[test]
fn a_charge_goes_through_all_of_it_if_it_carries() {
    let shot = |s: Option<Stuff>| {
        let mut w = with(MobKind::Slime);
        if let Some(s) = s { for _ in 0..4 { w.lab_pour(s, AT.0, AT.1); pin(&mut w, 1.); } }
        let mut w = elsewhere(w);
        (w.player.charges, w.player.ether) = (0, 90.);
        wield(&mut w, Weapon::Pistol);
        w.mobs[0].hp = 90; w.mobs[0].max_hp = 90;
        blow(&mut w, 3., -0.25)
    };
    let (water, oil) = (shot(None), shot(Some(Stuff::Oil)));
    assert!(water > oil + 1, "{water} {oil}");
}

#[test]
fn full_of_bile_it_eats_the_blade_that_cuts_it() {
    let dull = |s: Stuff| {
        let mut w = with(MobKind::Slime);
        for _ in 0..4 { w.lab_pour(s, AT.0, AT.1); pin(&mut w, 1.); }
        wield(&mut w, Weapon::Sword);
        let had = w.player.gear.dull[Weapon::Sword as usize];
        blow(&mut w, 1.2, -0.3);
        w.player.gear.dull[Weapon::Sword as usize] - had
    };
    let (bile, blood) = (dull(Stuff::Bile), dull(Stuff::Blood));
    assert!(bile > blood + 0.005, "{bile} {blood}");
}

#[test]
fn an_edge_makes_two_of_it_and_a_ball_does_not() {
    let cut = |a: Weapon, d: f32, pitch: f32| {
        let mut w = with(MobKind::Slime);
        pin(&mut w, 0.1);
        wield(&mut w, a);
        w.mobs[0].hp = 20; w.mobs[0].max_hp = 20;
        let had = all(&w);
        (w.player.x, w.player.y, w.player.ready_at) = (AT.0, AT.1 + d, 0.);
        let mut n = 0;
        for k in 0..40 { step(&mut w, Input { attack: k == 0, pitch, ..Default::default() }); n = living(&w).len(); if n > 1 { break; } }
        assert!((all(&w) - had).abs() < 0.5, "{had} {}", all(&w));
        n
    };
    // An edge that goes in near the middle leaves enough on both sides of it.
    assert_eq!(cut(Weapon::Sword, 1.2, -0.7), 2);
    assert_eq!(cut(Weapon::Pistol, 3., -0.3), 1);
    assert_eq!(nature(MobKind::Gob).unwrap().splits, Some(MobKind::Gob), "and a piece of it can be cut again");
}

/// One blow at a fresh slime that would live through many, at each of three heights: the harm of them all, and the most there were of it.
fn one_blow_each(a: Weapon, ready: impl Fn(&mut World)) -> (i32, usize) {
    let (mut harm, mut most) = (0, 0);
    for pitch in [-0.7, -0.55, -0.3] {
        let mut w = with(MobKind::Slime);
        pin(&mut w, 0.1);
        w.player.weapons.push(a);
        wield(&mut w, a);
        assert_eq!(w.player.weapon, a);
        ready(&mut w);
        (w.mobs[0].hp, w.mobs[0].max_hp) = (20, 20);
        harm += blow(&mut w, 1.2, pitch);
        most = most.max(living(&w).len());
    }
    (harm, most)
}

#[test]
fn a_hammer_makes_no_two_of_it() {
    let (harm, most) = one_blow_each(Weapon::Maul, |_| {});
    assert!(harm > 0 && most == 1, "harm {harm}, {most} of it");
}

#[test]
fn a_sword_edged_with_stone_makes_no_two_of_it() {
    assert!(one_blow_each(Weapon::Sword, |_| {}).1 > 1, "its own edge does");
    let (harm, most) = one_blow_each(Weapon::Sword, |w| w.lab_edge(Stuff::Stone));
    assert!(harm > 0 && most == 1, "harm {harm}, {most} of it");
}

#[test]
fn a_slime_can_be_killed_with_a_hammer() {
    let mut w = with(MobKind::Slime);
    pin(&mut w, 0.1);
    w.player.weapons.push(Weapon::Maul);
    wield(&mut w, Weapon::Maul);
    let mut n = 0;
    while n < 60 && !living(&w).is_empty() {
        blow(&mut w, 1.2, [-0.55, -0.3, -0.7][n % 3]);
        n += 1;
        assert!(living(&w).len() <= 1, "in two after {n} blows");
    }
    assert!(living(&w).is_empty(), "it stands after {n} blows");
}

/// The blade says where it comes apart, and there is jelly behind the cut and no hollow.
#[test]
fn a_blade_near_its_edge_takes_a_small_piece_and_through_the_middle_two_alike() {
    let cut = |aside: f32| {
        let mut w = with(MobKind::Slime);
        pin(&mut w, 0.1);
        (w.mobs[0].hp, w.mobs[0].max_hp) = (20, 20);
        let id = w.mobs[0].id;
        sliced(&mut w, id, 0., aside);
        for m in living(&w) { assert!(plan(m.figure()).slots.iter().zip(&m.body.skin).any(|(s, k)| s.core && k.held), "a {:?} is hollow", m.kind); }
        let mut n: Vec<u32> = living(&w).iter().map(|m| m.body.left).collect();
        n.sort();
        assert_eq!(n.len(), 2, "{aside} from the middle: {n:?}");
        (n[0], n[1])
    };
    let (middle, edge) = (cut(0.), cut(0.35));
    assert!(middle.0 * 3 > middle.1 * 2, "through the middle: {middle:?}");
    assert!(edge.0 * 2 < edge.1 && edge.0 < middle.0, "near the edge: {edge:?}, through the middle: {middle:?}");
}

#[test]
fn the_pieces_of_it_are_no_more_than_it_was() {
    for aside in [0., 0.2, 0.35] {
        let mut w = with(MobKind::Slime);
        pin(&mut w, 0.1);
        (w.mobs[0].hp, w.mobs[0].max_hp) = (20, 20);
        let (grains, worth) = (plan(w.mobs[0].figure()).slots.len() as u32, all(&w));
        let id = w.mobs[0].id;
        sliced(&mut w, id, 0., aside);
        let (n, left, life) = living(&w).iter().fold((0, 0, 0), |a, m| (a.0 + 1, a.1 + m.body.left, a.2 + m.hp));
        assert!(n == 2 && left <= grains && life < 20, "{n} pieces of {left} grains and {life} lives, out of {grains} and 20");
        assert!((all(&w) - worth).abs() < 0.5, "{worth} {}", all(&w));
    }
}

/// The largest piece is cut again and again, from the front and from the side in turn, and the rest are taken away.
#[test]
fn a_piece_of_a_piece_is_smaller_and_weaker_and_the_last_is_a_puddle() {
    let mut w = with(MobKind::Slime);
    let mut was = (plan(w.mobs[0].figure()).slots.len() as u32, w.mobs[0].max_hp);
    let (mut cuts, mut parted) = (0, 0);
    while !living(&w).is_empty() {
        assert!(cuts < 20, "there is no end to it: {was:?}");
        pin(&mut w, 0.3);
        let id = living(&w)[0].id;
        sliced(&mut w, id, if cuts % 2 == 0 { 0. } else { std::f32::consts::FRAC_PI_2 }, 0.);
        cuts += 1;
        let n = living(&w).len();
        let Some((id, left, most)) = living(&w).iter().map(|m| (m.id, m.body.left, m.max_hp)).max_by_key(|m| m.1) else { break };
        assert!(left < was.0 && most <= was.1, "cut {cuts}: {left} grains and {most} lives, out of {was:?}");
        if n == 2 { parted += 1; assert!(most < was.1 || was.1 == 1, "cut {cuts}: as tough as it was"); }
        w.mobs.retain(|m| m.id == id);
        was = (left, most);
    }
    assert!(parted > 1, "a piece of it comes apart as well: {parted} of {cuts} cuts");
    assert!(w.loose().0 > 0, "and what is left lies on the floor");
}

#[test]
fn one_slime_in_four_pieces_pays_as_one() {
    let mut w = with(MobKind::Slime);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (20, 20);
    // Each piece in its turn, and the others out of the way of the blade.
    for from in [0., std::f32::consts::FRAC_PI_2] {
        let ids: Vec<u32> = living(&w).iter().map(|m| m.id).collect();
        for id in ids {
            for _ in 0..18 {
                for (k, m) in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead).enumerate() { (m.x, m.y) = if m.id == id { AT } else { (8.5 + 2. * (k % 2) as f32, 8.5 + 1.8 * (k / 2) as f32) }; m.set(Mode::Stagger); m.timer = 9.; }
                step(&mut w, Input::default());
            }
            sliced(&mut w, id, from, 0.);
        }
    }
    assert_eq!(living(&w).len(), 4);
    wait(&mut w, 0.3);
    let id = living(&w)[0].id;
    sliced(&mut w, id, 0., 0.);
    assert!(living(&w).len() <= 4, "so many and no more");
    while !living(&w).is_empty() {
        let id = living(&w)[0].id;
        assert_eq!(w.stats.kills, 0, "there is some of it yet");
        let mid = middle(&w, id);
        // From straight above, and hard enough for any of them.
        let _ = w.lab_harm(Harm::Blunt, 99, 0., None, &Aim { eye: V(mid.0, mid.1, tuning::EYE_H), dir: V(0.01, 0., -1.).norm(), spot: (mid.0, mid.1), room: None });
        step(&mut w, Input::default());
        assert!(w.time < 60., "it cannot be put down");
    }
    assert_eq!(w.stats.kills, 1);
}

/// One slime cut in two, with twenty lives in it before that.
fn halves() -> World {
    let mut w = with(MobKind::Slime);
    pin(&mut w, 0.1);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (20, 20);
    let id = w.mobs[0].id;
    sliced(&mut w, id, 0., 0.1);
    assert_eq!(living(&w).len(), 2);
    w
}
/// Both are held side by side for so long, and then let go.
fn beside(w: &mut World, s: f32) {
    for _ in 0..(s * 60.) as u32 {
        for (k, m) in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead).enumerate() { (m.x, m.y) = (AT.0 - 0.6 + 1.2 * k as f32, AT.1); m.set(Mode::Stagger); m.timer = 9.; }
        step(w, Input::default());
    }
    for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead) { m.set(Mode::Chase); m.timer = 6.; }
}

#[test]
fn two_pieces_left_alone_are_one_again_and_no_more_than_it_was() {
    let (grains, worth) = { let w = with(MobKind::Slime); (plan(w.mobs[0].figure()).slots.len() as u32, all(&w)) };
    let mut w = halves();
    let (life, most) = living(&w).iter().fold((0, 0), |a, m| (a.0 + m.hp, a.1.max(m.body.left)));
    beside(&mut w, 4.5);
    assert_eq!(living(&w).len(), 2, "not before they have touched");
    for _ in 0..60 * 4 { if living(&w).len() < 2 { break; } step(&mut w, Input::default()); }
    let one = living(&w);
    assert_eq!(one.len(), 1);
    assert!(one[0].kind == MobKind::Slime && one[0].body.left > most && one[0].body.left <= grains, "{:?} of {} grains, out of {most} and {grains}", one[0].kind, one[0].body.left);
    assert!(one[0].hp <= life && one[0].hp <= one[0].max_hp && one[0].max_hp <= 20, "{} of {} lives, out of {life}", one[0].hp, one[0].max_hp);
    assert!((all(&w) - worth).abs() < 0.5, "{worth} {}", all(&w));
    assert_eq!(w.stats.kills, 0, "nobody has put any of it down");
}

#[test]
fn a_blow_keeps_them_apart() {
    let mut w = halves();
    for _ in 0..3 {
        beside(&mut w, 2.);
        let id = living(&w)[0].id;
        let mid = middle(&w, id);
        let eye = V(mid.0, mid.1 + 1.5, tuning::EYE_H);
        w.lab_harm(Harm::Blunt, 1, 0., None, &Aim { eye, dir: (mid - eye).norm(), spot: (mid.0, mid.1), room: None }).unwrap();
    }
    // The other has been left alone for six seconds, and this one has not.
    beside(&mut w, 0.1);
    wait(&mut w, 2.5);
    assert_eq!(living(&w).len(), 2);
}

/// What is gone from the pool is what the slime has more of it, grain for grain.
#[test]
fn it_takes_from_a_pool_what_it_drinks() {
    let deep = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Oil).map(|c| c.deep).sum::<f32>();
    let pool = |drinks: bool| {
        let mut w = with(MobKind::Slime);
        pin(&mut w, 0.1);
        if !drinks { w.mobs.clear(); }
        w.lab_pour(Stuff::Oil, AT.0, AT.1);
        pin(&mut w, 1.);
        w
    };
    let (with, without) = (pool(true), pool(false));
    let gone = deep(&without) - deep(&with);
    let grains = with.mobs[0].body.skin.iter().filter(|k| k.held && k.stuff == Stuff::Oil).count() as f32;
    let each = gem_matter::GRAIN.powi(3) * (tuning::wet::CELLS * tuning::wet::CELLS) as f32 / tuning::heaps::HIGH;
    assert!(grains > 100. && (gone - grains * each).abs() < gone * 0.1, "{gone} cells for {grains} grains of {each}");
}

#[test]
fn frozen_it_stands_still_and_one_blow_is_enough() {
    let mut w = with(MobKind::Slime);
    w.lab_wisp(AT.0, AT.1);
    pin(&mut w, 5.);
    assert!(w.mobs[0].stiff() && saw(&w, Ev::Freeze), "{}", of(&w.mobs[0], Stuff::Ice));
    w.mobs[0].set(Mode::Chase); w.mobs[0].timer = 9.;
    let at = (w.mobs[0].x, w.mobs[0].y);
    for _ in 0..60 { let l = w.mobs.iter_mut().find(|m| m.kind == MobKind::Wisp).unwrap(); (l.x, l.y) = AT; step(&mut w, Input::default()); }
    assert_eq!((w.mobs[0].x, w.mobs[0].y), at, "it cannot bend");
    w.mobs.retain(|m| m.kind == MobKind::Slime);
    wield(&mut w, Weapon::Sword);
    blow(&mut w, 1.2, -0.3);
    assert!(saw(&w, Ev::IceBreaks) && w.mobs.iter().all(|m| m.mode == Mode::Dead), "in pieces, and not in two");
}

/// Where in the room each grain is that it still has, but for those that lie on the floor.
fn grains_of(w: &World, m: &Mob) -> Vec<V> {
    let mut at = vec![];
    m.stand_in(w, 1., &mut at, &mut Default::default());
    let up = w.floor.ground_at(m.x, m.y);
    plan(m.figure()).slots.iter().enumerate().filter(|(i, _)| m.body.skin.get(*i).is_none_or(|k| k.held)).map(|(_, s)| at[s.part as usize].put(s.at) + V(0., 0., up)).filter(|q| q.2 > up + 0.1).collect()
}
/// How far the lump is from its place that is furthest from it.
fn apart(m: &Mob) -> f32 { m.clump.as_ref().map_or(0., |c| c.lumps.iter().map(|l| l.at.len()).fold(0., f32::max)) }

/// A post stands between it and whoever it is after. Beside the post some of it is before that and some behind it, and past it it is whole.
#[test]
fn it_goes_round_a_post_on_both_sides_and_is_one_again() {
    let mut w = with(MobKind::Slime);
    let post = (9.5, 6.5);
    w.lab_pillar(post.0, post.1);
    (w.mobs[0].x, w.mobs[0].y) = (7., 6.6);
    let (mut both, mut most, mut past) = (0, 0f32, false);
    for _ in 0..60 * 5 {
        (w.player.x, w.player.y) = (13.5, 6.5);
        if w.mobs[0].x < 11. { w.mobs[0].set(Mode::Chase); w.mobs[0].timer = 9.; }
        step(&mut w, Input::default());
        let m = &w.mobs[0];
        most = most.max(apart(m));
        // As far to the side as the post itself reaches.
        let beside: Vec<f32> = grains_of(&w, m).into_iter().filter(|q| (q.1 - post.1).abs() < 0.35).map(|q| q.0 - post.0).collect();
        both = both.max(beside.iter().filter(|x| **x < 0.).count().min(beside.iter().filter(|x| **x > 0.).count()));
        if m.x > 11. { past = true; break; }
    }
    assert!(past, "it has not come round: {} {}", w.mobs[0].x, w.mobs[0].y);
    assert!(both > 20 && most > 0.05, "{both} grains on either side, and no lump further than {most} from its place");
    // Nobody is there any more, and it stands in the open.
    (w.player.x, w.player.y) = (3.5, 11.);
    for _ in 0..60 * 2 { let m = &mut w.mobs[0]; m.set(Mode::Stagger); m.timer = 9.; step(&mut w, Input::default()); }
    assert!(apart(&w.mobs[0]) < 0.02, "it is one again: {}", apart(&w.mobs[0]));
}

/// After somebody who goes along the walls and into the corners.
#[test]
fn none_of_it_is_ever_in_a_wall() {
    for kind in [MobKind::Slime, MobKind::Gob] {
        let mut w = with(kind);
        let mut most = 0f32;
        for k in 0..60 * 12 {
            w.mobs[0].set(Mode::Chase); w.mobs[0].timer = 9.;
            let a = k as f32 / 110.;
            step(&mut w, Input { mx: a.cos(), my: a.sin(), ..Default::default() });
            let m = &w.mobs[0];
            most = most.max(apart(m));
            let shut: Vec<V> = grains_of(&w, m).into_iter().filter(|q| !w.floor.tile(q.0, q.1).open()).collect();
            assert!(shut.is_empty(), "{kind:?}, step {k}, at {} {}: {} of it in the wall, one at {:?}", m.x, m.y, shut.len(), shut[0]);
        }
        assert!(most > 0.05, "{kind:?}: its lumps never stirred: {most}");
    }
}

// ------------------------------------------------------------ on watch
/// One on watch, and somebody four tiles before it in the open. It has just begun to look.
fn noticed() -> World {
    let mut w = with(MobKind::Clockwork);
    w.mobs[0].face = -UP;
    (w.player.x, w.player.y) = (AT.0, AT.1 + 4.);
    wait(&mut w, 0.1);
    assert_eq!(w.mobs[0].mode, Mode::Seek, "it has seen somebody");
    w
}

#[test]
fn a_guard_looks_before_it_comes_and_forgets_whoever_steps_back() {
    let looks = tuning::minds::GUARD_LOOKS;
    for stays in [true, false] {
        let mut w = noticed();
        wait(&mut w, looks / 2.);
        let m = &w.mobs[0];
        assert!(m.mode == Mode::Seek && (m.x - AT.0).hypot(m.y - AT.1) < 0.05, "it stands and looks: {:?} at {} {}", m.mode, m.x, m.y);
        // Behind its back, and too far off to be felt there.
        if !stays { (w.player.x, w.player.y) = (AT.0, AT.1 - 2.); }
        wait(&mut w, looks);
        assert_eq!(w.mobs[0].mode, if stays { Mode::Chase } else { Mode::Idle }, "stays: {stays}");
        if stays { continue; }
        wait(&mut w, 1.);
        assert_eq!(w.mobs[0].mode, Mode::Idle, "it has forgotten them");
        // It is still wary, and does not look twice.
        (w.player.x, w.player.y) = (AT.0, AT.1 + 4.);
        wait(&mut w, 0.1);
        assert_eq!(w.mobs[0].mode, Mode::Chase);
    }
}

#[test]
fn a_guard_that_is_struck_does_not_stop_to_look() {
    let mut w = noticed();
    let mid = middle(&w, w.mobs[0].id);
    let eye = V(mid.0, mid.1 + 1.5, tuning::EYE_H);
    w.lab_harm(Harm::Blunt, 1, 0., None, &Aim { eye, dir: (mid - eye).norm(), spot: (mid.0, mid.1), room: None }).unwrap();
    assert_eq!(w.mobs[0].mode, Mode::Stagger);
    // Whoever did it is out of its sight at once, and that is no help to them.
    (w.player.x, w.player.y) = (AT.0, AT.1 - 2.);
    for _ in 0..60 {
        step(&mut w, Input::default());
        assert!(!matches!(w.mobs[0].mode, Mode::Idle | Mode::Seek), "it stands and looks: {:?}", w.mobs[0].mode);
        if w.mobs[0].mode == Mode::Chase { return; }
    }
    panic!("it does not come: {:?}", w.mobs[0].mode);
}

// ------------------------------------------------------------ all of them
/// Left to themselves with somebody in reach, each of them hurts; and each says so beforehand.
#[test]
fn each_of_them_comes_and_strikes_and_can_be_seen_to() {
    for k in [MobKind::Golem, MobKind::Clockwork, MobKind::Slime, MobKind::Gob] {
        let mut w = with(k);
        (w.player.x, w.player.y) = (AT.0, AT.1 + 4.);
        w.mobs[0].set(Mode::Chase); w.mobs[0].timer = 9.;
        let (mut drawn, mut hurt) = (0, false);
        for _ in 0..60 * 12 { step(&mut w, Input::default()); if !hurt && w.mobs[0].mode == Mode::Windup { drawn += 1; } hurt |= w.player.lives < 9; }
        assert!(hurt, "{k:?} never lands one");
        assert!(drawn > 18, "{k:?} gives {drawn} steps of warning");
        assert_eq!(w.events.iter().find(|e| e.kind == nature(k).unwrap().voice).map(|e| e.mob), Some(Some(k)));
    }
}

/// Few of them, none at the door, none twice in a room, and the floor under them the same as ever.
#[test]
fn they_are_few_and_never_in_the_way() {
    let mut n = [0usize; 4];
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let f = Floor::generate(seed * 7919, depth, Options::default());
        let w = World::lab_on(f);
        let mine: Vec<&Mob> = w.mobs.iter().filter(|m| beings::made(m.kind)).collect();
        for m in &mine {
            let k = nature(m.kind).unwrap();
            // Enough of the room is like one of its homes, whatever else runs into it there.
            let blend = w.floor.site(m.room as usize).blend;
            assert!(k.homes.iter().map(|b| blend.share(*b)).sum::<f32>() > tuning::beings::AT_HOME && w.floor.rooms[m.room as usize].kind == RoomKind::Normal);
            assert!((m.x - w.floor.start.0).hypot(m.y - w.floor.start.1) >= 6. && !nav::clear(&w.floor, w.floor.start.0, w.floor.start.1, m.x, m.y, false));
            assert!(w.floor.flags[w.floor.idx(m.x, m.y)] & SOLID == 0);
            assert!(mine.iter().filter(|o| o.room == m.room).count() == 1);
        }
        for (i, k) in [MobKind::Golem, MobKind::Clockwork, MobKind::Slime].into_iter().enumerate() {
            let of = mine.iter().filter(|m| m.kind == k).count();
            assert!(of <= nature(k).unwrap().most[depth as usize - 1]);
            n[i] += of;
        }
        n[3] += 1;
        w.audit().unwrap();
    } }
    println!("golems, guards, slimes on so many floors: {n:?}");
    if gem_asked::all("how many there are of all the seeds") { assert!(n[..3].iter().all(|k| *k > 15), "{n:?}"); }
}

/// They are put down with dice of their own: whatever the run draws next, it draws the same with them or without. Two runs over
/// the same seed, of which one has them taken out before anything happens, leave the same things lying in the same places.
#[test]
fn the_run_goes_on_as_if_they_had_not_been_drawn() {
    let mut found = 0;
    for seed in gem_asked::seeds(40) {
        let f = Floor::generate(seed * 7919, 2, Options::default());
        let mut w = World::lab_on(f.clone());
        if !w.mobs.iter().any(|m| beings::made(m.kind)) { continue; }
        found += 1;
        // Rooms none of them settles in.
        let mut bare = f;
        for r in &mut bare.rooms { if r.kind == RoomKind::Normal { r.kind = RoomKind::Start; } }
        let mut without = World::lab_on(bare);
        assert!(!without.mobs.iter().any(|m| beings::made(m.kind)));
        let faces = |w: &mut World| { let id = w.lab_beast(MobKind::Rat, 5., 5.); w.mobs.iter().find(|m| m.id == id).unwrap().face.to_bits() };
        assert_eq!(faces(&mut w), faces(&mut without), "seed {seed}");
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(found > 5); }
}

/// The same run twice is the same run.
#[test]
fn they_do_the_same_twice() {
    let go = || {
        let mut w = with(MobKind::Slime);
        w.lab_beast(MobKind::Golem, 6., 4.);
        w.lab_beast(MobKind::Clockwork, 13., 5.);
        for m in &mut w.mobs { m.set(Mode::Chase); m.timer = 9.; }
        for k in 0..60 * 15 { step(&mut w, Input { attack: k % 50 == 0, mx: ((k / 90) as f32).sin(), my: ((k / 70) as f32).cos(), ..Default::default() }); }
        (w.mobs.iter().map(|m| (m.kind, m.x.to_bits(), m.y.to_bits(), m.hp, m.body.left)).collect::<Vec<_>>(), w.grains.len())
    };
    assert_eq!(go(), go());
    assert!(anatomy(gem_matter::Figure::Golem).hard);
}
