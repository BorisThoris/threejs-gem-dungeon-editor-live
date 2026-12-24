//! Filmstrips of the ether: every way one picture pours into the next, and every kind of mote, without a window.
//!
//!   cargo run --release -p gem_render --example ether -- <out-dir> [name...] [--size 640x360] [--weak] [--prove] [--bench] [--motes]
//!
//! `--prove` checks that a pour begins as exactly the old picture and ends as exactly the new one. Refuses to draw on
//! anything but the RTX 3090.

use gem_core::map::{MobKind, ThingKind};
use gem_core::*;
use gem_matter::{Figure, plan};
use gem_render::Renderer;
use gem_ui::{Ctx, Device, Press, Settings, Ui, UiFrame};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

fn wait<T>(f: impl Future<Output = T>) -> T {
    let mut f = pin!(f);
    loop { if let Poll::Ready(v) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return v; } std::thread::yield_now(); }
}
fn save(path: &std::path::Path, (w, h, px): (u32, u32, &[u8])) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(px).unwrap();
}

/// Processor cycles this thread has had, so that a busy machine does not count against us. The clock here runs at 2.9 GHz.
#[cfg(windows)]
fn cycles() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetCurrentThread() -> isize; fn QueryThreadCycleTime(thread: isize, cycles: *mut u64) -> i32; }
    let mut n = 0;
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut n) };
    n
}
#[cfg(not(windows))]
fn cycles() -> u64 { std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap().as_nanos() as u64 * 29 / 10 }

/// A game reduced to what the ether looks at.
struct Stage { r: Renderer, ui: Ui, out: UiFrame, set: Settings, world: Option<World>, paused: bool, pitch: f32, time: f32 }
impl Stage {
    fn new(w: u32, h: u32) -> Stage {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = wgpu::Backends::DX12;
        d.flags = wgpu::InstanceFlags::empty();
        let atlas = gem_art::Atlas::load();
        let ui = Ui::new(&atlas);
        let (sw, sh, px) = Ui::sheet();
        let r = wait(Renderer::with_atlas(&wgpu::Instance::new(d), None, w, h, (sw, sh, &px), atlas)).unwrap();
        assert!(r.info().contains("NVIDIA") && r.info().contains("3090"), "only the RTX 3090 may draw this: {}", r.info());
        Stage { r, ui, out: UiFrame::default(), set: Settings::default(), world: None, paused: false, pitch: 0., time: 0. }
    }
    /// Back at the title, with the last pour over. Making a new renderer takes far longer.
    fn afresh(&mut self) {
        self.r.hold(None);
        (self.ui, self.world, self.paused, self.set.calm) = (Ui::new(&gem_art::Atlas::load()), None, false, false);
        self.rest(1.5);
    }
    fn frame(&mut self, dt: f32, press: Press, events: &[Event]) {
        self.time += dt;
        if let Some(w) = &self.world { self.ui.events(w, events); }
        let view = self.world.as_ref().map_or(View::default(), |w| View { yaw: w.player.face, pitch: self.pitch });
        let (w, h) = self.r.ui_size(self.set.ui_scale);
        let r = &self.r;
        let records = Records::default();
        let ctx = Ctx { speech: None, w, h, time: self.time, dt, press, device: Device::Keyboard, world: self.world.as_ref(), paused: self.paused, view, records: &records, can_resume: false, panel: None, tools: false, version: "", key_name: &|_| "K".into(), to_screen: &|x, y, h| r.to_ui(x, y, h), can_exit: true };
        self.ui.frame(&ctx, &mut self.set, &mut self.out);
        self.r.frame(self.world.as_ref(), view, 1., dt, events, &self.out, &self.set).unwrap();
    }
    fn rest(&mut self, seconds: f32) { for _ in 0..(seconds * 60.) as u32 { self.frame(1. / 60., Press::default(), &[]); } }
    /// One step of the world, seen.
    fn step(&mut self, i: &Input) {
        let events = self.world.as_mut().map(|w| { w.step(i); w.player.lives = w.player.lives.max(2); std::mem::take(&mut w.events) }).unwrap_or_default();
        self.frame(1. / 60., Press::default(), &events);
    }
}
fn hold(s: &Stage) -> Input { Input { aim: s.world.as_ref().map(|w| w.player.face), ..Input::default() } }

