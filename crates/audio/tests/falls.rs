//! What comes down is heard as what it is, on what it falls on, and many at once stay a few; what bears too much says so louder
//! and louder. Measured, not listened to.

use gem_audio::{Audio, Cmd, Listener, Recorder, Scene, mixer::CEILING, touch::*, voice::HERE};
use gem_core::{Ev, Event, Input, View, World, tuning::DT};
use gem_matter::Stuff;

const SR: f32 = 48000.;
fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.step(&Input::default()); w.events.clear(); (w.player.x, w.player.y, w.player.face) = (4.5, 7.5, 0.); w }
fn rms(b: &[f32]) -> f32 { (b.iter().map(|x| x * x).sum::<f32>() / b.len().max(1) as f32).sqrt() }
fn play(ev: Ev, t: Touch, secs: f32) -> Vec<f32> {
    let mut a = Audio::new(SR, 4);
    a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
    a.render(&mut vec![0.; 9600]);
    a.apply(Cmd::Play { ev, n: t.pack(), at: HERE });
    let mut b = vec![0.; (secs * SR) as usize * 2];
    a.render(&mut b);
    b
}
/// The share of it that is quick movement, which is how high it is.
fn high(b: &[f32]) -> f32 { let l: Vec<f32> = b.iter().step_by(2).copied().collect(); l.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>() / l.iter().map(|x| x * x).sum::<f32>().max(1e-9) }

#[test]
fn a_piece_is_heard_as_what_it_is_and_where_it_falls() {
    let mut w = lab();
    let heard = |w: &World, s: Stuff, cells: u64| {
        let mut out = None;
        let e = Event { kind: Ev::PieceDown, x: w.player.x + 1., y: w.player.y, n: s as usize as f32 + 0.4, cells, ..Default::default() };
        Listener::default().frame(Some(w), View::default(), &[e], false, 1., 1., DT, |c| if let Cmd::Play { ev: Ev::PieceDown, n, .. } = c { out = Some(Touch::of(n)); });
        out.expect("heard at once")
    };
    let (a, b) = (heard(&w, Stuff::Wood, 60), heard(&w, Stuff::Stone, 4000));
    assert!(a.on == Stuff::Wood && b.on == Stuff::Stone && b.size > a.size + 0.3 && a.by == Stuff::Stone, "{a:?} {b:?}");
    w.lab_pour(Stuff::Water, w.player.x + 1., w.player.y);
    assert_eq!(heard(&w, Stuff::Wood, 60).by, Stuff::Water);
    // Big is low, and iron is not cloth.
    let of = |on, size| play(Ev::PieceDown, Touch { on, by: Stuff::Stone, size, force: 0.6, ..Touch::default() }, 1.);
    assert!(high(&of(Stuff::Stone, 0.95)) < high(&of(Stuff::Stone, 0.15)) * 0.3);
    assert!(rms(&of(Stuff::Stone, 0.95)) > rms(&of(Stuff::Stone, 0.15)) * 2.);
    assert!(high(&of(Stuff::Iron, 0.4)) > high(&of(Stuff::Cloth, 0.4)) * 2.);
}

