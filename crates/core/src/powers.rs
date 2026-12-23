//! Three things ether does to other matter when it is paid out instead of kept. Set stills it: what is wet freezes, what
//! burns goes out, what is iron turns brittle. Draw calls what is loose. Mend makes whole again whatever is looked at, whoever
//! it belongs to. Each asks what is there and does what that stuff does; none of them has a list of creatures. One button: a
//! tap works the power that is to hand, and held down it brings the next one round. A power that finds nothing costs nothing.

use crate::craft::Store;
use crate::doors::figure as door_figure;
use crate::ether::{Body, Skin, parts};
use crate::map::*;
use crate::nav::{self, clear};
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::building::*;
use crate::tuning::craft::*;
use crate::tuning::heat::BRITTLE;
use gem_matter::bank::sears;
use gem_matter::{Figure, Meet, Stuff, V, Zone, meet, plan};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Power { #[default] Set, Draw, Mend }
impl Power {
    pub const ALL: [Power; 3] = [Power::Set, Power::Draw, Power::Mend];
    pub fn name(self) -> &'static str { match self { Power::Set => "Set", Power::Draw => "Draw", Power::Mend => "Mend" } }
    /// Ether for one use of it.
    pub fn cost(self) -> f32 { match self { Power::Set => SET_COSTS, Power::Draw => DRAW_COSTS, Power::Mend => MEND_COSTS } }
    /// All anybody is told about it.
    pub fn line(self) -> &'static str {
        match self {
            Power::Set => "Set stills what runs, burns or is hot. Iron it has touched is brittle.",
            Power::Draw => "Draw calls loose matter: what lies about comes to you, and what runs gathers where you look.",
            Power::Mend => "Mend makes whole whatever you look at. It does not ask whose it is.",
        }
    }
    fn nothing(self) -> &'static str { match self { Power::Set => "Nothing there to set.", Power::Draw => "Nothing loose there to draw.", Power::Mend => "Nothing there is broken." } }
}

/// What a power is turned on: a place on the floor, and whoever stands there.
#[derive(Clone, Copy, Debug)]
struct Spot { x: f32, y: f32, mob: Option<u32> }

/// The stuff most of a thing is made of, of those that are kept.
fn made_of(f: Figure) -> Option<Stuff> {
    let mut n = Store::count();
    for s in &plan(f).slots { if s.stuff.hone().is_some() { n[s.stuff as usize] += 1; } }
    (0..n.len()).max_by_key(|i| (n[*i], usize::MAX - i)).filter(|i| n[*i] > 0).map(|i| Stuff::ALL[i])
}

impl World {
    /// The button: down or not. Before it comes up nobody knows whether it was a tap.
    pub(crate) fn power_button(&mut self, down: bool) {
        let c = &mut self.player.craft;
        if down {
            c.held += DT;
            if c.held < HELD_TURNS { return; }
            c.held -= HELD_AGAIN;
            c.turned = true;
            c.power = Power::ALL[(c.power as usize + 1) % Power::ALL.len()];
            let (n, x, y) = (c.power as usize as f32, self.player.x, self.player.y);
            return self.emit(Ev::PowerTurns, x, y, n);
        }
        let tapped = c.held > 0. && !c.turned;
        (c.held, c.turned) = (0., false);
        if tapped { self.work(); }
    }

    /// One use of the power that is to hand.
    fn work(&mut self) {
        let (power, x, y) = (self.player.craft.power, self.player.x, self.player.y);
        if self.player.ether < power.cost() {
            self.emit(Ev::Deny, x, y, 0.);
            return self.say(format!("{} takes {} ether.", power.name(), power.cost()));
        }
        let at = self.power_spot();
        let done = match power { Power::Set => self.set_still(at), Power::Draw => self.draw_in(at), Power::Mend => self.make_whole(at) };
        match done {
            Ok(()) => {
                self.player.ether -= power.cost();
                self.events.push(Event { kind: Ev::Worked, x: at.x, y: at.y, h: 0.4, n: power as usize as f32, ..Default::default() });
                self.noise(x, y, WORK_HEARD, true);
            }
            Err(why) => { self.emit(Ev::Deny, x, y, 0.); self.say(why); }
        }
    }

