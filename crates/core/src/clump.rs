//! What runs is no stiff body. One that is made of what it drinks is lumps, and each of them has a place and a speed of its own: it is drawn
//! to where the figure has it, walls and posts push it aside, and what runs in it says how quickly it follows. So it goes round a
//! post in pieces and is one again behind it. `Mob::wants_pose` lays the lumps into the pose, so blows, grains and picture see one body.
//!
//! Asleep, at rest in the open or far from everybody there are none, and it is the plain figure.

use std::sync::OnceLock;
use gem_matter::bank::runs;
use gem_matter::same::{Alike, Same};
use gem_matter::{Act, Figure, Part, V, anatomy, plan, pose};
use crate::map::{Floor, OPAQUE, SOLID};
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, clump::*};
use crate::wall_pose::Room;

/// One of them: how far it is from its place in the figure, now and a step ago, in tiles along the floor, and how fast it goes.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Lump { pub at: V, pub was: V, pub v: V }
crate::pack::pack!(Lump { at, was, v });
/// All of them, in the order of the parts they are, and where the body stood when they were last moved.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Clump { pub lumps: Vec<Lump>, pub root: (f32, f32) }
crate::pack::pack!(Clump { lumps, root });

impl Clump {
    pub(crate) fn sane(&self) -> bool {
        let near = |q: V| q.0.abs().larger(q.1.abs()).larger(q.2.abs()) < crate::whole::HIGH;
        self.lumps.len() <= MOST && near(V(self.root.0, self.root.1, 0.)) && self.lumps.iter().all(|l| near(l.at) && near(l.was) && near(l.v))
    }
    fn holds(&mut self, root: (f32, f32)) {
        self.root = root;
        for l in &mut self.lumps { (l.was, l.v) = (l.at, V::default()); }
    }
}

/// A part that is a lump: its middle and how wide it is as the part has them, and how far to the front it is, -1 to 1.
struct Seat { part: usize, mid: V, wide: f32, front: f32 }
/// The lumps of a figure, which of them each part goes with, and how far the outermost reaches.
struct Seats { all: Vec<Seat>, of: Vec<u8>, far: f32 }

fn seats(f: Figure) -> &'static Seats {
    static ALL: [OnceLock<Seats>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let (p, mut stands) = (plan(f), vec![]);
        pose(f, Act::Idle, 0., &mut stands);
        let mut boxes = vec![(0usize, V(f32::MAX, f32::MAX, f32::MAX), V(f32::MIN, f32::MIN, f32::MIN)); p.parts];
        for s in p.slots.iter().filter(|s| runs(s.stuff) > 0.) {
            let (n, lo, hi) = &mut boxes[s.part as usize];
            *n += 1;
            *lo = V(lo.0.smaller(s.at.0), lo.1.smaller(s.at.1), lo.2.smaller(s.at.2));
            *hi = V(hi.0.larger(s.at.0), hi.1.larger(s.at.1), hi.2.larger(s.at.2));
        }
        let mut all: Vec<Seat> = boxes.iter().enumerate().filter(|(_, b)| b.0 as f32 > p.slots.len() as f32 * LEAST).take(MOST)
            .map(|(part, (_, lo, hi))| Seat { part, mid: (*lo + *hi) * 0.5, wide: (hi.0 - lo.0 + hi.1 - lo.1) * 0.25, front: 0. }).collect();
        let at: Vec<V> = all.iter().map(|s| stands[s.part].put(s.mid)).collect();
        let far = at.iter().map(|q| q.0.hypotenuse(q.1)).fold(0.01, Alike::larger);
        for (s, q) in all.iter_mut().zip(&at) { s.front = q.0 / far; }
        // What is too small to go its own way, or is only stuck in it, goes with the nearest.
        let of = (0..p.parts).map(|k| all.iter().position(|s| s.part == k).or_else(|| {
            (0..at.len()).min_by(|a, b| (at[*a] - stands[k].at).len().against(&(at[*b] - stands[k].at).len()))
        }).unwrap_or(0) as u8).collect();
        let far = all.iter().zip(&at).map(|(s, q)| q.0.hypotenuse(q.1) + s.wide).fold(0., Alike::larger);
        Seats { all, of, far }
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(15, make), None => ALL[f as usize].get_or_init(make) }
}

/// Whether anything but open floor is so near.
fn walled(f: &Floor, (x, y): (f32, f32), r: f32) -> bool {
    let tiles = |a: f32| (a - r).floor() as i32..=(a + r).floor() as i32;
    tiles(y).any(|y| tiles(x).any(|x| {
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return true; }
        let i = (y * f.w + x) as usize;
        !f.tiles[i].open() || f.flags[i] & (SOLID | OPAQUE) != 0 || f.door_at[i] >= 0 || f.walls.kept(i).is_some()
    }))
}
/// No further than it stretches.
fn reined(q: V) -> V { q * (STRETCH / q.len().larger(STRETCH)) }

impl Mob {
    /// Moves its parts to where the lumps are that they go with, `ahead` of a step from the last places to these.
    pub(crate) fn lays_lumps(&self, ahead: f32, out: &mut [Part]) {
        let Some(c) = &self.clump else { return };
        let s = seats(self.figure());
        if c.lumps.len() != s.all.len() || c.lumps.is_empty() { return; }
        for (p, k) in out.iter_mut().zip(&s.of) { let l = &c.lumps[*k as usize]; p.at = p.at + l.was.lerp(l.at, ahead); }
    }
}

