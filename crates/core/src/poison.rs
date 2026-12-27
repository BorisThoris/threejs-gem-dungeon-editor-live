//! Poison in the blood, and balm. How a creature or the player comes by it, what it does there, and how it goes on: into what
//! they bleed, and into whoever eats of them. Pools of it are `wet`'s like any other, and its fumes are `smoke`'s.
//!
//! There is only ever as much of either as came out of a jar or a carrier: it is counted in full cells wherever it is, on the
//! floor, on a blade or in somebody, and what goes into the one comes out of the other.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Cut, Grain, lean, parts};
use crate::state::*;
use crate::tuning::poison::*;
use crate::tuning::{DT, wet::DROP};
use gem_matter::bank::MEETINGS;
use gem_matter::{Figure, Meet, Stuff, Zone, anatomy, meet, plan, trial};
use std::sync::OnceLock;

/// Which stuffs do that to flesh, a bit for each. The bank is read once, when this is compiled.
const fn to_flesh(how: u8) -> u128 {
    let (mut is, mut i) = (0u128, 0);
    while i < MEETINGS.len() {
        let (a, b, m) = MEETINGS[i];
        if b as u8 == Stuff::Flesh as u8 && matches!((m, how), (Meet::Sicken, 0) | (Meet::Mend, 1)) { is |= 1 << a as u8; }
        i += 1;
    }
    is
}
const SICKENS: u128 = to_flesh(0);
const MENDS: u128 = to_flesh(1);
/// Whether flesh sickens of it, and whether it closes flesh. The lab may have it otherwise for now.
pub fn sickens(s: Stuff) -> bool { if trial::on() { meet(s, Stuff::Flesh) == Some((Meet::Sicken, true)) } else { SICKENS >> s as u8 & 1 > 0 } }
pub fn mends(s: Stuff) -> bool { if trial::on() { meet(s, Stuff::Flesh) == Some((Meet::Mend, true)) } else { MENDS >> s as u8 & 1 > 0 } }

impl Mob {
    /// Whether it lives, as far as poison and balm have to do with that, and has a body that can be ill: something runs in it
    /// that mixes with water as blood does, or it is flesh for a good part. Fat, oil, slag, water, iron and bones are past
    /// harming, and nobody is harmed by what they bleed.
    pub fn quick(&self) -> bool {
        static ALL: [OnceLock<bool>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
        let f = self.figure();
        // Kept for good, so it is the bank's own answer, whatever the lab is trying.
        let make = || { let _bank = trial::read(None); match anatomy(f).bleeds {
            Some(s) => !sickens(s) && meet(s, Stuff::Water) == Some((Meet::Foul, true)),
            None => { let own = plan(f).slots.iter().filter(|s| !s.worn); let (n, flesh) = own.fold((0, 0), |a, s| (a.0 + 1, a.1 + (s.stuff == Stuff::Flesh) as usize)); flesh * 4 > n }
        } };
        parts(self.kind) && match gem_matter::sheet::of(f) { Some(s) => *s.keep(5, make), None => *ALL[f as usize].get_or_init(make) }
    }
    /// How much of its speed is left to it.
    pub(crate) fn pace(&self) -> f32 { 1. - SLOWS * self.body.ill.smaller(MOST) }
    /// How open to it: 0 whole, 1 cut to pieces.
    fn gapes(&self) -> f32 { let b = &self.body; if b.skin.is_empty() { 0. } else { (b.leak / GAPES).larger(1. - b.left as f32 / b.skin.len() as f32).clamp(0., 1.) } }
    /// Something about it that balm would mend.
    fn ails(&self) -> bool {
        let (b, few) = (&self.body, self.body.skin.len() / 20);
        b.ill > 0.05 || b.leak >= 1. || self.hp < self.max_hp || self.gaps(few + 1).len() > few
    }
    /// What is missing of it that can grow back, from the edges of a wound inwards, and no further than `most` once the edges are
    /// told. What it wore or carried is iron and cloth, and lies somewhere.
    fn gaps(&self, most: usize) -> Vec<usize> {
        if self.whole() { return vec![]; }
        let (b, p) = (&self.body.skin, plan(self.figure()));
        let gap = |i: usize| !b[i].held && !p.slots[i].worn && p.slots[i].zone != Zone::Held;
        let mut gaps: Vec<usize> = (0..b.len()).filter(|&i| gap(i) && p.near[i].iter().any(|j| b.get(*j as usize).is_some_and(|s| s.held))).collect();
        let mut seen = vec![false; b.len()];
        for i in &gaps { seen[*i] = true; }
        let mut k = 0;
        while k < gaps.len() && gaps.len() < most { for j in p.near[gaps[k]].iter().map(|j| *j as usize).filter(|j| *j < b.len()) { if !seen[j] && gap(j) { seen[j] = true; gaps.push(j); } } k += 1; }
        gaps
    }
    /// New flesh in those places, and worth nothing: nobody is to be cut down twice for what they are made of.
    fn knit(&mut self, gaps: &[usize]) {
        let (f, p) = (self.figure(), plan(self.figure()));
        for &i in gaps { self.body.put(p, i, crate::ether::Skin { worth: 0., ..lean(f).skin[i] }); }
    }
    /// All the poison there is in it, which is then not in it any more: what it had taken, or what runs in it, and that once.
    pub(crate) fn poison_drawn(&mut self) -> f32 {
        let runs = !self.body.drawn && anatomy(self.figure()).bleeds.is_some_and(sickens);
        // A body nobody has touched is made anew at the first blow, and would forget this.
        if runs && self.body.skin.is_empty() { self.body = Body::of(self.figure(), true, self.body.rev); }
        self.body.drawn |= runs;
        (if runs { CARRIES } else { 0. }) + std::mem::take(&mut self.body.ill)
    }
}
impl Body {
    /// Some of the drops out of somebody ill are poison, the more the worse they are, and so much less of it is in them.
    pub(crate) fn drips(&mut self, blood: (Stuff, [u8; 3])) -> (Stuff, [u8; 3]) {
        if self.ill < DROP || (self.leak as i32 % 12) as f32 >= self.ill * OF_A_DOZEN { return blood; }
        self.ill -= DROP;
        (Stuff::Venom, violet())
    }
}
fn violet() -> [u8; 3] { Stuff::Venom.row().flow.map_or([0; 3], |f| f.rgb) }

impl World {
    /// How much poison there is to be stepped in at a point; `about`: anywhere on that tile. Whoever wants to know asks here.
    pub fn poison_at(&self, x: f32, y: f32, about: bool) -> f32 {
        if about { self.pools.on(x as i32, y as i32, sickens) } else { self.pools.bare_at(x, y, sickens) }
    }
    /// Takes up to so much of a stuff off the tile somebody stands on. Says how much it was.
    fn sips(&mut self, x: f32, y: f32, is: fn(Stuff) -> bool, much: f32) -> f32 { if much <= 0. { 0. } else { self.pools.drain(x as i32, y as i32, much, is).smaller(much) } }

