//! What flies off a wall is what was seen on it, and behind it: a new hole, or one grown deeper, lets out the very grains that
//! lay there (`gem_matter::lay`). For the eyes only; the rules know of the hole and need nothing else.

use gem_core::{building::{Building, Chip, Marked, SIDES}, form::Form, map::Floor};
use gem_matter::{GRAIN, Stuff, lay};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bit { pub at: [f32; 3], /// Away from the wall.
    pub out: [f32; 2], pub rgb: [u8; 3], pub of: Stuff, /// The same for all that hang together, and tear off as one.
    pub with: u32 }

/// A hole as the card has it, which holds it in bytes: so that both have the same grains gone.
pub fn told(c: &Chip) -> [u8; 3] {
    let byte = |v: f32| (v * 255.).round().clamp(0., 255.) as u8;
    [byte(c.along), byte((c.h + 1.) / 8.), byte(c.r * 2.).max(1)]
}

#[derive(Default)]
pub struct Broke { rev: u32, was: HashMap<(i32, i32), Vec<Chip>>, pub bits: Vec<Bit> }
impl Broke {
    /// Call when a frame begins. `fresh`: the floor is another one, and its holes are old.
    pub fn follow(&mut self, b: Option<&Building>, f: &Floor, form: Option<&Form>, fresh: bool) {
        self.bits.clear();
        let Some(b) = b else { self.was.clear(); return };
        if b.rev == self.rev && !fresh { return; }
        self.rev = b.rev;
        if !fresh { for m in &b.marked { if self.was.get(&(m.x, m.y)) != Some(&m.chips) { let old = self.was.get(&(m.x, m.y)).map_or(&[][..], |v| v); out_of(m, old, f, form, &mut self.bits); } } }
        self.was = b.marked.iter().map(|m| ((m.x, m.y), m.chips.clone())).collect();
    }
}
/// The grains of one tile of wall that are gone now and were not before.
fn out_of(m: &Marked, old: &[Chip], f: &Floor, form: Option<&Form>, bits: &mut Vec<Bit>) {
    for (k, s) in SIDES.iter().enumerate() {
        let (ox, oy) = (m.x + s.0, m.y + s.1);
        if ox < 0 || oy < 0 || ox >= f.w || oy >= f.h || m.chips.iter().all(|c| c.side as usize != k) { continue; }
        // Where on its page: the grain at `n` along the tile and `v` up.
        let n = (1. / GRAIN).round() as i32;
        let first = lay::along(*s, m.x as f32 + 0.5, m.y as f32 + 0.5).floor() as i32 * n;
        // Whether it runs against the east or the south.
        let back = s.1 - s.0 < 0;
        let deep = |chips: &[Chip], u: i32, v: i32| chips.iter().filter(|c| c.side as usize == k).map(|c| {
            let [a, h, r] = told(c).map(|b| b as f32 / 255.);
            lay::sunk(u, v, first as f32 * GRAIN + if back { 1. - a } else { a }, h * 8. - 1., r * 0.5)
        }).max().unwrap_or(0);
        let (low, high) = m.chips.iter().filter(|c| c.side as usize == k).fold((f32::MAX, f32::MIN), |(a, b), c| (a.min(c.h - c.r * 1.4), b.max(c.h + c.r * 1.4)));
        let row = |h: f32| ((h - lay::LOWEST) / GRAIN).floor() as i32;
        for v in row(low)..=row(high) { for u in first..first + n {
            let (now, was) = (deep(&m.chips, u, v), deep(old, u, v));
            if now <= was { continue; }
            // Where on the face it is, and which way of building shows there.
            let a = (u - first) as f32 * GRAIN + GRAIN / 2.;
            let a = if back { 1. - a } else { a };
            let on = |o: i32, k: i32| if o == 0 { k as f32 + a } else { k as f32 + 0.5 + o as f32 * 0.5 };
            let high = lay::LOWEST + (v as f32 + 0.5) * GRAIN;
            // Where earth has come through there is no stone left to fly.
            if form.is_some_and(|form| form.earth(ox, oy, k, high)) { continue; }
            let look = f.look_of(on(s.0, m.x), on(s.1, m.y), high, *s);
            for d in was..now {
                // The face of the wall is on the side it looks to; it goes in from there.
                let face = |o: i32, k: i32| if o == 0 { k as f32 + a } else { k as f32 + 0.5 + o as f32 * (0.5 - (d as f32 + 0.5) * GRAIN) };
                let l = lay::page(look, lay::Deep::at(d)).at(u, v);
                let long = crate::ether::flung::long(l.stuff()) as i32;
                let with = [u, v.div_euclid(long), d, k as i32].into_iter().fold(m.x as u32 ^ (m.y as u32) << 8, |a, b| (a ^ b as u32).wrapping_mul(0x9e37_79b1).rotate_left(13));
                bits.push(Bit { at: [face(s.0, m.x), face(s.1, m.y), high], out: [s.0 as f32, s.1 as f32], rgb: l.rgb, of: l.stuff(), with });
            }
        } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::World;

    /// On every side of a wall: as many as the hole is deep, each the grain that lay there, and none of them twice.
    #[test]
    fn what_flies_off_is_what_was_seen() {
        let w = World::lab(5);
        for (k, s) in SIDES.iter().enumerate() {
            let (x, y) = (6, 6);
            let look = w.floor.look_of(x as f32 + 0.5 + s.0 as f32 * 0.5, y as f32 + 0.5 + s.1 as f32 * 0.5, 1.2, *s);
            let c = Chip { side: k as u8, along: 0.4, h: 1.2, r: 0.2 };
            let mut all = vec![];
            out_of(&Marked { x, y, chips: vec![c] }, &[], &w.floor, None, &mut all);
            let seen: Vec<_> = all.iter().filter(|b| ((b.at[0] - x as f32 - 0.5) * s.0 as f32 + (b.at[1] - y as f32 - 0.5) * s.1 as f32) > 0.5 - GRAIN).collect();
            let round = std::f32::consts::PI * (c.r / GRAIN).powi(2);
            assert!((seen.len() as f32 / round - 1.).abs() < 0.35, "{k}: {} of {round}", seen.len());
            for b in &seen {
                assert_eq!(b.rgb, lay::wall(look, lay::along(*s, b.at[0], b.at[1]), b.at[2], 0).rgb, "{k}: {b:?}");
                let along = if s.0 == 0 { b.at[0] - x as f32 } else { b.at[1] - y as f32 };
                assert!((along - c.along).hypot(b.at[2] - c.h) < c.r * 1.4, "{k}: {b:?}");
            }
            // Hit again, it gives only what is new.
            let mut more = vec![];
            out_of(&Marked { x, y, chips: vec![Chip { r: 0.25, ..c }] }, &[c], &w.floor, None, &mut more);
            assert!(!more.is_empty() && more.iter().all(|b| !all.contains(b)));
            let mut whole = vec![];
            out_of(&Marked { x, y, chips: vec![Chip { r: 0.25, ..c }] }, &[], &w.floor, None, &mut whole);
            assert_eq!(whole.len(), all.len() + more.len());
        }
    }
    #[test]
    fn no_stone_flies_off_a_face_of_earth() {
        let mut seen = [0; 2];
        for seed in gem_asked::among(1..20) {
            let f = Floor::generate(seed, 2, Default::default());
            let form = Form::of(&f);
            for y in 1..f.h - 1 { for x in 1..f.w - 1 { for (k, s) in SIDES.iter().enumerate() {
                let (ox, oy) = (x + s.0, y + s.1);
                if f.tiles[(y * f.w + x) as usize].open() || !form.bite(ox, oy, k).is_some_and(|b| b.torn) { continue; }
                let low = form.knots(ox, oy)[0];
                let shows = |h: f32| [-0.12, 0., 0.12].iter().all(|d| form.earth(ox, oy, k, h + d));
                let Some(h) = (0..40).map(|n| low + 1.2 + n as f32 * 0.05).find(|h| shows(*h)) else { continue };
                for (n, h) in [(0, h), (1, low + 0.7)] {
                    let mut all = vec![];
                    out_of(&Marked { x, y, chips: vec![Chip { side: k as u8, along: 0.5, h, r: 0.06 }] }, &[], &f, Some(&form), &mut all);
                    assert_eq!(all.is_empty(), n == 0, "{x},{y} side {k} at {h}");
                    seen[n] += 1;
                }
            } } }
        }
        if gem_asked::all("how many there are of all the seeds") { assert!(seen[0] > 5, "{seen:?}"); }
    }
    #[test]
    fn it_flies_off_once() {
        let mut w = World::lab(5);
        let mut b = Broke::default();
        b.follow(Some(&w.building), &w.floor, None, true);
        w.building.marked.push(Marked { x: 1, y: 8, chips: vec![Chip { side: 0, along: 0.5, h: 1., r: 0.1 }] });
        w.building.rev += 1;
        b.follow(Some(&w.building), &w.floor, None, false);
        assert!(!b.bits.is_empty());
        b.follow(Some(&w.building), &w.floor, None, false);
        assert!(b.bits.is_empty());
        // Nor when the floor is come back to.
        b.follow(Some(&w.building), &w.floor, None, true);
        assert!(b.bits.is_empty());
    }
}
