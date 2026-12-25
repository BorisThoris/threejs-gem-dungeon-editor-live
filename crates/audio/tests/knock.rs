//! Doors, blows and lids are heard as what they are made of and by their weight and speed, whoever works them. Measured, not
//! listened to.

use gem_audio::{Audio, Cmd, Listener, Scene, mixer::CEILING, touch::*, voice::HERE};
use gem_core::{Ev, Event, Input, View, World, blow::{Met, energy}, map::{MobKind, ThingKind}, tuning::DT};
use gem_matter::Stuff;

const SR: f32 = 48000.;
fn rms(b: &[f32]) -> f32 { (b.iter().map(|x| x * x).sum::<f32>() / b.len().max(1) as f32).sqrt() }
fn high(b: &[f32]) -> f32 { let l: Vec<f32> = b.iter().step_by(2).copied().collect(); l.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>() / l.iter().map(|x| x * x).sum::<f32>().max(1e-9) }
fn play(ev: Ev, t: Touch, secs: f32) -> Vec<f32> {
    let mut a = Audio::new(SR, 4);
    a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
    a.render(&mut vec![0.; 9600]);
    a.apply(Cmd::Play { ev, n: t.pack(), at: HERE });
    let mut b = vec![0.; (secs * SR) as usize * 2];
    a.render(&mut b);
    assert!(b.iter().all(|x| x.is_finite() && x.abs() <= CEILING));
    b
}
/// What the ear is told of an event in that world.
fn told(w: &World, e: Event) -> Touch {
    let mut out = None;
    Listener::default().frame(Some(w), View::default(), &[e], false, 1., 1., DT, |c| if let Cmd::Play { ev, n, .. } = c && ev == e.kind { out = Some(Touch::of(n)); });
    out.expect("heard")
}

#[test]
fn a_blow_goes_through_one_number_and_back() {
    for on in Stuff::ALL { for by in Stuff::ALL {
        let m = Met { on, by, force: 0.4 };
        let q = Met::of(m.pack()).unwrap();
        assert!(q.on == m.on && q.by == m.by && (q.force - m.force).abs() < 0.01);
    } }
    assert_eq!(Met::of(0), None);
    assert!(energy(100., 10.) > energy(100., 5.) + 0.1 && energy(400., 5.) > energy(100., 5.) + 0.1);
}

/// Nobody says what a blow sounds like: a sword on bones, on a golem and in a slime are three things because the three are.
#[test]
fn a_blow_is_heard_as_what_it_meets() {
    let strikes = |kind: MobKind| {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.step(&Input::default());
        (w.player.x, w.player.y, w.player.face) = (4.5, 7.5, 0.);
        w.lab_beast(kind, 5.6, 7.5);
        for i in 0..90 {
            w.step(&Input { aim: Some(0.), attack: i % 45 == 0, ..Default::default() });
            if let Some(e) = std::mem::take(&mut w.events).into_iter().find(|e| e.kind == Ev::Hit) { return told(&w, e); }
        }
        panic!("{kind:?} was not struck");
    };
    let (bones, golem, slime) = (strikes(MobKind::Bonehand), strikes(MobKind::Golem), strikes(MobKind::Slime));
    assert!(bones.by == Stuff::Iron && bones.on != golem.on && golem.on != slime.on && bones.on != slime.on, "{bones:?} {golem:?} {slime:?}");
    let of = |on, force| play(Ev::Hit, Touch { on, by: Stuff::Iron, size: 0.4, force, ..Touch::default() }, 0.8);
    assert!(high(&of(Stuff::Iron, 0.6)) > high(&of(Stuff::Flesh, 0.6)) * 2.);
    assert!(rms(&of(Stuff::Bone, 0.9)) > rms(&of(Stuff::Bone, 0.3)) * 1.3, "the harder the louder");
}

#[test]
fn a_door_is_heard_as_what_it_is_of() {
    let w = World::new(3, Default::default());
    let mut seen = vec![];
    for d in &w.floor.doors {
        let c = d.center();
        let mut near = World::new(3, Default::default());
        (near.player.x, near.player.y) = c;
        let t = told(&near, Event { kind: Ev::DoorShut, x: c.0, y: c.1, ..Default::default() });
        assert!(t.size > 0.3 && t.on == gem_core::groan::mostly(gem_core::doors::figure(&w.floor, d)), "{t:?}");
        seen.push(t.on);
    }
    assert!(!seen.is_empty());
    let of = |ev, on, size| play(ev, Touch { on, by: Stuff::Stone, size, force: 0.5, ..Touch::default() }, 1.2);
    for ev in [Ev::DoorOpen, Ev::DoorShut] {
        assert!(high(&of(ev, Stuff::Iron, 0.7)) > high(&of(ev, Stuff::Wood, 0.7)) * 1.3, "{ev:?}");
        assert!(rms(&of(ev, Stuff::Wood, 0.9)) > rms(&of(ev, Stuff::Wood, 0.3)) * 1.3, "{ev:?}");
    }
    assert!(rms(&of(Ev::DoorShut, Stuff::Wood, 0.7)) > rms(&of(Ev::DoorOpen, Stuff::Wood, 0.7)), "it comes down harder than it goes up");
}

