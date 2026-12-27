//! A straight length of iron on dry stone. The cage is extra furniture, never a gate on the route.
use gem_matter::same::Same;
use super::*;

impl Dresser<'_> {
    pub(super) fn cellar(&mut self, r: usize) -> Filled {
        if self.p.f.rooms[r].biome != Biome::Stone || self.p.f.site(r).shape == crate::place::Shape::Cave { return None; }
        let starts = self.spots(r, 3, |s, x, y| s.walls_by(x, y) as f32);
        for (x, y) in starts { for (dx, dy) in DIRS {
            let at = |k| (x + k * dx, y + k * dy);
            if !(0..=own::STRIP).all(|k| {
                let (a, b) = at(k);
                self.inside(r, a, b) && !self.rock(a, b) && self.free(r, a, b) && !self.trap[self.at(a, b)] && self.door2(r, a, b) >= 9
                    && DIRS.iter().all(|d| self.p.f.tiles[self.at(a + d.0, b + d.1)] != Tile::Water)
            }) { continue; }
            if let Some(done) = self.attempt(|s| {
                let first = s.stand(r, Plate, at(0))?;
                let end = s.stand(r, Cage, at(own::STRIP))?;
                let ice = s.lie(r, Stuff::Ice, own::CRYSTAL, at(own::STRIP / 2), None)?;
                s.p.f.things[first].n = 1;
                let t = &mut s.p.f.things[end];
                (t.v, t.face) = (0, (-(dy as f32)).arctangent2(-(dx as f32)));
                for k in 1..own::STRIP { let (a, b) = at(k); let i = s.at(a, b); s.taken[i] = true; }
                Some((vec![ice], None))
            }) { return Some(done); }
        } }
        None
    }
}
