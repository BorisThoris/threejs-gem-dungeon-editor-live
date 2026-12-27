//! Draw a delver along the legs that actually cleared the room.

use crate::nav::Point;
use crate::party::PARTY_MAX;
use crate::places::Which;
use crate::state::{Phase, World};
use crate::tuning::{PLAYER_R, wall_pose::DOOR_REACH};

type At = (f32, f32);

#[derive(Clone, Default)]
pub(crate) struct Track {
    points: Vec<At>,
    between: usize,
    joined: bool,
    shares_door: bool,
}

impl Track {
    pub(crate) fn leg(&mut self, from: Point, to: Point) {
        if self.points.last().copied() != Some((from.0, from.1)) { self.joined = false; }
        let at = (to.0, to.1);
        if self.joined && self.points.last().copied() != Some(at) { self.points.push(at); }
    }

    fn ends_at(&self, at: At) -> bool { self.joined && self.points.last().copied() == Some(at) }

    fn near(&self, (x, y): At) -> bool {
        let reach = DOOR_REACH + PLAYER_R;
        self.points.len() > 1 && self.points.iter().any(|&(a, b)| (a - x).abs() < reach && (b - y).abs() < reach)
    }

    fn sample(&self, first: usize, last: usize, a: f32) -> At {
        if a <= 0. { return self.points[first]; }
        if a >= 1. || first == last { return self.points[last]; }
        // Each slide leg moves on just one axis, even when both were asked for.
        let legs = &self.points[first..=last];
        let length = |p: &[At]| (p[1].0 - p[0].0).abs() + (p[1].1 - p[0].1).abs();
        let mut go = legs.windows(2).map(length).sum::<f32>() * a;
        for leg in legs.windows(2) {
            let far = length(leg);
            if go <= far {
                let (from, to) = (leg[0], leg[1]);
                let t = go / far;
                return (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            }
            go -= far;
        }
        self.points[last]
    }
}

#[derive(Clone, Default)]
pub(crate) struct DelverPath {
    step: Option<(Which, f32)>,
    pub(crate) tracks: [Track; PARTY_MAX],
    doors: Vec<usize>,
    door_window: (f32, f32),
}

impl DelverPath {
    pub(crate) fn clear(&mut self) {
        self.step = None;
        self.doors.clear();
        for t in &mut self.tracks {
            t.points.clear();
            t.between = 0;
            t.joined = false;
            t.shares_door = false;
        }
    }

    pub(crate) fn at_doors(&mut self) {
        for t in &mut self.tracks { t.between = t.points.len().saturating_sub(1); }
    }

    fn ends(&mut self, step: (Which, f32), players: [Option<At>; PARTY_MAX], doors: impl Iterator<Item = (usize, At)>) {
        self.step = Some(step);
        for (t, at) in self.tracks.iter_mut().zip(players) {
            t.joined = at.is_some_and(|at| t.ends_at(at));
        }
        for (i, center) in doors {
            let mut shares = false;
            for t in &mut self.tracks {
                if t.joined && t.near(center) { t.shares_door = true; shares = true; }
            }
            if shares { self.doors.push(i); }
        }
        if self.doors.is_empty() { return; }
        // Nearby delvers first take their pre-door legs, hold while the leaf moves,
        // then take any later shoves with the leaf in its accepted final position.
        let pre = self.tracks.iter().any(|t| t.shares_door && t.between > 0) as u8 as f32;
        let post = self.tracks.iter().any(|t| t.shares_door && t.between + 1 < t.points.len()) as u8 as f32;
        let n = 1. + pre + post;
        self.door_window = (pre / n, (pre + 1.) / n);
    }
}

impl World {
    fn delver_positions(&self) -> [Option<At>; PARTY_MAX] {
        let mut at = [None; PARTY_MAX];
        for (i, p) in self.everybody() { at[i] = Some((p.x, p.y)); }
        at
    }

    pub(crate) fn starts_delver_paths(&mut self) {
        let players = self.delver_positions();
        for (t, at) in self.sim.delver_motion.tracks.iter_mut().zip(players) {
            if let Some(at) = at { t.points.push(at); t.joined = true; }
        }
    }

    pub(crate) fn ends_delver_paths(&mut self, place: Which) {
        let players = self.delver_positions();
        let sim = &mut self.sim;
        sim.delver_motion.ends((place, self.time), players, sim.door_motion.moving(&self.floor));
    }

    fn delver_path_is_current(&self) -> bool {
        self.phase == Phase::Play && self.sim.delver_motion.step == Some((self.floor.which(), self.time))
    }

    /// The player's collision-accepted XY at this point in the step.
    pub fn drawn_delver_xy(&self, seat: usize, alpha: f32) -> (f32, f32) {
        let p = self.seat(seat);
        let at = (p.x, p.y);
        let path = &self.sim.delver_motion;
        let t = &path.tracks[seat];
        if alpha >= 1. || !self.delver_path_is_current() || !t.ends_at(at) { return at; }
        let last = t.points.len() - 1;
        if !t.shares_door { return t.sample(0, last, alpha); }
        let (pre, post) = path.door_window;
        if alpha < pre { return t.sample(0, t.between, alpha / pre); }
        if alpha > post { return t.sample(t.between, last, (alpha - post) / (1. - post)); }
        t.points[t.between]
    }

    pub(crate) fn door_phase_for_delvers(&self, i: usize, alpha: f32) -> f32 {
        let path = &self.sim.delver_motion;
        if !self.delver_path_is_current() || path.doors.binary_search(&i).is_err() { return alpha; }
        let (pre, post) = path.door_window;
        ((alpha - pre) / (post - pre)).clamp(0., 1.)
    }
}
