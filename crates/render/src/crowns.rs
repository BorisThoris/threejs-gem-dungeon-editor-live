//! The shade of the crowns: `crowns` in `sky.wgsl`. Each leaf that hangs on a tree is laid where the sun throws it on a level as high as
//! crowns are, one bit to a lump of the ground, so light falls through where no leaf is. A leaf that is cut, burnt, blown off or not
//! yet out throws none. The sun goes on, so the trees are gone through by turns.

use crate::level::{Level, MAP};
use gem_core::map::{Floor, Thing};
use gem_core::places::Which;
use gem_core::props::{Prop, stance, stand};
use gem_core::season::{leaf_life, leaf_out, leaf_step};
use gem_core::{World, elder::is_elder, green::is_tree};
use gem_matter::{Figure, Part, Stuff, plan};

/// Lumps to a tile, and texels: each has the bits of four side by side and eight below each other.
const LUMPS: i32 = 16;
const TEXELS: (usize, usize) = (4, 2);
pub(crate) const ROWS: usize = TEXELS.1 * MAP;
const WIDE: usize = TEXELS.0 * MAP;
/// The level all of it lies on. A sun lower than this throws it no further. Under so much over the ground there is only trunk. The shader has the same three.
const PLANE: f32 = 4.;
const LOWEST: f32 = 0.2;
const UNDER: f32 = 1.7;
/// The way to the sun is another when it has gone on by one of so many parts, and then a shade moves by about a lump.
const FINE: f32 = 48.;
/// So many trees are asked in one picture whether they are as they were, and so many laid anew. Those next to the eye do not wait when one comes there.
const ASKED: usize = 24;
const LAID: usize = 2;
const NEAR: f32 = 14.;

/// What a shade was laid from.
#[derive(Clone, Copy, PartialEq)]
struct Key { sun: [i32; 3], leaf: u8, rev: u32, figure: Figure, at: [i32; 3] }
struct Shade { id: usize, key: Key, /// Which tiles it is on, and the bits of each, row by row.
    from: (i32, i32), size: (i32, i32), bits: Vec<[u32; 8]> }
/// Tiles that are not as they were: from where, and how many.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Anew { pub x: usize, pub y: usize, pub w: usize, pub h: usize }

