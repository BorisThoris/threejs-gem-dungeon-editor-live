//! Weapons that are put together: any heads on any haft. The plan has every head in its seat, one inside the other, and a knob for
//! every length of the haft. A weapon is the grains of it that its `Recipe` names; the rest is not there, as after a blow.
//!
//! No numbers are kept for a weapon. What it weighs, how far it reaches, how it is held and what it does to whoever it meets are
//! read off its grains, by `arms` here and by `takes` in the rules.
//!
//! The haft is cut at the butt. So a head has its seat in one place, however long the haft is.

use crate::same::Alike;
use crate::palette::{BRASS, STEEL, WOOD, mt};
use crate::sdf::{Model, Shape, ball, block, orb};
use crate::{NONE, Slot, Stuff, V, aim, pitch, v, yaw};

/// How long a haft can be, in tiles from its seat to the butt.
pub const LONG: [f32; 7] = [0.58, 0.68, 0.80, 0.95, 1.12, 1.32, 1.55];
/// How thick it is, from its middle.
const HAFT: f32 = 0.034;

/// What goes on over the end of the haft.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Top { Blade, Spike, Ball }
impl Top { pub const ALL: [Top; 3] = [Top::Blade, Top::Spike, Top::Ball]; }
/// What goes on at the side of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side { Bit, Block, Hook }
impl Side { pub const ALL: [Side; 3] = [Side::Bit, Side::Block, Side::Hook]; }

/// What a weapon is put together from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Recipe { pub haft: Stuff, /// Which of `LONG` it is; what is past the last is the last.
    pub long: usize, pub top: Option<(Top, Stuff)>, /// The side that strikes first, and the one behind it.
    pub front: Option<(Side, Stuff)>, pub back: Option<(Side, Stuff)>, /// The knob at the butt.
    pub pommel: Option<Stuff> }
impl Recipe {
    /// What is in that place of the plan, if anything is.
    pub fn holds(&self, s: &Slot) -> Option<Stuff> {
        let long = self.long.smaller(LONG.len() - 1);
        let side = |of: Option<(Side, Stuff)>, k: usize| of.filter(|o| o.0 as usize == k).map(|o| o.1);
        match piece(s.part) {
            0 => (s.at.2 <= LONG[long]).then_some(self.haft),
            k @ TOPS..FRONT => self.top.filter(|o| o.0 as usize == k - TOPS).map(|o| o.1),
            k @ FRONT..BACK => side(self.front, k - FRONT),
            k @ BACK..KNOBS => side(self.back, k - BACK),
            k => self.pommel.filter(|_| k - KNOBS == long),
        }
    }
}

/// The pieces of the plan, in the order `build` puts them: the haft, then these.
const TOPS: usize = 1;
const FRONT: usize = 4;
const BACK: usize = 7;
const KNOBS: usize = 10;
const PIECES: usize = KNOBS + LONG.len();
/// How many shapes each of them is made of, up to the knobs, which are one each.
const SHAPES: [u16; KNOBS] = [1, 3, 1, 1, 4, 1, 2, 4, 1, 2];
/// Which piece a part of the plan is of.
fn piece(part: u16) -> usize {
    let mut next = 0;
    for (k, n) in SHAPES.iter().enumerate() { next += n; if part < next { return k; } }
    KNOBS + (part - next) as usize
}