/// A bomb between four pillars is as much as comes down at once: more than one pillar, and no wall of noise.
#[test]
fn many_pieces_are_a_few_sounds() {
    let fall = |n: usize| {
        let mut w = lab();
        for (x, y) in [(7.5, 6.5), (9.5, 6.5), (7.5, 8.5), (9.5, 8.5)].into_iter().take(n) { w.lab_pillar(x, y); }
        w.lab_bomb(8.5, 7.5);
        let (mut ears, mut rec, mut out) = (Listener::default(), Recorder::new(SR as u32, 5), vec![]);
        let (mut landed, mut played, mut busiest) = (0, vec![], 0);
        for i in 0..600 {
            w.player.lives = 9;
            w.step(&Input { aim: Some(0.), ..Default::default() });
            let events = std::mem::take(&mut w.events);
            landed += events.iter().filter(|e| e.kind == Ev::PieceDown).count();
            ears.frame(Some(&w), View::default(), &events, false, 1., 0., DT, |c| if let Cmd::Play { ev: Ev::PieceDown, .. } = c { played.push(i); });
            rec.frame(Some(&w), View::default(), &events, false, 1., 0., DT, &mut out);
        }
        for i in &played { busiest = busiest.max(played.iter().filter(|j| (*i..*i + 60).contains(*j)).count()); }
        assert!(out.iter().all(|x| x.is_finite() && x.abs() <= CEILING));
        let (_, pressed) = rec.meter();
        // The blast itself is not what is measured.
        (landed, played.len(), busiest, pressed, rms(&out[(1.2 * SR) as usize * 2..(5. * SR) as usize * 2]))
    };
    let (one, four) = (fall(1), fall(4));
    println!("landed, heard, most in a second, limiter blocks, loudness after the blast: one {one:?}, four {four:?}");
    assert!(four.0 > one.0 && four.1 > 5 && four.2 <= 24, "{four:?}");
    assert!(four.4 < one.4 * 4., "a wall of noise: {} against {}", four.4, one.4);
}

/// While it all comes down, a blow is still heard: pieces never take its voices.
#[test]
fn a_blow_gets_through_a_fall() {
    let with = |hit: bool| {
        let mut a = Audio::new(SR, 4);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
        a.render(&mut vec![0.; 9600]);
        let of = Touch { by: Stuff::Stone, size: 0.6, force: 0.8, mail: 1., ..Touch::default() };
        let mut out = vec![];
        for i in 0..24 {
            a.apply(Cmd::Play { ev: Ev::PieceDown, n: of.pack(), at: HERE });
            if hit && i == 16 { a.apply(Cmd::Play { ev: Ev::Hit, n: Touch { on: Stuff::Bone, by: Stuff::Iron, size: 0.4, force: 0.6, ..Touch::default() }.pack(), at: HERE }); }
            let mut b = vec![0.; 2880 * 2];
            a.render(&mut b);
            if (16..19).contains(&i) { out.extend(b); }
        }
        rms(&out)
    };
    let (alone, both) = (with(false), with(true));
    assert!(both > alone * 1.2, "{both} against {alone}");
}

#[test]
fn the_more_it_bears_the_more_it_says() {
    for on in [Stuff::Wood, Stuff::Iron, Stuff::Stone, Stuff::Gem, Stuff::Ice] {
        let all = [0.3, 0.6, 1.].map(|force| rms(&play(Ev::Groan, Touch { on, by: Stuff::Stone, force, ..Touch::default() }, 1.5)));
        assert!(all[1] > all[0] * 1.25 && all[2] > all[1] * 1.25, "{on:?}: {all:?}");
        // And at the last it gets louder until it goes, and lasts as long as there is.
        let secs = 1.5;
        let b = play(Ev::PillarGives, Touch { on, by: Stuff::Stone, size: 0.8, force: secs / GIVES, ..Touch::default() }, 3.);
        let part = |a: f32, z: f32| rms(&b[(a * SR) as usize * 2..(z * SR) as usize * 2]);
        assert!(part(0.9, 1.5) > part(0., 0.6) * 1.1 && part(2.4, 3.) < part(0.9, 1.5) * 0.2, "{on:?}: {} {} {}", part(0., 0.6), part(0.9, 1.5), part(2.4, 3.));
    }
}

