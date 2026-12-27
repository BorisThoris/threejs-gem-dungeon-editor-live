//! What one sees of a joist, a beam or a rib that is not as it was built (`gem_core::beams`): hewn, it has a notch where it is thinnest, burnt
//! it is black about there, and of one that broke the ends still stick out of the walls, with splinters on them. Each of these is a length
//! that hangs under the roof like any other, and `pages` paints it.

use crate::pages::{Area, Burnt, Hangs};
use gem_core::beams::{Beams, Spar};
use gem_core::paving::TILE;
use gem_matter::Stuff;
use gem_matter::lay::Laid;
use std::collections::BTreeMap;

/// Steps in which one sees that there is less of it, and that fire was at it.
const STEPS: f32 = 15.;
/// From here on, of what it had, somebody would call it whole.
const WHOLE: f32 = 0.95;
/// How far to both sides of its thinnest place a pick hews it, and how far fire eats it, in grains.
const HEWN: i32 = 6;
const EATEN: i32 = 12;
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
        let key = crate::pages::page_key(a, is);
        if !s.gone { return key; }
        // A missing wall takes the end that was fastened to it, even after the initial break.
        let support = s.free[0] as u32 | (s.free[1] as u32) << 1 | (s.heat as u32) << 2;
        crate::pages::page_key(crate::pages::page_key(key, support), s.left.to_bits())
    })
}
/// The lengths one sees of it.
pub(crate) fn pieces(s: &Spar, area: Area, tree: impl Fn(u32) -> u32, recorded_cut: bool, to: &mut Vec<Hangs>) {
    let wood = s.of == Stuff::Wood;
    // The wedges of a rib stand together or not at all.
    if s.gone && !wood { return; }
    let (broad, long) = (s.broad(), s.to - s.from);
    // The low bits of the original paving bed's id are its starting x.
    let stock = if s.along == 0 { s.from } else { s.at - broad / 2 } as u32;
    let burnt = (s.burnt > 0.).then(|| Burnt { much: steps(s.burnt * 2.5), about: s.from + s.cut, far: EATEN });
    let notch = !s.gone && s.burnt <= 0.;
    let mut put = |a: i32, b: i32, side: (i32, i32), deep: i32, ends: [bool; 2]| {
        if b <= a || deep <= 0 { return; }
        let (mut from, mut to_) = ([0; 2], [0; 2]);
        (from[s.along], to_[s.along]) = (s.from + a, s.from + b);
        (from[1 - s.along], to_[1 - s.along]) = (s.at - broad / 2 + side.0, s.at - broad / 2 + side.1);
        to.push(Hangs { from, to: to_, deep, wood: None, tree: if wood { tree(stock) } else { 0 }, area, way: s.along, ends, burnt, fresh: notch && deep < s.thick });
    };
    if !s.gone {
        // The clipped tile mesh supplies the scar whenever the floor has recorded it.
        if recorded_cut || s.left >= WHOLE { return put(0, long, (0, broad), s.thick, [false; 2]); }
        let far = if burnt.is_some() { EATEN } else { HEWN };
        let (a, b) = ((s.cut - far).max(0), (s.cut + far).min(long));
        put(0, a, (0, broad), s.thick, [false, true]);
        put(a, b, (0, broad), ((s.thick as f32 * s.left).round() as i32).clamp(1, s.thick - 1), [false; 2]);
        put(b, long, (0, broad), s.thick, [true, false]);
        return;
    }
    for end in 0..2 {
        let Some(split) = s.split(end) else { continue };
        let mut out = |from: i32, to: i32, side, deep| if end == 0 { put(from, to, side, deep, [false, true]) } else { put(long - to, long - from, side, deep, [true, false]) };
        out(0, split.stub, (0, broad), s.thick);
        for (u, more, deep) in split.fibres() { out(split.stub, split.stub + more, (u, u + 2), deep); }
    }
}

