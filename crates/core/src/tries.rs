//! What somebody in the lab may do to it by hand: paint with any stuff of the bank, set things down, and strike, heat, chill
//! or charge whatever they look at. The harm is done by the rules' own blows, fires, frosts and charges: nothing here is a
//! second opinion on what a blow does. Nothing in a run calls any of it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::blame::Spark;
use crate::ether::{Body, Cut, Grain, lean, parts};
use crate::inspect::What;
use crate::map::*;
use crate::nav::ray;
use crate::state::*;
use crate::tuning::{heat::{BALL_CRACKS, BRITTLE}, lab::*};
use gem_matter::bank::{ALIGHT, AIR, degrees, sears};
use gem_matter::palette;
use gem_matter::{Meet, Stuff, V, Zone, meet, plan};

/// Where somebody in the lab is looking: the line of sight, the spot on the floor it ends over, and the nearest place to
/// that where there is room to stand.
#[derive(Clone, Copy, Debug)]
pub struct Aim { pub eye: V, pub dir: V, pub spot: (f32, f32), pub room: Option<(f32, f32)> }

/// Something to set down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Put { /// And whether it died in its armour.
    Mob(MobKind, bool), /// And its `n`: what is in a barrel.
    Thing(ThingKind, i32), /// A wall that is cracked through.
    Weak }
