//! What a touch sounds like comes from the world and not from a list: the same foot on other ground, the same creature with
//! fewer plates, the same barrel with less left of it.

use gem_audio::{Audio, Cmd, Listener, Scene, held::Hum, scene::{Ears, listen}, touch::*, voice::HERE};
use gem_core::map::{MobKind, ThingKind};
use gem_core::{Ev, Event, View, World, tuning::DT};
use gem_matter::{Figure, Stuff};

/// What the ears make of one event.
fn heard(w: &World, e: Event) -> Touch {
    let mut out = None;
    Listener::default().frame(Some(w), View::default(), &[e], false, 1., 1., DT, |c| if let Cmd::Play { ev, n, .. } = c && ev == e.kind { out = Some(Touch::of(n)); });
    out.expect("something was heard")
}
fn sound(ev: Ev, t: Touch) -> Vec<f32> {
    let mut a = Audio::new(48000., 4);
    a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
    let mut b = vec![0.; 9600];
    a.render(&mut b);
    a.apply(Cmd::Play { ev, n: t.pack(), at: HERE });
    let mut b = vec![0.; 48000];
    a.render(&mut b);
    b
}
/// Roughly how high it is: how often it crosses nothing, by the loudness of where it does.
fn bright(b: &[f32]) -> f32 { let l: Vec<f32> = b.iter().step_by(2).copied().collect(); l.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>() / l.iter().map(|x| x * x).sum::<f32>().max(1e-9) }

#[test]
fn the_takeoff_uses_the_ground_and_makes_an_audible_sound() {
    let mut w = World::lab(7);
    w.step(&gem_core::Input { jump: true, ..Default::default() });
    let jump = *w.events.iter().find(|e| e.kind == Ev::Jump).expect("a takeoff");
    let touch = heard(&w, jump);
    assert!(touch.force >= 0.35);
    let wave = sound(Ev::Jump, touch);
    assert!(wave[..9600].iter().any(|sample| sample.abs() > 0.005), "takeoff is silent");
}

#[test]
fn a_step_is_the_ground_it_falls_on() {
    let mut w = World::lab(5);
    let e = Event { kind: Ev::Step, x: w.player.x, y: w.player.y, ..Default::default() };
    assert_eq!((heard(&w, e).on, heard(&w, e).state), (Stuff::Stone, State::Whole));
    w.lab_pour(Stuff::Oil, w.player.x, w.player.y);
    assert_eq!(heard(&w, e).on, Stuff::Oil);
    assert!(heard(&w, Event { n: 1., ..e }).force > heard(&w, e).force);
}

#[test]
fn plates_are_heard_until_they_are_off() {
    let mut w = World::lab(5);
    w.mobs.clear();
    let (x, y) = (w.player.x + 1., w.player.y);
    let id = w.lab_guard(x, y, true);
    let e = Event { kind: Ev::Tread, x, y, n: 1., cells: id as u64, ..Default::default() };
    let clad = heard(&w, e);
    w.mobs[0].clad = false;
    let bare = heard(&w, e);
    assert!(clad.mail == 1. && bare.mail == 0. && Touch { mail: 0., ..clad }.on == bare.on, "{clad:?} {bare:?}");
    assert!(bright(&sound(Ev::Tread, clad)) > bright(&sound(Ev::Tread, bare)) * 1.2);
    // On what is left of a leg it comes down harder, and on none at all it drags.
    assert!(heard(&w, Event { n: 0.1, ..e }).force > bare.force);
    assert_eq!(heard(&w, Event { n: -1., ..e }).state, State::Dragged);
    w.mobs.clear();
    let rat = w.lab_beast(MobKind::Rat, x, y);
    assert!(heard(&w, Event { cells: rat as u64, ..e }).size < bare.size);
}

#[test]
fn a_blow_says_what_was_hit_and_how_whole_it_is() {
    let w = World::lab(5);
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Barrel).expect("a barrel in the lab");
    let of = |f: Figure| heard(&w, Event { kind: Ev::Chip, x: t.x, y: t.y, n: f as usize as f32, cells: 40, ..Default::default() });
    assert_eq!((of(Figure::Barrel).on, of(Figure::Barrel).state), (Stuff::Wood, State::Hollow));
    assert_eq!((of(Figure::Pillar).on, of(Figure::Pillar).state), (Stuff::Stone, State::Whole));
    assert_eq!(of(Figure::Grate).on, Stuff::Iron);
}

