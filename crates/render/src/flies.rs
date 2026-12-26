//! Fireflies one by one, and the elder trees they gather at. The world says how many of a swarm are out (`gem_core::flies`); where
//! each of them is follows from its number and the clock, so nothing is kept. A few of the nearest light what they pass, and a
//! swarm lights the ground under it as one lamp that swells and sinks with them. None of these lights throws a shadow anybody would miss.

use crate::crowns::drawn_in;
use crate::fx::{LIT, mark};
use crate::grains::{Grains, Pose, still};
use crate::scene::{Scene, Shot};
use gem_core::World;
use gem_core::elder::{figure, is_elder};
use gem_core::map::Tile;
use std::f32::consts::TAU;

/// Green gold, and a few that are warmer.
const RGB: [[u8; 3]; 4] = [[206, 255, 92], [186, 250, 84], [226, 250, 104], [255, 222, 96]];
/// Seconds from one time it shines to the next, and for how long it does.
const EVERY: f32 = 4.6;
const SHINES: f32 = 1.5;
/// How near somebody may come before they make room.
const ROOM: f32 = 1.5;
/// How far off those are seen that go to the flowers by day, and what colours they have: bees and two sorts of small moth.
const VISITS: f32 = 14.;
const GUEST: [[u8; 3]; 3] = [[214, 150, 40], [244, 236, 206], [130, 168, 232]];
/// Not seen from further off than this one by one.
const FAR: f32 = 34.;
/// Of so many small lights in all: how many an elder has, how many swarms have one, and how many single flies. With next to none a
/// swarm lights the ground as a whole and its flies are bare points.
fn shared(small: usize) -> (usize, usize, usize) {
    let elder = small.div_ceil(2).min(2);
    let swarms = (small - elder).min(3);
    (elder, swarms, small - elder - swarms)
}

fn part(i: u32, k: u32) -> f32 { let h = (i.wrapping_mul(0x9e37_79b1) ^ k.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0x2c1b_3c6d); let h = (h ^ h >> 13).wrapping_mul(0x297a_2d39); ((h ^ h >> 16) >> 8) as f32 / 16_777_216. }
fn ramp(a: f32, b: f32, v: f32) -> f32 { let k = ((v - a) / (b - a)).clamp(0., 1.); k * k * (3. - 2. * k) }
/// How brightly one shines so long after it began: quickly up, and slowly down.
pub fn blink(t: f32) -> f32 { if !(0. ..SHINES).contains(&t) { 0. } else { ramp(0., 0.22, t) * (1. - ramp(0.45, SHINES, t)) } }

#[derive(Default)]
pub struct Night { /// How wide awake each elder is, by its place in the floor's list.
    wakes: Vec<(usize, f32)>, near: Vec<([f32; 4], f32)>, /// Of swarms: where, how far it reaches and how bright it is; how far off.
    grounds: Vec<([f32; 5], f32)> }

impl Night { /// How wide awake one was when it was last looked at.
    pub(crate) fn awake(&self, i: usize) -> f32 { self.wakes.iter().find(|a| a.0 == i).map_or(0., |a| a.1) } }

impl Scene {
    /// Everything that shines by itself out there after dark.
    pub(crate) fn night(&mut self, s: &Shot, w: &World, m: &mut Grains) {
        if !w.sky.on { return; }
        self.elders(s, w, m);
        self.swarms(s, w);
        self.guests(s, w);
    }

