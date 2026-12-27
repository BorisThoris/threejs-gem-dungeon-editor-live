//! What a falling creature meets before it meets the ground.

use super::{Meeting, Standing, Step, Volume, edges};
use crate::state::{Mob, World};
use crate::tuning::{crowd::SEAM, falls::BEARS_UP};
use gem_matter::same::{Alike, Same};
use gem_matter::{V, plan};

#[derive(Clone, Copy)]
pub(crate) enum Bearing { Alive(usize), Rest(usize) }

impl Volume {
    /// A vertical sweep meets the first face which can hold weight from above.
    fn bears(&self, b: &Self, lift: f32, fall: f32) -> Option<Meeting> {
        let at = self.at + V(0., 0., lift);
        let start = b.at - at;
        let reach = self.reach + b.reach + fall;
        if start.dot(start) > reach * reach { return None; }
        let mut enters = -f32::MAX;
        let mut leaves = 1.;
        let mut n = V::default();
        let cross = self.edges.into_iter().flat_map(|x| b.edges.map(|y| x.cross(y)));
        for axis in self.faces.into_iter().chain(b.faces).chain(cross) {
            let span = axis.len();
            if span <= SEAM { continue; }
            let axis = axis * (1. / span);
            let wide = self.width(axis) + b.width(axis);
            let was = start.dot(axis);
            if axis.2.abs() <= SEAM {
                if was.abs() >= wide { return None; }
                continue;
            }
            let by = -fall * axis.2;
            let a = (was - wide) / by;
            let b = (was + wide) / by;
            let enter = a.smaller(b);
            if enter > enters { (enters, n) = (enter, axis * by.signum()); }
            leaves = leaves.smaller(a.larger(b));
            if enters > leaves || leaves < 0. { return None; }
        }
        if enters < -SEAM || n.2 > -BEARS_UP { return None; }
        let time = enters.larger(0.);
        let at = (at + V(0., 0., -fall * time) + b.at + n * (self.width(n) - b.width(n))) * 0.5;
        Some(Meeting { at, n, time, deep: 0. })
    }
}

impl World {
    pub(crate) fn crowd_support(&self, mobs: &[Mob], i: usize, lift: f32, down: f32, unborne: &[bool]) -> Option<(Bearing, Meeting)> {
        let a = &mobs[i];
        let sa = Step::of(i, a);
        let mut pose = Vec::new();
        let mut spare = [const { Vec::new() }; 2];
        let mut body = None;
        let mut first: Option<(Bearing, Meeting, u32)> = None;
        let mut meet = |who, id: u32, parts: &[Option<Volume>]| {
            let a = body.get_or_insert_with(|| Standing::of(self, a, &mut pose, &mut spare));
            for x in a.parts.iter().flatten() { for y in parts.iter().flatten() {
                let Some(m) = x.bears(y, lift, down + lift) else { continue };
                if first.is_none_or(|(_, p, before)| m.time.against(&p.time).then_with(|| id.cmp(&before)).is_lt()) { first = Some((who, m, id)); }
            } }
        };
        let mut pose = Vec::new();
        let mut spare = [const { Vec::new() }; 2];
        for (j, b) in mobs.iter().enumerate() {
            if j == i || unborne.get(j).copied().unwrap_or(false) || !b.fightable() || b.flies() || b.falling() || b.z >= a.z || !sa.close(&Step::of(j, b), a, b, V::default()) { continue; }
            let b_pose = Standing::of(self, b, &mut pose, &mut spare);
            meet(Bearing::Alive(j), b.id, &b_pose.parts);
        }
        for (j, b) in self.lost.iter().enumerate() {
            if !b.rests || b.limp.is_none() { continue; }
            let p = plan(b.figure);
            let (wide, tall) = p.size;
            if (a.x - b.at.0).hypotenuse(a.y - b.at.1) >= sa.broad + wide + tall { continue; }
            let base = V(0., 0., self.floor.ground_at(b.at.0, b.at.1));
            let parts: Vec<_> = b.parts.iter().zip(edges(b.figure)).map(|(&part, sides)| Volume::of(part, base, &b.body, p, sides)).collect();
            meet(Bearing::Rest(j), b.id, &parts);
        }
        first.map(|(who, met, _)| (who, met))
    }
}
