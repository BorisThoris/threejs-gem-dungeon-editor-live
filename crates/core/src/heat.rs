//! Warmth, and what it does. Iron in a fire grows hot, shines, and is as good as fire to whatever it touches; in water it is
//! cold at once and brittle for a while. What lies on the floor freezes where something cold is, and melts. How each stuff
//! takes warmth and what it turns into is in the bank, and what two do when they meet is in its table: here they are brought
//! together. Nothing is asked that is not hot, cold, or beside something that is.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::answers::{Lacks, alone};
use crate::blame::Spark;
use crate::ether::{Body, Cut, Grain, burnable, figure, parts};
use crate::nav::clear;
use crate::sim::angle_gap;
use crate::state::*;
use crate::lumps::{lumps, nearest};
use crate::tuning::heat::*;
use crate::tuning::{DT, wet::*};
use gem_matter::bank::{ALIGHT, SEARING, acts, degrees, sears};
use gem_matter::{Act, Figure, Meet, NONE, Part, Stuff, V, chills, meet, plan, pose};
use std::sync::OnceLock;

/// Which place of the body lies under each place of what it wears, `NONE` if none does. They do not hold on to each other, so
/// the blueprint does not say.
pub(crate) fn under(f: Figure) -> &'static [u16] {
    static ALL: [OnceLock<Vec<u16>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        const NEAR: f32 = 0.12;
        let slots = &plan(f).slots;
        if !slots.iter().any(|s| s.worn) { return vec![]; }
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let at: Vec<V> = slots.iter().map(|s| parts[s.part as usize].put(s.at)).collect();
        let of = |worn: bool, wide: f32| lumps(slots.iter().enumerate().filter(|(_, s)| s.worn == worn).map(|(i, _)| (at[i], i as u16)), wide);
        // A box of three grains each way: with fewer in it there are too many of them to ask, with more too much in each.
        let (own, mut out) = (of(false, plan(f).grain * 3.), vec![NONE; slots.len()]);
        for wide in of(true, NEAR) {
            let round = wide.near(&own, NEAR);
            for l in lumps(wide.of.iter().copied(), plan(f).grain * 3.) { let round = l.near(round.iter().map(|o| o.1), NEAR); for (p, i) in &l.of { out[*i as usize] = nearest(&round, *p, NEAR, |q, j| ([q.0, q.1, q.2].map(|v| (v / NEAR).floor() as i32), j)).unwrap_or(NONE); } }
        }
        out
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(2, make), None => ALL[f as usize].get_or_init(make) }
}

/// What a body stands in that heats it, and how far up.
#[derive(Clone, Copy)]
pub(crate) struct Fierce { up: f32, /// How much less of it there is at the top, 0 to 1.
    fades: f32 }
/// What came of it.
#[derive(Default)]
pub(crate) struct Soaked { /// The share of a whole suit that sears what is under it, counted by how hot it is.
    pub roasts: f32, /// Something searing hot is down by the floor.
    pub low: bool }

impl Player {
    /// How hot the blade is: 1 while there is fire on it, and then less and less.
    pub fn blade_heat(&self, time: f32) -> f32 { self.blade_fire(time).larger(self.gear.irons.heat[self.weapon as usize] / gem_matter::bank::ALIGHT as f32) }
    pub(crate) fn blade_fire(&self, time: f32) -> f32 { if self.blade_lit_until <= 0. { 0. } else { ((self.blade_lit_until - time) / BLADE_COOLS + 1.).clamp(0., 1.) } }
}

impl World {
    /// Standing in water, and not on the ice over it.
    pub fn wades(&self, x: f32, y: f32) -> bool { self.watery(x, y) && self.pools.at(x, y).is_none() && !self.frozen_over(x, y) }
    pub(crate) fn fierce(&self, x: f32, y: f32) -> Option<Fierce> {
        if self.hot(x, y) || self.gathered_sears(x, y) { Some(Fierce { up: FLAMES, fades: 0. }) } else if self.pools.at(x, y).is_some_and(|(s, _)| sears(s)) { Some(Fierce { up: STEEPS, fades: 0. }) } else { None }
    }