    /// So much poison gets into a creature, if it can be harmed by it.
    pub(crate) fn poison_mob(&mut self, m: &mut Mob, much: f32) {
        if much <= 0. || m.mode == Mode::Dead || !m.quick() { return; }
        // A body nobody has touched is made anew at the first blow, and would forget this.
        if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
        let was = m.body.ill;
        m.body.ill = (was + much).smaller(MOST);
        if was <= 0. { self.came(Stuff::Venom, Stuff::Flesh, m.x, m.y); }
        if was < SHOWS && m.body.ill >= SHOWS { self.emit(Ev::Sicken, m.x, m.y, 0.); }
    }
    /// It has eaten here, and whatever poison lies about there goes down with it.
    pub(crate) fn poison_meal(&mut self, m: &mut Mob, x: f32, y: f32) {
        if self.poison_at(x, y, true) > 0. && m.quick() { let n = self.sips(x, y, sickens, SUPS.smaller(MOST - m.body.ill)); self.poison_mob(m, n); }
    }
    /// A jar of it has burst here: whoever is nearest has it all over them before it has run out.
    fn poison_splash(&mut self, x: f32, y: f32) {
        let near = |a: f32, b: f32| (a - x).hypotenuse(b - y) < SPLASHES;
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && m.h < 1. && near(m.x, m.y) && m.quick()) { let n = self.sips(x, y, sickens, SPLASH.smaller(MOST - m.body.ill)); self.poison_mob(m, n); }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        self.each(|w| { if near(w.player.x, w.player.y) && w.player.limbs.quick() { let n = w.sips(x, y, sickens, SPLASH_ME.smaller(MOST - w.player.ill)); w.poison_me(n, "a jar of poison that broke too near"); } });
    }
    /// One has died with it inside: it runs out where they lie, in whole drops, and what is less than one dries in them.
    pub(crate) fn poison_ends(&mut self, m: &mut Mob) {
        let n = (m.poison_drawn() / DROP + 1e-3) as usize;
        for k in 0..n { let a = k as f32 * 2.4; self.free(Grain::dust(m.x, m.y, m.h + 0.15, (a.cosine() * 0.5, a.sine() * 0.5, 0.6), Stuff::Venom, violet())); }
    }