/// Every creature there is.
pub const MOBS: [MobKind; 32] = { use MobKind::*; [Bonehand, Warden, Harrier, Rat, Moth, Bats, Toad, Cutpurse, Sentry, Keeper, Reaper, Crown, Wisp, Husk, Louse, Stoat, Golem, Clockwork, Slime, Gob, Olm, Chiton,
    Smith, Lamplighter, Watcher,
    Cinder, Prism, Briar, Mimic,
    Draft,
    Wick,
    Outfitter,
] };
/// Where it stands in `MOBS`. A creature that is new to the game does not compile until it has a place: give it the next, and
/// put it at the end up there. The lab then has it.
pub const fn listed(k: MobKind) -> usize { use MobKind::*; match k { Bonehand => 0, Warden => 1, Harrier => 2, Rat => 3, Moth => 4, Bats => 5, Toad => 6, Cutpurse => 7, Sentry => 8, Keeper => 9, Reaper => 10, Crown => 11, Wisp => 12, Husk => 13, Louse => 14, Stoat => 15, Golem => 16, Clockwork => 17, Slime => 18, Gob => 19, Olm => 20, Chiton => 21,
    Smith => 22, Lamplighter => 23, Watcher => 24,
    Cinder => 25, Prism => 26, Briar => 27, Mimic => 28,
    Draft => 29,
    Wick => 30,
    Outfitter => 31,
} }
/// Furniture and traps that stand by themselves. Whatever belongs to a puzzle, a shop or a stair does not.
pub const THINGS: [(ThingKind, i32); 71] = { use ThingKind::*; [
    (Barrel, 1), (Barrel, 2), (Barrel, 3), (Crate, 0), (Urn, 0), (Table, 0), (Shelf, 0), (Tub, 0), (Cask, 0), (Cauldron, 0), (Sac, 0), (Forge, 0), (Anvil, 0), (Brazier, 0),
    (Torch, 0), (Statue, 0), (Chest, 0), (Font, 0), (Bones, 0), (Rubble, 0), (Web, 0), (Mushroom, 0), (Banner, 0), (Spikes, 0), (Flag, 0), (Snare, 0), (Bomb, 0), (Charges, 6), (Sporecap, 0),
    (Bars, 0), (Bars, 1), (Bars, 2), (Scale, 0), (Dart, 0), (Slab, 0),
    (Icefast, 0),
    (Vent, 0), (Bulge, 0), (Shard, 0),
    (Coffer, 0), (Coffer, 1), (Coffer, 2),
    (Wonder, 0), (Wonder, 1), (Wonder, 2),
    (Oak, 0), (Pine, 0), (Birch, 0), (Bush, 0), (Log, 0),
    (Jar, Stuff::Venom as i32),
    (Jar, Stuff::Balm as i32),
    (Jar, Stuff::Quicksilver as i32),
    (Scuttle, 1),
    (Cabbage, 0), (Herbs, 0), (Sunflower, 0), (Beans, 0), (Trellis, 0), (Well, 0), (Wicket, 0),
    (Wallbow, 0), (Sinker, 0), (Line, 0),
    (Lever, 0),
    (Chime, 0),
    (Pipe, Stuff::Oil as i32), (Pipe, Stuff::Water as i32),
    (Gland, 0), (Rind, 0), (Lode, 0),
] };
impl Put {
    pub fn name(self) -> String {
        match self {
            Put::Thing(ThingKind::Bars, n) => ["Bars, iron", "Bars, wood", "Bars, ice"][n.rem_euclid(3) as usize].into(),
            Put::Mob(k, clad) => format!("{k:?}{}", if clad { " in armour" } else { "" }), Put::Weak => "cracked wall".into(),
            Put::Thing(ThingKind::Barrel, n) => ["Barrel, water", "Barrel, oil", "Barrel, empty"][(n - 1).clamp(0, 2) as usize].into(),
            Put::Thing(ThingKind::Jar, n) => format!("Jar, {}", Stuff::ALL.get(n as usize).map_or("nothing", |s| s.row().name)),
            Put::Thing(ThingKind::Coffer, n) => ["Coffer, oak", "Coffer, iron", "Tomb"][n.clamp(0, 2) as usize].into(),
            Put::Thing(ThingKind::Wonder, n) => ["Great bell", "Giant's skull", "Giant's rib"][n.clamp(0, 2) as usize].into(), Put::Thing(k, _) => format!("{k:?}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Harm { Cut, Pierce, /// The rules' own kick, and the harm of it.
    Blunt, Heat, Cold, Charge }
impl Harm {
    pub const ALL: [Harm; 6] = [Harm::Cut, Harm::Pierce, Harm::Blunt, Harm::Heat, Harm::Cold, Harm::Charge];
    pub fn name(self) -> &'static str { match self { Harm::Cut => "cut", Harm::Pierce => "pierce", Harm::Blunt => "blunt", Harm::Heat => "heat", Harm::Cold => "cold", Harm::Charge => "charge" } }
}
/// How an edge is held: along the floor, upright, or between the two.
pub const SLANTS: [(&str, f32); 3] = [("flat", 0.), ("upright", std::f32::consts::FRAC_PI_2), ("slanted", -0.6)];

type Did = Result<(), &'static str>;

/// The colour a grain of it has when nobody has said: out of the palette, a little different each time.
pub(crate) fn tint(s: Stuff, i: usize) -> [u8; 3] {
    if let Some(f) = s.row().flow { return f.rgb; }
    let ramp = [palette::BONE, palette::IRON, palette::SKIN, palette::RED, palette::WOOD, palette::STONE, palette::GOLD, palette::GEM, palette::FIRE, palette::ETHER].into_iter().find(|r| palette::stuff_of(r) == Some(s)).unwrap_or(&[0x47424c, 0x54505a, 0x635b5e, 0x6e676a]);
    let c = ramp[(ramp.len() / 2 + i * 7 % 3).saturating_sub(1).smaller(ramp.len() - 1)];
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
/// How hot a grain of it is when it comes, 0 to 1 as grains count.
fn comes(s: Stuff) -> f32 { ((s.row().warmth.comes - AIR) / (degrees(255) - AIR)).clamp(0., 1.) }
/// The nth of many places spread evenly over a disc of radius 1.
pub(crate) fn spread(k: usize, of: usize) -> (f32, f32) { let (a, r) = (k as f32 * 2.399_963, ((k as f32 + 0.5) / of as f32).sqrt()); (a.cosine() * r, a.sine() * r) }

impl World {
    /// Everything done to the lab goes through here, so that it is done by the lab's own rows of the bank and is in the log.
    pub fn lab_do<T>(&mut self, go: impl FnOnce(&mut World) -> T) -> T {
        let _rows = gem_matter::trial::read(self.sim.trial);
        self.shown();
        self.why_begin();
        let t = go(self);
        if self.sim.dirty { self.rebuild(); }
        self.why_end();
        t
    }
    /// The bank as this world is to have it. What lies deeper than it now may runs away.
    pub fn lab_rows(&mut self, rows: Option<gem_matter::trial::Rows>) {
        self.sim.trial = rows;
        for i in 0..self.pools.cells.len() {
            let c = self.pools.cells[i];
            let fits = |s: Stuff, deep: f32| gem_matter::trial::seen(rows, s).flow.map_or(deep, |f| deep.smaller(f.stands));
            let (top, below) = (fits(c.stuff, c.deep), c.under.map(|u| (u.0, fits(u.0, u.1))));
            (self.pools.cells[i].deep, self.pools.cells[i].under) = (top, below);
            self.pools.run.went(c.stuff, c.deep - top, crate::flow::Why::Lost);
            if let (Some(u), Some(b)) = (c.under, below) { self.pools.run.went(u.0, u.1 - b.1, crate::flow::Why::Lost); }
        }
        self.pools.rev += 1;
    }
    pub fn trial(&self) -> Option<gem_matter::trial::Rows> { self.sim.trial }

    // ------------------------------------------------------------ paint
    /// A dab of a stuff, `r` across to each side, where somebody looks: onto the body or the furniture there, or the floor; or
    /// into the air an arm's length off. None rubs out.
    pub fn lab_paint(&mut self, stuff: Option<Stuff>, r: f32, air: bool, aim: &Aim) -> Did {
        if air {
            let far = AIR_FAR.smaller(self.look(aim.eye, aim.dir, AIR_FAR + r).map_or(f32::MAX, |l| l.far - r)).smaller(ray(&self.floor, aim.eye.0, aim.eye.1, aim.dir.1.arctangent2(aim.dir.0), 12.) - 0.1).larger(0.3);
            let at = aim.eye + aim.dir * far;
            let Some(s) = stuff else { self.lab_wipe(at.0, at.1, |g| (V(g.x, g.y, g.h) - at).len() < r); return Ok(()) };
            let n = ((r * r * r * AIR_GRAINS) as usize).clamp(4, DAB_MOST);
            for k in 0..n { let (p, up) = (spread(k, n), 1. - 2. * (k * 37 % n) as f32 / n as f32); let q = (1. - up * up).larger(0.).sqrt() * r; self.lab_grain(s, k, (at.0 + p.0 * q, at.1 + p.1 * q, (at.2 + up * r).larger(0.02)), at); }
            return Ok(());
        }
        match self.look(aim.eye, aim.dir, 12.).map(|l| (l.what, l.at)) {
            Some((what @ (What::Mob(_) | What::Prop(_)), at)) => self.lab_dab(what, |p, _| (p - at).len() < r, stuff),
            _ => self.lab_floor(stuff, r, aim.spot),
        }
    }
    fn lab_grain(&mut self, s: Stuff, k: usize, at: (f32, f32, f32), to: V) {
        let (x, y) = self.home(at.0, at.1, at.2, (to.0, to.1));
        if !self.floor.tile(x, y).open() { return; }
        let mut g = Grain::dust(x, y, at.2, (0., 0., 0.), s, tint(s, k));
        g.heat = comes(s);
        self.free(g);
    }
    /// Takes away the free grains `gone` says.
    fn lab_wipe(&mut self, _x: f32, _y: f32, gone: impl Fn(&Grain) -> bool) {
        for k in (0..self.grains.len()).rev() { if gone(&self.grains[k]) { self.lift(k); self.grains.swap_remove(k); } }
    }
    fn lab_floor(&mut self, stuff: Option<Stuff>, r: f32, (x, y): (f32, f32)) -> Did {
        let near = |a: f32, b: f32| (a - x).hypotenuse(b - y) <= r;
        let Some(s) = stuff else {
            self.lab_wipe(x, y, |g| near(g.x, g.y));
            let cells: Vec<(u32, f32)> = self.pools.cells.iter().filter(|c| { let p = self.pools.spot(c.at); near(p.0, p.1) }).map(|c| (c.at, c.deep)).collect();
            for (at, deep) in cells { self.pools.lift(at, deep); if let Some(i) = self.pools.place(at) { let d = self.pools.cells[i].deep; self.pools.lift(at, d); } }
            let grown: Vec<(u32, f32)> = self.growth.cells.iter().filter(|c| { let p = self.growth.spot(c.at); near(p.0, p.1) }).map(|c| (c.at, c.deep)).collect();
            for (at, deep) in grown { self.growth.lift(at, deep); }
            self.gas_wipe(near);
            self.fires.retain(|f| (f.x, f.y) != (x.floor() as i32, y.floor() as i32) && !near(f.x as f32 + 0.5, f.y as f32 + 0.5));
            return Ok(());
        };
        if s == Stuff::Ember {
            let n = r.ceil() as i32;
            let mut lit = false;
            for j in -n..=n { for i in -n..=n { let (a, b) = (x + i as f32, y + j as f32); if (i, j) == (0, 0) || near(a.floor() + 0.5, b.floor() + 0.5) { lit |= self.ignite_by(a, b, FIRE_FUEL, Spark::You); } } }
            return if lit { Ok(()) } else { Err("Nothing there will take fire") };
        }
        if s.row().grows.is_some() { self.growth_sow(s, x, y, (std::f32::consts::PI * r * r * (crate::tuning::wet::CELLS * crate::tuning::wet::CELLS) as f32).larger(1.)); return Ok(()); }
        if let Some(f) = s.row().flow {
            if self.watery(x, y) { return Err("It would only sink"); }
            let cells = std::f32::consts::PI * r * r * (crate::tuning::wet::CELLS * crate::tuning::wet::CELLS) as f32;
            self.pour(s, x, y, cells.larger(1.) * f.stands);
            return Ok(());
        }
        if crate::smoke::only_air(s) { self.gas_pour(s, x, y, (std::f32::consts::PI * r * r).larger(1.), 1.); return Ok(()); }
        let n = ((r * r * FLOOR_GRAINS) as usize).clamp(3, DAB_MOST);
        for k in 0..n { let p = spread(k, n); self.lab_grain(s, k, (x + p.0 * r, y + p.1 * r, 0.05 + (k % 5) as f32 * 0.03), V(x, y, 0.)); }
        Ok(())
    }

    /// Lifts a body out of the world, posed, and hands it over with the place of every grain; then what no longer hangs on it
    /// comes down, and what cannot stand falls, as after any blow.
    fn lab_body(&mut self, what: What, go: impl FnOnce(&mut World, &gem_matter::Plan, &mut Body, &[V])) -> Did {
        match what {
            What::Mob(id) => {
                let Some(k) = self.mobs.iter().position(|m| m.id == id && m.mode != Mode::Dead) else { return Err("It is past that") };
                let mut m = self.mobs.remove(k);
                let f = m.figure();
                if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
                let (mut pose, mut spare) = (vec![], Default::default());
                m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut spare);
                let p = plan(f);
                let spots: Vec<V> = p.slots.iter().map(|s| pose[s.part as usize].put(s.at)).collect();
                go(self, p, &mut m.body, &spots);
                self.lab_drop(f, &mut m.body, &spots, (m.x, m.y));
                if parts(m.kind) && !m.enough() { self.why_ends(&m, false); self.die(&mut m); }
                self.mobs.insert(k, m);
            }
            What::Prop(i) => {
                if self.floor.things[i].gone || self.building.falls.iter().any(|f| f.thing == i) { return Err("It is past that"); }
                let (x, y, kind) = { let t = &self.floor.things[i]; (t.x, t.y, t.kind) };
                let mut q = self.unprop(i);
                let mut pose = vec![];
                let Some(f) = crate::props::stand(&self.floor.things[i], q.sunk, &mut pose) else { return Err("It is all one piece") };
                let p = plan(f);
                let spots: Vec<V> = p.slots.iter().map(|s| pose[s.part as usize].put(s.at)).collect();
                go(self, p, &mut q.body, &spots);
                if !is_set(kind) { self.sim.pose = pose; let face = gem_matter::yaw(crate::props::stance(&self.floor.things[i]).map_or(0., |s| s.1)); let roof = self.frame_on(i).unwrap_or(0.); let weak = self.comes_apart(f, &mut q.body, face, V(0., 0., 0.), roof, 0.); q.strain = weak.share; self.weakened(i, &weak); } else { self.sim.pose = pose; }
                if q.body.left as usize * 10 < q.body.skin.len() * 9 && q.hole == (0., 0.) { q.hole = (x, y); }
                let falls = !is_set(kind) && !self.stands_up(f, &q.body);
                self.props.push(q);
                if falls { if holds_roof(kind) { self.give_way(i) } else { self.smash(i) } }
            }
            _ => return Err("Nothing there to work on"),
        }
        Ok(())
    }
    /// What has lost its way to the heart. Only a creature hangs together so.
    fn lab_drop(&mut self, f: gem_matter::Figure, b: &mut Body, spots: &[V], at: (f32, f32)) {
        let l = lean(f);
        if l.heartless() { return; }
        let (mut flood, mut fell) = Default::default();
        b.loose(l, &mut flood, &mut fell);
        self.why_loose(fell.len());
        let to = self.within(at.0, at.1);
        for i in fell { let (i, p) = (i as usize, spots[i as usize]); let s = b.drop(&plan(f).slots[i], i); let (x, y) = self.home(p.0, p.1, p.2, to); self.free(s.loose(x, y, p.2, (0., 0., 0.), false)); }
    }
    /// Paints the grains `on` says: with a stuff that does something to what is there, that; or else they are of that stuff now.
    pub(crate) fn lab_dab(&mut self, what: What, on: impl Fn(V, &gem_matter::Slot) -> bool, stuff: Option<Stuff>) -> Did {
        let mut came: Option<(Stuff, V)> = None;
        self.lab_body(what, |_, p, b, spots| {
            for (i, slot) in p.slots.iter().enumerate().filter(|(i, s)| on(spots[*i], s)) {
                let was = b.skin[i];
                let Some(s) = stuff else { b.drop(slot, i); continue };
                if sears(s) { if was.held { heat(b, i, ALIGHT, true); } continue; }
                if was.held {
                    let how = meet(s, was.stuff);
                    if matches!(how, Some((Meet::Eat, true))) { b.drop(slot, i); b.gnawed(p, i); came = Some((was.stuff, spots[i])); continue; }
                    if crate::wet::douses(s) && was.heat > 0 {
                        let sharp = was.heat <= ALIGHT && matches!(how, Some((Meet::Temper, _))) && degrees(was.heat) > s.row().warmth.boils.unwrap_or(f32::MAX);
                        if sharp { came = Some((was.stuff, spots[i])); }
                        let on = b.stain(i);
                        b.drop(slot, i);
                        b.put(p, i, crate::ether::Skin { heat: 0, frail: if sharp { BRITTLE } else { 0 }, ..was });
                        b.stain_with(i, on);
                        continue;
                    }
                    b.drop(slot, i);
                }
                b.put(p, i, crate::ether::Skin { rgb: tint(s, i), stuff: s, held: true, heat: 0, glow: s.row().glow, frail: 0, worth: if was.held { was.worth } else { 0. } });
            }
        })?;
        if let (Some((of, at)), Some(s)) = (came, stuff) { self.came(s, of, at.0, at.1); }
        Ok(())
    }

    // ------------------------------------------------------------ set down
    pub fn lab_put(&mut self, what: Put, awake: bool, aim: &Aim) -> Did {
        let Some((x, y)) = aim.room else { return Err("No room to stand there") };
        let (cx, cy) = (x.floor() + 0.5, y.floor() + 0.5);
        let free = |w: &World| { let i = w.floor.idx(cx, cy); w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0 && w.floor.door_at[i] < 0 && w.floor.idx(w.player.x, w.player.y) != i && !w.floor.things.iter().any(|t| !t.gone && w.floor.idx(t.x, t.y) == i) && w.mobs.iter().all(|m| m.gone || m.mode == Mode::Dead || w.floor.idx(m.x, m.y) != i) };
        match what {
            Put::Mob(kind, clad) => {
                let to = (self.player.y - y).arctangent2(self.player.x - x);
                let m = self.spawn(kind, x, y);
                (m.clad, m.face) = (clad, to);
                // Two of them only come when they are sent for.
                if m.gone { m.gone = false; m.set(Mode::Seek); }
                if kind == MobKind::Bonehand && awake { m.set(Mode::Chase); m.timer = 9.; }
            }
            Put::Thing(kind, n) if is_hung(kind) => {
                let angle = aim.dir.1.arctangent2(aim.dir.0);
                let Some(m) = crate::building::meets(&self.floor, aim.eye.0, aim.eye.1, angle, 12.) else { return Err("That hangs on a wall") };
                let (s, side) = (crate::building::SIDES[m.side as usize], m.side as f32 * std::f32::consts::FRAC_PI_2);
                let (tx, ty) = (m.x as f32 + 0.5 + s.0 as f32 * 0.52, m.y as f32 + 0.5 + s.1 as f32 * 0.52);
                if !self.floor.tile(tx, ty).open() || self.floor.things.iter().any(|t| !t.gone && is_hung(t.kind) && (t.x - tx).hypotenuse(t.y - ty) < 0.4) { return Err("No room on that wall"); }
                let room = self.floor.room_of(tx, ty).max(0) as usize;
                let t = self.floor.add_thing(kind, tx, ty, room);
                (t.face, t.on) = (side, true);
                let id = t.id;
                if kind == ThingKind::Pipe { self.pipe_filled(id, Stuff::ALL[n as usize]); }
            }
            Put::Thing(kind, n) => {
                if !free(self) { return Err("Something is there already"); }
                let room = self.floor.room_of(cx, cy).max(0) as usize;
                let t = self.floor.add_thing(kind, cx, cy, room);
                (t.n, t.on) = (n, matches!(kind, ThingKind::Brazier | ThingKind::Forge | ThingKind::Cauldron | ThingKind::Bomb));
                if kind == ThingKind::Bomb { t.t = BOMB_FUSE; }
                let id = t.id;
                if kind == ThingKind::Dart { self.machine_for(id); }
                if kind == ThingKind::Lever { self.lever_for(id); }
                if kind == ThingKind::Spikes { self.frame_for(id); }
                if matches!(kind, ThingKind::Scale | ThingKind::Bars) { self.pans_chained(room); }
                self.sim.dirty = true;
                if holds_roof(kind) { self.building.rests = crate::support::rests(&self.floor); self.building.frames.clear(); }
            }
            Put::Weak => {
                if !free(self) { return Err("Something is there already"); }
                let i = self.floor.idx(cx, cy);
                let (room, ground) = (self.floor.room_at[i], self.floor.ground[i]);
                self.lab_wipe(cx, cy, |g| (g.x.floor() + 0.5, g.y.floor() + 0.5) == (cx, cy));
                self.pools.drain(cx as i32, cy as i32, f32::MAX, |_| true);
                self.growth.drain(cx as i32, cy as i32, f32::MAX, |_| true);
                self.fires.retain(|f| (f.x, f.y) != (cx as i32, cy as i32));
                self.floor.tiles[i] = Tile::Wall;
                self.floor.flags[i] = SOLID | OPAQUE;
                self.building.weak.push(crate::building::Weak { x: cx as i32, y: cy as i32, room, ground, left: crate::tuning::building::WALL_STANDS });
                self.building.rev += 1;
                // Walls only ever go, in a run. To whoever draws it this is another floor.
                self.floor.made_anew();
                self.sim.dirty = true;
            }
        }
        Ok(())
    }
    /// Whatever is looked at was never there.
    pub fn lab_away(&mut self, aim: &Aim) -> Did {
        match self.look(aim.eye, aim.dir, 12.).map(|l| l.what) {
            Some(What::Mob(id)) => self.mobs.retain(|m| m.id != id),
            Some(What::Lost(id)) => self.lost.retain(|l| l.id != id),
            Some(What::Prop(i)) => { let (x, y) = { let t = &mut self.floor.things[i]; t.gone = true; (t.x, t.y) }; self.props.retain(|p| p.thing != i); self.unblock(x, y); }
            // The inspector sees only what has a blueprint of its own to come apart by.
            _ => {
                let Some(i) = self.floor.things.iter().position(|t| !t.gone && (t.x - aim.spot.0).hypotenuse(t.y - aim.spot.1) < 0.7) else { return Err("Nothing there to take away") };
                self.floor.things[i].gone = true;
                let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
                if self.floor.things[i].solid { self.unblock(x, y); }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ harm
    /// Does `harm` to what is looked at, or to one part of it, as hard as `much`: lives' worth for a blow.
    pub fn lab_harm(&mut self, harm: Harm, much: i32, slant: f32, part: Option<Zone>, aim: &Aim) -> Did {
        let look = self.look(aim.eye, aim.dir, 12.);
        let what = look.as_ref().map(|l| l.what).filter(|w| matches!(w, What::Mob(_) | What::Prop(_)));
        let (eye, mut dir) = (aim.eye, aim.dir);
        let mut at = look.as_ref().map(|l| l.at);
        if let (Some(z), Some(What::Mob(id))) = (part, what) {
            let m = self.mobs.iter().find(|m| m.id == id).expect("just seen");
            let (mut pose, mut spare) = (vec![], Default::default());
            m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut spare);
            let held = plan(m.figure()).slots.iter().enumerate().filter(|(i, s)| s.zone == z && m.body.skin.get(*i).is_none_or(|k| k.held));
            let (sum, n) = held.fold((V(0., 0., 0.), 0.), |a, (_, s)| (a.0 + pose[s.part as usize].put(s.at), a.1 + 1.));
            if n == 0. { return Err("It has none of that"); }
            let mid = sum * (1. / n);
            (dir, at) = ((mid - eye).norm(), Some(mid));
        }
        let angle = dir.1.arctangent2(dir.0);
        let (x, y) = at.map_or(aim.spot, |p| (p.0, p.1));
        match harm {
            Harm::Cut | Harm::Pierce | Harm::Blunt => {
                let ((s, c), (ts, tc)) = (angle.sine_cosine(), slant.sine_cosine());
                let flat = dir.0.hypotenuse(dir.1);
                // The same edge a hand makes: `World::aimed`, from the eye of whoever looks.
                let cut = match harm { Harm::Cut => Cut::Blade { eye, normal: V(-c * dir.2 * tc - s * ts, -s * dir.2 * tc + c * ts, flat * tc) }, Harm::Pierce => Cut::Ball { eye, dir }, _ => Cut::None };
                match what {
                    Some(What::Mob(id)) => {
                        let Some(k) = self.mobs.iter().position(|m| m.id == id && m.mode != Mode::Dead) else { return Err("It is past that") };
                        let mut m = self.mobs.remove(k);
                        self.wound(&mut m, much, angle, if harm == Harm::Blunt { (0.4 * much as f32).smaller(1.6) } else { 0.1 }, cut);
                        self.mobs.insert(k, m);
                    }
                    Some(What::Prop(_)) if harm == Harm::Blunt => return Err("A kick does nothing to that"),
                    Some(What::Prop(i)) => self.chip(i, much, angle, cut),
                    _ if harm == Harm::Blunt => return Err("Nobody there to kick"),
                    _ => {
                        let far = ray(&self.floor, eye.0, eye.1, angle, 12.);
                        let down = if dir.2 < -0.01 { eye.2 / -dir.2 * flat } else { f32::MAX };
                        if down < far { return if self.shatter(x, y, BALL_CRACKS) { Ok(()) } else { Err("The floor does not mind") }; }
                        if let Some(m) = crate::building::meets(&self.floor, eye.0, eye.1, angle, 12.) { self.mar(m, (eye.2 + dir.2 / flat.larger(0.05) * far).clamp(0.05, 2.5), much as f32); }
                        else if let Some(i) = self.meets_door(eye.0, eye.1, angle, 12.) { self.batter(i, much, angle, cut); }
                        else { return Err("Nothing there to hit"); }
                    }
                }
            }
            Harm::Heat | Harm::Cold => match what {
                Some(what) => {
                    let (steps, at) = (much.clamp(1, 20) as u8 * HEAT_STEPS, V(x, y, at.map_or(0., |p| p.2)));
                    let mut sharp = 0;
                    self.lab_body(what, |_, p, b, spots| {
                        for (i, s) in p.slots.iter().enumerate() {
                            let k = b.skin[i];
                            if !k.held || !part.map_or((spots[i] - at).len() < HEAT_REACH, |z| s.zone == z) { continue; }
                            if harm == Harm::Heat { heat(b, i, k.heat.saturating_add(steps), steps >= ALIGHT / 4); continue; }
                            if k.heat > ALIGHT { let on = b.stain(i); b.drop(s, i); b.put(p, i, crate::ether::Skin { heat: 0, ..k }); b.stain_with(i, on); continue; }
                            if k.heat == 0 { continue; }
                            let to = k.heat.saturating_sub(steps);
                            let boils = Stuff::Water.row().warmth.boils.unwrap_or(f32::MAX);
                            let snaps = degrees(k.heat) > boils && degrees(to) <= boils && meet(k.stuff, Stuff::Water) == Some((Meet::Temper, true));
                            sharp += snaps as u32;
                            b.warms(i, to, if snaps { BRITTLE } else { k.frail });
                        }
                    })?;
                    if sharp > 0 { self.because(|| format!("{sharp} hot grains chilled at once: brittle")); }
                }
                None if harm == Harm::Cold => { self.frost(x, y, 0.4 + 0.15 * much as f32, much as f32); }
                None => if !self.ignite_by(x, y, 0., Spark::You) { if self.pools.at(x, y).is_none() { return Err("Nothing there will take fire"); } self.pools.warm(x, y, much as f32 * 20.); },
            },
            Harm::Charge => {
                let (x, y) = match what { Some(What::Mob(id)) => self.mobs.iter().find(|m| m.id == id).map_or((x, y), |m| (m.x, m.y)), _ => (x, y) };
                let n = self.events.len();
                self.arc(x, y);
                if self.events.len() == n { return Err("Nothing wet there to carry it"); }
            }
        }
        Ok(())
    }
}
/// One grain grows as hot as this, if its stuff holds warmth; or takes fire, if it is one that burns.
fn heat(b: &mut Body, i: usize, to: u8, lights: bool) {
    let s = b.skin[i];
    if s.stuff.row().warmth.takes > 0. { b.warms(i, to.smaller(ALIGHT), s.frail); } else if lights && s.stuff.row().tinder > 0. && s.heat <= ALIGHT { b.light(i); }
}