impl World {
    /// The lumps of whoever has any, after it has moved itself.
    pub(crate) fn clump_step(&self, mobs: &mut [Mob]) {
        let (mut parts, mut spare) = (vec![], [vec![], vec![]]);
        for m in mobs.iter_mut().filter(|m| anatomy(m.figure()).drinks) {
            let root = (m.x, m.y);
            if m.gone || m.mode == Mode::Sleep || !self.everybody().any(|(_, p)| (p.x - m.x).hypotenuse(p.y - m.y) < SEEN) { m.clump = None; continue; }
            // Frozen or dead it stays in the shape it had.
            if m.stiff() || m.mode == Mode::Dead { if let Some(c) = &mut m.clump { c.holds(root); } continue; }
            let s = seats(m.figure());
            if s.all.is_empty() { m.clump = None; continue; }
            let had = m.clump.take().filter(|c| c.lumps.len() == s.all.len());
            let from = had.as_ref().map_or((m.px, m.py), |c| c.root);
            let went = V(root.0 - from.0, root.1 - from.1, 0.);
            // It was put there, and did not go.
            let went = if went.len() > JUMP { V::default() } else { went };
            let still = went.len() < REST;
            if had.is_none() && still { continue; }
            let mut c = had.unwrap_or_else(|| Box::new(Clump { lumps: vec![Lump::default(); s.all.len()], root }));
            c.root = root;
            let (pace, going) = (m.sap().map_or(SLOW, |s| (runs(s) * PACE).clamp(SLOW, QUICK)), went * (1. / DT));
            for (l, s) in c.lumps.iter_mut().zip(&s.all) {
                // The front goes first and draws the rest after it.
                let k = pace * (1. + LEADS * s.front);
                l.was = l.at;
                l.v = l.v + ((going - l.v) * (2. * k) - l.at * (k * k)) * DT;
                l.at = reined(l.at + l.v * DT - went);
            }
            m.clump = Some(c);
            let mut pushed = false;
            if walled(&self.floor, root, s.far + STRETCH) {
                m.wants_pose(1., &mut parts, &mut spare);
                let z = V(0., 0., m.pose_root(&self.floor, 1.).2);
                let room = Room::around_world(self, V(m.x, m.y, m.h) + z, s.far + STRETCH);
                let c = m.clump.as_mut().expect("just put there");
                for (l, s) in c.lumps.iter_mut().zip(&s.all) {
                    let p = parts[s.part];
                    let (from, wide) = (p.put(s.mid) + z, s.wide * (p.turn.0.len() + p.turn.1.len()) * 0.5);
                    let mut at = from;
                    for _ in 0..ROUNDS {
                        let Some(by) = room.contact(at, wide, V(m.x, m.y, at.2)) else { break };
                        if by.0.hypotenuse(by.1) < REST { break; }
                        at = at + V(by.0, by.1, 0.);
                    }
                    if at == from { continue; }
                    pushed = true;
                    l.at = reined(l.at + at - from);
                    l.v = (l.at - l.was + went) * (1. / DT);
                }
            }
            if still && !pushed && m.clump.as_ref().is_some_and(|c| c.lumps.iter().all(|l| l.at.len() < REST && l.v.len() < STILL)) { m.clump = None; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MobKind;
    use gem_matter::Stuff;

    /// How far behind the last of it is at most, when it sets off across an open floor full of that.
    fn behind(of: Stuff) -> f32 {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_beast(MobKind::Slime, 9.5, 6.);
        (w.player.x, w.player.y) = (3.5, 11.);
        let mut mobs = std::mem::take(&mut w.mobs);
        mobs[0].wits.sap = Some(of);
        let mut most = 0f32;
        for _ in 0..30 {
            let m = &mut mobs[0];
            (m.px, m.py) = (m.x, m.y);
            m.x += 2. * DT;
            w.clump_step(&mut mobs);
            let lumps = &mobs[0].clump.as_ref().expect("it is on its way").lumps;
            most = lumps.iter().map(|l| -l.at.0).fold(most, Alike::larger);
        }
        most
    }
    #[test]
    fn thick_stuff_follows_slower() {
        let (water, bile, tallow) = (behind(Stuff::Water), behind(Stuff::Bile), behind(Stuff::Tallow));
        assert!(water > 0.02 && water < bile && bile < tallow && tallow <= STRETCH + 1e-4, "water {water}, bile {bile}, tallow {tallow}");
    }
    #[test]
    fn at_rest_or_with_nobody_near_there_are_no_lumps() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_beast(MobKind::Slime, 9.5, 6.);
        (w.player.x, w.player.y) = (3.5, 11.);
        let mut mobs = std::mem::take(&mut w.mobs);
        w.clump_step(&mut mobs);
        assert!(mobs[0].clump.is_none(), "it has not stirred");
        let stirs = |w: &World, mobs: &mut [Mob]| { let m = &mut mobs[0]; (m.px, m.py) = (m.x, m.y); m.x += 0.04; w.clump_step(mobs); };
        stirs(&w, &mut mobs);
        assert!(mobs[0].clump.is_some());
        for _ in 0..180 { let m = &mut mobs[0]; (m.px, m.py) = (m.x, m.y); w.clump_step(&mut mobs); }
        assert!(mobs[0].clump.is_none(), "it has come to rest: {:?}", mobs[0].clump);
        stirs(&w, &mut mobs);
        w.player.x = mobs[0].x + SEEN + 1.;
        w.clump_step(&mut mobs);
        assert!(mobs[0].clump.is_none(), "nobody sees it");
    }
}