    pub(crate) fn heat_step(&mut self) {
        let beat = self.sim.beat;
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead) {
            if beat.wrapping_add(m.id * 7) % EVERY != 0 { continue; }
            let cold = chills(figure(m.kind));
            if cold > 0. { self.frost(m.x, m.y, cold, EVERY as f32 * DT); }
            if !parts(m.kind) { continue; }
            let low = m.h < 0.4;
            let by = if low { self.fierce(m.x, m.y) } else { None };
            let by = if m.stoked() { Some(Fierce { up: crate::tuning::crown::STOKED, fades: crate::tuning::crown::FADES }) } else { by };
            if by.is_none() && m.body.warm == 0 && m.body.hot == 0 { continue; }
            if low && (self.doused_at(m.x, m.y) || self.crown_wet(m)) && self.quench(&mut m.body, m.x, m.y, m.h + 0.6) { continue; }
            let f = m.figure();
            if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
            let mut pose = std::mem::take(&mut self.sim.pose);
            m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
            let s = self.soak(f, &mut m.body, &pose, by, burnable(m.kind), EVERY as f32 * DT);
            self.sim.pose = pose;
            if low && s.low { self.touch_off(m.x, m.y, Spark::Stray); }
            if !burnable(m.kind) { continue; }
            // It cooks in it.
            m.body.roast += s.roasts * ROASTS * EVERY as f32 * DT;
            if m.body.roast >= 1. { m.body.roast -= 1.; let a = m.face; self.wound(m, 1, a, 0., Cut::None); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        let mut lost = std::mem::take(&mut self.lost);
        for l in lost.iter_mut().filter(|l| l.goods().is_none() && beat.wrapping_add(l.id * 7) % EVERY == 0) {
            let (x, y) = (l.at.0, l.at.1);
            let by = if l.rests { self.fierce(x, y) } else { None };
            if by.is_none() && l.body.warm == 0 && l.body.hot == 0 || l.rests && self.doused_at(x, y) && self.quench(&mut l.body, x, y, 0.1) { continue; }
            let s = self.soak(l.figure, &mut l.body, &l.parts, by, false, EVERY as f32 * DT);
            let coals = self.coals(l, by.is_some());
            if l.rests && s.low || coals { self.touch_off(x, y, Spark::Stray); }
        }
        lost.append(&mut self.lost);
        self.lost = lost;
    }

    /// `secs` of warmth going about a body that stands as `pose` says: into it from what it stands in, from
    /// each grain that holds any to those beside it, and out into the air. `lights`: what it touches may take fire.
    pub(crate) fn soak(&mut self, f: Figure, b: &mut Body, pose: &[Part], by: Option<Fierce>, lights: bool, secs: f32) -> Soaked {
        let (p, under) = (plan(f), under(f));
        let (mut warm, mut out) = (0, Soaked::default());
        for i in 0..p.slots.len() {
            let s = b.skin[i];
            if !s.held { continue; }
            let w = &s.stuff.row().warmth;
            if w.takes <= 0. { continue; }
            let was = s.heat as f32;
            let beneath = under.get(i).copied().unwrap_or(NONE);
            let (mut sum, mut n) = (0., 0.);
            for j in p.near[i].into_iter().chain([beneath]) {
                let Some(o) = b.skin.get(j as usize).filter(|o| o.held && (o.heat > ALIGHT || o.stuff.row().warmth.takes > 0.)) else { continue };
                (sum, n) = (sum + o.heat.smaller(ALIGHT) as f32 - was, n + 1.);
            }
            let mut h = was + if n > 0. { sum / n * (w.passes * secs).smaller(1.) } else { 0. };
            let slot = &p.slots[i];
            let high = if by.is_some() || h >= SEARING as f32 { pose[slot.part as usize].put(slot.at).2 } else { 0. };
            match by {
                Some(k) if high < k.up => h += (ALIGHT as f32 * (1. - k.fades * high / k.up) - h) * (w.takes * secs).smaller(1.),
                _ => h -= (h * w.takes * COOLS * secs).larger(0.5),
            }
            let heat = h.round().clamp(0., ALIGHT as f32) as u8;
            let frail = s.frail.saturating_sub(1);
            if heat != s.heat || frail != s.frail { b.warms(i, heat, frail); }
            if frail == 0 && s.frail > 0 { b.rime(p, i, false); }
            if heat > 0 || frail > 0 { warm += 1; }
            if heat < SEARING { continue; }
            out.low |= high < 0.15;
            if slot.worn && beneath != NONE && b.skin[beneath as usize].held { out.roasts += (heat - SEARING) as f32 / (ALIGHT - SEARING) as f32; }
            if !lights { continue; }
            for j in p.near[i].into_iter().chain([beneath]) {
                let Some(t) = b.skin.get(j as usize).filter(|o| o.held && o.heat <= ALIGHT).map(|o| o.stuff.row().tinder).filter(|t| *t > 0.) else { continue };
                if self.rng().chance(t * SINGES) { b.light(j as usize); }
            }
        }
        b.warm = warm;
        out.roasts /= b.plates.max(1) as f32;
        out
    }

    /// Everything hot on a body that has come into water is cold, and what the bank says goes brittle does. Says whether
    /// anything was hot enough to hiss.
    pub(crate) fn quench(&mut self, b: &mut Body, x: f32, y: f32, h: f32) -> bool {
        if b.warm == 0 { return false; }
        let boils = Stuff::Water.row().warmth.boils.unwrap_or(f32::MAX);
        let (mut n, mut what) = (0, None);
        for i in 0..b.skin.len() {
            let s = b.skin[i];
            if !s.held || s.heat == 0 || s.heat > ALIGHT { continue; }
            let sharp = degrees(s.heat) > boils && meet(s.stuff, Stuff::Water) == Some((Meet::Temper, true));
            b.warms(i, 0, if sharp { BRITTLE } else { s.frail });
            n += sharp as u32;
            if sharp { what = Some(s.stuff); }
        }
        let Some(what) = what else { return false };
        let went = self.pools.drain(x as i32, y as i32, n as f32 / 1000. * STEAMS, crate::wet::douses);
        self.gas_steam(x, y, went);
        self.came(what, Stuff::Water, x, y);
        self.hiss(x, y, h);
        true
    }
    /// Steam, but not for every grain.
    fn hiss(&mut self, x: f32, y: f32, h: f32) {
        if self.time < self.sim.hiss_at { return; }
        self.steam(x, y);
        if let Some(e) = self.events.last_mut() { e.h = h; }
    }

    /// Something as good as fire touches the floor here: whatever lies there does what it does with fire.
    pub(crate) fn touch_off(&mut self, x: f32, y: f32, by: Spark) {
        match self.pools.at(x, y).and_then(|(s, _)| meet(s, Stuff::Ember)) {
            Some((Meet::Light, true)) => { self.ignite_by(x, y, 0., by); }
            Some((Meet::Melt, true)) => { self.pools.warm(x, y, TOUCH_WARMS); self.came(Stuff::Ice, Stuff::Ember, x, y); }
            _ => {}
        }
    }
    /// A loose grain that is hot comes down.
    pub(crate) fn settles_hot(&mut self, g: &mut Grain) {
        let heat = (g.heat * 255.) as u8;
        if acts(g.stuff, heat) != Stuff::Ember { return; }
        if self.doused_at(g.x, g.y) { g.heat = 0.; let (x, y) = (g.x, g.y); self.hiss(x, y, 0.); } else { self.touch_off(g.x, g.y, Spark::Stray); }
    }

    // ------------------------------------------------------------ the blade
    /// Iron through fire keeps some of it.
    /// `at`: how far along it the fire was, 0 at the guard and 1 at the tip.
    pub(crate) fn light_blade(&mut self, at: f32) {
        let (x, y) = (self.player.x, self.player.y);
        if self.player.blade_lit_until <= self.time { self.emit(Ev::BladeLit, x, y, 0.); }
        self.blade_catches(at);
    }
    /// Whether the blade lights what it cuts.
    pub(crate) fn blade_sears(&self) -> bool { self.player.blade_fire(self.time) >= BLADE_SEARS || self.player.gear.glows(self.player.weapon) }
    /// A blade aimed at ice comes down there before it can hit the ground beneath.
    pub(crate) fn ice_hewn(&mut self, reach: f32) -> bool { self.floor_ahead(reach).is_some_and(|(x, y)| self.shatter(x, y, EDGE_CRACKS)) }
    /// A swing has gone by: through any fire there was, and, if nothing stopped it and it was aimed so low, onto the floor.
    pub(crate) fn swept(&mut self, reach: f32, arc: f32, stopped: bool) {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let through = |f: &Fire| { let (dx, dy) = (f.x as f32 + 0.5 - x, f.y as f32 + 0.5 - y); f.heat > 0.35 && dx.hypotenuse(dy) < reach && angle_gap(dy.arctangent2(dx), face) < arc && clear(&self.floor, x, y, x + dx, y + dy, false) };
        let near = self.fires.iter().filter(|f| through(f)).map(|f| (f.x as f32 + 0.5 - x).hypotenuse(f.y as f32 + 0.5 - y)).fold(f32::MAX, Alike::smaller);
        if near < f32::MAX { self.light_blade(near / reach); }
        let Some((tx, ty)) = self.floor_ahead(reach).filter(|_| !stopped) else { return };
        if self.snow_dug(tx, ty) { return; }
        let hot = self.blade_sears();
        if self.pools.at(tx, ty).is_some_and(|(s, _)| sears(s)) { self.light_blade(1.); }
        else if self.bathes(tx, ty) {}
        // Poison goes through the water it is in.
        else if !hot && self.poison_at(tx, ty, false) > 0. { self.dip(tx, ty); }
        else if self.doused_at(tx, ty) {
            let rinsed = self.rinse(tx, ty);
            if hot { self.player.blade_lit_until = 0.; self.hiss(tx, ty, 0.1); }
            else if !rinsed { let (s, k) = (self.blade_is(), self.player.blade_heat(self.time)); self.tries(s, Stuff::Water, Lacks::Heat(k / BLADE_SEARS), tx, ty); }
        }
        else if hot { self.touch_off(tx, ty, Spark::You); if let Some((s, _)) = self.pools.at(tx, ty).filter(|p| alone(Stuff::Ember, p.0)) { self.tries(Stuff::Ember, s, Lacks::Much, tx, ty); } }
        else if !self.rinse(tx, ty) || self.pools.at(tx, ty).is_some_and(|p| crate::craft::coats(p.0)) { self.dip(tx, ty); }
    }
    /// Where a line from the player's eye comes down on the floor, if it does within `reach` and nothing is in the way.
    pub(crate) fn floor_ahead(&self, reach: f32) -> Option<(f32, f32)> {
        self.floor_along(self.player.x, self.player.y, self.player.face, reach, 0.)
    }
    pub(crate) fn floor_along(&self, x: f32, y: f32, face: f32, reach: f32, flown: f32) -> Option<(f32, f32)> {
        let down = -self.sim.pitch.tangent();
        let far = if down > 0.05 { ((self.player.eyes() - 0.1) / down - flown).larger(0.) } else { return None };
        let (s, c) = face.sine_cosine();
        let flat = (x + c * far, y + s * far);
        if self.floor.tall || far < reach && self.floor.walls.paving_cut_at(self.floor.idx(flat.0, flat.1)) {
            let eye = self.player.z + self.player.eyes() - 0.1 - down * flown;
            let far = crate::nav::flight(&self.floor, (x, y, eye), face, -down, reach);
            let at = (x + c * far, y + s * far);
            let inside = (at.0 + c * 0.001, at.1 + s * 0.001);
            let bore = self.floor.bore_has_pockets(self.floor.idx(inside.0, inside.1));
            let at = if bore { inside } else { at };
            // Ground that is not level is looked at an eighth of a tile at a time: see `nav::flight`.
            let near = if self.floor.lies_level(self.floor.idx(at.0, at.1)) { 0.05 } else { 0.05 + down / 8. };
            // An angled blow can meet the side of a grain column below the rim.
            let chipped = self.floor.walls.paving_cut_at(self.floor.idx(flat.0, flat.1));
            let gap = eye - down * far - self.floor.ground_at(at.0, at.1);
            let below = if bore { near + 1. / crate::tuning::lie::CELLS as f32 }
                else if chipped { near + crate::paving::CHIP_DEPTH as f32 * gem_matter::GRAIN } else { near };
            return (far < reach && self.floor.tile(at.0, at.1).open() && -below < gap && gap < near).then_some(at);
        }
        (far < reach && far < crate::nav::ray(&self.floor, x, y, face, reach)).then_some(flat)
    }

    // ------------------------------------------------------------ ice
    /// `secs` of something cold at a point: whatever can freeze within `r` of it is on its way to, and standing water has a skin
    /// of ice at once. Says whether anything froze.
    pub(crate) fn frost(&mut self, x: f32, y: f32, r: f32, secs: f32) -> bool {
        let n = (r * CELLS as f32).ceil() as i32;
        let mut froze = 0;
        for j in -n..=n { for i in -n..=n {
            let Some((cx, cy, stuff, bare)) = self.frosts(x, y, r, i, j) else { continue };
            if bare { self.codex_saw(stuff, crate::codex::Trait::Freezes, cx, cy); }
            if bare { let (_, ice) = stuff.row().warmth.freezes.expect("it runs"); froze += self.pools.skin_over(cx, cy, ice) as u32; continue; }
            froze += self.chill(cx, cy, FROST, (FREEZES * secs).smaller(1.)) as u32;
        } }
        self.growth_chill(x, y, r, secs);
        self.root_chill(x, y, r, secs);
        self.snow_chill(x, y, r, secs);
        if froze > 0 && self.time >= self.sim.frost_at { self.sim.frost_at = self.time + 0.5; self.emit(Ev::Freeze, x, y, froze as f32); }
        froze > 0
    }
    /// What the cold gets at, `i` and `j` cells from its middle: where that is, what lies there, and whether it is standing
    /// water with nothing on it.
    fn frosts(&self, x: f32, y: f32, r: f32, i: i32, j: i32) -> Option<(f32, f32, Stuff, bool)> {
        let k = CELLS as f32;
        let (cx, cy) = (x + i as f32 / k, y + j as f32 / k);
        if cx < 0. || cy < 0. || cx >= self.floor.w as f32 || cy >= self.floor.h as f32 { return None; }
        let there = self.pools.at(cx, cy);
        let bare = there.is_none() && self.wades(cx, cy);
        let stuff = there.map(|p| p.0).or(bare.then_some(Stuff::Water))?;
        let w = stuff.row().warmth;
        if w.freezes.is_none() && w.melts.is_none() { return None; }
        // Ragged at the edge, and not through a wall.
        ((i as f32).hypotenuse(j as f32) / k <= r * (0.72 + 0.28 * self.pools.whim(cx, cy)) && clear(&self.floor, x, y, cx, cy, false)).then_some((cx, cy, stuff, bare))
    }
    /// Whether enough cold there to freeze anything at once would freeze something.
    pub(crate) fn would_freeze(&self, x: f32, y: f32, r: f32) -> bool {
        let n = (r * CELLS as f32).ceil() as i32;
        let room = self.pools.room(Stuff::Ice);
        (-n..=n).any(|j| (-n..=n).any(|i| self.frosts(x, y, r, i, j).is_some_and(|c| c.2.row().warmth.freezes.is_some() && (room || !c.3))))
    }
    /// How warm it is for something that lies on the floor here.
    pub(crate) fn about(&self, x: f32, y: f32) -> f32 {
        let fires = self.fires.iter().filter(|f| f.heat > 0.35).map(|f| (f.x as f32 + 0.5, f.y as f32 + 0.5, 1.));
        // What hangs under the roof warms the roof.
        let lamps = self.lights.iter().filter(|l| matches!(l.kind, LightKind::Brazier | LightKind::Torch) && l.h < 2.).map(|l| (l.x, l.y, crate::tuning::heat::COALS));
        self.sky_air(x, y) + crate::icehouse::air(self, x, y) + crate::caldera::air(self, x, y) + self.gathered_warms(x, y) + fires.chain(lamps).map(|(fx, fy, k)| ((fx - x).hypotenuse(fy - y), k)).filter(|d| d.0 < THAWS).map(|(d, k)| HEARTH * k / (1. + 2. * d * d)).fold(0., Alike::larger)
    }
    /// Ice within `r` of a point comes apart. What lay on the floor flies as grains and lies there again, all of it; what was a skin
    /// over standing water is water. Says whether there was any.
    pub(crate) fn shatter(&mut self, x: f32, y: f32, r: f32) -> bool {
        let breaks = |s: Stuff| s.row().warmth.melts.is_some();
        let lake = self.ice_struck(x, y, r) | self.icefall_struck(x, y, r);
        if self.pools.cells.is_empty() { return lake; }
        let mut hit: Vec<u32> = self.pools.cells.iter().filter(|c| breaks(c.stuff)).filter(|c| { let p = self.pools.spot(c.at); (p.0 - x).hypotenuse(p.1 - y) < r }).map(|c| c.at).collect();
        if hit.is_empty() { return lake; }
        hit.sort_unstable();
        let mut many = 0;
        for at in hit {
            let (cx, cy) = self.pools.spot(at);
            let deep = self.pools.at(cx, cy).map_or(0., |p| p.1);
            let over = self.watery(cx, cy);
            let n = if over { 0 } else { (deep / DROP) as u32 };
            if let Some(s) = self.pools.at(cx, cy) { self.codex_saw(s.0, crate::codex::Trait::Blade, cx, cy); }
            let c = self.pools.lift(at, if over { deep } else { n as f32 * DROP });
            many += n.max(1);
            let a = (cy - y).arctangent2(cx - x);
            for k in 0..n {
                let (u, v) = (self.pools.whim(cx + k as f32, cy), self.pools.whim(cx, cy + k as f32));
                let (a, s) = (a + (u - 0.5) * 1.6, 0.6 + 1.6 * v);
                self.free(Grain::dust(cx, cy, 0.06, (a.cosine() * s, a.sine() * s, 1.2 + 1.4 * u), c, c.row().flow.map_or([200; 3], |f| f.rgb)));
            }
        }
        self.emit(Ev::IceBreaks, x, y, many as f32);
        self.noise(x, y, crate::tuning::noise::SPLASH, true);
        true
    }
}
