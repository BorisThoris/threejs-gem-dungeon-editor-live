//! An old engine. A hand lever on the wall drives a strip of iron which turns away from
//! the wall under a valve. Only what runs out of the pipe, or another conductor, bridges it.
use super::*;
use gem_matter::same::Same;

impl Dresser<'_> {
    pub(super) fn machine(&mut self, r: usize) -> Filled {
        if self.p.f.rooms[r].biome != Biome::Stone || self.p.f.site(r).shape == crate::place::Shape::Cave { return None; }
        let half = own::STRIP / 2;
        for g in self.spots(r, 3, |s, x, y| s.walls_by(x, y) as f32) {
            let Some(d) = self.off_wall(g.0, g.1) else { continue };
            for side in [-1, 1] {
                let along = (side * d.1, -side * d.0);
                let at = |k: i32| { let e = if k < 0 { along } else { d }; (g.0 + k * e.0, g.1 + k * e.1) };
                let start = at(-half);
                if !(-half..=half).all(|k| {
                    let (x, y) = at(k);
                    self.inside(r, x, y) && !self.rock(x, y) && self.free(r, x, y) && !self.trap[self.at(x, y)] && self.door2(r, x, y) >= 9
                        && (k > 0 || self.wall(x - d.0, y - d.1))
                        && DIRS.iter().all(|q| self.p.f.tiles[self.at(x + q.0, y + q.1)] != Tile::Water)
                }) { continue; }
                let front = (start.0 + d.0, start.1 + d.1);
                if !self.free(r, front.0, front.1) || self.trap[self.at(front.0, front.1)] { continue; }
                if let Some(done) = self.attempt(|s| {
                    let end = s.stand(r, Cage, at(half))?;
                    let cage = &mut s.p.f.things[end];
                    (cage.v, cage.face) = (0, (-(d.1 as f32)).arctangent2(-(d.0 as f32)));
                    for (kind, (x, y), back) in [(Lever, start, crate::tuning::machines::LEVER_BACK), (Pipe, g, crate::tuning::pipes::SPOUT)] {
                        if !s.try_put(r, kind, x, y) { return None; }
                        let t = s.p.f.things.last_mut()?;
                        (t.x, t.y, t.face) = (t.x - d.0 as f32 * back, t.y - d.1 as f32 * back, (d.1 as f32).arctangent2(d.0 as f32));
                        if kind == Lever { t.v = crate::cellar::ENGINE; } else { t.v = 0; crate::pipes::fill(t, Stuff::Water, true); }
                    }
                    for (x, y) in (-half..=half).map(at).chain([front]) { let i = s.at(x, y); s.taken[i] = true; }
                    Some((vec![], s.nearest_bed(r, g)))
                }) { return Some(done); }
            }
        }
        None
    }
}