/// All of it, with the seat of the heads at nought, the end of the weapon up z and its front towards x.
pub(crate) fn build(m: &mut Model) {
    let butt = LONG[LONG.len() - 1];
    m.limb(mt(WOOD, 0.).up(0.8), v(0., 0., 0.), v(0., 0., -butt), HAFT, HAFT);
    m.put(STEEL.up(1.), block(0.058, 0.020, 0.38, 0.008), v(0., 0., 0.28));
    for d in [-1., 1.] { m.cut_turn(STEEL.up(1.), block(0.10, 0.10, 0.24, 0.), v(0.105 * d, 0., 0.64), pitch(-d * 0.24)); }
    m.put(STEEL.up(1.), Shape::Crystal(0.075, 0.30, 0.10, 4.), v(0., 0., 0.04));
    m.put(STEEL, orb(0.11), v(0., 0., 0.05));
    sides(m);
    m.within(V::default(), yaw(std::f32::consts::PI), sides);
    for long in LONG { m.put(BRASS, orb(0.052), v(0., 0., 0.01 - long)); }
}
/// The heads at one side, in the order of `Side`.
fn sides(m: &mut Model) {
    m.put(STEEL.up(0.6), block(0.14, 0.030, 0.15, 0.02), v(0.15, 0., -0.10));
    for z in [0.095, -0.295] { m.cut(STEEL, ball(0.15, 0.20, 0.12), v(0.09, 0., z)); }
    m.join(0., STEEL.up(1.4), block(0.025, 0.018, 0.18, 0.012), v(0.285, 0., -0.10));
    m.put(STEEL, block(0.18, 0.085, 0.078, 0.016), v(0.13, 0., -0.10));
    m.limb(STEEL.up(0.6), v(0.01, 0., -0.09), v(0.20, 0., -0.07), 0.036, 0.026)
        .join_limb(0.01, STEEL.up(1.), v(0.20, 0., -0.07), v(0.29, 0., -0.23), 0.026, 0.008);
}
/// On the floor, on its flat.
pub(crate) fn lies(m: &mut Model) { m.within(v(0.45, 0., 0.12), aim(v(1., 0., 0.), v(0., 1., 0.)), build); }

