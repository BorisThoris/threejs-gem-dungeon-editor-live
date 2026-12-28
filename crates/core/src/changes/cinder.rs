//! Slag that sets where it is wetted, is stiff and brittle there, and runs again in a fire. A grain of it is molten while its
//! stuff `sears`, and set when it is anything else: which stuff that is, and what makes it so, is asked of the bank.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::beings::{OWN, nature};
use crate::blame::Spark;
use crate::ether::{Body, Cut, Grain};
use crate::map::*;
use crate::nav::clear;
use crate::state::*;
use crate::tuning::{DT, beings::EVERY, changes::cinder::*, heat::{BRITTLE, FLAMES, STEEPS}, made::SEARS};
use gem_matter::bank::sears;
use gem_matter::{Meet, NONE, Part, Plan, Stuff, V, Zone, anatomy, meet, plan};

/// What `hot` goes hard as where `by` wets or chills it.
fn sets(hot: Stuff, by: Stuff) -> Option<Stuff> { match meet(hot, by) { Some((Meet::Set(into), true)) => Some(into), _ => None } }
/// And as what where it is only cold: as ice would have it.
fn sets_cold(hot: Stuff) -> Option<Stuff> { Stuff::ALL.into_iter().filter(|s| s.row().warmth.melts.is_some()).find_map(|s| sets(hot, s)) }
/// Ash grey, whatever it is now, and black where the light came through.
fn dulled(was: &gem_matter::Slot, into: Stuff) -> [u8; 3] {
    let own = into.hone().map_or([104, 98, 96], |h| h.rgb);
    let light = was.rgb.iter().map(|c| *c as f32).sum::<f32>() / 765.;
    let k = if was.glow > 60 { 0.2 } else { (0.4 + 0.7 * light).smaller(0.62) };
    // Half the way to grey: ash has little of its stuff's own colour.
    let grey = own.iter().map(|c| *c as f32).sum::<f32>() / 3.;
    own.map(|c| ((c as f32 + grey) * 0.5 * k) as u8)
}
/// Up to `n` grains go hard as `into`, or run again if that is None: those of the lowest `rank` first, and none that has none. The
/// heart never sets.
fn turns(b: &mut Body, p: &Plan, n: usize, into: Option<Stuff>, rank: impl Fn(usize) -> Option<f32>) -> usize {
    let fit = |i: usize| b.skin[i].held && if into.is_some() { sears(b.skin[i].stuff) && p.slots[i].zone != Zone::Heart } else { !sears(b.skin[i].stuff) && sears(p.slots[i].stuff) };
    let mut of: Vec<(f32, usize)> = (0..p.slots.len()).filter(|i| fit(*i)).filter_map(|i| Some((rank(i)?, i))).collect();
    if of.len() > n { of.select_nth_unstable_by(n, |a, b| a.0.against(&b.0).then(a.1.cmp(&b.1))); of.truncate(n); }
    for (_, i) in &of {
        let s = &p.slots[*i];
        b.becomes(*i, into.unwrap_or(s.stuff), into.map_or(s.rgb, |k| dulled(s, k)));
        b.skin[*i].glow = if into.is_some() { 0 } else { s.glow };
        // Quenched, and it shows in the first blow.
        if into.is_some_and(|k| k.row().warmth.takes > 0.) { b.warms(*i, 0, BRITTLE); }
    }
    of.len()
}

impl super::Turn {
    /// What is left of its pace, and how many times as long a blow is drawn back for.
    pub(crate) fn pace(&self) -> f32 { 1. - LEGS_LOSE * self.legs }
    pub(crate) fn heft(&self) -> f32 { 1. + ARMS_LOSE * self.arms }
}
impl Mob {
    /// How much of what should run in it does, 0 to 1. None for whoever is not made so.
    pub fn molten(&self) -> Option<f32> { anatomy(self.figure()).sets.then_some(1. - self.wits.turn.set) }
}

