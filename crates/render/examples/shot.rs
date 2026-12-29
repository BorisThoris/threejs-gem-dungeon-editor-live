//! Pictures of the real game without a window, for looking at and for timing.
//!
//!   cargo run --release -p gem_render --example shot -- <out-dir> <scene>... [--size 1920x1080] [--seed 7] [--bench]
//!
//! Scenes are listed in `stage`. `door-tick`, `delver-corner`, `creature-current`, `creature-flight` and `creature-recoil` take pictures within one physics step.
//! Refuses to draw on anything but the RTX 3090.

use gem_core::map::{MobKind, RoomKind, ThingKind};
use gem_core::*;
use gem_render::Renderer;
use gem_ui::{Settings, UiFrame};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

#[path = "../tests/fixtures/creature_current.rs"]
mod creature_current_fixture;
#[path = "../tests/fixtures/creature_flight.rs"]
mod creature_flight_fixture;
#[path = "../tests/fixtures/creature_recoil.rs"]
mod creature_recoil_fixture;

/// Native wgpu futures are ready at once, or as soon as the driver answers.
fn wait<T>(f: impl Future<Output = T>) -> T {
    let mut f = pin!(f);
    loop { if let Poll::Ready(v) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return v; } std::thread::yield_now(); }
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

fn save(path: &std::path::Path, (w, h, px): (u32, u32, Vec<u8>)) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&px).unwrap();
}

/// Moves the player somewhere and lets the world catch up, so rooms are visited and lights are lit the usual way.
fn go(w: &mut World, x: f32, y: f32, face: f32) {
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face) = (x, y, x, y, face);
    p.lives = 3;
    for _ in 0..3 { w.step(&Input { aim: Some(face), ..Default::default() }); }
}
fn room(w: &World, want: impl Fn(&World, usize) -> i32) -> usize { (0..w.floor.rooms.len()).max_by_key(|&r| want(w, r)).unwrap() }
fn has(w: &World, r: usize, k: ThingKind) -> i32 { w.floor.things.iter().filter(|t| t.room == r && t.kind == k && !t.gone).count() as i32 }
/// An open tile of a room near a wished-for point.
fn stand(w: &World, r: usize, fx: f32, fy: f32) -> (f32, f32) {
    let q = &w.floor.rooms[r];
    let (tx, ty) = (q.x as f32 + q.w as f32 * fx, q.y as f32 + q.h as f32 * fy);
    let mut best = (f32::MAX, tx, ty);
    for y in q.y..q.y + q.h { for x in q.x..q.x + q.w {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let i = w.floor.idx(cx, cy);
        if w.floor.flags[i] & gem_core::map::SOLID != 0 || w.floor.room_at[i] != r as i16 { continue; }
        let d = (cx - tx).hypot(cy - ty);
        if d < best.0 { best = (d, cx, cy); }
    } }
    (best.1, best.2)
}
fn place(w: &mut World, kind: MobKind, x: f32, y: f32, face: f32) {
    if let Some(m) = w.mobs.iter_mut().find(|m| m.kind == kind) { (m.x, m.y, m.px, m.py, m.face) = (x, y, x, y, face); }
}

