//! What running water does to whatever is in it: it carries along what is light, washes away what is spilt, puts out what
//! burns, and makes a crust of slag that is a dam. It asks what a thing is made of, what it weighs, and how deep and fast the
//! water is there (`crate::stream`), and never what the thing is called.
//!
//! What is poured in is no pool: it is so much of a stuff on its way from tile to tile, `Streams::adrift`. Oil keeps, and can
//! burn as it goes; what mixes with water is thinner with every tile, and soon nothing.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::flow::Why;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, stream::*, flow::CRUST as CLINKER, wet::CELLS};
use gem_matter::bank::{meet, runs};
use crate::ether::Mind;
use gem_matter::{Meet, Stuff};

/// So much of something in the water.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Adrift { pub stuff: Stuff, pub much: f32, /// Which reach, and how far along it, 0 to 1.
    pub on: u32, pub along: f32, /// It burns as it goes.
    pub lit: bool }
impl Adrift {
    pub(crate) fn floats(&self) -> bool { matches!(meet(self.stuff, Stuff::Water), Some((Meet::Float, true))) }
}
crate::pack::pack!(Adrift { stuff, much, on, along, lit });

impl World {
    /// Water that stands or runs, whatever may lie on top of it.
    pub fn watery(&self, x: f32, y: f32) -> bool { self.floor.tile(x, y) == Tile::Water || self.stream_deep(x, y) > 0. }
    /// How fast what floats there goes, in tiles a second. Shallow water has less of a hold on things.
    pub fn current(&self, x: f32, y: f32) -> (f32, f32) {
        let Some(r) = self.streams.at(&self.floor, x, y) else { return (0., 0.) };
        let v = r.speed * ((r.z - r.bed) / STANDS).smaller(1.);
        let mut v = (r.dir.0 * v, r.dir.1 * v);
        // Where a fall comes down it goes away from there on both sides, and what is behind that back to the rock.
        if r.pool { for l in self.streams.falls.iter().filter(|l| l.drop() > VEILS && (l.foot - r.z).abs() < LEVEL) {
            let (dx, dy) = (x - l.x, y - l.y);
            let out = dx * l.dir.0 + dy * l.dir.1 - l.throw;
            if (dx * l.dir.1 - dy * l.dir.0).abs() > 0.5 || out.abs() > BOILS_OUT { continue; }
            let k = BOILS * l.open_share() * (1. - out.abs() / BOILS_OUT) * if out < 0. { -0.5 } else { 1. };
            v = (v.0 + l.dir.0 * k, v.1 + l.dir.1 * k);
        } }
        v
    }
    /// How much of a hold the ground gives whoever stands in it, up to the neck: 1 is none.
    fn borne(&self, x: f32, y: f32) -> f32 { TUGS + (1. - TUGS) * ((self.stream_deep(x, y) - WAIST) / WAIST).clamp(0., 1.) * 0.7 }
    /// How long what is adrift on a tile would burn there.
    pub(crate) fn adrift_fuel(&self, x: f32, y: f32) -> f32 {
        if self.streams.adrift.is_empty() { return 0.; }
        let at = self.floor.idx(x, y) as u32;
        let much: f32 = self.streams.adrift.iter().filter(|a| { let r = &self.streams.reaches[a.on as usize]; r.at == at && !r.top }).map(|a| a.stuff.row().flow.map_or(0., |f| f.fuel) * a.much).sum();
        if much > 0. { much.clamp(0.3, SLICK_BURNS) } else { 0. }
    }
    /// Something is poured into running water. Says what is left over, which is nothing but where a crust has filled the place.
    pub(crate) fn stream_drinks(&mut self, s: Stuff, x: f32, y: f32, much: f32) -> f32 {
        let Some(on) = self.streams.place(&self.floor, x, y) else { return much };
        if let Some((Meet::Set(into), true)) = meet(s, Stuff::Water) {
            let from = self.pools.cell(x, y);
            let mut cells: Vec<u32> = self.pools.tile(x.floor() as i32, y.floor() as i32).filter(|c| self.pools.place(*c).is_none()).collect();
            cells.sort_by_key(|c| { let k = |a: u32| (a as i32 % self.pools.w, a as i32 / self.pools.w); let (a, b) = (k(*c), k(from)); ((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2), *c) });
            let most = CLINKER.row().flow.map_or(0., |f| f.stands);
            let mut left = much;
            for c in cells {
                if left < 1e-4 { break; }
                let n = left.smaller(most);
                if !self.pools.put(c, CLINKER, n) { break; }
                self.pools.run.came(CLINKER, n);
                self.pools.run.went(s, n, Why::Set);
                self.set_hard(c, into);
                left -= n;
            }
            self.came(s, Stuff::Water, x, y);
            return left;
        }
        self.pools.run.went(s, much, Why::Sunk);
        if s != Stuff::Water {
            match self.streams.adrift.iter_mut().find(|a| a.on == on && a.stuff == s) {
                Some(a) => a.much += much,
                None => if self.streams.adrift.len() < ADRIFT { self.streams.adrift.push(Adrift { stuff: s, much, on, along: 0., lit: false }); }
            }
        }
        0.
    }

