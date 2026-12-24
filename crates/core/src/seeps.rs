//! What gets at a wall while somebody is there: the damp at its foot, a frost on that, and a root that swells against it. The
//! years before anybody came went by the same laws (`age.rs`, `gem_matter::joint`), and this goes on from what they left.
//! Nothing is kept here: how damp the foot of a wall is, and whether there is rime on it, the traces on the floor before it say,
//! which are what one sees of it. So where nobody has spilt, frozen or watered anything, nothing is looked at.

use crate::age::from_ground;
use crate::building::SIDES;
use crate::ether::Grain;
use crate::pieces::{Joint as Meets, Kind, Piece};
use crate::state::*;
use crate::traces::Trace;
use crate::tuning::{seeps::*, wet::CELLS};
use gem_matter::Stuff;
use gem_matter::damp::Damp;
use gem_matter::joint::{Joint, Side};
use std::collections::BTreeMap;

/// A tile of a wall and the side of it that something has got at, and how much of that at each of its cells, from 0 to 1.
type Foot = ((i32, i32), usize);
type Along = [f32; CELLS as usize];

impl World {
    /// The walls whose foot cells of the floor lie at, and which of a wall's own cells that is.
    fn feet_at(&self, cell: u32) -> impl Iterator<Item = (Foot, usize)> + '_ {
        let (x, y) = (cell as i32 % self.traces.w, cell as i32 / self.traces.w);
        SIDES.iter().enumerate().filter_map(move |(s, d)| {
            let (tx, ty) = ((x + d.0).div_euclid(CELLS), (y + d.1).div_euclid(CELLS));
            if (tx, ty) == (x / CELLS, y / CELLS) || !self.wall_gives(tx, ty) { return None; }
            // The wall looks back the way one came.
            Some((((tx, ty), (s + 2) % 4), if d.0 != 0 { y } else { x }.rem_euclid(CELLS) as usize))
        })
    }

    pub(crate) fn seeps_step(&mut self) {
        if !self.sim.beat.is_multiple_of(SEEPS_EVERY) { return; }
        let froze = std::mem::take(&mut self.traces.froze);
        let mut feet: BTreeMap<Foot, Along> = BTreeMap::new();
        for c in froze { for (f, k) in self.feet_at(c) { feet.entry(f).or_default()[k] = 1.; } }
        for (f, cold) in std::mem::take(&mut feet) { self.wall_freezes(f, cold); }
        // Water needs longer. Every wall has its turn, and what is damp then counts as having been so since the last.
        let turn = self.sim.beat / SEEPS_EVERY % TURNS;
        for &c in &self.traces.cells {
            let much = self.traces.level(Trace::Damp, c);
            if much < DAMP_IS { continue; }
            for (f, k) in self.feet_at(c) { if (f.0.0 * 7 + f.0.1 * 13) as u32 % TURNS == turn { feet.entry(f).or_default()[k] = much as f32 / 255.; } }
        }
        for (f, wet) in feet { self.wall_washes(f, wet); }
    }

    /// Every joint of a wall whose damp comes from that side of it: with what its years have made of it, how damp it is on both
    /// sides, and the share of its length that `at` says anything of.
    fn joints_over(&self, ((x, y), side): Foot, at: &Along) -> Vec<(Meets, Joint, Side, Side, f32)> {
        let foot = self.floor.ground_at(x as f32 + 0.5 + SIDES[side].0 as f32, y as f32 + 0.5 + SIDES[side].1 as f32);
        let (fx, fy) = (x as f32, y as f32);
        let s = self.floor.stands_in([fx - 0.5, fy - 0.5, foot], [fx + 1.5, fy + 1.5, foot + HIGHEST], false);
        let (on, along) = if SIDES[side].0 != 0 { (0, 1) } else { (1, 0) };
        // How far in from the face it still gets.
        let near = |p: &Piece| { let face = [fx, fy][on] + if SIDES[side].0 + SIDES[side].1 > 0 { 1. } else { 0. }; p.from[on] < face + 0.01 && p.to[on] > face - 0.01 };
        // The mean of the cells a stretch lies over, and none past the ends of the wall's tile.
        let over = |from: f32, to: f32| {
            let c = |k: usize| [fx, fy][along] + k as f32 / CELLS as f32;
            let of = |k: usize| (to.min(c(k + 1)) - from.max(c(k))).max(0.);
            // One that stands on end is as wet as where it stands.
            if to - from < 0.02 { return at[(((from + to) / 2. - c(0)) * CELLS as f32).clamp(0., CELLS as f32 - 1.) as usize]; }
            (0..CELLS as usize).map(|k| of(k) * at[k]).sum::<f32>() / (to - from)
        };
        let damp = |p: &Piece| (p.of, from_ground(over(p.from[along], p.to[along]).max(self.floor.wet_ground(x, y)), p.of, (p.from[2] + p.to[2]) / 2. - foot));
        self.floor.aged(&s).into_iter().zip(&s.joints).filter_map(|(a, j)| {
            let (p, q) = (s.piece(j.of)?, s.piece(j.to?)?);
            // It is told of from both sides, and in the tile where it lies.
            let mid = [0, 1].map(|k| ((j.from[k] + j.upto[k]) / 2.).floor() as i32);
            if p.id > q.id || mid[along] != [x, y][along] || p.kind != Kind::Laid || q.kind != Kind::Laid || !near(p) || !near(q) { return None; }
            Some((*j, a?, damp(p), damp(q), over(j.from[along], j.upto[along])))
        }).collect()
    }
    /// It has frozen before a wall that was damp: once, and as far along it as there is rime.
    fn wall_freezes(&mut self, f: Foot, rimed: Along) {
        let cold = |s: Side| (s.0, Damp { cold: 1., ..s.1 });
        for (j, mut k, a, b, share) in self.joints_over(f, &rimed) {
            let by = k.freezes(cold(a), cold(b)) * share;
            if by >= LEAST { self.joint_opens(&j, by); }
        }
    }
    /// So long in the damp. What the water takes out of the joints comes down at the foot of the wall.
    fn wall_washes(&mut self, f: Foot, wet: Along) {
        let ((x, y), side) = f;
        let secs = TURNS as f32 * SEEPS_EVERY as f32 * crate::tuning::DT;
        // Most are laid in what no water takes in a day.
        let i = (y * self.floor.w + x) as usize;
        if self.floor.bed_at(i, self.floor.faced(i)).is_none_or(|b| b.soaks().washes * secs < LEAST) { return; }
        let mut went: Option<(Stuff, f32)> = None;
        for (j, mut k, a, b, _) in self.joints_over(f, &wet) {
            let Some((s, by)) = k.washes(a, b, secs).filter(|w| w.1 >= LEAST) else { continue };
            let by = self.joint_opens(&j, by);
            if by > 0. { went = Some((s, went.map_or(0., |w| w.1) + by * j.area() * BED)); }
        }
        let Some((s, much)) = went else { return };
        let (d, rgb) = (SIDES[side], s.rgb().unwrap_or([200; 3]));
        for n in 0..((much / GRAIN_IS).round() as u32).min(FALLS) {
            let u = (n as f32 + 0.5) / FALLS as f32;
            let at = |c: i32, d: i32, u: f32| c as f32 + if d > 0 { 1.06 } else if d < 0 { -0.06 } else { u };
            let (gx, gy) = (at(x, d.0, u), at(y, d.1, u));
            self.free(Grain::dust(gx, gy, self.floor.ground_at(gx, gy) + 0.2, (d.0 as f32 * 0.2, d.1 as f32 * 0.2, 0.), s, rgb));
        }
    }
    /// A length of root on a wall has drunk its fill and is thicker than it was: whatever joint it lies over is wider.
    pub(crate) fn wall_wedged(&mut self, p: [f32; 3], out: (f32, f32)) {
        let p = [p[0] - out.0 * IN, p[1] - out.1 * IN, p[2]];
        if !self.wall_gives(p[0].floor() as i32, p[1].floor() as i32) { return; }
        let s = self.floor.stands_in(p.map(|v| v - ROOT_AT), p.map(|v| v + ROOT_AT), false);
        let off = |j: &Meets| (0..3).map(|k| (j.from[k] - p[k]).max(p[k] - j.upto[k]).max(0.).powi(2)).sum::<f32>();
        let near = self.floor.aged(&s).into_iter().zip(&s.joints).filter_map(|(a, j)| Some((a?, *j, off(j)))).filter(|j| j.2 < ROOT_AT * ROOT_AT).min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((mut k, j, _)) = near { let by = k.wedged(WEDGES); if by >= LEAST { self.joint_opens(&j, by); } }
    }
}
