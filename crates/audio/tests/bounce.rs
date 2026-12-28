//! What comes back of a sound, and from where: by the faces round the place it was made in, whoever built them.

use gem_audio::babble::Words;
use gem_audio::mixer::CEILING;
use gem_audio::speech::Speech;
use gem_audio::taps::{TAPS, Tap};
use gem_audio::throat::Throat;
use gem_audio::voice::{HERE, Place};
use gem_audio::{Audio, Cmd, Ears, Listener, Recorder, Scene, listen};
use gem_core::map::{Floor, OPAQUE, SOLID, ThingKind, Tile};
use gem_core::{Delver, Ev, Event, View, World, tuning::DT};
use gem_matter::Stuff;

const SR: f32 = 48000.;
/// The lab's floor of stone with only those tiles of it open, and nobody and nothing on it.
fn dug(open: impl Fn(i32, i32) -> bool) -> World {
    let mut f = Floor::lab(5);
    f.things.clear();
    for y in 0..f.h { for x in 0..f.w { let i = (y * f.w + x) as usize; if f.tiles[i].open() && !open(x, y) { (f.tiles[i], f.flags[i], f.room_at[i]) = (Tile::Wall, SOLID | OPAQUE, -1); } } }
    let mut w = World::lab_on(f);
    w.mobs.clear();
    w
}
fn stand(w: &mut World, x: f32, y: f32) { (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y); }
fn ears(w: &World, yaw: f32) -> (Ears, Scene) { let mut e = Ears::default(); let s = listen(w, View { yaw, pitch: 0. }, &mut e, DT); (e, s) }
fn thrown(w: &World, x: f32, y: f32) -> [Tap; TAPS] { ears(w, 0.).0.echoes(&w.floor, x, y).expect("it has a way here") }
/// The first echo of all that there are.
fn first(t: &[Tap; TAPS]) -> f32 { t.iter().filter(|t| t.gain > 0.).map(|t| t.late).fold(f32::MAX, f32::min) }

#[test]
fn a_wall_nearby_answers_sooner_than_one_far_off() {
    let mut w = dug(|_, _| true);
    // Four walls only: the roof is as high everywhere.
    let wall = |w: &World, x: f32| thrown(w, x, 7.)[2];
    stand(&mut w, 3., 7.);
    let near = wall(&w, 3.);
    stand(&mut w, 9., 7.);
    let far = wall(&w, 9.);
    assert!(near.gain > far.gain * 2. && near.late * 4. < far.late && far.gain > 0., "{near:?} {far:?}");
    // There and back over a tile of 1.2 metres, and over seven.
    assert!((near.late - 2.4 / 343.).abs() < 1e-3 && (far.late - 16.8 / 343.).abs() < 1e-3, "{near:?} {far:?}");
    // It is the place of the noise that counts, not only that of the ears.
    assert!(wall(&w, 3.).late < far.late * 0.2);
}

#[test]
fn an_echo_comes_from_the_side_its_wall_is_on() {
    let mut w = dug(|_, _| true);
    stand(&mut w, 9., 3.);
    // Whoever looks east has the north on the left and the south on the right.
    let t = thrown(&w, 9., 3.);
    assert!(t[3].pan < -0.7 && t[1].pan > 0.7 && t[3].late < t[1].late, "{t:?}");
}

#[test]
fn a_passage_answers_sooner_and_oftener_than_a_hall() {
    let (mut hall, mut pass) = (dug(|_, _| true), dug(|_, y| y == 7));
    for w in [&mut hall, &mut pass] { stand(w, 4.5, 7.5); }
    let (h, p) = (thrown(&hall, 10.5, 7.5), thrown(&pass, 10.5, 7.5));
    let soon = |t: &[Tap; TAPS]| t.iter().filter(|t| t.gain > 0. && t.late < 0.005).map(|t| t.gain * t.gain).sum::<f32>();
    assert!(first(&p) < first(&h) && soon(&p) > soon(&h) * 1.5, "hall {h:?}, passage {p:?}");
}

#[test]
fn what_a_wall_is_made_of_is_in_its_echo() {
    // Nothing is asked but what the stuffs swallow, so the same wall can be lined with any of them by whoever builds.
    let of = |b| { let mut f = Floor::lab(5); f.things.clear(); f.rooms[0].biome = b; let mut w = World::lab_on(f); w.mobs.clear(); stand(&mut w, 3., 7.); let i = w.floor.idx(3., 7.); (w.floor.faced(i), thrown(&w, 3., 7.)[2]) };
    let mut all: Vec<(Stuff, Tap)> = [gem_core::map::Biome::Timber, gem_core::map::Biome::Stone, gem_core::map::Biome::Moss].map(of).to_vec();
    all.sort_by(|a, b| a.0.swallows()[1].total_cmp(&b.0.swallows()[1]));
    let (hard, soft) = (all[0], all[all.len() - 1]);
    assert!(hard.0.swallows()[1] < soft.0.swallows()[1] && hard.1.gain > soft.1.gain, "{all:?}");
}