#[test]
fn a_lid_is_heard_as_what_it_is_of() {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.floor.add_thing(ThingKind::Chest, 6.5, 7.5, 0);
    (w.player.x, w.player.y) = (5.5, 7.5);
    let t = told(&w, Event { kind: Ev::Chest, x: 6.5, y: 7.5, ..Default::default() });
    assert_eq!(t.on, Stuff::Wood, "{t:?}");
    let of = |on| play(Ev::Chest, Touch { on, by: Stuff::Iron, size: 0.5, force: 0.5, ..Touch::default() }, 1.2);
    let (a, b) = (of(Stuff::Wood), of(Stuff::Stone));
    let half = SR as usize * 7 / 10;
    assert!((high(&a[..half]) / high(&b[..half]) - 1.).abs() > 0.15, "wood and stone");
}

/// Nobody wrote a sound for a crate of ice. It has one, because it is ice now.
#[test]
fn what_has_become_something_else_breaks_as_that() {
    let breaks = |of: Option<Stuff>| {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.step(&Input::default());
        (w.player.x, w.player.y) = (5.5, 7.5);
        let i = w.lab_rest(ThingKind::Crate, 7.5, 7.5);
        if let Some(s) = of { w.lab_made_of(i, s); }
        w.events.clear();
        w.lab_break(i);
        let smash = w.events.iter().find(|e| e.kind == Ev::Smash).copied().expect("it broke");
        told(&w, smash).on
    };
    assert_eq!(breaks(None), Stuff::Wood);
    for s in [Stuff::Ice, Stuff::Gem, Stuff::Stone, Stuff::Bone] { assert_eq!(breaks(Some(s)), s); }
}

/// How far apart two sounds have to be, in decibels over all pitches.
const APART: f32 = 4.;
/// How loud each stretch of pitch is, by half octaves from 60 Hz, in the first tenth of a second and after it, as decibels round their middle.
fn face(b: &[f32]) -> Vec<f32> {
    let one: Vec<f32> = b.iter().step_by(2).copied().collect();
    let mut out = vec![];
    for part in [&one[..4800], &one[4800..14400]] {
        for i in 0..15 {
            let near = |j: f32| { let w = std::f32::consts::TAU * 60. * (i as f32 / 2. + j / 12.).exp2() / SR; let (a, c) = part.iter().enumerate().fold((0., 0.), |s, (n, x)| (s.0 + x * (w * n as f32).cos(), s.1 + x * (w * n as f32).sin())); (a * a + c * c) / part.len() as f32 };
            out.push(10. * ((0..6).map(|j| near(j as f32)).sum::<f32>() + 1e-7).log10());
        }
    }
    let mid = out.iter().sum::<f32>() / out.len() as f32;
    out.iter().map(|x| x - mid).collect()
}
/// How far apart two sounds are, in decibels over all pitches.
fn between(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32 }
#[test]
fn what_is_frozen_goes_like_glass_whatever_it_was() {
    // Struck, and coming apart; against ice, and against what it is when it is warm.
    for ev in [Ev::Hit, Ev::ComesApart] {
        let of = |on, state| face(&play(ev, Touch { on, by: Stuff::Iron, state, size: 0.5, force: 0.7, ..Touch::default() }, 0.6));
        let ice = of(Stuff::Ice, State::Whole);
        for on in [Stuff::Wood, Stuff::Flesh] {
            let (warm, frozen) = (of(on, State::Whole), of(on, State::Frozen));
            assert!(between(&frozen, &ice) < between(&warm, &ice) * 0.8, "{ev:?} {on:?}: {} against {}", between(&frozen, &ice), between(&warm, &ice));
        }
    }
}
#[test]
fn a_blow_and_a_break_tell_of_the_frost_in_it() {
    use gem_core::soaking::Deed;
    let said = |deed: Option<Deed>| {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.step(&Input::default());
        (w.player.x, w.player.y) = (5.5, 7.5);
        w.lab_beast(MobKind::Slime, 7., 6.);
        w.lab_rest(ThingKind::Statue, 8.5, 7.5);
        w.lab_bomb(7.5, 7.5);
        if let Some(d) = deed { assert!(w.lab_damp(d, 7., 6., 1., 9.) > 0 && w.lab_damp(d, 8.5, 7.5, 0.5, 9.) > 0); }
        let blow = told(&w, Event { kind: Ev::Hit, x: 7., y: 6., cells: Met { on: Stuff::Flesh, by: Stuff::Iron, force: 0.5 }.pack(), ..Default::default() }).state;
        let broke = (0..900).find_map(|_| { w.events.clear(); w.player.lives = 9; w.step(&Input::default()); w.events.iter().find(|e| e.kind == Ev::ComesApart && e.n as usize == Stuff::Stone as usize).copied() }).expect("the statue breaks");
        (blow, told(&w, broke).state)
    };
    assert_eq!((said(None), said(Some(Deed::Freeze))), ((State::Whole, State::Whole), (State::Frozen, State::Frozen)));
}
#[test]
fn no_two_stuffs_sound_alike_under_a_sword() {
    let all = [Stuff::Flesh, Stuff::Bone, Stuff::Wood, Stuff::Stone, Stuff::Iron, Stuff::Ice].map(|on| (on, face(&play(Ev::Hit, Touch { on, by: Stuff::Iron, size: 0.4, force: 0.6, ..Touch::default() }, 0.4))));
    for (i, a) in all.iter().enumerate() { for b in &all[..i] {
        let apart = between(&a.1, &b.1);
        println!("{:?} and {:?}: {apart:.1} dB", a.0, b.0);
        assert!(apart > APART, "{:?} and {:?}: {apart:.1} dB", a.0, b.0);
    } }
}
