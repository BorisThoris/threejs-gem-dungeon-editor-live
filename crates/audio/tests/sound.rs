//! What must hold whatever the patches come to sound like.

use gem_audio::held::{ALL, HUMS, Hum, Level, OFF};
use gem_audio::scene::room;
use gem_audio::score::{Cue, Piece};
use gem_audio::voice::HERE;
use gem_audio::{Audio, Cmd, Ears, Listener, Recorder, Scene, listen, mixer::CEILING, patches};
use gem_core::bot::Bot;
use gem_core::map::{ThingKind, Tile};
use gem_core::{Delver, Ev, Event, Phase, View, World, nav, tuning::DT};

const SR: f32 = 48000.;
fn scene() -> Scene { Scene { live: true, music: 0., room: room(1, 80.), ..Scene::empty() } }
fn hear(a: &mut Audio, s: f32) -> Vec<f32> { let mut b = vec![0.; (s * SR) as usize * 2]; a.render(&mut b); b }
fn peak(b: &[f32]) -> f32 { b.iter().fold(0., |a, x| a.max(x.abs())) }
fn rms(b: &[f32]) -> f32 { (b.iter().map(|x| x * x).sum::<f32>() / b.len() as f32).sqrt() }
/// Finite, and under the ceiling.
fn sound(b: &[f32]) { assert!(b.iter().all(|x| x.is_finite() && x.abs() <= CEILING), "NaN or over the ceiling"); }

#[test]
fn every_event_is_heard_and_then_over() {
    // A weapon that is laid down is heard as the loose thing that it then is.
    let once = patches::every().filter(|e| *e != Ev::WeaponLay).map(|e| (e, 1.));
    for (ev, n) in once.chain((0..6).map(|v| (Ev::Worked, v as f32))) {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(Scene { alarm: 3., ..scene() }));
        hear(&mut a, 0.5);
        a.apply(Cmd::Play { ev, n, at: HERE });
        let b = hear(&mut a, 2.);
        sound(&b);
        assert!(peak(&b) > 0.008, "{ev:?} {n} is silent ({})", peak(&b));
        assert!(peak(&b) < CEILING * 0.999, "{ev:?} {n} leans on the limiter");
        hear(&mut a, 10.);
        assert_eq!(a.sounding().0, 0, "{ev:?} {n} never ends");
        assert!(peak(&hear(&mut a, 0.5)) < 1e-3, "{ev:?} {n} leaves something behind");
    }
}

/// With the eyes shut one can tell which power has worked: any two of them differ well in how long or in how bright they are.
#[test]
fn six_powers_make_six_sounds() {
    let took = |n: usize| {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(scene()));
        hear(&mut a, 0.5);
        a.apply(Cmd::Play { ev: Ev::Worked, n: n as f32, at: HERE });
        let m: Vec<f32> = hear(&mut a, 2.).chunks(2).map(|f| f[0] + f[1]).collect();
        // Seconds until nearly all of it has been heard, and how fast it swings on the whole, in Hz.
        let all: f32 = m.iter().map(|x| x * x).sum();
        let mut sum = 0.;
        let long = m.iter().take_while(|x| { sum += *x * *x; sum < all * 0.95 }).count() as f32 / SR;
        let turns: f32 = m.windows(2).map(|w| (w[1] - w[0]) * (w[1] - w[0])).sum();
        (long, (turns / all).sqrt() * SR / std::f32::consts::TAU)
    };
    let all: Vec<(f32, f32)> = (0..gem_core::powers::Verb::ALL.len()).map(took).collect();
    let apart = |a: f32, b: f32| (a / b).max(b / a);
    for (i, a) in all.iter().enumerate() { for (j, b) in all.iter().enumerate().skip(i + 1) {
        assert!(apart(a.0, b.0) > 1.3 || apart(a.1, b.1) > 1.3, "{i} and {j} sound alike: seconds and Hz {all:?}");
    } }
}

#[test]
fn a_support_pass_has_a_short_handling_sound() {
    let mut a = Audio::new(SR, 3);
    a.apply(Cmd::Scene(scene()));
    hear(&mut a, 0.3);
    a.apply(Cmd::Play { ev: Ev::SupportPass, n: 0., at: HERE });
    let b = hear(&mut a, 0.5);
    sound(&b);
    assert!(peak(&b) > 0.008, "the pass is silent");
    hear(&mut a, 3.);
    assert_eq!(a.sounding().0, 0);
}

