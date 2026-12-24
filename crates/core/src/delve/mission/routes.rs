//! How a floor is to be gone through. Which rooms there are says little about that: what somebody remembers of a floor is how its
//! ways lie to one another, and what stood on the one they took. Both are dealt to a run as cards are, so its floors are never two
//! of a kind.
//!
//! All of these have two ways to the stair that share no passage, and no room with two doors that leads nowhere.

use super::*;
use crate::tuning::routes::*;

/// How the ways lie.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route { /// Two ways: one ring, the stair across from the way in.
    Ring, /// A figure of eight: everything passes through one hall in the middle.
    Eight, /// The ring closes on one last room, and the stair is behind it.
    Gate, /// A ring with a room in the middle of it that most of it can be reached from.
    Wheel, /// Two long ways side by side, and passages from one to the other.
    Ladder, /// The stair is behind the wall of the room one starts in, and it is a long way there on either side.
    Round, /// Three ways that have nothing to do with each other.
    Three, /// One small ring after another.
    Chain }
impl Route {
    pub const ALL: [Route; 8] = [Route::Ring, Route::Eight, Route::Gate, Route::Wheel, Route::Ladder, Route::Round, Route::Three, Route::Chain];
    /// Some take more rooms than a floor high up has.
    pub fn fits(self, depth: u32) -> bool { depth >= match self { Route::Three => 3, Route::Chain => 2, _ => 1 } }
    /// Joined all along: nearly every room has three doors, and a side loop has to be hung on one of those.
    pub(super) fn close(self) -> bool { matches!(self, Route::Wheel | Route::Ladder) }
}

/// What is said of a floor before it is drawn: how its ways lie, and what is wanted on the short one, by `TENORS`.
#[derive(Clone, Copy, Debug)]
pub struct Said { pub route: Route, pub tenor: [f32; 4] }
/// What a run has been dealt for this floor. If so many layouts of it come to nothing, it is dealt again.
pub fn said(seed: u32, depth: u32, n: u32) -> Said {
    let mut rng = Rng::named(seed, &format!("routes{}", n / PATIENCE));
    let mut tenors = TENORS;
    rng.shuffle(&mut tenors);
    let (mut left, mut route) = (Route::ALL.to_vec(), Route::Ring);
    for d in 1..=depth.max(1) {
        let fit: Vec<Route> = left.iter().copied().filter(|r| r.fits(d)).collect();
        if !fit.is_empty() { route = *rng.pick(&fit); left.retain(|r| *r != route); }
    }
    Said { route, tenor: tenors[(depth.max(1) as usize - 1) % tenors.len()] }
}

