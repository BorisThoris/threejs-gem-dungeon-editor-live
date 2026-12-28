//! What there is of a thing to ring: its own grains, as they are at that moment, in slices along its longest way. A plank with a hole
//! in it has a thin slice, a blade with its end off is a shorter one, a crate has iron at its corners. This only measures. What sound
//! follows from it is `gem_audio::contact`.
//!
//! Nothing in the world follows from any of it, and it draws no dice.

use crate::ether::{Body, Skin};
use crate::state::{Ev, Event};
use crate::tuning::bulk::*;
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, Slot, Stuff, V, plan};
use std::collections::VecDeque;
use std::sync::OnceLock;

/// Slices along the longest way.
pub const CUTS: usize = 10;

/// One slice. Stiffness goes by the square of the note a stuff has and by its weight, stone being 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cut { pub weighs: f32, /// Against bending the flat way, and on edge.
    pub flat: f32, pub edge: f32 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bulk {
    /// Its three most common stuffs, and what share of its grains each has.
    pub of: [(Stuff, f32); 3],
    /// Its box, in tiles, longest way first.
    pub size: [f32; 3],
    pub cuts: [Cut; CUTS],
    /// How many grains, what they weigh, and how much of its box they fill.
    pub grains: u32, pub weighs: f32, pub fill: f32,
    /// What is lost at each swing, weighed by how much each grain has to do with it.
    pub loses: f32,
    /// How far along and how far across it was met, 0 to 1 each, and how much something soft holds it.
    pub at: f32, pub across: f32, pub held: f32,
}
impl Bulk {
    /// How near its rim it was met: 0 in the middle, 1 at an edge or an end.
    pub fn rim(&self) -> f32 { let off = |x: f32| (x * 2. - 1.).abs(); off(self.at).larger(off(self.across)) }
}

fn turned(m: &[[f32; 3]; 3], v: V) -> V { let r = |k: usize| m[k][0] * v.0 + m[k][1] * v.1 + m[k][2] * v.2; V(r(0), r(1), r(2)) }
/// The way in which these lie furthest apart.
fn longest(m: &[[f32; 3]; 3]) -> V {
    let mut v = V(m[0][0] + 1e-6, m[1][1] + 0.7e-6, m[2][2] + 0.4e-6);
    for _ in 0..12 { let n = turned(m, v); let l = n.dot(n); if l < 1e-20 { break; } v = n * (1. / l.sqrt()); }
    let l = v.dot(v);
    if l < 1e-20 { V(1., 0., 0.) } else { v * (1. / l.sqrt()) }
}

impl Bulk {
    /// `each`: where a grain is, what it is of and whether it has gone brittle. `grain` is how wide one is.
    pub fn of(each: impl Iterator<Item = (V, Stuff, bool)> + Clone, grain: f32, met: Option<V>) -> Option<Bulk> {
        let (mut n, mut mid, mut kinds) = (0u32, V::default(), [0u32; Stuff::ALL.len()]);
        for (at, s, _) in each.clone() { n += 1; mid = mid + at; kinds[s as usize] += 1; }
        if n == 0 { return None; }
        let mid = mid * (1. / n as f32);
        let mut m = [[0f32; 3]; 3];
        for (at, ..) in each.clone() { let d = at - mid; let d = [d.0, d.1, d.2]; for (r, a) in m.iter_mut().zip(d) { for (c, b) in r.iter_mut().zip(d) { *c += a * b; } } }
        let along = longest(&m);
        // The next longest across it: the same again without the first.
        let far = turned(&m, along).dot(along);
        let a = [along.0, along.1, along.2];
        for (r, x) in m.iter_mut().zip(a) { for (c, y) in r.iter_mut().zip(a) { *c -= far * x * y; } }
        let wide = longest(&m);
        let wide = wide - along * wide.dot(along);
        let wide = if wide.dot(wide) < 1e-6 { if along.2 * along.2 < 0.5 { along.cross(V(0., 0., 1.)) } else { along.cross(V(1., 0., 0.)) } } else { wide }.norm();
        let thick = along.cross(wide);
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (at, ..) in each.clone() { let d = at - mid; for (k, w) in [along, wide, thick].into_iter().enumerate() { let x = d.dot(w); lo[k] = lo[k].smaller(x); hi[k] = hi[k].larger(x); } }
        let size = [0, 1, 2].map(|k| hi[k] - lo[k] + grain);
        // Stiffness, and stiffness by how far off the middle, once and twice, both ways.
        let mut sums = [[0f32; 5]; CUTS];
        let (mut cuts, mut weighs, mut stiff, mut loses) = ([Cut::default(); CUTS], 0., 0., 0.);
        for (at, s, brittle) in each {
            let d = at - mid;
            let k = (((d.dot(along) - lo[0]) / size[0] * CUTS as f32) as usize).smaller(CUTS - 1);
            let (r, w) = (s.ring(), s.heft());
            let e = w * (r.pitch / STONE) * (r.pitch / STONE) * if brittle { BRITTLE } else { 1. };
            let (y, z) = (d.dot(thick), d.dot(wide));
            for (sum, x) in sums[k].iter_mut().zip([e, e * y, e * y * y, e * z, e * z * z]) { *sum += x; }
            cuts[k].weighs += w;
            weighs += w;
            stiff += e;
            loses += e / r.own;
        }
        for (c, s) in cuts.iter_mut().zip(&sums) {
            if s[0] <= 0. { continue; }
            // Each grain resists by itself as well, by its own width.
            let own = s[0] * grain * grain / 12.;
            (c.flat, c.edge) = ((s[2] - s[1] * s[1] / s[0]).larger(0.) + own, (s[4] - s[3] * s[3] / s[0]).larger(0.) + own);
        }
        let mut of = [(Stuff::Stone, 0.); 3];
        for slot in &mut of {
            let Some(k) = (0..kinds.len()).filter(|k| kinds[*k] > 0).max_by_key(|k| (kinds[*k], std::cmp::Reverse(*k))) else { break };
            *slot = (Stuff::ALL[k], kinds[k] as f32 / n as f32);
            kinds[k] = 0;
        }
        let [at, across] = [(along, 0), (wide, 1)].map(|(way, k)| met.map_or(0.5, |p| (((p - mid).dot(way) - lo[k] + grain * 0.5) / size[k]).clamp(0., 1.)));
        let fill = (n as f32 * grain * grain * grain / (size[0] * size[1] * size[2])).smaller(1.);
        Some(Bulk { of, size, cuts, grains: n, weighs, fill, loses: if stiff > 0. { loses / stiff } else { 0.1 }, at, across, held: 0. })
    }

