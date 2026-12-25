//! Figures as the game will build them: every grain a square turned to the eye, lit by a lamp the viewer holds.

use crate::sheet::Canvas;
use gem_matter::sdf::{hash, v, yaw};
use gem_matter::{Act, Figure, COVER, Part, V, Zone, plan, pose, strike};
use std::f32::consts::FRAC_PI_4;
use std::path::Path;

/// Pixels per unit two units away on a 640 pixel wide screen; a few pictures are taken further off.
const NEAR: f32 = 160.;
struct View<'a> { parts: &'a [Part], turn: f32, scale: f32, keep: &'a dyn Fn(usize, V) -> bool }

/// One look at a figure, its feet at (x, y). Returns how many pixels inside its outline show nothing.
fn draw(c: &mut Canvas, f: Figure, w: &View, x: i32, y: i32) {
    let mut depth = vec![f32::MIN; c.w * c.h];
    let (turn, side) = (yaw(w.turn), (plan(f).grain * COVER * w.scale).ceil().max(1.) as i32);
    for (i, s) in plan(f).slots.iter().enumerate() {
        let part = &w.parts[s.part as usize];
        let at = part.put(s.at);
        if s.core || !(w.keep)(i, at) { continue; }
        let (p, n) = (turn.go(at), turn.go(part.face(s.normal)));
        // The eye is a little above the middle of things and near: it sees the tops.
        let eye = v(0., 2.2, 1.5);
        let to = eye - v(p.0, p.1, p.2.min(eye.2));
        let face = n.dot(to.norm());
        if face < -0.05 { continue; }
        let (px, py) = (x + (p.0 * w.scale).floor() as i32 - side / 2, y - (p.2 * w.scale - 0.18 * p.1 * w.scale).floor() as i32 - side / 2);
        let near = p.1 + n.1 * 0.01;
        let lamp = 0.20 + 1.15 * (0.25 + 0.75 * face).clamp(0., 1.) / (1. + 0.05 * to.dot(to));
        let glow = s.glow as f32 / 255.;
        let rgb = [0, 1, 2].map(|k| (s.rgb[k] as f32 * lerp([1.08, 0.98, 0.84][k] * lamp, 1.1, glow)).min(255.) as u8);
        for j in 0..side * side {
            let (qx, qy) = (px + j % side, py + j / side);
            if qx < 0 || qy < 0 || qx >= c.w as i32 || qy >= c.h as i32 { continue; }
            let k = qy as usize * c.w + qx as usize;
            if near > depth[k] { depth[k] = near; c.px[k] = [rgb[0], rgb[1], rgb[2], 255]; }
        }
    }
}
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// The player's own hands at six moments, on the 640 x 360 screen they are seen on.
fn arms(dir: &Path, f: Figure) {
    let mut parts = vec![];
    let act = match f { Figure::ArmLantern => Act::Cast, Figure::ArmPistol | Figure::ArmBlunderbuss => Act::Open, _ => Act::Attack };
    let hit = strike(f);
    let mut c = Canvas::new(1920, 1080, [30, 28, 38]);
    for (i, (act, t)) in [(Act::Idle, 0.), (act, 0.2), (act, if hit > 0. { hit } else { 0.3 }), (act, 0.45), (act, 0.6), (if hit > 0. { act } else { Act::Attack }, if hit > 0. { 0.8 } else { 0.33 })].into_iter().enumerate() {
        pose(f, act, t, &mut parts);
        let (x0, y0) = (i as i32 % 3 * 640, i as i32 / 3 * 540);
        let mut depth = vec![f32::MAX; 640 * 360];
        for q in 0..640 * 360 { let k = (y0 as usize + q / 640) * 1920 + x0 as usize + q % 640; c.px[k] = if (q / 640 + q % 640) % 40 == 0 { [40, 38, 50, 255] } else { [36, 34, 45, 255] }; }
        for s in plan(f).slots.iter().filter(|s| !s.core) {
            let part = &parts[s.part as usize];
            let (at, n) = (part.put(s.at), part.face(s.normal));
            let face = -n.dot(at.norm());
            if at.0 < 0.1 || face < -0.05 { continue; }
            let k = 430. / at.0;
            let side = (plan(f).grain * COVER * k).ceil() as i32;
            let (px, py) = ((320. + at.1 * k) as i32 - side / 2, (180. - at.2 * k) as i32 - side / 2);
            let glow = s.glow as f32 / 255.;
            let lamp = 0.45 + 0.75 * (n.dot(v(-0.5, -0.5, 0.7))).max(0.);
            for j in 0..side * side {
                let (x, y) = (px + j % side, py + j / side);
                if x < 0 || y < 0 || x >= 640 || y >= 360 { continue; }
                let d = &mut depth[(y * 640 + x) as usize];
                if at.0 < *d { *d = at.0; let [r, g, b] = s.rgb.map(|c| (c as f32 * lerp(lamp, 1.1, glow)).min(255.) as u8); c.px[(y0 + y) as usize * 1920 + (x0 + x) as usize] = [r, g, b, 255]; }
            }
        }
    }
    c.save(&dir.join(format!("grains-{f:?}.png")), 1);
}

