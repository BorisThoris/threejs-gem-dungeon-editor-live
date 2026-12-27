//! The player's eyes: where they are, which way they point, and everything that jolts them.

use gem_core::map::{Floor, SOLID};
use gem_core::{Act, View, World, tuning::*};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const NEAR: f32 = 0.05;
pub const FAR: f32 = 64.;

pub type V3 = [f32; 3];
pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn mix(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }
fn turn(from: f32, to: f32) -> f32 { (to - from + TAU / 2.).rem_euclid(TAU) - TAU / 2. }

/// How far back and down the head goes for a kick, in tiles, and how far over and up it looks then, in radians.
const LEANS: (f32, f32, f32, f32) = (0.13, 0.05, 0.05, 0.05);

#[derive(Clone, Default)]
pub struct Camera {
    pub eye: V3, pub right: V3, pub up: V3, pub fwd: V3, /// Tangents of half the field of view.
    pub tan: (f32, f32),
    pub yaw: f32, pub pitch: f32, /// Nothing is drawn beyond this.
    pub far: f32,
    placed: bool, /// Height of the ground underfoot, smoothed over steps.
    ground: f32, /// How far along a stride, in steps, and how much of the rocking applies.
    pub stride: f32, pub gait: f32,
    /// Thrown back by a gun, and settling. Radians.
    pub kick: f32, kick_v: f32, /// Knocked aside by a blow.
    pub knock: f32, dash: f32, fall: f32, /// Leaning back from a leg that is out in front, 0 to 1.
    back: f32,
    /// How fast the view is turning, smoothed; the hands lag behind it.
    pub swing: (f32, f32), /// Nothing is added to the view that only moves it.
    pub calm: bool,
    bow_focus: f32,
    pub(crate) swing_heading: f32,
}

impl Camera {
    /// How far off anything that stands on the ground is still drawn.
    pub fn reach(&self) -> f32 { if self.far > FAR { 60. } else { 26. } }
    pub fn forget(&mut self) { self.placed = false; }
    pub fn recoil(&mut self, v: f32) { self.kick_v += v; }

    /// Pull back just for the crossing. Where the stones leave less room the eye finds a shorter way out.
    pub(crate) fn crossing(&mut self, w: &World, ground: f32, t: f32) {
        let p = &w.player;
        let (s, c) = self.yaw.sin_cos();
        let clear = |x: f32, y: f32| w.floor.tile(x, y).open() && w.floor.flags[w.floor.idx(x, y)] & SOLID == 0
            && gem_core::nav::clear(&w.floor, p.x, p.y, x, y, false) && w.floor.ground_at(x, y) - ground < 0.85;
        let mut to = None;
        let far = 2.90 + (0.68 - self.tan.0).clamp(0., 0.45) * 1.5;
        for (back, side) in [(far, 1.15), (far, -1.15), (2.25, 0.), (1.6, 0.79), (1.6, -0.79)] {
            let (x, y) = (p.x - c * back - s * side, p.y - s * back + c * side);
            if clear(x, y) { to = Some((x, y)); break; }
        }
        let Some((x, y)) = to else { return; };
        let eased = gem_matter::smooth(0., 0.43, t);
        let lift = gem_matter::smooth(0.51, 0.96, t);
        let z = (ground + 1.82).max(w.floor.ground_at(x, y) + 1.3);
        let eye = [mix(self.eye[0], x, eased), mix(self.eye[1], y, eased), mix(self.eye[2], z + 0.12 * lift, eased)];
        let center = (ground + mix(0.94, 1.92, lift), p.x - eye[0], p.y - eye[1]);
        let pitch = (center.0 - eye[2]).atan2(center.1.hypot(center.2).max(0.05));
        let yaw = center.2.atan2(center.1);
        let look = gem_matter::smooth(0.05, 0.34, t);
        self.eye = eye;
        (self.yaw, self.pitch) = (self.yaw + turn(self.yaw, yaw) * look, mix(self.pitch, pitch, look));
        self.aim(self.yaw, self.pitch, 0.);
    }

