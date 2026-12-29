//! Draw a delver along the legs that actually cleared the room.

use crate::nav::Point;
use crate::party::PARTY_MAX;
use crate::places::Which;
use crate::state::{Phase, World};
use crate::tuning::{PLAYER_R, wall_pose::DOOR_REACH};

type At = (f32, f32);

#[derive(Clone, Default)]
pub(crate) struct Track {
    points: Vec<Point>,
    between: usize,
    joined: bool,
    height_joined: bool,
    shares_door: bool,
}

impl Track {
    pub(crate) fn leg(&mut self, from: Point, to: Point) {
        let last = self.points.last().copied();
        if !last.is_some_and(|p| (p.0, p.1) == (from.0, from.1)) { self.joined = false; }
        if last != Some(from) { self.height_joined = false; }
        if self.joined && last != Some(to) { self.points.push(to); }
    }

    fn ends_at(&self, at: Point) -> bool {
        self.joined && self.points.last().is_some_and(|p| (p.0, p.1) == (at.0, at.1))
    }

    fn length(&self, leg: &[Point]) -> f32 {
        let (from, to) = (leg[0], leg[1]);
        let height = if self.height_joined { (to.2 - from.2).abs() } else { 0. };
        (to.0 - from.0).abs() + (to.1 - from.1).abs() + height
    }

    fn moves(&self, first: usize, last: usize) -> bool {
        first < last && self.points[first..=last].windows(2).any(|leg| self.length(leg) > 0.)
    }

    fn near(&self, (x, y): At) -> bool {
        let reach = DOOR_REACH + PLAYER_R;
        self.points.len() > 1 && self.moves(0, self.points.len() - 1)
            && self.points.iter().any(|&(a, b, _)| (a - x).abs() < reach && (b - y).abs() < reach)
    }

    fn sample(&self, first: usize, last: usize, a: f32) -> Point {
        if a <= 0. { return self.points[first]; }
        if a >= 1. || first == last { return self.points[last]; }
        // Each leg moves on just one axis, even when both were asked for.
        let legs = &self.points[first..=last];
        let mut go = legs.windows(2).map(|leg| self.length(leg)).sum::<f32>() * a;
        for leg in legs.windows(2) {
            let far = self.length(leg);
            if far == 0. { continue; }
            if go <= far {
                let (from, to) = (leg[0], leg[1]);
                let t = go / far;
                return (gem_matter::lerp(from.0, to.0, t), gem_matter::lerp(from.1, to.1, t), gem_matter::lerp(from.2, to.2, t));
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
            t.height_joined = false;
            t.shares_door = false;
        }
    }

    pub(crate) fn at_doors(&mut self) {
        for t in &mut self.tracks { t.between = t.points.len().saturating_sub(1); }
    }

    fn ends(&mut self, step: (Which, f32), players: [Option<Point>; PARTY_MAX], doors: impl Iterator<Item = (usize, At)>) {
        self.step = Some(step);
        for (t, at) in self.tracks.iter_mut().zip(players) {
            t.joined = at.is_some_and(|at| t.ends_at(at));
            t.height_joined &= t.points.last().copied() == at;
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
        let pre = self.tracks.iter().any(|t| t.shares_door && t.moves(0, t.between)) as u8 as f32;
        let post = self.tracks.iter().any(|t| t.shares_door && t.moves(t.between, t.points.len() - 1)) as u8 as f32;
        let n = 1. + pre + post;
        self.door_window = (pre / n, (pre + 1.) / n);
    }
}

impl World {
    fn delver_positions(&self) -> [Option<Point>; PARTY_MAX] {
        let mut at = [None; PARTY_MAX];
        for (i, p) in self.everybody() { at[i] = Some((p.x, p.y, p.z)); }
        at
    }

    pub(crate) fn starts_delver_paths(&mut self) {
        let players = self.delver_positions();
        for (t, at) in self.sim.delver_motion.tracks.iter_mut().zip(players) {
            if let Some(at) = at { t.points.push(at); t.joined = true; t.height_joined = true; }
        }
    }

    pub(crate) fn fell_delver(&mut self, from: Point) {
        let seat = self.seated();
        let p = &self.player;
        let to = (p.x, p.y, p.z);
        let track = &mut self.sim.delver_motion.tracks[seat];
        if (from.0, from.1) == (to.0, to.1) { track.leg(from, to); }
        else { track.joined = false; }
    }

    pub(crate) fn ends_delver_paths(&mut self, place: Which) {
        let players = self.delver_positions();
        let sim = &mut self.sim;
        sim.delver_motion.ends((place, self.time), players, sim.door_motion.moving(&self.floor));
    }

    fn delver_path_is_current(&self) -> bool {
        self.phase == Phase::Play && self.sim.delver_motion.step == Some((self.floor.which(), self.time))
    }

    /// Where the accepted legs put the delver, with a foot height when those legs change it.
    pub fn drawn_delver_at(&self, seat: usize, alpha: f32) -> (f32, f32, Option<f32>) {
        let alpha = self.before_mob_motion_alpha(alpha);
        let p = self.seat(seat);
        let at = (p.x, p.y, p.z);
        let path = &self.sim.delver_motion;
        let t = &path.tracks[seat];
        if !self.delver_path_is_current() { return (p.x, p.y, None); }
        // Whoever fell from one place into another has no legs that join, but both ends of the step are told in the place they are in.
        if !t.ends_at(at) { return (gem_matter::lerp(p.px, p.x, alpha), gem_matter::lerp(p.py, p.y, alpha), None); }
        let last = t.points.len() - 1;
        let (pre, post) = path.door_window;
        let (x, y, z) = if alpha >= 1. { at }
            else if !t.shares_door { t.sample(0, last, alpha) }
            else if alpha < pre { t.sample(0, t.between, alpha / pre) }
            else if alpha > post { t.sample(t.between, last, (alpha - post) / (1. - post)) }
            else { t.points[t.between] };
        let height = t.height_joined && t.points.windows(2).any(|leg| leg[0].2 != leg[1].2);
        (x, y, height.then_some(z))
    }

    /// The player's collision-accepted XY at this point in the step.
    pub fn drawn_delver_xy(&self, seat: usize, alpha: f32) -> (f32, f32) {
        let (x, y, _) = self.drawn_delver_at(seat, alpha);
        (x, y)
    }

    pub(crate) fn door_phase_for_delvers(&self, i: usize, alpha: f32) -> f32 {
        let path = &self.sim.delver_motion;
        if !self.delver_path_is_current() || path.doors.binary_search(&i).is_err() { return alpha; }
        let (pre, post) = path.door_window;
        ((alpha - pre) / (post - pre)).clamp(0., 1.)
    }
}
