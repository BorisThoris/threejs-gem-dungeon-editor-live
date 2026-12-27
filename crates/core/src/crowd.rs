//! How creatures on foot meet one another after choosing where to step.

use crate::ether::Cut;
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, crowd::*};
use gem_matter::same::{Alike, Same};
use gem_matter::{V, plan};

struct Body {
    k: usize,
    from: V,
    step: V,
    radius: f32,
    along: V,
    broad: f32,
    height: f32,
}

impl Body {
    fn of(k: usize, m: &Mob) -> Self {
        let (wide, tall) = plan(m.figure()).size;
        let low = if matches!(m.mode, Mode::Down | Mode::Sleep) { 1. } else { m.crawl_low() };
        let (sin, cos) = m.face.sine_cosine();
        let radius = (wide * 0.5).clamp(RADIUS.0, RADIUS.1);
        let length = (tall * low * LENGTH).smaller(RADIUS.1);
        Self {
            k,
            from: V(m.px, m.py, 0.),
            step: V(m.x - m.px, m.y - m.py, 0.),
            radius,
            along: V(cos, sin, 0.) * length,
            broad: radius + length,
            height: tall * (1. - low * LOWERS),
        }
    }

    fn reach(&self, n: V) -> f32 { self.radius + self.along.dot(n).abs() }
}

impl World {
    pub(crate) fn crowd_step(&mut self, mobs: &mut [Mob]) {
        // A body already thrown goes through the impact path in flung_step.
        let people: Vec<_> = mobs.iter().enumerate().filter(|(_, m)| m.fightable() && !m.flies() && m.flung == (0., 0.) && m.h <= LEAVES).map(|(k, m)| Body::of(k, m)).collect();
        for (i, a) in people.iter().enumerate() {
            for b in &people[i + 1..] {
                let (left, right) = mobs.split_at_mut(b.k);
                self.crowd_pair(&mut left[a.k], &mut right[0], a, b);
            }
        }
        for b in people {
            let m = &mut mobs[b.k];
            if V(m.x - m.px, m.y - m.py, 0.) == b.step { continue; }
            self.stops_at_the_shop(m);
            m.room = self.floor.room_of(m.x, m.y);
        }
    }

    fn crowd_pair(&mut self, a: &mut Mob, b: &mut Mob, sa: &Body, sb: &Body) {
        let gap = V(b.x - a.x, b.y - a.y, 0.);
        let broad = sa.broad + sb.broad;
        if gap.dot(gap) >= broad * broad { return; }
        let (az, bz) = (a.z + a.h, b.z + b.h);
        let top = (az + sa.height).smaller(bz + sb.height);
        let floor = az.larger(bz);
        if top <= floor { return; }

        let distance = gap.len();
        let motion = sa.step - sb.step;
        let n = if distance > SEAM { gap * (1. / distance) } else if motion.len() > SEAM { motion.norm() } else { V(if a.id < b.id { 1. } else { -1. }, 0., 0.) };
        let want = sa.reach(n) + sb.reach(n);
        if want <= distance { return; }
        let z = (floor + top) * 0.5;
        if !crate::nav::sees(&self.floor, (a.x, a.y, z), (b.x, b.y, z), false) { return; }

        let (wa, wb) = (self.crowd_weight(a), self.crowd_weight(b));
        if wa + wb == 0. { return; }
        let a_takes = wa / (wa + wb);
        let b_takes = 1. - a_takes;
        let closing = motion.dot(n).larger(0.);
        let room = (want - distance).smaller(SEPARATE + closing * YIELDS);
        let left = self.crowd_slide(a, -n, sa.radius, room * a_takes);
        let right = if b_takes > 0. { self.crowd_slide(b, n, sb.radius, room * b_takes + left) } else { left };
        if a_takes > 0. { self.crowd_slide(a, -n, sa.radius, right); }

        // Only a new, hard contact takes someone's balance. A queue pressing against a wall
        // cannot make the same impact on every step.
        if (sb.from - sa.from).dot(n) + SEAM >= want {
            let speed = closing / DT;
            self.crowd_reel(a, -n, speed * a_takes);
            self.crowd_reel(b, n, speed * b_takes);
        }
    }

    /// What a given push can move, less when a load-bearing foot grips the floor.
    fn crowd_weight(&self, m: &Mob) -> f32 {
        let mass = crate::kick::unmoved(m);
        if !mass.is_finite() || m.stuck > 0. { return 0.; }
        let hold = if m.grounded() && !m.falling() && m.mode != Mode::Down { m.ground_support() * self.grips(m.x, m.y) } else { 0. };
        1. / (mass.larger(1.) * (1. + hold * BRACES))
    }

    /// Make room through the same walls and edges as a step, and return what those stopped.
    fn crowd_slide(&self, m: &mut Mob, n: V, radius: f32, far: f32) -> f32 {
        if far <= SEAM { return 0.; }
        let (x, y) = (m.x, m.y);
        self.mob_slides(m, n.0 * far, n.1 * far, radius, true);
        (far - ((m.x - x) * n.0 + (m.y - y) * n.1)).larger(0.)
    }

    fn crowd_reel(&mut self, m: &mut Mob, n: V, speed: f32) {
        if speed < REELS_AT || matches!(m.mode, Mode::Down | Mode::Sleep | Mode::Stagger) { return; }
        m.reel(REELS_FOR);
        self.gives_way(m, n.1.arctangent2(n.0), speed * REELS_PUSH, false, Cut::None);
    }
}