#[test]
fn nothing_repeats_exactly() {
    let mut a = Audio::new(SR, 3);
    a.apply(Cmd::Scene(scene()));
    let mut take = || { a.apply(Cmd::Play { ev: Ev::Step, n: 1., at: HERE }); hear(&mut a, 0.4) };
    let (x, y) = (take(), take());
    let gap: Vec<f32> = x.iter().zip(&y).map(|(a, b)| a - b).collect();
    assert!(rms(&gap) > rms(&x) * 0.2);
}

#[test]
fn a_storm_neither_clips_nor_overruns() {
    for sr in [22050., 44100., 48000., 96000.] {
        let mut a = Audio::new(sr, 9);
        a.apply(Cmd::Scene(Scene { music: 1., cue: Cue { piece: Piece::Boss, tension: 1., chase: true, fight: true, rage: true }, held: [Level { gain: 1., x: 1., ..OFF }; HUMS], ..scene() }));
        hear(&mut a, 0.5);
        let all: Vec<Ev> = patches::every().collect();
        for i in 0..200 { a.apply(Cmd::Play { ev: all[i * 7 % all.len()], n: (i % 7) as f32, at: HERE }); }
        let b = hear(&mut a, 3.);
        sound(&b);
        assert!(rms(&b) > 0.05);
        let v = a.sounding();
        assert!(v.0 <= 42 && v.2 <= 32, "{v:?}");
    }
}

#[test]
fn volume_nought_is_silence_and_odd_input_is_survived() {
    let mut a = Audio::new(SR, 1);
    let loud = Scene { music: 1., held: [Level { gain: 1., x: 0.5, ..OFF }; HUMS], ..scene() };
    a.apply(Cmd::Scene(loud));
    assert!(rms(&hear(&mut a, 1.)) > 0.01);
    a.apply(Cmd::Scene(Scene { volume: 0., ..loud }));
    hear(&mut a, 1.5);
    a.apply(Cmd::Play { ev: Ev::Boom, n: 0., at: HERE });
    assert!(hear(&mut a, 1.).iter().all(|x| *x == 0.));
    for bad in [f32::NAN, f32::INFINITY, -4.] {
        a.apply(Cmd::Scene(Scene { volume: bad, music: bad, ..loud }));
        sound(&hear(&mut a, 0.2));
    }
    a.apply(Cmd::Scene(loud));
    for ev in patches::every() { for n in [-3., 1e9, f32::NAN] { a.apply(Cmd::Play { ev, n, at: HERE }); } }
    sound(&hear(&mut a, 1.));
    assert!(rms(&hear(&mut a, 1.)) > 0.01, "came back to life");
}

#[test]
fn held_sounds_start_and_stop_softly() {
    for h in ALL {
        let mut a = Audio::new(SR, 2);
        let mut held = [OFF; HUMS];
        held[h as usize] = Level { gain: 0.6, x: 0.5, ..OFF };
        a.apply(Cmd::Scene(Scene { held, ..scene() }));
        let b = hear(&mut a, 4.);
        sound(&b);
        assert!(peak(&b[..48]) < 0.02, "{h:?} bangs in");
        assert!(rms(&b) > 0.002, "{h:?} is silent");
        // The world goes away.
        a.apply(Cmd::Scene(Scene { music: 0., ..Scene::empty() }));
        hear(&mut a, 6.);
        assert!(a.held_quiet(), "{h:?} is still held");
        assert!(peak(&hear(&mut a, 0.5)) < 1e-3, "{h:?} still sounds");
    }
}

#[test]
fn a_pause_holds_its_breath() {
    let mut a = Audio::new(SR, 2);
    let mut held = [OFF; HUMS];
    held[Hum::Warden as usize] = Level { gain: 0.6, x: 1., ..OFF };
    a.apply(Cmd::Scene(Scene { held, ..scene() }));
    let before = rms(&hear(&mut a, 2.));
    a.apply(Cmd::Scene(Scene { held, paused: true, ..scene() }));
    hear(&mut a, 1.);
    assert!(rms(&hear(&mut a, 1.)) < before * 0.02);
    a.apply(Cmd::Ui(1));
    assert!(peak(&hear(&mut a, 0.3)) > 0.02, "the menu still answers");
}

