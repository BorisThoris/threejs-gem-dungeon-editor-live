//! One boot path finds the first fitted grain on the body or what it carries.

use super::{ARC, ASIDE, HIGHEST, LOWEST, SOLE};
use crate::contact::Point;
use crate::ether::{Body, Cut};
use crate::sim::angle_gap;
use crate::state::{Mob, World};
use crate::tuning::{kick::DROPS, wall_pose::SKIN};
use crate::wall_pose::{Room, breadth};
use gem_matter::same::{Alike, Same};
use gem_matter::bones::frame;
use gem_matter::{Figure, Part, Slot, Stuff, V, plan};

#[derive(Clone, Copy)]
pub(super) struct KickContact {
    pub at: V, pub way: V, pub angle: f32, pub stuff: Stuff,
    pub bone: usize, pub velocity: (f32, f32),
    pub shield: Option<(usize, V)>,
}

impl KickContact {
    pub fn cut(self, ground: f32) -> Cut { Cut::Ball { eye: self.at - V(0., 0., ground), dir: self.way } }
}

#[derive(Clone, Copy)]
struct Grain { at: V, radius: f32, stuff: Stuff, index: usize }

fn grain(body: &Body, p: &[Part], base: V, size: f32, index: usize, slot: &Slot) -> Grain {
    let part = &p[slot.part as usize];
    Grain { at: part.put(slot.at) + base, radius: size * slot.big * breadth(part) * SKIN,
        stuff: body.skin.get(index).map_or(slot.stuff, |s| s.stuff), index }
}

impl World {
    /// An assisted kick chooses a bearing into the target's body, then sweeps along that bearing.
    pub(super) fn kick_fitted(&self, m: &Mob, reach: f32) -> Option<(f32, f32, KickContact)> {
        let p = &self.player;
        let f = m.figure();
        let bp = plan(f);
        let (wide, high) = bp.size;
        let far = (m.x - p.x).hypotenuse(m.y - p.y);
        if far > reach + m.contact_radius().larger(wide.larger(high)) + SOLE { return None; }
        let z = if self.floor.tall || p.moves_vertically() { p.z } else { self.floor.ground_at(p.x, p.y) };
        let base = V(0., 0., m.pose_root(&self.floor, 1.).2);
        let mut parts = Vec::new();
        m.stand_in(self, 1., &mut parts, &mut Default::default());
        let body: Vec<_> = m.contact_grains().map(|(i, s)| grain(&m.body, &parts, base, bp.grain, i, s)).collect();
        let grip = m.shield.as_ref().map(|_| m.shield_grip(&parts) + base);
        let shield = if let Some(h) = &m.shield {
            m.fit_shield(self, 1., &mut parts);
            let plan = plan(Figure::Shield);
            plan.slots.iter().enumerate().filter(|(i, _)| h.body.skin.get(*i).is_some_and(|s| s.held))
                .map(|(i, s)| grain(&h.body, &parts, base, plan.grain, i, s)).collect::<Vec<_>>()
        } else { Vec::new() };

        let assisted = body.iter().filter_map(|g| {
            let (dx, dy) = (g.at.0 - p.x, g.at.1 - p.y);
            let (d, angle) = (dx.hypotenuse(dy), dy.arctangent2(dx));
            let off = angle_gap(angle, p.face);
            (d <= reach + g.radius && (d <= 0.3 || off <= ARC.to_radians())
                && (g.at.2 - z - self.boot_high(d)).abs() <= SOLE + g.radius)
                .then_some((d + off * ASIDE, angle))
        }).min_by(|a, b| a.0.against(&b.0));
        let angle = assisted.map_or(p.face, |(_, angle)| angle);
        let (s, c) = angle.sine_cosine();
        let point = |d| V(p.x + c * d, p.y + s * d, z + self.boot_high(d));
        let room = Room::around_world(self, point(0.), reach + HIGHEST + SOLE);

        // At the two height limits the centre of the boot moves level.
        let slope = self.sim.pitch.tangent();
        let start = p.eyes() - DROPS;
        let mut cuts = [0., reach, reach, reach];
        if slope != 0. {
            cuts[1] = ((LOWEST - start) / slope).clamp(0., reach);
            cuts[2] = ((HIGHEST - start) / slope).clamp(0., reach);
            cuts.sort_by(Same::against);
        }
        for span in cuts.windows(2) {
            let (lo, hi) = (span[0], span[1]);
            if lo == hi { continue; }
            let (from, to) = (point(lo), point(hi));
            let line = Point::segment(from, to);
            let mut first = None;
            let targets = shield.iter().map(|g| (g, grip.map(|at| (g.index, at)))).chain(body.iter().map(|g| (g, None)));
            for (g, shield) in targets {
                let Some(t) = line.enters(g.at, SOLE + g.radius) else { continue; };
                if first.as_ref().is_none_or(|(was, _, _)| t < *was) { first = Some((t, g, shield)); }
            }
            // Certify the same path through fitted scenery, including a leaf outside its doorway tiles.
            let (t, end) = first.map_or((1., to), |(t, _, _)| (t, from.lerp(to, t)));
            if room.shut(from, SOLE) || room.sweep(from, end, SOLE).is_some() { return None; }
            if let Some((_, g, shield)) = first {
                let d = lo + (hi - lo) * t;
                let at = g.at + (end - g.at).norm() * g.radius;
                let part = shield.map_or_else(|| bp.slots[g.index].part as usize, |_| m.shield_hand_part());
                let skeleton = frame(f);
                let bone = skeleton.of[part] as usize;
                let local = shield.map_or(at, |(_, grip)| grip) - base;
                let velocity = m.limp.as_ref().filter(|l| l.limbs.len() == skeleton.bones.len()).and_then(|l| l.limbs.get(bone))
                    .filter(|l| l.mass > 0.).map_or_else(|| m.impact_velocity(), |l| {
                        let v = l.speed_at(local - l.at);
                        (v.0, v.1)
                    });
                return Some((d + angle_gap(angle, p.face) * ASIDE, d,
                    KickContact { at, way: (to - from).norm(), angle, stuff: g.stuff, shield, bone, velocity }));
            }
        }
        None
    }
}
