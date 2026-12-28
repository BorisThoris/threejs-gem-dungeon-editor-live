//! Renders everything to WAV files, faster than real time and without a loudspeaker.
//!     cargo run --release -p gem_audio --example render -- <folder> [voices|fx|falls|chops|held|pour|music|run|speed]...

use gem_audio::held::{ALL, HUMS, Level, OFF};
use gem_audio::scene::room;
use gem_audio::score::{Cue, Piece};
use gem_audio::voice::{HERE, Place};
use gem_audio::touch::{State, Touch};
use gem_audio::{Audio, Cmd, Recorder, Scene, patches};
use gem_core::bot::Bot;
use gem_core::map::{MobKind, ThingKind};
use gem_core::{Delver, Ev, Input, Phase, View, World, tuning::DT};
use gem_matter::{Stuff};
use std::path::Path;

/// Processor time this thread has used, in seconds. The wall clock says more about the other programs than about this one.
#[cfg(windows)]
unsafe extern "system" { fn QueryThreadCycleTime(t: isize, c: *mut u64) -> i32; fn GetCurrentThread() -> isize; }
/// This thread's own cycles, so that time the scheduler gave to somebody else is not counted.
#[cfg(windows)]
fn ticks() -> f64 { let mut c = 0u64; unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c); } c as f64 }
#[cfg(not(windows))]
fn ticks() -> f64 { std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split(' ').next()?.parse().ok()).unwrap_or(0.) }
/// There they are nanoseconds, the thread's own just the same.
#[cfg(not(windows))]
fn cycle_rate() -> f64 { 1e9 }
/// Cycles a second, from the best of many short tries: a try the scheduler interrupted only reads low.
#[cfg(windows)]
fn cycle_rate() -> f64 {
    (0..40).map(|_| { let (t, c) = (std::time::Instant::now(), ticks()); let mut x = 0u64; for i in 0..5_000_000u64 { x = x.wrapping_add(std::hint::black_box(i)); } std::hint::black_box(x); (ticks() - c) / t.elapsed().as_secs_f64() }).fold(0., f64::max)
}
#[cfg(windows)]
fn spent() -> f32 {
    unsafe extern "system" { fn GetThreadTimes(t: isize, made: *mut u64, ended: *mut u64, kernel: *mut u64, user: *mut u64) -> i32; }
    let mut t = [0u64; 4];
    let [a, b, c, d] = &mut t;
    unsafe { GetThreadTimes(GetCurrentThread(), a, b, c, d); }
    (t[2] + t[3]) as f32 * 1e-7
}
#[cfg(not(windows))]
fn spent() -> f32 { use std::{sync::OnceLock, time::Instant}; static T: OnceLock<Instant> = OnceLock::new(); T.get_or_init(Instant::now).elapsed().as_secs_f32() }

const SR: f32 = 48000.;