impl World {
    /// Where every part of it is now, and a body to change. Goes back into `sim.pose`.
    fn cinder_stands(&mut self, m: &mut Mob) -> Vec<Part> {
        if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
        let mut pose = std::mem::take(&mut self.sim.pose);
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
        pose
    }
    /// Counts what has set, and where.
    fn cinder_counts(&mut self, m: &mut Mob) {
        let (p, mut set, mut all) = (plan(m.figure()), [0f32; 3], [1e-3f32; 3]);
        for (s, k) in p.slots.iter().zip(&m.body.skin).filter(|(_, k)| k.held) {
            let hard = !sears(k.stuff) as u8 as f32;
            (set[0], all[0]) = (set[0] + hard, all[0] + 1.);
            let of = match s.zone { Zone::LegL | Zone::LegR => 1, Zone::ArmL | Zone::ArmR => 2, _ => continue };
            (set[of], all[of]) = (set[of] + hard, all[of] + 1.);
        }
        let t = &mut m.wits.turn;
        (t.set, t.legs, t.arms) = (set[0] / all[0], set[1] / all[1], set[2] / all[2]);
        let stiff = t.set > STATUE;
        if stiff && !m.wits.stiff { self.being_says(m, OWN); }
        m.wits.stiff = stiff;
    }

    pub(super) fn cinder_step(&mut self, m: &mut Mob, cold: bool) {
        let Some(sap) = m.sap() else { return };
        let t = m.wits.turn;
        // It closes over a cut, and at once where it has set.
        m.body.leak = m.body.leak.smaller(if t.set > CLOTS { 0. } else { LEAKS });
        let (low, (tx, ty)) = (m.h < 0.4, (m.x.floor() as i32, m.y.floor() as i32));
        // It stands on two feet: what is under either, and first what sets it.
        let lies = |k: &(f32, f32)| self.pools.at(m.x + k.0, m.y + k.1).filter(|p| low && p.1 > 0.04).map(|p| p.0);
        let feet = [(0., 0.), (0.2, 0.), (-0.2, 0.), (0., 0.2), (0., -0.2)];
        let pool = feet.iter().filter_map(lies).find(|s| sets(sap, *s).is_some()).or_else(|| feet.iter().find_map(lies));
        let under = if low && self.wades(m.x, m.y) { Some(Stuff::Water) } else { pool };
        if low && t.legs < STEPS_LIGHT {
            let burns = |s: Stuff| meet(s, Stuff::Ember) == Some((Meet::Light, true));
            if pool.is_some_and(burns) || self.growth.at(m.x, m.y).is_some_and(|g| burns(g.0)) { self.ignite_by(m.x, m.y, 0., Spark::Slag); }
        }
        let wet = under.and_then(|s| Some((s, sets(sap, s)?)));
        let ice = if cold { sets_cold(sap) } else { None };
        if wet.is_none() && ice.is_none() && t.set <= 0. { return; }
        let p = plan(m.figure());
        let pose = self.cinder_stands(m);
        let place = |i: usize| pose[p.slots[i].part as usize].put(p.slots[i].at);
        let high = |i: usize| place(i).2 - m.h;
        let many = |k: f32| (p.slots.len() as f32 * k) as usize;
        let b = &mut m.body;
        if let Some((by, into)) = wet {
            // From the feet up, and what did it goes up in steam.
            let n = turns(b, p, many(SETS), Some(into), |i| Some(high(i)));
            if n > 0 {
                if pool == Some(by) { self.pools.drain(tx, ty, n as f32 / p.slots.len() as f32 * USES, |s| s == by); }
                self.came(sap, by, m.x, m.y);
                self.steam(m.x, m.y);
            }
        } else if let Some(into) = ice { turns(b, p, many(CHILLS), Some(into), |i| Some(high(i))); }
        else {
            let fire = low && self.fires.iter().any(|f| (f.x, f.y) == (tx, ty) && f.heat > 0.35);
            if fire { turns(b, p, many(FIRE_MELTS), None, |i| Some(high(i)).filter(|h| *h < FLAMES)); }
            else if pool.is_some_and(sears) { turns(b, p, many(SLAG_MELTS), None, |i| Some(high(i)).filter(|h| *h < STEEPS)); }
            // And always a little, outwards from the heart.
            let (sum, n) = p.slots.iter().enumerate().filter(|(i, s)| s.zone == Zone::Heart && b.skin[*i].held).fold((V::default(), 0.), |a, (i, _)| (a.0 + place(i), a.1 + 1.));
            let heart = sum * (1. / Alike::larger(n, 1.));
            turns(b, p, many(HEART_MELTS), None, |i| { let d = place(i) - heart; Some(d.dot(d)) });
        }
        self.sim.pose = pose;
        self.cinder_counts(m);
        m.wits.turn.fire = self.cinder_looks(m);
        if m.wits.stiff {
            m.wits.still_until = m.wits.still_until.larger(self.time + EVERY as f32 * DT * 2.);
            if matches!(m.mode, Mode::Windup | Mode::Attack) { m.set(Mode::Chase); }
        }
    }
    /// The nearest thing in sight that would make it run again: a fire, or for its feet alone what glows on the floor.
    fn cinder_looks(&self, m: &Mob) -> Option<(f32, f32)> {
        let t = &m.wits.turn;
        let far = |p: &(f32, f32)| (p.0 - m.x).hypotenuse(p.1 - m.y);
        let open = |p: &(f32, f32)| far(p) < FIRE_SEEN && self.floor.flags[self.floor.idx(p.0, p.1)] & SOLID == 0 && clear(&self.floor, m.x, m.y, p.0, p.1, false);
        let near = |a: &(f32, f32), b: &(f32, f32)| far(a).against(&far(b));
        let fire = (t.set > SEEKS).then(|| self.fires.iter().filter(|f| f.heat > 0.35 && f.fuel > 0.5).map(|f| (f.x as f32 + 0.5, f.y as f32 + 0.5)).filter(open).min_by(near)).flatten();
        fire.or_else(|| (t.legs > SEEKS).then(|| self.pools.cells.iter().filter(|c| sears(c.stuff) && c.deep > SEARS).map(|c| self.pools.spot(c.at)).filter(open).min_by(near)).flatten())
    }

