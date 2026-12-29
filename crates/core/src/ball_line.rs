//! One first-contact query shared by the sights, a powder ball and the one electrical discharge.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use gem_matter::{V, plan};
use crate::contact::Point;
use crate::tuning::contact::COVER_GRAIN;
use super::*;
use crate::adrift::{Weight, weight_at};
use crate::tuning::adrift::{PIECE, BENDS};

pub(super) struct LineOfFire {
    pub eye: f32, pub flat: f32, pub block: Option<(f32, usize, usize)>, pub line: f32, pub far: f32,
    pub mob: Option<usize>, pub mob_cut: Option<Cut>, pub thing: Option<usize>, pub mound: Option<f32>, pub shard: Option<crate::shards::ShardHit>,
    pub roof: Option<crate::pieces::RoofHit>,
    pub stop: f32, pub contact: (f32, f32),
    pub root: Option<(usize, usize, f32)>, pub rope: Option<usize>, pub floor: Option<(f32, f32)>,
}
#[derive(Clone, Copy)]
pub(super) struct Ball { pub x: f32, pub y: f32, pub a: f32, pub reach: f32, pub flown: f32, pub bent: bool }
impl World {
    /// Stop on the first occupied segment. A shot that never encounters a field keeps the
    /// usual full-length query, including the sights' allowance for things hung on walls.
    pub(super) fn ball_line(&self, x: f32, y: f32, a: f32, reach: f32, mobs: &[Mob]) -> (Ball, LineOfFire) {
        let start = Ball { x, y, a, reach, flown: 0., bent: false };
        if self.adrift_near(x, y, reach) {
            let mut b = start;
            // Each probe uses its own origin, including the straight portion on the
            // way into a field. Never step through a rope or floor before the bend.
            for _ in 0..(reach / PIECE).ceil() as usize {
                b.reach = PIECE.smaller(reach - b.flown);
                let w = weight_at(self, b.x, b.y);
                if w != Weight::PLAIN {
                    b.bent = true;
                    b.a = (b.a.sine() + w.y * BENDS * b.reach).arctangent2(b.a.cosine() + w.x * BENDS * b.reach);
                }
                let l = self.ball_segment(Ball { bent: true, ..b }, mobs);
                if l.stop < b.reach || l.thing.is_some() || l.mob.is_some() || l.shard.is_some() || l.root.is_some() || l.rope.is_some() || l.floor.is_some() || b.flown + b.reach >= reach {
                    if b.bent { return (b, l); }
                    break;
                }
                let (dy, dx) = b.a.sine_cosine();
                (b.x, b.y, b.flown) = (b.x + dx * b.reach, b.y + dy * b.reach, b.flown + b.reach);
            }
        }
        (start, self.ball_segment(start, mobs))
    }
    fn ball_segment(&self, b: Ball, mobs: &[Mob]) -> LineOfFire {
        let Ball { x, y, a, reach, flown, bent } = b;
        let (dy, dx) = a.sine_cosine();
        // Close aim on one level helps against standing bodies. A changed outline is tested along the actual line.
        let (tall, tilt) = (self.floor.tall, self.sim.pitch.tangent());
        let feet = if tall || self.player.moves_vertically() { self.player.z } else { self.floor.ground_at(x, y) };
        let eyes = self.player.eyes();
        let eye = feet + eyes - 0.1 - self.mire.me() + tilt * flown;
        // Through a hole in a wall, or into what is left about it.
        let through = nav::shot_in(self, (x, y, eye), (dx, dy, tilt), reach);
        let cap = through.roof.filter(|r| r.bore.is_some());
        let (flat, block, line) = (cap.map_or(through.wall, |r| r.along.smaller(through.wall)), through.stone, through.line());
        let mut far = line;
        let local = V(x, y, eyes - 0.1 + tilt * flown);
        let mut floor = if bent { self.floor_along(x, y, a, reach, flown) } else { None };
        if let Some((u, v)) = floor { far = far.smaller((u - x).hypotenuse(v - y)); }
        let clears_slope = |d| through.slope.is_none_or(|slope| d < slope);
        let lined = |target_feet: f32, d: f32, far: f32, first: bool, wall_slack: f32| {
            if !clears_slope(d) { return false; }
            let d = d - wall_slack;
            if !tall { return d < far; }
            if (target_feet - eye + eyes - 0.1).abs() <= crate::heights::CLIMB { return d < if first { flat } else { far }; }
            d < far && (-0.4..2.3).contains(&(eye + tilt * d - target_feet))
        };
        // On one level what is heaped stops it nevertheless, if it lies between the eye and the middle of whom it is meant for.
        let behind = |high: f32, d: f32| !tall && d > 0.2 && self.floor.mound_ahead((x, y, eye), a, (self.floor.ground_at(x + dx * d, y + dy * d) + high - eye) / d, d).is_some();
        // How far along the line a body of this width is met.
        let meet = |tx: f32, ty: f32, r: f32| { let (ux, uy) = (tx - x, ty - y); let along = ux * dx + uy * dy; let off = (ux * dy - uy * dx).abs(); (along > 0. && off < r).then(|| (along - (r * r - off * off).sqrt()).larger(0.05)) };
        let (mut mob, mut mob_cut, mut thing) = (None, None, None);
        let ray = Point::segment(V(x, y, eye), V(x + dx * line, y + dy * line, eye + tilt * line));
        let mut parts = Vec::new();
        let mut spare = [Vec::new(), Vec::new()];
        for (i, m) in mobs.iter().enumerate().filter(|(_, m)| m.fightable()) {
            if m.posed_contact() {
                let r = m.contact_radius();
                let (ux, uy) = (m.x - x, m.y - y);
                let along = ux * dx + uy * dy;
                if along < -r || along > far + r || (ux * dy - uy * dx).abs() > r { continue; }
                m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut parts, &mut spare);
                let near = plan(m.figure()).grain * COVER_GRAIN;
                let local = ray.on(m.z);
                let hit = m.contact_slots().filter_map(|s| local.enters(parts[s.part as usize].put(s.at), near * s.big.larger(0.65))).reduce(Alike::smaller);
                if let Some(d) = hit.map(|u| u * line).filter(|d| *d < far && (tall || self.floor.mound_ahead((x, y, eye), a, tilt, *d).is_none())) {
                    (far, mob, mob_cut) = (d, Some(i), Some(ray.cut(m.z)));
                }
                continue;
            }
            let r = match m.kind { MobKind::Warden | MobKind::Keeper => 0.6, MobKind::Rat | MobKind::Louse | MobKind::Stoat | MobKind::Chiton | MobKind::Toad => 0.3, MobKind::Crown => 1., _ => 0.42 };
            if let Some(d) = meet(m.x, m.y, r).filter(|d| lined(m.z + if tall { m.h } else { 0. }, *d, far, mob.is_none(), 0.) && !behind(if r < 0.4 { LOW_MIDDLE } else { nav::WAIST }, *d)) { (far, mob, mob_cut) = (d, Some(i), None); }
        }
        for (i, t) in self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && (takes_blows(t.kind) || is_alight(t))) {
            // A torch hangs on the very wall that stops the ball.
            if crate::elder::is_elder(t.kind) {
                let cos = self.sim.pitch.cosine();
                let hit = if bent { self.elder_along(i, local, a, far / cos, 0.08).map(|(_, d)| d * cos) } else { self.elder_met(i, a, far + 0.6, 0.08).map(|(_, d)| d) };
                if let Some(d) = hit.filter(|d| clears_slope(*d)) { (far, mob, thing) = (d, None, Some(i)); }
                continue;
            }
            let slack = if t.kind == ThingKind::Torch && mob.is_none() { 0.2 } else { 0. };
            if let Some(d) = meet(t.x, t.y, 0.38).filter(|d| lined(if tall { self.floor.foot_of(t) } else { 0. }, *d, far, mob.is_none() && thing.is_none(), slack) && !behind(if is_hung(t.kind) { nav::WAIST } else { LOW_MIDDLE }, *d)) { (far, mob, thing) = (d, None, Some(i)); }
        }
        let mound = if tall || mob.is_some() || thing.is_some() { None } else { self.floor.mound_ahead((x, y, eye), a, tilt, far) };
        let shard = self.shard_along(x, y, a, far, eye);
        let stop = far.smaller(mound.unwrap_or(far)).smaller(shard.map_or(far, |q| q.along));
        // Roots measure along the sloping ray, ropes from a world-height eye. The segment
        // and its remaining range are horizontal, so convert only at those boundaries.
        let mut root = None;
        let mut rope = None;
        let mut d = stop;
        if bent {
            let cos = self.sim.pitch.cosine();
            root = self.root_along(V(x, y, eye), a, stop / cos, 0.04).map(|(i, k, t)| (i, k, t * cos));
            if let Some((_, _, t)) = root { d = t; }
            if let Some((i, t)) = self.rope_along(V(x, y, eye), a, d / cos, crate::tuning::ropes::BALL) {
                (root, rope, d) = (None, Some(i), t * cos);
            }
            if floor.is_some_and(|(u, v)| (u - x).hypotenuse(v - y) > stop + 1e-4) { floor = None; }
        } else if mob.is_none() && thing.is_none() {
            let at = if tilt < -0.02 && cap.is_none() { stop.smaller((eyes - 0.1) / -tilt) } else { stop };
            d = self.root_ahead(a, at, 0.04).map_or(at, |(_, _, d)| d);
        }
        let d = if d == through.wall { (d - 0.05).larger(0.) } else { d };
        let roof = through.roof.filter(|r| r.along <= d);
        LineOfFire { eye, flat, block, line, far, mob, mob_cut: mob.and(mob_cut), thing, mound, shard, roof, stop, contact: (x + dx * d, y + dy * d), root, rope, floor }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Soil;

    #[test]
    fn a_ball_cannot_find_a_same_level_target_through_a_ridge() {
        let mut w = World::lab(5);
        w.floor.things.clear();
        w.mobs.clear();
        w.lost.clear();
        // On its feet: whoever sleeps is met where they lie, and the aim is not helped.
        w.lab_guard(9.5, 6.5, false);
        w.mobs[0].set(Mode::Idle);
        w.floor.tall = true;
        w.floor.ground.fill(0.);
        w.lab_stand(5.5, 6.5);
        w.mobs[0].z = w.player.z;
        let shot = |w: &World| w.ball_line(w.player.x, w.player.y, 0., 5., &w.mobs).1;

        w.sim.pitch = -0.52f32.arctangent();
        let flat = shot(&w);
        assert!(flat.line < 3. && flat.mob == Some(0), "the first target is assisted across level ground");

        w.floor.soil = vec![Soil::Rock; w.floor.tiles.len()];
        assert_eq!(shot(&w).mob, Some(0), "level bare rock allows the same aim assistance");
        for (x, y) in [(8., 5.), (8., 7.)] { let i = w.floor.idx(x, y); w.floor.ground[i] = crate::heights::CLIMB; }
        let ridge = shot(&w);
        assert!(ridge.line < flat.line && ridge.stop == ridge.line && ridge.mob.is_none(),
            "a ridge at {} before the level plane at {} must stop the ball, got {:?}", ridge.line, flat.line, ridge.mob);
        w.sim.pitch = 0.;
        assert_eq!(shot(&w).mob, Some(0), "the same target can be hit just above the ridge");
    }
}
