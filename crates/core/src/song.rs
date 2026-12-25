//! Who sings out of doors, and when they stop. A bird sits in a living tree, has its own hour to begin and its own song, and says
//! it again and again. It is silent while rain falls on its tree, in cold and hard wind, after thunder, near a loud noise, and while anybody goes about
//! under its tree: so a wood that has gone quiet on one side says that somebody is there. No throw of the run's dice is in it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::green::is_tree;
use crate::sky::Sky;
use crate::state::*;
use crate::tuning::song::*;
use crate::wet::whim;

/// Trees whose bird has been put up, by tile, and the step at which each begins again.
#[derive(Clone, Debug, Default)]
pub struct Songs { pub hushed: Vec<(u32, u32)> }
crate::pack::pack!(Songs { hushed });

/// From 0 at `a` to 1 at `b`.
fn over(a: f32, b: f32, x: f32) -> f32 { ((x - a) / (b - a)).clamp(0., 1.) }

/// How likely one is to say what it has to say, by the hour: `own` 0 to 1 is who is up first and who last to bed.
pub fn likes(hour: f32, own: f32) -> f32 {
    let (up, down) = (DAWN.0 + (DAWN.1 - DAWN.0) * own, DUSK.1 - (DUSK.1 - DUSK.0) * own);
    let first = over(up - 0.2, up + 0.2, hour) * (1. - over(LULL.0, LULL.1, hour));
    let last = over(DUSK.0 - 2., DUSK.0, hour);
    first.larger(last * EVENING).larger(NOON) * over(up - 0.2, up + 0.2, hour) * (1. - over(down - 0.2, down + 0.2, hour))
}
/// And by the weather: nothing sings in the cold, in a wind that drowns it, or while rain or snow `falls` on its own tree.
pub fn fair(s: &Sky, falls: f32) -> f32 { (1. - 2.5 * falls).larger(0.) * over(COLD.0, COLD.1, s.warm) * (1. - over(GALE.0, GALE.1, s.wind)) }