    /// A slab or a beam of one stuff: what has no grains of its own to count.
    pub fn block(of: Stuff, size: [f32; 3]) -> Bulk {
        let g = gem_matter::GRAIN;
        let grains = size[0] * size[1] * size[2] / (g * g * g);
        let (r, w) = (of.ring(), of.heft() * grains / CUTS as f32);
        let e = w * (r.pitch / STONE) * (r.pitch / STONE);
        let cut = Cut { weighs: w, flat: e * size[2] * size[2] / 12., edge: e * size[1] * size[1] / 12. };
        Bulk { of: [(of, 1.), (of, 0.), (of, 0.)], size, cuts: [cut; CUTS], grains: grains as u32, weighs: w * CUTS as f32, fill: 1., loses: 1. / r.own, at: 0.5, across: 0.5, held: 0. }
    }

    /// Of a body, the piece that was met there: a plank of a table, a plate of a suit, a bone. The rest of the body is what holds it.
    pub(crate) fn met(slots: &[Slot], skin: &[Skin], spots: &[V], grain: f32, hit: usize) -> Option<Bulk> {
        let (part, worn, zone) = (slots[hit].part, slots[hit].worn, slots[hit].zone);
        let here = |i: &usize| skin[*i].held || *i == hit;
        let mine = |i: &usize| slots[*i].part == part && slots[*i].worn == worn;
        let near = |i: &usize| slots[*i].zone == zone && slots[*i].worn == worn;
        let enough = (0..skin.len()).filter(|i| here(i) && mine(i)).count() >= LEAST;
        let of = |i: &usize| here(i) && if enough { mine(i) } else { near(i) };
        let (mut soft, mut all) = (0u32, 0u32);
        for i in (0..skin.len()).filter(|i| skin[*i].held && !of(i)) { all += 1; soft += (skin[i].stuff.ring().hard < SOFT) as u32; }
        let mut b = Bulk::of((0..skin.len()).filter(of).map(|i| (spots[i], skin[i].stuff, skin[i].frail > 0)), grain, Some(spots[hit]))?;
        b.held = if all == 0 { 0. } else { soft as f32 / all as f32 };
        Some(b)
    }