impl Mission {
    /// The rooms that everything else hangs on, the way in first.
    pub(super) fn lay(&mut self, route: Route, depth: u32, rng: &mut Rng) -> Option<()> {
        match route {
            Route::Ring => {
                let far = depth as i32 + 2;
                let (s, e) = self.pair(rng, far)?;
                let (s, e) = (self.add(s, Lane::Hub), self.add(e, Lane::Hub));
                self.ring(rng, s, e, far - 1, far + 1)?;
                self.exit = e;
            }
            Route::Eight => {
                let (near, far) = match depth { 1 => (2, 2), 2 => (2, 3), _ => (3, 3) };
                let (s, h) = self.pair(rng, near)?;
                let e = self.cells(rng).into_iter().find(|&c| apart(c, h) == far && apart(c, s) > near)?;
                let (s, h, e) = (self.add(s, Lane::Hub), self.add(h, Lane::Hub), self.add(e, Lane::Hub));
                self.ring(rng, s, h, near - 1, near + if depth == 3 { 1 } else { -1 })?;
                self.ring(rng, h, e, far - 1, far + if depth == 2 { -1 } else { 1 })?;
                self.exit = e;
            }
            Route::Gate => {
                let far = depth as i32 + 1;
                let (s, g) = self.pair(rng, far)?;
                let (s, g) = (self.add(s, Lane::Hub), self.add(g, Lane::Hub));
                self.ring(rng, s, g, far - 1, far + 1)?;
                let cell = self.beside(rng, g).into_iter().max_by_key(|&c| apart(c, self.cell(s)))?;
                self.exit = self.add(cell, Lane::Hub);
                self.join(g, self.exit, false);
            }
            Route::Wheel => {
                // Eight rooms round a ninth, from one corner to another. It lies against an edge of the floor, where one comes in.
                let (ox, oy) = (*rng.pick(&[0, self.cols - 3]), rng.int(0, self.rows - 3));
                let mut rim = [(0, 0), (1, 0), (2, 0), (2, 1), (2, 2), (1, 2), (0, 2), (0, 1)];
                rim.rotate_left(rng.int(0, 3) as usize * 2);
                let ids: Vec<usize> = rim.iter().map(|c| self.add((ox + c.0, oy + c.1), Lane::Long)).collect();
                let hub = self.add((ox + 1, oy + 1), Lane::Hub);
                for k in 0..8 { self.join(ids[k], ids[(k + 1) % 8], false); }
                let without = rng.int(0, 7);
                for k in [1, 3, 5, 7] { if k != without { self.join(ids[k as usize], hub, false); } }
                self.exit = if depth == 1 { *rng.pick(&[ids[3], ids[4], ids[5]]) } else { ids[4] };
                self.lanes();
            }
            Route::Ladder => {
                let stand = rng.chance(0.5);
                let (long, wide) = if stand { (self.rows, self.cols) } else { (self.cols, self.rows) };
                let at = rng.int(0, wide - 2);
                let turn = rng.chance(0.5);
                let ids: Vec<usize> = (0..long * 2).map(|k| {
                    let (u, v) = (k / 2, at + k % 2);
                    let u = if turn { long - 1 - u } else { u };
                    self.add(if stand { (v, u) } else { (u, v) }, Lane::Long)
                }).collect();
                let n = ids.len();
                for k in 0..n - 2 { self.join(ids[k], ids[k + 2], false); }
                // Both ends are shut, or there would be a room there that leads nowhere.
                for k in (0..n).step_by(2) { if k == 0 || k == n - 2 || rng.chance(RUNGS) { self.join(ids[k], ids[k + 1], false); } }
                self.exit = if long > 3 && rng.chance(0.5) { ids[n - 2] } else { ids[n - 1] };
                self.lanes();
            }
            Route::Round => {
                let (s, e) = self.pair(rng, 1)?;
                let (s, e) = (self.add(s, Lane::Hub), self.add(e, Lane::Hub));
                let (short, long) = match depth { 1 => (2, 4), 2 => (4, 4), _ => (4, 6) };
                self.ring(rng, s, e, short, long)?;
                self.exit = e;
            }
            Route::Three => {
                // One goes straight across, and one round on either side of it: they leave by three walls and come in by three.
                let (stand, turn) = (rng.chance(0.5), rng.chance(0.5));
                let (long, wide) = if stand { (self.rows, self.cols) } else { (self.cols, self.rows) };
                let row = rng.int(1, wide - 2);
                let far = long - 1;
                let at = |u: i32| { let u = if turn { far - u } else { u }; if stand { (row, u) } else { (u, row) } };
                let (s, e) = (self.add(at(0), Lane::Hub), self.add(at(far), Lane::Hub));
                self.thread(s, e, &(1..far).map(at).collect::<Vec<_>>(), Lane::Short);
                for _ in 0..2 { let path = self.walk(rng, s, e, far + 1)?; self.thread(s, e, &path, Lane::Long); }
                self.exit = e;
            }
            Route::Chain => {
                let (s, mut at) = self.pair(rng, 2)?;
                let mut last = self.add(s, Lane::Hub);
                for k in 0..3 {
                    let next = self.add(at, Lane::Hub);
                    self.ring(rng, last, next, 1, if k == 2 && depth > 2 { 3 } else { 1 })?;
                    last = next;
                    if k < 2 { let from = at; at = self.cells(rng).into_iter().find(|&c| apart(c, from) == 2 && apart(c, s) > apart(from, s))?; }
                }
                self.exit = last;
            }
        }
        Some(())
    }

    /// Where nothing said which way is the short one: whatever is on the shortest is.
    fn lanes(&mut self) {
        // The way in is counted from, so the stair has to be known and the way in has to be the first.
        self.measure();
        let mut at = self.exit;
        while at != 0 {
            if at != self.exit && self.nodes[at].lane != Lane::Hub { self.nodes[at].lane = Lane::Short; }
            let Some(&next) = self.nodes[at].links.iter().find(|&&o| self.nodes[o].dist < self.nodes[at].dist) else { break };
            at = next;
        }
        let exit = self.exit;
        for i in [0, exit] { self.nodes[i].lane = Lane::Hub; }
    }
}