    fn elders(&mut self, s: &Shot, w: &World, m: &mut Grains) {
        let eye = s.cam.eye;
        let lamps = shared(self.small).0;
        // How far off the nearest is, and the next.
        let (first, next) = w.floor.things.iter().filter(|t| is_elder(t.kind) && !t.gone).map(|t| (t.x - eye[0]).hypot(t.y - eye[1])).fold((f32::MAX, f32::MAX), |(a, b), d| if d < a { (d, a) } else { (a, b.min(d)) });
        for (i, t) in w.floor.things.iter().enumerate().filter(|(_, t)| is_elder(t.kind) && !t.gone) {
            let g = s.level.ground_at(t.x, t.y);
            // Whoever comes near wakes it; it goes to sleep again in its own time.
            let near = w.mobs.iter().filter(|m| !m.gone && m.h < 1.).map(|m| (m.x, m.y)).chain([(eye[0], eye[1])]).map(|p| (p.0 - t.x).hypot(p.1 - t.y)).fold(99., f32::min);
            let want = 1. - ramp(4., 11., near);
            let k = self.nights.wakes.iter().position(|a| a.0 == i).unwrap_or_else(|| { self.nights.wakes.push((i, want)); self.nights.wakes.len() - 1 });
            let a = &mut self.nights.wakes[k].1;
            *a += (want - *a) * (1. - (-s.dt * if want > *a { 0.9 } else { 0.35 }).exp());
            let a = *a;
            if w.prop(i).is_none() { m.put(Pose { ..still(figure(t), [t.x, t.y, g], t.face) }); m.wakes(a); }
            let dark = 1. - ramp(0.15, 0.6, w.sky.light());
            // Only the nearest lights anything, less and less on the way to the next, and none from afar.
            let away = (t.x - eye[0]).hypot(t.y - eye[1]);
            let shows = (1. - ramp(FAR * 0.7, FAR, away)) * drawn_in(away, next);
            if dark < 0.05 || away > first || shows <= 0. { continue; }
            // What shines in the bark is on all sides of it, so the light stands off it on the side one comes from.
            let to = ((eye[1] - t.y).atan2(eye[0] - t.x), 1.75);
            let much = shows * dark * (0.12 + 0.6 * a) * if s.still { 1. } else { 1. + 0.08 * (s.time * 0.9).sin() };
            for (off, h) in [(0.75, 1.1), (-0.75, 2.2)].into_iter().take(lamps) { self.glow(s, [t.x + (to.0 + off).cos() * to.1, t.y + (to.0 + off).sin() * to.1, g + h], 5.5, [0.50 * much, 0.82 * much, 0.26 * much], 0.05); }
        }
    }

