use gem_matter::same::Same;
use super::*;
use crate::map::{Door, Floor};
use crate::tuning::gullet as own;

impl Dresser<'_> {
    /// A heart with its back to a wall and near who sleeps there, flesh on the walls about it, and one of the room's ordinary
    /// doors that is flesh too: the one furthest from the heart that is not the only way to somewhere, with a wall of it in reach. The heart knows which (`Thing::n`).
    pub(super) fn gullet(&mut self, r: usize) -> Filled {
        // Rather one that is not the only way to where it goes.
        let spare = |f: &Floor, d: &Door| f.doors.iter().filter(|o| (o.room == d.other || o.other == d.other) && o.kind == DoorKind::Door && !o.locked).count() > 1;
        let ways: Vec<(usize, At, bool)> = self.p.f.doors.iter().enumerate().filter(|(_, d)| d.room == r && d.kind == DoorKind::Door && !d.locked).map(|(i, d)| (i, (d.x, d.y), spare(&self.p.f, d))).collect();
        let spots = self.spots(r, 4, |s, x, y| [0., 5., 3., -9., -9.][s.walls_by(x, y)] - (s.abed(r, x, y) - 2.6).abs());
        spots.into_iter().find_map(|at| self.attempt(|s| {
            let heart = s.stand(r, Gland, at)?;
            let (door, to, _) = *ways.iter().max_by(|a, b| a.2.cmp(&b.2).then(apart(a.1, at).against(&apart(b.1, at))))?;
            (s.p.f.things[heart].on, s.p.f.things[heart].n) = (true, door as i32 + 1);
            if let Some(d) = s.off_wall(at.0, at.1) { s.turn(heart, d); }
            let mut n = 0;
            while n < own::RINDS {
                // One by the door, the next by the heart, and so on: two patches of it, and not a lone rag here and there.
                let by = if n % 3 == 0 { to } else { at };
                let Some((x, y, side)) = s.flesh_wall(r, by) else { break };
                let rind = s.hang(r, Rind, x, y, side);
                // Somebody never got out of this one.
                rind.n = (n == 1) as i32;
                n += 1;
            }
            if n < own::RINDS_LEAST { return None; }
            Some((s.lie(r, Stuff::Bile, own::BILE, at, Some(heart)).into_iter().collect(), None))
        }))
    }
    /// The nearest wall to there that has floor before it and nothing on it. Beside more of the same is best.
    fn flesh_wall(&self, r: usize, by: At) -> Option<(i32, i32, usize)> {
        let mut best: Option<(f32, (i32, i32, usize))> = None;
        for (fx, fy) in self.floor(r) { for side in 0..4 {
            let (x, y) = (fx - DIRS[side].0, fy - DIRS[side].1);
            let far = apart((fx, fy), by);
            if !self.wall(x, y) || self.solid(self.at(fx, fy)) || best.is_some_and(|b| b.0 <= far) || self.doors[r].iter().any(|d| (d.0 - x).abs() < 2 && (d.1 - y).abs() < 2) { continue; }
            let at = (x as f32 + 0.5 + DIRS[side].0 as f32 * 0.52, y as f32 + 0.5 + DIRS[side].1 as f32 * 0.52);
            if self.p.f.things.iter().any(|t| on_wall(t.kind) && (t.x - at.0).hypotenuse(t.y - at.1) < match t.kind { Stairs => 2.1, Rind => 0.9, _ => 1.14 }) { continue; }
            best = Some((far, (x, y, side)));
        } }
        best.map(|b| b.1)
    }
}