    pub fn follow(&mut self, w: &World, heap: f32, view: View, alpha: f32, dt: f32, bob: bool) {
        let p = &w.player;
        let at = (mix(p.px, p.x, alpha), mix(p.py, p.y, alpha), heap);
        self.follow_at(w, at, None, view, alpha, dt, bob);
    }

    pub(crate) fn follow_at(&mut self, w: &World, (x, y, heap): (f32, f32, f32), height: Option<f32>, view: View, alpha: f32, dt: f32, bob: bool) {
        let p = &w.player;
        self.swing_heading = if self.calm { 0. } else { p.swing_view_heading(alpha) };
        let yaw = view.yaw + self.swing_heading;
        let ground = height.unwrap_or_else(|| if w.floor.tall || p.moves_vertically() { mix(p.pz, p.z, alpha) } else { w.floor.ground_at(x, y) }) + heap;
        if !self.placed || (x - self.eye[0]).hypot(y - self.eye[1]) > 4. { (self.placed, self.ground, self.yaw, self.pitch, self.fall) = (true, ground, yaw, view.pitch, 0.); }
        let k = |rate: f32| 1. - (-dt * rate).exp();
        // Keep the eye on a height that the delver cleared.
        if height.is_some() { self.ground = ground; }
        else { self.ground += (ground - self.ground) * k(if p.vz != 0. { 45. } else { 14. }); }
        if dt > 0. {
            let to = (turn(self.yaw, yaw) / dt, (view.pitch - self.pitch) / dt);
            self.swing.0 += (to.0.clamp(-9., 9.) - self.swing.0) * k(12.);
            self.swing.1 += (to.1.clamp(-6., 6.) - self.swing.1) * k(12.);
        }
        (self.yaw, self.pitch) = (yaw, view.pitch.clamp(traversal::LOOK_DOWN, 1.4));
        let speed = p.vx.hypot(p.vy);
        self.gait += ((speed / WALK).min(1.5) - self.gait) * k(9.);
        self.stride += speed * dt / 1.9;
        self.dash += ((bob && p.sprinting && speed > WALK) as u8 as f32 - self.dash) * k(7.);
        // A stiff spring brings the gun hand, and the head, back down.
        // Solve x'' + 20 x' + 170 x = 0 over the frame. A long frame must not
        // reverse the initial impulse or make the spring gain energy.
        if self.kick != 0. || self.kick_v != 0. {
            let w = 70_f32.sqrt();
            let (sin, cos) = (w * dt).sin_cos();
            let (x, v, decay) = (self.kick, self.kick_v, (-10. * dt).exp());
            self.kick = decay * (x * cos + (v + 10. * x) * sin / w);
            self.kick_v = decay * (v * cos - (170. * x + 10. * v) * sin / w);
            if self.kick.abs() + self.kick_v.abs() < 1e-7 { (self.kick, self.kick_v) = (0., 0.); }
        }
        self.knock *= 1. - k(7.);
        self.fall += ((p.act == Act::Dead) as u8 as f32 - self.fall) * k(3.5);
        // Plant on the back foot before the strike, then come over it as the boot comes down.
        let pose = gem_core::kick::pose_with(p.act_t, p.kick_windup());
        let brace = if p.act != Act::Kick || self.calm { 0. }
            else if pose < 0.5 { (pose * 3.).min(1.) }
            else { ((1. - pose) * 2.).clamp(0., 1.) };
        self.back += (brace - self.back) * k(if brace > self.back { 22. } else { 14. });
        let rock = if bob && p.vz == 0. && !p.motion.slide && !p.motion.swim && !p.climbing() { self.gait } else { 0. };
        let s = (self.stride * TAU / 2.).sin();
        // Down on the bad leg, every other step.
        let limp = w.player.wounds.of(gem_core::wounds::Ail::Leg) * s.max(0.).powi(2) * if self.calm { 0. } else { rock };
        // No further back than a head is from its own shoulders, so it is never in a wall.
        let (away, down) = (self.back * LEANS.0, self.back * LEANS.1);
        self.eye = [x - self.yaw.cos() * away, y - self.yaw.sin() * away, self.ground + mix(p.eyes(), 0.3, self.fall) + (s * s - 0.5) * 0.055 * rock - limp * 0.06 - down];
        let side = if bob { p.vy * self.yaw.cos() - p.vx * self.yaw.sin() } else { 0. };
        let lean = (self.stride * TAU / 2.).cos() * 0.0035 * rock + limp * 0.02 + self.knock * 0.09 + self.fall * 0.5 + side * 0.0012 - self.back * LEANS.2;
        self.aim(self.yaw, self.pitch + self.kick + self.back * LEANS.3, lean);
    }