/// The share of the time that it can be heard well, by fiftieths of a second.
fn filled(b: &[f32]) -> f32 { let all = b.chunks((SR * 0.02) as usize * 2); all.clone().filter(|x| rms(x) > 0.005).count() as f32 / all.len() as f32 }
#[test]
fn it_ticks_first_then_creaks_or_grinds_and_then_there_is_no_end_to_it() {
    for on in [Stuff::Wood, Stuff::Iron, Stuff::Stone, Stuff::Bone, Stuff::Ice] {
        let said = |force| (0..5).map(|i| filled(&play(Ev::Groan, Touch { on, by: Stuff::Stone, force: force + 0.004 * i as f32, ..Touch::default() }, 1.2))).sum::<f32>() / 5.;
        let all = [0.4, 0.7, 0.95].map(said);
        assert!(all[1] > all[0] * 1.5 && all[2] > all[1] * 1.15, "{on:?}: {all:?}");
    }
}
#[test]
fn a_roof_that_holds_is_not_taken_for_one_that_warns() {
    for on in [Stuff::Stone, Stuff::Wood, Stuff::Ice] {
        let holds = play(Ev::Holds, Touch { on, by: Stuff::Stone, size: 0.9, force: 0.5, ..Touch::default() }, 2.);
        let warns = play(Ev::Creak, Touch { on, by: Stuff::Stone, size: 0.9, force: 1.2 / GIVES, ..Touch::default() }, 2.);
        let part = |b: &[f32], a: f32, z: f32| rms(&b[(a * SR) as usize * 2..(z * SR) as usize * 2]);
        assert!(part(&holds, 0., 0.4) > part(&holds, 0.8, 1.2) * 4., "{on:?}: it says it once, and is quiet");
        assert!(part(&warns, 0.7, 1.2) > part(&warns, 0., 0.4), "{on:?}: the other gets louder");
        assert!(rms(&holds) > 0.004, "{on:?}: {}", rms(&holds));
    }
}

/// What is pushed along the floor grates on it, and is quiet when it lies.
#[test]
fn a_block_that_is_pushed_grates() {
    let mut w = lab();
    // Undermined, and not blown up: a bomb digs through the floor, and the blocks go down there.
    let pillar = w.lab_pillar(8.5, 7.5);
    w.lab_give(pillar);
    for _ in 0..800 { w.player.lives = 9; w.step(&Input::default()); w.events.clear(); }
    let k = w.lost.iter().position(|l| l.rests && l.shard.as_ref().is_some_and(|s| !s.rooted && s.of == Stuff::Stone)).expect("a block lies there");
    (w.player.x, w.player.y) = (w.lost[k].at.0 - 1.5, w.lost[k].at.1);
    let grates = |w: &World| { let (mut e, mut n) = (Listener::default(), 0); for _ in 0..60 { e.frame(Some(w), View::default(), &[], false, 1., 1., DT, |c| if let Cmd::Play { ev: Ev::PieceDown, n: t, .. } = c { assert_eq!(Touch::of(t).state, State::Dragged); n += 1; }); } n };
    assert_eq!(grates(&w), 0);
    (w.lost[k].rests, w.lost[k].v) = (false, gem_matter::V(1., 0., 0.));
    assert!((3..=5).contains(&grates(&w)));
}

