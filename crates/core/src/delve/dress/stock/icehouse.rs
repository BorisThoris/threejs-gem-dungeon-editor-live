use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::data::roll_item;
use crate::tuning::heat::{COALS, HEARTH};
use crate::tuning::icehouse::*;

impl Dresser<'_> {
    /// Sleepers and things in blocks of ice, on a skin of ice over water. The tarn is out of the way of whoever keeps to stone, and near
    /// enough to the blocks to stay frozen; a brazier stands by it, and nobody has lit it.
    pub(super) fn icehouse(&mut self, r: usize) -> Filled {
        // What burns on a wall cannot be put out. What stands in the room has gone out by itself, long ago.
        let lamps: Vec<At> = self.p.f.things.iter().filter(|t| t.kind == Torch).map(|t| (t.x as i32, t.y as i32)).collect();
        let lies: Vec<At> = self.floor(r).into_iter().filter(|&(x, y)| (self.p.f.tiles[self.at(x, y)] == Tile::Water || self.free(r, x, y) && !self.trap[self.at(x, y)]) && self.door2(r, x, y) >= TARN_DOOR2 && lamps.iter().all(|l| apart(*l, (x, y)) > TARN_FLAME)).collect();
        // Nor by the door of somebody else, through the wall.
        let lies: Vec<At> = lies.into_iter().filter(|t| self.p.f.doors.iter().all(|d| { let c = d.center(); (c.0 - t.0 as f32 - 0.5).hypotenuse(c.1 - t.1 as f32 - 0.5) > TARN_DOOR })).collect();
        // Water that is there is where it would be.
        let mut deepest: Vec<(f32, At)> = vec![];
        for &(x, y) in &lies { let s = if self.p.f.tiles[self.at(x, y)] == Tile::Water { 6. } else { 0. } + lies.iter().filter(|o| apart(**o, (x, y)) < 2.).count() as f32 * 0.4 + self.rng.unit(); deepest.push((s, (x, y))); }
        deepest.sort_by(|a, b| b.0.against(&a.0));
        deepest.into_iter().take(24).find_map(|(_, mid)| self.attempt(|s| s.icehouse_at(r, mid, &lies)))
    }
    fn icehouse_at(&mut self, r: usize, mid: At, lies: &[At]) -> Filled {
        // Outwards from the deepest of it, all in one.
        let mut tarn = vec![mid];
        while tarn.len() < TARN.1 {
            let wet = |t: &At| self.p.f.tiles[self.at(t.0, t.1)] == Tile::Water;
            let next = lies.iter().filter(|t| !tarn.contains(t) && tarn.iter().any(|o| (o.0 - t.0).abs() + (o.1 - t.1).abs() == 1)).min_by(|a, b| { let far = |t: &At| apart(*t, mid) - if wet(t) { 0.8 } else { 0. }; far(a).against(&far(b)) });
            match next { Some(t) if apart(*t, mid) < 2.3 => tarn.push(*t), _ => break }
        }
        if tarn.len() < TARN.0 { return None; }
        for t in &tarn { let i = self.at(t.0, t.1); (self.p.f.tiles[i], self.trap[i], self.taken[i]) = (Tile::Water, true, true); }
        if !self.whole(r, true) || !self.served(r) { return None; }
        for t in self.p.f.things.iter_mut().filter(|t| t.room == r && t.kind == Brazier) { t.on = false; }

        // One for each of so many sleepers, and one that somebody left a thing in.
        let held = self.beds(r).len().smaller(HELD);
        let mut blocks: Vec<At> = vec![];
        for at in self.spots(r, 3, |_, x, y| -(apart((x, y), mid) - 2.6).abs() * 1.5) {
            if blocks.len() > held { break; }
            if apart(at, mid) > 5.5 || blocks.iter().any(|b| apart(*b, at) < 1.9) { continue; }
            let Some(i) = self.stand(r, Icefast, at) else { continue };
            // Populated when the floor opens, once armour has been dealt.
            if blocks.len() < held { self.p.f.things[i].n = 1; } else { self.p.f.things[i].on = true; }
            blocks.push(at);
        }
        if blocks.len() < 2 || tarn.iter().any(|t| blocks.iter().all(|b| apart(*b, *t) > TARN_COLD)) { return None; }
        // How warm coals here would make the tarn at its warmest, against the cold of the blocks, and where that is.
        let warms = |c: At| tarn.iter().map(|w| { let d = apart(*w, c); (gem_matter::bank::AIR + HEARTH * COALS / (1. + 2. * d * d) - blocks.iter().map(|b| COLD * (1. - apart(*b, *w) / COLD_FAR)).fold(0., Alike::larger), *w) }).max_by(|a, b| a.0.against(&b.0)).filter(|w| w.0 > OPENS).map(|w| w.1);
        let there = self.p.f.things.iter().filter(|t| t.room == r && t.kind == Brazier).find_map(|t| warms((t.x as i32, t.y as i32)));
        // What lies under the ice lies where those coals, lit, would open it.
        let sunk = match there { Some(w) => w, None => { let at: Vec<At> = self.spots(r, 3, |_, x, y| -apart((x, y), mid) * 2.).into_iter().filter(|a| warms(*a).is_some()).collect(); warms(self.stand_at(r, Brazier, at)?.1)? } };
        let item = roll_item(&mut self.rng, self.depth);
        self.put(r, Sunk, sunk.0, sunk.1).n = item as i32;
        // The floor is slick between them.
        let slick = self.spots(r, 4, |_, x, y| -apart((x, y), mid)).into_iter().find_map(|t| self.lie(r, Stuff::Ice, SLICK, t, None));
        Some((slick.into_iter().collect(), None))
    }
}