#[test]
fn every_piece_plays_and_none_drowns_the_rest() {
    let pieces = [Piece::Title, Piece::Floor(1), Piece::Floor(2), Piece::Floor(3), Piece::Boss, Piece::Won, Piece::Lost, Piece::Hush, Piece::Haven(3, 1), Piece::Haven(1, 3)];
    let mut a = Audio::new(SR, 21);
    for (i, piece) in pieces.into_iter().cycle().take(20).enumerate() {
        let chase = i >= 10;
        a.apply(Cmd::Scene(Scene { music: 1., cue: Cue { piece, tension: i as f32 / 20., chase, fight: i % 3 == 0, rage: chase }, ..scene() }));
        let b = hear(&mut a, 12.);
        sound(&b);
        let r = 20. * rms(&b).log10();
        // The window moved down with the music bus, which sits 2.5 dB lower since the mix was given its headroom.
        assert!((-39. ..-16.5).contains(&r), "{piece:?} at {r} dB");
    }
}

#[test]
fn walls_and_distance_tell() {
    let (mut open, mut shut) = (0, 0);
    // Some first rooms stand so open that hardly anything near is behind a wall.
    for seed in gem_asked::among(5..21) {
        let w = World::new(seed, Delver::Vagrant);
        let (f, p) = (&w.floor, &w.player);
        let mut ears = Ears::default();
        listen(&w, View::default(), &mut ears, DT);
        let mut last = f32::MAX;
        for d in 1..5 { let q = ears.hear(f, p.x + d as f32 * 0.5, p.y, 5.); if nav::clear(f, p.x, p.y, p.x + d as f32 * 0.5, p.y, false) { assert!(q.gain < last); last = q.gain; } }
        for y in 0..f.h { for x in 0..f.w {
            let (ex, ey) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = (ex - p.x).hypot(ey - p.y);
            if !f.tiles[(y * f.w + x) as usize].open() || d > 14. { continue; }
            let q = ears.hear(f, ex, ey, 6.);
            assert!((0. ..=1.).contains(&q.gain) && q.cut > 100. && q.pan.abs() < 1.);
            if nav::clear(f, p.x, p.y, ex, ey, false) { open += 1; assert!(q.cut >= 1900.); } else { shut += 1; assert!(q.cut < 5000. && q.gain < 0.76); }
        } }
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(open > 80 && shut > 80, "{open} {shut}"); }
}

#[test]
fn whole_runs_can_be_listened_to() {
    let mut heard = std::collections::HashSet::new();
    let mut hums = [false; HUMS];
    for seed in 1..=4 {
        let (mut w, mut bot, mut ears, mut a) = (World::new(seed, Delver::Vagrant), Bot::new(true), Listener::default(), Audio::new(24000., seed));
        let mut b = vec![0.; 400 * 2];
        for _ in 0..60 * 90 {
            let input = bot.play(&w);
            w.step(&input);
            let events = std::mem::take(&mut w.events);
            ears.frame(Some(&w), View { yaw: w.player.face, pitch: 0. }, &events, false, 1., 1., DT, |c| {
                match c { Cmd::Play { ev, .. } => { heard.insert(ev); } Cmd::Scene(s) => for i in 0..HUMS { hums[i] |= s.held[i].gain > 0.02; }, _ => {} }
                a.apply(c);
            });
            a.render(&mut b);
            sound(&b);
            if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
        }
        // And then the world goes away.
        for _ in 0..60 { ears.frame(None, View::default(), &[], false, 1., 0., DT, |c| a.apply(c)); a.render(&mut b); }
        for _ in 0..60 * 8 { a.render(&mut b); }
        assert!(a.held_quiet());
    }
    for ev in [Ev::Step, Ev::Gem, Ev::AlarmUp, Ev::DoorOpen, Ev::WardenStep] { assert!(heard.contains(&ev), "{ev:?} never reached the ears"); }
    for h in [Hum::Air, Hum::Fire, Hum::Warden] { assert!(hums[h as usize], "{h:?} never heard"); }
}

