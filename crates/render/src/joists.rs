//! What one sees of a joist, a beam or a rib that is not as it was built (`gem_core::beams`): hewn, it has a notch where it is thinnest, burnt
//! it is black about there, and of one that broke the ends still stick out of the walls, with splinters on them. Each of these is a length
//! that hangs under the roof like any other, and `pages` paints it.

use crate::pages::{Area, Burnt, Hangs};
use gem_core::beams::{Beams, Spar};
use gem_core::paving::TILE;
use gem_matter::Stuff;
use gem_matter::hash;
use gem_matter::lay::{self, Laid, Lies, Of};

/// Steps in which one sees that there is less of it, and that fire was at it.
const STEPS: f32 = 15.;
/// From here on, of what it had, somebody would call it whole.
const WHOLE: f32 = 0.95;
/// How far to both sides of its thinnest place a pick hews it, and how far fire eats it, in grains.
const HEWN: i32 = 6;
const EATEN: i32 = 12;
/// How long the ends of a broken one are, and its splinters, from and to; and how broad one of those is.
const STUB: (i32, i32) = (11, 30);
const SPLINTER: (i32, i32) = (3, 11);
const SLIVER: i32 = 2;
/// What is left of wood when it is out.
const COAL: [f32; 3] = [23., 20., 19.];
/// Wood that has not been in the air for long, and how much of that one sees where it was hewn.
const PALE: [f32; 3] = [214., 172., 112.];
const SEEN: f32 = 0.3;

