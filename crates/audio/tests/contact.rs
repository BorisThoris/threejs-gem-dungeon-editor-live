//! What meets what, put together from recordings. Most here are made up, so that it is known what is in them.

use gem_audio::clips::Clip;
use gem_audio::contact::{Contact, Foot, Piece, Sort, Take, Way, recorded, unpack};
use gem_audio::dsp::{Dice, Pass, Svf};
use gem_audio::touch::{State, Touch};
use gem_audio::voice::{HERE, Place};
use gem_audio::{Audio, Cmd, Scene};
use gem_core::bulk::Bulk;
use gem_core::{Ev, World};
use gem_matter::Stuff;
use std::sync::OnceLock;

const SR: f32 = 48000.;
/// A burst of noise, up to so many Hz and over after so long.
fn burst(seed: u32, up_to: f32, lasts: f32) -> Clip {
    let (mut dice, mut f, n) = (Dice::new(seed), Svf::default(), (32000. * lasts) as usize);
    f.set(up_to, 0.7, 32000.);
    let mut of = vec![];
    while of.len() < n { let mut b = std::array::from_fn(|_| dice.bi()); f.run(Pass::Low, &mut b); for x in b { of.push((x * 9000. * (1. - of.len() as f32 / n as f32).max(0.).powi(3)) as i16); } }
    Clip { of: Vec::leak(of), rate: 32000. }
}
/// Three of every stuff struck by what is hard and by what is soft, of being stepped on, and of being drawn along.
fn takes() -> &'static [Take] {
    static ALL: OnceLock<Vec<Take>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = vec![];
        for (i, on) in Sort::ALL.into_iter().enumerate() { for (j, by) in [Sort::Iron, Sort::Bone, Sort::Cloth, Sort::Flesh].into_iter().enumerate() { for way in Way::ALL { for k in 0..3 {
            let bright = [9000., 5200., 1500., 1200.][j] * if matches!(on, Sort::Stone | Sort::Iron | Sort::Glass) { 1. } else { 0.4 };
            all.push(Take { way, on, by, force: 0.3 + 0.3 * k as f32, clip: burst((i * 1000 + j * 100 + way as usize * 10 + k) as u32, bright, 0.12) });
        } } } }
        all
    })
}
fn audio(seed: u32) -> Audio { let mut a = Audio::with(SR, seed, takes()); a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() })); let mut b = vec![0.; 9600]; a.render(&mut b); a }
/// Both ears as one, for a second and a half.
fn heard(a: &mut Audio, ev: Ev, c: Contact, at: Place) -> Vec<f32> {
    a.apply(Cmd::Contact(c));
    a.apply(Cmd::Play { ev, n: c.touch.pack(), at });
    let mut b = vec![0.; (SR * 3.) as usize];
    a.render(&mut b);
    b.chunks(2).map(|s| s[0] + s[1]).collect()
}
fn power(x: &[f32]) -> f32 { x.iter().map(|x| x * x).sum() }
/// What share of it lies over so many Hz.
fn over(x: &[f32], hz: f32) -> f32 {
    let (mut f, mut high) = (Svf::default(), 0.);
    f.set(hz, 0.7, SR);
    for c in x.chunks_exact(32) { let mut b: [f32; 32] = c.try_into().unwrap(); f.run(Pass::High, &mut b); high += power(&b); }
    high / power(x).max(1e-12)
}
/// Seconds until all but a hundredth of it is over.
fn long(x: &[f32]) -> f32 { let all = power(x); let mut sum = 0.; x.iter().position(|x| { sum += x * x; sum > 0.99 * all }).unwrap_or(0) as f32 / SR }
/// How little two of them have in common: 0 the same, 1 nothing.
fn apart(a: &[f32], b: &[f32]) -> f32 { 1. - (a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>() / (power(a) * power(b)).sqrt().max(1e-12)).abs() }
fn dry() -> Place { Place { wet: 0., ..HERE } }
fn blow(on: Stuff, by: Stuff, size: f32, force: f32) -> Contact { Contact::of(Touch { on, by, size, force, ..Touch::default() }) }
fn foot(by: Stuff, long: f32, left: bool) -> Contact { Contact { foot: Some(Foot { long, covers: 0.8, points: 2, run: false, left }), ..blow(Stuff::Stone, by, 0.45, 0.4) } }