#[derive(Default)]
pub struct Crowns { all: Vec<Shade>, of: Which, next: usize, card: Vec<[u8; 4]>, parts: Vec<Part> }
impl Crowns {
    /// `sun`: the way to it. Says which parts of the picture are to be sent.
    pub fn frame(&mut self, w: Option<&World>, level: &Level, eye: [f32; 3], sun: [f32; 3]) -> Vec<Anew> {
        let Some(w) = w.filter(|w| w.sky.on) else { return vec![] };
        let f = &w.floor;
        let mut anew = vec![];
        let new = self.card.is_empty() || self.of != f.which();
        if new {
            (self.of, self.next) = (f.which(), 0);
            self.all.clear();
            self.card.clear();
            self.card.resize(WIDE * ROWS, [0; 4]);
            anew.push(Anew { x: 0, y: 0, w: MAP, h: MAP });
        }
        if sun[2] <= 0. { return anew; }
        let trees: Vec<&Thing> = f.things.iter().filter(|t| !t.gone && (is_tree(t.kind) || is_elder(t.kind))).collect();
        // One that has been felled takes its shade with it.
        while let Some(k) = self.all.iter().position(|s| !trees.iter().any(|t| t.id == s.id)) { let s = self.all.swap_remove(k); anew.extend(self.merge(f, s.from, s.size)); }
        let (mut asked, mut laid) = (0, 0);
        while asked < trees.len() && if new { true } else { asked < ASKED && laid < LAID } {
            let t = trees[self.next % trees.len()];
            self.next = (self.next + 1) % trees.len();
            asked += 1;
            if new && (t.x - eye[0]).hypot(t.y - eye[1]) > NEAR { continue; }
            let prop = w.prop(t.id);
            let Some((figure, _)) = stance(t) else { continue };
            let ground = level.ground_at(t.x, t.y);
            let key = Key { sun: sun.map(|v| (v * FINE).round() as i32), leaf: leaf_step(w.leaves.of(t.id)), rev: prop.map_or(0, |p| p.body.rev + 1), figure, at: [t.x, t.y, ground - prop.map_or(0., |p| p.sunk)].map(|v| (v * 64.) as i32) };
            let was = self.all.iter().position(|s| s.id == t.id);
            if was.is_some_and(|k| self.all[k].key == key) { continue; }
            laid += 1;
            let s = lay(t, prop, key, ground, sun, (f.w, f.h), &mut self.parts);
            let (from, size) = (s.from, s.size);
            let old = match was { Some(k) => { let old = std::mem::replace(&mut self.all[k], s); (old.from, old.size) } None => { self.all.push(s); (from, (0, 0)) } };
            anew.extend(self.merge(f, old.0, old.1));
            anew.extend(self.merge(f, from, size));
        }
        anew
    }
    /// Lays those tiles together out of all the shades there are on them.
    fn merge(&mut self, f: &Floor, from: (i32, i32), size: (i32, i32)) -> Option<Anew> {
        let (x0, y0, x1, y1) = (from.0.max(0), from.1.max(0), (from.0 + size.0).min(f.w).min(MAP as i32), (from.1 + size.1).min(f.h).min(MAP as i32));
        if x1 <= x0 || y1 <= y0 { return None; }
        let near: Vec<&Shade> = self.all.iter().filter(|s| s.from.0 < x1 && s.from.1 < y1 && s.from.0 + s.size.0 > x0 && s.from.1 + s.size.1 > y0).collect();
        for y in y0..y1 { for x in x0..x1 {
            let mut all = [0u32; 8];
            for s in &near { let (a, b) = (x - s.from.0, y - s.from.1); if a >= 0 && b >= 0 && a < s.size.0 && b < s.size.1 { for (to, of) in all.iter_mut().zip(&s.bits[(b * s.size.0 + a) as usize]) { *to |= of; } } }
            for (k, v) in all.iter().enumerate() { self.card[(y as usize * TEXELS.1 + k / TEXELS.0) * WIDE + x as usize * TEXELS.0 + k % TEXELS.0] = v.to_le_bytes(); }
        } }
        Some(Anew { x: x0 as usize, y: y0 as usize, w: (x1 - x0) as usize, h: (y1 - y0) as usize })
    }
    /// Those tiles as the card wants them: from which texel on, and how many each way. They lie in rows of `WIDE`.
    pub fn texels(&self, a: Anew) -> ((usize, usize), &[[u8; 4]], usize, (usize, usize)) {
        let (x, y) = (a.x * TEXELS.0, a.y * TEXELS.1);
        ((x, y), &self.card[y * WIDE + x..], WIDE, (a.w * TEXELS.0, a.h * TEXELS.1))
    }
    #[cfg(test)]
    fn dark(&self, x: f32, y: f32) -> bool {
        let (a, b) = ((x * LUMPS as f32).floor() as usize, (y * LUMPS as f32).floor() as usize);
        u32::from_le_bytes(self.card[b / 8 * WIDE + a / 4]) >> (b % 8 * 4 + a % 4) & 1 == 1
    }
}
/// Everything of one tree that is over a head, thrown on the level.
#[allow(clippy::too_many_arguments)]
fn lay(t: &Thing, prop: Option<&Prop>, key: Key, ground: f32, sun: [f32; 3], floor: (i32, i32), parts: &mut Vec<Part>) -> Shade {
    let none = Shade { id: t.id, key, from: (0, 0), size: (0, 0), bits: vec![] };
    let Some(f) = stand(t, prop.map_or(0., |p| p.sunk), parts) else { return none };
    let steep = sun[2].max(LOWEST);
    let mut lumps: Vec<(i32, i32)> = vec![];
    for (j, s) in plan(f).slots.iter().enumerate() {
        if s.core || prop.is_some_and(|p| p.body.skin.get(j).is_some_and(|k| !k.held)) { continue; }
        if s.thin && s.stuff == Stuff::Leaf && !leaf_out(key.leaf, leaf_life(s)) { continue; }
        let p = parts[s.part as usize].put(s.at);
        if p.2 < UNDER { continue; }
        let far = (PLANE - p.2 - ground) / steep;
        lumps.push((((p.0 + sun[0] * far) * LUMPS as f32).floor() as i32, ((p.1 + sun[1] * far) * LUMPS as f32).floor() as i32));
    }
    lumps.retain(|l| l.0 >= 0 && l.1 >= 0 && l.0 < floor.0 * LUMPS && l.1 < floor.1 * LUMPS);
    let Some(first) = lumps.first() else { return none };
    let (lo, hi) = lumps.iter().fold((*first, *first), |(a, b), l| ((a.0.min(l.0), a.1.min(l.1)), (b.0.max(l.0), b.1.max(l.1))));
    let from = (lo.0 / LUMPS, lo.1 / LUMPS);
    let size = (hi.0 / LUMPS - from.0 + 1, hi.1 / LUMPS - from.1 + 1);
    let mut bits = vec![[0u32; 8]; (size.0 * size.1) as usize];
    for (a, b) in lumps {
        let (u, v) = ((a % LUMPS) as usize, (b % LUMPS) as usize);
        bits[((b / LUMPS - from.1) * size.0 + a / LUMPS - from.0) as usize][v / 8 * TEXELS.0 + u / 4] |= 1 << (v % 8 * 4 + u % 4);
    }
    Shade { from, size, bits, ..none }
}
/// How much is left of what is so far off, when what comes next in line is at `next`: all of it until close to there, then ever less.
pub(crate) fn drawn_in(far: f32, next: f32) -> f32 { ((next - far) / (next * 0.3).max(1e-3)).clamp(0., 1.) }