fn stage(name: &str, seed: u32) -> Option<World> {
    let mut w = World::new(seed, Delver::Vagrant);
    let face = std::f32::consts::FRAC_PI_2;
    match name {
        "title" => return None,
        "start" => { let (x, y) = w.floor.start; go(&mut w, x, y, face); }
        "torch" => { let r = room(&w, |w, r| has(w, r, ThingKind::Torch) * 2 + has(w, r, ThingKind::Pillar).min(3)); let (x, y) = stand(&w, r, 0.35, 0.7); go(&mut w, x, y, -0.5); }
        "pillars" => { let r = room(&w, |w, r| has(w, r, ThingKind::Pillar) * 3 - has(w, r, ThingKind::Torch)); let (x, y) = stand(&w, r, 0.45, 0.55); go(&mut w, x, y, 0.4); }
        "warden" => {
            let r = room(&w, |w, r| has(w, r, ThingKind::Pillar) + has(w, r, ThingKind::Torch));
            let (x, y) = stand(&w, r, 0.2, 0.75);
            go(&mut w, x, y, -0.4);
            let (mx, my) = stand(&w, r, 0.85, 0.3);
            place(&mut w, MobKind::Warden, mx, my, 2.6);
            w.step(&Input::default());
        }
        "shop" => { let r = room(&w, |w, r| (w.floor.rooms[r].kind == RoomKind::Shop) as i32); let (x, y) = stand(&w, r, 0.4, 0.62); go(&mut w, x, y, -1.5); }
        "exit" => { let r = w.floor.exit_room; let (x, y) = stand(&w, r, 0.5, 0.6); go(&mut w, x, y, -1.5); }
        "water" => {
            let r = room(&w, |w, r| (0..w.floor.tiles.len()).filter(|&i| w.floor.room_at[i] == r as i16 && w.floor.tiles[i] == gem_core::map::Tile::Water).count() as i32);
            let (x, y) = stand(&w, r, 0.5, 0.5); go(&mut w, x, y, 0.6);
        }
        "dark" => { let r = room(&w, |w, r| has(w, r, ThingKind::Vein) * 9 - has(w, r, ThingKind::Torch)); w.player.lamp_up = false; w.player.raise = 0.; let (x, y) = stand(&w, r, 0.5, 0.35); go(&mut w, x, y, -1.5); }
        "door" => { let d = w.floor.doors.iter().find(|d| !d.across && w.floor.rooms[d.room].y > d.y).map(|d| d.center()).unwrap(); go(&mut w, d.0, d.1 + 2.5, -1.5); }
        "fight" => {
            let r = room(&w, |w, r| has(w, r, ThingKind::Torch) + w.floor.rooms[r].w / 4);
            let (x, y) = stand(&w, r, 0.45, 0.6);
            go(&mut w, x, y, 0.1);
            place(&mut w, MobKind::Bonehand, x + 1.5, y, 3.1);
            for i in 0..11 { w.step(&Input { aim: Some(0.1), attack: i == 0, ..Default::default() }); }
        }
        "charge" | "close" => {
            let r = room(&w, |w, r| w.floor.rooms[r].w * w.floor.rooms[r].h);
            let (x, y) = stand(&w, r, 0.25, 0.5);
            let (kind, d) = if name == "charge" { (MobKind::Bonehand, 1.6) } else { (MobKind::Warden, 1.45) };
            go(&mut w, x, y, 0.);
            if !w.mobs.iter().any(|m| m.kind == kind) { if let Some(m) = w.mobs.first_mut() { m.kind = kind; } }
            place(&mut w, kind, x + d, y + 0.15, 3.1);
            let m = w.mobs.iter_mut().find(|m| m.kind == kind).unwrap();
            (m.mode, m.t, m.moving, m.gone) = if name == "charge" { (Mode::Chase, 0.2, true, false) } else { (Mode::Windup, 0.35, false, false) };
        }
        "shoot" | "blunder" => {
            let r = room(&w, |w, r| has(w, r, ThingKind::Torch) + w.floor.rooms[r].w / 4);
            let (x, y) = stand(&w, r, 0.3, 0.5);
            w.player.weapons.push(Weapon::Blunderbuss);
            w.equip(if name == "blunder" { Weapon::Blunderbuss } else { Weapon::Pistol });
            go(&mut w, x, y, 0.);
            place(&mut w, MobKind::Bonehand, x + 4., y + 0.6, 3.1);
            for _ in 0..40 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
            place(&mut w, MobKind::Bonehand, x + 3.5, y + 0.4, 3.1);
            w.events.clear();
            for i in 0..if name == "blunder" { 7 } else { 5 } { w.step(&Input { aim: Some(0.), attack: i == 0, ..Default::default() }); }
        }
        _ if name.starts_with("biome") => {
            let k: usize = name[5..].parse().unwrap();
            let big = |w: &World| w.floor.rooms.iter().filter(|r| r.biome as usize == k && r.kind == RoomKind::Normal).map(|r| (r.w * r.h, r.id)).max();
            let mut at = None;
            for s in 1..60 { w = World::new(s, Delver::Vagrant); at = big(&w); if at.is_some_and(|a| a.0 > 50) { break; } }
            let (x, y) = stand(&w, at.expect("no such place on a first floor").1, 0.15, 0.4);
            go(&mut w, x, y, 0.35);
        }
        // Every kind in a row, `line2`, `line5` or `line10` units off.
        _ if name.starts_with("line") => {
            let d: f32 = name[4..].parse().unwrap();
            let r = room(&w, |w, r| w.floor.rooms[r].w);
            let (x, y) = stand(&w, r, 0.12, 0.5);
            go(&mut w, x, y, 0.);
            w.mobs.retain(|m| m.kind != MobKind::Warden);
            for _ in 0..60 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
            go(&mut w, x, y, 0.);
            let kinds = [MobKind::Cutpurse, MobKind::Bonehand, MobKind::Warden, MobKind::Husk, MobKind::Rat];
            while w.mobs.len() < kinds.len() { let m = w.mobs[0].clone(); w.mobs.push(m); }
            w.mobs.truncate(kinds.len());
            let gap = (d * 0.3).min(1.6);
            for (i, (m, k)) in w.mobs.iter_mut().zip(kinds).enumerate() {
                (m.kind, m.mode, m.gone, m.h, m.face, m.t, m.moving) = (k, Mode::Chase, false, 0., 3.1, 0.2, true);
                (m.x, m.y) = (x + d, y + (i as f32 - 2.) * gap); (m.px, m.py) = (m.x, m.y);
                m.body = Default::default();
            }
        }
        // Shot, `hole0` to `hole9` tenths of a second ago.
        _ if name.starts_with("hole") => {
            let n: u32 = name[4..].parse().unwrap();
            let r = room(&w, |w, r| w.floor.rooms[r].w);
            let (x, y) = stand(&w, r, 0.3, 0.5);
            w.player.weapons.push(Weapon::Blunderbuss);
            w.equip(Weapon::Pistol);
            go(&mut w, x, y, 0.);
            for _ in 0..40 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
            place(&mut w, MobKind::Bonehand, x + 2.4, y, 3.1);
            for m in &mut w.mobs { (m.hp, m.max_hp) = (6, 6); }
            w.events.clear();
            for i in 0..3 + n * 6 { w.step(&Input { aim: Some(0.), attack: i == 0, ..Default::default() }); }
        }
        "fire" => {
            let r = room(&w, |w, r| has(w, r, ThingKind::Crate) + has(w, r, ThingKind::Barrel));
            let t = w.floor.things.iter().find(|t| t.room == r && matches!(t.kind, ThingKind::Crate | ThingKind::Barrel)).map(|t| (t.x, t.y)).unwrap();
            let (x, y) = stand(&w, r, 0.5, 0.5);
            go(&mut w, x, y, (t.1 - y).atan2(t.0 - x));
            for (dx, dy, heat) in [(0, 0, 1.), (1, 0, 0.6), (0, 1, 0.4)] { w.fires.push(Fire { x: t.0 as i32 + dx, y: t.1 as i32 + dy, heat, fuel: 1. }); w.lights.push(Light { x: t.0 + dx as f32, y: t.1 + dy as f32, h: 0.8, radius: 2. + 4. * heat, kind: LightKind::Fire }); }
            w.lab_blade();
            w.events.push(Event { kind: Ev::Consumed, x: t.0 - 1.2, y: t.1, n: ThingKind::Barrel as usize as f32, ..Default::default() });
            if let Some(m) = w.mobs.first_mut() { let d = (t.1 - y).atan2(t.0 - x) + 0.5; (m.kind, m.mode, m.gone, m.h, m.x, m.y, m.face) = (MobKind::Bonehand, Mode::Chase, false, 0., x + d.cos() * 2.6, y + d.sin() * 2.6, d + std::f32::consts::PI); (m.px, m.py) = (m.x, m.y); }
        }
        "boom" => { let r = room(&w, |w, r| w.floor.rooms[r].w); let (x, y) = stand(&w, r, 0.4, 0.6); go(&mut w, x, y, 0.); w.events.push(Event { kind: Ev::Boom, x: x + 3., y: y - 1., n: 3.2, ..Default::default() }); }
        "boss" => { w.phase = Phase::Crossroads; w.face_crown(); for _ in 0..400 { w.step(&Input::default()); w.player.lives = 3; if w.boss.as_ref().is_some_and(|b| b.warning && b.progress > 0.5) { break; } } }
        // Anything the bot gets up to: play30 is half a minute in.
        _ if name.starts_with("play") => {
            let mut bot = gem_core::bot::Bot::new(false);
            for _ in 0..name[4..].parse::<u32>().unwrap() * 60 { let i = bot.play(&w); w.step(&i); w.events.clear(); w.player.lives = 3; }
        }
        _ => panic!("no scene called {name}"),
    }
    Some(w)
}