    fn swarms(&mut self, s: &Shot, w: &World) {
        let eye = s.cam.eye;
        let calm = if s.still { 0.35 } else { 1. };
        let (_, swarms, lamps) = shared(self.small);
        let walkers: Vec<(f32, f32)> = w.mobs.iter().filter(|m| !m.gone && m.h < 1.5 && (m.x - eye[0]).hypot(m.y - eye[1]) < 20.).map(|m| (m.x, m.y)).chain([(eye[0], eye[1])]).collect();
        let mut near = std::mem::take(&mut self.nights.near);
        near.clear();
        let mut grounds = std::mem::take(&mut self.nights.grounds);
        grounds.clear();
        for (n, f) in w.flies.swarms.iter().enumerate() {
            let away = (f.x - eye[0]).hypot(f.y - eye[1]);
            if f.shines() < 0.5 || away - f.r > FAR || !s.cam.sees([f.x, f.y, s.level.ground_at(f.x, f.y) + 1.5], f.r + 3.) { continue; }
            let mut sum = 0.;
            for i in 0..f.many as u32 {
                let id = n as u32 * 1021 + i;
                let p = |k| part(id, k);
                // The boldest come out first, and are the last to hide.
                let shows = ((f.out * (1. - f.shy) - p(0) * 0.92) * 12.).clamp(0., 1.);
                if shows <= 0. { continue; }
                let a = p(1) * TAU;
                // More of them the nearer to the middle.
                let r = f.r * (0.12 + 0.88 * p(2).powf(0.75));
                // They answer each other: it goes out through the swarm from the middle, over and over, but no two are quite in time.
                let every = EVERY * (0.94 + 0.12 * p(3));
                let t = (s.time + p(4) * 3.4 - r * 0.24).rem_euclid(every);
                let lit = blink(t) * shows;
                sum += lit;
                if lit < 0.03 { continue; }
                let (u, v) = (s.time * (0.16 + 0.12 * p(5)) * calm + p(6) * 40., s.time * (0.13 + 0.1 * p(7)) * calm + p(8) * 40.);
                let (mut x, mut y) = (f.x + a.cos() * r + u.sin() * 0.8 + (v * 2.3).sin() * 0.3, f.y + a.sin() * r + v.cos() * 0.8 + (u * 2.1).cos() * 0.3);
                // They make room for whoever walks there.
                for q in &walkers { let (dx, dy) = (x - q.0, y - q.1); let d = dx.hypot(dy).max(0.05); if d < ROOM { let k = (ROOM - d) * 0.85 / d; (x, y) = (x + dx * k, y + dy * k); } }
                let Some(tile) = open(w, x, y) else { continue };
                // Most keep low, some go up among the boughs; and each rises as it shines.
                let up = 0.25 + (f.high - 0.25) * p(9).powf(2.1) + 0.12 * (u * 3.).sin() + 0.16 * t;
                let g = s.level.ground_at(x, y);
                let at = [x, y, g + up];
                let far = s.cam.local(at)[2];
                if !(0.45..FAR).contains(&far) { continue; }
                let rgb = RGB[(p(10) * 4.3) as usize % 4];
                let fades = 1. - ramp(FAR * 0.7, FAR, far);
                // However far off, it is a point one can see.
                let e = (far * 0.0026).max(0.021);
                self.marks.push(mark(0, at, [e, e], [1., 0., 0., 0.], rgb, 7. * lit, fades, 0));
                if lamps == 0 { continue; }
                if far < 9. { near.push(([at[0], at[1], at[2], lit * (1. - ramp(6., 9., far))], far)); }
                // Over still water there are two of each.
                if tile == Tile::Water || far < 22. { self.mirrored(s, w, at, rgb, lit * fades); }
            }
            if away < 22. && sum > 0.5 {
                let k = (sum / 40.).min(1.6) * (1. - ramp(14., 22., away));
                grounds.push(([f.x + 1.8 * (eye[0] - f.x) / away.max(1.8), f.y + 1.8 * (eye[1] - f.y) / away.max(1.8), s.level.ground_at(f.x, f.y) + 1.5, f.r + 1., k], away));
            }
        }
        grounds.sort_by(|a, b| a.1.total_cmp(&b.1));
        let next = grounds.get(swarms).map_or(f32::MAX, |a| a.1);
        for (at, away) in grounds.iter().take(swarms) { let k = at[4] * drawn_in(*away, next); self.glow(s, [at[0], at[1], at[2]], at[3], [0.30 * k, 0.42 * k, 0.09 * k], 0.05); }
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        let next = near.get(lamps).map_or(f32::MAX, |a| a.1);
        for (at, far) in near.iter().take(lamps) { let k = at[3] * drawn_in(*far, next); self.glow(s, [at[0], at[1], at[2]], 1.3, [0.42 * k, 0.60 * k, 0.12 * k], 0.); }
        (self.nights.near, self.nights.grounds) = (near, grounds);
    }

    /// What goes from flower to flower by day. The world says how many there are at each tile; each has its own round over the flowers there.
    fn guests(&mut self, s: &Shot, w: &World) {
        let eye = s.cam.eye;
        for y in (eye[1] - VISITS) as i32..=(eye[1] + VISITS) as i32 { for x in (eye[0] - VISITS) as i32..=(eye[0] + VISITS) as i32 {
            if x < 0 || y < 0 || x >= w.floor.w || y >= w.floor.h { continue; }
            for i in 0..w.guests(x, y) {
                let id = (y * w.floor.w + x) as u32 * 7 + i;
                let p = |k| part(id, k);
                // It stays at one flower for a while and goes on to the next.
                let t = s.time * (0.25 + 0.2 * p(1)) + p(2) * 50.;
                let at = |n: f32| { let q = |k| part(id ^ n as u32, k); (x as f32 + q(3), y as f32 + q(4)) };
                let (a, b, k) = (at(t.floor()), at(t.floor() + 1.), ramp(0.6, 1., t.fract()));
                let (u, v) = (a.0 + (b.0 - a.0) * k + 0.03 * (s.time * 9. + p(5) * 9.).sin(), a.1 + (b.1 - a.1) * k + 0.03 * (s.time * 7. + p(6) * 9.).cos());
                let h = s.level.ground_at(u, v) + w.tuft(u, v).high * 0.8 + 0.08 + 0.35 * (k * (1. - k) * 4.);
                let far = s.cam.local([u, v, h])[2];
                if !(0.3..VISITS).contains(&far) { continue; }
                let (e, fades) = ((far * 0.0034).max(0.017), 1. - ramp(VISITS * 0.7, VISITS, far));
                let to = (b.1 - a.1).atan2(b.0 - a.0);
                let rgb = GUEST[(p(7) * 3.) as usize % 3];
                let mut dot = |along: f32, across: f32, up: f32, e: f32, rgb: [u8; 3]| self.marks.push(mark(0, [u + to.cos() * along - to.sin() * across, v + to.sin() * along + to.cos() * across, h + up], [e, e], [0., 1., 0., 0.], rgb, 1., fades, LIT));
                if rgb == GUEST[0] {
                    // A bee: a dark head, a body in two colours, and wings one sees as something pale above it.
                    for (k, c) in [[52, 38, 28], rgb, [52, 38, 28], rgb].into_iter().enumerate() { dot(e * (2. - 1.5 * k as f32), 0., 0., e, c); }
                    dot(0., 0., e * 2., e * 0.9, [226, 232, 236]);
                } else {
                    // A moth is two wings, and they open and shut.
                    let open = e * (0.5 + 1.3 * (s.time * (7. + 3. * p(5)) + p(6) * 9.).sin().abs());
                    for side in [-1., 1.] { dot(0., side * open, e * 0.6 * open / e, e * 1.2, rgb); }
                    dot(0., 0., 0., e * 0.6, [66, 52, 44]);
                }
            }
        } }
    }