#[test]
fn what_is_heavier_is_lower_and_longer() {
    for on in [Stuff::Stone, Stuff::Wood, Stuff::Iron, Stuff::Bone] {
        let of = |size| { let x = heard(&mut audio(3), Ev::Knock, blow(on, Stuff::Iron, size, 0.6), dry()); (over(&x, 2500.), long(&x)) };
        let (small, big) = (of(0.15), of(0.9));
        assert!(small.0 > 1.2 * big.0 && big.1 > 1.3 * small.1, "{on:?}: {small:?} small, {big:?} big");
    }
}
#[test]
fn a_hard_foot_is_brighter_than_a_soft_one() {
    let of = |by| over(&heard(&mut audio(3), Ev::Tread, foot(by, 0.25, true), dry()), 2500.);
    let (iron, bone, flesh) = (of(Stuff::Iron), of(Stuff::Bone), of(Stuff::Flesh));
    assert!(iron > bone && bone > 1.5 * flesh, "{iron} {bone} {flesh}");
}
#[test]
fn a_harder_blow_is_louder_and_brighter() {
    let of = |force| { let x = heard(&mut audio(3), Ev::Hit, blow(Stuff::Stone, Stuff::Iron, 0.5, force), dry()); (power(&x), over(&x, 4000.)) };
    let (soft, hard) = (of(0.15), of(1.));
    assert!(hard.0 > 1.5 * soft.0 && hard.1 > soft.1, "{soft:?} {hard:?}");
}
#[test]
fn the_middle_and_the_edge_of_a_slab_differ() {
    for on in [Stuff::Stone, Stuff::Iron, Stuff::Wood] {
        let slab = |at, across| { let b = Bulk { at, across, ..Bulk::block(on, [0.9, 0.5, 0.08]) }; Contact { piece: Some(Piece::measured(&b)), rim: b.rim(), ..blow(on, Stuff::Iron, 0.5, 0.6) } };
        let (mid, edge) = (slab(0.5, 0.5), slab(0.96, 0.9));
        let (Some(p), Some(q)) = (mid.piece, edge.piece) else { panic!() };
        // The same notes, but others of them are loud.
        assert!(p.notes.iter().zip(q.notes).map(|(a, b)| (a.1 - b.1).abs()).sum::<f32>() > 0.8, "{p:?} {q:?}");
        // From the same dice, so that nothing but the place is different.
        let [a, b] = [mid, edge].map(|c| heard(&mut audio(9), Ev::Knock, c, dry()));
        assert!(apart(&a, &b) > 0.02 && over(&b, 3000.) > 1.05 * over(&a, 3000.), "{on:?}: {} apart, {} and {}", apart(&a, &b), over(&a, 3000.), over(&b, 3000.));
    }
}
#[test]
fn no_two_steps_are_alike() {
    let mut a = audio(5);
    let steps: Vec<Vec<f32>> = (0..12).map(|i| heard(&mut a, Ev::Tread, foot(Stuff::Bone, 0.25, i % 2 == 0), dry())).collect();
    for (i, x) in steps.iter().enumerate() { assert!(power(x) > 1e-4); for y in &steps[..i] { assert!(apart(x, y) > 0.05, "step {i} is an earlier one again: {}", apart(x, y)); } }
}
#[test]
fn a_longer_foot_takes_longer_to_come_down() {
    let of = |size| long(&heard(&mut audio(3), Ev::Tread, foot(Stuff::Bone, size, true), dry()));
    assert!(of(0.45) > of(0.08) + 0.04, "{} and {}", of(0.45), of(0.08));
}
#[test]
fn what_lies_on_the_floor_is_heard_under_the_foot() {
    let bare = foot(Stuff::Cloth, 0.3, true);
    let of = |c| heard(&mut audio(3), Ev::Step, c, dry());
    for s in [Stuff::Water, Stuff::Gravel, Stuff::Fireglass] { assert!(apart(&of(bare), &of(Contact { over: Some((s, 1.)), ..bare })) > 0.02, "{s:?}"); }
}
#[test]
fn every_meeting_is_finite_and_bounded_and_ends() {
    let mut a = audio(7);
    let odd = [f32::NAN, f32::INFINITY, -4., 1e9, 0., 1.];
    let mut n = 0;
    for on in Stuff::ALL { for state in [State::Whole, State::Cracked, State::Hollow, State::Dragged, State::Soaked, State::Parched, State::Frozen] {
        let t = Touch { on, by: Stuff::ALL[n % Stuff::ALL.len()], state, size: (n % 7) as f32 / 6., force: (n % 5) as f32 / 4., mail: (n % 4) as f32 / 3. };
        let c = Contact { foot: Some(Foot { long: odd[n % 6], covers: odd[n % 5], points: n as u8, run: n % 2 == 0, left: n % 3 == 0 }), rim: odd[n % 4], over: Some((Stuff::Water, odd[(n + 1) % 6])), ..Contact::of(t) };
        for ev in [Ev::Tread, Ev::Hit, Ev::PieceDown] { a.apply(Cmd::Contact(c)); a.apply(Cmd::Play { ev, n: t.pack(), at: HERE }); }
        let mut b = vec![0.; 4800];
        a.render(&mut b);
        assert!(b.iter().all(|x| x.is_finite() && x.abs() <= 1.), "{c:?}");
        assert!(a.sounding().0 <= 42 + 16);
        n += 1;
    } }
    let mut b = vec![0.; (SR * 2. * 12.) as usize];
    a.render(&mut b);
    assert_eq!(a.sounding().0, 0, "one of them never ends");
    assert!(b[b.len() - 200..].iter().all(|x| x.abs() < 1e-4));
}
#[test]
fn silence_stays_silence() {
    let mut a = Audio::with(SR, 3, takes());
    a.apply(Cmd::Scene(Scene { volume: 0., music: 0., ..Scene::empty() }));
    assert!(heard(&mut a, Ev::Hit, blow(Stuff::Iron, Stuff::Iron, 0.5, 1.), HERE).iter().all(|x| *x == 0.));
    let mut a = audio(3);
    assert!(heard(&mut a, Ev::Hit, blow(Stuff::Iron, Stuff::Iron, 0.5, 1.), Place { gain: 0., ..HERE }).iter().all(|x| x.abs() < 1e-6));
}
#[test]
fn a_rat_and_the_warden_walk_as_what_they_are() {
    use gem_core::map::MobKind;
    let mut w = World::lab(5);
    w.mobs.clear();
    let mut of = |k| {
        let id = w.lab_beast(k, 3.5, 7.);
        let s = w.mobs.iter().find(|m| m.id == id).unwrap().sole(true);
        let size = gem_audio::touch::weight(gem_matter::plan(gem_core::ether::figure(k)).size.1);
        let x = heard(&mut audio(3), Ev::Tread, Contact::step(Touch { on: Stuff::Stone, by: s.of, size, force: 0.4, ..Touch::default() }, s, false, true), dry());
        (power(&x), long(&x))
    };
    let (rat, warden) = (of(MobKind::Rat), of(MobKind::Warden));
    assert!(warden.0 > 3. * rat.0 && warden.1 > 1.3 * rat.1, "{rat:?} {warden:?}");
}
#[test]
fn a_packed_recording_comes_out_as_it_went_in_and_a_broken_file_is_nothing() {
    // One that is struck, of iron by bone; the bytes are the loudest there is, silence, and the loudest the other way.
    let mut f = b"CLIP\x01\0\0\0\x01\x02\x04\xff".to_vec();
    for n in [32000u32, 24, 3] { f.extend(n.to_le_bytes()); }
    f.extend([0x80, 0xff, 0x00]);
    let t = unpack(&f);
    assert!(t.len() == 1 && (t[0].way, t[0].on, t[0].by, t[0].force) == (Way::Hit, Sort::Iron, Sort::Bone, 1.) && t[0].clip.of == [32124, 0, -32124], "{t:?}");
    for n in 0..f.len() { assert!(unpack(&f[..n]).is_empty()); }
}