fn steps(k: f32) -> u8 { (k.clamp(0., 1.) * STEPS).round() as u8 }
/// All one sees of those of a room, in a number.
pub(crate) fn look(b: &Beams) -> u32 {
    b.spars.iter().fold(1, |a: u32, s| {
        let whole = !s.gone && s.left >= WHOLE;
        let is = if whole { 0 } else { 1 + s.gone as u32 + ((steps(s.left) as u32) << 2) + ((steps(s.burnt) as u32) << 6) + ((s.cut as u32) << 10) };
        a.wrapping_mul(0x0100_0193) ^ is
    })
}
/// The lengths one sees of it.
pub(crate) fn pieces(s: &Spar, area: Area, tree: impl Fn(u32) -> u32, to: &mut Vec<Hangs>) {
    let wood = s.of == Stuff::Wood;
    // The wedges of a rib stand together or not at all.
    if s.gone && !wood { return; }
    let id = (s.along as u32) << 31 ^ (s.at as u32) << 12 ^ s.from as u32;
    let whim = |n: u32, (a, b): (i32, i32)| a + (hash(id.wrapping_mul(64).wrapping_add(n)) * (b - a + 1) as f32) as i32;
    let (broad, long) = (s.broad(), s.to - s.from);
    let burnt = (s.burnt > 0.).then(|| Burnt { much: steps(s.burnt * 2.5), about: s.from + s.cut, far: EATEN });
    let notch = !s.gone && s.burnt <= 0.;
    let mut put = |a: i32, b: i32, side: (i32, i32), deep: i32, ends: [bool; 2]| {
        if b <= a || deep <= 0 { return; }
        let (mut from, mut to_) = ([0; 2], [0; 2]);
        (from[s.along], to_[s.along]) = (s.from + a, s.from + b);
        (from[1 - s.along], to_[1 - s.along]) = (s.at - broad / 2 + side.0, s.at - broad / 2 + side.1);
        to.push(Hangs { from, to: to_, deep, wood: None, tree: if wood { tree(id >> 5) } else { 0 }, area, way: s.along, ends, burnt, fresh: notch && deep < s.thick });
    };
    if !s.gone {
        if s.left >= WHOLE { return put(0, long, (0, broad), s.thick, [false; 2]); }
        let far = if burnt.is_some() { EATEN } else { HEWN };
        let (a, b) = ((s.cut - far).max(0), (s.cut + far).min(long));
        put(0, a, (0, broad), s.thick, [false, true]);
        put(a, b, (0, broad), ((s.thick as f32 * s.left).round() as i32).clamp(1, s.thick - 1), [false; 2]);
        put(b, long, (0, broad), s.thick, [true, false]);
        return;
    }
    for (end, room) in [(0, s.cut), (1, long - s.cut)] {
        // However short it was, there is a gap one sees.
        let n = whim(end * 20, STUB).min(room * 3 / 5);
        if n <= SLIVER { continue; }
        let mut out = |from: i32, to: i32, side, deep, ends: [bool; 2]| if end == 0 { put(from, to, side, deep, ends) } else { put(long - to, long - from, side, deep, [ends[1], ends[0]]) };
        out(0, n, (0, broad), s.thick, [false, true]);
        for k in 0..broad / SLIVER {
            let more = whim(end * 20 + 2 + k as u32 * 2, SPLINTER).min(room - n - 2);
            if more > SLIVER { out(n, n + more, (k * SLIVER, (k + 1) * SLIVER), whim(end * 20 + 3 + k as u32 * 2, (1, s.thick)), [false, true]); }
        }
    }
}
/// A grain of it where a pick has been at it.
pub(crate) fn hewn(g: &Laid) -> Laid {
    let mut to = *g;
    for (c, pale) in to.rgb.iter_mut().zip(PALE) { *c = (*c as f32 * (1. - SEEN) + pale * SEEN).round() as u8; }
    to
}
/// A grain of it, as black as fire has made it there: blackest where it was longest, and in scales towards the end.
pub(crate) fn charred(g: &Laid, burnt: Option<Burnt>, u: i32, v: i32) -> Laid {
    let Some(b) = burnt else { return *g };
    let past = ((u - b.about).abs() - b.far).max(0) as f32 / TILE as f32;
    let k = b.much as f32 / STEPS * (1. - past) * 1.25 - 0.5 * past * hash((u.div_euclid(2) as u32).wrapping_mul(131) ^ (v.div_euclid(2) as u32) << 20);
    let k = k.clamp(0., 0.94);
    let mut to = *g;
    for (c, coal) in to.rgb.iter_mut().zip(COAL) { *c = (*c as f32 * (1. - k) + coal * k).round() as u8; }
    to
}
/// What it is like inside, where it broke: long pale fibres, seen from their ends.
pub(crate) fn heart(u: i32, v: i32, tree: u32) -> Laid {
    let r = hash((u as u32).wrapping_mul(97) ^ (v as u32) << 9 ^ tree << 17);
    let g = Lies { of: Of::Oak, high: r * 2., tone: 1.5 + 2. * r };
    lay::seen(g, |_, _| g.high)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spar(gone: bool, left: f32, burnt: f32) -> Spar {
        // Off a real roof.
        let mut s = (0..60).find_map(|s| {
            let f = gem_core::map::Floor::generate(s, 1, Default::default());
            (0..f.rooms.len()).find_map(|r| Beams::of(&f, r).spars.into_iter().find(|s| s.of == Stuff::Wood && s.to - s.from > 4 * TILE))
        }).unwrap();
        (s.gone, s.left, s.burnt, s.cut) = (gone, left, burnt, 2 * TILE);
        s
    }
    fn of(s: &Spar) -> Vec<Hangs> { let mut all = vec![]; pieces(s, (crate::pages::ROOM, 0), |_| 1, &mut all); all }
    fn long(h: &Hangs) -> i32 { h.to[h.way] - h.from[h.way] }

    #[test]
    fn a_joist_is_whole_then_notched_then_two_ends_with_splinters() {
        let s = spar(false, 1., 0.);
        let whole = of(&s);
        assert!(whole.len() == 1 && long(&whole[0]) == s.to - s.from && whole[0].broad() == s.broad() && whole[0].ends == [false; 2]);
        // Hewn: nothing of its length is missing, and it is thinnest where it was hewn.
        let s = spar(false, 0.6, 0.);
        let hewn = of(&s);
        assert_eq!(hewn.iter().map(long).sum::<i32>(), s.to - s.from);
        let thin = hewn.iter().min_by_key(|h| h.deep).unwrap();
        assert!(thin.deep < s.thick && (thin.from[s.along]..thin.to[s.along]).contains(&(s.from + s.cut)));
        // Broken: it goes nowhere past where it broke, and nothing hangs that is not joined to a wall.
        let s = spar(true, 0.4, 0.);
        let ends = of(&s);
        assert!(ends.len() > 4 && ends.iter().all(|h| h.to[s.along] <= s.from + s.cut || h.from[s.along] >= s.from + s.cut));
        for h in &ends { assert!(h.from[s.along] == s.from || h.to[s.along] == s.to || ends.iter().any(|o| o.broad() > h.broad() && (o.to[s.along] == h.from[s.along] || o.from[s.along] == h.to[s.along])), "{h:?}"); }
        let seen = |s: Spar| { let mut b = Beams::default(); b.spars.push(s); look(&b) };
        assert!(seen(spar(false, 1., 0.)) != seen(spar(false, 0.6, 0.)) && seen(spar(false, 0.6, 0.)) != seen(spar(true, 0.6, 0.)));
    }
    #[test]
    fn what_burnt_is_black_where_the_fire_was_and_not_far_from_there() {
        let s = spar(false, 0.5, 0.5);
        let b = of(&s)[0].burnt;
        let sum = |u: i32| { let g = charred(&heart(3, 1, 1), b, s.from + u, 0); g.rgb.iter().map(|c| *c as i32).sum::<i32>() };
        assert!(sum(s.cut) < 120 && sum(s.cut + 3 * TILE) > 2 * sum(s.cut), "{} {}", sum(s.cut), sum(s.cut + 3 * TILE));
        assert!(of(&spar(false, 0.5, 0.))[0].burnt.is_none());
    }
}