    /// What illness and wounds make a creature do before anything else: stop and retch, and go to balm if it sees any. Says
    /// whether that is what it is doing.
    pub(crate) fn poison_rules(&mut self, m: &mut Mob) -> bool {
        if m.body.ill <= 0. && m.whole() && m.hp >= m.max_hp { return false; }
        if !m.walks() || m.h > 0.4 || m.burning() || !m.quick() || !matches!(m.mode, Mode::Wander | Mode::Seek | Mode::Chase | Mode::Idle | Mode::Flee | Mode::Carry) { return false; }
        if m.body.ill >= SHOWS {
            let u = (self.time + m.id as f32 * 0.37) % RETCH_EVERY;
            if u < DT { self.emit(Ev::Sicken, m.x, m.y, 0.); }
            if u < RETCHES { return true; }
        }
        if matches!(m.mode, Mode::Flee | Mode::Carry) { m.wits.balm = None; return false; }
        if self.sim.beat.wrapping_add(m.id * 7) % 15 == 0 { m.wits.balm = self.balm_near(m).filter(|_| m.ails()); }
        let Some(to) = m.wits.balm else { return false };
        // In it, it stays where it is.
        if self.pools.bare_at(m.x, m.y, mends) <= 0. { self.go(m, to, SEEKS, 0.18); }
        true
    }
    fn balm_near(&self, m: &Mob) -> Option<(f32, f32)> {
        let far = |p: &(f32, f32)| (p.0 - m.x).hypotenuse(p.1 - m.y);
        let mut all: Vec<(f32, f32)> = self.pools.cells.iter().filter(|c| mends(c.stuff)).map(|c| self.pools.spot(c.at)).filter(|p| far(p) < BALM_SEEN).collect();
        all.sort_by(|a, b| far(a).against(&far(b)));
        all.into_iter().step_by(3).take(12).find(|p| crate::mobs::open_line(&self.floor, m.feet_at(), *p, 0.18, &self.sim.walk))
    }

    pub(crate) fn poison_step(&mut self) {
        for (x, y) in std::mem::take(&mut self.sim.bursts) { self.poison_splash(x, y); }
        let beat = self.sim.beat;
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && parts(m.kind)) {
            if beat.wrapping_add(m.id * 7) % EVERY != 0 { continue; }
            let (foul, balm) = if m.h < 0.4 { (self.poison_at(m.x, m.y, false), self.pools.bare_at(m.x, m.y, mends)) } else { (0., 0.) };
            if m.body.ill <= 0. && foul <= 0. && balm <= 0. || !m.quick() { continue; }
            let (secs, thick) = (EVERY as f32 * DT, (foul / SEEN).smaller(1.));
            if foul > 0. { let n = self.sips(m.x, m.y, sickens, (TAKES * thick * (1. + GAPES_MORE * m.gapes()) * secs).smaller(MOST - m.body.ill)); self.poison_mob(m, n); }
            else if balm > 0. { self.balm_mob(m, secs); }
            if m.body.ill <= 0. { m.body.sick = m.body.sick.smaller(0.); continue; }
            m.body.sick += m.body.ill * HARMS * secs;
            m.body.ill = (m.body.ill - WEARS * secs).larger(0.);
            // It is the poison's deed and nobody's.
            if m.body.sick >= 1. { m.body.sick -= 1.; self.sim.wild = true; let a = m.face; self.wound(m, 1, a, 0., Cut::None); self.sim.wild = false; }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        self.each(|w| { w.poison_player(); });
    }
    /// It stands in balm: that is spent on the poison in it first, and then on what is missing of it.
    fn balm_mob(&mut self, m: &mut Mob, secs: f32) {
        let most = DRINKS * secs;
        if m.body.ill > 0. {
            let n = self.sips(m.x, m.y, mends, m.body.ill.smaller(most));
            m.body.ill = (m.body.ill - n).larger(0.);
            return self.came(Stuff::Balm, Stuff::Venom, m.x, m.y);
        }
        if !m.ails() { return; }
        let each = BODY / plan(m.figure()).slots.len() as f32;
        let mut gaps = m.gaps((most / each) as usize);
        let wants = if gaps.is_empty() { if m.body.leak >= 1. { DROP } else { (m.max_hp - m.hp).min(1) as f32 * HEALS } } else { gaps.len() as f32 * each };
        let n = self.sips(m.x, m.y, mends, wants.smaller(most));
        if n <= 0. { return; }
        m.body.leak = 0.;
        if gaps.is_empty() { m.body.sick -= n / HEALS; if m.body.sick <= -0.99 && m.hp < m.max_hp { m.body.sick = 0.; m.hp += 1; } }
        gaps.truncate((n / each).ceil() as usize);
        m.knit(&gaps);
        self.came(Stuff::Balm, Stuff::Flesh, m.x, m.y);
        if self.time >= self.sim.soothes_at { self.sim.soothes_at = self.time + 1.; self.emit(Ev::Soothe, m.x, m.y, 0.); }
    }