/// Two that meet at once in two places are thrown back each by its own walls.
#[test]
fn what_meets_elsewhere_does_not_move_the_walls_of_another() {
    use gem_audio::taps::{TAPS, Tap};
    let walls = |late: f32, pan: f32| { let mut t = [Tap::default(); TAPS]; t[0] = Tap { late, gain: 0.6, pan, cut: 9000. }; t };
    let far = walls(0.19, 0.9);
    let of = |walls: Option<[Tap; TAPS]>, other: bool| {
        let mut a = audio(4);
        let mut meet = |c: Contact, walls: Option<[Tap; TAPS]>, at: Place| { if let Some(w) = walls { a.apply(Cmd::Near(w)); } a.apply(Cmd::Contact(c)); a.apply(Cmd::Play { ev: Ev::Hit, n: c.touch.pack(), at }); };
        meet(blow(Stuff::Stone, Stuff::Iron, 0.4, 0.6), walls, HERE);
        // Somebody far away strikes something too: of that itself there is nothing to be heard.
        if other { meet(blow(Stuff::Wood, Stuff::Iron, 0.4, 0.6), Some(far), Place { gain: 1e-6, ..HERE }); }
        let mut b = vec![0.; (SR * 1.5) as usize];
        a.render(&mut b);
        b
    };
    let less = |a: &[f32], b: &[f32]| power(&a.iter().zip(b).map(|(a, b)| a - b).collect::<Vec<_>>());
    let (alone, both, none) = (of(Some(walls(0.06, -0.8)), false), of(Some(walls(0.06, -0.8)), true), of(None, false));
    let echo = less(&alone, &none);
    assert!(echo > 1e-4 * power(&alone), "it has an echo: {echo}");
    assert!(less(&alone, &both) < 0.01 * echo, "{} of an echo of {echo} is somewhere else", less(&alone, &both));
}

