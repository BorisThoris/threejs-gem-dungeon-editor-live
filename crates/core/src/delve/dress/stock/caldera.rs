use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::caldera::reach;
use crate::tuning::caldera as own;

impl Dresser<'_> {
    /// The rock against a wall, weeping a little, with nothing in front of it that anybody needs for as far as its slag will run;
    /// water beside it; and the vents, each off the way through and one of them with water beside it too.
    pub(super) fn caldera(&mut self, r: usize) -> Filled {
        let walls = self.spots(r, 4, |s, x, y| if s.walls_by(x, y) == 1 { 6. } else { -20. } - (s.abed(r, x, y) - 3.).abs());
        walls.into_iter().find_map(|at| [4, 3, 2].into_iter().find_map(|long| self.attempt(|s| s.caldera_at(r, at, long))))
    }
    fn caldera_at(&mut self, r: usize, (x, y): At, long: i32) -> Filled {
        let (dx, dy) = self.off_wall(x, y)?;
        let bulge = self.stand(r, Bulge, (x, y))?;
        self.turn(bulge, (dx, dy));
        self.p.f.things[bulge].n = long;
        let weep = self.lie(r, Stuff::Slag, own::WEEPS, (x + dx, y + dy), Some(bulge))?;
        // Whoever lies in front of it lies there. Nothing that burns does, nor what grows caps that do, or that anybody wants.
        for (tx, ty) in reach((x, y), (dx, dy), long) {
            let straight = (tx - x) * dy == 0 && (ty - y) * dx == 0;
            if !self.inside(r, tx, ty) { if straight { return None; } continue; }
            let i = self.at(tx, ty);
            let bars = |t: &Thing| (t.x as i32, t.y as i32) == (tx, ty) && (crate::ether::flammable(t.kind) || matches!(t.kind, Mushroom | Gem | Key | Chest | Charges | Lectern | Plinth | Font | Vein));
            if self.door2(r, tx, ty) < 6 || self.p.f.tiles[i] == Tile::Water || self.p.f.things.iter().any(bars) { return None; }
            (self.trap[i], self.taken[i]) = (true, true);
        }
        if !self.whole(r, true) { return None; }
        // Beside it, no further than its water runs, if there is room.
        let side = |(k, d): At| (x + dy * k + dx * d, y + dx * k + dy * d);
        self.stand_at(r, Tub, [(2, 1), (-2, 1), (2, 0), (-2, 0)].map(side).to_vec());
        let mut vents: Vec<At> = vec![];
        for at in self.spots(r, 3, |s, x, y| -(s.abed(r, x, y) - 1.8).abs() - s.on_the_way(r, x, y) * 4. - s.walls_by(x, y) as f32) {
            if vents.len() < own::VENTS && vents.iter().all(|v| apart(*v, at) > 2.9) && self.vent(r, at) { vents.push(at); }
        }
        if vents.len() < own::VENTS { return None; }
        let by = vents.iter().flat_map(|v| DIRS.map(|d| (v.0 + d.0, v.1 + d.1))).collect();
        self.stand_at(r, Tub, by)?;
        Some((vec![weep], None))
    }
    /// A hole in the floor that everybody can go round.
    fn vent(&mut self, r: usize, (x, y): At) -> bool {
        let i = self.at(x, y);
        if !self.free(r, x, y) || self.kept[i] || self.abed(r, x, y) < 1.2 { return false; }
        self.trap[i] = true;
        if !self.whole(r, true) { self.trap[i] = false; return false; }
        self.put(r, Vent, x, y).on = true;
        true
    }
    /// 1 on the straight line from one door to another, and 0 a tile and a half off it.
    fn on_the_way(&self, r: usize, x: i32, y: i32) -> f32 {
        let d = &self.doors[r];
        let mut near = 9f32;
        for a in d { for b in d {
            let (bx, by, px, py) = ((b.0 - a.0) as f32, (b.1 - a.1) as f32, (x - a.0) as f32, (y - a.1) as f32);
            let k = ((px * bx + py * by) / (bx * bx + by * by).larger(1.)).clamp(0., 1.);
            near = near.smaller((px - bx * k).hypotenuse(py - by * k));
        } }
        (1. - near / 1.5).larger(0.)
    }
}
