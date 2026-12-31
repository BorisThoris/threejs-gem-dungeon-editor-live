//! How the trunk that the arms hang on goes, for arms that are worked out: whoever walks, turns, lands or is thrown speeds it up, and what hangs
//! on it stays behind by its weight. There is no curve for how the hands sway.

use gem_core::tuning::WALK;
use gem_matter::V;
use gem_matter::struck::METRES;
use gem_matter::sinew::measure::STEPS;
use std::f32::consts::{PI, TAU};

/// So quickly the trunk comes to go as the feet do, one through seconds: legs give when one lands or sets out. Estimated.
const LEGS: f32 = 14.;
/// And as the eyes do. The head turns first. Estimated.
const NECK: f32 = 18.;
/// How far before the spine what is held is, in metres.
const AHEAD: f32 = 0.5;
/// How far the hips rise and fall in a step, one way from the middle, and how far they go over to the foot that stands, in metres. Estimated.
const RISES: f32 = 0.017;
const ROLLS: f32 = 0.018;
/// A step in tiles, as `Camera::stride` counts it.
const STEP: f32 = 1.9;
/// No more than this is felt, in metres a second squared. A wall that stops somebody who runs is two thirds of it. Only who is put elsewhere
/// has more, and it would not be the same in every picture rate if anything else had.
const MOST: f32 = 90.;

/// How the player goes in a picture. `eyes`: which way they look, round and up. `goes`: in the world, tiles a second. `gait`: how much of a walk
/// at full speed it is. `since`: how long ago the rules last told how the feet go, in seconds. Before that they went as the last picture had them.
#[derive(Clone, Copy)]
pub(super) struct Goes { pub eyes: (f32, f32), pub goes: V, pub stride: f32, pub gait: f32, pub since: f32, pub left: bool }

#[derive(Clone, Copy, Default)]
pub(super) struct Trunk {
    /// The last picture, and how far along the stride the feet were in it.
    was: Option<(Goes, f32)>, goes: V, turns: (f32, f32),
    /// How much faster it went since the arms were last told, and how it speeds up in this picture.
    owes: V, speeds: V,
}

impl Trunk {
    pub fn goes(&mut self, g: &Goes, dt: f32) {
        if dt <= 0. { return; }
        let Some((was, before)) = self.was.replace((*g, g.stride)) else { self.goes = g.goes * METRES; return; };
        // So much of the time since the last picture they have gone as they go now.
        let now = (g.since / dt).clamp(0., 1.);
        let mix = |a: f32, b: f32| a + (b - a) * now;
        let (to, eyes, gait, stride) = (was.goes.lerp(g.goes, now) * METRES, was.eyes, mix(was.gait, g.gait), mix(was.stride, g.stride));
        self.was = Some((*g, stride));
        let round = (g.eyes.0 - eyes.0 + PI).rem_euclid(TAU) - PI;
        let comes = |rate: f32| 1. - (-dt * rate).exp();
        let faster = (to - self.goes) * comes(LEGS);
        self.goes = self.goes + faster;
        let turns = ((round / dt - self.turns.0) * comes(NECK), ((g.eyes.1 - eyes.1) / dt - self.turns.1) * comes(NECK));
        self.turns = (self.turns.0 + turns.0, self.turns.1 + turns.1);
        let (s, c) = g.eyes.0.sin_cos();
        let mut owes = V(faster.0 * c + faster.1 * s, faster.1 * c - faster.0 * s, faster.2);
        // What is ahead of the spine goes round it.
        owes = owes + V(-self.turns.0 * self.turns.0 * AHEAD * dt, turns.0 * AHEAD, turns.1 * AHEAD);
        // The eyes rise and fall by the same steps: see `Camera::follow`.
        let (step, fast) = ((before + stride) * 0.5 * PI, WALK * gait * PI / STEP);
        owes = owes + V(0., -ROLLS * fast * fast * step.sin(), RISES * 4. * fast * fast * (step * 2.).cos()) * (gait.min(1.) * dt);
        if g.left { owes.1 = -owes.1; }
        (self.owes, self.speeds) = (self.owes + owes, owes * (1. / dt));
    }
    /// How it speeds up in the so many steps that the arms take now. The last goes past this picture by so much of a step as `ahead`, and until
    /// then it is taken to go on as it does. What that was wrong by is made up for in the next.
    pub fn feels(&mut self, steps: usize, ahead: f32) -> V {
        if steps == 0 { return V::default(); }
        let early = self.speeds * (ahead / STEPS);
        let a = (std::mem::replace(&mut self.owes, early * -1.) + early) * (STEPS / steps as f32);
        a * (1. / (a.len() / MOST).max(1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn still() -> Goes { Goes { eyes: (0., 0.), goes: V::default(), stride: 0., gait: 0., since: 1., left: false } }
    /// All that the trunk was sped up by in half a second, looked at so often in one.
    fn owed(rate: usize, goes: impl Fn(f32) -> Goes) -> V {
        let (mut t, dt) = (Trunk::default(), 1. / rate as f32);
        for i in 0..=rate / 2 { t.goes(&goes(i as f32 * dt), dt); }
        t.owes
    }

    #[test]
    fn what_is_held_stays_behind_whoever_sets_out_turns_or_lands() {
        let begins = |t: f32, g: Goes| if t > 0. { g } else { still() };
        assert_eq!(owed(60, |_| still()), V::default());
        let ahead = owed(60, |t| begins(t, Goes { goes: V(3., 0., 0.), ..still() }));
        assert!((ahead.0 - 3. * METRES).abs() < 0.05 && ahead.1 == 0., "{ahead:?}");
        let landed = owed(60, |t| Goes { goes: V(0., 0., if t > 0. { 0. } else { -5. }), ..still() });
        assert!((landed.2 - 5. * METRES).abs() < 0.05, "{landed:?}");
        // To the right for a left hand is the other way.
        let round = |left| owed(60, |t| Goes { eyes: (t * 2., 0.), left, ..still() });
        assert!(round(false).1 > 0.8 && round(true).1 == -round(false).1, "{:?}", round(false));
    }

    #[test]
    fn it_is_the_same_however_often_one_looks() {
        let walks = |t: f32| Goes { eyes: (t * 3., t), goes: V(if t > 0. { 4. } else { 0. }, 1., 0.), stride: t * 2.6, gait: 1., ..still() };
        let much = owed(960, walks);
        for rate in [30, 60, 144] { assert!((owed(rate, walks) - much).len() < 0.35, "at {rate} pictures {:?} and at 960 {much:?}", owed(rate, walks)); }
    }
}
