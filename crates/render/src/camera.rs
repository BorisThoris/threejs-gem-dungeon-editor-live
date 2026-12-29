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
    placed: bool, /// The place the eyes are in.
    place: Option<gem_core::places::PlaceId>, /// Height of the ground underfoot, smoothed over steps.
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
    /// Through a hole only this rectangle is visible: x0, y0, x1, y1 with y up.
    pub through: Option<[f32; 4]>,
}

impl Camera {
    /// How far off anything that stands on the ground is still drawn.
    pub fn reach(&self) -> f32 { if self.far > FAR { 60. } else { 26. } }
    pub fn forget(&mut self) { self.placed = false; }
    /// Whether the eyes come into this place through a hole: then they go on as they were, and nothing about them is forgotten.
    pub fn comes_along(&self, w: &World) -> bool { self.placed && self.place.is_some_and(|p| w.links().joins(p, w.floor.place)) }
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
        // The same eyes in another place's measure.
        if let Some(from) = self.place.replace(w.floor.place).filter(|f| *f != w.floor.place && w.links().joins(*f, w.floor.place)) {
            self.eye = w.links().lie(w.floor.place).local_of(w.links().lie(from).world_of([self.eye[0], self.eye[1], self.ground]));
            self.ground = self.eye[2];
        }
        self.swing_heading = if self.calm { 0. } else { p.swing_view_heading(alpha) };
        let yaw = view.yaw + self.swing_heading;
        let ground = height.unwrap_or_else(|| if w.floor.tall || p.moves_vertically() { mix(p.pz, p.z, alpha) } else { w.floor.ground_at(x, y) }) + heap - w.mire.me();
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
        if let Some(r) = w.streams.at(&w.floor, self.eye[0], self.eye[1]) {
            self.eye[2] = self.clear_of(self.eye[2], r.z);
        }
        let side = if bob { p.vy * self.yaw.cos() - p.vx * self.yaw.sin() } else { 0. };
        let lean = (self.stride * TAU / 2.).cos() * 0.0035 * rock + limp * 0.02 + self.knock * 0.09 + self.fall * 0.5 + side * 0.0012 - self.back * LEANS.2;
        self.aim(self.yaw, self.pitch + self.kick + self.back * LEANS.3, lean);
    }

    /// An eye never lies right in the face of water: what is nearer than `NEAR` is not drawn, and it would be cut off in a straight line
    /// with its bed showing below. It is over it or under it by as much as the farthest corner of that is away.
    fn clear_of(&self, z: f32, water: f32) -> f32 {
        let least = NEAR * (1. + self.tan.0 * self.tan.0 + self.tan.1 * self.tan.1).sqrt();
        if (z - water).abs() >= least { z } else if z >= water { water + least } else { water - least }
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
        let [a, b, c, d] = self.through.unwrap_or([-1., -1., 1., 1.]);
        let (x0, y0, x1, y1) = (x0.max(a), y0.max(b), x1.min(c), y1.min(d));
        (x0 < x1 && y0 < y1).then_some([x0, y0, x1, y1])
    }
    pub fn sees(&self, p: V3, r: f32) -> bool {
        let l = self.local(p);
        if let Some([x0, y0, x1, y1]) = self.through {
            let (z, rx, ry) = (l[2].max(0.), r * (1. + self.tan.0), r * (1. + self.tan.1));
            if l[0] < x0 * self.tan.0 * z - rx || l[0] > x1 * self.tan.0 * z + rx || l[1] < y0 * self.tan.1 * z - ry || l[1] > y1 * self.tan.1 * z + ry { return false; }
        }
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
    /// What is seen through a hole is what one sees and lies in that part of the picture; without a hole nothing is asked.
    #[test]
    fn through_a_hole_one_sees_a_part_of_the_picture() {
        let world = World::lab(5);
        let mut c = Camera::default();
        c.follow(&world, 0., View::default(), 1., DT, false);
        c.lens(90., 1600, 900);
        c.far = FAR;
        let at = |c: &Camera, x: f32, y: f32| std::array::from_fn::<f32, 3, _>(|k| c.eye[k] + (c.fwd[k] + c.right[k] * x * c.tan.0 + c.up[k] * y * c.tan.1) * 6.);
        let all = c.clone();
        c.through = Some([-0.2, -0.3, 0.5, 0.1]);
        for x in -9..=9 { for y in -9..=9 {
            let (x, y) = (x as f32 / 10. + 0.05, y as f32 / 10. + 0.05);
            let p = at(&c, x, y);
            assert!(all.sees(p, 0.01) && all.cover(p, 0.01).is_some());
            let inside = x > -0.2 && x < 0.5 && y > -0.3 && y < 0.1;
            assert_eq!((c.sees(p, 0.01), c.cover(p, 0.01).is_some()), (inside, inside), "{x} {y}");
        } }
        // A large lamp beside it shines in, and no further than the hole.
        let [a, _, b, _] = c.cover(at(&c, 0.8, 0.), 3.).unwrap();
        assert!(a >= -0.2 && b == 0.5);
    }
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

    /// Falls through a hole with the gun still kicking, at so many pictures a second. In no picture do the eyes go further than the fall itself
    /// takes them, and what throws them back goes on as if there were no hole. Eyes that forget where they were would jump there, by as much as
    /// they are behind the feet.
    #[test]
    fn a_hole_is_nothing_to_the_eyes() {
        use gem_core::Input;
        for hz in [30, 60, 144, 240] {
            let mut w = World::lab_two(5);
            let (h, was) = (w.links().holes[0].clone(), w.floor.place);
            w.lab_stand(h.x as f32 + 0.8, h.y as f32 + 1.);
            (w.player.z, w.player.pz) = (0., 0.);
            let (mut c, mut alone, mut forgets, look) = (Camera::default(), Camera::default(), Camera::default(), View { yaw: w.player.face, pitch: -0.4 });
            let (mut owed, mut last, mut crossed, mut after, mut fastest) = (0., None::<V3>, false, 0, 0f32);
            let mut jumps = 0.;
            for n in 0..hz * 2 {
                owed += 60. / hz as f32;
                while owed >= 0.999 { owed -= 1.; w.step(&Input::default()); }
                let there = w.floor.place != was;
                // A shot in the first picture of the fall through the hole's plane, or just before.
                if n == hz / 8 { c.recoil(2.); alone.recoil(2.); }
                c.follow(&w, 0., look, owed.clamp(0., 1.), 1. / hz as f32, true);
                if there && !crossed { forgets.forget(); }
                forgets.follow(&w, 0., look, owed.clamp(0., 1.), 1. / hz as f32, true);
                if there && !crossed { jumps = (c.eye[2] - forgets.eye[2]).abs(); }
                alone.follow(&World::lab(5), 0., look, 1., 1. / hz as f32, true);
                assert_eq!((c.kick, c.kick_v), (alone.kick, alone.kick_v), "{hz} a second, picture {n}");
                let eye = w.links().lie(w.floor.place).world_of(c.eye);
                if let Some(last) = last {
                    let (went, falls) = ((0..3).map(|k| (eye[k] - last[k]).powi(2)).sum::<f32>().sqrt(), w.player.vz.abs() / hz as f32);
                    fastest = fastest.max(w.player.vz.abs());
                    // A picture may hold a step more or less than the one before; at thirty it is two of them.
                    assert!(went < falls + 0.06, "{hz} a second, picture {n}: {went:.3} at {:.1}, crossed {crossed}, there {there}", w.player.vz);
                }
                if there { crossed = true; after += 1; }
                last = Some(eye);
                if after > hz / 12 { break; }
            }
            assert!(crossed && fastest > 3., "{hz}: fell at {fastest}");
            println!("{hz} a second: whoever forgets jumps by {jumps:.3} of a tile");
            assert!(hz < 144 || jumps > 0.06, "{hz}: this would not have seen it, {jumps}");
        }
    }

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

    /// Wherever they look, no corner of what is too near to be drawn is on the other side of the water.
    #[test]
    fn water_is_never_cut_off_before_the_eyes() {
        let mut c = Camera::default();
        for fov in [50., 90., 130.] { c.lens(fov, 1920, 1080); for k in -40..=40 {
            let z = c.clear_of(1. + k as f32 * 0.01, 1.);
            assert!((z - 1. - k as f32 * 0.01).abs() < 0.14 && (z >= 1.) == (k >= 0), "{z} from {k}");
            for (pitch, roll) in (-15..=15).flat_map(|p| [-0.2, 0., 0.2].map(|r| (p as f32 * 0.1, r))) {
                c.aim(0.4, pitch, roll);
                for (a, b) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
                    let at = z + NEAR * (c.fwd[2] + c.right[2] * a * c.tan.0 + c.up[2] * b * c.tan.1);
                    assert!((at - 1.) * (z - 1.) >= -1e-6, "fov {fov}, eye {z}, pitch {pitch}: a corner at {at}");
                }
            }
        } }
    }
    #[test]
    fn with_head_bob_off_nothing_moves_the_eyes_but_the_player() {
        let (tilt, rocks, wide) = sidestep(false);
        assert!(tilt < 1e-6 && rocks < 1e-4 && (wide - 1.).abs() < 1e-4, "{tilt} {rocks} {wide}");
        let (tilt, rocks, wide) = sidestep(true);
        assert!(tilt > 0.008 && rocks > 0.01 && wide > 1.05, "{tilt} {rocks} {wide}");
    }
}