#[test]
fn a_lit_fuse_and_water_are_heard() {
    let mut w = World::new(5, Delver::Vagrant);
    let (x, y) = (w.player.x, w.player.y);
    let mut t = w.floor.things[0].clone();
    (t.kind, t.x, t.y, t.on, t.gone, t.t) = (ThingKind::Bomb, x + 1., y, true, false, 1.5);
    w.floor.things.push(t);
    let i = (y as i32 * w.floor.w + x as i32) as usize;
    for k in [i - 2, i - 1, i, i + 1, i + 2] { w.floor.tiles[k] = Tile::Water; }
    w.player.lives = 1;
    let s = listen(&w, View::default(), &mut Ears::default(), DT);
    for h in [Hum::Fuse, Hum::Water, Hum::Heart] { assert!(s.held[h as usize].gain > 0.02, "{h:?}"); }
    assert!((s.held[Hum::Fuse as usize].x - 0.5).abs() < 0.01);
}

#[test]
fn a_pour_is_heard_ends_on_time_and_leaves_the_music_alone() {
    for sr in [22050., 48000.] { for kind in 0..=7 { for s in [0.15, 1.] {
        let mut a = Audio::new(sr, 4);
        a.apply(Cmd::Scene(Scene { music: 0., live: false, ..scene() }));
        let mut take = |t: f32| { let mut b = vec![0.; (t * sr) as usize * 2]; a.render(&mut b); b };
        take(0.6);
        drop(take);
        a.apply(Cmd::Pour(kind, s));
        let during = { let mut b = vec![0.; (s * 1.2 * sr) as usize * 2]; a.render(&mut b); b };
        sound(&during);
        assert!(peak(&during) > 0.015 && peak(&during) < CEILING * 0.999, "pour {kind} of {s}s peaks at {}", peak(&during));
        let mut b = vec![0.; (4. * sr) as usize * 2];
        a.render(&mut b);
        a.render(&mut b);
        assert!(a.sounding().1 == 0 && peak(&b) < 1e-3, "pour {kind} does not end");
    } } }
    // The same music, with and without: what is left when one is taken from the other is only the pour.
    let play = |pour: bool| {
        let mut a = Audio::new(SR, 4);
        a.apply(Cmd::Scene(Scene { music: 1., cue: Cue { piece: Piece::Floor(1), tension: 0.3, chase: false, fight: false, rage: false }, ..scene() }));
        hear(&mut a, 6.);
        if pour { a.apply(Cmd::Pour(3, 1.)); }
        let first = hear(&mut a, 6.);
        (first, hear(&mut a, 4.))
    };
    let ((x, x2), (y, y2)) = (play(true), play(false));
    assert!(rms(&x) > rms(&y));
    assert!(x2.iter().zip(&y2).all(|(a, b)| (a - b).abs() < 2e-3), "the music was moved");
    for bad in [f32::NAN, -1., 1e9] { let mut a = Audio::new(SR, 4); a.apply(Cmd::Scene(scene())); a.apply(Cmd::Pour(5, bad)); sound(&hear(&mut a, 1.)); }
}

#[test]
fn a_pour_is_heard_through_a_pause_and_before_there_is_a_world() {
    let frames = |world: Option<&World>, paused: bool| {
        let (mut rec, mut out) = (Recorder::new(48000, 1), vec![]);
        rec.pour(0, 1.);
        for _ in 0..60 { rec.frame(world, View::default(), &[], paused, 1., 0., DT, &mut out); }
        rms(&out)
    };
    assert!(frames(None, false) > 0.005 && frames(Some(&World::new(5, Delver::Vagrant)), true) > 0.005);
}

/// Runs a fight until something has come off somebody: grains cannot be made by hand.
fn a_grain() -> gem_core::ether::Grain {
    for seed in gem_asked::among(1..20) {
        let (mut w, mut bot) = (World::new(seed, Delver::Vagrant), Bot::new(true));
        for _ in 0..60 * 60 { let i = bot.play(&w); w.step(&i); w.events.clear(); if let Some(g) = w.grains.first() { return *g; } }
    }
    panic!("nothing ever came off anybody");
}

