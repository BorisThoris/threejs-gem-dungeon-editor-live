//! What stands on roots: it feels and holds whoever is in what grows out from it.
//!
//! What it feels by is the growth that hangs together with its foot, cell to cell, inside a square of cells about it and one
//! room. Which of those cells it may have at all is settled once, when it takes root: off the doorsteps, and off one way that
//! joins all the ways out of the room. So whatever grows there afterwards, there is a way past it on which it knows of nobody.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Cut, Grain, Skin};
use crate::map::*;
use crate::minds::Move;
use crate::nav::clear;
use crate::state::*;
use crate::tuning::changes::briar::*;
use crate::tuning::wet::CELLS;
use gem_matter::{Plan, Stuff, V, Zone, anatomy, plan};
use std::f32::consts::{PI, TAU};

/// A square of cells about its foot, a bit to each.
pub(crate) type Mat = [u32; SPAN];
const SPAN: usize = 32;

/// The place of a cell in the square of whoever stands at `foot`, if it is in it.
fn bit(foot: (f32, f32), x: f32, y: f32) -> Option<(usize, u32)> {
    let c = |v: f32, f: f32| (v * CELLS as f32).floor() as i32 - (f * CELLS as f32).floor() as i32 + SPAN as i32 / 2;
    let (i, j) = (c(x, foot.0), c(y, foot.1));
    let inside = |k: i32| (0..SPAN as i32).contains(&k);
    (inside(i) && inside(j)).then(|| (j as usize, 1 << i))
}
fn has(m: &Mat, foot: (f32, f32), x: f32, y: f32) -> bool { bit(foot, x, y).is_some_and(|(j, b)| m[j] & b != 0) }
fn count(m: &Mat) -> u32 { m.iter().map(|r| r.count_ones()).sum() }
/// The middle of every cell in a square that `m` has.
fn spots(m: Mat, foot: (f32, f32)) -> impl Iterator<Item = (f32, f32)> {
    let at = move |k: usize, f: f32| ((f * CELLS as f32).floor() + k as f32 - SPAN as f32 / 2. + 0.5) / CELLS as f32;
    (0..SPAN).flat_map(move |j| (0..SPAN).filter(move |i| m[j] >> i & 1 != 0).map(move |i| (at(i, foot.0), at(j, foot.1))))
}
/// `m`, and what lies beside it.
fn wider(m: &Mat) -> Mat { std::array::from_fn(|j| m[j] | m[j] << 1 | m[j] >> 1 | if j > 0 { m[j - 1] } else { 0 } | if j + 1 < SPAN { m[j + 1] } else { 0 }) }

/// The tiles of a way that joins every way out of the room without coming within reach of what would stand here. None if
/// there is not one.
pub(crate) fn way_past(f: &Floor, x: f32, y: f32) -> Option<Vec<usize>> {
    let Some(r) = usize::try_from(f.room_of(x, y)).ok().map(|r| &f.rooms[r]) else { return Some(vec![]) };
    let w = f.w as usize;
    let mid = |i: usize| ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
    let near = |i: usize| [i + 1, i - 1, i + w, i - w];
    let here = |i: usize| f.room_at[i] == r.id as i16 && f.tiles[i].open();
    let free = |i: usize| { let p = mid(i); here(i) && f.flags[i] & SOLID == 0 && (p.0 - x).hypotenuse(p.1 - y) >= KEEPS_OFF };
    let all: Vec<usize> = (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| y as usize * w + x as usize)).collect();
    let outs: Vec<usize> = all.into_iter().filter(|&i| here(i) && f.flags[i] & SOLID == 0 && near(i).into_iter().any(|n| f.tiles[n].open() && !here(n))).collect();
    let Some(&from) = outs.first() else { return Some(vec![]) };
    if !outs.iter().all(|i| free(*i)) { return None; }
    // From one of them to all of the room.
    let mut back = std::collections::BTreeMap::from([(from, from)]);
    let mut line = std::collections::VecDeque::from([from]);
    while let Some(i) = line.pop_front() { for n in near(i) { if free(n) && !back.contains_key(&n) { back.insert(n, i); line.push_back(n); } } }
    let mut way = vec![from];
    for &o in &outs { let mut i = o; while i != from { way.push(i); i = *back.get(&i)?; } }
    way.sort_unstable();
    way.dedup();
    Some(way)
}
/// Whether it leaves room to go by, and does not stand over what somebody has to have.
pub(crate) fn may_stand(f: &Floor, x: f32, y: f32) -> bool {
    let kept = |t: &Thing| !t.gone && matches!(t.kind, ThingKind::Key | ThingKind::Gem | ThingKind::Chest | ThingKind::Vein) && (t.x - x).hypotenuse(t.y - y) < KEEPS_OFF;
    !f.things.iter().any(kept) && way_past(f, x, y).is_some()
}