/// From here on it is the real recordings.
#[test]
fn every_foot_and_every_floor_has_been_recorded_and_more_than_once() {
    let all = recorded();
    assert!(all.len() > 200, "only {} came out of the bank", all.len());
    for on in [Sort::Stone, Sort::Wood, Sort::Iron, Sort::Glass, Sort::Cloth, Sort::Earth, Sort::Leaf] { assert!(all.iter().filter(|t| t.way == Way::Step && t.on == on).count() >= 4, "steps on {on:?}"); }
    for on in Sort::ALL { let way = if on == Sort::Water { Way::Wade } else { Way::Hit }; assert!(all.iter().filter(|t| t.way == way && t.on == on).count() >= if on == Sort::Leaf { 2 } else { 4 }, "blows on {on:?}"); }
    for t in all {
        let top = t.clip.of.iter().map(|x| (*x as f32 / 32768.).abs()).fold(0., f32::max);
        assert!((0.01..0.9).contains(&t.clip.seconds()) && top > 0.15 && top < 1. && (0. ..=1.).contains(&t.force), "{:?} on {:?} by {:?}: {} s up to {top}", t.way, t.on, t.by, t.clip.seconds());
        // A contact has no way in: what it is comes at once, but for what is drawn along or goes under.
        let at = t.clip.of.iter().position(|x| (*x as f32 / 32768.).abs() > 0.3 * top).unwrap() as f32 / t.clip.rate;
        assert!(at < 0.2 || matches!(t.way, Way::Scuff | Way::Wade), "{:?} on {:?} by {:?} keeps one waiting for {at} s", t.way, t.on, t.by);
    }
}
#[test]
fn whoever_walks_and_whatever_is_struck_is_heard_from_the_recordings() {
    let mut a = Audio::new(SR, 5);
    a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
    let mut b = vec![0.; 9600];
    a.render(&mut b);
    for on in [Stuff::Stone, Stuff::Wood, Stuff::Iron, Stuff::Earth, Stuff::Water, Stuff::Leaf, Stuff::Bone, Stuff::Flesh] { for by in [Stuff::Cloth, Stuff::Bone, Stuff::Stone, Stuff::Flesh, Stuff::Iron, Stuff::Water] {
        for (ev, c) in [(Ev::Tread, Contact { touch: Touch { on, ..foot(by, 0.3, true).touch }, ..foot(by, 0.3, true) }), (Ev::Hit, blow(on, by, 0.4, 0.6))] {
            let (first, next) = (heard(&mut a, ev, c, dry()), heard(&mut a, ev, c, dry()));
            for x in [&first, &next] { let top = x.iter().fold(0f32, |t, x| t.max(x.abs())); assert!(top > 0.004 && top < 1.9, "{ev:?} of {by:?} on {on:?}: {top}"); }
            assert!(apart(&first, &next) > 0.05, "{ev:?} of {by:?} on {on:?} twice the same");
        }
    } }
}
