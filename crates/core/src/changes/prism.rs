//! Crystal that grows plates out of loose ether, and cracks at a loud noise.
//!
//! It has no way of its own to take ether in. Loose grains creep home and climb onto whoever has a place for them
//! (`Body::takes`, `World::join`); a worn place on one of these is a place for any of them, and what sets there is crystal. All
//! that is added here is that those close by do not lie as long, and that one plate is finished before the next is begun.
//! Whatever keeps grains from creeping (light, eyes, Draw) therefore starves it, without a word about that in this file.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Cut, Mind, lean};
use crate::state::*;
use crate::tuning::changes::prism::*;
use gem_matter::{Figure, anatomy, plan};
use std::sync::OnceLock;

/// The plates of a blueprint, in the order they grow, and the places in each: what is worn and hangs together.
fn plates(f: Figure) -> &'static [Vec<usize>] {
    static ALL: [OnceLock<Vec<Vec<usize>>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let p = plan(f);
        let mut seen: Vec<bool> = p.slots.iter().map(|s| !s.worn).collect();
        let mut all = vec![];
        for from in 0..p.slots.len() {
            if std::mem::replace(&mut seen[from], true) { continue; }
            let (mut plate, mut k) = (vec![from], 0);
            while k < plate.len() { for &j in &p.near[plate[k]] { if seen.get(j as usize) == Some(&false) { seen[j as usize] = true; plate.push(j as usize); } } k += 1; }
            all.push(plate);
        }
        all.sort_by_key(|q| q.iter().map(|i| p.slots[*i].part).min());
        all
    })
}
fn held(b: &Body, plate: &[usize]) -> usize { plate.iter().filter(|i| b.skin[**i].held).count() }

impl Mob {
    /// How light on its feet what it wears leaves it: 1 with nothing on.
    pub(crate) fn prism_light(&self) -> f32 { if anatomy(self.figure()).plates { 1. - HEAVY * self.armour() } else { 1. } }
    /// How many of its plates are there, more or less whole.
    pub fn plates(&self) -> usize { if self.body.skin.is_empty() { return 0; } plates(self.figure()).iter().filter(|p| held(&self.body, p) * 2 > p.len()).count() }
    /// How many of them are whole, and how many only begun or broken.
    pub fn plates_full(&self) -> (usize, usize) { plates(self.figure()).iter().map(|p| (held(&self.body, p), p.len())).fold((0, 0), |a, (n, of)| (a.0 + (n == of) as usize, a.1 + (n > 0 && n < of) as usize)) }
    /// A grain climbs on where `i` is. If that is a worn place, it goes to the edge of the plate that is growing instead: the one
    /// there is most of already.
    pub(crate) fn prism_seat(&self, i: usize) -> usize {
        let p = plan(self.figure());
        if !anatomy(self.figure()).plates || !p.slots[i].worn { return i; }
        let b = &self.body;
        let share = |r: &[usize]| held(b, r) as f32 / r.len() as f32;
        // Of two as far along, the first.
        let Some(plate) = plates(self.figure()).iter().filter(|r| share(r) < 1.).reduce(|a, r| if share(r) > share(a) { r } else { a }) else { return i };
        plate.iter().rev().copied().filter(|k| !b.skin[*k].held).max_by_key(|k| p.near[*k].iter().filter(|j| b.skin.get(**j as usize).is_some_and(|s| s.held)).count()).unwrap_or(i)
    }
    /// It starts with a few of its plates. The others were never there, and what they would have been worth is in the rest of it.
    fn prism_dress(&mut self) {
        if !self.body.skin.is_empty() { return; }
        let f = self.figure();
        self.body = Body::of(f, true, self.body.rev);
        let worth = |b: &Body| b.skin.iter().filter(|s| s.held).map(|s| s.worth).sum::<f32>();
        let all = worth(&self.body);
        for &i in plates(f).iter().skip(STARTS_WITH).flatten() { self.body.drop(&plan(f).slots[i], i); }
        let k = all / worth(&self.body);
        for s in &mut self.body.skin { s.worth *= k; }
    }
}

impl World {
    /// What has climbed into a worn place is crystal now, and bright where it has just set.
    pub(crate) fn prism_sets(&mut self, m: &mut Mob, i: usize) {
        let f = m.figure();
        let s = &plan(f).slots[i];
        if !anatomy(f).plates || !s.worn { return; }
        // Breaking it again is no way to turn blood into gems.
        if m.body.skin[i].stuff != s.stuff { self.sim.owing[s.stuff as usize] += 1; }
        m.body.skin[i].glow = 255;
        m.body.becomes(i, s.stuff, s.rgb);
        if plates(f).iter().find(|p| p.contains(&i)).is_some_and(|p| held(&m.body, p) == p.len()) { self.being_says(m, GROWN); }
    }

    pub(super) fn prism_step(&mut self, m: &mut Mob) {
        m.prism_dress();
        // It does not fight for its plates, and so does not run for the want of them.
        m.wits.wore = 0.;
        let f = m.figure();
        for &i in plates(f).iter().flatten() {
            let (glow, rests) = (m.body.skin[i].glow, lean(f).skin[i].glow);
            if m.body.skin[i].held && glow > rests { let s = m.body.skin[i]; m.body.skin[i].glow = glow.saturating_sub(DIMS).larger(rests); m.body.becomes(i, s.stuff, s.rgb); }
        }
        if self.time < m.wits.turn.grows_at || m.body.worn == m.body.clad || m.mode == Mode::Stagger { return; }
        let mut n = 0;
        for k in 0..self.grains.len() {
            let g = &self.grains[k];
            if g.mind != Mind::Lie || g.worth <= 0. || g.pinned || g.iron || g.t < LIES || (g.x - m.x).abs() > DRAWS || (g.x - m.x).hypotenuse(g.y - m.y) > DRAWS || self.growth_holds(g.x, g.y) { continue; }
            self.lift(k);
            (self.grains[k].mind, self.grains[k].t) = (Mind::Creep, 0.);
            n += 1;
            if n == AT_ONCE { break; }
        }
    }

