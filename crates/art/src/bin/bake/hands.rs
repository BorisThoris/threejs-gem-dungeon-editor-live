//! The first-person frames: `gem_matter`'s hands seen through the player's eyes, with flashes and trails painted behind.

use crate::raster::{Eye, Frame, Shot, render, rgba};
use gem_art::Sprite;
use gem_matter::hands::{barrel, build, muzzle};
use gem_matter::palette::*;
use gem_matter::sdf::*;
use gem_matter::{Act, Figure};
use std::f32::consts::TAU;

/// Everything flat goes behind the hands: `paint` gives a colour and a glow to pixels nothing else covers, by where they
/// are from the anchor.
fn behind(f: &Frame, x0: i32, y0: i32, x1: i32, y1: i32, paint: impl Fn(f32, f32) -> Option<(u32, u8)>) -> Frame {
    let (x0, y0, x1, y1) = (x0.min(-f.ax), y0.min(-f.ay), x1.max(f.w as i32 - f.ax), y1.max(f.h as i32 - f.ay));
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut out = Frame { w, h, ax: -x0, ay: -y0, color: vec![[0; 4]; w * h], aux: vec![[0; 4]; w * h] };
    for i in 0..w * h {
        let (x, y) = ((i % w) as i32 + x0, (i / w) as i32 + y0);
        let (sx, sy) = (x + f.ax, y + f.ay);
        let k = (sx >= 0 && sy >= 0 && sx < f.w as i32 && sy < f.h as i32).then(|| sy as usize * f.w + sx as usize).filter(|&k| f.color[k][3] > 0);
        // Worked out in blocks of two pixels, so every edge is a cluster.
        if let Some(k) = k { (out.color[i], out.aux[i]) = (f.color[k], f.aux[k]); }
        else if let Some((rgb, glow)) = paint((x.div_euclid(2) * 2 + 1) as f32, (y.div_euclid(2) * 2 + 1) as f32) { (out.color[i], out.aux[i]) = (rgba(rgb), [128, 128, 128, glow]); }
    }
    out
}
/// Fire out of a muzzle: ragged petals in four tones round a white heart, longest where the barrel points.
fn burst(f: &Frame, at: (f32, f32), way: (f32, f32), r: f32, seed: u32) -> Frame {
    let (pad, cx, cy) = ((r * 1.7) as i32, at.0 as i32, at.1 as i32);
    let along = way.1.atan2(way.0);
    behind(f, cx - pad, cy - pad, cx + pad, cy + pad, |x, y| {
        let (bx, by) = (x - at.0, y - at.1);
        let (heart, a) = (bx.hypot(by) / r, by.atan2(bx) - along);
        let near = |to: f32| ((a - to + TAU * 1.5).rem_euclid(TAU) - TAU / 2.).abs();
        let petal = (0..11).map(|i| { let h = |k: u32| hash(i * 13 + seed * 101 + k); let to = (i as f32 + h(1) * 0.8) * TAU / 11.; let long = 0.55 + 0.6 * h(2) + 0.45 * near(0.).cos().max(0.).powi(6); long * (1. - near(to) / (0.24 + 0.24 * h(3))).max(0.).powf(0.8) }).fold(0.48, f32::max);
        let k = heart / petal + 0.20 * (hash2(x as i32, y as i32, seed) - 0.5) * heart;
        (k <= 1.).then(|| (FIRE[if heart < 0.26 || k < 0.30 { 5 } else if k < 0.54 { 4 } else if k < 0.78 { 3 } else { 2 }], 255))
    })
}
/// The path of a blade: streaks along an arc round `at` that end at the blade, `to`. Angles are anticlockwise from the right.
fn sweep(f: &Frame, at: (f32, f32), r: f32, wide: f32, from: f32, to: f32) -> Frame {
    let n = r as i32 + 2;
    let (cx, cy) = (at.0 as i32, at.1 as i32);
    behind(f, cx - n, cy - n, cx + n, cy, |x, y| {
        let (bx, by) = (x - at.0, at.1 - y);
        let (d, u) = (bx.hypot(by), (by.atan2(bx) - from) / (to - from));
        // Widest at the blade, and every pair of rows runs out at its own time.
        let deep = (r - d) / (wide * u.max(0.).powf(0.7));
        let tail = 0.55 * hash((d / 3.) as u32 * 7 + 3) + 0.35 * deep;
        (by > 0. && (0. ..1.).contains(&u) && (0. ..1.).contains(&deep) && u > tail).then(|| (IRON[if deep < 0.22 && u > 0.45 { 5 } else if u > tail + 0.35 { 4 } else { 3 }], 119))
    })
}

pub fn frame(s: Sprite, anim: &str, f: usize, n: usize) -> Frame {
    let t = f as f32;
    let (who, act, t) = match (s, anim) {
        (Sprite::HandLantern, _) => (Figure::ArmLantern, Act::Idle, t / n as f32),
        (Sprite::HandShove, _) => (Figure::ArmShove, Act::Attack, (t + 1.) / 6.),
        (_, "fire") => (Figure::ArmPistol, Act::Attack, t / 3.),
        (_, "swing") => (Figure::ArmSword, Act::Attack, (t + 1.) / 7.),
        (_, "reload") => (Figure::ArmPistol, Act::Open, (t + 1.) / 7.),
        _ => (Figure::ArmSword, Act::Idle, 0.),
    };
    let who = match s { Sprite::HandSword => Figure::ArmSword, Sprite::HandSpear => Figure::ArmSpear, Sprite::HandAxe => Figure::ArmAxe, Sprite::HandPistol => Figure::ArmPistol, Sprite::HandBlunderbuss => Figure::ArmBlunderbuss, _ => who };
    let mut shot = Shot { eye: eye(s), grounded: false, ..Shot::default() };
    build(&mut shot, who, act, t);
    let shot = render(&mut shot, 0.);
    match (s, anim, f) {
        (Sprite::HandSword, "swing", 2) => return sweep(&shot, (130., -20.), 158., 46., 0.35, 2.42),
        (Sprite::HandAxe, "swing", 2) => return sweep(&shot, (170., -6.), 160., 62., 0.45, 2.60),
        (_, "fire", 0 | 1) => {}
        _ => return shot,
    }
    let big = s == Sprite::HandBlunderbuss;
    let (at, g) = barrel(act, t);
    let (muzzle, dir) = (at + g.go(muzzle(big)), g.2);
    let ((x, y, _), (u, w, _)) = (eye(s).see(muzzle), eye(s).see(muzzle + dir.norm() * 0.3));
    let r = match (big, f) { (false, 0) => 42., (true, 0) => 66., (false, _) => 12., _ => 20. };
    // The flash stands a little way off the mouth, or a wide one would hide it.
    let (dx, dy) = (u - x, w - y);
    let off = if big { 26. } else { 7. } / dx.hypot(dy).max(0.1);
    burst(&shot, (x + dx * off, y + dy * off), (dx, dy), r, f as u32 + if big { 5 } else { 2 })
}
/// Which corner a hand keeps to. Guns shrink towards the line of sight, or they would stop leading the eye to the middle.
fn eye(s: Sprite) -> Eye { Eye::Hand { at: match s { Sprite::HandLantern => -320., Sprite::HandShove => -60., Sprite::HandPistol | Sprite::HandBlunderbuss => 90., _ => 320. } } }
