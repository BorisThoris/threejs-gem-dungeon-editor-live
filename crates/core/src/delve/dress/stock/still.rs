//! Where somebody made poison, and balm against it.

use super::*;

impl Dresser<'_> {
    /// Poison from a jar that has cracked, run in under the sleepers, with a fire a push away; more of it standing by them in
    /// jars that a ball or a blow lets out; and by the wall, out of the way of all that, the balm.
    pub(super) fn still(&mut self, r: usize) -> Filled {
        let near = self.spots(r, 4, |s, x, y| -(s.abed(r, x, y) - 1.2).abs() * 4. - s.walls_by(x, y) as f32);
        near.into_iter().find_map(|from| self.attempt(|s| {
            let pool = s.lie(r, Stuff::Venom, own::VENOM, from, None)?;
            // On to whoever else lies near.
            let other = s.beds(r).into_iter().map(|b| b.1).filter(|b| apart(*b, from) > 1.8).min_by(|a, b| apart(*a, from).total_cmp(&apart(*b, from)));
            let run = other.and_then(|b| [1., 0.7, 0.5].into_iter().find_map(|k| { let far = 2.4 / apart(b, from).max(2.4) * k; s.lie(r, Stuff::Venom, own::VENOM * 0.7, (from.0 + ((b.0 - from.0) as f32 * far).round() as i32, from.1 + ((b.1 - from.1) as f32 * far).round() as i32), None) }));
            let close = |t: At| (2. ..4.5).contains(&apart(t, from));
            let old = s.p.f.things.iter().find(|t| t.room == r && t.kind == Brazier && close((t.x as i32, t.y as i32))).map(|t| t.id);
            let fire = match old { Some(f) => f, None => { let mut at = s.spots(r, 3, |_, x, y| -(apart((x, y), from) - 2.4).abs() * 3.); at.retain(|a| close(*a)); s.stand_at(r, Brazier, at)?.0 } };
            s.p.f.things[fire].on = true;
            // Not two in one another's way, and none so near the fire that it is lost with it.
            let hot = (s.p.f.things[fire].x as i32, s.p.f.things[fire].y as i32);
            let mut jars: Vec<At> = vec![];
            for t in s.spots(r, 3, |s, x, y| -(s.abed(r, x, y) - 1.3).abs() * 3.) {
                if jars.len() < 3 && apart(t, hot) > 1.5 && jars.iter().all(|j| apart(*j, t) > 1.9) && let Some(i) = s.stand(r, Jar, t) { s.p.f.things[i].n = Stuff::Venom as i32; jars.push(t); }
            }
            if jars.len() < 2 { return None; }
            let mut balm = 0;
            for t in s.spots(r, 2, |s, x, y| s.walls_by(x, y) as f32 * 2. + s.abed(r, x, y).min(4.)) {
                if balm < 2 && apart(t, hot) > 1.5 && jars.iter().all(|j| apart(*j, t) > 1.4) && let Some(i) = s.stand(r, Jar, t) { s.p.f.things[i].n = Stuff::Balm as i32; jars.push(t); balm += 1; }
            }
            if balm == 0 { return None; }
            Some((std::iter::once(pool).chain(run).collect(), None))
        }))
    }
}