fn save(dir: &Path, name: &str, s: &[f32]) {
    let mut b = Vec::with_capacity(44 + s.len() * 2);
    let n = s.len() as u32 * 2;
    b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(2u16.to_le_bytes());
    b.extend((SR as u32).to_le_bytes()); b.extend((SR as u32 * 4).to_le_bytes()); b.extend(4u16.to_le_bytes()); b.extend(16u16.to_le_bytes());
    b.extend(b"data"); b.extend(n.to_le_bytes());
    for x in s { b.extend(((x * 32767.) as i16).to_le_bytes()); }
    std::fs::write(dir.join(format!("{name}.wav")), b).unwrap();
    let peak = s.iter().fold(0f32, |a, x| a.max(x.abs()));
    let rms = (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    println!("{name:<28} {:>6.1}s  peak {:>6.1} dB  rms {:>6.1} dB", s.len() as f32 / SR / 2., 20. * peak.log10(), 20. * rms.log10());
}
fn seconds(a: &mut Audio, out: &mut Vec<f32>, s: f32) { let n = out.len(); out.resize(n + (s * SR) as usize * 2, 0.); a.render(&mut out[n..]); }

/// What the game mostly sends with an event: a touch where it goes by touch, and a stuff where it is one.
fn usual(ev: Ev) -> f32 {
    let of = |on, by, size, force| Touch { on, by, size, force, ..Touch::default() }.pack();
    match ev {
        Ev::Step => of(Stuff::Stone, Stuff::Cloth, 0.45, 0.27), Ev::Splash => of(Stuff::Water, Stuff::Cloth, 0.45, 1.),
        Ev::Tread => of(Stuff::Stone, Stuff::Bone, 0.45, 0.6), Ev::WardenStep => Touch { mail: 1., ..Touch::of(of(Stuff::Stone, Stuff::Iron, 0.9, 0.6)) }.pack(),
        Ev::DoorOpen | Ev::DoorShut => of(Stuff::Wood, Stuff::Stone, 0.7, 0.5), Ev::Hit => of(Stuff::Bone, Stuff::Iron, 0.4, 0.6), Ev::Chest => of(Stuff::Wood, Stuff::Iron, 0.5, 0.5),
        Ev::ComesApart => of(Stuff::Stone, Stuff::Stone, 0.6, 0.7), Ev::GroundGives => Touch { state: State::Hollow, ..Touch::of(of(Stuff::Wood, Stuff::Stone, 0.9, 1.)) }.pack(),
        Ev::Chip => of(Stuff::Wood, Stuff::Iron, 0.5, 0.6), Ev::Smash => of(Stuff::Wood, Stuff::Iron, 0.5, 1.), Ev::DoorFall => of(Stuff::Wood, Stuff::Iron, 0.7, 1.),
        Ev::Holds => of(Stuff::Stone, Stuff::Stone, 0.9, 0.5), Ev::Groan => of(Stuff::Wood, Stuff::Stone, 0.5, 0.7), Ev::PieceDown => of(Stuff::Stone, Stuff::Stone, 0.5, 0.6), Ev::Creak => of(Stuff::Wood, Stuff::Stone, 0.5, 0.9 / gem_audio::touch::GIVES), Ev::WallFall | Ev::RoofFall => of(Stuff::Stone, Stuff::Stone, 0.8, 1.), Ev::Pour => patches::much(Stuff::Water as usize as f32, 0.6), Ev::PillarGives => of(Stuff::Stone, Stuff::Stone, 0.8, gem_core::tuning::building::ROOF_WARNS / gem_audio::touch::GIVES),
        _ => 1.,
    }
}

/// Something is brought down in the lab, and it is heard from where the player stands: `each` is asked before every step.
fn staged(dir: &Path, name: &str, mut w: World, secs: f32, mut each: impl FnMut(&mut World, u32) -> Input) {
    let (mut rec, mut out, mut log) = (Recorder::new(SR as u32, 5), vec![], String::new());
    let (mut most, mut sum, mut full, mut frames) = (0, 0, 0, 0);
    // Awake and settled before anything happens.
    for _ in 0..30 { rec.frame(Some(&w), View { yaw: w.player.face, pitch: 0. }, &[], false, 1., 0., DT, &mut out); }
    out.clear();
    rec.meter();
    for i in 0..(secs * 60.) as u32 {
        let input = each(&mut w, i);
        w.player.lives = 9;
        w.step(&input);
        let events = std::mem::take(&mut w.events);
        for e in events.iter().filter(|e| !matches!(e.kind, Ev::Grain | Ev::Unravel | Ev::Step)) { log += &format!("{:.3} {:?} {:.3} {} {:.2} {:.2}\n", i as f32 * DT, e.kind, e.n, e.cells, e.h, (e.x - w.player.x).hypot(e.y - w.player.y)); }
        rec.frame(Some(&w), View { yaw: w.player.face, pitch: 0. }, &events, false, 1., 0., DT, &mut out);
        let v = rec.audio().sounding().0;
        (most, sum, full, frames) = (most.max(v), sum + v, full + (v >= 28) as u32, frames + 1);
    }
    save(dir, name, &out);
    std::fs::write(dir.join(format!("{name}.txt")), log).unwrap();
    let (loud, pressed) = rec.meter();
    println!("    voices: most {most}, mean {:.1}, none free in {full} of {frames} frames; before the limiter {:.1} dB, which acted in {pressed} blocks", sum as f32 / frames as f32, 20. * loud.max(1e-6).log10());
}

/// Whoever speaks says all there is for them to say, dry, each piece in a file of its own, and `list.tsv` tells which is which;
/// a few of them again in a room. Whoever only cries goes through all of their cries.
fn voices(dir: &Path) {
    use gem_audio::cry::{Sung, alone};
    use gem_audio::say::{Score, Words};
    use gem_audio::throat::{Feels, Throat};
    use gem_audio::{dsp::BLOCK, speech::Speech, tract::Tract};
    use gem_core::{folk, rng::hash};
    use gem_matter::{Figure, Zone, plan};
    let both = |s: &[f32]| s.iter().flat_map(|x| [*x, *x]).collect::<Vec<f32>>();
    let (mut list, mut said, mut spent) = (String::new(), 0., 0.);
    let mut score = Box::new(Score::default());
    let mut speaks = |who: &str, i: usize, text: &str, t: Throat, within: f32| {
        let from = ticks();
        score.say(&Words::new(text), t.pace, t.lively, within, t.seed);
        let (mut v, mut out) = (Tract::new(SR), vec![]);
        v.begin(0., &t, i as u32);
        while !v.done(&score) { let mut b = [0.; BLOCK]; v.run(&score, &t, &mut b); out.extend(b); }
        (said, spent) = (said + out.len() as f32 / SR, spent + (ticks() - from) / cycle_rate());
        let name = format!("{who}_{i:03}");
        save(dir, &name, &both(&out));
        list += &format!("{}\t{text}\t{who}\n", dir.join(format!("{name}.wav")).display());
    };
    for who in gem_talk::Who::ALL {
        let f = match who { gem_talk::Who::Nine | gem_talk::Who::Four => Figure::Bonehand, gem_talk::Who::Shopkeeper => Figure::Shopkeeper, gem_talk::Who::Courier => Figure::Courier, gem_talk::Who::Pell => Figure::Watcher, gem_talk::Who::Orra => Figure::Smith };
        let t = Throat::of(f, None, hash(who.name()));
        println!("{} {t:?}", who.name());
        for (i, p) in gem_talk::pieces::pieces(who).iter().enumerate() {
            let raised = if p.readings.contains(&gem_talk::rules::Reading::Raised) { 0.8 } else { 0. };
            speaks(who.name(), i, &p.text, t.feels(Feels { raised, ..Feels::default() }).speaking(), (gem_talk::talk::takes(p.text.chars().count()) - gem_talk::talk::LEAD) as f32);
        }
    }
    for p in folk::PEOPLE.iter().chain([&folk::OUTFITTER]) {
        let t = Throat::of(gem_core::ether::figure(p.kind), None, hash(p.name)).speaking();
        println!("{} {t:?}", p.name);
        for (i, text) in p.voice_lines().collect::<std::collections::BTreeSet<_>>().into_iter().enumerate() { speaks(&format!("Yard{}", p.name), i, text, t, f32::MAX); }
    }
    println!("{said:.0} s of speech; one voice costs {:.2} % of a core", spent as f32 / said * 100.);
    std::fs::write(dir.join("list.tsv"), list).unwrap();
    // The same cries out of every body that has a head, and of whatever cries without one.
    let cries = |f: Figure| patches::every().any(|e| (0..5).any(|n| gem_audio::cry::of(e, n as f32).is_some_and(|c| c.2 == f)));
    for &f in Figure::ALL.iter().filter(|f| plan(**f).slots.iter().any(|s| s.zone == Zone::Head) || cries(**f)) {
        let t = Throat::of(f, None, 1);
        let mut out = vec![];
        for c in Sung::ALL { out.extend(alone(c, &t, SR, 3)); }
        save(dir, &format!("cries_{f:?}"), &both(&out));
    }
    // In a room, whole and hurt, bold and afraid.
    let bone = Throat::of(Figure::Bonehand, None, hash("Nine"));
    for (name, t) in [("whole", bone), ("afraid", bone.feels(Feels { afraid: 1., ..Feels::default() })), ("raised", bone.feels(Feels { raised: 1., ..Feels::default() })), ("full_of_holes", Throat { holes: 0.8, ..bone }), ("wet", Throat { wet: 0.5, ..bone }), ("all_ether", Throat { ether: 1., of: Stuff::Ether, ..bone }), ("of_iron", Throat { of: Stuff::Iron, rings: 0.44, ..bone })] {
        let mut a = Audio::new(SR, 7);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., room: room(1, 80.), ..Scene::empty() }));
        let mut out = vec![];
        a.apply(Cmd::Speech(Some((Speech { words: Words::new("Did you hear that? The count came out wrong. There were nine of us, by the door."), throat: t.speaking(), within: f32::MAX, starts: 1., elapsed: 0., x: 0., y: 0., over_menu: false }, HERE))));
        seconds(&mut a, &mut out, 7.);
        save(dir, &format!("room_nine_{name}"), &out);
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("a folder to write to"));
    std::fs::create_dir_all(&dir).unwrap();
    let want: Vec<String> = args.collect();
    let on = |k: &str| want.is_empty() || want.iter().any(|w| w == k);
    let base = Scene { live: true, music: 0., room: room(1, 80.), ..Scene::empty() };

    if on("voices") { voices(&dir); }
    if on("fx") {
        let mut variants: Vec<(String, Ev, f32, u8, f32)> = patches::every().map(|e| (format!("fx_{e:?}"), e, usual(e), 1, 1.)).collect();
        for on in [Stuff::Wood, Stuff::Stone, Stuff::Flesh, Stuff::Water, Stuff::Ember, Stuff::Bone, Stuff::Ice, Stuff::Clinker] { for (w, force) in [("walk", 0.35), ("run", 0.7)] { variants.push((format!("step_{on:?}_{w}"), Ev::Step, Touch { on, by: Stuff::Cloth, size: 0.4, force, ..Touch::default() }.pack(), 1, 1.)); } }
        for (i, w) in ["sword", "spear", "axe"].iter().enumerate() { variants.push((format!("swing_{w}"), Ev::Swing, i as f32, 1, 1.)); }
        for (i, w) in ["sword", "spear", "axe", "pistol", "blunderbuss"].iter().enumerate() { variants.push((format!("draw_{w}"), Ev::Draw, i as f32, 1, 1.)); if i > 2 { variants.push((format!("shoot_{w}"), Ev::Shoot, i as f32, 1, 1.)); } }
        for (w, n) in [("tick", 0.3), ("half", 0.6), ("full", 1.)] { variants.push((format!("clang_{w}"), Ev::Clang, n, 1, 1.)); }
        for (w, s) in [("water", Stuff::Water), ("blood", Stuff::Blood), ("oil", Stuff::Oil), ("slag", Stuff::Slag)] { for (q, much) in [("leak", 0.03), ("burst", 0.99)] { variants.push((format!("pour_{w}_{q}"), Ev::Pour, patches::much(s as usize as f32, much), 1, 1.)); } }
        for (w, on, state) in [("barrel", Stuff::Wood, State::Hollow), ("table", Stuff::Wood, State::Whole), ("pillar", Stuff::Stone, State::Whole), ("grate", Stuff::Iron, State::Whole)] { for (q, force) in [("nick", 0.3), ("lump", 1.)] { variants.push((format!("chip_{w}_{q}"), Ev::Chip, Touch { on, by: Stuff::Iron, state, force, ..Touch::default() }.pack(), 1, 1.)); } }
        for on in [Stuff::Stone, Stuff::Wood, Stuff::Iron, Stuff::Bone, Stuff::Gem, Stuff::Cloth] { for (q, size) in [("bit", 0.15), ("lump", 0.5), ("block", 0.95)] { variants.push((format!("lands_{on:?}_{q}"), Ev::PieceDown, Touch { on, by: Stuff::Stone, size, force: 0.6, ..Touch::default() }.pack(), 1, 1.)); } }
        for by in [Stuff::Water, Stuff::Oil, Stuff::Slag, Stuff::Clinker, Stuff::Ash] { variants.push((format!("lands_on_{by:?}"), Ev::PieceDown, Touch { on: Stuff::Stone, by, size: 0.6, force: 0.6, ..Touch::default() }.pack(), 1, 1.)); }
        for on in [Stuff::Wood, Stuff::Iron, Stuff::Stone] { for (q, size) in [("small", 0.5), ("big", 0.95)] { for (w, ev) in [("up", Ev::DoorOpen), ("down", Ev::DoorShut)] { variants.push((format!("door_{on:?}_{q}_{w}"), ev, Touch { on, by: Stuff::Stone, size, force: 0.5, ..Touch::default() }.pack(), 1, 1.)); } } }
        for on in [Stuff::Flesh, Stuff::Bone, Stuff::Iron, Stuff::Stone, Stuff::Wood, Stuff::Ice] { for (q, by, force) in [("sword", Stuff::Iron, 0.6), ("axe", Stuff::Iron, 0.9), ("fist", Stuff::Flesh, 0.3)] { variants.push((format!("hit_{on:?}_{q}"), Ev::Hit, Touch { on, by, size: 0.4, force, ..Touch::default() }.pack(), 1, 1.)); } }
        for on in [Stuff::Wood, Stuff::Iron, Stuff::Stone] { variants.push((format!("lid_{on:?}"), Ev::Chest, Touch { on, by: Stuff::Iron, size: 0.5, force: 0.5, ..Touch::default() }.pack(), 1, 1.)); }
        for (on, by) in [(Stuff::Stone, Stuff::Stone), (Stuff::Stone, Stuff::Wood), (Stuff::Iron, Stuff::Stone), (Stuff::Wood, Stuff::Wood)] { variants.push((format!("drag_{by:?}_on_{on:?}"), Ev::PieceDown, Touch { on, by, state: State::Dragged, size: 0.7, force: 0.3, ..Touch::default() }.pack(), 1, 1.)); }
        for (w, ev) in [("golem", Ev::Grind), ("clockwork", Ev::Ratchet), ("slime", Ev::Slosh), ("cinder", Ev::Seethe)] { for n in 0..5 { variants.push((format!("{w}_{n}"), ev, n as f32, 1, 1.)); } }
        for n in [0.2, 0.6, 1.] { variants.push((format!("iron_hums_{n}"), Ev::IronHums, n, 1, 1.)); }
        for n in [5., 40., 300.] { variants.push((format!("arc_{n}"), Ev::Arc, n, 1, 1.)); }
        for i in 0..=6 { variants.push((format!("gem_alarm{i}"), Ev::Gem, 1., 1, i as f32)); }
        for (name, ev, n, biome, alarm) in variants {
            let mut a = Audio::new(SR, 7);
            a.apply(Cmd::Scene(Scene { biome, alarm, ..base }));
            let mut out = vec![];
            seconds(&mut a, &mut out, 0.6);
            out.clear();
            for _ in 0..if matches!(ev, Ev::Step) { 4 } else { 1 } { if let Some(t) = gem_audio::cry::made(ev, n) { a.apply(Cmd::Throat(t)); } a.apply(Cmd::Play { ev, n, at: Place { ..HERE } }); seconds(&mut a, &mut out, if ev == Ev::Step { 0.35 } else { 3. }); }
            save(&dir, &name, &out);
        }
    }
    if on("fx") {
        // A purse filling, piece by piece; and the Warden, off to the left, taking it back.
        let mut a = Audio::new(SR, 7);
        let mut out = vec![];
        for i in 0..10 { a.apply(Cmd::Scene(Scene { ether: i as f32 / 9., ..base })); a.apply(Cmd::Play { ev: Ev::Unravel, n: 4., at: HERE }); seconds(&mut a, &mut out, 0.45); }
        for i in 0..6 { a.apply(Cmd::Scene(Scene { ether: 1. - i as f32 / 6., ..base })); a.apply(Cmd::Play { ev: Ev::Pull, n: 1.5, at: Place { gain: 0.8, pan: -0.85, cut: 9000., wet: 0.3, late: 0. } }); seconds(&mut a, &mut out, 0.4); }
        seconds(&mut a, &mut out, 1.);
        save(&dir, "ether_fills_and_goes", &out);
        // Runs of the same: what a fight, a burst pool and a row of barrels send.
        for (name, ev, n, gap, count) in [("run_clang", Ev::Clang, 0.8, 0.35, 10), ("run_quench", Ev::Quench, 1., 0.2, 40), ("run_pour", Ev::Pour, patches::much(Stuff::Water as usize as f32, 0.9), 0.12, 20), ("run_chip", Ev::Chip, usual(Ev::Chip), 0.4, 8)] {
            let mut a = Audio::new(SR, 7);
            a.apply(Cmd::Scene(base));
            let mut out = vec![];
            for _ in 0..count { a.apply(Cmd::Play { ev, n, at: HERE }); seconds(&mut a, &mut out, gap); }
            save(&dir, name, &out);
        }
        // Ten seconds of a stream, a handful at a time, as the game sends it.
        let mut a = Audio::new(SR, 7);
        let mut out = vec![];
        for i in 0..66 { a.apply(Cmd::Scene(Scene { ether: i as f32 / 66., ..base })); a.apply(Cmd::Play { ev: Ev::Unravel, n: 0.6, at: Place { gain: 0.8, pan: 0.3, cut: 20000., wet: 0.25, late: 0. } }); seconds(&mut a, &mut out, 0.15); }
        seconds(&mut a, &mut out, 1.);
        save(&dir, "ether_stream", &out);
    }
    if on("falls") {
        let lab = |x: f32, y: f32| { let mut w = World::lab(5); w.mobs.clear(); w.step(&Input::default()); w.events.clear(); (w.player.x, w.player.y, w.player.face) = (x, y, 0.); w };
        // Cut through at eye height, blow by blow, and then a step back.
        let mut w = lab(7.3, 7.5);
        w.lab_pillar(8.5, 7.5);
        let mut down = false;
        staged(&dir, "fall_pillar_cut", w, 24., |w, i| { down |= w.lost.iter().any(|l| l.shard.as_ref().is_some_and(|s| s.mass > 1200.)); if down && w.player.x > 5. { w.player.x -= 0.05; } Input { aim: Some(0.), attack: !down && i % 60 == 0, ..Default::default() } });
        for (name, n) in [("fall_pillar_blown", 1), ("fall_four_pillars", 4)] {
            let mut w = lab(4.5, 7.5);
            for (x, y) in [(7.5, 6.5), (9.5, 6.5), (7.5, 8.5), (9.5, 8.5)].into_iter().take(n) { w.lab_pillar(x, y); }
            w.lab_bomb(8.5, 7.5);
            staged(&dir, name, w, 12., |_, _| Input { aim: Some(0.), ..Default::default() });
        }
        // One of each, by itself, in front of you.
        for kind in [ThingKind::Barrel, ThingKind::Crate, ThingKind::Table, ThingKind::Shelf, ThingKind::Urn, ThingKind::Statue, ThingKind::Pillar, ThingKind::Brazier] {
            let mut w = lab(6.7, 7.5);
            let t = w.floor.add_thing(kind, 8.5, 7.5, 0).id;
            staged(&dir, &format!("fall_{kind:?}").to_lowercase(), w, 4., |w, i| { if i == 15 { w.lab_break(t); } Input { aim: Some(0.), ..Default::default() } });
        }
        // The same pillar, onto what is wet and what burns.
        for (name, s) in [("fall_into_water", Stuff::Water), ("fall_into_slag", Stuff::Slag)] {
            let mut w = lab(4.5, 7.5);
            for y in 5..10 { for x in 6..13 { for _ in 0..3 { w.lab_pour(s, x as f32 + 0.5, y as f32 + 0.5); } } }
            let t = w.floor.add_thing(ThingKind::Statue, 8.5, 7.5, 0).id;
            staged(&dir, name, w, 5., |w, i| { if i == 60 { w.lab_break(t); } Input { aim: Some(0.), ..Default::default() } });
        }
        // A cracked wall worn down, blow after blow, with time between them to hear what it says.
        let (w, a) = { let w = World::lab_weak(3); let a = w.player.face; (w, a) };
        staged(&dir, "fall_wall", w, 30., |w, i| Input { aim: Some(a), attack: !w.building.weak.is_empty() && i % 90 == 0, ..Default::default() });
        // One of each stuff comes apart, small and big; and the same over nothing.
        for on in [Stuff::Wood, Stuff::Stone, Stuff::Bone, Stuff::Ice, Stuff::Gem] { for (q, size, state) in [("small", 0.3, State::Whole), ("big", 0.95, State::Whole), ("floor", 0.9, State::Hollow)] {
            let mut a = Audio::new(SR, 7);
            a.apply(Cmd::Scene(base));
            let mut out = vec![];
            a.apply(Cmd::Play { ev: Ev::ComesApart, n: Touch { on, state, size, force: 0.35 + 0.65 * size, ..Touch::default() }.pack(), at: HERE });
            seconds(&mut a, &mut out, 3.);
            save(&dir, &format!("apart_{on:?}_{q}").to_lowercase(), &out);
        } }
        // A pillar goes over onto a floor with nothing under it: of boards that hold, of boards that go, and of flags.
        for (name, floor, goes) in [("pillar_on_boards_that_hold", Stuff::Wood, false), ("pillar_on_boards", Stuff::Wood, true), ("pillar_on_flags", Stuff::Stone, true)] {
            let mut a = Audio::new(SR, 7);
            a.apply(Cmd::Scene(base));
            let (mut out, mut most) = (vec![], 0);
            let stone = Touch { on: Stuff::Stone, by: floor, state: State::Hollow, size: 0.95, force: 0.6, mail: 0. };
            let mut then = |a: &mut Audio, all: &[(Ev, Touch)], secs: f32| { for (ev, t) in all { a.apply(Cmd::Play { ev: *ev, n: t.pack(), at: HERE }); } for _ in 0..(secs * 50.) as usize { seconds(a, &mut out, 0.02); most = most.max(a.sounding().0); } };
            then(&mut a, &[(Ev::PillarGives, Touch { on: Stuff::Stone, by: Stuff::Stone, size: 0.8, force: 1. / gem_audio::touch::GIVES, ..Touch::default() })], 1.);
            then(&mut a, &[(Ev::PieceDown, stone), (Ev::ComesApart, Touch { state: State::Whole, by: floor, force: 0.5, ..stone })], 0.04);
            if goes { then(&mut a, &[(Ev::GroundGives, Touch { on: floor, size: 0.9, force: 1., ..stone })], 0.5); }
            then(&mut a, &[(Ev::PieceDown, Touch { by: if goes { Stuff::Stone } else { floor }, state: if goes { State::Whole } else { State::Hollow }, size: 0.6, force: 0.55, ..stone })], 0.2);
            then(&mut a, &[(Ev::PieceDown, Touch { by: if goes { Stuff::Stone } else { floor }, state: State::Whole, size: 0.4, force: 0.4, ..stone })], 3.5);
            save(&dir, name, &out);
            println!("    {name}: most voices {most}");
        }
        // A roof that warned, and holds.
        {
            let mut a = Audio::new(SR, 7);
            a.apply(Cmd::Scene(base));
            let mut out = vec![];
            for (ev, force, secs) in [(Ev::Creak, 1.2 / gem_audio::touch::GIVES, 2.), (Ev::Holds, 0.5, 3.)] { a.apply(Cmd::Play { ev, n: Touch { on: Stuff::Stone, by: Stuff::Stone, size: 0.9, force, ..Touch::default() }.pack(), at: HERE }); seconds(&mut a, &mut out, secs); }
            save(&dir, "roof_warns_and_holds", &out);
        }
        // What it says on its way: five stuffs, each further and further gone.
        for s in [Stuff::Wood, Stuff::Iron, Stuff::Stone, Stuff::Gem, Stuff::Ice] {
            let mut a = Audio::new(SR, 7);
            a.apply(Cmd::Scene(base));
            let mut out = vec![];
            for gone in [0.4, 0.6, 0.8, 0.95] { a.apply(Cmd::Play { ev: Ev::Groan, n: Touch { on: s, by: Stuff::Stone, force: gone, ..Touch::default() }.pack(), at: HERE }); seconds(&mut a, &mut out, 2.); }
            save(&dir, &format!("groan_{s:?}").to_lowercase(), &out);
        }
    }
    if on("chops") {
        // A beam of each stuff with a hand's breadth less of it at every stroke: what it rings at follows from what is left.
        for of in [Stuff::Wood, Stuff::Stone, Stuff::Iron, Stuff::Bone, Stuff::Ice, Stuff::Gold] {
            let (mut a, mut out) = (Audio::new(SR, 7), vec![]);
            a.apply(Cmd::Scene(base));
            for k in 0..8 {
                let f = gem_audio::rings::form(&gem_core::bulk::Bulk { at: 0.08, ..gem_core::bulk::Bulk::block(of, [1.3 - 0.15 * k as f32, 0.17, 0.085]) });
                println!("    {of:?} {:.2} long: {:.0} Hz, then {:?}", 1.3 - 0.15 * k as f32, f.f, f.parts.iter().filter(|p| p.1 > 0.05).map(|p| (p.0 * f.f) as u32).collect::<Vec<_>>());
                a.apply(Cmd::Form(f));
                a.apply(Cmd::Play { ev: Ev::PieceDown, n: Touch { on: of, by: Stuff::Stone, size: 0.4, force: 0.6, ..Touch::default() }.pack(), at: HERE });
                seconds(&mut a, &mut out, 0.55);
            }
            seconds(&mut a, &mut out, 1.);
            save(&dir, &format!("beam_{of:?}").to_lowercase(), &out);
        }
        // Somebody with a sword goes at one of each until nothing is left of it.
        for kind in [ThingKind::Barrel, ThingKind::Crate, ThingKind::Table, ThingKind::Urn, ThingKind::Statue] {
            let mut w = World::lab(5);
            w.mobs.clear();
            (w.player.x, w.player.y) = (6.5, 7.5);
            w.lab_rest(kind, 7.4, 7.5);
            staged(&dir, &format!("chop_{kind:?}").to_lowercase(), w, 9., |_, i| Input { aim: Some(0.), pitch: [-0.1, -0.35, -0.55, 0.1][(i / 45 % 4) as usize], mx: if i % 45 > 34 { 0.4 } else { 0. }, attack: i % 45 == 20, ..Default::default() });
        }
        for kind in [MobKind::Bonehand, MobKind::Slime, MobKind::Golem] {
            let mut w = World::lab(5);
            w.mobs.clear();
            (w.player.x, w.player.y) = (6.5, 7.5);
            w.lab_beast(kind, 7.7, 7.5);
            staged(&dir, &format!("fight_{kind:?}").to_lowercase(), w, 9., |_, i| Input { aim: Some(0.), pitch: [-0.1, -0.35, -0.55, 0.1][(i / 45 % 4) as usize], mx: if i % 45 > 34 { 0.4 } else { 0. }, attack: i % 45 == 20, ..Default::default() });
        }
    }
    if on("pour") {
        for (kind, name, s) in [(0, "boot", 1.2), (1, "menu", 0.15), (2, "descend", 1.), (3, "floor", 1.), (4, "pause", 0.18), (5, "death", 1.2), (6, "victory", 1.2)] {
            let mut a = Audio::new(SR, 7);
            a.apply(Cmd::Scene(base));
            let mut out = vec![];
            seconds(&mut a, &mut out, 0.6);
            out.clear();
            a.apply(Cmd::Pour(kind, s));
            if kind == 4 { a.apply(Cmd::Scene(Scene { paused: true, ..base })); seconds(&mut a, &mut out, 1.5); a.apply(Cmd::Pour(4, s)); a.apply(Cmd::Scene(base)); }
            seconds(&mut a, &mut out, 3.);
            save(&dir, &format!("pour_{name}"), &out);
        }
        // A whole evening of screens, with the music running on through them.
        let mut a = Audio::new(SR, 7);
        let mut out = vec![];
        for (piece, pour, s, len) in [(Piece::Title, 0, 1.2, 9.), (Piece::Title, 1, 0.15, 3.), (Piece::Floor(1), 2, 1., 12.), (Piece::Floor(2), 3, 1., 12.), (Piece::Lost, 5, 1.2, 8.)] {
            a.apply(Cmd::Scene(Scene { music: 1., cue: Cue { piece, tension: 0.2, chase: false, fight: false, rage: false }, ..base }));
            a.apply(Cmd::Pour(pour, s));
            seconds(&mut a, &mut out, len);
        }
        save(&dir, "pour_all_with_music", &out);
    }
    if on("held") {
        for h in ALL {
            let mut a = Audio::new(SR, 7);
            let mut out = vec![];
            // Up through its range, and away.
            for i in 0..60 {
                let mut held = [OFF; HUMS];
                if i < 50 { held[h as usize] = Level { gain: if h as usize == 0 { 0.42 } else { 0.6 }, x: if h as usize == 0 { (i / 9) as f32 } else { i as f32 / 50. }, ..OFF }; }
                a.apply(Cmd::Scene(Scene { held, ..base }));
                seconds(&mut a, &mut out, 0.2);
            }
            save(&dir, &format!("held_{h:?}"), &out);
        }
    }
    if on("music") {
        let cue = |piece, tension, chase, rage| Cue { piece, tension, chase, fight: false, rage };
        let mut states = vec![("title", cue(Piece::Title, 0., false, false), 86.), ("boss", cue(Piece::Boss, 0.5, false, false), 50.), ("boss_rage", cue(Piece::Boss, 0.8, false, true), 40.), ("won", cue(Piece::Won, 0., false, false), 32.), ("lost", cue(Piece::Lost, 0., false, false), 40.), ("hush", cue(Piece::Hush, 0., false, false), 14.)];
        for d in 1..=3u8 { for (n, t) in [("calm", 0.), ("uneasy", 0.45), ("awake", 0.95)] { states.push((Box::leak(format!("floor{d}_{n}").into_boxed_str()), cue(Piece::Floor(d), t, false, false), if t == 0. { 72. } else { 40. })); } }
        for (name, c, len) in states {
            let mut a = Audio::new(SR, 11);
            let mut out = vec![];
            a.apply(Cmd::Scene(Scene { cue: c, music: 1., ..base }));
            seconds(&mut a, &mut out, len);
            save(&dir, &format!("music_{name}"), &out);
        }
        let mut a = Audio::new(SR, 11);
        let mut out = vec![];
        for (t, chase, len) in [(0.3, false, 13.), (0.6, true, 34.), (0.5, false, 14.)] { a.apply(Cmd::Scene(Scene { cue: cue(Piece::Floor(1), t, chase, false), music: 1., ..base })); seconds(&mut a, &mut out, len); }
        save(&dir, "music_chase_and_away", &out);
        let mut a = Audio::new(SR, 11);
        let mut out = vec![];
        for (fight, len) in [(false, 10.), (true, 20.), (false, 10.)] { a.apply(Cmd::Scene(Scene { cue: Cue { piece: Piece::Floor(1), tension: 0.3, chase: false, fight, rage: false }, music: 1., ..base })); seconds(&mut a, &mut out, len); }
        save(&dir, "music_brawl", &out);
    }
    if on("run") {
        for (seed, name) in [(3, "run_a"), (12, "run_b")] {
            let (mut w, mut bot, mut rec) = (World::new(seed, Delver::Vagrant), Bot::new(true), Recorder::new(SR as u32, 5));
            let (mut out, mut most, mut log) = (vec![], 0, String::new());
            for i in 0..60 * 150 {
                if matches!(w.phase, Phase::Won | Phase::Lost) && w.phase_t > 8. { break; }
                let input = bot.play(&w);
                w.step(&input);
                let events = std::mem::take(&mut w.events);
                for e in &events { if e.kind != Ev::Step { log += &format!("{:.2} {:?} {:.2}\n", i as f32 * DT, e.kind, e.n); } }
                rec.frame(Some(&w), View { yaw: w.player.face, pitch: 0. }, &events, false, 1., 1., DT, &mut out);
                let v = rec.audio().sounding();
                most = most.max(v.0 + v.1 + v.2);
            }
            save(&dir, name, &out);
            std::fs::write(dir.join(format!("{name}.txt")), log).unwrap();
            println!("  most voices at once {most}");
        }
    }
    if on("headroom") {
        // Where the mix stands before the limiter over whole runs, and what was sounding when the limiter acted.
        let mut blame: std::collections::BTreeMap<String, u32> = Default::default();
        let rate = cycle_rate();
        let mut cost = vec![];
        for seed in 1..=8 {
            let (mut w, mut bot, mut rec) = (World::new(seed, Delver::Vagrant), Bot::new(true), Recorder::new(SR as u32, 5));
            let (mut out, mut loudest, mut pressed, mut frames, mut peaks) = (vec![], 0f32, 0, 0, vec![]);
            let mut recent: std::collections::VecDeque<Vec<Ev>> = Default::default();
            for _ in 0..60 * 150 {
                if matches!(w.phase, Phase::Won | Phase::Lost) && w.phase_t > 8. { break; }
                let input = bot.play(&w);
                w.step(&input);
                let events = std::mem::take(&mut w.events);
                recent.push_back(events.iter().map(|e| e.kind).filter(|k| !matches!(k, Ev::Step | Ev::Grain)).collect());
                if recent.len() > 20 { recent.pop_front(); }
                let t = ticks();
                rec.frame(Some(&w), View { yaw: w.player.face, pitch: 0. }, &events, false, 1., 1., DT, &mut out);
                cost.push((ticks() - t) / rate);
                out.clear();
                let (l, p) = rec.meter();
                loudest = loudest.max(l);
                peaks.push(l);
                frames += 1;
                if p > 0 { pressed += 1; let mut seen: Vec<Ev> = recent.iter().flatten().copied().collect(); seen.sort_by_key(|e| *e as u8); seen.dedup(); for e in seen { *blame.entry(format!("{e:?}")).or_default() += 1; } }
            }
            peaks.sort_by(f32::total_cmp);
            let db = |f: f64| 20. * peaks[((peaks.len() - 1) as f64 * f) as usize].max(1e-6).log10();
            println!("seed {seed}: loudest before the limiter {:.1} dB (99.9th {:.1}, 99th {:.1}, median {:.1}), limiter in {pressed} of {frames} frames", 20. * loudest.log10(), db(0.999), db(0.99), db(0.5));
        }
        // Each alone, right here, over a floor's music: the loudest it makes the mix before the limiter.
        let mut alone: Vec<(f32, Ev)> = patches::every().map(|ev| {
            let mut a = Audio::new(SR, 7);
            a.apply(Cmd::Scene(Scene { music: 1., cue: Cue { piece: Piece::Floor(1), tension: 0.3, chase: false, fight: false, rage: false }, ..base }));
            let mut out = vec![];
            seconds(&mut a, &mut out, 2.);
            a.meter();
            a.apply(Cmd::Play { ev, n: 1., at: HERE });
            seconds(&mut a, &mut out, 2.);
            (20. * a.meter().0.log10(), ev)
        }).collect();
        alone.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("loudest alone: {:?}", alone.iter().take(16).map(|(d, e)| format!("{e:?} {d:.1}")).collect::<Vec<_>>());
        // What the sound costs while the bot plays: the whole, and the worst second of all the runs.
        let mut worst: Vec<f64> = cost.chunks(60).map(|c| c.iter().sum::<f64>()).collect();
        worst.sort_by(f64::total_cmp);
        println!("bot runs: sound takes {:.2}% of a core overall; seconds at the 90th {:.2}%, 99th {:.2}%, worst {:.2}%", cost.iter().sum::<f64>() / (cost.len() as f64 * DT as f64) * 100., worst[worst.len() * 9 / 10] * 100., worst[worst.len() * 99 / 100] * 100., worst[worst.len() - 1] * 100.);
        let mut b: Vec<_> = blame.into_iter().collect();
        b.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("sounding within a third of a second before the limiter acted, by frames: {:?}", &b[..b.len().min(14)]);
    }
    if on("grains") {
        // The game's side: sixteen thousand loose grains, as many as there may be, round the player.
        let mut w = World::new(5, Delver::Vagrant);
        let mut bot = Bot::new(true);
        while w.grains.is_empty() { let i = bot.play(&w); w.step(&i); w.events.clear(); }
        let g = w.grains[0];
        let mut dice = gem_audio::dsp::Dice::new(3);
        use gem_core::ether::Mind;
        w.grains = (0..16_000).map(|i| { let mut c = g; c.x = w.player.x + dice.bi() * 14.; c.y = w.player.y + dice.bi() * 14.; c.mind = [Mind::Lie, Mind::Creep, Mind::Fly, Mind::Lie][i % 4]; c.t = dice.unit() * 0.3; c }).collect();
        let mut ears = gem_audio::Ears::default();
        gem_audio::listen(&w, View::default(), &mut ears, DT);
        let rate = cycle_rate();
        let mut each = vec![];
        let mut round = vec![];
        for i in 0..1200 { let t = ticks(); ears.sift(&w); let us = (ticks() - t) / rate * 1e6; if i % 12 == 11 { round.push(us) } else { each.push(us) } }
        round.sort_by(f64::total_cmp);
        let mut whole = vec![];
        for _ in 0..200 { let t = ticks(); ears.sift_all(&w); whole.push((ticks() - t) / rate * 1e6); }
        each.sort_by(f64::total_cmp);
        whole.sort_by(f64::total_cmp);
        let q = |v: &[f64], f: f64| v[((v.len() - 1) as f64 * f) as usize];
        println!("the grains' share of a frame, with 16000, in microseconds: slices median {:.1} 95th {:.1}; the frame a round ends median {:.1} 95th {:.1}; a whole round at once, as before, median {:.1}", q(&each, 0.5), q(&each, 0.95), q(&round, 0.5), q(&round, 0.95), q(&whole, 0.5));
    }
    if on("speed") {
        let time = |name: &str, scene: Scene, every: f32| {
            let mut a = Audio::new(SR, 5);
            a.apply(Cmd::Scene(scene));
            let mut b = vec![0.; 480 * 2];
            let evs: Vec<Ev> = patches::every().collect();
            let t = spent();
            let (mut on, mut slow) = (0, 0);
            for i in 0..6000 {
                if every > 0. && (i as f32 % (every * 100.)) < 1. { a.apply(Cmd::Play { ev: evs[i / 7 % evs.len()], n: 1., at: HERE }); }
                a.render(&mut b);
                if i % 10 == 0 { on += a.sounding().0; slow += a.slow(); }
            }
            let s = spent() - t;
            if on > 0 { println!("    effects at half rate: {:.0}% of the voices sounding", slow as f32 / on as f32 * 100.); }
            #[cfg(feature = "prof")]
            { let p = gem_audio::mixer::prof::take().map(|x| x * s as f64 / 60. * 100.); println!("    fx {:.2} held {:.2} room {:.2} ui {:.2} score {:.2} echo {:.2} hall {:.2} mix {:.2}  (% of a core, by the thread's cycles)", p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]); }
            let v = a.sounding();
            println!("    voices at the end: fx {} ui {} music {}", v.0, v.1, v.2);
            println!("{name:<28} {:>6.0} x real time, {:.2}% of a core", 60. / s, s / 60. * 100.);
        };
        let mut all = [OFF; HUMS];
        all.fill(Level { gain: 0.5, x: 0.7, ..OFF });
        let mut few = all;
        for (h, l) in few.iter_mut().enumerate() { if ![0, 1, 2, 3, 14, 15].contains(&h) { *l = OFF; } }
        let c = |piece, tension, chase| Cue { piece, tension, chase, fight: false, rage: false };
        // How fast this machine is right now: a chain of a billion additions is four billion cycles.
        let t = spent();
        let mut x = 1f32;
        for i in 0..1_000_000_000u32 { x += std::hint::black_box(i & 1) as f32; }
        println!("(at an effective {:.1} GHz{})", 4. / (spent() - t), if x > 0. { "" } else { "!" });
        time("silence, halls only", Scene { ..base }, 0.);
        time("held only", Scene { held: few, ..base }, 0.);
        let mut ether = few;
        for h in [21, 22, 23, 24, 25, 26] { ether[h] = all[h]; }
        time("ether: fire, crawl, husk", Scene { held: ether, ..base }, 0.);
        time("music only", Scene { music: 1., cue: c(Piece::Floor(1), 0.2, false), ..base }, 0.);
        time("quiet floor", Scene { held: few, music: 1., cue: c(Piece::Floor(1), 0.2, false), ..base }, 0.35);
        time("chase", Scene { held: few, music: 1., cue: c(Piece::Floor(1), 0.9, true), ..base }, 0.2);
        time("everything at once", Scene { held: all, music: 1., cue: c(Piece::Boss, 1., false), ..base }, 0.03);
    }
}