#[test]
fn a_stream_of_grains_is_a_few_handfuls() {
    let w = World::new(5, Delver::Vagrant);
    let (mut ears, mut n, mut sum) = (Listener::default(), 0, 0.);
    let one = |kind, n| Event { kind, n, x: w.player.x + 1., y: w.player.y, cells: 8, ..Default::default() };
    for i in 0..90 {
        let events = if i < 60 { vec![one(Ev::Grain, 0.), one(Ev::Grain, 1.), one(Ev::Unravel, 0.05)] } else { vec![] };
        ears.frame(Some(&w), View::default(), &events, false, 1., 1., DT, |c| if let Cmd::Play { ev, n: e, .. } = c { assert_eq!(ev, Ev::Unravel); n += 1; sum += e; });
    }
    assert!((5..=9).contains(&n) && (sum - 3.).abs() < 1e-3, "{n} {sum}");
}

#[test]
fn loose_pieces_husks_and_fires_are_found_by_ear() {
    use gem_core::ether::Mind;
    use gem_core::map::MobKind;
    use gem_core::state::Fire;
    let mut w = World::new(5, Delver::Vagrant);
    w.fires.clear();
    let (x, y) = (w.player.x, w.player.y);
    // Grains are gone through a slice a frame, and heard once a round.
    let level = |w: &World, yaw: f32, h: Hum| { let mut e = Ears::default(); (0..13).map(|_| listen(w, View { yaw, pitch: 0. }, &mut e, DT)).last().unwrap().held[h as usize] };
    let g = a_grain();
    let heap = |mind: Mind, at: f32, n: usize| { let mut g = g; (g.x, g.y, g.mind, g.t, g.pinned) = (x + at, y, mind, 0.05, false); vec![g; n] };
    w.grains = heap(Mind::Fly, 1.5, 200);
    assert!(level(&w, 0., Hum::Crawl).gain == 0. && level(&w, 0., Hum::Settle).gain == 0., "still in the air");
    w.grains = heap(Mind::Lie, 1.5, 200);
    let many = level(&w, 0., Hum::Settle);
    assert!(level(&w, 0., Hum::Crawl).gain == 0. && many.gain > 0.1, "{many:?}");
    w.grains.truncate(10);
    assert!(level(&w, 0., Hum::Settle).gain < many.gain);
    for g in &mut w.grains { g.t = 2.; }
    assert_eq!(level(&w, 0., Hum::Settle).gain, 0., "what lies still is silent");
    w.grains = heap(Mind::Creep, 1.5, 200);
    let (l, r) = (level(&w, std::f32::consts::FRAC_PI_2, Hum::Crawl), level(&w, -std::f32::consts::FRAC_PI_2, Hum::Crawl));
    assert!(l.pan < -0.5 && r.pan > 0.5 && l.x == 0., "{l:?} {r:?}");
    assert_eq!(level(&w, 0., Hum::Crawl2).gain, 0., "one swarm, one voice");
    w.grains.extend(heap(Mind::Creep, 5.5, 200));
    let (one, two) = (level(&w, 0., Hum::Crawl), level(&w, 0., Hum::Crawl2));
    assert!(one.gain > two.gain && two.gain > 0.01, "{one:?} {two:?}");
    for g in &mut w.grains { g.pinned = true; }
    assert!(level(&w, 0., Hum::Crawl).x > 0.99);
    w.grains.clear();
    let (one, many) = (vec![Fire { x: x as i32 + 1, y: y as i32, heat: 1., fuel: 1. }], (-2..=2).map(|i| Fire { x: x as i32 + 1, y: y as i32 + i, heat: 1., fuel: 1. }).collect::<Vec<_>>());
    w.fires = one;
    let a = level(&w, 0., Hum::Blaze);
    w.fires = many;
    let b = level(&w, 0., Hum::Blaze);
    assert!(a.gain > 0.05 && b.gain > a.gain && b.x > a.x, "{a:?} {b:?}");
    let mut m = w.mobs[0].clone();
    (m.kind, m.x, m.y, m.mode, m.gone) = (MobKind::Husk, x + 1.5, y, gem_core::Mode::Chase, false);
    w.mobs.push(m);
    assert!(level(&w, 0., Hum::Husk).gain > 0.1);
}

