//! Bridge the local nock or rail to the first visible part of the simulated shot.

use gem_core::{arsenal::Shaft, tuning::DT};
use gem_matter::{Figure, Part, R, V, hands::shaft_length};

#[derive(Clone, Copy)]
pub(crate) struct ReadyShaft {
    pub seat: usize,
    pub figure: Figure,
    pub pose: Part,
}

#[derive(Clone, Copy)]
pub(super) struct Flight {
    ready: ReadyShaft,
    start: V,
    horizontal: V,
    along: V,
    length: f32,
    join: f32,
    until: f32,
}

impl Flight {
    pub(super) fn start(ready: ReadyShaft, start: V, shaft: &Shaft, now: f32) -> Option<Self> {
        Self::begin(ready, start, shaft.at, shaft.v, shaft.figure(), now)
    }

    fn begin(ready: ReadyShaft, start: V, tip: V, velocity: V, figure: Figure, now: f32) -> Option<Self> {
        if figure != ready.figure { return None; }
        let horizontal = V(velocity.0, velocity.1, 0.);
        let speed = horizontal.len();
        if speed < 1. { return None; }
        let along = horizontal * (1. / speed);
        let gone = tip - start;
        if gone.dot(along) < -0.02 || gone.dot(along) > speed * 5. * DT || gone.cross(along).2.abs() > 0.06 {
            return None;
        }

        let length = shaft_length(figure);
        let lead = (ready.pose.at - start).dot(along) + length * velocity.norm().dot(along);
        // Keep advancing while the simulated tail catches the first-person one. Meet
        // well beyond the near-eye cutoff so the ordinary renderer can take over.
        let join = lead.max(0.) + 0.95;
        Some(Self { ready, start, horizontal, along, length, join, until: now + join / speed + 5. * DT })
    }

    pub(super) fn follow(self, seat: usize, shaft: &Shaft, time: f32) -> Option<Self> {
        let delta = shaft.at - self.start;
        (seat == self.ready.seat && time <= self.until && shaft.figure() == self.ready.figure
            && V(shaft.v.0, shaft.v.1, 0.) == self.horizontal
            && delta.cross(self.along).2.abs() <= 0.06).then_some(self)
    }

    /// The fitted weapon and shaft share depth through the first few release frames.
    pub(super) fn leaving_hand(self, tip: V) -> bool {
        (tip - self.start).dot(self.along) < self.horizontal.len() * 2.75 * DT
    }

    pub(super) fn pose(self, tip: V, turn: R) -> Option<Part> {
        let delta = tip - self.start;
        let gone = delta.dot(self.along);
        if gone >= self.join { return None; }
        // Render interpolation may sample behind the launch point on the first frame.
        if gone <= 0. { return Some(self.ready.pose); }
        let progress = gone / self.join;
        let from = self.ready.pose;
        let attached = from.at + delta;
        let flying = tip - turn.2 * self.length;

        // A left-hand reflection stays continuous until the world model takes over.
        let sign = if from.turn.0.cross(from.turn.1).dot(from.turn.2) < 0. { -1. } else { 1. };
        Some(Part { at: attached.lerp(flying, progress), turn: R(
            from.turn.0.lerp(turn.0 * sign, progress),
            from.turn.1.lerp(turn.1, progress),
            from.turn.2.lerp(turn.2, progress),
        ) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::shaft_is_clear;
    use gem_matter::aim;

    #[test]
    fn both_shaft_lengths_leave_both_hands_with_forward_motion() {
        let start = V(0., 0., -0.10);
        let velocity = V(34., 0., -0.3);
        let along = velocity.norm();
        let turn = aim(velocity, V(0., 0., 1.));
        for figure in [Figure::Arrow, Figure::CrossbowBolt] {
            for hand in [-1., 1.] {
                let ready = ReadyShaft { seat: 0, figure, pose: Part { at: V(1.63, hand * 0.37, -0.43),
                    turn: R(turn.0 * hand, turn.1, turn.2) } };
                let bridge = Flight::begin(ready, start, start, velocity, figure, 10.).unwrap();
                let step = |at| bridge.pose(start + along * at, turn);
                assert_eq!(step(-0.2), Some(ready.pose));
                assert_eq!(step(0.), Some(ready.pose));

                let mut last = ready.pose.at;
                for i in 1..16 {
                    let staged = step(i as f32 * bridge.join / 16.).unwrap();
                    assert!(staged.at.0 > last.0, "the rendered tail advances every sample");
                    assert!(staged.at.1.abs() < last.1.abs(), "returns from the hand side");
                    assert!(shaft_is_clear(V::default(), staged.at, staged.turn.2 * bridge.length));
                    last = staged.at;
                }
                let after = start + along * (bridge.join + 0.002) - turn.2 * bridge.length;
                assert!(step(bridge.join + 0.002).is_none());
                assert!(shaft_is_clear(V::default(), after, turn.2 * bridge.length));
                assert!((step(bridge.join - 0.001).unwrap().at - after).len() < 0.006);
            }
        }
    }

    #[test]
    fn an_older_or_different_shaft_cannot_take_over_the_local_release() {
        let ready = ReadyShaft { seat: 0, figure: Figure::CrossbowBolt, pose: Part::default() };
        let start = V::default();
        let v = V(34., 0., 0.);
        assert!(Flight::begin(ready, start, start, v, Figure::Arrow, 10.).is_none());
        assert!(Flight::begin(ready, start, V(3., 0., 0.), v, ready.figure, 10.).is_none());
        assert!(Flight::begin(ready, start, V(0.3, 0.4, 0.), v, ready.figure, 10.).is_none());
    }
}
