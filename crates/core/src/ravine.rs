//! The cut between the watch hill and the old tree's rise. Survey the uncut
//! ground once, before the roads, the planks and the loose stones go in.
use crate::country::{ELDERS, along, tower, upland, valley};
use crate::land::{YARD, YARD_H, dice, smooth};
use crate::map::{Floor, ThingKind};
use gem_matter::same::{Alike, Same};

/// A downhill course, its crossing and the end where the banks come down to the bed.
pub struct Cut { pub run: [(f32, f32); 5], pub high: f32, left: i32, right: i32 }

impl Cut {
    pub fn new(seed: u32) -> Self {
        let (hill, north) = tower(seed);
        let (tree, saddle) = ELDERS[1];
        // Find two opposite shoulders that need the least levelling. Leave room
        // for the tower on one bank and the roots of the elder on the other.
        let mut best = f32::MAX;
        let mut seat = (0, 0, 0.);
        let bank = |x, y| valley(seed, x, y, upland(seed, x, y));
        for y in saddle as i32..=saddle as i32 + 2 { for x in hill + 3..=tree as i32 - 4 {
            let shoulder = |a| bank(a, y - 1).smaller(bank(a, y));
            let (west, east) = (shoulder(x - 2), shoulder(x + 2));
            let level = west.smaller(east).clamp(YARD_H + 2.9, YARD_H + 3.35);
            let cost = (west - east).abs() + 12. * (level - east).larger(0.) + 0.6 * dice(seed ^ 51, x, y);
            if cost < best { best = cost; seat = (x, y, level); }
        } }
        let (x, y, high) = seat;
        let mouth = YARD.1 - 8 + (3. * dice(seed, hill, north)) as i32;
        // The channel favours low ground but cannot cross a bank in one step.
        let bend = |row: i32, from: i32, to: i32| {
            let cost = |a| upland(seed, a, row) + 1.4 * dice(seed ^ 52, a, row);
            let col = (from..=to).min_by(|a, b| cost(*a).against(&cost(*b))).unwrap();
            (col as f32 + 0.5, row as f32 + 0.5)
        };
        let run = [bend(north, hill + 7, tree as i32 - 2), bend((north + y) / 2, hill + 6, (x + 1).larger(hill + 6)),
            (x as f32 + 0.5, y as f32 + 0.5), bend((mouth + y) / 2, x - 1, x + 1), bend(mouth, YARD.0 + YARD.2 - 1, YARD.0 + YARD.2 + 1)];
        // The widest reach is 2.25 tiles. Cull distant samples before measuring the course.
        let left = run.iter().map(|p| p.0 as i32).min().unwrap() - 3;
        let right = run.iter().map(|p| p.0 as i32).max().unwrap() + 3;
        Cut { run, high, left, right }
    }
    /// The level approaches and the two rows of boards between them.
    pub fn heads(&self) -> (f32, f32, f32, f32) {
        let (x, y) = self.run[2];
        (x - 3., y - 1., x + 3., y + 1.)
    }
    /// At the mouth the floor meets the meadow. At the bridge leave headroom
    /// under the timbers, even on the rubble that has rolled from the rims.
    pub fn floor(&self, x: i32, y: i32) -> Option<f32> {
        let (bx, by) = self.run[2];
        if x < self.left || x > self.right || y < self.run[0].1 as i32 - 2 || y > self.run[4].1 as i32 + 3 { return None; }
        let at = (x as f32 + 0.5, y as f32 + 0.5);
        let (off, k) = if (by - at.1).abs() <= 1. { ((at.0 - bx).abs(), 2.) } else { along(at, &self.run) };
        let half = 1.35 + 0.9 * (k - 3.).clamp(0., 1.) + 0.5 * (1. - (k - 1.).abs()).larger(0.);
        if off >= half { return None; }
        let grade = (self.run[4].1 - at.1).larger(0.) / (self.run[4].1 - by);
        Some(YARD_H + (self.high - 2.85 - YARD_H) * grade + 0.26 * smooth((off - half + 0.8) / 0.8))
    }
    /// The last few tiles run out gently onto grass.
    pub fn breaks(&self, a: (i32, i32), b: (i32, i32)) -> bool {
        a.1.larger(b.1) < self.run[4].1 as i32 - 3 && self.floor(a.0, a.1).is_some() != self.floor(b.0, b.1).is_some()
    }
    pub(crate) fn clear(&self, x: i32, y: i32) -> bool {
        let (l, t, r, b) = self.heads();
        let (mx, my) = self.run[4];
        (l as i32..=r as i32).contains(&x) && (t as i32..=b as i32).contains(&y)
            || (x - mx as i32).abs() <= 1 && (my as i32..=my as i32 + 3).contains(&y)
            || self.floor(x, y).is_some()
    }
    /// Loose stones below the cliffs, clear of the approaches and out of the way of feet.
    pub(crate) fn scree(&self, f: &mut Floor) {
        let cy = self.run[2].1;
        for y in self.run[0].1 as i32 - 2..self.run[4].1 as i32 - 3 {
            if (y - cy as i32).abs() <= 1 { continue; }
            for x in self.left..=self.right {
                let k = dice(f.seed ^ 54, x, y);
                if k > 0.3 || self.floor(x, y).is_none() || ![-1, 1].iter().any(|d| self.breaks((x, y), (x + d, y))) { continue; }
                let i = (y * f.w + x) as usize;
                if !f.tiles[i].open() { continue; }
                let t = f.add_thing(ThingKind::Rubble, x as f32 + 0.5, y as f32 + 0.5, f.room_at[i].max(0) as usize);
                (t.v, t.face) = ((k * 100.) as u8, k * 20.);
            }
        }
    }
    pub(crate) fn bridge(&self, f: &mut Floor) {
        let (l, t, r, b) = self.heads();
        for y in t as i32..b as i32 { for x in l as i32..=r as i32 {
            if self.floor(x, y).is_some() { f.lay_boards(x, y, self.high, 1); }
        } }
    }
}
