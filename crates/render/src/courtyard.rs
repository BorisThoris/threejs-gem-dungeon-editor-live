//! The courtyard ward is inlaid in the paving. Its socket carries a crystal only while the door is open.

use super::{Scene, Shot};
use crate::grains::{Grains, dot};
use gem_core::barter::BARTER_COUNTER;
use gem_core::courtyard_ward::{COURTYARD_SOCKET, LANDING_PADS, WARD_BOUNDS};
use gem_matter::V;
use std::f32::consts::{FRAC_PI_4, TAU};

const UP: V = V(0., 0., 1.);
const OLD_BRASS: [u8; 3] = [121, 93, 62];
const WARD_BRASS: [u8; 3] = [198, 155, 91];
const LIVE_BRASS: [u8; 3] = [238, 188, 108];

impl Scene {
    pub(super) fn courtyard(&mut self, s: &Shot, out: &mut Grains) {
        let (x, y) = COURTYARD_SOCKET;
        if s.world.is_none() || !s.floor.courtyard_ward(x, y) || (s.cam.eye[0] - x).hypot(s.cam.eye[1] - y) > 18. { return; }
        let h = s.level.ground_at(x, y);
        if !s.cam.sees([x + 1., y, h], 3.2) { return; }
        let ((west, north), (east, south)) = WARD_BOUNDS;
        let (west, north, east, south) = (west as f32 + 0.035, north as f32 + 0.035, east as f32 - 0.035, south as f32 - 0.035);
        let corners = [(west, north), (east, north), (east, south), (west, south)];
        for i in 0..corners.len() { inlay(s, out, corners[i], corners[(i + 1) % corners.len()], WARD_BRASS, 25); }
        for (x, y) in LANDING_PADS {
            if s.cam.sees([x, y, s.level.ground_at(x, y)], 0.43) { landing(s, out, x, y); }
        }
        let (a, b) = BARTER_COUNTER;
        let z = s.level.ground_at(a, b);
        if s.cam.sees([a, b, z], 0.48) { tally(out, a, b, z); }
        if s.cam.sees([x, y, h + 0.15], 0.45) {
            socket(out, x, y, h, s.socket_lit);
            if s.socket_lit { crystal(out, x, y, h); }
        }
        if s.socket_lit {
            let gain = if s.still || s.even { 1. } else { 1. + 0.08 * (s.time * 2.).sin() };
            let at = [x, y, h + 0.38];
            let colour = [1.32 * gain, 0.68 * gain, 0.21 * gain];
            self.glow(s, at, 2.45, colour, 0.11);
            self.near_hands(s, at, 2.45, colour);
        }
    }
}

/// Two dark cups and a gilt crossbar show where the handfuls are weighed.
fn tally(out: &mut Grains, x: f32, y: f32, h: f32) {
    for j in -7i32..=7 { for i in -10i32..=10 {
        let (a, b) = (i.abs(), j.abs());
        if a + b > 15 { continue; }
        let dish = (a - 5) * (a - 5) + (j + 1) * (j + 1);
        let (z, rgb, glow) = if dish < 7 { (0.044, [51, 52, 59], 0) }
            else if dish < 14 || b == 6 { (0.095, OLD_BRASS, 25) }
            else if i == 0 || j == 4 && a < 6 { (0.117, WARD_BRASS, 36) }
            else if a == 10 || b == 7 { (0.05, [104, 100, 103], 0) }
            else { (0.109, [137, 130, 123], 0) };
        out.live.push(dot(V(x + i as f32 * 0.035, y + j as f32 * 0.035, h + z), 0.043, 0, rgb, glow, UP, 0, 3));
    } }
}

fn inlay(s: &Shot, out: &mut Grains, a: (f32, f32), b: (f32, f32), rgb: [u8; 3], glow: u8) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = (dx.hypot(dy) / 0.038).ceil() as usize;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let (x, y) = (a.0 + dx * t, a.1 + dy * t);
        let h = s.level.ground_at(x, y) + 0.025;
        out.live.push(dot(V(x, y, h), 0.047, (i % 2) as u32, rgb, glow, UP, 0, 4));
    }
}

