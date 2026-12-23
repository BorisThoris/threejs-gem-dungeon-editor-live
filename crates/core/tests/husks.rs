//! Loose pieces stand up as a Husk. They do not do it where it would be the end of them, nor for ever.

use gem_core::ether::Mind;
use gem_core::map::*;
use gem_core::*;
use gem_matter::Stuff;

const AT: (f32, f32) = (9.5, 7.5);

/// The lab with nobody in it but the player, far off and looking away, and a heap of pieces that have begun to stir.
fn heap() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face, p.lamp_up) = (3.5, 10.5, 3.5, 10.5, std::f32::consts::PI, false);
    for _ in 0..20 { w.lab_pour(Stuff::Bone, AT.0, AT.1); }
    for g in &mut w.grains { (g.mind, g.worth, g.t, g.h) = (Mind::Creep, 0.1, 0., 0.); }
    w
}
/// How often one rises in so many seconds, and where the last one did.
fn rises(w: &mut World, s: f32, mut each: impl FnMut(&mut World)) -> usize {
    let mut n = 0;
    for _ in 0..(s * 60.) as u32 {
        w.events.clear();
        w.player.lives = 9;
        w.step(&Input { aim: Some(w.player.face), ..Input::default() });
        n += w.events.iter().filter(|e| e.kind == Ev::HuskRise).count();
        each(w);
    }
    w.audit().unwrap();
    n
}

#[test]
fn none_rises_on_teeth() {
    assert!(rises(&mut heap(), 5., |_| {}) > 0, "on a bare floor they do");
    // A flagstone that has fallen never goes down again: it bites for as long as somebody treads there.
    for kind in [ThingKind::Spikes, ThingKind::Flag] {
        let mut w = heap();
        let i = w.floor.add_thing(kind, AT.0, AT.1, 0).id;
        w.floor.things[i].state = 2;
        assert_eq!(rises(&mut w, 20., |_| {}), 0, "on {kind:?}");
    }
}

#[test]
fn none_rises_in_a_fire() {
    let mut w = heap();
    w.lab_light(AT.0, AT.1);
    for f in &mut w.fires { f.heat = 1.; }
    let burns = |w: &World| w.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == (AT.0 as i32, AT.1 as i32));
    assert!(burns(&w));
    let (mut lit, mut dead) = (true, 0);
    rises(&mut w, 20., |w| { let n = w.mobs.iter().filter(|m| m.mode == Mode::Dead).count(); if lit { dead = dead.max(n); } lit &= burns(w); });
    assert_eq!(dead, 0, "in a fire");
}

#[test]
fn what_falls_apart_rises_a_few_times_and_no_more() {
    let n = rises(&mut heap(), 60., |w| for m in &mut w.mobs { if m.mode == Mode::Rise { m.t = 99.; } });
    assert!((1..=6).contains(&n), "it rose {n} times");
}

/// Getting up is paid for once, by those who do it, and the event says how much it was. What they leave when they fall is all the rest.
#[test]
fn rising_has_a_price_and_falling_has_none() {
    let mut w = heap();
    // Some that lie near by, and are none of its pieces.
    for _ in 0..4 { w.lab_pour(Stuff::Bone, AT.0 + 2., AT.1); }
    for g in w.grains.iter_mut().filter(|g| g.x > AT.0 + 1.) { (g.mind, g.pinned, g.worth) = (Mind::Lie, true, 0.05); }
    let all = |w: &World| w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether;
    let (had, mut paid, mut rose) = (all(&w), 0., 0);
    for k in 0..60 * 20 {
        w.events.clear();
        w.player.lives = 9;
        w.step(&Input { aim: Some(w.player.face), ..Input::default() });
        for e in w.events.iter().filter(|e| e.kind == Ev::HuskRise) { assert!(e.n >= 6. * 0.29, "{}", e.n); paid += e.n; rose += 1; }
        if k % 300 == 299 { for m in &mut w.mobs { if m.mode == Mode::Rise { m.t = 99.; } } }
        assert!((all(&w) + paid - had).abs() < 0.05, "{} and {paid} of {had}", all(&w));
    }
    assert!(rose > 0);
}

#[test]
fn beside_a_trap_they_rise() {
    let mut w = heap();
    w.floor.add_thing(ThingKind::Spikes, AT.0 + 1., AT.1, 0);
    assert!(rises(&mut w, 5., |_| {}) > 0);
}