#[cfg(test)]
mod tests {
    use super::*;
    const SUN: [f32; 3] = [0.5, 0.2, 0.84];
    fn all(w: &World, l: &Level, c: &mut Crowns, sun: [f32; 3]) { for _ in 0..400 { c.frame(Some(w), l, [12., 12., 1.6], sun); } }
    fn wood(year: f32) -> (World, Level, Crowns) { let mut w = World::lab_wood(3, 40); w.lab_year(year); let mut l = Level::default(); l.build(&w.floor); let mut c = Crowns::default(); all(&w, &l, &mut c, SUN); (w, l, c) }
    fn much(c: &Crowns) -> u32 { c.card.iter().map(|t| u32::from_le_bytes(*t).count_ones()).sum() }

    /// What has let its leaves go throws the shade of its boughs, and the sun comes through between the leaves of any crown.
    #[test]
    fn bare_crowns_let_the_sun_through() {
        let (summer, winter) = (much(&wood(1.).2), much(&wood(3.).2));
        println!("{summer} lumps dark in summer, {winter} in winter");
        assert!(summer > winter * 3 / 2 && winter > 0);
        let (w, _, c) = wood(1.);
        let t = w.floor.things.iter().find(|t| t.kind == gem_core::map::ThingKind::Oak).unwrap();
        // The shade of its middle, at the level.
        let ground = c.all.iter().find(|s| s.id == t.id).unwrap().key.at[2] as f32 / 64.;
        let far = (PLANE - ground - 4.5) / SUN[2];
        let dark = (0..1024).filter(|k| c.dark(t.x + SUN[0] * far + (k % 32) as f32 / 16. - 1., t.y + SUN[1] * far + (k / 32) as f32 / 16. - 1.)).count();
        println!("{dark} of 1024 under an oak");
        assert!((400..1010).contains(&dark));
    }
    /// It is the leaves that are there: one tree less, or the sun elsewhere, and it is as if it had been laid so from the start.
    #[test]
    fn a_shade_that_is_kept_up_is_as_a_new_one() {
        let (mut w, l, mut c) = wood(1.);
        let i = w.floor.things.iter().position(|t| is_tree(t.kind)).unwrap();
        w.floor.things[i].gone = true;
        let other = [-0.4, 0.5, 0.77];
        all(&w, &l, &mut c, other);
        let mut new = Crowns::default();
        all(&w, &l, &mut new, other);
        assert!(much(&c) > 0 && c.card == new.card);
        // And nothing is sent when nothing is other.
        assert!((0..40).all(|_| c.frame(Some(&w), &l, [12., 12., 1.6], other).is_empty()));
        // It ends where the sky does.
        assert!(Crowns::default().frame(None, &l, [0.; 3], SUN).is_empty());
    }
    #[test]
    fn a_leaf_stops_shading_when_it_goes_and_a_bough_still_shades() {
        let (mut w, l, _) = wood(1.);
        let t = w.floor.things.iter().find(|t| t.kind == gem_core::map::ThingKind::Oak).unwrap().clone();
        w.lab_chip(t.id);
        let mut prop = w.prop(t.id).unwrap().clone();
        let mut parts = vec![];
        let f = stand(&t, prop.sunk, &mut parts).unwrap();
        let slots = &plan(f).slots;
        let lump = |s: &gem_matter::Slot| {
            let p = parts[s.part as usize].put(s.at);
            [p.0, p.1].map(|v| (v * LUMPS as f32).floor() as i32)
        };
        let high = |s: &gem_matter::Slot| !s.core && parts[s.part as usize].put(s.at).2 > UNDER;
        let leaf = slots.iter().position(|s| high(s) && s.thin && s.stuff == Stuff::Leaf).unwrap();
        let bough = slots.iter().position(|s| high(s) && s.stuff == Stuff::Wood && lump(s) != lump(&slots[leaf])).unwrap();
        for (i, skin) in prop.body.skin.iter_mut().enumerate() { skin.held = i == leaf || i == bough; }
        let ground = l.ground_at(t.x, t.y);
        let count = |prop: &Prop, age: u8| {
            let key = Key { sun: [0, 0, 48], leaf: age, rev: prop.body.rev, figure: f, at: [0; 3] };
            lay(&t, Some(prop), key, ground, [0., 0., 1.], (w.floor.w, w.floor.h), &mut vec![])
                .bits.iter().flatten().map(|b| b.count_ones()).sum::<u32>()
        };
        let life = leaf_life(&slots[leaf]);
        let (opens, falls) = ((life & 15) * 8, 128 + (life >> 4) * 8);
        assert_eq!([opens, opens + 1, falls - 1, falls].map(|age| count(&prop, age)), [1, 2, 2, 1]);
        prop.body.skin[leaf].held = false;
        assert_eq!(count(&prop, 127), 1);
    }
    #[test]
    fn the_shader_has_the_same_numbers() {
        let s = include_str!("shaders/sky.wgsl");
        for says in [format!("PLANE: f32 = {PLANE:?};"), format!("LOWEST: f32 = {LOWEST:?};"), format!("UNDER: f32 = {UNDER:?};"), format!("SHADES: i32 = {};", crate::gpu::SHADES)] { assert!(s.contains(&says), "{says}"); }
    }
}