    pub(super) fn cinder_acts(&mut self, m: &mut Mob, d: f32, dir: f32, speed: f32) -> Option<bool> {
        match m.mode {
            // Stiff, it goes to be warmed, unless there is somebody at its throat.
            Mode::Chase => {
                let to = m.wits.turn.fire.filter(|_| m.wits.turn.set > SOFT && d > m.reaches(m.best()).near + THROAT)?;
                if (to.0 - m.x).hypotenuse(to.1 - m.y) < 0.15 { m.face = dir; return Some(true); }
                self.errand(m, to, speed).then_some(true)
            }
            // The blow is about to fall, and what runs flies off the end of the arm.
            Mode::Windup if m.t > m.tell() => {
                if m.wits.turn.arms < STEPS_LIGHT {
                    let far = (d - 0.35).clamp(0.6, nature(m.kind).map_or(1., |n| n.reach) + 0.2);
                    let (x, y) = (m.x + m.face.cosine() * far, m.y + m.face.sine() * far);
                    if let Some(s) = m.sap() && clear(&self.floor, m.x, m.y, x, y, false) { self.pour(s, x, y, SPLASH); }
                }
                None
            }
            _ => None,
        }
    }

    /// The place of its body a blow meets first: of what has set, if that is most of what it goes through.
    fn cinder_met(&self, m: &Mob, cut: &Cut, pose: &[Part]) -> Option<usize> {
        let p = plan(m.figure());
        let off = |i: usize| {
            let q = pose[p.slots[i].part as usize].put(p.slots[i].at);
            match cut { Cut::Blade { eye, normal } => (((q - *eye).dot(*normal)).abs(), (q - *eye).len()), Cut::Ball { eye, dir } => { let d = q - *eye; let k = d.dot(*dir); ((d.dot(d) - k * k).larger(0.).sqrt(), k) } Cut::None => (0., q.len()) }
        };
        let held = || (0..p.slots.len()).filter(|i| m.body.skin[*i].held);
        let first = |hard: bool| held().filter(|i| !hard || !sears(m.body.skin[*i].stuff)).map(|i| { let (o, d) = off(i); ((o - 0.05).larger(0.) * 100. + d * d, i) }).min_by(|a, b| a.0.against(&b.0)).map(|a| a.1);
        let (mut runs, mut set) = (0, 0);
        for i in held().filter(|i| off(*i).0 < 0.06) { if sears(m.body.skin[i].stuff) { runs += 1; } else { set += 1; } }
        first(set > runs)
    }
    pub(super) fn cinder_struck(&mut self, m: &mut Mob, damage: i32, cut: &Cut) -> bool {
        if damage <= 0 || matches!(cut, Cut::None) { return false; }
        if m.stiff() { self.being_says(m, OWN); return true; }
        let pose = self.cinder_stands(m);
        let way = match cut { Cut::Ball { dir, .. } => (dir.0, dir.1), _ => { let (dx, dy) = (m.x - self.player.x, m.y - self.player.y); let d = dx.hypotenuse(dy).larger(0.1); (dx / d, dy / d) } };
        if let Some(at) = self.cinder_met(m, cut, &pose) {
            let s = m.body.skin[at];
            if sears(s.stuff) {
                let q = pose[plan(m.figure()).slots[at].part as usize].put(plan(m.figure()).slots[at].at);
                // Iron has been through it. And some of it goes where the blow went.
                if self.sim.edge.is_some() { self.light_blade(0.8); }
                let (x, y) = self.home(q.0, q.1, q.2, self.within(m.x, m.y));
                if let Some(sap) = m.sap() { let rgb = sap.row().flow.map_or([0; 3], |f| f.rgb); for k in 0..SPRAY { let u = k as f32 / SPRAY as f32 - 0.5; self.free(Grain::dust(x, y, q.2, (way.0 * (1.6 + u) - way.1 * u * 2.4, way.1 * (1.6 + u) + way.0 * u * 2.4, 1.4 + 2. * (u * u)), sap, rgb)); } }
            } else {
                let cracks = s.stuff.row().cracks;
                if s.frail > 0 || cracks > 0 && damage >= cracks { m.hp -= damage; self.cinder_breaks(m, at, &pose, way); }
            }
        }
        self.sim.pose = pose;
        false
    }
    /// What has set about a place comes off in one lump, and whatever that was holding up.
    fn cinder_breaks(&mut self, m: &mut Mob, at: usize, pose: &[Part], way: (f32, f32)) {
        let (f, p) = (m.figure(), plan(m.figure()));
        let most = (p.slots.len() as f32 * LUMP) as usize;
        let (mut seen, mut lump, mut k) = (vec![false; p.slots.len()], vec![at], 0);
        seen[at] = true;
        while k < lump.len() && lump.len() < most {
            for j in p.near[lump[k]].iter().filter(|j| **j != NONE).map(|j| *j as usize) {
                let s = &m.body.skin[j];
                if s.held && !sears(s.stuff) && p.slots[j].zone != Zone::Heart && !std::mem::replace(&mut seen[j], true) { lump.push(j); }
            }
            k += 1;
        }
        let (within, had) = (self.within(m.x, m.y), m.body.left);
        for i in lump {
            let (s, q) = (m.body.drop(&p.slots[i], i), pose[p.slots[i].part as usize].put(p.slots[i].at));
            let (x, y) = self.home(q.0, q.1, q.2, within);
            self.free(s.loose(x, y, q.2, (way.0 * 1.8, way.1 * 1.8, 1.6), false));
        }
        self.come_down(f, &mut m.body, pose, within);
        self.events.push(Event { kind: Ev::Shed, x: m.x, y: m.y, h: m.h + 0.6, n: 0., cells: (had - m.body.left) as u64, mob: Some(m.kind) });
        self.being_says(m, OWN);
    }
    /// Cold all at once.
    pub(super) fn cinder_chilled(&mut self, m: &mut Mob) {
        let Some(into) = m.sap().and_then(sets_cold) else { return };
        let p = plan(m.figure());
        let pose = self.cinder_stands(m);
        turns(&mut m.body, p, (p.slots.len() as f32 * CHILLED) as usize, Some(into), |i| Some(pose[p.slots[i].part as usize].put(p.slots[i].at).2));
        self.sim.pose = pose;
        self.cinder_counts(m);
    }
    /// It is about to come down: what still ran in it is on the floor.
    pub(super) fn cinder_falls(&mut self, m: &Mob) { if let (Some(s), Some(k)) = (m.sap(), m.molten()) && m.h < 1. { self.pour(s, m.x, m.y, k * PUDDLE); } }
    /// Whether what lies here would set it.
    pub(super) fn cinder_shuns(&self, m: &Mob, x: f32, y: f32) -> bool {
        let Some(sap) = m.sap() else { return false };
        match self.pools.at(x, y) { Some((s, deep)) => deep >= 0.1 && sets(sap, s).is_some(), None => self.wades(x, y) && sets(sap, Stuff::Water).is_some() }
    }
}