    pub(crate) fn torrent_step(&mut self) {
        if self.streams.reaches.is_empty() { return; }
        self.torrent_pulls();
        if self.streams.beat() % BEAT != 0 { return; }
        // What the water has come to is in it now.
        for i in (0..self.pools.cells.len()).rev() {
            let Some(c) = self.pools.cells.get(i).copied() else { continue };
            let (x, y) = self.pools.spot(c.at);
            if runs(c.stuff) == 0. || self.stream_deep(x, y) <= 0. { continue; }
            let c = self.pools.take(i);
            for (s, much) in [Some((c.stuff, c.deep)), c.under].into_iter().flatten() { let left = self.stream_drinks(s, x, y, much); self.pools.run.went(s, left, Why::Lost); }
        }
        self.torrent_drifts();
        let mut out = vec![];
        for f in &self.fires { let (x, y) = (f.x as f32 + 0.5, f.y as f32 + 0.5); if self.stream_deep(x, y) > 0. && self.adrift_fuel(x, y) <= 0. { out.push((f.x, f.y)); } }
        for (x, y) in out {
            if let Some(f) = self.fires.iter_mut().find(|f| (f.x, f.y) == (x, y)) { f.fuel = 0.; }
            self.sim.doused.push((x, y));
            self.steam(x as f32 + 0.5, y as f32 + 0.5);
        }
    }