/// What comes apart is heard as its own stuff, longer the more there is of it, and over nothing the hollow answers.
#[test]
fn it_comes_apart_as_what_it_is() {
    let of = |on, size, state| play(Ev::ComesApart, Touch { on, size, state, force: 0.35 + 0.65 * size, ..Touch::default() }, 3.);
    let all = [Stuff::Ice, Stuff::Bone, Stuff::Wood, Stuff::Stone].map(|s| (s, of(s, 0.6, State::Whole)));
    for (s, b) in &all { assert!(rms(b) > 0.003 && b.iter().all(|x| x.abs() < CEILING), "{s:?}: {}", rms(b)); }
    assert!(high(&all[0].1) > high(&all[2].1) * 2. && high(&all[1].1) > high(&all[2].1), "ice is higher than bone, and bone than wood");
    let late = |b: &[f32]| rms(&b[SR as usize * 2..]);
    assert!(late(&of(Stuff::Wood, 0.95, State::Whole)) > late(&of(Stuff::Wood, 0.2, State::Whole)) * 2.);
    assert!(rms(&of(Stuff::Wood, 0.9, State::Hollow)) > rms(&of(Stuff::Wood, 0.9, State::Whole)) * 1.15);
    // Nor does the biggest of them take more than its share.
    for on in Stuff::ALL { for state in [State::Whole, State::Hollow] {
        let mut a = Audio::new(SR, 4);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
        a.render(&mut vec![0.; 9600]);
        let t = Touch { on, state, size: 1., force: 1., ..Touch::default() };
        for ev in [Ev::PieceDown, Ev::ComesApart] { a.apply(Cmd::Play { ev, n: t.pack(), at: HERE }); }
        let mut most = 0;
        for _ in 0..200 { a.render(&mut vec![0.; 960]); most = most.max(a.sounding().0); }
        assert!((1..=20).contains(&most), "{on:?} {state:?}: {most}");
    } }
}
/// A pillar that is blown up sends word of each piece that breaks, and few of them are told apart.
#[test]
fn what_breaks_in_the_world_is_heard() {
    let mut w = lab();
    w.lab_pillar(7.5, 7.5);
    w.lab_bomb(8.5, 7.5);
    let (mut ears, mut broke, mut played) = (Listener::default(), 0, vec![]);
    for _ in 0..600 {
        w.player.lives = 9;
        w.step(&Input::default());
        let events = std::mem::take(&mut w.events);
        broke += events.iter().filter(|e| e.kind == Ev::ComesApart).count();
        ears.frame(Some(&w), View::default(), &events, false, 1., 0., DT, |c| if let Cmd::Play { ev: Ev::ComesApart, n, .. } = c { played.push(Touch::of(n)); });
    }
    assert!(broke > 0 && !played.is_empty() && played.len() <= broke, "{broke} broke, {} heard", played.len());
    assert!(played.iter().any(|t| t.on == Stuff::Stone), "{played:?}");
}

/// Blocks as big as a man are still told apart, and on a speaker that has nothing under 200 Hz each is still there.
#[test]
fn big_blocks_are_told_apart_on_a_small_speaker() {
    let of = |on| {
        let b = play(Ev::PieceDown, Touch { on, by: Stuff::Stone, size: 0.95, force: 0.6, ..Touch::default() }, 1.);
        // Every five hertz, over the first fifth of a second, and that in sixths of an octave from 60 Hz.
        let x: Vec<f32> = b.iter().step_by(2).take(9600).copied().collect();
        let at = |f: f32| { let (mut re, mut im) = (0f32, 0f32); for (i, v) in x.iter().enumerate() { let (s, c) = (i as f32 * f / SR * std::f32::consts::TAU).sin_cos(); (re, im) = (re + v * c, im + v * s); } re * re + im * im };
        let mut bands = [0f32; 36];
        for i in 12..700 { let f = 5. * i as f32; bands[(((f / 60.).log2() * 6.) as usize).min(35)] += at(f); }
        let sum = |v: &[f32]| v.iter().sum::<f32>();
        (sum(&bands[11..]) / sum(&bands), bands[11..].iter().map(|e| (e / sum(&bands[11..])).sqrt()).collect::<Vec<_>>())
    };
    let all = [Stuff::Stone, Stuff::Wood, Stuff::Bone, Stuff::Iron].map(|s| (s, of(s)));
    for (s, a) in &all { assert!(a.0 > 0.25, "{s:?}: {} of it above 200 Hz", a.0); }
    for (i, (s, a)) in all.iter().enumerate() { for (r, b) in &all[i + 1..] {
        let like: f32 = a.1.iter().zip(&b.1).map(|(p, q)| p * q).sum();
        println!("{s:?} {r:?} {like:.2}");
        assert!(like < 0.9, "{s:?} and {r:?} are {like} alike");
    } }
}