/// A lit room with a clear line in front of the eye.
fn dungeon(seed: u32) -> World {
    let mut w = World::new(seed, Delver::Vagrant);
    let has = |w: &World, r: usize| w.floor.things.iter().filter(|t| t.room == r && t.kind == ThingKind::Torch).count() as i32;
    let r = (0..w.floor.rooms.len()).filter(|&r| r != w.floor.exit_room).max_by_key(|&r| has(&w, r) * 4 + w.floor.rooms[r].w.min(10)).unwrap();
    let q = &w.floor.rooms[r];
    let (y, x) = (q.y..q.y + q.h).flat_map(|y| (q.x..q.x + q.w - 5).map(move |x| (y, x))).max_by_key(|&(y, x)| (0..6).take_while(|i| { let k = w.floor.idx((x + i) as f32 + 0.5, y as f32 + 0.5); w.floor.flags[k] & gem_core::map::SOLID == 0 && w.floor.tiles[k].open() }).count() as i32 * 10 - (y - q.y - q.h / 2).abs()).unwrap();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face) = (x as f32 + 0.5, y as f32 + 0.5, x as f32 + 0.5, y as f32 + 0.5, 0.);
    (p.ether, p.gems, p.safe_until) = (46., 12, 1e9);
    for m in &mut w.mobs { m.gone = true; }
    for _ in 0..3 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
    w.events.clear();
    w
}
/// Somebody straight ahead.
fn meet(w: &mut World, kind: MobKind, far: f32) {
    let (x, y) = (w.player.x + far, w.player.y);
    let i = w.mobs.iter().position(|m| m.kind == kind).unwrap_or(0);
    let m = &mut w.mobs[i];
    (m.kind, m.x, m.y, m.px, m.py, m.h, m.face, m.gone, m.mode, m.t, m.body, m.hp, m.max_hp) = (kind, x, y, x, y, 0., 3.1, false, Mode::Chase, 0., Default::default(), 6, 6);
}

/// Draws the first picture, and sets up what turns it into the second: the world, or the button handed back.
fn pour(s: &mut Stage, name: &str) -> Press {
    match name {
        "boot" => {}
        "condense" => { s.rest(1.6); s.frame(1. / 60., Press { down: true, ..Default::default() }, &[]); s.rest(0.3); return Press { accept: true, ..Default::default() }; }
        "descend" => { s.rest(1.6); s.world = Some(dungeon(7)); }
        "sag" | "unsag" => { s.world = Some(dungeon(7)); s.paused = name == "unsag"; s.rest(1.6); s.paused = !s.paused; }
        "drain" | "well" => { s.world = Some(dungeon(7)); if name == "well" { s.world.as_mut().unwrap().phase = Phase::Descend; } s.rest(2.2); let w = s.world.as_mut().unwrap(); w.phase = if name == "well" { Phase::Play } else { Phase::Descend }; }
        "bleed" | "rise" | "fade" => { s.world = Some(dungeon(7)); s.set.calm = name == "fade"; meet(s.world.as_mut().unwrap(), MobKind::Warden, 3.); s.rest(1.6); s.world.as_mut().unwrap().phase = if name == "rise" { Phase::Won } else { Phase::Lost }; }
        _ => panic!("no pour called {name}"),
    }
    Press::default()
}
const POURS: [&str; 10] = ["boot", "condense", "descend", "sag", "unsag", "drain", "well", "bleed", "rise", "fade"];

