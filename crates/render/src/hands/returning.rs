//! A strike keeps returning to its guard after the other hand has taken the lead.

use gem_core::{Weapon, contact::{Swing, Thrust}};
use gem_matter::{Act, V};
use super::{BLOW_LANDS, smooth, stroke_phase};

#[derive(Clone, Copy)]
pub(super) struct Stroke {
    pub weapon: Weapon,
    pub motion: Act,
    pub began: f32,
    pub timing: (f32, f32),
    pub contact: Swing,
    pub lean: (f32, f32),
    pub thrust: Option<Thrust>,
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub motion: Act,
    pub u: f32,
    pub settled: f32,
    pub lean: (f32, f32),
    pub point: Option<(V, (f32, f32))>,
}

impl Default for Frame {
    fn default() -> Self { Self { motion: Act::Idle, u: 0., settled: 1., lean: (0., 0.), point: None } }
}

pub(super) fn reach(age: f32, wind: f32, recover: f32) -> f32 {
    if age >= wind + recover { 0. }
    else if age < wind { smooth(age / wind) }
    else { 1. - smooth((age - wind) / recover * 7. / 4. - 1.) }
}

pub(super) fn away_from_ready(age: f32, wind: f32, recover: f32) -> f32 {
    let leaving = smooth(age / (wind * 0.67).max(0.05));
    let returning = smooth((age - wind - recover * 0.65) / (recover * 0.35).max(0.05));
    leaving * (1. - returning)
}

impl Stroke {
    pub fn frame(self, time: f32) -> Option<Frame> {
        let age = time - self.began;
        let (wind, recover) = self.timing;
        if age >= wind + recover { return None; }
        let u = self.contact.rebound(age, wind, recover, BLOW_LANDS).unwrap_or_else(|| stroke_phase(age, wind, recover));
        let reach = reach(age, wind, recover);
        let point = self.thrust.map(|thrust| (thrust.tip(u), self.lean));
        Some(Frame { motion: self.motion, u, settled: 1. - away_from_ready(age, wind, recover),
            lean: if point.is_none() { (self.lean.0 * reach, self.lean.1 * reach) } else { (0., 0.) }, point })
    }
}
