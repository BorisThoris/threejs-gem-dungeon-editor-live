use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;

impl Dresser<'_> {
    /// A stone that says which way is down, near the middle, and things to break upstream of it. Down is at first towards the side of
    /// the room with the fewest doors in it.
    pub(super) fn adrift(&mut self, r: usize) -> Filled {
        let m = &self.p.f.rooms[r];
        let mid = (m.x as f32 + m.w as f32 / 2. - 0.5, m.y as f32 + m.h as f32 / 2. - 0.5);
        // Between two things corner to corner a body is held fast, and here it would be carried in; and among pillars nobody sees a stone.
        let near = |s: &Self, x: i32, y: i32, n: i32| (-n..=n).flat_map(|a| (-n..=n).map(move |b| (a, b))).filter(|o| *o != (0, 0) && s.inside(r, x + o.0, y + o.1) && s.solid(s.at(x + o.0, y + o.1))).count();
        let cornered = |s: &Self, x: i32, y: i32| [(1, 1), (1, -1), (-1, 1), (-1, -1)].into_iter().any(|(a, b)| s.solid(s.at(x + a, y + b)) && !s.solid(s.at(x + a, y)) && !s.solid(s.at(x, y + b)));
        let mut spots = self.spots(r, 3, |s, x, y| -3. * near(s, x, y, 2) as f32 - (x as f32 - mid.0).hypotenuse(y as f32 - mid.1) * 1.5 - s.walls_by(x, y) as f32 * 3. - if s.abed(r, x, y) < 1.5 { 4. } else { 0. });
        spots.retain(|a| !cornered(self, a.0, a.1));
        spots.into_iter().find_map(|at| self.attempt(|s| {
            let stone = s.stand(r, Lode, at)?;
            s.p.f.things[stone].on = true;
            let doors = |d: At| s.doors[r].iter().map(|o| ((o.0 - at.0) * d.0 + (o.1 - at.1) * d.1) as f32 / apart(*o, at).larger(1.)).filter(|k| *k > 0.6).sum::<f32>();
            let to = DIRS.into_iter().min_by(|a, b| doors(*a).against(&doors(*b)))?;
            s.turn(stone, to);
            let mut n = 0;
            for t in s.spots(r, 3, |s, x, y| -((x - at.0) * to.0 + (y - at.1) * to.1) as f32 - (apart((x, y), at) - 3.).abs() - if s.abed(r, x, y) < 1.2 { 3. } else { 0. }) { if n < 3 && apart(t, at) > 1.9 && !cornered(s, t.0, t.1) && s.stand(r, [Crate, Barrel, Table][n], t).is_some() { n += 1; } }
            (n > 0).then_some((vec![], None))
        }))
    }
}