/// A pool boiling for ten seconds is a hiss behind things, not a wall in front of them, and leaves room for a blow.
#[test]
fn steam_and_spills_do_not_fill_the_mix() {
    for gap in [0.12, 0.6, 1.] { for (ev, n) in [(Ev::Quench, 1.), (Ev::Pour, 11.9), (Ev::Pour, 13.9), (Ev::Pour, 15.9)] {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(scene()));
        hear(&mut a, 0.5);
        a.apply(Cmd::Play { ev, n, at: HERE });
        let one = rms(&hear(&mut a, 0.5));
        for _ in 0..20 { a.apply(Cmd::Play { ev, n, at: HERE }); hear(&mut a, gap); }
        let mut many = vec![];
        for _ in 0..20 { a.apply(Cmd::Play { ev, n, at: HERE }); many.extend(hear(&mut a, gap)); }
        assert!(rms(&many) < one, "{ev:?} {n} every {gap} s: {} in a run, {one} alone", rms(&many));
        assert!(patches::manner(ev).prio < patches::manner(Ev::Hit).prio);
    } }
    // And the ears let no more than a few of them by.
    let w = World::new(5, Delver::Vagrant);
    let (mut ears, mut count) = (Listener::default(), 0);
    let steam = [Event { kind: Ev::Quench, n: 1., x: w.player.x + 1., y: w.player.y, ..Default::default() }];
    for _ in 0..60 { ears.frame(Some(&w), View::default(), &steam, false, 1., 1., DT, |c| count += matches!(c, Cmd::Play { .. }) as i32); }
    assert!((3..=6).contains(&count), "{count} in a second");
}

#[test]
fn how_much_got_out_is_heard() {
    let w = World::new(5, Delver::Vagrant);
    let size = |cells| {
        let mut n = 0.;
        let e = [Event { kind: Ev::Pour, n: gem_matter::Stuff::Oil as usize as f32, x: w.player.x + 1., y: w.player.y, cells, ..Default::default() }];
        Listener::default().frame(Some(&w), View::default(), &e, false, 1., 1., DT, |c| if let Cmd::Play { n: m, .. } = c { n = m; });
        n
    };
    let (leak, burst) = (size(1), size(34));
    assert!(leak.floor() == burst.floor() && leak.floor() == gem_matter::Stuff::Oil as usize as f32 && burst.fract() > leak.fract() + 0.5, "{leak} {burst}");
}

#[test]
fn a_fuller_purse_sounds_higher() {
    // Zero crossings a second: crude, and enough.
    let pitch = |ether: f32| {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(Scene { ether, ..scene() }));
        hear(&mut a, 0.5);
        a.apply(Cmd::Play { ev: Ev::Unravel, n: 3., at: HERE });
        hear(&mut a, 0.24);
        let b = hear(&mut a, 0.2);
        let m: Vec<f32> = b.chunks(2).map(|f| f[0] + f[1]).collect();
        m.windows(2).filter(|w| w[0] <= 0. && w[1] > 0.).count()
    };
    let (low, high) = (pitch(0.), pitch(1.));
    assert!(high as f32 > low as f32 * 1.5, "{low} {high}");
}

/// A maul comes round slowly, and a pick is lighter in the hand than an axe.
#[test]
fn a_maul_swings_lower_and_longer_than_an_axe() {
    // Seconds until most of it has been heard, how fast it swings on the whole in Hz, and how loud it is.
    let swung = |weapon: gem_core::Weapon| {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(scene()));
        hear(&mut a, 0.5);
        a.apply(Cmd::Play { ev: Ev::Swing, n: weapon as usize as f32, at: HERE });
        let b = hear(&mut a, 2.);
        sound(&b);
        assert!(peak(&b) > 0.008 && peak(&b) < CEILING * 0.999, "{weapon:?} peaks at {}", peak(&b));
        let m: Vec<f32> = b.chunks(2).map(|f| f[0] + f[1]).collect();
        let all: f32 = m.iter().map(|x| x * x).sum();
        let mut sum = 0.;
        let long = m.iter().take_while(|x| { sum += *x * *x; sum < all * 0.8 }).count() as f32 / SR;
        let turns: f32 = m.windows(2).map(|w| (w[1] - w[0]) * (w[1] - w[0])).sum();
        (long, (turns / all).sqrt() * SR / std::f32::consts::TAU, rms(&b))
    };
    let (maul, axe, pick) = (swung(gem_core::Weapon::Maul), swung(gem_core::Weapon::Axe), swung(gem_core::Weapon::Pick));
    assert!(maul.0 > axe.0 * 1.3 && maul.1 < axe.1 * 0.8, "seconds, Hz and loudness: maul {maul:?}, axe {axe:?}");
    assert!(pick.1 > axe.1 && pick.2 < axe.2 && pick.2 < maul.2, "pick {pick:?}, axe {axe:?}, maul {maul:?}");
}