/// Eight sides, a row of moments, one half eaten, stumps, and what it looks like from across a room.
pub fn sheet(dir: &Path, name: &str) {
    let f = *Figure::ALL.iter().find(|f| format!("{f:?}") == name).unwrap_or_else(|| panic!("no figure called {name}"));
    if name.starts_with("Arm") || name.starts_with("Leg") { return arms(dir, f); }
    let mut parts = vec![];
    let acts: &[(Act, f32)] = match f {
        Figure::Warden | Figure::Keeper | Figure::Reaper => &[(Act::Walk, 0.1), (Act::Walk, 0.6), (Act::Attack, 0.4), (Act::Attack, strike(f) - 0.03), (Act::Attack, strike(f)), (Act::Stagger, 0.5), (Act::Dead, 0.4), (Act::Dead, 1.)],
        Figure::Bonehand | Figure::Ironhand => &[(Act::Sleep, 0.), (Act::Rise, 0.25), (Act::Rise, 0.45), (Act::Walk, 0.1), (Act::Stagger, 0.5), (Act::Attack, 0.33), (Act::Attack, 0.5), (Act::Dead, 0.4), (Act::Dead, 1.)],
        Figure::Husk => &[(Act::Sleep, 0.), (Act::Rise, 0.25), (Act::Rise, 0.45), (Act::Walk, 0.1), (Act::Attack, 0.33), (Act::Attack, 0.5), (Act::Dead, 0.4), (Act::Dead, 1.)],
        Figure::Cutpurse => &[(Act::Walk, 0.1), (Act::Walk, 0.6), (Act::Carry, 0.3), (Act::Stagger, 0.), (Act::Dead, 0.4), (Act::Dead, 1.)],
        Figure::Harrier => &[(Act::Idle, 0.), (Act::Idle, 0.5), (Act::Dive, 0.), (Act::Down, 0.5), (Act::Dead, 1.)],
        Figure::Crown => &[(Act::Attack, 0.45), (Act::Attack, 0.55), (Act::Cast, 0.45), (Act::Cast, 0.6), (Act::Dive, 0.4), (Act::Dive, 0.6), (Act::Stagger, 0.5), (Act::Dead, 1.)],
        Figure::Bat => &[(Act::Idle, 0.), (Act::Fly, 0.), (Act::Fly, 0.5)],
        Figure::Vagrant | Figure::Robber | Figure::Ratcatcher | Figure::Courier | Figure::Pilgrim => &[(Act::Kick, 0.2), (Act::Kick, 0.36), (Act::Kick, 0.5), (Act::Kick, 0.75), (Act::Dead, 0.3), (Act::Dead, 1.)],
        Figure::Rat | Figure::Louse | Figure::Stoat | Figure::Olm | Figure::Chiton => &[(Act::Walk, 0.), (Act::Walk, 0.5)],
        Figure::Toad => &[(Act::Under, 0.)],
        Figure::Smith | Figure::Lamplighter | Figure::Watcher => &[(Act::Walk, 0.1), (Act::Walk, 0.6), (Act::Kneel, 0.1), (Act::Kneel, 0.6), (Act::Kneel, 0.72), (Act::Sleep, 0.), (Act::Stagger, 0.3), (Act::Down, 0.5)],
        _ => &[(Act::Open, 0.5), (Act::Open, 1.)],
    };
    let size = plan(f).size;
    let (w, h) = (((size.0.max(size.1 * 0.8) + 0.9) * NEAR) as i32, ((size.1 + 0.9) * NEAR) as i32);
    let wide = 4.max(acts.len().div_ceil(2)) as i32;
    let mut c = Canvas::new((w * wide) as usize, (h * 4) as usize, [30, 28, 38]);
    let all = |_: usize, _: V| true;
    for d in 0..4 { pose(f, Act::Idle, 0., &mut parts); draw(&mut c, f, &View { parts: &parts, turn: (2. + [0., 1., 2., 4.][d as usize]) * FRAC_PI_4, scale: NEAR, keep: &all }, w * d + w / 2, h - 40); }
    for (i, &(act, t)) in acts.iter().enumerate() { let i = i as i32; pose(f, act, t, &mut parts); draw(&mut c, f, &View { parts: &parts, turn: 2.6 * FRAC_PI_4, scale: NEAR, keep: &all }, w * (i % wide) + w / 2, h * (2 + i / wide) - 40); }
    pose(f, Act::Idle, 0., &mut parts);
    // A slice through it, a hole, and grains gone at random.
    let cut = |_: usize, p: V| p.2 < size.1 * 0.62 + p.1 * 0.8;
    let hole = |_: usize, p: V| (p - v(p.0, 0.1, size.1 * 0.6)).len() > size.1 * 0.13;
    let half = |i: usize, p: V| hash(i as u32) > smooth(p.1 / size.0 + 0.5);
    for (i, keep) in [&cut as &dyn Fn(usize, V) -> bool, &hole, &half].into_iter().enumerate() { draw(&mut c, f, &View { parts: &parts, turn: 2. * FRAC_PI_4, scale: NEAR, keep }, w * i as i32 + w / 2, h * 4 - 40); }
    if wide > 4 {
        // Where there is room: without what it wears, and with its head, an arm and a leg gone.
        let bare = |i: usize, _: V| !plan(f).slots[i].worn;
        let stumps = |i: usize, p: V| match plan(f).slots[i].zone { Zone::Head => false, Zone::ArmL => p.1 > -size.0 * 0.32, Zone::LegR => p.2 > size.1 * 0.2, Zone::Loose => !plan(f).slots[i].worn, _ => true };
        for (keep, y, t) in [(&bare as &dyn Fn(usize, V) -> bool, h - 40, 2.6), (&stumps, h * 4 - 40, 1.4)] { draw(&mut c, f, &View { parts: &parts, turn: t * FRAC_PI_4, scale: NEAR, keep }, w * 4 + w / 2, y); }
    }
    for (i, far) in [2., 4., 7.].into_iter().enumerate() { draw(&mut c, f, &View { parts: &parts, turn: 2. * FRAC_PI_4, scale: NEAR / far, keep: &all }, w * 3 + w * (i as i32 * 2 + 1) / 6, h * 4 - 40); }
    c.save(&dir.join(format!("grains-{name}.png")), 1);
}
fn smooth(x: f32) -> f32 { gem_matter::sdf::smooth(0.1, 0.9, x) }