#[test]
fn a_stone_room_rings_longer_than_one_hung_with_cloth() {
    let mut w = dug(|_, _| true);
    stand(&mut w, 9., 7.);
    let bare = ears(&w, 0.).1.room;
    let mut hung = w.clone();
    // A banner to every tile of wall, all the way round.
    for x in 2..17 { for y in [2.02, 11.98] { hung.floor.add_thing(ThingKind::Banner, x as f32 + 0.5, y, 0); } }
    for y in 2..12 { for x in [2.02, 16.98] { hung.floor.add_thing(ThingKind::Banner, x, y as f32 + 0.5, 0); } }
    let hung = ears(&hung, 0.).1.room;
    assert!(hung.t60 < bare.t60 * 0.7 && hung.damp < bare.damp && hung.wet < bare.wet, "bare {bare:?}, hung with cloth {hung:?}");
    // What grows on the floor does the same.
    for y in 0..40 { for x in 0..60 { w.lab_pour(Stuff::Creeper, 2.125 + x as f32 * 0.25, 2.125 + y as f32 * 0.25); } }
    let moss = ears(&w, 0.).1.room;
    assert!(moss.t60 < bare.t60 * 0.7 && moss.damp < bare.damp, "bare {bare:?}, grown over {moss:?}");
}

/// Two arms of a passage that meet in a corner at (14, 3): one goes west from it, the other south.
fn bent() -> World { let mut w = dug(|x, y| y == 3 && x <= 14 || x == 14 && y >= 3); stand(&mut w, 5.5, 3.5); w }
#[test]
fn a_sound_behind_a_corner_comes_from_the_opening() {
    let w = bent();
    // Face to the south: the corner is on the left hand, and so is what is round it, though it lies more ahead than that.
    let (e, _) = ears(&w, std::f32::consts::FRAC_PI_2);
    let (at, there) = (e.hear(&w.floor, 14.5, 10.5, 9.), e.hear(&w.floor, 14.5, 3.5, 9.));
    assert!(at.pan < -0.8 && (at.pan - there.pan).abs() < 0.12, "round the corner {at:?}, from it {there:?}");
    assert!(at.gain < there.gain && at.cut < there.cut && at.late > there.late + 0.015, "{at:?} {there:?}");
    // And its echoes are off the walls on this side of the corner: the far end of the passage lies behind whoever made it.
    let t = e.echoes(&w.floor, 14.5, 10.5).expect("there is a way");
    assert!(t.iter().filter(|t| t.gain > 0.05).count() >= 3 && t.iter().all(|t| t.gain < 1. && t.late < 0.2), "{t:?}");
}

#[test]
fn under_the_open_sky_nothing_answers() {
    let mut w = World::lab_land(7);
    let f = &mut w.floor;
    // A meadow, forty tiles each way.
    for i in 0..f.tiles.len() { (f.tiles[i], f.flags[i], f.door_at[i], f.ground[i], f.ceil[i], f.room_at[i]) = (Tile::Floor, 0, -1, 0., gem_core::land::SKY, 0); }
    f.things.clear();
    let (x, y) = (f.w as f32 / 2., f.h as f32 / 2.);
    stand(&mut w, x, y);
    let (e, s) = ears(&w, 0.);
    assert!(s.room.wet < 0.01, "{:?}", s.room);
    let t = e.echoes(&w.floor, x + 3., y).expect("it is in sight");
    assert!(t.iter().all(|t| t.gain == 0.), "{t:?}");
}

#[test]
fn a_wall_that_is_gone_gives_nothing_back() {
    let shut = |x: i32, _| x != 8;
    let mut w = dug(shut);
    stand(&mut w, 5.5, 7.5);
    let was = thrown(&w, 5.5, 7.5)[0];
    // Three tiles of it are out, and behind them is as much again of the hall.
    for y in 6..9 { let i = (y * w.floor.w + 8) as usize; (w.floor.tiles[i], w.floor.flags[i], w.floor.room_at[i]) = (Tile::Floor, 0, 0); }
    let now = thrown(&w, 5.5, 7.5)[0];
    assert!(was.gain > 0. && now.late > was.late * 3. && now.gain < was.gain * 0.5, "{was:?} {now:?}");
}