fn door_tick(r: &mut Renderer, out: &std::path::Path, seed: u32) {
    use gem_core::doors::placement;
    use gem_core::map::{Biome, OPAQUE};
    use gem_core::tuning::DT;
    use gem_matter::{V, yaw};

    let mut setup = World::lab(seed);
    setup.floor.rooms[0].biome = Biome::Timber;
    setup.lab_leaf(9., 7.);
    let door = &mut setup.floor.doors[0];
    (door.barred, door.open) = (false, 0.66);
    for (x, y) in door.tiles() {
        setup.floor.flags[(y * setup.floor.w + x) as usize] &= !OPAQUE;
    }
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    let door = &w.floor.doors[0];
    let (cx, cy) = door.center();
    let from = door.open;
    let (panel, face) = placement(&w.floor, door, from);
    let edge = panel + yaw(face).go(V(0., -0.95, 0.));
    // The guard is outside the opening trigger, near the free end as the leaf closes.
    let id = w.lab_guard(edge.0 - 0.72, edge.1 + 0.2, false);
    w.lab_shield(Some(id));
    let guard = &mut w.mobs[0];
    guard.set(Mode::Idle);
    (guard.face, guard.since, guard.stuck) = (-0.65, 1., 9.);

    let (x, y) = (cx - 0.9, cy - 3.2);
    let view = View { yaw: (cy + 0.1 - y).atan2(cx - 0.85 - x), pitch: -0.12 };
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face, p.stood) = (x, y, x, y, view.yaw, (x, y));
    let ui = UiFrame::default();
    let settings = Settings { calm: true, flashes: false, bob: false, ..Default::default() };
    // Settle the camera and prime the renderer's left bracket without advancing the simulation.
    for _ in 0..25 { r.frame(Some(&w), view, 1., 1. / 15., &[], &ui, &settings).expect("the bracket before the tick"); }
    let time = w.time;
    w.step(&Input::default());
    let to = w.floor.doors[0].open;
    assert!((w.time - time - DT).abs() < 1e-6, "the fixture advances one simulation tick");
    assert!((0. ..from).contains(&to), "the Timber leaf closes during the tick: {from} -> {to}");
    assert_eq!(w.door_open_before_step(0), Some(from), "the picture uses the accepted tick");
    assert!(w.mobs[0].guards(), "the guard still holds the shield raised");

    std::fs::create_dir_all(out).expect("the capture directory");
    for (phase, alpha) in [("00", 0.), ("50", 0.5), ("100", 1.)] {
        r.frame(Some(&w), view, alpha, 0., &[], &ui, &settings).expect("a sub-tick picture");
        save(&out.join(format!("door-tick-{phase}.png")), r.read_pixels());
    }
    println!("door-tick: leaf {from:.4} -> {to:.4}, phases 0, 0.5, 1 | {}", r.info());
}

