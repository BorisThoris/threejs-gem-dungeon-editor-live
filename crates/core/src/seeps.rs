//! What gets at a wall while somebody is there: the damp at its foot, a frost on that, and a root that swells against it. The
//! years before anybody came went by the same laws (`age.rs`, `gem_matter::joint`), and this goes on from what they left.
//! Nothing is kept here: how damp each cell of a wall is, and whether it has frozen or gone black, its own face says (`faces.rs`),
//! which is what one sees of it. So where nobody has spilt, frozen or burnt anything, nothing is looked at.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::bond::Yard;
use crate::building::SIDES;
use crate::ether::Grain;
use crate::faces::{OVER, Spot};
use crate::pieces::{Joint as Meets, Kind, Piece};
use crate::state::*;
use crate::traces::Trace;
use crate::tuning::{faces::WET, heaps::HIGH, seeps::*, wet::{CELLS, DROP}};
use gem_matter::Stuff;
use gem_matter::damp::{Damp, sickens};
use gem_matter::joint::{Joint, Side};
use std::collections::{BTreeMap, BTreeSet};

/// A tile of a wall and the side of it that something has got at; and which of its cells: how high in the world and how far along.
type Face = ((i32, i32), usize);
type Cells = BTreeSet<(i16, u8)>;

impl World {
    /// Cells by the wall they are on, if that is one that can come open.
    fn by_wall(&self, all: impl Iterator<Item = Spot>) -> BTreeMap<Face, Cells> {
        let mut out: BTreeMap<Face, Cells> = BTreeMap::new();
        for s in all {
            let at = (s.tile as i32 % self.floor.w, s.tile as i32 / self.floor.w);
            if s.side as usize != OVER && self.wall_gives(at.0, at.1) { out.entry((at, s.side as usize)).or_default().insert((s.up, s.along)); }
        }
        out
    }

    pub(crate) fn seeps_step(&mut self) {
        if !self.sim.beat.is_multiple_of(SEEPS_EVERY) { return; }
        let froze = std::mem::take(&mut self.traces.faces.froze);
        for (f, cold) in self.by_wall(froze.into_iter()) { self.wall_freezes(f, &cold); }
        let seared = std::mem::take(&mut self.traces.faces.seared);
        for (f, black) in self.by_wall(seared.into_iter()) { self.wall_dies(f, &black, |s| s.row().tinder > 0.); }
        // Water needs longer. Every wall has its turn, and what is damp then counts as having been so since the last.
        let (turn, w) = (self.sim.beat / SEEPS_EVERY % TURNS, self.floor.w as u32);
        let wet = self.by_wall(self.traces.faces.all().filter(|(s, l)| l[Trace::Damp as usize] >= WET && (s.tile % w * 7 + s.tile / w * 13) % TURNS == turn).map(|(s, _)| *s));
        for (f, wet) in wet { self.wall_washes(f, &wet); }
    }