    /// Lean over the mouth, leaving the view the player steers alone. Fit the leather even in portrait.
    pub fn pack(&mut self, w: &World, i: usize, k: f32) {
        let (Some(a), Some(b)) = (w.satchel_spot(i, 5), w.satchel_spot(i, 6)) else { return };
        let (x, y) = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        self.over_pack((x, y), w.floor.things[i].face + std::f32::consts::PI, k);
    }

    pub(crate) fn over_pack(&mut self, (x, y): (f32, f32), yaw: f32, k: f32) {
        let (s, c) = yaw.sin_cos();
        self.eye[0] = mix(self.eye[0], x - c * 0.38, k);
        self.eye[1] = mix(self.eye[1], y - s * 0.38, k);
        self.aim(self.yaw + turn(self.yaw, yaw) * k, mix(self.pitch, -1.34, k), 0.);
        let aspect = self.tan.0 / self.tan.1;
        let t = mix(self.tan.1, 0.78f32.max(0.79 / aspect), k);
        self.tan = (t * aspect, t);
    }

    /// The title screen's slow walk.
    pub fn stroll(&mut self, f: &Floor, path: &[(f32, f32)], time: f32, dt: f32) {
        if path.len() < 2 { self.eye = [f.start.0, f.start.1, EYE_H]; self.aim(0., 0., 0.); return; }
        let at = |d: f32| {
            // There and back again, easing at the ends.
            let n = (path.len() - 1) as f32;
            let u = d.clamp(0., n);
            let i = (u as usize).min(path.len() - 2);
            (mix(path[i].0, path[i + 1].0, u - i as f32), mix(path[i].1, path[i + 1].1, u - i as f32))
        };
        let n = (path.len() - 1) as f32;
        let d = (1. - (time * 0.75 / n * TAU / 2.).cos()) * 0.5 * n;
        let back = (time * 0.75 / n).rem_euclid(2.) > 1.;
        let (x, y) = at(d);
        let to = at(if back { d - 3.5 } else { d + 3.5 });
        let want = if (to.0 - x).hypot(to.1 - y) > 0.5 { (to.1 - y).atan2(to.0 - x) } else { self.yaw + 0.3 };
        let k = if self.placed { 1. - (-dt * 0.9).exp() } else { 1. };
        if !self.placed { self.yaw = want; self.ground = f.ground_at(x, y); self.placed = true; }
        self.yaw += turn(self.yaw, want) * k;
        self.ground += (f.ground_at(x, y) - self.ground) * k.max(dt * 3.).min(1.);
        self.eye = [x, y, self.ground + EYE_H + (time * 1.9).sin() * 0.012];
        self.aim(self.yaw + (time * 0.21).sin() * 0.16, (time * 0.17).sin() * 0.05, 0.);
    }

    /// Shaking adds to where the eyes point, not to where they are, so it never pushes them into a wall.
    pub fn shake(&mut self, t: f32, time: f32) {
        if t <= 0. { return; }
        let n = |a: f32, b: f32| (time * a).sin() * 0.6 + (time * b).sin() * 0.4;
        let (yaw, pitch) = (self.fwd[1].atan2(self.fwd[0]), self.fwd[2].clamp(-1., 1.).asin());
        self.aim(yaw + n(61., 37.3) * t * 0.05, pitch + n(53.7, 41.9) * t * 0.05, n(47.1, 29.) * t * 0.06);
    }

