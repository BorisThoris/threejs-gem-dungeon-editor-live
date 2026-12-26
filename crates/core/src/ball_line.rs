//! One first-contact query shared by the sights, a powder ball and the one electrical discharge.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;

pub(super) struct LineOfFire {
    pub eye: f32, pub flat: f32, pub block: Option<(f32, usize, usize)>, pub line: f32, pub far: f32,
    pub mob: Option<usize>, pub thing: Option<usize>, pub mound: Option<f32>, pub shard: Option<(usize, f32)>,
    pub stop: f32, pub contact: (f32, f32),
}
impl World {
    /// The same collision query on every piece of a bent path, including heaps and masonry.
    pub(crate) fn ball_stops(&self, x: f32, y: f32, a: f32, reach: f32, flown: f32, mobs: &[Mob]) -> bool {
        let l = self.ball_line(x, y, a, reach, flown, mobs);
        l.stop < reach || l.thing.is_some() || l.mob.is_some() || l.shard.is_some()
    }
    pub(super) fn ball_line(&self, x: f32, y: f32, a: f32, reach: f32, flown: f32, mobs: &[Mob]) -> LineOfFire {
        let (dx, dy) = (a.cosine(), a.sine());
        // On one level a ball finds what it is pointed at, high or low; to another level it has to be aimed.
        let (tall, tilt) = (self.floor.tall, self.sim.pitch.tangent());
        let eye = if tall { self.player.z } else { self.floor.ground_at(x, y) } + EYE_H - 0.1 - self.mire.me() + tilt * flown;
        // Through a hole in a wall, or into what is left about it.
        let mut flat = nav::ray(&self.floor, x, y, a, reach);
        let block = crate::masonry::stops(&self.floor, x, y, eye, tilt, a, flat);
        if let Some(b) = block { flat = b.0; }
        let line = if tall { nav::flight(&self.floor, (x, y, eye), a, tilt, reach).smaller(flat) } else { flat };
        let mut far = line;
        let lined = |feet: f32, d: f32, far: f32, first: bool| {
            if !tall { return d < far; }
            if (feet - eye + EYE_H - 0.1).abs() <= crate::heights::CLIMB { return d < if first { flat } else { far }; }
            d < far && (-0.4..2.3).contains(&(eye + tilt * d - feet))
        };
        // On one level what is heaped stops it nevertheless, if it lies between the eye and the middle of whom it is meant for.
        let behind = |high: f32, d: f32| !tall && d > 0.2 && self.floor.mound_ahead((x, y, eye), a, (self.floor.ground_at(x + dx * d, y + dy * d) + high - eye) / d, d).is_some();
        // How far along the line a body of this width is met.
        let meet = |tx: f32, ty: f32, r: f32| { let (ux, uy) = (tx - x, ty - y); let along = ux * dx + uy * dy; let off = (ux * dy - uy * dx).abs(); (along > 0. && off < r).then(|| (along - (r * r - off * off).sqrt()).larger(0.05)) };
        let (mut mob, mut thing) = (None, None);
        for (i, m) in mobs.iter().enumerate().filter(|(_, m)| m.fightable()) {
            let r = match m.kind { MobKind::Warden | MobKind::Keeper => 0.6, MobKind::Rat | MobKind::Louse | MobKind::Stoat | MobKind::Chiton => 0.3, MobKind::Crown => 1., _ => 0.42 };
            if let Some(d) = meet(m.x, m.y, r).filter(|d| lined(m.z + if tall { m.h } else { 0. }, *d, far, mob.is_none()) && !behind(if r < 0.4 { LOW_MIDDLE } else { nav::WAIST }, *d)) { (far, mob) = (d, Some(i)); }
        }
        for (i, t) in self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && (takes_blows(t.kind) || is_alight(t))) {
            // A torch hangs on the very wall that stops the ball.
            if crate::elder::is_elder(t.kind) { if let Some((_, d)) = self.elder_met(i, a, far + 0.6, 0.08) { (far, mob, thing) = (d, None, Some(i)); } continue; }
            if let Some(d) = meet(t.x, t.y, 0.38).filter(|d| lined(if tall { self.floor.foot_of(t) } else { 0. }, *d - if t.kind == ThingKind::Torch && mob.is_none() { 0.2 } else { 0. }, far, mob.is_none() && thing.is_none()) && !behind(if is_hung(t.kind) { nav::WAIST } else { LOW_MIDDLE }, *d)) { (far, mob, thing) = (d, None, Some(i)); }
        }
        let mound = if tall || mob.is_some() || thing.is_some() { None } else { self.floor.mound_ahead((x, y, eye), a, tilt, far) };
        let shard = self.shard_along(x, y, a, far, tilt * flown);
        let stop = far.smaller(mound.unwrap_or(far)).smaller(shard.map_or(far, |q| q.1));
        let d = if mob.is_none() && thing.is_none() {
            let at = if tilt < -0.02 { stop.smaller((EYE_H - 0.1) / -tilt) } else { stop };
            self.root_ahead(a, at, 0.04).map_or(at, |(_, _, d)| d)
        } else { stop };
        let d = if d == flat { (d - 0.05).larger(0.) } else { d };
        LineOfFire { eye, flat, block, line, far, mob, thing, mound, shard, stop, contact: (x + dx * d, y + dy * d) }
    }
}