fn delver_corner(r: &mut Renderer, out: &std::path::Path) {
    use gem_core::map::{Floor, OPAQUE, SOLID, TENDED, Tile};
    use gem_core::nav::bumps_at;
    use gem_core::tuning::{DT, FOOTING, PLAYER_R};

    // The pinned blocked corner from delver_path_tests, with its masonry and light ready to draw.
    let mut floor = Floor::lab(5);
    let obstacle = floor.idx(6.5, 6.5);
    floor.tiles[obstacle] = Tile::Wall;
    floor.flags[obstacle] = SOLID | OPAQUE;
    floor.walls.plots = gem_core::bond::plots(&floor);
    let lamp = floor.add_thing(ThingKind::Brazier, 8.5, 8.5, 0);
    (lamp.on, lamp.state) = (true, TENDED);
    let blocked: Vec<_> = floor.flags.iter().map(|g| g & SOLID != 0).collect();
    let mut w = World::lab_on(floor);
    w.mobs.clear();

    let (from, elbow, to) = ((7.21, 7.35), (7.35, 7.35), (7.35, 7.21));
    let view = View { yaw: -3. * std::f32::consts::FRAC_PI_4, pitch: -0.9 };
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face, p.stood) = (from.0, from.1, from.0, from.1, view.yaw, from);
    let speed = 0.14 / (DT * (1. - FOOTING * DT));
    (p.vx, p.vy) = (speed, -speed);

    let ui = UiFrame::default();
    let settings = Settings { calm: true, flashes: false, bob: false, fov: 100., ..Default::default() };
    for _ in 0..25 { r.frame(Some(&w), view, 1., 1. / 15., &[], &ui, &settings).expect("the corner before the tick"); }
    let time = w.time;
    w.step(&Input::default());
    assert!((w.time - time - DT).abs() < 1e-6, "the fixture advances one simulation tick");
    let stops = |(x, y)| bumps_at(&w.floor, (x, y, w.player.z), PLAYER_R, w.player.headroom(), &blocked);
    let chord = ((from.0 + to.0) * 0.5, (from.1 + to.1) * 0.5);
    assert!(stops(chord), "the old interpolation cuts through the blocked corner at {chord:?}");

    std::fs::create_dir_all(out).expect("the capture directory");
    for (phase, alpha, expected) in [("00", 0., from), ("50", 0.5, elbow), ("100", 1., to)] {
        let at = w.drawn_delver_xy(w.seated(), alpha);
        assert!((at.0 - expected.0).hypot(at.1 - expected.1) < 1e-5 && !stops(at), "at alpha {alpha}, drew {at:?} instead of the clear {expected:?}");
        r.frame(Some(&w), view, alpha, 0., &[], &ui, &settings).expect("a sub-tick corner picture");
        save(&out.join(format!("delver-corner-{phase}.png")), r.read_pixels());
    }
    println!("delver-corner: {from:?} through {elbow:?} to {to:?}, phases 0, 0.5, 1 | {}", r.info());
}