    /// The cells of the floor that lie along it.
    fn foot_cells(&self, ((x, y), side): Face) -> [u32; CELLS as usize] {
        let d = SIDES[side];
        std::array::from_fn(|k| {
            let at = |c: i32, d: i32| if d == 0 { c * CELLS + k as i32 } else { c * CELLS + if d > 0 { CELLS } else { -1 } };
            (at(y, d.1) * self.traces.w + at(x, d.0)) as u32
        })
    }
    /// What grows in the joints under those cells dies, if `kills` says so of it.
    fn wall_dies(&mut self, f: Face, at: &Cells, kills: impl Fn(Stuff) -> bool) {
        // Where nothing ever grew there is nothing to look for.
        if self.floor.greens((f.0.1 * self.floor.w + f.0.0) as usize).is_none() { return; }
        for (j, k, ..) in self.joints_over(f, at) {
            if k.grown.is_some_and(|g| kills(g.0)) { self.joint_dies(&j); }
        }
    }
    /// Every joint that shows on that side of a wall, with what its years have made of it, how damp both its sides are where the
    /// wall is wettest along it, and the share of it that lies under `at`. Those of which nothing does are left out.
    fn joints_over(&mut self, ((x, y), side): Face, at: &Cells) -> Vec<(Meets, Joint, Side, Side, f32)> {
        let foot = self.floor.ground_at(x as f32 + 0.5 + SIDES[side].0 as f32, y as f32 + 0.5 + SIDES[side].1 as f32);
        let (fx, fy) = (x as f32, y as f32);
        // Faces beside each other are of the same stones, and so is a wall that is kept because of one: they are laid out once.
        let had = std::mem::take(&mut self.floor.walls.laid);
        let mut yard = Yard::with(&self.floor, had);
        let mut s = self.floor.stands_among(&mut yard, [fx - 0.5, fy - 0.5, foot], [fx + 1.5, fy + 1.5, foot + HIGHEST], false);
        let (on, along) = if SIDES[side].0 != 0 { (0, 1) } else { (1, 0) };
        // How far in from the face it still gets.
        let near = |p: &Piece| { let face = [fx, fy][on] + if SIDES[side].0 + SIDES[side].1 > 0 { 1. } else { 0. }; p.from[on] < face + 0.01 && p.to[on] > face - 0.01 };
        // Which cells a joint lies over, and none past the ends of the wall's tile. One that stands on end goes up over some.
        let (c, last) = (CELLS as f32, CELLS as usize - 1);
        let cell = |v: f32| (((v - [fx, fy][along]) * c).floor().larger(0.) as usize).smaller(last);
        let over = |j: &Meets| cell(j.from[along] + 0.01)..=cell(j.upto[along] - 0.01).larger(cell(j.from[along] + 0.01));
        let up = |j: &Meets| { let low = ((j.from[2] + 0.01) * c).floor() as i16; low..=(((j.upto[2] - 0.01) * c).floor() as i16).larger(low) };
        // Each joint ages by itself, so only those that count are asked for their years.
        let shares: Vec<(Meets, f32)> = std::mem::take(&mut s.joints).into_iter().filter_map(|j| {
            let (p, q) = (s.piece(j.of)?, s.piece(j.to?)?);
            // It is told of from both sides, and in the tile where it lies.
            let mid = [0, 1].map(|k| ((j.from[k] + j.upto[k]) / 2.).floor() as i32);
            if p.id > q.id || mid[along] != [x, y][along] || p.kind != Kind::Laid || q.kind != Kind::Laid || !near(p) || !near(q) { return None; }
            let (hit, all) = up(&j).flat_map(|u| over(&j).map(move |k| (u, k as u8))).fold((0, 0), |n, k| (n.0 + at.contains(&k) as u32, n.1 + 1));
            (hit > 0).then(|| (j, hit as f32 / all as f32))
        }).collect();
        s.joints = shares.iter().map(|(j, _)| *j).collect();
        let aged = self.floor.aged_in(&mut yard, &s);
        let out = aged.into_iter().zip(shares).filter_map(|(a, (j, share))| {
            let (a, p, q) = (a?, s.piece(j.of)?, s.piece(j.to?)?);
            let z = (j.from[2] + j.upto[2]) / 2.;
            let damp = |p: &Piece| (p.of, over(&j).map(|k| self.face_damp(p.of, (x, y), side, (k as f32 + 0.5) / c, z)).fold(Damp::rest(p.of), |a, b| if b.wet > a.wet { b } else { a }));
            Some((j, a, damp(p), damp(q), share))
        }).collect();
        self.floor.walls.laid = yard.laid;
        out
    }
    /// The face of a wall that was damp has frozen: once, and as much of it as there is rime on.
    fn wall_freezes(&mut self, f: Face, rimed: &Cells) {
        let cold = |s: Side| (s.0, Damp { cold: 1., ..s.1 });
        for (j, mut k, a, b, share) in self.joints_over(f, rimed) {
            let by = k.freezes(cold(a), cold(b)) * share;
            if by >= LEAST { self.joint_opens(&j, by); }
        }
    }
    /// So long in the damp. What the water takes out of the joints comes down at the foot of the wall.
    fn wall_washes(&mut self, f: Face, wet: &Cells) {
        let ((x, y), side) = f;
        let secs = TURNS as f32 * SEEPS_EVERY as f32 * crate::tuning::DT;
        // Most are laid in what no water takes in a day.
        let i = (y * self.floor.w + x) as usize;
        if self.floor.bed_at(i, self.floor.faced(i)).is_none_or(|b| b.soaks().washes * secs < LEAST) { return; }
        // What is in the water may be the death of what holds the bed.
        let bad: Vec<Stuff> = self.foot_cells(f).into_iter().filter_map(|c| self.pools.stuff_in(c)).collect();
        if !bad.is_empty() { self.wall_dies(f, wet, |s| bad.iter().any(|b| sickens(*b, s))); }
        let mut went: Option<(Stuff, f32)> = None;
        for (j, mut k, a, b, share) in self.joints_over(f, wet) {
            let Some((s, by)) = k.washes(a, b, secs).map(|w| (w.0, w.1 * share)).filter(|w| w.1 >= LEAST) else { continue };
            let by = self.joint_opens(&j, by);
            if by > 0. { went = Some((s, went.map_or(0., |w| w.1) + by * j.area() * j.wide)); }
        }
        let Some((s, much)) = went else { return };
        let (d, rgb) = (SIDES[side], s.rgb().unwrap_or([200; 3]));
        // Less than a whole grain is one now and then.
        let whim = |n: i32| gem_matter::hash2(x * 31 + n, y, self.sim.beat);
        let falls = (much / (DROP * HIGH / (CELLS * CELLS) as f32) + whim(0)) as i32;
        let at_u: Vec<f32> = (0..falls).map(|n| whim(n + 1)).collect();
        for u in at_u {
            let at = |c: i32, d: i32, u: f32| c as f32 + if d > 0 { 1.06 } else if d < 0 { -0.06 } else { u };
            let (gx, gy) = (at(x, d.0, u), at(y, d.1, u));
            self.free(Grain::dust(gx, gy, self.floor.ground_at(gx, gy) + 0.2, (d.0 as f32 * 0.2, d.1 as f32 * 0.2, 0.), s, rgb));
        }
    }
    /// A length of root on a wall has drunk its fill and is thicker than it was: whatever joint it lies over is wider.
    pub(crate) fn wall_wedged(&mut self, p: [f32; 3], out: (f32, f32)) {
        let p = [p[0] - out.0 * IN, p[1] - out.1 * IN, p[2]];
        if !self.wall_gives(p[0].floor() as i32, p[1].floor() as i32) { return; }
        // Which way goes into the wall: how thick it is there does not count.
        let on = (out.0.abs() < 0.5) as usize;
        let s = self.floor.stands_in(p.map(|v| v - ROOT_AT), p.map(|v| v + ROOT_AT), false);
        let off = |j: &Meets| (0..3).map(|k| (j.from[k] - p[k]).larger(p[k] - j.upto[k]).larger(0.).raised(2)).sum::<f32>();
        let near = self.floor.aged(&s).into_iter().zip(&s.joints).filter_map(|(a, j)| Some((a?, *j, off(j)))).filter(|j| j.2 < ROOT_AT * ROOT_AT).min_by(|a, b| a.2.against(&b.2));
        // Of the whole of a joint a length of root presses only on as much as it is long.
        let of = |j: &Meets| (gem_matter::roots::LONG / (0..3).filter(|k| *k != crate::pieces::axis(j.side as usize)).map(|k| if k == on { 0. } else { j.upto[k] - j.from[k] }).fold(0.01, Alike::larger)).smaller(1.);
        if let Some((mut k, j, _)) = near { let by = k.wedged(WEDGES * of(&j)); if by >= LEAST { self.joint_opens(&j, by); } }
    }
}