/// A saved cut must overlap actual grains of this spar before replacing its old visual notch.
pub(crate) fn recorded_cut(s: &Spar, width: i32, cuts: &BTreeMap<usize, &[[i32; 3]]>) -> bool {
    if s.gone || cuts.is_empty() { return false; }
    let (mut from, mut to) = ([s.at - s.broad() / 2; 2], [s.at - s.broad() / 2 + s.broad(); 2]);
    (from[s.along], to[s.along]) = (s.from, s.to);
    let tiles = |k: usize| from[k].div_euclid(TILE).max(0)..=(to[k] - 1).div_euclid(TILE);
    let depth = (1 << s.thick.min(6)) - 1;
    tiles(1).any(|y| tiles(0).take_while(|&x| x < width).any(|x| {
        cuts.get(&((y * width + x) as usize)).is_some_and(|cuts| cuts.iter().any(|&[u, v, mask]| {
            mask & depth != 0 && (from[0]..to[0]).contains(&u) && (from[1]..to[1]).contains(&v)
        }))
    }))
}
/// A grain of it where a pick has been at it.
pub(crate) fn hewn(g: &Laid) -> Laid {
    let mut to = *g;
    for (c, pale) in to.rgb.iter_mut().zip(PALE) { *c = (*c as f32 * (1. - SEEN) + pale * SEEN).round() as u8; }
    to
}
/// A grain of it, as black as fire has made it there: blackest where it was longest, and fading with distance from the burn.
pub(crate) fn charred(g: &Laid, burnt: Option<Burnt>, u: i32) -> Laid {
    let Some(b) = burnt else { return *g };
    let past = ((u - b.about).abs() - b.far).max(0) as f32 / TILE as f32;
    let k = b.much as f32 / STEPS * (1. - past) * 1.25;
    let k = k.clamp(0., 0.94);
    let mut to = *g;
    for (c, coal) in to.rgb.iter_mut().zip(COAL) { *c = (*c as f32 * (1. - k) + coal * k).round() as u8; }
    to
}
/// Follow the same fibres that reach this end from the side and underside of the timber.
pub(crate) fn heart(side: &Laid, under: &Laid) -> Laid {
    let mut g = hewn(under);
    let edge = hewn(side);
    for (c, e) in g.rgb.iter_mut().zip(edge.rgb) { *c = ((*c as u16 + e as u16) / 2) as u8; }
    g.normal = [0., 0., 1.];
    g.out = 0.;
    g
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
    fn of(s: &Spar) -> Vec<Hangs> { let mut all = vec![]; pieces(s, (crate::pages::ROOM, 0), |_| 1, false, &mut all); all }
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
        // A saved grain cut owns the shape; the surrounding proxy keeps the original depth.
        let mut at = [s.at; 2];
        at[s.along] = s.from + s.cut;
        let [x, y] = at.map(|p| p.div_euclid(TILE));
        let width = x + 1;
        let grain = [[at[0], at[1], 1]];
        let cuts = BTreeMap::from([((y * width + x) as usize, grain.as_slice())]);
        assert!(recorded_cut(&s, width, &cuts));
        let mut original = vec![];
        pieces(&s, (crate::pages::ROOM, 0), |_| 1, true, &mut original);
        assert_eq!(original.len(), 1);
        assert_eq!(original[0].deep, s.thick);
        // Broken: it goes nowhere past where it broke, and nothing hangs that is not joined to a wall.
        let s = spar(true, 0.4, 0.);
        let ends = of(&s);
        assert!(ends.len() > 4 && ends.iter().all(|h| h.to[s.along] <= s.from + s.cut || h.from[s.along] >= s.from + s.cut));
        for h in &ends { assert!(h.from[s.along] == s.from || h.to[s.along] == s.to || ends.iter().any(|o| o.broad() > h.broad() && (o.to[s.along] == h.from[s.along] || o.from[s.along] == h.to[s.along])), "{h:?}"); }
        let seen = |s: Spar| { let mut b = Beams::default(); b.spars.push(s); look(&b) };
        assert!(seen(spar(false, 1., 0.)) != seen(spar(false, 0.6, 0.)) && seen(spar(false, 0.6, 0.)) != seen(spar(true, 0.6, 0.)));
    }
    #[test]
    fn breaking_the_bearing_wall_removes_just_its_own_end() {
        let mut s = spar(true, 0.4, 0.);
        let key = |s: &Spar| { let mut b = Beams::default(); b.spars.push(s.clone()); look(&b) };
        let held = key(&s);
        let all = of(&s);
        s.free[0] = true;
        assert_ne!(held, key(&s));
        let one = of(&s);
        assert!(one.len() < all.len() && !one.is_empty());
        assert!(one.iter().all(|h| h.from[s.along] >= s.from + s.cut));
        s.free[1] = true;
        assert!(of(&s).is_empty());
    }
    #[test]
    fn what_burnt_is_black_where_the_fire_was_and_not_far_from_there() {
        let s = spar(false, 0.5, 0.5);
        let b = of(&s)[0].burnt;
        let grain = crate::pages::log(s.broad(), s.thick, 0);
        let sum = |u: i32| { let g = charred(&heart(&grain[3], &grain[1]), b, s.from + u); g.rgb.iter().map(|c| *c as i32).sum::<i32>() };
        assert!(sum(s.cut) < 120 && sum(s.cut + 3 * TILE) > 2 * sum(s.cut), "{} {}", sum(s.cut), sum(s.cut + 3 * TILE));
        assert!(of(&spar(false, 0.5, 0.))[0].burnt.is_none());
    }
}