/// Broken rings leave the four ways out of each stone open, with the same mark inside all of them.
fn landing(s: &Shot, out: &mut Grains, x: f32, y: f32) {
    let (rgb, glow) = if s.socket_lit { (LIVE_BRASS, 86) } else { (OLD_BRASS, 13) };
    for i in 0..48 {
        if i % 12 < 2 { continue; }
        let a = i as f32 / 48. * TAU;
        let (x, y) = (x + a.cos() * 0.31, y + a.sin() * 0.31);
        let h = s.level.ground_at(x, y) + 0.031;
        out.live.push(dot(V(x, y, h), 0.044, (i % 2) as u32, rgb, glow, UP, 0, 4));
    }
    let sign = [(0., -0.22), (0.12, -0.065), (0., 0.045), (-0.12, -0.065), (0., -0.22), (0., 0.19)];
    for line in sign.windows(2) { inlay(s, out, (x + line[0].0, y + line[0].1), (x + line[1].0, y + line[1].1), rgb, glow); }
}

/// The brass lip rises out of the worn stone. Inside it is the dark hollow where the crystal fits.
fn socket(out: &mut Grains, x: f32, y: f32, h: f32, lit: bool) {
    for j in -9i32..=9 { for i in -9i32..=9 {
        let r = i.abs().max(j.abs()).max((i.abs() + j.abs()) * 3 / 4);
        let (z, rgb, glow, polish) = match r {
            0..=2 => (0.049, [39, 38, 46], 1, 2),
            3..=4 if lit => (0.126, LIVE_BRASS, 96, 7),
            3..=4 => (0.126, OLD_BRASS, 2, 7),
            5..=7 => (0.109, [122, 116, 113], 0, 2),
            _ => (0.052, [94, 90, 92], 0, 1),
        };
        let wear = (i * 13 + j * 7).rem_euclid(9) - 4;
        let rgb = rgb.map(|c| (c as i32 + wear * 3).clamp(0, 255) as u8);
        out.live.push(dot(V(x + i as f32 * 0.031, y + j as f32 * 0.031, h + z), 0.039, 0, rgb, glow, UP, 0, polish));
    } }
}

/// Cut faces share a colour, with a bright shoulder and a darker root held in the brass below.
fn crystal(out: &mut Grains, x: f32, y: f32, h: f32) {
    let faces = [[255, 190, 99], [190, 121, 53], [242, 165, 79], [255, 222, 146], [196, 113, 48], [231, 155, 76], [251, 207, 123], [171, 106, 52]];
    for (face, rgb) in faces.into_iter().enumerate() {
        let a = face as f32 * FRAC_PI_4 + FRAC_PI_4 * 0.2;
        let b = a + FRAC_PI_4;
        let (a, b) = (V(a.cos(), a.sin(), 0.), V(b.cos(), b.sin(), 0.));
        for i in 0..15 {
            let t = (i as f32 + 0.5) / 15.;
            let r = if t < 0.46 { 0.074 + t * 0.17 } else { 0.15 * (1. - t) / 0.54 };
            let z = h + 0.07 + 0.38 * t;
            let n = 1 + (r * 35.) as usize;
            let normal = ((a + b) * 0.5 + UP * if t > 0.46 { 0.35 } else { -0.3 }).norm();
            for k in 0..n {
                let at = V(x, y, z) + a.lerp(b, (k as f32 + 0.5) / n as f32) * r;
                let colour = rgb.map(|c| (c as f32 * (0.65 + 0.35 * t)) as u8);
                out.live.push(dot(at, 0.031, (k % 2) as u32, colour, 67 + (t * 54.) as u8, normal, 0, 11));
            }
        }
    }
}