fn creature_current(r: &mut Renderer, out: &std::path::Path) {
    let (mut world, view) = creature_current_fixture::stage();
    let ui = UiFrame::default();
    let settings = Settings { calm: true, flashes: false, bob: false, ..Default::default() };
    for _ in 0..25 {
        r.frame(Some(&world), view, 1., 1. / 15., &[], &ui, &settings).expect("the creature before the tick");
    }
    let path = creature_current_fixture::advance(&mut world);
    creature_current_fixture::check(&world, path);

    std::fs::create_dir_all(out).expect("the capture directory");
    for (phase, alpha) in [("00", 0.), ("25", 0.25), ("50", 0.5), ("75", 0.75), ("100", 1.)] {
        r.frame(Some(&world), view, alpha, 0., &[], &ui, &settings).expect("a sub-tick creature picture");
        save(&out.join(format!("creature-current-{phase}.png")), r.read_pixels());
    }
    println!("creature-current: {:?} through {:?} to {:?} | {}", path[0], path[1], path[2], r.info());
}

fn creature_flight(r: &mut Renderer, out: &std::path::Path) {
    let (mut world, view) = creature_flight_fixture::stage(false);
    let ui = UiFrame::default();
    let settings = Settings { calm: true, flashes: false, bob: false, ..Default::default() };
    for _ in 0..25 {
        r.frame(Some(&world), view, 1., 1. / 15., &[], &ui, &settings).expect("the creatures before the tick");
    }
    let path = creature_flight_fixture::advance(&mut world, false);
    let [before, after] = creature_flight_fixture::check(&world, false, path);

    std::fs::create_dir_all(out).expect("the capture directory");
    for (phase, alpha) in [("start", 0.), ("approach", before), ("push", after), ("end", 1.)] {
        r.frame(Some(&world), view, alpha, 0., &[], &ui, &settings).expect("a sub-tick knockback picture");
        save(&out.join(format!("creature-flight-{phase}.png")), r.read_pixels());
    }
    println!("creature-flight: approach at {before:.4} and push at {after:.4} | {}", r.info());
}