    /// Whoever is in front, or the floor the player looks at, or as far as the way is clear.
    fn power_spot(&self) -> Spot {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let floor = self.floor_ahead(POWER_REACH);
        let mob = self.mobs.iter().filter(|m| m.fightable() && m.h < 1.6).filter_map(|m| Some((self.in_line(m.x, m.y, 0.5)?, m))).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, m)) = mob && floor.is_none_or(|f| (f.0 - x).hypot(f.1 - y) > d - 0.8) { return Spot { x: m.x, y: m.y, mob: Some(m.id) }; }
        let (tx, ty) = floor.unwrap_or_else(|| { let far = (nav::ray(&self.floor, x, y, face, POWER_REACH) - 0.3).max(0.1); (x + face.cos() * far, y + face.sin() * far) });
        Spot { x: tx, y: ty, mob: None }
    }
    /// How far along the player's line of sight something is, if it is within reach of it and no more than `wide` to one side.
    fn in_line(&self, x: f32, y: f32, wide: f32) -> Option<f32> {
        let (dx, dy, (s, c)) = (x - self.player.x, y - self.player.y, self.player.face.sin_cos());
        let k = dx * c + dy * s;
        // Up to it and not into it: a door and a wall stand in their own way.
        let near = (1. - 0.9 / dx.hypot(dy).max(0.9)).max(0.);
        (k > 0. && k < POWER_REACH && (dx * s - dy * c).abs() < wide && clear(&self.floor, self.player.x, self.player.y, self.player.x + dx * near, self.player.y + dy * near, false)).then_some(k)
    }
    /// In sight, and within `r` of the place.
    fn about_spot(&self, at: Spot, x: f32, y: f32, r: f32) -> bool { (x - at.x).hypot(y - at.y) < r && clear(&self.floor, at.x, at.y, x, y, false) }

    // ------------------------------------------------------------ Set
    fn set_still(&mut self, at: Spot) -> Result<(), String> { if self.still((at.x, at.y), SET_REACH, SET_SECS, f32::MAX) { Ok(()) } else { Err(Power::Set.nothing().into()) } }
    /// `secs` of cold at once within `r` of a place and on the way to it, and on a shut door no further off than `arm`. Says
    /// whether it found anything.
    pub(crate) fn still(&mut self, (x, y): (f32, f32), r: f32, secs: f32, arm: f32) -> bool {
        let at = Spot { x, y, mob: None };
        let mut any = false;
        let frozen = |w: &World| w.pools.cells.iter().filter(|c| c.stuff.row().warmth.melts.is_some()).count();
        // Along the way there as well: what is frozen can be walked on.
        let (was, grew, x, y) = (frozen(self), self.growth.cells.len(), self.player.x, self.player.y);
        let far = (at.x - x).hypot(at.y - y);
        for k in 1..=(far / 0.6) as i32 { let u = k as f32 * 0.6 / far; self.frost(x + (at.x - x) * u, y + (at.y - y) * u, SET_PATH, secs); }
        self.frost(at.x, at.y, r, secs);
        any |= frozen(self) > was || self.growth.cells.len() < grew;
        // What glows goes hard.
        let mut hot: Vec<(u32, f32)> = self.pools.cells.iter().filter(|c| sears(c.stuff)).map(|c| (c.at, c.deep)).filter(|c| { let p = self.pools.spot(c.0); self.about_spot(at, p.0, p.1, r) }).collect();
        hot.sort_unstable_by_key(|c| c.0);
        for (cell, deep) in &hot {
            let (cx, cy) = self.pools.spot(*cell);
            let s = self.pools.lift(*cell, *deep);
            if let Some((Meet::Set(into), true)) = meet(s, Stuff::Ice) { self.set_hard(*cell, into); self.came(s, Stuff::Ice, cx, cy); }
        }
        any |= !hot.is_empty();
        for i in 0..self.fires.len() {
            let (fx, fy) = (self.fires[i].x as f32 + 0.5, self.fires[i].y as f32 + 0.5);
            if self.fires[i].fuel <= 0. || !self.about_spot(at, fx, fy, r + 0.5) { continue; }
            (self.fires[i].fuel, self.fires[i].heat) = (0., 0.);
            self.sim.doused.push((fx as i32, fy as i32));
            self.steam(fx, fy);
            any = true;
        }
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            // A fuse that is out stays out; it can be lit by nobody.
            if t.gone || t.kind != ThingKind::Bomb || !t.on || !self.about_spot(at, t.x, t.y, r) { continue; }
            self.floor.things[i].on = false;
            any = true;
        }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.fightable() && m.h < 1.6) { if self.about_spot(at, m.x, m.y, r) { any |= self.chill_body(m); } }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        // The damp in a shut door holds it to its frame.
        if let Some(i) = self.door_in_line(|d| d.kind == DoorKind::Door && !d.locked && !d.broken && !d.barred && d.open < 0.5 && { let c = d.center(); (c.0 - x).hypot(c.1 - y) < arm }) && !self.sim.iced.iter().any(|d| d.0 == i) {
            let (cx, cy) = self.floor.doors[i].center();
            if !self.mobs.iter().any(|m| m.walks() && !m.gone && (m.x - cx).hypot(m.y - cy) < 0.7) {
                self.sim.iced.push((i, self.time + DOOR_ICED));
                self.sim.dirty = true;
                self.rime_door(i, true);
                self.emit(Ev::Freeze, cx, cy, 8.);
                any = true;
            }
        }
        any
    }
    /// Cold through and through: iron on it is brittle, fire on it is out, nothing runs out of it, and it needs a moment.
    pub(crate) fn chill_body(&mut self, m: &mut Mob) -> bool {
        if !parts(m.kind) { return false; }
        let f = m.figure();
        let p = plan(f);
        if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
        m.body.douse();
        m.body.leak = 0.;
        for i in 0..m.body.skin.len() { let s = m.body.skin[i]; if s.held && meet(s.stuff, Stuff::Water) == Some((Meet::Temper, true)) { m.body.warms(i, 0, BRITTLE); m.body.rime(p, i, true); } }
        // The Warden and the Crown have braced themselves against worse.
        if !matches!(m.kind, MobKind::Warden | MobKind::Crown) && m.mode != Mode::Sleep { self.lets_go(m); m.reel(SET_STUNS); }
        true
    }
    fn door_in_line(&self, is: impl Fn(&Door) -> bool) -> Option<usize> { self.floor.doors.iter().enumerate().filter(|(_, d)| is(d)).filter_map(|(i, d)| { let c = d.center(); Some((self.in_line(c.0, c.1, 1.)?, i)) }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1) }
    /// It can be seen from across the room.
    fn rime_door(&mut self, i: usize, on: bool) {
        if self.floor.doors[i].broken { return; }
        let p = plan(door_figure(&self.floor, &self.floor.doors[i]));
        let mut l = self.leaf(i);
        for k in 0..l.body.skin.len() { l.body.rime(p, k, on); }
        // Kept even when it is whole: whoever draws it goes by its `rev`, and a new one would start again from nothing.
        self.building.leaves.push(l);
        self.building.rev += 1;
    }
    /// Whether a door is frozen into its frame.
    pub fn iced(&self, door: usize) -> bool { self.sim.iced.iter().any(|d| d.0 == door) }
    /// It is only ice: a blow from either side, or a little time, and it opens.
    pub(crate) fn thaw_door(&mut self, door: usize) {
        if !self.iced(door) { return; }
        self.sim.iced.retain(|d| d.0 != door);
        self.rime_door(door, false);
        self.sim.dirty = true;
        let (x, y) = self.floor.doors[door].center();
        self.emit(Ev::IceBreaks, x, y, 8.);
    }

    // ------------------------------------------------------------ Draw
    fn draw_in(&mut self, at: Spot) -> Result<(), String> {
        let mut any = false;
        let (px, py) = (self.player.x, self.player.y);
        // Weapons with nobody's hand on them, wherever along the line they lie. They come end over end.
        for k in 0..self.lost.len() {
            let (l, near) = (&self.lost[k], self.in_line(self.lost[k].at.0, self.lost[k].at.1, 0.9));
            if l.suit.is_some() || l.shard.is_some() || near.is_none() && !self.about_spot(at, l.at.0, l.at.1, DRAW_REACH) { continue; }
            let l = &mut self.lost[k];
            let (dx, dy) = (px - l.at.0, py - l.at.1);
            let d = dx.hypot(dy).max(0.1);
            if d < 1.2 { continue; }
            // Up for so long, and as fast as gets it to the player's feet in that.
            let secs = 2. * DRAW_LIFTS / 14.;
            (l.v, l.spin, l.rests, l.t) = (V(dx / d * (d - 0.7) / secs, dy / d * (d - 0.7) / secs, DRAW_LIFTS), V(-dy / d * 9., dx / d * 9., 0.), false, 0.);
            any = true;
        }
        // Small things that anybody may pick up.
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.gone || !matches!(t.kind, ThingKind::Gem | ThingKind::Key | ThingKind::Drop) || self.sim.drawn.contains(&i) { continue; }
            if (t.x - px).hypot(t.y - py) < 1.2 || self.in_line(t.x, t.y, 0.8).is_none() && !self.about_spot(at, t.x, t.y, DRAW_REACH) || !clear(&self.floor, px, py, t.x, t.y, true) { continue; }
            self.sim.drawn.push(i);
            any = true;
        }
        // What runs is too heavy to lift: it goes along the floor, to where the player looks.
        let mut runs: Vec<(u32, Stuff, f32)> = self.pools.cells.iter().filter(|c| c.stuff.row().warmth.melts.is_none()).map(|c| (c.at, c.stuff, c.deep)).filter(|c| { let p = self.pools.spot(c.0); self.about_spot(at, p.0, p.1, DRAW_POOLS) }).collect();
        runs.sort_unstable_by_key(|c| c.0);
        let afar = |w: &World, c: &u32| { let p = w.pools.spot(*c); (p.0 - at.x).hypot(p.1 - at.y) > 0.6 };
        if runs.iter().filter(|c| afar(self, &c.0)).count() > 3 {
            let mut much: Vec<(Stuff, f32)> = vec![];
            for (cell, s, deep) in runs { self.pools.lift(cell, deep); match much.iter_mut().find(|m| m.0 == s) { Some(m) => m.1 += deep, None => much.push((s, deep)) } }
            for (s, n) in much { self.pour(s, at.x, at.y, n); self.events.push(Event { kind: Ev::Pour, x: at.x, y: at.y, h: 0.1, n: s as usize as f32, cells: n as u64, mob: None }); }
            any = true;
        }
        any |= self.reel_in((at.x, at.y), DRAW_REACH) > 0;
        // A pillar that has been cut into loses what is hanging by little.
        let cut = self.props.iter().filter(|p| p.body.left < p.body.skin.len() as u32).map(|p| p.thing).filter_map(|i| { let t = &self.floor.things[i]; (!t.gone && takes_blows(t.kind)).then_some(())?; Some((self.in_line(t.x, t.y, 0.6)?, i)) }).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, i)) = cut {
            let a = { let t = &self.floor.things[i]; (py - t.y).atan2(px - t.x) };
            let c = self.aimed(self.player.face, true);
            self.chip(i, DRAW_PULLS, a, c);
            any = true;
        }
        if let Some(id) = at.mob {
            let mut mobs = std::mem::take(&mut self.mobs);
            if let Some(m) = mobs.iter_mut().find(|m| m.id == id) { any |= self.draw_body(m); }
            mobs.append(&mut self.mobs);
            self.mobs = mobs;
        }
        if any { Ok(()) } else { Err(Power::Draw.nothing().into()) }
    }
    /// Brittle iron comes off whoever wears it; and whoever is small comes too.
    fn draw_body(&mut self, m: &mut Mob) -> bool {
        if !parts(m.kind) { return false; }
        let f = m.figure();
        let p = plan(f);
        let (dx, dy) = (self.player.x - m.x, self.player.y - m.y);
        let d = dx.hypot(dy).max(0.1);
        let mut off: Vec<usize> = (0..m.body.skin.len()).filter(|i| p.slots[*i].worn && m.body.skin[*i].held && m.body.skin[*i].frail > 0).collect();
        off.sort_unstable_by_key(|i| (*i as u32).wrapping_mul(0x9e37_79b1));
        off.truncate((m.body.clad as f32 * DRAW_PLATES) as usize);
        for &i in &off {
            let s = m.body.drop(&p.slots[i], i);
            let u = (i % 13) as f32 / 13. - 0.5;
            let (x, y) = self.home(m.x - dy / d * u * 0.5, m.y + dx / d * u * 0.5, 0.6, (m.x, m.y));
            self.free(s.loose(x, y, 0.6 + (i % 11) as f32 * 0.08, (dx / d * 2.5 - dy * u, dy / d * 2.5 + dx * u, 1.5), m.kind == MobKind::Warden));
        }
        let light = p.slots.len() < DRAW_LIGHT && d > 1.;
        if light {
            (m.x, m.y, _) = nav::slide(&self.floor, m.x, m.y, dx / d * (d - 0.9), dy / d * (d - 0.9), 0.2, &self.sim.walk);
            m.reel(0.8);
        }
        light || !off.is_empty()
    }
    /// What was called comes, over the floor and round nothing.
    pub(crate) fn powers_step(&mut self) {
        if !self.sim.iced.is_empty() { let time = self.time; let done: Vec<usize> = self.sim.iced.iter().filter(|d| time >= d.1).map(|d| d.0).collect(); for i in done { self.thaw_door(i); } }
        if self.sim.drawn.is_empty() { return; }
        let (px, py) = (self.player.x, self.player.y);
        let mut drawn = std::mem::take(&mut self.sim.drawn);
        drawn.retain(|&i| {
            let t = &self.floor.things[i];
            let (dx, dy) = (px - t.x, py - t.y);
            let d = dx.hypot(dy);
            if t.gone || d < 0.8 || !clear(&self.floor, px, py, t.x, t.y, true) { return false; }
            let k = (DRAW_SPEED * DT).min(d - 0.7) / d;
            let t = &mut self.floor.things[i];
            (t.x, t.y) = (t.x + dx * k, t.y + dy * k);
            true
        });
        self.sim.drawn = drawn;
    }

    // ------------------------------------------------------------ Mend
    /// The nearest thing along the line that is broken; or else what the player carries. Nothing comes of nothing: what a
    /// thing is made of is taken out of what the player has kept.
    fn make_whole(&mut self, at: Spot) -> Result<(), String> {
        enum What { Prop(usize), Door(usize), Gap(usize), Mob(u32) }
        let mut all: Vec<(f32, What)> = vec![];
        for p in &self.props { let t = &self.floor.things[p.thing]; if !t.gone && (p.body.left as f32) < p.body.skin.len() as f32 * 0.99 && let Some(d) = self.in_line(t.x, t.y, 0.6) { all.push((d, What::Prop(p.thing))); } }
        for (i, d) in self.floor.doors.iter().enumerate() {
            let hurt = d.broken || self.building.leaves.iter().any(|l| l.door == i && (l.body.left as f32) < l.body.skin.len() as f32 * 0.99);
            let c = d.center();
            if hurt && d.kind == DoorKind::Door && let Some(k) = self.in_line(c.0, c.1, 1.) { all.push((k, What::Door(i))); }
        }
        for (i, g) in self.sim.gaps.iter().enumerate() { if let Some(d) = self.in_line(g.x as f32 + 0.5, g.y as f32 + 0.5, 0.7) { all.push((d, What::Gap(i))); } }
        if let Some(m) = at.mob.and_then(|id| self.mobs.iter().find(|m| m.id == id)).filter(|m| parts(m.kind) && (m.hp < m.max_hp || !m.whole())) { all.push(((m.x - self.player.x).hypot(m.y - self.player.y), What::Mob(m.id))); }
        match all.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((_, What::Prop(i))) => self.mend_prop(i),
            Some((_, What::Door(i))) => self.mend_door(i),
            Some((_, What::Gap(i))) => self.mend_gap(i),
            Some((_, What::Mob(id))) => { let mut mobs = std::mem::take(&mut self.mobs); if let Some(m) = mobs.iter_mut().find(|m| m.id == id) { self.mend_body(m); } mobs.append(&mut self.mobs); self.mobs = mobs; Ok(()) }
            None => self.mend_own(),
        }
    }
    fn pays(&mut self, s: Option<Stuff>, n: u16) -> Result<(), String> {
        let Some(s) = s else { return Ok(()) };
        let n = n.div_ceil(self.thrift());
        if self.player.craft.store.spend(s, n) { self.sim.owing[s as usize] = self.sim.owing[s as usize].saturating_sub(n as u32); return Ok(()); }
        Err(format!("That takes a good handful of {}, and you have not enough.", s.row().name))
    }
    /// A cask stops running out. A pillar that was about to go does not.
    fn mend_prop(&mut self, i: usize) -> Result<(), String> {
        let f = crate::props::stance(&self.floor.things[i]).map(|s| s.0).ok_or("Nothing there is broken.")?;
        self.pays(made_of(f), MEND_TAKES)?;
        let mut p = self.unprop(i);
        self.owes(f, |i| p.body.skin.get(i).is_some_and(|s| !s.held));
        p.make_whole(f);
        self.props.push(p);
        self.building.falls.retain(|f| f.thing != i);
        Ok(())
    }
    fn mend_door(&mut self, i: usize) -> Result<(), String> {
        let f = door_figure(&self.floor, &self.floor.doors[i]);
        self.pays(made_of(f), MEND_TAKES)?;
        let was = self.building.leaves.iter().position(|l| l.door == i).map(|k| self.building.leaves.swap_remove(k));
        if let Some(l) = &was { self.building.leaf_rev = self.building.leaf_rev.max(l.body.rev); }
        self.owes(f, |i| was.as_ref().and_then(|l| l.body.skin.get(i)).is_none_or(|s| !s.held));
        let d = &mut self.floor.doors[i];
        // It stands open, and shuts by itself like any other.
        if d.broken { (d.broken, d.open, d.hits) = (false, 1., 0); }
        self.building.rev += 1;
        self.sim.dirty = true;
        Ok(())
    }
    /// A wall that came down goes up again as cracked as it was, so whoever is behind it can still come through.
    fn mend_gap(&mut self, i: usize) -> Result<(), String> {
        let (x, y) = (self.sim.gaps[i].x, self.sim.gaps[i].y);
        let on = |a: f32, b: f32| (a - x as f32 - 0.5).abs().max((b - y as f32 - 0.5).abs()) < 1.;
        if on(self.player.x, self.player.y) || self.mobs.iter().any(|m| !m.gone && on(m.x, m.y)) { return Err("Not with somebody standing in it.".into()); }
        let k = (y * self.floor.w + x) as usize;
        let here = |t: &Thing| !t.gone && t.x.floor() as i32 == x && t.y.floor() as i32 == y;
        if self.floor.things.iter().any(|t| here(t) && t.kind != ThingKind::Rubble) || self.lost.iter().any(|l| on(l.at.0, l.at.1)) { return Err("Something lies in the way of it.".into()); }
        self.pays(Some(Stuff::Stone), MEND_TAKES)?;
        self.sim.owing[Stuff::Stone as usize] += GAP_OWES;
        for t in &mut self.floor.things { if here(t) { t.gone = true; } }
        let mut w = self.sim.gaps.swap_remove(i);
        w.left = WALL_STANDS * GAP_STANDS;
        self.building.weak.push(w);
        self.building.rev += 1;
        self.clear_tile(x, y);
        self.floor.close_up(k);
        self.sim.dirty = true;
        Ok(())
    }
    /// Its bonds grow again, and what they are made of is the ether that was paid.
    fn mend_body(&mut self, m: &mut Mob) {
        let f = m.figure();
        let p = plan(f);
        if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
        let gaps: Vec<usize> = (0..m.body.skin.len()).filter(|i| !m.body.skin[*i].held && p.slots[*i].zone != Zone::Held).collect();
        // Its ether was paid for; the bone and iron it is about to have were not.
        self.owes(f, |i| gaps.binary_search(&i).is_ok());
        let each = Power::Mend.cost() / gaps.len().max(1) as f32;
        for &i in &gaps { m.body.put(p, i, fresh(&p.slots[i], each)); }
        (m.body.leak, m.body.spent) = (0., 0.);
        m.hp = m.max_hp;
        self.events.push(Event { kind: Ev::Knit, x: m.x, y: m.y, h: 0.8, n: m.id as f32, cells: gaps.len() as u64, mob: Some(m.kind) });
        self.say("It is as good as new. It does not thank you.");
    }
    /// The player's own things, dearest first.
    fn mend_own(&mut self) -> Result<(), String> {
        let takes = MEND_TAKES.div_ceil(self.thrift());
        if self.player.gear.cracked { self.player.gear.cracked = false; return Ok(()); }
        if let Some((f, b)) = &mut self.player.gear.plates && b.worn < b.clad {
            let p = plan(*f);
            let stuff = p.slots.iter().find(|s| s.worn).map_or(Stuff::Iron, |s| s.stuff);
            let gaps: Vec<usize> = (0..b.skin.len()).filter(|i| p.slots[*i].worn && !b.skin[*i].held).collect();
            if self.player.craft.store.spend(stuff, takes) {
                let n = gaps.len().min((b.clad as f32 * PLATES_REGROW).ceil() as usize);
                for &i in &gaps[..n] { b.put(p, i, fresh(&p.slots[i], 0.)); }
                self.sim.owing[stuff as usize] += (n as u32).saturating_sub(takes as u32);
                return Ok(());
            }
            return Err("That takes a good handful of iron, and you have not enough.".into());
        }
        let d = self.player.gear.dull;
        if d.iter().any(|d| *d > 0.05) { self.pays(Some(Stuff::Iron), MEND_TAKES / 2)?; self.player.gear.dull = Default::default(); return Ok(()); }
        Err(Power::Mend.nothing().into())
    }
}
/// A place on a body as it was made.
fn fresh(s: &gem_matter::Slot, worth: f32) -> Skin { Skin { rgb: s.rgb, stuff: s.stuff, held: true, heat: 0, glow: s.glow, frail: 0, worth } }