#[test]
fn nothing_goes_on_foot_unheard() {
    for kind in [MobKind::Warden, MobKind::Bonehand, MobKind::Cutpurse, MobKind::Keeper, MobKind::Rat, MobKind::Louse, MobKind::Stoat] {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_beast(kind, w.player.x + 1.5, w.player.y);
        w.mobs[0].moving = true;
        // Either each step is an event of its own, or how it goes is one sound that lasts: claws too quick to count, plates.
        let mut ears = Ears::default();
        let held = (0..13).map(|_| listen(&w, View::default(), &mut ears, DT)).last().unwrap().held;
        let goes_on = [Hum::Claws, Hum::Keeper].iter().any(|h| held[*h as usize].gain > 0.);
        assert!(w.mobs[0].legged() != goes_on, "{kind:?}: {goes_on}");
    }
}

/// The Warden's knocks are for the other end of the floor, and there they can still be counted.
#[test]
fn the_wardens_count_is_heard_all_over_the_floor() {
    let mut faintest = f32::MAX;
    for seed in 1..=6 {
        let w = World::new(seed, gem_core::Delver::ALL[0]);
        for r in &w.floor.rooms {
            let e = Event { kind: Ev::Knock, x: r.x as f32 + r.w as f32 / 2., y: r.y as f32 + r.h as f32 / 2., n: 1., cells: 3, mob: Some(MobKind::Warden), ..Default::default() };
            let mut gain = 0.;
            Listener::default().frame(Some(&w), View::default(), &[e], false, 1., 1., DT, |c| if let Cmd::Play { ev: Ev::Knock, at, .. } = c { gain = at.gain; });
            faintest = faintest.min(gain);
        }
    }
    assert!(faintest > 0.012, "somewhere there is only {faintest} of it");
    // Three of them, a long way off and through stone.
    let t = Touch { on: Stuff::Iron, by: Stuff::Iron, state: State::Hollow, size: 0.75, force: 0.7, mail: 0. };
    let mut a = Audio::new(48000., 4);
    a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
    a.render(&mut vec![0.; 9600]);
    let slot = (gem_core::tuning::knocks::APART * 100.) as usize;
    let mut loud = vec![];
    for i in 0..slot * 3 {
        if i % slot == 0 { a.apply(Cmd::Play { ev: Ev::Knock, n: t.pack(), at: gem_audio::voice::Place { gain: 0.1, cut: 400., wet: 0.5, ..HERE } }); }
        let mut b = vec![0.; 960];
        a.render(&mut b);
        loud.push((b.iter().map(|x| x * x).sum::<f32>() / 960.).sqrt());
    }
    for k in loud.chunks(slot) {
        let (first, last) = (k[..8].iter().fold(0f32, |a, b| a.max(*b)), k[slot - 6..].iter().fold(0f32, |a, b| a.max(*b)));
        assert!(first > last * 2.5, "each stands by itself: {first} and then {last}");
    }
}

/// Whatever plays under a voice is told how near the voice is, from the first syllable until a little after the last.
#[test]
fn what_is_said_is_known_to_all_that_plays_under_it() {
    let w = World::lab(5);
    let mut ears = Listener::default();
    let mut hears = |far: f32, says: bool, seconds: f32| {
        let e = [Event { kind: Ev::Speaks, x: w.player.x + far, y: w.player.y, n: 45., ..Default::default() }];
        let mut speech = 0.;
        ears.frame(Some(&w), View::default(), if says { &e } else { &[] }, false, 1., 1., seconds, |c| if let Cmd::Scene(s) = c { speech = s.speech; });
        speech
    };
    assert_eq!(hears(1., false, DT), 0.);
    let near = hears(1., true, DT);
    assert!(near > 0.7 && hears(1., false, 0.3) == near, "{near}");
    assert!((0.1..near * 0.9).contains(&hears(1., false, 0.3)));
    assert_eq!(hears(1., false, 0.5), 0.);
    assert!(hears(4., true, DT) < near);
}