    // ------------------------------------------------------------ the player
    fn poison_player(&mut self) {
        let (x, y) = (self.player.x, self.player.y);
        let thick = (self.poison_at(x, y, false) / SEEN).smaller(1.);
        if thick > 0. && self.player.limbs.quick() { let n = self.sips(x, y, sickens, (STEEPS * thick * (1. + GAPES_MORE * self.open_wound()) * DT).smaller(MOST - self.player.ill)); if n > 0. { self.poison_me(n, "poison, a little at a time"); } }
        else if self.player.ill > 0. { let p = &mut self.player; p.ill = (p.ill - WEARS * DT).larger(0.); if self.doused_at(x, y) { self.player.ill = (self.player.ill - WASHES * DT).larger(0.); } }
        if self.pools.on(x as i32, y as i32, mends) > 0. {
            // From round about first, so that they go on standing in it. No more than there is a use for. Whoever is whole and well uses up none.
            let p = &self.player;
            let wants = (p.ill + if p.lives < p.max_lives { HEART - p.mends } else { 0. }).smaller(DRINKS * DT);
            let mut n = 0.;
            for k in (0..9).rev() { let (a, b) = (x + [0, 1, -1][k % 3] as f32, y + [0, 1, -1][k / 3] as f32); n += self.sips(a, b, mends, wants - n); }
            if n > 0. { self.soothe_me(n); }
        }
    }
    /// So much poison gets into the player. The one place where that is said: what it does to them hangs on it.
    pub(crate) fn poison_me(&mut self, much: f32, by: &'static str) {
        if self.under_courtyard_ward() { return; }
        let (x, y, was) = (self.player.x, self.player.y, self.player.ill);
        self.player.ill = (was + much).smaller(MOST);
        if was <= 0. { self.came(Stuff::Venom, Stuff::Flesh, x, y); }
        if was < WARNS && self.player.ill >= WARNS { self.emit(Ev::Sicken, x, y, 1.); self.say("Poison. Get out of it: time or clean water will see to the rest."); }
        // A life, and never the last one.
        if self.player.ill >= MOST && self.player.lives > 1 && self.time >= self.player.safe_until && self.phase == Phase::Play { self.player.ill = AFTER; self.emit(Ev::Sicken, x, y, 1.); self.lose(1, by, Stuff::Venom, x, y); }
    }
    /// So much balm gets into the player: against poison first, and what is over goes towards a life they have lost.
    pub(crate) fn soothe_me(&mut self, much: f32) {
        let (x, y) = (self.player.x, self.player.y);
        let n = much.smaller(self.player.ill);
        if n > 0. { self.player.ill -= n; self.came(Stuff::Balm, Stuff::Venom, x, y); }
        if much > n && self.player.lives < self.player.max_lives {
            self.player.mends += much - n;
            self.came(Stuff::Balm, Stuff::Flesh, x, y);
            if self.player.mends >= HEART - 1e-3 { self.player.mends = 0.; self.player.lives += 1; self.emit(Ev::Heal, x, y, 1.); self.say("It closes over as you look at it."); }
        }
        if self.time >= self.sim.soothes_at { self.sim.soothes_at = self.time + 1.; self.emit(Ev::Soothe, x, y, 1.); }
    }

    // ------------------------------------------------------------ for the lab
    /// Stands a jar of something there.
    pub fn lab_jar(&mut self, stuff: Stuff, x: f32, y: f32) -> usize { let t = self.floor.add_thing(crate::map::ThingKind::Jar, x, y, 0); t.n = stuff as i32; let i = t.id; self.sim.dirty = true; i }
    /// Poison on the blade, as much as it holds.
    pub fn lab_coat(&mut self) { self.lab_edge(Stuff::Venom); }
    /// Everybody has lost what they wore and what they held.
    pub fn lab_undress(&mut self) {
        for m in &mut self.mobs {
            m.strip(&[Zone::Held]);
            for (i, s) in plan(m.figure()).slots.iter().enumerate() { if s.worn && m.body.skin[i].held { m.body.drop(s, i); } }
        }
    }
    /// So much poison into you, by the way it always takes.
    pub fn lab_ill_me(&mut self, much: f32) { self.poison_me(much, "poison"); }
    /// So much poison into everybody who can be harmed by it.
    pub fn lab_ill(&mut self, much: f32) { let mut mobs = std::mem::take(&mut self.mobs); for m in &mut mobs { self.poison_mob(m, much); } mobs.append(&mut self.mobs); self.mobs = mobs; }
}