    /// The same eyes with whatever is held before them turned so far aside.
    pub fn turned(&self, yaw: f32, pitch: f32) -> Camera {
        let mut c = self.clone();
        if (yaw, pitch) != (0., 0.) { c.aim(self.fwd[1].atan2(self.fwd[0]) + yaw, self.fwd[2].clamp(-1., 1.).asin() + pitch, 0.); }
        c
    }

    fn aim(&mut self, yaw: f32, pitch: f32, roll: f32) {
        let ((sy, cy), (sp, cp), (sr, cr)) = (yaw.sin_cos(), pitch.sin_cos(), roll.sin_cos());
        self.fwd = [cy * cp, sy * cp, sp];
        let (r, u) = ([-sy, cy, 0.], [-cy * sp, -sy * sp, cp]);
        self.right = std::array::from_fn(|i| r[i] * cr + u[i] * sr);
        self.up = std::array::from_fn(|i| u[i] * cr - r[i] * sr);
    }

    /// Ease into the bow's sight and return as its tension leaves.
    pub fn bow_focus(&mut self, held: bool, dt: f32) {
        let target = if held { 1. } else { 0. };
        self.bow_focus += (target - self.bow_focus) * (1. - (-dt * 13.).exp());
    }

    /// `fov`: degrees across a 16:9 picture. Wider pictures see more to the sides, never less above and below.
    pub fn lens(&mut self, fov: f32, w: u32, h: u32) {
        let t = ((fov.clamp(50., 130.) + self.dash * 5.).to_radians() * 0.5).tan() * 9. / 16. * (1. - self.bow_focus * 0.23);
        self.tan = (t * w as f32 / h as f32, t);
    }

    pub fn local(&self, p: V3) -> V3 { let d = [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]]; [dot(d, self.right), dot(d, self.up), dot(d, self.fwd)] }
    /// -1..1 across the picture, y up; None behind the eye.
    pub fn project(&self, p: V3) -> Option<(f32, f32)> { let l = self.local(p); (l[2] > NEAR).then(|| (l[0] / l[2] / self.tan.0, l[1] / l[2] / self.tan.1)) }

    /// The box a ball covers on the picture as x0, y0, x1, y1 with y up, or None when it is out of sight.
    pub fn cover(&self, p: V3, r: f32) -> Option<[f32; 4]> {
        let l = self.local(p);
        if l[2] < -r || l[2] > self.far + r { return None; }
        let span = |a: f32, t: f32| {
            let d = a.hypot(l[2]);
            if d <= r * 1.001 { return Some((-1., 1.)); }
            let (mid, half) = (a.atan2(l[2]), (r / d).asin());
            let side = |v: f32| if v <= -FRAC_PI_2 + 0.01 { -1. } else if v >= FRAC_PI_2 - 0.01 { 1. } else { (v.tan() / t).clamp(-1., 1.) };
            let (lo, hi) = (side(mid - half), side(mid + half));
            (lo < hi).then_some((lo, hi))
        };
        let ((x0, x1), (y0, y1)) = (span(l[0], self.tan.0)?, span(l[1], self.tan.1)?);
        Some([x0, y0, x1, y1])
    }
    pub fn sees(&self, p: V3, r: f32) -> bool {
        let l = self.local(p);
        l[2] > -r && l[2] < self.far && l[0].abs() < l[2].max(0.) * self.tan.0 + r * (1. + self.tan.0) && l[1].abs() < l[2].max(0.) * self.tan.1 + r * (1. + self.tan.1)
    }
}

