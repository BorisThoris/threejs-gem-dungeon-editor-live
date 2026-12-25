//! Where somebody made poison, and balm against it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;

impl Dresser<'_> {
    /// Poison from a jar that has cracked, run in under the sleepers, with a fire a push away; more of it standing by them in
    /// jars that a ball or a blow lets out; and by the wall, out of the way of all that, the balm.
    pub(super) fn still(&mut self, r: usize) -> Filled {
        let mut beds: Vec<At> = self.beds(r).into_iter().map(|b| b.1).filter(|b| self.door2(r, b.0, b.1) >= own::VENOM_OFF).collect();
        beds.sort_by_key(|b| std::cmp::Reverse(self.door2(r, b.0, b.1)));
        beds.clone().into_iter().find_map(|from| self.attempt(|s| {
            let under = |b: At, much: f32| Lie { stuff: Stuff::Venom, x: b.0 as f32 + 0.5, y: b.1 as f32 + 0.5, much, from: None };
            let other = beds.iter().copied().filter(|b| apart(*b, from) > 1.).min_by(|a, b| apart(*a, from).against(&apart(*b, from))).map(|b| under(b, own::VENOM * 0.8));
            let close = |t: At| (1.9..4.).contains(&apart(t, from));
            let old = s.p.f.things.iter().find(|t| t.room == r && t.kind == Brazier && close((t.x as i32, t.y as i32))).map(|t| t.id);
            let fire = match old { Some(f) => f, None => { let mut at = s.spots(r, 3, |_, x, y| -(apart((x, y), from) - 2.3).abs() * 3.); at.retain(|a| close(*a)); s.stand_at(r, Brazier, at)?.0 } };
            s.p.f.things[fire].on = true;
            // Not two in one another's way, and none so near the fire that it is lost with it.
            let hot = (s.p.f.things[fire].x as i32, s.p.f.things[fire].y as i32);
            let mut jars: Vec<At> = vec![];
            for t in s.spots(r, 3, |s, x, y| -(s.abed(r, x, y) - 1.3).abs() * 3.) {
                if jars.len() < 3 && apart(t, hot) > 1.5 && jars.iter().all(|j| apart(*j, t) > 1.9) && let Some(i) = s.stand(r, Jar, t) { s.p.f.things[i].n = Stuff::Venom as i32; jars.push(t); }
            }
            if jars.len() < 2 { return None; }
            let mut balm = 0;
            for t in s.spots(r, 2, |s, x, y| s.walls_by(x, y) as f32 * 2. + s.abed(r, x, y).smaller(4.)) {
                if balm < 2 && apart(t, hot) > 1.5 && jars.iter().all(|j| apart(*j, t) > 1.4) && let Some(i) = s.stand(r, Jar, t) { s.p.f.things[i].n = Stuff::Balm as i32; jars.push(t); balm += 1; }
            }
            if balm == 0 { return None; }
            // It has run a little way towards the fire.
            let trail = s.lie(r, Stuff::Venom, own::TRAIL, ((from.0 + hot.0).div_euclid(2), (from.1 + hot.1).div_euclid(2)), None);
            Some((std::iter::once(under(from, own::VENOM)).chain(other).chain(trail).collect(), None))
        }))
    }
    /// Here and there what stands where an urn would is a jar. Where is asked of the place itself, so nothing else moves for it.
    pub(super) fn odd_jars(&mut self) {
        let seed = self.p.f.seed.wrapping_mul(0x9e37_79b1);
        for i in 0..self.p.f.things.len() {
            let t = &self.p.f.things[i];
            if t.kind != Urn || t.gone || self.p.f.made_of(t.room).is_some() || self.kind(t.room) != Normal || self.door2(t.room, t.x as i32, t.y as i32) < own::JARS_OFF { continue; }
            let roll = ((t.y as u32 * self.p.f.w as u32 + t.x as u32).wrapping_mul(0x85eb_ca6b) ^ seed).wrapping_mul(0xc2b2_ae35) >> 16;
            let of = match roll % own::JARS_ONE_IN { 0 => Stuff::Balm, 1..=3 => Stuff::Venom, 4 => Stuff::Quicksilver, _ => continue };
            let t = &mut self.p.f.things[i];
            (t.kind, t.n) = (Jar, of as i32);
        }
    }
}
