//! The moment in which a weapon meets something, or something meets it: what goes over from one to the other, for how long, and what the
//! edge does after that. It is asked of the two stuffs and of what stands behind them, never of who it is.

use super::measure::*;
use crate::same::Alike;
use crate::sdf::V;
use crate::Stuff;

/// What the edge has met, as the rules tell it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Met {
    /// How far along the edge that is, from its foot to its end, 0 to 1.
    pub along: f32,
    /// What was met, and what the edge is of.
    pub on: Stuff, pub by: Stuff,
    /// Whether the blow ends there. Else it goes through.
    pub ends: bool,
    /// Whether what was struck can give way, as somebody on their feet does and a wall does not.
    pub gives: bool,
}

/// One meeting of a weapon with something, worked out once, at the moment they touch.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Contact {
    /// Where, in the space the arms are in, and which way the edge goes there, of length 1.
    pub at: V, pub way: V,
    /// What goes over to the struck in all, in newton seconds, and for how many seconds.
    pub push: f32, pub drags: f32,
    pub on: Stuff, pub by: Stuff,
}

/// How one stuff takes an edge of another.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Takes {
    /// The share of its speed that the edge has left, the share it is thrown back with, for how long it is slowed down, and for how long after
    /// that it is held.
    pub keeps: f32, pub springs: f32, pub drags: f32, pub holds: f32,
}
pub(super) fn takes(m: &Met) -> Takes {
    let (on, by) = (m.on.ring(), m.by.ring());
    // What is hard stops it at once, what is soft lets it in, and what catches keeps hold of it there.
    let soft = 1. - on.hard;
    let drags = DRAGS.0 + (DRAGS.1 - DRAGS.0) * soft;
    if !m.ends { return Takes { keeps: (1. - on.hard - CATCHES * on.stick * soft).larger(PASSES), springs: 0., drags, holds: 0. }; }
    // Two hard things throw each other back, unless one of them can give way instead.
    let springs = SPRINGS * on.hard * on.hard * by.hard * if m.gives { YIELDS } else { 1. };
    Takes { keeps: 0., springs, drags, holds: HOLDS_ON * on.stick * soft }
}

/// What is under way since then.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Drag {
    /// Where on the weapon, from the middle of its grip, and which way that went.
    pub on: V, pub way: V,
    /// How fast it was, how it is taken, and how long ago that began.
    pub fast: f32, pub takes: Takes, pub since: f32,
}
impl Drag {
    /// How fast the place may go along `way` at the end of this step, whether it is held to that both ways, and whether it is free after that.
    pub fn lets(&self, dt: f32) -> (f32, bool, bool) {
        let (t, then) = (&self.takes, self.since + dt);
        if then < t.drags { return (self.fast * (1. - (1. - t.keeps) * then / t.drags), false, false); }
        if t.keeps > 0. { return (self.fast * t.keeps, false, true); }
        if then < t.drags + t.holds { return (0., true, false); }
        (-(t.springs * self.fast).smaller(REBOUNDS), t.holds > 0., true)
    }
}

/// A blade that has been struck shivers: how far its end is off to its flat side, in metres, and how fast that goes.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Shiver { pub off: f32, pub speed: f32 }
impl Shiver {
    /// How often it swings in a second, for what the blade is of and how long it is, in radians.
    fn pace(by: Stuff, long: f32) -> f32 { let l = SHIVERS.1 / long.larger(0.2); SHIVERS.0 * by.ring().pitch / Stuff::Iron.ring().pitch * l * l }
    /// Struck with `push` newton seconds within so many seconds. A blow that lasts longer than a swing of it bends it and lets it back.
    pub fn struck(&mut self, push: f32, lasts: f32, mass: f32, by: Stuff, long: f32) {
        let slow = Self::pace(by, long) * lasts;
        self.speed += push / mass.larger(0.1) * SHAKES * by.ring().hard / (1. + slow * slow);
    }
    pub fn step(&mut self, by: Stuff, long: f32, dt: f32) {
        let w = Self::pace(by, long);
        // The hand on it takes the swing out of it long before it would stop by itself.
        let dies = w / (std::f32::consts::PI * by.ring().own.smaller(IN_HAND));
        self.speed = (self.speed - self.off * w * w * dt) / (1. + 2. * dies * dt);
        self.off += self.speed * dt;
        if self.off.abs() < 1e-5 && self.speed.abs() < 1e-3 { *self = Shiver::default(); }
    }
}