/// The sharpest corner in a stretch of sound: a click has one, and what is said has not.
fn sharpest(b: &[f32]) -> f32 { (4..b.len()).fold(0f32, |a, i| a.max((b[i] - 2. * b[i - 2] + b[i - 4]).abs())) }
fn talk(x: f32, y: f32, elapsed: f32) -> Speech { Speech { words: Words::new("Mind the step there, it goes down farther than it looks."), throat: Throat::MAN, within: f32::MAX, starts: 1., elapsed: f64::from(elapsed), x, y, over_menu: false } }

#[test]
fn walking_past_a_doorway_makes_no_jump() {
    // A passage along the north, a room south of it, and a gap of one tile between them. Whoever talks stands well inside.
    let plan = |x: i32, y: i32| y == 3 || y >= 5 || x == 9 && y == 4;
    let take = |from: f32, to: f32| {
        let mut w = dug(plan);
        let (mut rec, mut out) = (Recorder::new(SR as u32, 5), vec![]);
        for i in 0..240 {
            let x = from + (to - from) * i as f32 / 240.;
            stand(&mut w, x, 3.5);
            rec.speech(Some(talk(9.5, 9.5, i as f32 * DT)));
            rec.frame(Some(&w), View::default(), &[], false, 1., 0., DT, &mut out);
        }
        out
    };
    // The gap itself is in the way of nothing, so who stands before it hears all there is to hear.
    let (walk, before) = (take(4.5, 14.5), take(9.5, 9.5));
    assert!(walk.iter().all(|x| x.is_finite() && x.abs() <= CEILING));
    let (a, b) = (sharpest(&walk), sharpest(&before));
    assert!(b > 0. && a < b * 1.1, "walking {a}, before the gap {b}");
}
#[test]
fn a_voice_that_is_suddenly_elsewhere_goes_over_without_a_click() {
    let near = Place { gain: 0.9, pan: -0.9, cut: 14000., wet: 0.2, late: 0. };
    let there = Place { gain: 0.25, pan: 0.9, cut: 1500., wet: 0.6, late: 0.02 };
    let wall = |late: f32, pan: f32| { let mut t = [Tap::default(); TAPS]; t[0] = Tap { late, gain: 0.8, pan, cut: 6000. }; t };
    let take = |swaps: bool| {
        let (mut a, mut out) = (Audio::new(SR, 3), vec![]);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
        for i in 0..200 {
            let other = swaps && i / 12 % 2 == 1;
            a.apply(Cmd::Near(if other { wall(0.09, -0.8) } else { wall(0.01, 0.8) }));
            a.apply(Cmd::Speech(Some((talk(0., 0., i as f32 * DT), if other { there } else { near }))));
            let mut b = vec![0.; 1600];
            a.render(&mut b);
            out.extend(b);
        }
        out
    };
    let (still, swaps) = (sharpest(&take(false)), sharpest(&take(true)));
    assert!(still > 0. && swaps < still * 1.1, "to and fro {swaps}, in one place {still}");
}

/// The same blow with and without a wall: with it there is more, and it is over at last.
#[test]
fn an_echo_is_heard_and_is_over() {
    let take = |near: Option<[Tap; TAPS]>| {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., room: gem_audio::scene::Room { wet: 0., ..Default::default() }, taps: Default::default(), ..Scene::empty() }));
        let mut b = vec![0.; SR as usize];
        a.render(&mut b);
        if let Some(n) = near { a.apply(Cmd::Near(n)); }
        a.apply(Cmd::Play { ev: Ev::Clang, n: 1., at: Place { pan: -0.9, ..HERE } });
        a.render(&mut b);
        for _ in 0..12 { let mut b = vec![0.; SR as usize]; a.render(&mut b); }
        assert_eq!(a.nooks(), 0, "a line that never ends");
        b
    };
    let mut t = [Tap::default(); TAPS];
    t[0] = Tap { late: 0.1, gain: 0.9, pan: 0.9, cut: 9000. };
    let (dry, wet) = (take(None), take(Some(t)));
    let gone = |b: &[f32], s: f32| b[(s * SR) as usize * 2 + 1..].iter().step_by(2).zip(dry[(s * SR) as usize * 2 + 1..].iter().step_by(2)).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
    // Nothing of it comes before its time, and then it does.
    let before: f32 = wet[..(0.099 * SR) as usize * 2].iter().zip(&dry).map(|(a, b)| (a - b).powi(2)).sum();
    assert!(gone(&wet, 0.1) > 1e-3 && before < gone(&wet, 0.1) * 1e-3, "before {before}, after {}", gone(&wet, 0.1));
}