fn creature_recoil(r: &mut Renderer, out: &std::path::Path) {
    let (mut world, view) = creature_recoil_fixture::stage();
    let ui = UiFrame::default();
    let settings = Settings { calm: true, flashes: false, bob: false, ..Default::default() };
    for _ in 0..25 {
        r.frame(Some(&world), view, 1., 1. / 15., &[], &ui, &settings).expect("the guard before the tick");
    }
    let path = creature_recoil_fixture::advance(&mut world);
    let [flight, recoil] = creature_recoil_fixture::check(&world, path);

    std::fs::create_dir_all(out).expect("the capture directory");
    for (phase, alpha) in [("start", 0.), ("flight", flight), ("recoil", recoil), ("end", 1.)] {
        r.frame(Some(&world), view, alpha, 0., &[], &ui, &settings).expect("a sub-tick recoil picture");
        save(&out.join(format!("creature-recoil-{phase}.png")), r.read_pixels());
    }
    println!("creature-recoil: flight at {flight:.4} and recoil at {recoil:.4} | {}", r.info());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let size = value("--size").unwrap_or("1920x1080".into());
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
    let seed = value("--seed").map_or(7, |s| s.parse().unwrap());
    let backend = if args.iter().any(|a| a == "--vulkan") { wgpu::Backends::VULKAN } else { wgpu::Backends::DX12 };
    let bench = args.iter().any(|a| a == "--bench");
    let out = std::path::PathBuf::from(&args[0]);
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backend;
    if bench { desc.flags = wgpu::InstanceFlags::empty(); }
    if cfg!(target_os = "linux") && backend == wgpu::Backends::VULKAN {
        desc.flags |= wgpu::InstanceFlags::ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER;
    }
    let instance = wgpu::Instance::new(desc);
    let mut r = wait(Renderer::new(&instance, None, w, h, (1, 1, &[255; 4]))).unwrap();
    assert!(r.info().contains("RTX 3090"), "only the RTX 3090 may draw this: {}", r.info());
    let (ui, settings) = (UiFrame::default(), Settings::default());
    let scenes: Vec<&String> = args[1..].iter().take_while(|a| !a.starts_with("--")).collect();
    for name in scenes {
        if name == "door-tick" {
            r = r.afresh(w, h);
            door_tick(&mut r, &out, seed);
            continue;
        }
        if name == "delver-corner" {
            r = r.afresh(w, h);
            delver_corner(&mut r, &out);
            continue;
        }
        if name == "creature-current" {
            r = r.afresh(w, h);
            creature_current(&mut r, &out);
            continue;
        }
        if name == "creature-flight" {
            r = r.afresh(w, h);
            creature_flight(&mut r, &out);
            continue;
        }
        if name == "creature-recoil" {
            r = r.afresh(w, h);
            creature_recoil(&mut r, &out);
            continue;
        }
        let mut world = stage(name, seed);
        let pitch = value("--pitch").map_or(0., |s| s.parse().unwrap());
        let view = world.as_ref().map_or(View::default(), |w| View { yaw: w.player.face, pitch });
        let mut first = world.as_mut().map(|w| std::mem::take(&mut w.events)).unwrap_or_default();
        first.retain(|e| matches!(e.kind, Ev::Boom | Ev::Hit | Ev::Shoot | Ev::Puff | Ev::Kill));
        // Time for the camera to settle and the air to fill; the world stands still.
        for _ in 0..25 { r.frame(world.as_ref(), view, 1., 1. / 15., &[], &ui, &settings).unwrap(); }
        for i in 0..if matches!(name.as_str(), "shoot" | "blunder") { 2 } else { 7 } { r.frame(world.as_ref(), view, 1., 1. / 60., if i == 0 { &first } else { &[] }, &ui, &settings).unwrap(); }
        save(&out.join(format!("{name}.png")), r.read_pixels());
        if bench {
            let mut took: Vec<f32> = vec![];
            // Paced, so the card is measured at the clocks a game gives it and is never run flat out.
            for _ in 0..240 { let t = cycles(); r.frame(world.as_ref(), view, 1., 1. / 60., &[], &ui, &settings).unwrap(); took.push((cycles() - t) as f32 / 2.9e6); std::thread::sleep(std::time::Duration::from_millis(6)); }
            took.sort_by(f32::total_cmp);
            println!("{name}: cpu best {:.3}, median {:.3}, 95th {:.3} ms", took[0], took[120], took[228]);
        }
        println!("{name}: {}", r.info());
    }
}