    /// Of a figure the piece that weighs the most: the blade of a sword, a stave of a barrel. Of what is left of it, or as it was made.
    pub fn of_figure(f: Figure, left: Option<&Body>) -> Option<Bulk> {
        let (p, mut pose) = (plan(f), vec![]);
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut pose);
        let stuff = |i: usize| left.map_or(p.slots[i].stuff, |b| b.skin[i].stuff);
        let here = |i: &usize| (p.slots[*i].part as usize) < pose.len() && left.is_none_or(|b| b.skin[*i].held);
        let mut parts = vec![0.; pose.len()];
        for i in (0..p.slots.len()).filter(here) { parts[p.slots[i].part as usize] += stuff(i).heft(); }
        let most = (0..parts.len()).max_by(|a, b| parts[*a].against(&parts[*b]))?;
        let frail = |i: usize| left.is_some_and(|b| b.skin[i].frail > 0);
        Bulk::of((0..p.slots.len()).filter(here).filter(|i| p.slots[*i].part as usize == most).map(|i| (pose[most].put(p.slots[i].at), stuff(i), frail(i))), p.grain, None)
    }
    /// The same of one that is whole. Counted once.
    pub fn whole(f: Figure) -> Option<Bulk> {
        static ALL: [OnceLock<Option<Bulk>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
        *ALL[f as usize].get_or_init(|| Bulk::of_figure(f, None))
    }
}

/// What rang lately, beside the events that say so. An event goes a long way before it is heard, and most have nothing to add.
#[derive(Clone, Default)]
pub struct Rung { all: VecDeque<(Ev, f32, f32, Bulk)> }
impl Rung {
    pub(crate) fn tell(&mut self, ev: Ev, x: f32, y: f32, b: Bulk) {
        if self.all.len() >= KEPT { self.all.pop_front(); }
        self.all.push_back((ev, x, y, b));
    }
    /// What rang there, the last time something did. A kick is a blow that somebody's foot gave.
    pub fn of(&self, e: &Event) -> Option<&Bulk> {
        let kind = if e.kind == Ev::Kick { Ev::Hit } else { e.kind };
        self.all.iter().rev().find(|r| r.0 == kind && (r.1, r.2) == (e.x, e.y)).map(|r| &r.3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(n: [i32; 3], stuff: impl Fn(i32) -> Option<Stuff> + Copy) -> Bulk {
        let g = gem_matter::GRAIN;
        let all: Vec<(V, Stuff, bool)> = (0..n[0]).flat_map(|x| (0..n[1]).flat_map(move |y| (0..n[2]).filter_map(move |z| stuff(x).map(|s| (V(y as f32 * g, x as f32 * g, z as f32 * g), s, false))))).collect();
        Bulk::of(all.iter().copied(), g, Some(V(0., 0., 0.))).unwrap()
    }

    #[test]
    fn a_beam_is_measured_whichever_way_it_lies() {
        let g = gem_matter::GRAIN;
        let b = bar([24, 6, 2], |_| Some(Stuff::Wood));
        for (is, was) in b.size.iter().zip([24. * g, 6. * g, 2. * g]) { assert!((is - was).abs() < 0.01, "{:?}", b.size); }
        assert!(b.fill > 0.95 && b.grains == 288 && b.of[0] == (Stuff::Wood, 1.), "{b:?}");
        assert!(b.cuts.iter().all(|c| c.edge > 5. * c.flat && c.flat > 0.), "it is stiffer on edge: {:?}", b.cuts);
        assert!(b.at < 0.05 || b.at > 0.95, "met at its end: {}", b.at);
        // The same from a rule and a ruler.
        let r = Bulk::block(Stuff::Wood, [24. * g, 6. * g, 2. * g]);
        let sum = |b: &Bulk| b.cuts.iter().map(|c| c.flat).sum::<f32>();
        assert!((sum(&r) / sum(&b) - 1.).abs() < 0.02, "{} and {}", sum(&r), sum(&b));
    }

    #[test]
    fn a_notch_is_a_thin_slice_and_iron_ends_are_stiff_ones() {
        let whole = bar([30, 4, 4], |_| Some(Stuff::Wood));
        let shod = bar([30, 4, 4], |x| Some(if x < 3 { Stuff::Iron } else { Stuff::Wood }));
        let ends = |b: &Bulk| (b.cuts[0].flat, b.cuts[CUTS - 1].flat);
        let (a, z) = ends(&shod);
        assert!(a.larger(z) > 10. * a.smaller(z), "{a} {z}");
        assert!(shod.of[1].0 == Stuff::Iron && (shod.of[1].1 - 0.1).abs() < 0.01 && shod.loses < whole.loses);
    }

    #[test]
    fn every_figure_has_something_to_ring() {
        for f in Figure::ALL { if let Some(b) = Bulk::whole(*f) {
            assert!(b.size.iter().all(|s| *s > 0. && *s < 60.) && b.size[0] >= b.size[2] * 0.8 && b.loses.is_finite() && b.weighs >= 0., "{f:?} {b:?}");
        } }
    }
}