#[test]
fn an_unstarted_handle_does_nothing() {
    let mut s = gem_audio::Sound::new();
    s.frame(None, View::default(), &[Event { kind: Ev::Boom, x: 0., y: 0., n: 0., ..Default::default() }], false, 1., 1., DT);
    s.ui(1);
    s.pour(0, 1.);
}

#[test]
fn an_ear_can_find_what_an_eye_cannot() {
    use std::f32::consts::{FRAC_PI_2, PI};
    let w = World::new(5, Delver::Vagrant);
    let (f, x, y) = (&w.floor, w.player.x, w.player.y);
    // The same thing to the east, heard while looking every way in turn.
    let look = |yaw: f32| { let mut e = Ears::default(); listen(&w, View { yaw, pitch: 0. }, &mut e, DT); e.hear(f, x + 1.5, y, 5.) };
    let (ahead, left, behind, right) = (look(0.), look(FRAC_PI_2), look(PI), look(-FRAC_PI_2));
    assert!(ahead.pan.abs() < 0.01 && behind.pan.abs() < 0.01);
    // Facing south, east is on the left hand; facing north, on the right.
    assert!(left.pan < -0.5 && right.pan > 0.5, "{left:?} {right:?}");
    assert!(behind.gain < ahead.gain * 0.85 && behind.cut < ahead.cut * 0.5, "{ahead:?} {behind:?}");
    // And it survives to the loudspeakers: louder in, and first to, the right ear.
    let mut a = Audio::new(SR, 3);
    a.apply(Cmd::Scene(scene()));
    hear(&mut a, 0.5);
    a.apply(Cmd::Play { ev: Ev::BoneSwing, n: 0., at: right });
    let b = hear(&mut a, 0.5);
    let side = |i: usize| b.iter().skip(i).step_by(2).copied().collect::<Vec<_>>();
    let (l, r) = (side(0), side(1));
    assert!(rms(&r) > rms(&l) * 1.4);
    let first = |v: &[f32]| { let p = peak(v); v.iter().position(|x| x.abs() > p * 0.02).unwrap() };
    assert!(first(&r) < first(&l), "{} {}", first(&r), first(&l));
}

#[test]
fn a_recording_is_exact_and_repeatable() {
    let take = || {
        let (mut w, mut bot, mut rec, mut out) = (World::new(2, Delver::Vagrant), Bot::new(true), Recorder::new(44100, 1), vec![]);
        for _ in 0..600 { let i = bot.play(&w); w.step(&i); let e = std::mem::take(&mut w.events); rec.frame(Some(&w), View { yaw: w.player.face, pitch: 0. }, &e, false, 1., 1., DT, &mut out); }
        out
    };
    let a = take();
    assert!((a.len() as i32 - 44100 * 2 * 10).abs() <= 4, "{}", a.len());
    assert!(rms(&a) > 0.005);
    assert!(a == take());
}