impl World {
    pub(crate) fn song_step(&mut self) {
        if !self.sky.on { return; }
        let beat = self.sim.beat;
        // A shot is heard by them too, and thunder by all of them.
        let loud: Vec<(f32, f32, f32)> = self.sim.noises.iter().filter(|n| n.r >= FRIGHTS).map(|n| (n.x, n.y, n.r)).chain((self.sky.flash > 0.9).then_some((self.player.x, self.player.y, FAR))).collect();
        if loud.is_empty() && !beat.is_multiple_of(TICK) { return; }
        let p = (self.player.x, self.player.y);
        let about: Vec<(f32, f32)> = self.mobs.iter().filter(|m| !m.gone && m.moving).map(|m| (m.x, m.y)).chain((self.player.x != self.player.px || self.player.y != self.player.py).then_some(p)).collect();
        let mut hushed = std::mem::take(&mut self.sim.songs.hushed);
        hushed.retain(|h| h.1 > beat);
        for k in 0..self.floor.things.len() {
            let t = &self.floor.things[k];
            if t.gone || !is_tree(t.kind) || (t.x - p.0).hypotenuse(t.y - p.1) > FAR { continue; }
            let (x, y, at) = (t.x, t.y, self.floor.idx(t.x, t.y) as u32);
            let own = |salt: u32| whim(at ^ salt.wrapping_mul(0x01f1_23bb));
            let owl = own(1) > 1. - OWLS;
            if !owl && own(1) >= BIRDS { continue; }
            let near = |q: &(f32, f32), r: f32| (q.0 - x).hypotenuse(q.1 - y) < r;
            if about.iter().any(|q| near(q, UNDER)) || loud.iter().any(|n| near(&(n.0, n.1), n.2)) {
                let until = beat + ((QUIET.0 + (QUIET.1 - QUIET.0) * own(2)) * 60.) as u32;
                match hushed.iter_mut().find(|h| h.0 == at) { Some(h) => h.1 = until, None => hushed.push((at, until)) }
                continue;
            }
            if !beat.is_multiple_of(TICK) || hushed.iter().any(|h| h.0 == at) { continue; }
            let every = ((EVERY.0 + (EVERY.1 - EVERY.0) * own(3)) * if owl { 3. } else { 1. } * 60.) as u32 / TICK;
            let turn = beat / TICK + (own(4) * every as f32) as u32;
            let (nth, off) = (turn / every, turn % every);
            // Never quite on the beat.
            if off != (whim(at ^ nth.wrapping_mul(977)) * 0.4 * every as f32) as u32 { continue; }
            let likes = if owl { self.sky.night() as u8 as f32 } else { likes(self.sky.hour, own(5)) };
            if whim(at ^ nth.wrapping_mul(1409)) >= likes * fair(&self.sky, self.falls_on(x, y)) { continue; }
            let song = if owl { OWL } else { (own(6) * OWL as f32) as u8 };
            self.events.push(Event { kind: Ev::Sings, x, y, h: PERCH, n: song as f32, cells: (own(7) * 63.) as u64 | ((nth & 3) as u64) << 6, mob: None });
        }
        self.sim.songs.hushed = hushed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MobKind;
    use crate::sky::Weather;

    fn morning() -> World { let mut w = World::lab_land(7); w.sky.fix(Some(Weather { hour: 6.5, warm: 12., wind: 1., ..Default::default() })); w }
    /// What is sung in so many seconds, and where.
    fn sung(w: &mut World, secs: f32) -> Vec<Event> {
        let mut out = vec![];
        for _ in 0..(secs * 60.) as usize { w.events.clear(); w.mobs.clear(); w.step(&Input::default()); out.extend(w.events.iter().filter(|e| e.kind == Ev::Sings)); }
        out
    }

    #[test]
    fn every_song_comes_out_of_a_living_tree_and_is_that_trees_own() {
        let mut w = morning();
        let all = sung(&mut w, 60.);
        assert!(all.len() > 6, "{} in a minute", all.len());
        for e in &all {
            assert!(w.floor.things.iter().any(|t| !t.gone && is_tree(t.kind) && (t.x, t.y) == (e.x, e.y)));
            assert!(all.iter().filter(|o| (o.x, o.y) == (e.x, e.y)).all(|o| o.n == e.n && o.cells & 63 == e.cells & 63));
        }
        // A tree that is gone has nobody in it.
        let (x, y) = (all[0].x, all[0].y);
        for t in &mut w.floor.things { if (t.x, t.y) == (x, y) { t.gone = true; } }
        assert!(sung(&mut w, 60.).iter().all(|e| (e.x, e.y) != (x, y)));
    }
    #[test]
    fn they_begin_one_after_another_and_are_silent_by_night_and_in_the_wet() {
        let up = |hour: f32| (0..20).filter(|k| likes(hour, *k as f32 / 20.) > 0.).count();
        assert!(up(4.) == 0 && up(5.2) > 0 && up(5.2) < 20 && up(8.) == 20 && up(13.) == 20 && up(23.) == 0, "{} {} {}", up(5.2), up(8.), up(13.));
        assert!(likes(6.5, 0.5) > 2. * likes(13., 0.5));
        for sky in [Weather { hour: 6.5, warm: 0., ..Default::default() }, Weather { hour: 6.5, warm: 12., wind: 9., ..Default::default() }] {
            let mut w = morning();
            w.sky.fix(Some(sky));
            assert!(sung(&mut w, 30.).is_empty());
        }
        // A shower silences the trees it falls on, and no others.
        let mut w = morning();
        let dry = sung(&mut w, 60.).len();
        w.sky.fix(Some(Weather { hour: 6.5, warm: 12., cloud: 1., rain: 0.65, wind: 1., ..Default::default() }));
        let mut wet = 0;
        for _ in 0..60 * 60 {
            w.events.clear(); w.mobs.clear(); w.step(&Input::default());
            for e in w.events.iter().filter(|e| e.kind == Ev::Sings) { wet += 1; assert!(w.falls_on(e.x, e.y) < 0.4, "one sings in the rain"); }
        }
        assert!(wet * 2 < dry, "{wet} of {dry}");
    }
    /// Whoever listens learns that somebody is there; and a shot silences more than a step does.
    #[test]
    fn a_tree_falls_silent_when_somebody_goes_under_it_or_shoots() {
        let mut w = morning();
        let first = sung(&mut w, 40.);
        let of = |all: &[Event], x: f32, y: f32| all.iter().filter(|e| (e.x, e.y) == (x, y)).count();
        let e = first.iter().max_by_key(|e| of(&first, e.x, e.y)).expect("one sings");
        assert!(of(&first, e.x, e.y) >= 2);
        let id = w.lab_beast(MobKind::Husk, e.x + 1.2, e.y);
        let at = w.sim.beat;
        for k in 0..60 * 20 {
            // It walks to and fro under the tree.
            for m in w.mobs.iter_mut().filter(|m| m.id == id) { (m.x, m.y, m.moving) = (e.x + 1.2 + 0.3 * (k as f32 * 0.05).sine(), e.y, true); }
            w.mobs.retain(|m| m.id == id);
            w.events.clear();
            w.song_step();
            w.sim.beat += 1;
            assert_eq!(of(&w.events, e.x, e.y), 0, "it sang over somebody's head after {k} steps");
        }
        assert!(w.sim.beat > at);
        // Nobody goes there any more: after a while it begins again.
        w.mobs.clear();
        assert!(of(&sung(&mut w, 60.), e.x, e.y) > 0);
        w.noise(w.player.x, w.player.y, 30., true);
        w.song_step();
        let quiet = w.sim.songs.hushed.len();
        assert!(quiet > 3, "{quiet}");
        assert!(sung(&mut w, QUIET.0 - 1.).iter().all(|s| (s.x - w.player.x).hypotenuse(s.y - w.player.y) >= 30.));
    }
}