#[test]
fn the_kick_hears_its_surface_and_only_thumps_on_contact() {
    use gem_core::blow::Met;
    let w = World::lab(5);
    let mut e = Event { kind: Ev::Kick, x: w.player.x, y: w.player.y, ..Default::default() };
    let mut impact = false;
    Listener::default().frame(Some(&w), View::default(), &[e], false, 1., 0., DT, |c| {
        impact |= matches!(c, Cmd::Play { ev: Ev::Kick, .. });
    });
    assert!(!impact, "a miss has no material impact");
    let wind = sound(Ev::KickWindup, Touch::default());
    assert!(wind.iter().any(|s| s.abs() > 0.01), "the windup reaches the mixer");

    let pack = |on| Met { on, by: Stuff::Cloth, force: 0.8 }.pack();
    e.cells = pack(Stuff::Bone);
    let bone = heard(&w, e);
    e.cells = pack(Stuff::Iron);
    e.n = 0.6;
    let iron = heard(&w, e);
    assert_eq!((bone.on, iron.on, iron.by), (Stuff::Bone, Stuff::Iron, Stuff::Cloth));
    assert!(iron.size > bone.size);
    let (b, i) = (sound(Ev::Kick, bone), sound(Ev::Kick, iron));
    let peak = |a: &[f32]| a.iter().map(|x| x.abs()).fold(0., f32::max);
    assert!(peak(&b) > 0.03 && peak(&i) > 0.03);
    assert!((bright(&i) - bright(&b)).abs() > 0.0001);
}

/// A crate is struck, and then broken. What is told of every stroke, with the piece it met.
fn chopped() -> Vec<(Ev, Option<gem_audio::rings::Form>)> {
    let (mut w, mut ears, mut all) = (World::lab(5), Listener::default(), vec![]);
    w.mobs.clear();
    (w.player.x, w.player.y) = (6.5, 7.5);
    let id = w.lab_rest(ThingKind::Crate, 7.4, 7.5);
    for i in 0..500 {
        if i == 300 { w.lab_break(id); }
        w.player.lives = 9;
        w.step(&gem_core::Input { aim: Some(0.), attack: i % 45 == 20, ..Default::default() });
        let events = std::mem::take(&mut w.events);
        let mut form = None;
        ears.frame(Some(&w), View::default(), &events, false, 1., 0., DT, |c| match c { Cmd::Form(f) => form = Some(f), Cmd::Play { ev, .. } => all.push((ev, form.take())), _ => {} });
    }
    all
}
#[test]
fn every_stroke_on_a_crate_rings_as_the_board_it_met() {
    let all = chopped();
    let chips: Vec<_> = all.iter().filter(|a| a.0 == Ev::Chip).map(|a| a.1.expect("somebody saw which board")).collect();
    assert!(chips.len() >= 2 && chips.iter().all(|f| f.of.iter().any(|o| o.0 == Stuff::Wood && o.1 > 0.)), "{chips:?}");
    assert!(chips.windows(2).any(|c| (c[0].f / c[1].f - 1.).abs() > 0.02 || c[0].parts != c[1].parts), "what is gone of it is heard: {chips:?}");
    let broke: Vec<_> = all.iter().filter(|a| matches!(a.0, Ev::ComesApart | Ev::PieceDown)).collect();
    assert!(!broke.is_empty() && broke.iter().filter(|a| a.1.is_some()).count() * 2 > broke.len(), "and its pieces as themselves: {:?}", all);
}
#[test]
fn a_short_piece_sounds_higher_than_a_long_one_of_the_same() {
    use gem_core::bulk::Bulk;
    let of = |on: Stuff, long: f32| {
        let mut a = Audio::new(48000., 4);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
        a.render(&mut vec![0.; 9600]);
        a.apply(Cmd::Form(gem_audio::rings::form(&Bulk { at: 0.08, ..Bulk::block(on, [long, 0.17, 0.085]) })));
        a.apply(Cmd::Play { ev: Ev::PieceDown, n: Touch { on, by: Stuff::Stone, size: 0.4, force: 0.6, ..Touch::default() }.pack(), at: HERE });
        let mut b = vec![0.; 48000];
        a.render(&mut b);
        assert!(b.iter().any(|x| x.abs() > 0.01), "{on:?} {long} is silent");
        bright(&b)
    };
    for s in [Stuff::Iron, Stuff::Gold, Stuff::Bone] { let (short, long) = (of(s, 0.35), of(s, 1.3)); assert!(short > long * 1.3, "{s:?}: {short} and {long}"); }
}