/// How many ties hold a piece to the haft.
const HOLDS: usize = 4;
/// Who is tied to whom. Each piece is tied together by itself, and then to the haft alone: a head must not hang on another that
/// the weapon may not have, nor a knob on wood that is cut off.
pub(crate) async fn tied(spots: &[V], slots: &[Slot], gap: f32) -> Vec<[u16; 6]> {
    let of: Vec<usize> = slots.iter().map(|s| piece(s.part)).collect();
    let mut near: Vec<[u16; 6]> = vec![[NONE; 6]; spots.len()];
    let all: Vec<Vec<usize>> = (0..PIECES).map(|k| (0..of.len()).filter(|&i| of[i] == k).collect()).collect();
    for mine in &all {
        let at: Vec<V> = mine.iter().map(|&i| spots[i]).collect();
        let own = crate::grain::neighbours(&at, &vec![0; at.len()], gap, &vec![1.; at.len()]).await;
        for (&i, own) in mine.iter().zip(own) { near[i] = own.map(|j| if j == NONE { NONE } else { mine[j as usize] as u16 }); }
    }
    let free = |near: &[u16; 6]| near.iter().position(|&j| j == NONE);
    // In turns, so that the first of them does not take every free grain of the haft.
    for _ in 0..HOLDS { for (k, mine) in all.iter().enumerate().skip(TOPS) {
        crate::slow::breath().await;
        let low = LONG[k.saturating_sub(KNOBS)];
        let mut best = (f32::MAX, 0, 0);
        for &i in mine {
            if free(&near[i]).is_none() || near[i].iter().any(|&j| j != NONE && of[j as usize] == 0) { continue; }
            for &j in &all[0] {
                if slots[j].at.2 > low || free(&near[j]).is_none() { continue; }
                let o = spots[i] - spots[j];
                if o.dot(o) < best.0 { best = (o.dot(o), i, j); }
            }
        }
        let (_, i, j) = best;
        if let (true, Some(a), Some(b)) = (i != j, free(&near[i]), free(&near[j])) { near[i][a] = j as u16; near[j][b] = i as u16; }
    } }
    near
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arms::{Force, Shape, force};
    use crate::{Act, Figure, Part, plan, pose};

    /// How far behind the fist a swing turns, in tiles.
    const WRIST: f32 = 0.35;
    const BARE: Recipe = Recipe { haft: Stuff::Wood, long: 3, top: None, front: None, back: None, pommel: None };
    /// Every weapon with a head of iron.
    fn every() -> Vec<Recipe> {
        let iron = |k: Side| (k, Stuff::Iron);
        let sides = || std::iter::once(None).chain(Side::ALL.map(iron).map(Some));
        let mut all = vec![];
        for top in std::iter::once(None).chain(Top::ALL.map(|k| Some((k, Stuff::Iron)))) { for front in sides() { for back in sides() {
            if top.is_none() && front.is_none() && back.is_none() { continue; }
            for pommel in [None, Some(Stuff::Iron)] { for long in 0..LONG.len() { all.push(Recipe { long, top, front, back, pommel, ..BARE }); } }
        } } }
        all
    }
    /// It in a fist that is a third of the way up the haft.
    fn shape(r: &Recipe) -> Shape {
        let (p, mut parts) = (plan(Figure::Wrought), vec![]);
        pose(Figure::Wrought, Act::Idle, 0., &mut parts);
        let Part { turn, .. } = parts[0];
        let grip = (parts[0].put(v(0., 0., LONG[r.long] * 0.65)), aim(turn.2 * -1., turn.0));
        Shape::of(p, &parts, |i| r.holds(&p.slots[i]), grip, WRIST).unwrap()
    }
    fn lands(r: &Recipe, thrust: bool) -> Force { let p = plan(Figure::Wrought); force(p, |i| r.holds(&p.slots[i]), thrust).unwrap() }

    #[test]
    fn every_piece_is_where_the_recipe_looks_for_it() {
        let p = plan(Figure::Wrought);
        assert_eq!(p.parts, SHAPES.iter().sum::<u16>() as usize + LONG.len());
        for k in 0..PIECES { let n = p.slots.iter().filter(|s| piece(s.part) == k).count(); assert!(n > 10, "piece {k} has {n} grains"); }
        // What is behind stands out the other way.
        let mut parts = vec![];
        pose(Figure::Wrought, Act::Idle, 0., &mut parts);
        for s in p.slots.iter().filter(|s| (FRONT..KNOBS).contains(&piece(s.part))) {
            let out = (parts[s.part as usize].put(s.at) - parts[0].at).dot(parts[0].turn.0);
            assert!(if piece(s.part) < BACK { out > -0.06 } else { out < 0.06 }, "{s:?} at {out}");
        }
    }

    #[test]
    fn any_heads_on_any_haft_hold_together() {
        let p = plan(Figure::Wrought);
        for r in every() {
            let mut left: Vec<bool> = p.slots.iter().map(|s| r.holds(s).is_some()).collect();
            let mut todo = vec![left.iter().position(|h| *h).unwrap()];
            left[todo[0]] = false;
            while let Some(i) = todo.pop() { for j in p.near[i] { if j != NONE && std::mem::take(&mut left[j as usize]) { todo.push(j as usize); } } }
            assert!(!left.contains(&true), "{r:?}: {} grains hang on nothing", left.iter().filter(|h| **h).count());
        }
    }

    #[test]
    fn a_longer_haft_reaches_further_and_is_harder_to_swing() {
        for r in every().into_iter().filter(|r| r.long > 0) {
            let (short, long) = (shape(&Recipe { long: r.long - 1, ..r }), shape(&r));
            assert!(long.long > short.long && long.swings > short.swings && long.haft, "{r:?}: {short:?} {long:?}");
        }
    }

    #[test]
    fn what_it_does_comes_from_its_heads() {
        let top = |k| Recipe { top: Some((k, Stuff::Iron)), ..BARE };
        let front = |k| Recipe { front: Some((k, Stuff::Iron)), ..BARE };
        for k in [Top::Blade, Top::Spike] { let f = lands(&top(k), true); assert!(f.point > 0.5, "{k:?} {f:?}"); }
        for r in [top(Top::Ball), front(Side::Block)] { let f = lands(&r, false); assert!(f.blunt > 0.5, "{r:?} {f:?}"); }
        let bit = lands(&front(Side::Bit), false);
        assert!(bit.edge > 0.5, "{bit:?}");
        for k in Top::ALL { assert!(!shape(&top(k)).hook, "{k:?}"); }
        assert!(shape(&front(Side::Hook)).hook && !shape(&front(Side::Block)).hook);
        // A stuff that weighs more weighs more at the end of it as well.
        let gold = Recipe { top: Some((Top::Ball, Stuff::Gold)), ..BARE };
        assert!(shape(&gold).swings > shape(&top(Top::Ball)).swings && lands(&gold, false).weight > lands(&top(Top::Ball), false).weight);
    }
}