/// Runs up to the moment, and hands back what happens in it. The world goes on by itself after that when `live`.
fn happen(s: &mut Stage, name: &str) -> Option<(Vec<Event>, bool)> {
    let mut w = dungeon(7);
    let (x, y) = (w.player.x, w.player.y);
    let ev = |kind, far: f32, n| Event { kind, x: x + far, y, n, ..Default::default() };
    let at = |s: &mut Stage, w: World| { s.world = Some(w); s.rest(1.5); };
    Some(match name {
        "slash" | "warden" | "shot" => {
            let kind = if name == "warden" { MobKind::Warden } else { MobKind::Bonehand };
            meet(&mut w, kind, if name == "shot" { 3. } else { 1.5 });
            if name == "shot" { w.equip(Weapon::Pistol); w.player.charges = 5; }
            at(s, w);
            let mut i = hold(s); i.attack = true;
            s.step(&i);
            for _ in 0..60 { if s.world.as_ref().unwrap().grains.is_empty() { let i = hold(s); s.step(&i); } }
            (vec![], true)
        }
        // A whole creature through the glass at once, or a gem's worth, or what the Warden draws out in a third of a second.
        "unravel" | "gem" => {
            at(s, w);
            let (f, to, far) = if name == "gem" { (Figure::Gem, 1., 2.) } else { (Figure::Bonehand, 0., 2.6) };
            let p = plan(f);
            (p.slots.iter().step_by(p.slots.len().div_ceil(400)).map(|q| Event { h: 0.4 + q.at.2, y: y + q.at.1, cells: u32::from_be_bytes([0, q.rgb[0], q.rgb[1], q.rgb[2]]) as u64, ..ev(Ev::Grain, far, to) }).collect(), false)
        }
        "pull" => { meet(&mut w, MobKind::Warden, 3.2); at(s, w); (vec![Event { h: 1.4, cells: 0x78f0dc, ..ev(Ev::Grain, 3.2, 2.) }; 20], false) }
        "letgo" => { meet(&mut w, MobKind::Warden, 3.2); at(s, w); (vec![Event { h: 1.6, mob: Some(MobKind::Warden), ..ev(Ev::Unravel, 3.2, 30.) }], false) }
        "hurt" => { meet(&mut w, MobKind::Bonehand, 1.8); at(s, w); (vec![ev(Ev::Hurt, 0., 2.)], false) }
        "buy" => { at(s, w); (vec![ev(Ev::Buy, 0., 3.)], false) }
        "ethershot" => { at(s, w); (vec![ev(Ev::EtherShot, 0., 10.), ev(Ev::Shoot, 0., 3.)], false) }
        "heal" => { at(s, w); (vec![ev(Ev::Heal, 0., 1.)], false) }
        "wall" => { at(s, w); (vec![ev(Ev::WallOpen, 3., 0.)], false) }
        // The swarm: what burns, breaks and blows up.
        "fire" => { for k in 0..3 { w.fires.push(Fire { x: (x + 2.) as i32 + k % 2, y: y as i32 - 1 + k, heat: 1., fuel: 99. }); } at(s, w); (vec![], false) }
        "burn" => { meet(&mut w, MobKind::Bonehand, 2.4); w.mobs.iter_mut().find(|m| !m.gone).unwrap().body.hot = 90; at(s, w); (vec![], false) }
        "blade" => { w.player.blade_lit_until = 1e9; at(s, w); (vec![], false) }
        "boom" => { at(s, w); (vec![ev(Ev::Boom, 3.5, 1.5)], false) }
        "puff" => { at(s, w); (vec![ev(Ev::Shoot, 0., 3.), Event { h: 1.2, ..ev(Ev::Puff, 3., 1.) }], false) }
        "smash" => { at(s, w); (vec![Event { cells: Figure::Barrel as u64 + 1, ..ev(Ev::Smash, 2.2, 0.) }], false) }
        _ => return None,
    })
}
const MOTES: [&str; 18] = ["slash", "warden", "shot", "unravel", "gem", "pull", "letgo", "hurt", "buy", "ethershot", "heal", "wall", "fire", "burn", "blade", "boom", "puff", "smash"];