/// A walk through a floor for the title screen: from the way in to a room some way off, keeping clear of walls.
pub fn wander(f: &Floor) -> Vec<(f32, f32)> {
    let n = f.tiles.len();
    let free = |i: usize| f.tiles[i].open() && (f.flags[i] & SOLID == 0 || f.door_at[i] >= 0);
    // Steps beside a wall or a table cost more than steps down the middle.
    let near: Vec<u32> = (0..n).map(|i| {
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).filter(|(a, b)| { let (x, y) = (x + a, y + b); x < 0 || y < 0 || x >= f.w || y >= f.h || !free((y * f.w + x) as usize) }).count() as u32
    }).collect();
    let mut best = vec![(u32::MAX, usize::MAX); n];
    let mut heap = std::collections::BinaryHeap::new();
    let start = f.idx(f.start.0, f.start.1);
    best[start] = (0, start);
    heap.push((std::cmp::Reverse(0u32), start));
    while let Some((std::cmp::Reverse(c), i)) = heap.pop() {
        if c > best[i].0 { continue; }
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        for (a, b) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
            let (x, y) = (x + a, y + b);
            if x < 0 || y < 0 || x >= f.w || y >= f.h { continue; }
            let j = (y * f.w + x) as usize;
            let to = c + 2 + near[j];
            if free(j) && to < best[j].0 { best[j] = (to, i); heap.push((std::cmp::Reverse(to), j)); }
        }
    }
    let Some(end) = f.rooms.iter().filter(|r| (2..=4).contains(&r.dist)).filter_map(|r| { let i = f.idx(r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.); (best[i].0 < u32::MAX).then_some((r.dist, i)) }).max().map(|e| e.1) else { return vec![f.start] };
    let mut tiles = vec![];
    let mut i = end;
    while i != start { tiles.push((i as i32 % f.w, i as i32 / f.w)); i = best[i].1; }
    tiles.push((start as i32 % f.w, start as i32 / f.w));
    tiles.reverse();
    // Round the corners off.
    (0..tiles.len()).map(|i| {
        let (a, b) = (i.saturating_sub(2), (i + 2).min(tiles.len() - 1));
        let k = (b - a + 1) as f32;
        let (sx, sy) = tiles[a..=b].iter().fold((0., 0.), |s, t| (s.0 + t.0 as f32 + 0.5, s.1 + t.1 as f32 + 0.5));
        (sx / k, sy / k)
    }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn recoil_survives_a_hitch_and_tracks_the_same_arc() {
        let world = World::lab(5);
        let after = |frames: usize| {
            let mut c = Camera::default();
            c.recoil(1.);
            for _ in 0..frames { c.follow(&world, 0., View::default(), 1., 0.1 / frames as f32, false); }
            (c.kick, c.kick_v)
        };
        let (x, v) = after(1);
        assert!(x > 0. && v < 0.);
        for n in [3, 6, 12, 24] {
            let (y, u) = after(n);
            assert!((x - y).abs() < 1e-6 && (v - u).abs() < 1e-6);
        }
    }

    use super::*;

    /// Runs sideways for a second. The tilt of the picture, how far the eyes stray from their height, and half its width.
    fn sidestep(bob: bool) -> (f32, f32, f32) {
        let mut w = World::lab(5);
        let (mut c, mut tilt, mut rocks) = (Camera::default(), 0f32, 0f32);
        (w.player.vy, w.player.sprinting) = (DASH, true);
        for _ in 0..60 {
            c.follow(&w, 0., View::default(), 1., DT, bob);
            (tilt, rocks) = (tilt.max(c.right[2].abs()), rocks.max((c.eye[2] - EYE_H - w.floor.ground_at(w.player.x, w.player.y)).abs()));
        }
        c.lens(90., 1600, 900);
        (tilt, rocks, c.tan.0)
    }

    #[test]
    fn with_head_bob_off_nothing_moves_the_eyes_but_the_player() {
        let (tilt, rocks, wide) = sidestep(false);
        assert!(tilt < 1e-6 && rocks < 1e-4 && (wide - 1.).abs() < 1e-4, "{tilt} {rocks} {wide}");
        let (tilt, rocks, wide) = sidestep(true);
        assert!(tilt > 0.008 && rocks > 0.01 && wide > 1.05, "{tilt} {rocks} {wide}");
    }
}
