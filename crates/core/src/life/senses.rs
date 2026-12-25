//! What somebody can notice, and what they remember of it. Everything is noticed by a sense that could have noticed it: eyes
//! want light and a clear line, ears and feet want something that moves, a nose wants something that smells. What was
//! noticed is a `Mark`: a place and a time. Whoever goes after somebody goes to the mark, not to where they are.

use gem_matter::same::Same;
use crate::life::kinds::habit;
use crate::map::MobKind;
use crate::nav::clear;
use crate::sim::angle_gap;
use crate::state::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sense { Sight, /// Out of the corner of an eye: only that something moved.
    Edge, Ear, /// Through the ground.
    Foot, Nose, Warmth, Charge, Ether, Touch, /// Somebody else noticed it, and said so.
    Told }
crate::pack::pack_enum!(Sense { Sight, Edge, Ear, Foot, Nose, Warmth, Charge, Ether, Touch, Told });
/// How far each reaches, in tiles; 0 is a sense it has not got.
#[derive(Clone, Copy, Debug)]
pub struct Senses {
    /// How far it sees, how far round to either side in radians, and the share of that at which it sees what keeps still, and
    /// what stands in no light.
    pub sight: f32, pub wide: f32, pub still: f32, pub night: f32,
    /// What it hears of a noise, as a share of how far that carries. Then tiles again.
    pub ears: f32, pub feet: f32, pub nose: f32, pub warmth: f32, pub charge: f32, pub ether: f32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Of { You, Beast(MobKind), Noise, Cry(crate::life::herd::Word) }
crate::pack::pack_enum!(Of { You, Beast(k), Noise, Cry(w) });
/// Something was there, then.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark { pub x: f32, pub y: f32, pub at: f32, pub by: Sense, pub of: Of, /// Whose id, if it was somebody.
    pub id: u32, /// 0 to 1: how sure it is of the place.
    pub sure: f32 }
crate::pack::pack!(Mark { x, y, at, by, of, id, sure });
/// Whoever might be noticed, as they are to somebody who does not know them.
#[derive(Clone, Copy, Debug)]
pub struct Quarry { pub x: f32, pub y: f32, pub of: Of, pub id: u32, pub moving: bool, /// How heavily it treads, 0 to 1; how lit it is, 0 to 1; whether it is warm.
    pub heavy: f32, pub lit: f32, pub warm: bool }

impl World {
    pub fn as_quarry(&self) -> Quarry { let p = &self.player; Quarry { x: p.x, y: p.y, of: Of::You, id: 0, moving: p.moving, heavy: if p.sprinting { 1. } else { 0.5 }, lit: p.exposure, warm: true } }
    /// Whether it notices them now, by which sense and how surely.
    pub fn notices(&self, m: &Mob, q: &Quarry) -> Option<(Sense, f32)> {
        let s = habit(m.kind)?.senses;
        let (dx, dy) = (q.x - m.x, q.y - m.y);
        let d = dx.hypotenuse(dy);
        if d < 0.7 { return Some((Sense::Touch, 1.)); }
        let far = s.sight * if q.moving { 1. } else { s.still } * (s.night + (1. - s.night) * q.lit);
        if d < far && !m.blind() && clear(&self.floor, m.x, m.y, q.x, q.y, true) {
            let off = angle_gap(dy.arctangent2(dx), m.face);
            if off < s.wide { return Some((Sense::Sight, 1. - 0.5 * d / far)); }
            if q.moving && off < s.wide + 0.7 && d < far * 0.6 { return Some((Sense::Edge, 0.4)); }
        }
        if q.moving && d < s.feet * q.heavy && m.h < 0.4 { return Some((Sense::Foot, 0.8)); }
        if q.warm && d < s.warmth && clear(&self.floor, m.x, m.y, q.x, q.y, false) { return Some((Sense::Warmth, 0.6)); }
        None
    }
}