    /// Everything adrift, a little further down.
    fn torrent_drifts(&mut self) {
        let secs = BEAT as f32 * DT;
        let mut all = std::mem::take(&mut self.streams.adrift);
        all.retain_mut(|a| {
            let r = self.streams.reaches[a.on as usize];
            let (x, y) = ((r.at as i32 % self.floor.w) as f32 + 0.5, (r.at as i32 / self.floor.w) as f32 + 0.5);
            let fuel = a.stuff.row().flow.map_or(0., |f| f.fuel);
            a.lit |= fuel > 0. && !r.top && self.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == (x as i32, y as i32));
            if a.lit { a.much -= SLICK_USES * secs; }
            let floats = a.floats();
            // The shaft takes whole drops. Leave the remainder in the stream until there is enough to fall.
            if floats && !r.top && r.to.is_none() && (self.floor.floor_hole(r.at as usize) || self.floor.shaft_port(r.at as usize, false).is_some()) {
                return a.much > 0.;
            }
            a.along += r.speed * secs;
            if a.along >= 1. {
                a.along -= 1.;
                match r.to { Some(to) => a.on = to, None => a.much = 0. }
                // What floats keeps together; what mixes is thinner every time.
                a.much *= if floats { KEEPS } else { MIXES };
            }
            a.much > 0.02
        });
        all.sort_by_key(|a| (a.on, a.stuff as usize));
        all.dedup_by(|b, a| { let one = (a.on, a.stuff) == (b.on, b.stuff); if one { a.much += b.much; a.lit |= b.lit; } one });
        self.streams.adrift = all;
        for k in 0..self.streams.adrift.len() {
            let a = self.streams.adrift[k];
            let r = self.streams.reaches[a.on as usize];
            if a.lit && !r.top { self.ignite((r.at as i32 % self.floor.w) as f32 + 0.5, (r.at as i32 / self.floor.w) as f32 + 0.5, 0.); }
        }
    }

    /// Whoever and whatever is in it goes along, the lighter the faster.
    fn torrent_pulls(&mut self) {
        let hold = |weighs: f32| (CARRIES / weighs.larger(1.)).smaller(1.);
        self.each(|w| {
            let (x, y) = (w.player.x, w.player.y);
            if w.wades(x, y) {
                let (v, z) = (w.current(x, y), w.player.z);
                // Right under a heavy fall there is no standing: it beats whoever is there down into its hole and out of it.
                let beaten = w.streams.falls.iter().any(|l| { let (dx, dy) = (x - l.x, y - l.y); l.weighs() > BEATS && z < l.lip - 1. && (dx * l.dir.0 + dy * l.dir.1 - l.throw).abs() < 0.45 && (dx * l.dir.1 - dy * l.dir.0).abs() < 0.5 });
                if beaten { w.sim.reels_until = w.sim.reels_until.larger(w.time + 0.25); w.player.vz = 0.; w.player.blade_lit_until = 0.; }
                if !beaten && (w.player.motion.swim || w.player.climbing() || w.player.vz != 0.) { return; }
                let by = if beaten { 1. } else { w.borne(x, y) } * DT;
                (w.player.x, w.player.y, _) = crate::nav::slide(&w.floor, x, y, v.0 * by, v.1 * by, crate::tuning::PLAYER_R, &w.sim.walk); }
        });
        // Nobody is borne off either while a floor waits for its door to be opened.
        let waits = self.landing_waits();
        for k in 0..self.mobs.len() {
            let m = &self.mobs[k];
            let (x, y) = (m.x, m.y);
            if waits || m.gone || m.rooted() || m.h > 0.4 || !self.wades(x, y) { continue; }
            let f = m.figure();
            let weighs = if m.body.skin.is_empty() { gem_matter::plan(f).slots.iter().map(|s| s.stuff.weighs()).sum::<f32>() } else { crate::shards::weight(f, &m.body) };
            let (v, by) = (self.current(x, y), hold(weighs) * DT);
            if by * v.0.hypotenuse(v.1) < 1e-4 { continue; }
            let to = crate::nav::slide(&self.floor, x, y, v.0 * by, v.1 * by, 0.25, &self.sim.walk);
            (self.mobs[k].x, self.mobs[k].y) = (to.0, to.1);
        }
        if self.streams.beat() % BEAT != 0 { return; }
        let secs = BEAT as f32 * DT;
        for k in 0..self.grains.len() {
            let g = &self.grains[k];
            if g.mind != Mind::Lie || g.iron || g.stuff.row().ball >= 2. || g.stuff.row().flow.is_some() || !self.wades(g.x, g.y) { continue; }
            let v = self.current(g.x, g.y);
            // Not all of it at the same pace.
            let way = secs * (0.7 + 0.3 * crate::wet::whim(k as u32));
            let (nx, ny) = (g.x + v.0 * way, g.y + v.1 * way);
            if self.shut(nx, ny, 0.) { continue; }
            self.lift(k);
            (self.grains[k].x, self.grains[k].y) = (nx, ny);
            self.settle(k);
        }
    }
}
const _: () = assert!(CELLS == 4);

#[cfg(test)]
mod tests {
    use crate::{Input, World};

    #[test]
    fn whoever_stands_in_it_leaves_no_scent() {
        let far = |bank: bool| {
            let mut w = World::lab_falls(1);
            w.mobs.clear();
            let r = *w.streams.reaches.iter().filter(|r| !r.pool && !r.top).nth(2).expect("a brook");
            (w.player.x, w.player.y) = if bank { (12.5, 18.5) } else { ((r.at as i32 % w.floor.w) as f32 + 0.5, (r.at as i32 / w.floor.w) as f32 + 0.5) };
            for _ in 0..300 { w.step(&Input::default()); }
            w.sim.scent.reach()
        };
        let (bank, brook) = (far(true), far(false));
        assert!(bank > 1. && brook < 0.1, "{bank} and {brook}");
    }
}