/// The empty places of a zone that hang together with its heart, over what is there and one another, from the heart outwards:
/// filled in this order, each has something under it.
fn may_grow(p: &Plan, b: &Body, zone: Zone) -> Vec<usize> {
    let held = |i: usize| b.skin[i].held;
    let mut seen: Vec<bool> = (0..p.slots.len()).map(|i| p.slots[i].zone == Zone::Heart && held(i)).collect();
    let mut line: std::collections::VecDeque<usize> = (0..seen.len()).filter(|i| seen[*i]).collect();
    let mut free = vec![];
    while let Some(i) = line.pop_front() {
        if !held(i) { free.push(i); }
        for j in p.near[i].iter().map(|j| *j as usize) { if j < seen.len() && !seen[j] && (held(j) || p.slots[j].zone == zone) { seen[j] = true; line.push_back(j); } }
    }
    free
}

impl Mob {
    /// It stands where it stands.
    pub fn rooted(&self) -> bool { anatomy(self.figure()).roots.is_some() }
    /// Whether it would feel somebody there.
    pub fn feels(&self, x: f32, y: f32) -> bool { self.rooted() && self.mode != Mode::Dead && has(&self.wits.turn.mat, (self.tx, self.ty), x, y) }
    /// Cells of growth that hang together with it.
    pub fn grown(&self) -> u32 { if self.mode == Mode::Dead { 0 } else { count(&self.wits.turn.mat) } }
    /// How far off its stems strike somebody.
    pub fn reaches_to(&self) -> f32 { self.reaches(Move::Blow).near + 0.2 }
    /// Where a root of it is about to come up, and when.
    pub fn root(&self) -> Option<((f32, f32), f32)> { self.wits.turn.root.map(|r| (r, self.wits.turn.root_at)) }
}

impl World {
    /// Whether a root has hold of whoever walks here.
    pub(crate) fn root_drags(&self, x: f32, y: f32) -> bool { self.mobs.iter().any(|m| m.feels(x, y)) && self.growth.at(x, y).is_some() }

    /// The first time: which cells it may ever have, and a mat with arms to it.
    fn briar_roots(&mut self, m: &mut Mob, s: Stuff) {
        let (x, y) = (m.x, m.y);
        (m.tx, m.ty, m.wits.turn.rooted) = (x, y, true);
        let way = way_past(&self.floor, x, y).unwrap_or_default();
        let (f, room) = (&self.floor, self.floor.room_of(x, y));
        let mut may = [0; SPAN];
        for (cx, cy) in spots([u32::MAX; SPAN], (x, y)) {
            if cx < 0. || cy < 0. || cx >= f.w as f32 || cy >= f.h as f32 || (cx - x).hypotenuse(cy - y) > SPREADS || f.room_of(cx, cy) != room || !self.growth_room(cx, cy) { continue; }
            if way.binary_search(&f.idx(cx, cy)).is_ok() || f.doors.iter().any(|d| { let c = d.center(); (c.0 - cx).hypotenuse(c.1 - cy) < DOORSTEP }) || !clear(f, x, y, cx, cy, false) { continue; }
            if let Some((j, b)) = bit((x, y), cx, cy) { may[j] |= b; }
        }
        m.wits.turn.may = may;
        let turn = self.growth.whim(x, y) * TAU;
        let sow = |w: &mut World, cx: f32, cy: f32, deep: f32| { if has(&may, (x, y), cx, cy) { let at = w.growth.cell(cx, cy); if w.growth.place(at).is_none_or(|p| w.growth.cells[p].stuff == s && w.growth.cells[p].deep < deep) && w.growth.cells.len() < crate::tuning::growth::GROWTH_MAX { w.growth.put(at, s, deep); } } };
        for (cx, cy) in spots(may, (x, y)) { let d = (cx - x).hypotenuse(cy - y); if d < FOOT * (0.8 + 0.4 * self.growth.whim(cx, cy)) { sow(self, cx, cy, 1.); } }
        for k in 0..ARMS {
            let mut a = turn + k as f32 * TAU / ARMS as f32;
            let (mut px, mut py) = (x + a.cosine() * FOOT * 0.6, y + a.sine() * FOOT * 0.6);
            let half = 0.5 / CELLS as f32;
            while (px - x).hypotenuse(py - y) < SPREADS {
                // Two cells across, and joined at every step.
                for (dx, dy) in [(-half, -half), (half, -half), (-half, half), (half, half)] { sow(self, px + dx, py + dy, 0.85); }
                a += (self.growth.whim(px, py) - 0.5) * 0.9;
                (px, py) = (px + a.cosine() * half, py + a.sine() * half);
            }
        }
    }
    /// What hangs together with it now.
    fn briar_mat(&self, m: &Mob, s: Stuff) -> Mat {
        let foot = (m.tx, m.ty);
        let (mut there, mut mat) = ([0; SPAN], [0; SPAN]);
        for (x, y) in spots(m.wits.turn.may, foot) {
            if self.growth.at(x, y).is_none_or(|(o, d)| o != s || d < THIN) { continue; }
            let Some((j, b)) = bit(foot, x, y) else { continue };
            there[j] |= b;
            if (x - foot.0).hypotenuse(y - foot.1) < FOOT * 0.7 { mat[j] |= b; }
        }
        loop { let next: Mat = { let w = wider(&mat); std::array::from_fn(|j| w[j] & there[j]) }; if next == mat { return mat; } mat = next; }
    }