/// Those who cry share a line, and each is sent to the room as strongly as their own place asks. What comes back of two is no more than of
/// the one and the other.
#[test]
fn a_cry_far_off_does_not_swell_the_echo_of_one_nearby() {
    let wall = { let mut t = [Tap::default(); TAPS]; t[0] = Tap { late: 0.03, gain: 0.9, pan: 0.5, cut: 9000. }; t };
    let near = Place { wet: 0.6, ..HERE };
    let far = Place { gain: 0.03, wet: 0.02, ..HERE };
    let take = |cries: &[(usize, Place)], walls: bool| {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., room: gem_audio::scene::Room { wet: 0., ..Default::default() }, taps: Default::default(), ..Scene::empty() }));
        let mut out = vec![];
        for i in 0..40 {
            for (_, at) in cries.iter().filter(|c| c.0 == i) { if walls { a.apply(Cmd::Near(wall)); } a.apply(Cmd::Play { ev: Ev::ToadCroak, n: 1., at: *at }); }
            let mut b = vec![0.; 1600];
            a.render(&mut b);
            out.extend(b);
        }
        out
    };
    // What the walls alone give back: with them, less without them.
    let back = |cries: &[(usize, Place)]| take(cries, true).iter().zip(take(cries, false)).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
    let (one, other, both) = (back(&[(10, near)]), back(&[(12, far)]), back(&[(10, near), (12, far)]));
    assert!(one > 0. && both < (one + other) * 1.2, "one {one}, the other {other}, both {both}");
}

/// A step is a contact, and that has a line of its own.
#[test]
fn a_step_comes_back_from_the_wall_beside_it() {
    let take = |x: f32| {
        let mut w = dug(|_, _| true);
        stand(&mut w, x, 7.);
        let step = Event { kind: Ev::Step, x, y: 7., n: 0., ..Default::default() };
        let (mut a, mut lis, mut busy) = (Audio::new(SR, 3), Listener::default(), 0);
        for i in 0..30 {
            lis.frame(Some(&w), View::default(), if i == 5 { std::slice::from_ref(&step) } else { &[] }, false, 1., 0., DT, |c| a.apply(c));
            a.render(&mut vec![0.; 1600]);
            busy = busy.max(a.nooks());
        }
        busy
    };
    assert!(take(2.6) > 0 && take(9.) > 0);
}

#[test]
fn it_stays_finite_and_bounded() {
    for seed in gem_asked::among(1..13) {
        let w = World::new(seed, Delver::Vagrant);
        let (e, _) = ears(&w, seed as f32);
        for i in 0..w.floor.tiles.len() {
            let (x, y) = ((i as i32 % w.floor.w) as f32 + 0.31, (i as i32 / w.floor.w) as f32 + 0.77);
            let Some(t) = e.echoes(&w.floor, x, y) else { continue };
            assert!(t.iter().all(|t| (0. ..1.).contains(&t.late) && (0. ..=1.).contains(&t.gain) && t.pan.abs() <= 1. && t.cut.is_finite()), "seed {seed} at {x} {y}: {t:?}");
        }
    }
    // Every line full, and what no floor would ever say.
    for bad in [f32::NAN, f32::INFINITY, -3., 1e9] {
        let mut a = Audio::new(SR, 9);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
        for i in 0..120 {
            a.apply(Cmd::Near([Tap { late: if i % 2 == 0 { bad } else { i as f32 * 0.002 }, gain: if i % 3 == 0 { bad } else { 1. }, pan: bad, cut: 9000. }; TAPS]));
            a.apply(Cmd::Play { ev: Ev::Boom, n: 1., at: HERE });
            let mut b = vec![0.; 3200];
            a.render(&mut b);
            assert!(b.iter().all(|x| x.is_finite() && x.abs() <= CEILING));
        }
    }
}

#[test]
fn only_so_many_are_worked_out_in_a_frame() {
    let mut w = dug(|_, _| true);
    stand(&mut w, 9., 7.);
    let all: Vec<Event> = gem_audio::patches::every().enumerate().map(|(i, kind)| Event { kind, x: 4. + (i % 10) as f32, y: 4. + (i % 6) as f32, n: 1., ..Default::default() }).collect();
    let (mut near, mut plays) = (0, 0);
    Listener::default().frame(Some(&w), View::default(), &all, false, 1., 0., DT, |c| match c { Cmd::Near(_) => near += 1, Cmd::Play { .. } => plays += 1, _ => {} });
    assert!(plays > 20 && (1..=6).contains(&near), "{near} of {plays}");
}
