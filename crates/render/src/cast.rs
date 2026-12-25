//! Who throws a shadow. The card has room for eight, and they go to the bodies whose shadows can be seen best: near the eye,
//! near a light that is not their own, and large. Each is as tall and as wide as what is left of it, and one in the air has light under it.

use crate::camera::V3;
use crate::places::{Places, Want};
use crate::scene::Glow;
use gem_core::ether::Body;
use gem_core::shine::{Rest, Stood};
use gem_matter::{Figure, Part};

/// How far off a shadow still matters.
pub const FAR: f32 = 13.;
/// What stands lower than this over the ground throws none worth having.
const LOW: f32 = 0.3;

/// A fight is read by the shadows of who fights: beside rubble, theirs is worth so much more. Of heaps of ten pieces
/// as big as a drum of a pillar, one in five took a creature's place without it, and one in a hundred does with it.
const ALIVE: f32 = 1.6;

/// A body near the eye, as it stands this frame; the ground under it, and whether it throws a shadow.
#[derive(Clone, Copy)]
pub struct Seen { pub id: u32, pub ground: f32, pub casts: bool, pub is: Stood }
struct Kept { id: u32, f: Figure, rev: u32, used: bool, rest: Rest }
/// The bodies near the eye this frame. What is left of each is counted again only when it has changed.
#[derive(Default)]
pub struct Near { pub seen: Vec<Seen>, kept: Vec<Kept>, room: Vec<(f32, u32)> }
impl Near {
    pub fn forget(&mut self) { self.kept.clear(); self.seen.clear(); }
    pub fn begin(&mut self) { self.seen.clear(); self.kept.retain(|k| k.used); for k in &mut self.kept { k.used = false; } }
    /// One whose parts are there, `ground` lower than they are to be drawn.
    pub fn note(&mut self, id: u32, f: Figure, body: &Body, parts: &[Part], ground: f32, casts: bool) {
        let rest = if body.skin.is_empty() { Rest::whole(f) } else {
            let i = self.kept.iter().position(|k| k.id == id && k.f == f).unwrap_or_else(|| { self.kept.push(Kept { id, f, rev: body.rev.wrapping_add(1), used: true, rest: Rest::default() }); self.kept.len() - 1 });
            let k = &mut self.kept[i];
            if k.rev != body.rev { (k.rev, k.rest) = (body.rev, Rest::of(f, body)); }
            k.used = true;
            &self.kept[i].rest
        };
        let mut is = rest.stood(parts, &mut self.room);
        if is.n == 0 { return; }
        for h in [&mut is.mid.2, &mut is.low, &mut is.top, &mut is.from.2] { *h += ground; }
        self.seen.push(Seen { id, ground, casts, is });
    }
}

/// A shadow's body: where, how wide, and from which height to which.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade { x: f32, y: f32, r: f32, low: f32, top: f32 }

/// How much the shadow of one is worth having.
fn worth(s: &Seen, glows: &[Glow], eye: V3) -> f32 {
    let b = &s.is;
    let far = (b.mid.0 - eye[0]).hypot(b.mid.1 - eye[1]);
    // What is mostly light throws none.
    if !s.casts || far > FAR || b.top - s.ground < LOW || b.shine.glow > 0.3 * b.n as f32 { return 0.; }
    let lit: f32 = glows.iter().map(|g| {
        let (d, r) = ((b.mid.0 - g.at[0]).hypot(b.mid.1 - g.at[1]), g.at[3]);
        // The shader leaves a light alone that a body carries.
        if d > r || d < b.r + 0.4 { return 0.; }
        let k = d * d / (r * r);
        // Behind a body lit from the hand there is little of its shadow to be seen.
        (0.26 * g.color[0] + 0.68 * g.color[1] + 0.06 * g.color[2]) * (1. - k) * (1. - k) / (1. + 2.5 * k) * if g.color[3] < 0. { 0.4 } else { 1. }
    }).sum();
    let alive = if s.id < crate::scene::LEAVES { ALIVE } else { 1. };
    alive * lit * b.r * (b.top - s.ground).min(2.5) / (1. + (far / 5.).powi(2))
}