/// Found by the fuzzer: somebody stands still, and 394 of them die in 34 seconds.
#[test]
fn a_floor_does_not_fill_with_the_dead() {
    let mut w = World::resume("gem1 seed=237575 cycle=0 depth=1 delver=0 lives=90 max=90 gems=15 oil=90 lamp=1 slots=9 weapon=0 weapons=0,1,4 items=10,10,10 known=1,4 relics=0,1,3 charge=1,1,2,0,2,2,1,1,2,1,2,1,0 deeds= taken=0 spent=0 lost=0 kills=0 rooms=0 seconds=0 lore=237575 books=0 charges=9 ether=41 stolen=0 dull=0.5,0.2,1,0,0.9 plates=none cracked=0 edges=0:Ember:200 coats=none store=Bone:300,Iron:300,Flesh:300,Cloth:300,Wood:300,Stone:300,Gold:300,Gem:300,Ember:300,Ether:300,Ash:300,Water:300,Blood:300,Oil:300,Tallow:300,Slag:300,Bile:300,Ice:300,Creeper:300,Fungus:300,Clinker:300 power=0").unwrap();
    w.player.keys += 1;
    let mut n = 0;
    for k in 0..2100 {
        w.events.clear();
        w.step(&Input { pitch: -0.7, aim: Some(2.3561945), use_: k % 20 == 8, drop_key: k % 20 == 18, ..Input::default() });
        for e in w.events.iter().filter(|e| e.kind == Ev::HuskRise) {
            n += 1;
            if n < 4 || n % 100 == 0 { println!("{n} at {k}: {:.1},{:.1} fires {:?} things {:?} pool {:?} grains {}", e.x, e.y, w.fires.iter().filter(|f| (f.x, f.y) == (e.x as i32, e.y as i32)).map(|f| f.heat).collect::<Vec<_>>(), w.floor.things.iter().filter(|t| !t.gone && (t.x - e.x).hypot(t.y - e.y) < 1.2).map(|t| (t.kind, t.state)).collect::<Vec<_>>(), w.pools.at(e.x, e.y), w.grains.iter().filter(|g| (g.x as i32, g.y as i32) == (e.x as i32, e.y as i32)).count()); }
        }
    }
    println!("{n} rose; {} on the list", w.mobs.len());
    assert!(n <= 12, "{n} rose");
}

/// Once its pieces lie, they are all there is of it.
#[test]
fn the_dead_leave_the_list_and_their_pieces_stay() {
    let mut w = heap();
    w.grains.clear();
    let id = w.lab_beast(MobKind::Bonehand, AT.0, AT.1);
    // What sleeps does not tread on anything.
    w.mobs.iter_mut().find(|m| m.id == id).unwrap().set(Mode::Idle);
    let toad = w.lab_beast(MobKind::Toad, 12.5, 8.5);
    let i = w.floor.add_thing(ThingKind::Spikes, AT.0, AT.1, 0).id;
    w.floor.things[i].state = 2;
    w.mobs.iter_mut().find(|m| m.id == toad).unwrap().set(Mode::Dead);
    rises(&mut w, 1., |_| {});
    assert!(w.mobs.iter().any(|m| m.kind == MobKind::Bonehand && m.mode == Mode::Dead), "it is seen to fall");
    rises(&mut w, 12., |_| {});
    assert!(w.mobs.iter().all(|m| m.kind != MobKind::Bonehand) && w.loose().0 > 300, "{} lie there", w.loose().0);
    assert!(w.mobs.iter().any(|m| m.id == toad), "what does not come apart is its own body");
}

/// While one lies there and is still on the list, the room is written down and copied. When it leaves, nobody else changes places.
#[test]
fn nobody_is_mixed_up_when_the_dead_leave() {
    use gem_core::scene::Place;
    let mut w = heap();
    w.grains.clear();
    let first = w.lab_beast(MobKind::Bonehand, AT.0, AT.1);
    w.mobs.iter_mut().find(|m| m.id == first).unwrap().set(Mode::Idle);
    let i = w.floor.add_thing(ThingKind::Spikes, AT.0, AT.1, 0).id;
    w.floor.things[i].state = 2;
    let (guard, rat) = (w.lab_beast(MobKind::Bonehand, 14.5, 4.5), w.lab_beast(MobKind::Rat, 12.5, 9.5));
    rises(&mut w, 4., |_| {});
    let who = |w: &World| w.mobs.iter().map(|m| (m.id, m.kind)).collect::<Vec<_>>();
    assert_eq!(who(&w), [(first, MobKind::Bonehand), (guard, MobKind::Bonehand), (rat, MobKind::Rat)]);
    assert_eq!(w.mobs[0].mode, Mode::Dead);
    let kills = w.stats.kills;
    let (kept, mut copy) = (w.lab_text(5, Place::Own), w.clone());
    let (mut read, _, _) = World::lab_read(&kept).unwrap();
    let kinds = |w: &World| { let mut v: Vec<_> = w.mobs.iter().filter(|m| m.mode != Mode::Dead).map(|m| format!("{:?}", m.kind)).collect(); v.sort(); v };
    assert_eq!(kinds(&read), ["Bonehand", "Rat"]);
    let hp = w.mobs[1].hp;
    for w in [&mut w, &mut copy, &mut read] { rises(w, 10., |_| {}); }
    assert_eq!(who(&w), [(guard, MobKind::Bonehand), (rat, MobKind::Rat)]);
    assert_eq!((w.mobs[0].hp, w.stats.kills), (hp, kills), "it is still counted, and nobody else is hurt by it");
    assert_eq!(w.lab_text(5, Place::Own), copy.lab_text(5, Place::Own), "a copy goes on as the first does");
    assert_eq!(kinds(&read), ["Bonehand", "Rat"]);
}