/// Under the sky there is little music, much of it nothing, and it is never louder than a floor's.
#[test]
fn what_is_played_above_is_quiet_and_leaves_off() {
    for hour in 0..4 {
        let mut a = Audio::new(SR, 5 + hour as u32);
        a.apply(Cmd::Scene(Scene { music: 1., cue: Cue { piece: Piece::Above(hour), tension: 0., chase: false, fight: false, rage: false }, ..scene() }));
        let (played, rest) = (hear(&mut a, 22.), { hear(&mut a, 9.); hear(&mut a, 18.) });
        let db = |b: &[f32]| 20. * rms(b).max(1e-9).log10();
        println!("above {hour}: {:.1} dB, then {:.1} dB", db(&played), db(&rest));
        assert!((-50. ..-24.).contains(&db(&played)) && db(&rest) < db(&played) - 12.);
    }
}
#[test]
fn wind_rain_and_what_sings_are_heard_and_do_not_shout() {
    for (hum, x) in [(Hum::Wind, 0.2), (Hum::Wind, 1.), (Hum::Rain, 0.2), (Hum::Rain, 1.), (Hum::Small, 0.5), (Hum::Small, 2.), (Hum::Leaves, 0.), (Hum::Leaves, 1.)] {
        let mut a = Audio::new(SR, 9);
        let mut held = [OFF; HUMS];
        held[hum as usize] = Level { gain: 0.6, x, ..OFF };
        a.apply(Cmd::Scene(Scene { held, ..scene() }));
        let b = hear(&mut a, 20.);
        sound(&b);
        let r = 20. * rms(&b).log10();
        println!("{hum:?} {x}: {r:.1} dB, peak {:.2}", peak(&b));
        assert!((-62. ..-18.).contains(&r), "{hum:?} {x} at {r} dB");
    }
}

/// Somebody goes through thin ground, and is heard to land on the floor below.
#[test]
fn a_landing_is_heard() {
    let thin = |w: &World| w.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y));
    let mut w = (1..200).map(|s| World::new(s, Delver::ALL[0])).find(|w| thin(w).is_some()).expect("one in two hundred has some");
    let (x, y) = thin(&w).unwrap();
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y);
    let (mut ears, mut heard) = (Listener::default(), vec![]);
    for _ in 0..60 * 20 {
        w.step(&Default::default());
        let events = std::mem::take(&mut w.events);
        ears.frame(Some(&w), View::default(), &events, false, 1., 1., DT, |c| if let Cmd::Play { ev: Ev::Lands, at, .. } = c { heard.push((w.depth, at.gain)); });
        if w.depth > 1 { break; }
    }
    assert!(matches!(heard[..], [(2, gain)] if gain > 0.5), "{heard:?}");
}

#[test]
fn recorded_words_arrive_from_the_side_and_stop_when_cut() {
    use gem_audio::speech::{Clip, Speech};
    use gem_core::rng::hash;

    let clip = Clip::find("Nine", hash("That's nine bells.")).expect("Nine's bell count is recorded");
    assert!(Clip::find("Nine", hash("An unrecorded piece.")).is_none());
    let take = |cut| {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(Scene { music: 0., ..Scene::empty() }));
        let place = gem_audio::voice::Place { pan: -0.75, late: 0.11, wet: 0., ..HERE };
        let voice = Speech { clip, starts: 3., elapsed: 0., x: 0., y: 0., over_menu: false };
        a.apply(Cmd::Speech(Some((voice, place))));
        assert!(peak(&hear(&mut a, 0.1)) < 1e-5);
        let first = hear(&mut a, 0.28);
        let side = |i| first.iter().skip(i).step_by(2).map(|s| s * s).sum::<f32>();
        assert!(side(0) > 4. * side(1) && side(0) > 0.1);
        if cut { a.apply(Cmd::Speech(None)); }
        hear(&mut a, 0.06);
        let tail = hear(&mut a, 0.36);
        sound(&tail);
        rms(&tail)
    };
    let (whole, cut) = (take(false), take(true));
    assert!(whole > 0.005 && cut < whole / 50., "whole {whole}, cut {cut}");
}

#[test]
fn the_outfitter_can_still_be_heard_while_his_menu_is_open() {
    use gem_audio::speech::{Clip, Speech};
    use gem_core::{folk::OUTFITTER, rng::hash};

    let clip = Clip::find(OUTFITTER.name, hash(OUTFITTER.hello)).expect("the fitting is voiced");
    let during = |over_menu| {
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(Scene { music: 0., paused: true, ..Scene::empty() }));
        a.apply(Cmd::Speech(Some((Speech { clip, starts: 3., elapsed: 0., x: 0., y: 0., over_menu }, HERE))));
        let heard = hear(&mut a, 0.7);
        sound(&heard);
        peak(&heard)
    };
    assert!(during(true) > 0.02);
    assert!(during(false) < 1e-5);
}