    /// Once a step, with everybody there: where it stands, who is in its growth, and the root that comes up under them.
    pub(crate) fn briar_feels(&mut self) {
        // It has hold of whoever walks in it.
        if self.sim.beat.is_multiple_of(6) && self.mobs.iter().any(|m| m.rooted()) { for k in 0..self.mobs.len() {
            let (x, y) = (self.mobs[k].x, self.mobs[k].y);
            let held = self.mobs[k].grounded() && self.mobs[k].h < 0.4 && self.root_drags(x, y);
            self.mobs[k].wits.turn.held = held;
        } }
        for k in 0..self.mobs.len() {
            if self.mobs[k].mode == Mode::Dead || self.mobs[k].gone { continue; }
            let Some(s) = anatomy(self.mobs[k].figure()).roots else { continue };
            let turn = self.sim.beat.wrapping_add(self.mobs[k].id * 3);
            if !self.mobs[k].wits.turn.rooted { let mut m = self.mobs[k].clone(); self.briar_roots(&mut m, s); self.mobs[k] = m; self.mobs[k].wits.turn.mat = self.briar_mat(&self.mobs[k], s); }
            let m = &mut self.mobs[k];
            (m.x, m.y, m.px, m.py) = (m.tx, m.ty, m.tx, m.ty);
            if !turn.is_multiple_of(6) { continue; }
            if turn.is_multiple_of(LOOKS) { let mat = self.briar_mat(&self.mobs[k], s); self.mobs[k].wits.turn.mat = mat; }
            let (foot, kind, time) = ((self.mobs[k].tx, self.mobs[k].ty), self.mobs[k].kind, self.time);
            // Struck, or without a head, it feels nothing; and a root it had begun goes slack.
            if self.mobs[k].blind() || self.mobs[k].mode == Mode::Stagger { self.mobs[k].wits.turn.root = None; continue; }
            let first = self.party_least(|p| (p.moving && self.mobs[k].feels(p.x, p.y) && self.growth.at(p.x, p.y).is_some()).then(|| (p.x - foot.0).hypotenuse(p.y - foot.1)));
            self.sit(first);
            let it = &self.mobs[k];
            let (p, far) = (&self.player, |x: f32, y: f32| (x - foot.0).hypotenuse(y - foot.1));
            let in_it = |x: f32, y: f32| it.feels(x, y) && self.growth.at(x, y).is_some();
            let mut who = (p.moving && self.phase == Phase::Play && in_it(p.x, p.y)).then(|| (p.x, p.y, true));
            for o in &self.mobs { if o.moving && o.grounded() && o.h < 0.4 && !o.rooted() && !crate::appetite::small(o.kind) && in_it(o.x, o.y) && who.is_none_or(|w| far(o.x, o.y) < far(w.0, w.1)) { who = Some((o.x, o.y, false)); } }
            let t = &mut self.mobs[k].wits.turn;
            if let Some((x, y, me)) = who {
                (t.felt, t.felt_at) = (Some((x, y)), time);
                if t.root.is_none() && time >= t.root_at {
                    (t.root, t.root_at) = (Some((x, y)), time + ROOT_TELL);
                    let told = t.told;
                    t.told |= me;
                    self.events.push(Event { kind: crate::beings::nature(kind).map_or(Ev::Rustle, |n| n.voice), x, y, n: crate::beings::OWN, h: 0., cells: 0, mob: Some(kind) });
                    self.root_heaves(s, (x, y), 40);
                    if me && !told { self.say("What grows here has felt you. Keep moving, or get out of it."); }
                }
            }
            let t = &mut self.mobs[k].wits.turn;
            if time < t.root_at { if let Some(at) = t.root { self.root_heaves(s, at, 18); } continue; }
            let Some(at) = t.root.take() else { continue };
            t.root_at = time + ROOT_RESTS;
            // Cut off in the meantime, there is nothing to come up.
            let mat = self.briar_mat(&self.mobs[k], s);
            self.mobs[k].wits.turn.mat = mat;
            if has(&mat, foot, at.0, at.1) { self.root_heaves(s, at, 24); self.root_strikes(kind, at); }
        }
    }
    /// Torn roots, earth and chips of the floor, up and outwards all round the spot: whoever stands on it sees them rise before
    /// him, and none goes past his eyes. They are worth nothing, and nobody can bind them to a blade.
    fn root_heaves(&mut self, s: Stuff, (x, y): (f32, f32), n: u32) {
        if self.grains.len() > crate::tuning::ether::GRAINS_MAX / 2 { return; }
        for k in 0..n {
            let one = |by: u32| ((self.sim.beat.wrapping_mul(31).wrapping_add(k * 7 + by)).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536.;
            let (a, r, up) = ((k as f32 + one(0)) * TAU / n as f32, ROOT_REACH * (1. + 0.2 * one(1)), HEAVES * (0.78 + 0.22 * one(2)));
            let of = match k % 3 { 0 => s.row().grows.map_or([80, 110, 50], |g| g.rgb), 1 => [128, 94, 62], _ => [146, 134, 116] };
            let (shade, out) = (0.85 + 0.4 * one(3), 1.2 + 0.8 * one(4));
            let at = (x + a.cosine() * r, y + a.sine() * r);
            // Nothing comes up out of a wall.
            if !self.floor.tile(at.0, at.1).open() { continue; }
            self.free(Grain::dust(at.0, at.1, 0.05, (a.cosine() * out, a.sine() * out, up), s, of.map(|c| (c as f32 * shade).smaller(255.) as u8)));
        }
    }
    /// Up out of the floor, once. Whoever stands there has it, whoever that is.
    fn root_strikes(&mut self, kind: MobKind, (x, y): (f32, f32)) {
        self.events.push(Event { kind: crate::beings::nature(kind).map_or(Ev::Rustle, |n| n.voice), x, y, n: crate::beings::STRIKES, h: 0., cells: 0, mob: Some(kind) });
        self.noise(x, y, crate::tuning::noise::HIT, false);
        self.each(|w| { if (w.player.x - x).hypotenuse(w.player.y - y) < ROOT_REACH { w.hurt("a root out of the floor", x, y); } });
        let mut mobs = std::mem::take(&mut self.mobs);
        self.sim.wild = true;
        for m in mobs.iter_mut().filter(|m| m.fightable() && m.grounded() && m.h < 0.4 && !m.rooted() && (m.x - x).hypotenuse(m.y - y) < ROOT_REACH) {
            // Whoever is plates on straps has it as from any of the floor's teeth.
            if anatomy(m.figure()).straps > 0. { self.trap(m, false); } else { let a = m.face + PI; self.wound(m, ROOT_HARM, a, 0., Cut::Ball { eye: V(m.x, m.y, 0.05), dir: V(0., 0., 1.) }); }
        }
        self.sim.wild = false;
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }

    /// Ten times a second: it sends a runner after whoever it felt, and puts back what it has lost out of what has grown.
    pub(super) fn briar_step(&mut self, m: &mut Mob) {
        let Some(s) = anatomy(m.figure()).roots else { return };
        let (time, foot) = (self.time, (m.tx, m.ty));
        if !m.wits.turn.rooted || m.mode == Mode::Stagger || m.burning() { return; }
        let t = &mut m.wits.turn;
        if let Some(to) = t.felt.filter(|_| time < t.felt_at + REMEMBERS) && time >= t.runs_at && t.shoots < SHOOTS && count(&t.mat) < MOST && self.growth.cells.len() < crate::tuning::growth::GROWTH_MAX {
            t.runs_at = time + RUNS_EVERY;
            let mut from = wider(&t.mat);
            if let Some((j, b)) = bit(foot, foot.0, foot.1) { from[j] |= b; }
            let edge: Mat = std::array::from_fn(|j| from[j] & t.may[j] & !t.mat[j]);
            let far = |p: &(f32, f32)| (p.0 - to.0).hypotenuse(p.1 - to.1) + 0.3 * self.growth.whim(p.0, p.1);
            if let Some((x, y)) = spots(edge, foot).filter(|p| self.growth.at(p.0, p.1).is_none()).min_by(|a, b| far(a).against(&far(b))) {
                self.growth.put(self.growth.cell(x, y), s, 0.6);
                t.shoots += 1;
                if let Some((j, b)) = bit(foot, x, y) { t.mat[j] |= b; }
            }
        }
        self.briar_mends(m, s);
    }
    /// Out of the furthest of its growth into the limb it misses most, a little at a time. What was grown is gone.
    fn briar_mends(&mut self, m: &mut Mob, s: Stuff) {
        let (foot, time) = ((m.tx, m.ty), self.time);
        if m.body.skin.is_empty() || time < m.wits.turn.mends_at || time < m.hurt_until + SULKS || count(&m.wits.turn.mat) <= SPARES { return; }
        let mut limbs = [Zone::Head, Zone::ArmL, Zone::ArmR].map(|z| (z, m.body.share(z)));
        limbs.sort_by(|a, b| a.1.against(&b.1));
        if limbs[0].1 >= 0.9 { return; }
        // Where there is no trunk left for any of them to come out of, that grows first.
        let p = plan(m.figure());
        let Some((zone, free)) = limbs.into_iter().filter(|z| z.1 < 0.9).map(|z| z.0).chain([Zone::Torso]).map(|z| (z, may_grow(p, &m.body, z))).find(|z| !z.1.is_empty()) else { return };
        m.wits.turn.mends_at = time + MENDS_EVERY;
        let far = |p: &(f32, f32)| (p.0 - foot.0).hypotenuse(p.1 - foot.1);
        let Some((x, y)) = spots(m.wits.turn.mat, foot).filter(|p| self.growth.at(p.0, p.1).is_some()).max_by(|a, b| far(a).against(&far(b))) else { return };
        self.growth.lift(self.growth.cell(x, y), 1.);
        if let Some((j, b)) = bit(foot, x, y) { m.wits.turn.mat[j] &= !b; }
        let all = p.slots.iter().filter(|k| k.zone == zone).count();
        let rgb = s.row().grows.map_or([80, 110, 50], |g| g.rgb);
        // Green, where the rest of it is brown: it can be seen what is new.
        for &i in free.iter().take(all / LIMB_COSTS + 1) {
            let k = 1. + 0.7 * ((i as u32).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536.;
            m.body.put(p, i, Skin { rgb: rgb.map(|c| (c as f32 * k).smaller(255.) as u8), stuff: s, held: true, heat: 0, glow: 0, frail: 0, worth: 0. });
        }
        self.events.push(Event { kind: Ev::Knit, x: m.x, y: m.y, h: 0.8, n: m.id as f32, cells: 1, mob: Some(m.kind) });
    }

    /// It never goes anywhere, so nearly all of what others have in mind is nothing to it.
    pub(super) fn briar_acts(&mut self, m: &mut Mob, d: f32, dir: f32) -> Option<bool> {
        if matches!(m.mode, Mode::Windup | Mode::Attack | Mode::Stagger | Mode::Rise) { return None; }
        let near = m.reaches(Move::Blow).near;
        let felt = m.wits.turn.felt.filter(|_| self.time < m.wits.turn.felt_at + STIRRED);
        let close = d < if m.blind() { crate::tuning::minds::FEELS } else { near + 0.6 } && clear(&self.floor, m.x, m.y, self.player.x, self.player.y, false);
        if !close && felt.is_none() { if m.mode != Mode::Idle && m.t > STIRRED { m.set(Mode::Idle); } return Some(true); }
        if m.mode != Mode::Chase { m.set(Mode::Chase); self.being_says(m, crate::beings::WAKES); }
        let want = if close { dir } else { felt.map_or(dir, |p| (p.1 - m.y).arctangent2(p.0 - m.x)) };
        let gap = (want - m.face + PI).rem_euclid(TAU) - PI;
        m.face += gap.clamp(-TURNS, TURNS);
        if close && d < near && gap.abs() < 0.5 && !m.disarmed() {
            (m.wits.by, m.wits.landed) = (Move::Blow, false);
            m.set(Mode::Windup);
        }
        Some(true)
    }
}
