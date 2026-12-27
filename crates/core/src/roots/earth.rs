//! Wet cave walls and torn banks grow roots before the original material slides. Nothing is
//! added to a heap. A living length anchored to the wall lets it stand at a steeper angle.
use super::{Roots, Run};
use crate::map::Tile;
use crate::nature::Bent;
use crate::rng::Rng;
use crate::state::World;
use crate::tuning::{nature::DAMP, roots::*, wet::CELLS};
use crate::wet::{Cell, Pools};
use gem_matter::bank::rests;
use gem_matter::damp::harms;
use gem_matter::roots::{LENGTHS, girth};
use gem_matter::same::Alike;

/// A cell, a run, a length and its height. Derived only from the fixed path, never saved.
/// Grips, surviving lengths and the surface of the heap are read live.
pub(super) type Contact = (u32, u8, u8, f32);
const _: () = assert!(RUNS_MAX <= 256 && LENGTHS <= 8);

fn touches(pools: &Pools, r: &Run, mut each: impl FnMut(u32, u8, f32)) {
    if r.hangs() { return; }
    for (k, b) in r.way[..LENGTHS].iter().enumerate() {
        let x = b.at.0 + b.out.0 * 0.12;
        let y = b.at.1 + b.out.1 * 0.12;
        for dy in -1..=1 { for dx in -1..=1 {
            let at = pools.cell(x + dx as f32 / CELLS as f32, y + dy as f32 / CELLS as f32);
            each(at, 1 << k, r.ground + b.at.2);
        } }
    }
}

impl World {
    /// Gather wall sites once per floor. The loose banks already know which face supplied
    /// them and what that bed crumbles into. In a cave any wet, exposed wall can take root.
    pub(crate) fn roots_lay(&mut self, banks: &[crate::made::Lie]) {
        let f = &self.floor;
        if f.plan.tiles.is_empty() || !(1..=crate::tuning::FLOORS).contains(&f.depth) { return; }
        let mut sites = vec![vec![]; f.rooms.len()];
        let mut torn = vec![0u8; f.tiles.len()];
        for p in banks {
            let side = if p.x - p.x.floor() < 0.25 { 0 } else if p.y - p.y.floor() < 0.25 { 1 } else if p.x - p.x.floor() > 0.75 { 2 } else { 3 };
            torn[f.idx(p.x, p.y)] |= 1 << side;
        }
        for y in 1..f.h - 1 { for x in 1..f.w - 1 {
            let i = (y * f.w + x) as usize;
            let room = f.room_at[i];
            if room < 0 || f.tiles[i] != Tile::Floor || f.door_at[i] >= 0 || f.nature.at(x as f32 + 0.5, y as f32 + 0.5, Bent::Wet) < DAMP { continue; }
            let cave = f.wild(x, y);
            if !cave && torn[i] == 0 { continue; }
            for (side, (a, b)) in [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
                let j = ((y - b) * f.w + x - a) as usize;
                if (cave || torn[i] >> side & 1 == 1) && f.tiles[j] == Tile::Wall && f.door_at[j] < 0 { sites[room as usize].push((x, y, a, b)); }
            }
        } }
        let mut r = Roots::default();
        for (k, feet) in sites.iter().enumerate() {
            if r.runs.len() >= FLOOR_MAX { break; }
            if feet.is_empty() || f.made_of(k).is_some() { continue; }
            let limit = (r.runs.len() + ROOM_MAX).smaller(FLOOR_MAX);
            r.spread(f, &mut Rng::named(f.seed ^ k as u32, "roots"), k as i16, MUCH, feet, Some(limit));
        }
        r.opened = f.opened.len();
        self.roots = r;
    }

    /// The finished floor may have a shelf, a heap, a newly opened wall or a foul pool.
    /// Drop any such run and its descendants before the roots drink or anyone arrives.
    pub(crate) fn roots_bedded(&mut self) {
        if self.roots.runs.is_empty() { return; }
        let mut to: Vec<Option<u32>> = vec![];
        let mut n = 0;
        for (i, r) in self.roots.runs.iter().enumerate() {
            let clear = r.up.is_none_or(|(u, _)| to[u as usize].is_some())
                && !self.root_by_fire(i)
                && !(0..LENGTHS).any(|k| self.root_stands_in(i, k).is_some_and(|s| harms(s.0)))
                && r.way.iter().all(|b| {
                    let h = b.at.2 + r.ground - self.floor.ground_at(b.at.0, b.at.1);
                    if r.hangs() || b.out.2.abs() > 0.5 { h >= CLEARS + girth(r.f) * b.thick }
                    else { !self.floor.tile(b.at.0 - b.out.0 * 0.3, b.at.1 - b.out.1 * 0.3).open() }
                });
            to.push(clear.then_some(n));
            n += clear as u32;
        }
        if n as usize != to.len() {
            let mut j = 0;
            self.roots.runs.retain_mut(|r| {
                let stays = to[j].is_some();
                j += 1;
                if stays && let Some((u, k)) = r.up { r.up = Some((to[u as usize].unwrap(), k)); }
                stays
            });
            if self.roots.held.take().is_some() { self.heaps_rest(); }
        }
        self.roots.opened = self.floor.opened.len();
        self.roots_settle();
    }

    /// The same nine cells per length on a cut, burn or change in grip. A sleeping
    /// bank may now slide. The flow queue already deduplicates cells.
    pub(super) fn root_releases(&mut self, i: usize) {
        let mut cells = vec![];
        touches(&self.pools, &self.roots.runs[i], |at, _, _| {
            if self.pools.stuff_in(at).and_then(rests).is_some() { cells.push(at); }
        });
        for at in cells { self.pools.wake(at); }
    }

    pub(crate) fn root_binds(&self, c: &Cell) -> f32 {
        if self.roots.runs.is_empty() { return 1.; }
        let held = self.roots.held.get_or_init(|| {
            let mut held = Vec::with_capacity(self.roots.runs.len() * LENGTHS * 9);
            for (i, r) in self.roots.runs.iter().enumerate() {
                touches(&self.pools, r, |at, mask, z| held.push((at, i as u8, mask, z)));
            }
            held.sort_by_key(|h| h.0);
            held
        });
        for &(at, i, mask, z) in &held[held.partition_point(|h| h.0 < c.at)..] {
            if at != c.at { break; }
            let r = &self.roots.runs[i as usize];
            if r.gone || r.grips & r.joined & mask == 0 { continue; }
            let (x, y) = self.pools.spot(at);
            let above = z - self.floor.bare_at(x, y);
            if above >= -0.15 && above <= HOLDS_TO.smaller(crate::piles::high(c)) { return HOLDS; }
        }
        1.
    }
}