/// Pictures side by side, `across` to a row.
struct Strip { w: u32, h: u32, cells: Vec<Vec<u8>> }
impl Strip {
    fn take(&mut self, r: &mut Renderer) { let (w, h, px) = r.read_pixels(); (self.w, self.h) = (w, h); self.cells.push(px); }
    fn save(&self, path: &std::path::Path, across: u32) {
        let (w, h) = (self.w * across, self.h * (self.cells.len() as u32).div_ceil(across));
        let mut out = vec![0; (w * h * 4) as usize];
        for (i, c) in self.cells.iter().enumerate() { for y in 0..self.h {
            let (x0, y0) = (i as u32 % across * self.w, i as u32 / across * self.h + y);
            let (a, b, n) = ((y * self.w * 4) as usize, ((y0 * w + x0) * 4) as usize, (self.w * 4) as usize);
            out[b..b + n].copy_from_slice(&c[a..a + n]);
        } }
        save(path, (w, h, &out));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |k: &str| args.iter().any(|a| a == k);
    let size = args.iter().position(|a| a == "--size").map_or("640x360", |i| &args[i + 1]);
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
    let out = std::path::PathBuf::from(&args[0]);
    std::fs::create_dir_all(&out).unwrap();
    let asked: Vec<&str> = args[1..].iter().take_while(|a| !a.starts_with("--")).map(|s| s.as_str()).collect();
    let names: Vec<&str> = POURS.into_iter().chain(MOTES).filter(|n| asked.is_empty() || asked.contains(n)).filter(|n| POURS.contains(n) || !flag("--prove") && !flag("--bench")).collect();
    let mut s = Stage::new(w, h);
    s.set.touch_controls = flag("--weak");
    if flag("--motes") { return motes(&mut s); }
    if flag("--swarm") { return swarm(&mut s); }
    for name in names {
        if name != "boot" { s.afresh(); }
        let mut strip = Strip { w: 0, h: 0, cells: vec![] };
        if POURS.contains(&name) {
            if flag("--prove") { prove(&mut s, name); continue; }
            if flag("--bench") { bench(&mut s, name); continue; }
            // Each picture at the same share of its own length.
            let mut press = pour(&mut s, name);
            for u in [0.12, 0.25, 0.37, 0.48, 0.58, 0.68, 0.8, 0.92] { s.r.hold(Some(u)); s.frame(1. / 60., std::mem::take(&mut press), &[]); strip.take(&mut s.r); }
        } else {
            let (events, live) = happen(&mut s, name).unwrap();
            for i in 0..90 {
                if live { let q = hold(&s); s.step(&q); } else { s.frame(1. / 60., Press::default(), if i == 0 { &events } else { &[] }); }
                if [3, 8, 14, 20, 27, 40, 60, 88].contains(&i) { strip.take(&mut s.r); }
            }
        }
        strip.save(&out.join(format!("{name}.png")), 2);
        println!("{name}: {}", s.r.info());
    }
    if flag("--prove") { torn(&mut s); }
}

fn differ(a: &[u8], b: &[u8]) -> usize { a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count() }
/// No holes, nothing lost, no jump at either end. Time stands still, so the picture under the pour does too.
fn prove(s: &mut Stage, name: &str) {
    let press = pour(s, name);
    let before = s.r.read_pixels().2;
    s.r.hold(Some(0.));
    s.frame(0., press, &[]);
    let first = s.r.read_pixels().2;
    s.r.hold(Some(1.));
    s.frame(0., Press::default(), &[]);
    let last = s.r.read_pixels().2;
    s.r.hold(None);
    s.frame(0., Press::default(), &[]);
    let after = s.r.read_pixels().2;
    let (a, b) = (differ(&before, &first), differ(&last, &after));
    println!("{name}: {a} pixels differ at the start, {b} at the end, {}", if (a == 0 || name == "boot") && b == 0 { "ok" } else { "WRONG" });
}
/// A change in the middle of a change starts from the torn picture that is on the screen.
fn torn(s: &mut Stage) {
    s.afresh();
    pour(s, "sag");
    s.r.hold(Some(0.5));
    s.frame(0., Press::default(), &[]);
    let half = s.r.read_pixels().2;
    s.paused = false;
    s.r.hold(Some(0.));
    s.frame(0., Press::default(), &[]);
    let n = differ(&half, &s.r.read_pixels().2);
    println!("pause and back at once: {n} pixels differ, {}", if n == 0 { "ok" } else { "WRONG" });
}
/// The card's time for a whole frame, with the pour stopped half way and without it, at the pace of a game: medians, since
/// the card is shared and any one frame may wait on someone else.
fn bench(s: &mut Stage, name: &str) {
    let gpu = |r: &Renderer| r.info().rsplit_once("gpu ").and_then(|(_, v)| v.trim_end_matches(" ms").parse::<f32>().ok()).unwrap_or(f32::NAN);
    let run = |s: &mut Stage| {
        let mut ms: Vec<f32> = (0..300).map(|_| { s.frame(1. / 60., Press::default(), &[]); std::thread::sleep(std::time::Duration::from_millis(6)); gpu(&s.r) }).collect();
        ms.sort_by(f32::total_cmp);
        (ms[ms.len() / 4], ms[ms.len() / 2])
    };
    let press = pour(s, name);
    s.r.hold(Some(0.5));
    s.frame(1. / 60., press, &[]);
    let with = run(s);
    s.r.hold(None);
    s.rest(1.5);
    let without = run(s);
    println!("{name}: gpu ms, quartile and median: pouring {:.3} {:.3}, resting {:.3} {:.3}, the pour {:.3}", with.0, with.1, without.0, without.1, with.1 - without.1);
}
/// Card and processor time of a frame in a quiet room, a burning one and one a bomb goes off in every second: medians.
/// Run once as it is and once with GEM_SWARM=off to see what the swarm costs.
fn swarm(s: &mut Stage) {
    let gpu = |r: &Renderer| r.info().rsplit_once("gpu ").and_then(|(_, v)| v.trim_end_matches(" ms").parse::<f32>().ok()).unwrap_or(f32::NAN);
    let median = |v: &mut Vec<f32>| { v.sort_by(f32::total_cmp); v[v.len() / 2] };
    for name in ["wall", "fire", "boom"] {
        let (events, _) = happen(s, name).unwrap();
        let events = if name == "wall" { vec![] } else { events };
        s.rest(2.);
        let (mut card, mut cpu) = (vec![], vec![]);
        for i in 0..300 {
            let t = cycles();
            s.frame(1. / 60., Press::default(), if i % 60 == 0 { &events } else { &[] });
            cpu.push((cycles() - t) as f32 / 2.9e6);
            card.push(gpu(&s.r));
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
        let room = match name { "wall" => "quiet room", "fire" => "burning room", _ => "a bomb a second" };
        println!("swarm {}: {room}: gpu {:.3} ms, cpu {:.3} ms (medians of 300)", std::env::var("GEM_SWARM").unwrap_or("on".into()), median(&mut card), median(&mut cpu));
    }
}
/// Processor time of a whole frame while nothing happens, and of the frames in which a great deal does, taking turns.
fn motes(s: &mut Stage) {
    let mut w = dungeon(7);
    meet(&mut w, MobKind::Bonehand, 2.4);
    let (x, y) = (w.player.x + 2.4, w.player.y);
    s.world = Some(w);
    s.rest(1.5);
    // Two hundred grains reach the purse in one frame, a gem is spent and a heart is struck: more than play ever does.
    let mut all = vec![Event { kind: Ev::Grain, x, y, h: 0.9, cells: 0xe0d0b0, ..Default::default() }; 200];
    all.extend([Ev::Buy, Ev::Hurt, Ev::Shoot].map(|kind| Event { kind, x, y, n: 3., ..Default::default() }));
    let mut took = [vec![], vec![]];
    for i in 0..600 {
        let busy = i % 10 == 5;
        let t = cycles();
        s.frame(1. / 60., Press::default(), if busy { &all } else { &[] });
        took[busy as usize].push((cycles() - t) as f32 / 2.9e6);
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
    for t in &mut took { t.sort_by(f32::total_cmp); }
    println!("frames: quiet {:.3} ms, with two hundred grains and a blow in one frame {:.3} ms (medians, processor)", took[0][took[0].len() / 2], took[1][took[1].len() / 2]);
}