    /// What is loud enough where it stands goes through it: a plate comes off for that, two for the worst of it. It asks how loud
    /// and how near, and never what it was.
    pub(super) fn prism_hears(&mut self, m: &mut Mob, n: &crate::sim::Noise, d: f32) -> bool {
        let loud = n.r - FADES * d;
        if loud < CRACKS || self.time < m.wits.turn.cracks_at { return false; }
        m.prism_dress();
        m.wits.turn.cracks_at = self.time + CRACKS_EVERY;
        m.wits.turn.grows_at = self.time + SHAKEN;
        let f = m.figure();
        let mut bare = true;
        for _ in 0..if loud >= SHATTERS { 2 } else { 1 } {
            // The last it grew goes first.
            let Some(plate) = plates(f).iter().filter(|r| held(&m.body, r) > 0).max_by_key(|r| held(&m.body, r) * 2 > r.len()) else { break };
            bare = false;
            self.prism_sheds(m, plate);
        }
        self.being_says(m, crate::beings::OWN);
        m.reel(if bare { REELS_BARE } else { REELS });
        true
    }

    /// All that is left of a plate comes off it, outwards.
    fn prism_sheds(&mut self, m: &mut Mob, plate: &[usize]) {
        let p = plan(m.figure());
        let mut pose = std::mem::take(&mut self.sim.pose);
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
        let to = self.within(m.x, m.y);
        for &i in plate {
            if !m.body.skin[i].held { continue; }
            let (s, at) = (m.body.drop(&p.slots[i], i), pose[p.slots[i].part as usize].put(p.slots[i].at));
            let (dx, dy, k) = (at.0 - m.x, at.1 - m.y, gem_matter::hash(i as u32));
            let (x, y) = self.home(at.0, at.1, at.2, to);
            self.free(s.loose(x, y, at.2, (dx * (2. + 4. * k), dy * (2. + 4. * k), 0.5 + 1.8 * k), false));
        }
        self.sim.pose = pose;
    }

    /// A plate that is cracked half through, or only begun, does not bear another blow, wherever that lands.
    pub(super) fn prism_struck(&mut self, m: &mut Mob, damage: i32, cut: &Cut) -> bool {
        m.prism_dress();
        if damage > 0 && !matches!(cut, Cut::None) { for p in plates(m.figure()) { if (held(&m.body, p) as f32) < p.len() as f32 * BEARS { self.prism_sheds(m, p); } } }
        m.wits.turn.grows_at = m.wits.turn.grows_at.larger(self.time + STUNG);
        false
    }
    /// A plate has stopped a blow, or most of one, and everybody hears it.
    pub(crate) fn prism_rings(&mut self, f: Figure, at: gem_matter::V, stopped: f32, who: Option<(crate::map::MobKind, u32)>) {
        let Some((n, (kind, _))) = who.and_then(|w| Some((crate::beings::nature(w.0)?, w))) else { return };
        if !anatomy(f).plates || stopped < RINGS_FROM { return; }
        self.events.push(Event { kind: n.voice, x: at.0, y: at.1, h: at.2, n: RINGS, cells: 0, mob: Some(kind) });
        self.noise(at.0, at.1, RING_HEARD, true);
    }

    /// Ether out of a gun is ether: it goes to where the plates are, `worth` of it. The noise of that shot goes the same way.
    /// Says whether there is anything of the kind here to drink it.
    pub(crate) fn prism_feeds(&mut self, m: &mut Mob, worth: f32) -> bool {
        let f = m.figure();
        if !anatomy(f).plates || m.mode == Mode::Dead { return false; }
        let until = self.time + CRACKS_EVERY;
        // In the wet it comes twice.
        if m.wits.turn.cracks_at == until { return true; }
        m.prism_dress();
        m.wits.turn.cracks_at = until;
        let p = plan(f);
        let n = ((m.body.clad - m.body.worn) as usize).smaller(FEEDS);
        for _ in 0..n {
            let Some(any) = plates(f).iter().flatten().copied().find(|i| !m.body.skin[*i].held) else { break };
            let i = m.prism_seat(any);
            let s = &p.slots[i];
            m.body.put(p, i, crate::ether::Skin { worth: worth / n as f32, ..lean(f).skin[i] });
            self.sim.owing[s.stuff as usize] += 1;
        }
        // With no room left for it, it is in all of it.
        if n == 0 && let Some(s) = m.body.skin.iter_mut().find(|s| s.held) { s.worth += worth; }
        for &i in plates(f).iter().flatten() { if m.body.skin[i].held { let s = m.body.skin[i]; m.body.skin[i].glow = 255; m.body.becomes(i, s.stuff, s.rgb); } }
        self.being_says(m, GROWN);
        self.say("The crystal drinks the charge, and grows by it.");
        true
    }
    /// A ball that is nothing but ether does it no harm.
    pub(crate) fn prism_drinks(&self, m: &Mob) -> bool { anatomy(m.figure()).plates }
}