#[derive(Default)]
pub struct Casts { places: Places<Shade, 7>, wants: Vec<Want<Shade>> }
impl Casts {
    pub fn forget(&mut self) { self.places.forget(); }
    /// Fills in all but the first place, which is the player's: x, y, radius, top; and by twos, the bottom and how dark.
    pub fn pick(&mut self, near: &[Seen], glows: &[Glow], eye: V3, dt: f32, movers: &mut [[f32; 4]; 8], under: &mut [[f32; 4]; 4]) {
        self.wants.clear();
        self.wants.extend(near.iter().map(|s| {
            let b = &s.is;
            // Feet leave no gap.
            let low = if b.low - s.ground < LOW { s.ground - 1. } else { b.low };
            Want { key: s.id as u64, worth: worth(s, glows, eye), what: Shade { x: b.mid.0, y: b.mid.1, r: b.r, low, top: b.top } }
        }));
        let k = (dt * 12.).min(1.);
        self.places.settle(&mut self.wants, dt, |a, b| { (a.x, a.y, a.low) = (b.x, b.y, b.low); a.r += (b.r - a.r) * k; a.top += (b.top - a.top) * k; });
        for (i, h) in self.places.held.iter().enumerate() {
            let (i, s) = (i + 1, h.what);
            movers[i] = [s.x, s.y, s.r.max(0.02), s.top];
            (under[i / 2][i % 2 * 2], under[i / 2][i % 2 * 2 + 1]) = (s.low, h.k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::LOST;
    use gem_matter::V;
    use std::f32::consts::TAU;

    fn one(id: u32, x: f32, y: f32, top: f32) -> Seen { Seen { id, ground: 0., casts: true, is: Stood { n: 900, mid: V(x, y, top * 0.5), r: 0.25, top, ..Default::default() } } }
    fn lamp(x: f32, y: f32) -> Glow { Glow { at: [x, y, 1., 6.], color: [5., 2.5, 0.8, 0.2], cover: [0.; 4], ends: 12., gain: 1. } }
    fn shadows(all: &[Seen], glows: &[Glow]) -> Vec<[f32; 4]> {
        let (mut c, mut movers, mut under) = (Casts::default(), [[0.; 4]; 8], [[0.; 4]; 4]);
        for _ in 0..3 { movers = [[0.; 4]; 8]; c.pick(all, glows, [0., 0., 1.4], 1. / 60., &mut movers, &mut under); }
        // The shader stops at the first that is empty.
        let n = 1 + movers[1..].iter().take_while(|m| m[2] > 0.).count();
        assert!(movers[n..].iter().all(|m| m[2] == 0.));
        for i in 1..n { assert!(under[i / 2][i % 2 * 2 + 1] == 1. && under[i / 2][i % 2 * 2] < movers[i][3]); }
        movers[1..n].to_vec()
    }

    #[test]
    fn those_that_matter_most_whatever_the_order() {
        let glows = [lamp(3., 0.)];
        // Twenty in a row away from the eye, and one that is lying down beside the light.
        let mut all: Vec<Seen> = (0..20).map(|k| one(k, 1. + 0.6 * k as f32, 1.2, 1.6)).chain([one(99, 3., 1., 0.2)]).collect();
        let sorted = |mut v: Vec<[f32; 4]>| { v.sort_by(|a, b| a[0].total_cmp(&b[0])); v };
        let first = sorted(shadows(&all, &glows));
        assert_eq!(first.len(), 7);
        assert!(first.iter().all(|m| m[0] < 8. && m[3] > 1.), "{first:?}");
        all.reverse();
        assert_eq!(first, sorted(shadows(&all, &glows)));
        all.rotate_left(8);
        assert_eq!(first, sorted(shadows(&all, &glows)));
        assert!(shadows(&all, &[]).is_empty(), "without a light there is no shadow");
        assert!(shadows(&[one(1, 3., 0.1, 1.6)], &glows).is_empty(), "nor of what carries the only one");
    }

    /// A pillar throws a shadow while it goes over and when it lies there, and its splinters none.
    #[test]
    fn pieces_go_by_the_same_rule_as_bodies() {
        let mut w = gem_core::World::lab(5);
        w.mobs.clear();
        w.lab_pillar(9.5, 5.5);
        let glows = [lamp(7.5, 6.)];
        let (mut near, mut most, mut ends) = (Near::default(), 0, 0);
        w.lab_bomb(9.5, 6.1);
        for _ in 0..60 * 8 {
            w.step(&gem_core::Input::default());
            near.begin();
            for l in &w.lost { near.note(l.id, l.figure, &l.body, &l.parts, 0., true); }
            let eye = [9.5, 9., 1.4];
            for s in &near.seen { assert!(s.is.r.is_finite() && s.is.top >= s.is.low, "{:?}", s.is); }
            ends = near.seen.iter().filter(|s| worth(s, &glows, eye) > 0.).count();
            most = most.max(ends);
            for s in &near.seen { if s.is.top < LOW { assert_eq!(worth(s, &glows, eye), 0.); } }
        }
        println!("{} pieces, at most {most} with a shadow, {ends} at the end", w.lost.len());
        assert!(most > 0);
    }

    #[test]
    fn a_creature_keeps_its_shadow_beside_a_heap_of_rubble() {
        let glows = [lamp(4., 2.)];
        // Ten large pieces round it, five of them nearer to the eye.
        let mut all: Vec<Seen> = (0..10).map(|k| { let a = k as f32 * TAU / 10.; let mut p = one(LOST | k, 4. + 0.8 * a.cos(), 0.8 * a.sin(), 1.1); p.is.r = 0.5; p }).collect();
        let who = one(7, 4., 0., 1.6);
        let more = all.iter().filter(|p| worth(p, &glows, [0., 0., 1.4]) > worth(&who, &glows, [0., 0., 1.4]) / ALIVE).count();
        assert!(more >= 7, "{more}: they would take its place, or this shows nothing");
        all.push(who);
        let has = shadows(&all, &glows);
        assert!(has.len() == 7 && has.iter().any(|m| m[0] == 4. && m[1] == 0.), "{has:?}");
    }
}