    /// Where the eye sees a light a second time, on the skin of still water between the two.
    fn mirrored(&mut self, s: &Shot, w: &World, at: [f32; 3], rgb: [u8; 3], lit: f32) {
        let e = s.cam.eye;
        // The water nearest under the way there decides how high the mirror lies.
        let lies = |h: f32| { let k = (e[2] - h) / (e[2] - h + (at[2] - h).max(0.01)); (e[0] + (at[0] - e[0]) * k, e[1] + (at[1] - e[1]) * k) };
        let (x, y) = lies(s.level.ground_at(at[0], at[1]));
        let h = s.level.ground_at(x, y);
        if e[2] <= h + 0.1 { return; }
        let (x, y) = lies(h);
        if open(w, x, y) != Some(Tile::Water) { return; }
        let (dx, dy, dz) = (x - e[0], y - e[1], h - e[2]);
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        // The flatter one looks the more it gives back. Ripples draw it out.
        let back = 0.25 + 0.65 * (1. - (-dz / d)).powi(3);
        let sway = if s.still { 0. } else { (s.time * 1.7 + x * 5. + y * 3.).sin() * 0.03 };
        self.marks.push(mark(0, [x + s.cam.right[0] * sway, y + s.cam.right[1] * sway, h + 0.03], [0.016, 0.03], [1., 0., 0., 0.], rgb, 4.5 * lit * back, 1., 0));
    }
}
fn open(w: &World, x: f32, y: f32) -> Option<Tile> { if x < 0. || y < 0. || x >= w.floor.w as f32 || y >= w.floor.h as f32 { return None; } Some(w.floor.tile(x, y)).filter(|t| t.open()) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Never more than there may be, however few that is, and none jumps when another takes its place.
    #[test]
    fn small_lights_are_shared_out() {
        for n in 0..20 { let (a, b, c) = shared(n); assert_eq!(a + b + c, n); }
        assert_eq!((shared(12), shared(2), shared(0)), ((2, 3, 7), (1, 1, 0), (0, 0, 0)));
        // Two at 6 and at 9 that change places while one walks: the one that goes is out before the other is in.
        for k in 0..=300 { let (a, b) = (6. + k as f32 * 0.01, 9. - k as f32 * 0.01); if (a - b).abs() < 0.02 { assert!(drawn_in(a, b) < 0.01 && drawn_in(b, a) < 0.01); } }
        assert!(drawn_in(3., f32::MAX) == 1. && drawn_in(3., 9.) == 1.);
    }
    #[test]
    fn one_shines_and_goes_out_and_never_jumps() {
        assert!(blink(0.) == 0. && blink(0.3) > 0.9 && blink(SHINES) == 0. && blink(3.) == 0.);
        for k in 0..460 { assert!((blink(k as f32 * 0.01) - blink(k as f32 * 0.01 + 0.01)).abs() < 0.08); }
    }
}
