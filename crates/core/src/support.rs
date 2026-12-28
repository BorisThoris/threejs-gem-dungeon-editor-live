//! What stands on something comes down when that goes. One rule: a load rests on one thing or on one face of wall, and when
//! that is gone, whatever did it, the load says so, waits a moment, and falls. Pillars and posts hold roof, a cleat and every length of
//! its rope hold what hangs on that, a wall holds what hangs on it, and boards hold up a floor. What comes down leaves a way over it:
//! nothing here ever shuts one.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::building::Fall;
use crate::ether::Cut;
use crate::map::*;
use crate::nav;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::support::*;
use crate::tuning::building::ROOF_WARNS;
use gem_matter::V;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Load { Roof, /// One of the floor's things.
    Hangs(usize), /// The floor itself, on this tile.
    Boards(usize), /// The roof over this tile: it rests on nothing in the list, but on all of its `frame`.
    Bay(usize) }
crate::pack::pack_enum!(Load { Roof, Hangs(n), Boards(n), Bay(n) });
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum On { Thing(usize), /// A tile of wall, and what it has still to take before it lets go.
    Wall(usize, f32) }
crate::pack::pack_enum!(On { Thing(n), Wall(n, left) });
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rest { pub load: Load, pub on: On }
crate::pack::pack!(Rest { load, on });

/// Holds up anything at all.
fn holds_up(k: ThingKind) -> bool { holds_roof(k) || matches!(k, ThingKind::Cleat | ThingKind::Rope | ThingKind::Boards) }

pub(crate) fn wall_load(f: &Floor, t: &Thing) -> Rest {
    let (dx, dy) = t.out();
    Rest { load: Load::Hangs(t.id), on: On::Wall(f.idx(t.x - dx * 0.5, t.y - dy * 0.5), SHAKES) }
}

/// What rests on what, on a floor as it is drawn.
pub fn rests(f: &Floor) -> Vec<Rest> {
    f.things.iter().filter(|t| !t.gone).filter_map(|t| Some(match t.kind {
        k if holds_roof(k) && !f.courtyard_ward(t.x, t.y) => Rest { load: Load::Roof, on: On::Thing(t.id) },
        ThingKind::Cleat | ThingKind::Rope if t.on => return None, // kind: a rope that was let go bears nothing, and only these two are let go
        ThingKind::Cleat | ThingKind::Rope => Rest { load: Load::Hangs(t.n as usize), on: On::Thing(t.id) },
        ThingKind::Boards => Rest { load: Load::Boards(f.idx(t.x, t.y)), on: On::Thing(t.id) },
        ThingKind::Shelf | ThingKind::Ledge | ThingKind::Hook => wall_load(f, t),
        ThingKind::Chime if crate::festival::is_bell(t) => wall_load(f, t),
        _ => return None,
    })).collect()
}

/// Puts up what hangs, what shores a bad roof and what is only boards. Drawn from the seed, after the floor and without
/// touching how that is drawn. Nothing solid goes anywhere that it could be in the way: only where all eight tiles round it are
/// open.
pub fn rig(f: &mut Floor) {
    let mut rng = Rng::named(f.seed, &format!("rig{}", f.depth));
    let (w, reach) = (f.w, f.reachable(false));
    let mut at: Vec<(i32, i32)> = (0..f.tiles.len()).filter(|&i| reach[i] && f.room_at[i] >= 0 && f.rooms[f.room_at[i] as usize].kind == RoomKind::Normal && f.made_of(f.room_at[i] as usize).is_none()).map(|i| (i as i32 % w, i as i32 / w)).collect();
    rng.shuffle(&mut at);
    let id = |x: i32, y: i32| (y * w + x) as usize;
    let mid = |x: i32| x as f32 + 0.5;
    let mut used: Vec<(i32, i32)> = vec![];
    let (mut lamps, mut posts, mut boards) = (0, 0, 0);
    for (x, y) in at {
        if lamps >= LAMPS && posts >= POSTS && boards >= BOARDS { break; }
        if used.iter().any(|u| (u.0 - x).abs().larger((u.1 - y).abs()) < APART) { continue; }
        let room = f.room_at[id(x, y)];
        let ground = f.ground[id(x, y)];
        // So many tiles about it, dry, level if it has to be, in one room and with nothing in them.
        let clear = |f: &Floor, r: std::ops::RangeInclusive<i32>, level: bool| r.clone().all(|b| r.clone().all(|a| {
            let (p, q) = (x + a, y + b);
            p > 0 && q > 0 && p < f.w && q < f.h && { let i = id(p, q); f.tiles[i] == Tile::Floor && f.room_at[i] == room && f.door_at[i] < 0 && f.flags[i] & (SOLID | OPAQUE) == 0 && (!level || f.ground[i] == ground) }
                && !f.things.iter().any(|t| !t.gone && (t.x as i32, t.y as i32) == (p, q)) && !f.spawns.iter().any(|s| (s.x as i32, s.y as i32) == (p, q))
        }));
        if (f.start.0 - mid(x)).hypotenuse(f.start.1 - mid(y)) < 4. { continue; }
        if boards < BOARDS && ground >= -0.3 && clear(f, -1..=2, true) {
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { f.add_thing(ThingKind::Boards, mid(x + a), mid(y + b), room as usize); }
            (boards, used) = (boards + 1, [used, vec![(x, y)]].concat());
        } else if posts < POSTS && clear(f, -1..=1, false) {
            f.add_thing(ThingKind::Post, mid(x), mid(y), room as usize);
            (posts, used) = (posts + 1, [used, vec![(x, y)]].concat());
        } else if lamps < LAMPS && !f.bare(id(x, y)) && f.ceil[id(x, y)] - ground >= LAMP_ROOM && clear(f, 0..=0, false) {
            // Its rope goes over a beam to a wall that can be got at, not too near.
            let mut walls: Vec<(i32, i32, usize)> = vec![];
            for q in y - ROPE..=y + ROPE { for p in x - ROPE..=x + ROPE { for (s, d) in crate::building::SIDES.iter().enumerate() {
                if p < 2 || q < 2 || p >= f.w - 2 || q >= f.h - 2 || f.tiles[id(p, q)] != Tile::Floor || f.room_at[id(p, q)] != room || f.flags[id(p, q)] & SOLID != 0 || f.tiles[id(p - d.0, q - d.1)] != Tile::Wall || f.bare(id(p, q)) || f.door_at[id(p, q)] >= 0 { continue; }
                let far = ((p - x) as f32).hypotenuse((q - y) as f32);
                if far < 2.5 || f.things.iter().any(|t| (t.x - mid(p)).hypotenuse(t.y - mid(q)) < 1.1) || !nav::clear(f, mid(x), mid(y), mid(p), mid(q), true) { continue; }
                walls.push((p, q, s));
            } } }
            if walls.is_empty() { continue; }
            let (p, q, s) = *rng.pick(&walls);
            let d = crate::building::SIDES[s];
            let roof = f.ceil[id(x, y)];
            let lamp = f.add_thing(ThingKind::Lamp, mid(x), mid(y), room as usize);
            // Where its roof is, for whoever draws it.
            (lamp.on, lamp.t) = (true, roof);
            let lamp = lamp.id;
            let c = f.add_thing(ThingKind::Cleat, mid(p) - d.0 as f32 * 0.48, mid(q) - d.1 as f32 * 0.48, room as usize);
            (c.n, c.face) = (lamp as i32, (d.1 as f32).arctangent2(d.0 as f32));
            (lamps, used) = (lamps + 1, [used, vec![(x, y)]].concat());
        }
    }
}

impl World {
    /// Looks whether anything has lost what it stood on.
    pub(crate) fn support_step(&mut self) {
        if !self.sim.beat.is_multiple_of(4) { return; }
        for r in self.building.rests.clone() {
            let holds = match r.on {
                On::Thing(i) => !self.floor.things.get(i).is_some_and(|t| t.gone && holds_up(t.kind)),
                On::Wall(i, left) => !self.floor.tiles[i].open() && left > 0.
                    && !matches!(r.load, Load::Hangs(id) if self.floor.things.get(id).is_some_and(|t| t.kind == ThingKind::Hook && !self.floor.hook_bears(i, t))),
            };
            if holds || self.building.falls.iter().any(|f| f.load == r.load) { continue; }
            self.support_gives(r);
        }
        self.building.rests.retain(|r| match r.load { Load::Hangs(i) => self.floor.things.get(i).is_some_and(|t| !t.gone), _ => true });
    }
    /// What had lost its hold before anybody came is down already, and long out.
    pub(crate) fn support_settles(&mut self) {
        let f = &mut self.floor;
        self.building.rests.retain(|r| {
            let On::Thing(on) = r.on else { return true };
            if !f.things[on].gone { return true; }
            // A blade on a beam is not down when its rope goes: it swings. Read back it hangs or swings as it says itself.
            match r.load { Load::Roof => {} Load::Hangs(i) if f.things[i].kind == ThingKind::Pendulum => crate::pendulums::let_go(&mut f.things[i]), // kind: as in `support_gives`
                Load::Hangs(i) => f.things[i].gone = true, Load::Boards(i) => if f.lift_deck(i).is_none() { f.ground[i] -= HOLE }, Load::Bay(_) => {} }
            false
        });
    }
    /// It has nothing to stand on. It says so before it goes.
    pub(crate) fn support_gives(&mut self, r: Rest) {
        if let (Load::Roof, On::Thing(i)) = (r.load, r.on) {
            let (x, y) = { let t = &self.floor.things[i]; (t.x, t.y) };
            self.frame_at(self.floor.idx(x, y));
            self.building.rests.retain(|q| *q != r);
            self.frame_loses(i);
            self.emit(Ev::PillarGives, x, y, ROOF_WARNS);
            self.noise(x, y, crate::tuning::noise::HIT, true);
            return;
        }
        let (thing, (x, y)) = match (r.load, r.on) {
            (Load::Hangs(i), _) => (i, { let t = &self.floor.things[i]; (t.x, t.y) }),
            (_, On::Thing(i)) => (i, { let t = &self.floor.things[i]; (t.x, t.y) }),
            _ => return,
        };
        // What is held up to one side does not come down but swings, and that can be seen for long enough.
        if self.floor.things[thing].kind == ThingKind::Pendulum { self.building.rests.retain(|q| *q != r); self.blade_goes(thing); return self.rope_falls(thing); } // kind: a blade swings on when its rope goes, and does not drop where it hung
        if self.floor.things[thing].kind == ThingKind::Grate { self.building.rests.retain(|q| *q != r); self.grate_goes(thing); return self.rope_falls(thing); }
        let (warns, say) = match r.load { Load::Roof | Load::Bay(_) => return, Load::Hangs(_) => (DROPS_IN, ""), Load::Boards(_) => (BOARDS_IN, "The boards are going.") };
        if self.propped(x, y) || self.mason_braces(x, y) { return; }
        self.building.falls.push(Fall { thing, x, y, at: self.time + warns, load: r.load, loose: false });
        self.emit(Ev::Creak, x, y, warns);
        self.noise(x, y, crate::tuning::noise::HIT, true);
        if !say.is_empty() && self.beside(x, y) { self.say(say); }
    }
    /// Something heavy has hit a tile of wall: what hangs on it feels that.
    pub(crate) fn support_shaken(&mut self, wall: usize, force: f32) { for r in &mut self.building.rests { if let On::Wall(i, left) = &mut r.on && *i == wall { *left -= force; } } }

    /// And there it goes.
    pub(crate) fn support_lands(&mut self, f: Fall) {
        self.building.rests.retain(|r| r.load != f.load);
        match f.load {
            Load::Roof | Load::Bay(_) => {}
            Load::Hangs(i) => {
                if self.floor.things[i].gone { return; }
                let (lit, fed) = { let t = &self.floor.things[i]; (t.on, self.feeds_on(t)) };
                self.crushes(f.x, f.y, LAMP_R, LAMP_HURTS, "what hung over you");
                self.smash(i);
                self.rope_falls(i);
                self.rouse_about(f.x, f.y);
                // What fed its flame runs out, lit or not; if it was, whatever is there and burns catches.
                if let Some((s, much)) = fed { self.pour(s, f.x, f.y, much); if lit { self.ignite(f.x, f.y, 0.); } }
            }
            Load::Boards(i) => {
                // What was only boards is a hole a step deep, and what stood on them is in it.
                if self.deck_goes(i).is_some() { self.floor.things[f.thing].gone = true; self.events.push(Event { kind: Ev::Smash, x: f.x, y: f.y, cells: gem_matter::Figure::Boards as u64 + 1, ..Default::default() }); return self.noise(f.x, f.y, crate::tuning::noise::SMASH, true); }
                self.floor.sink(i, HOLE);
                self.sim.dirty = true;
                self.floor.things[f.thing].gone = true;
                self.flies_off(gem_matter::Stuff::Wood, crate::flakes::colour(gem_matter::Stuff::Wood), 160, (f.x, f.y, 0.05), None, 1.6, 1.8);
                self.events.push(Event { kind: Ev::Smash, x: f.x, y: f.y, cells: gem_matter::Figure::Boards as u64 + 1, ..Default::default() });
                self.noise(f.x, f.y, crate::tuning::noise::SMASH, true);
                for k in 0..self.floor.things.len() { let t = &self.floor.things[k]; if !t.gone && is_breakable(t.kind) && self.floor.idx(t.x, t.y) == i && !is_hung(t.kind) { self.smash(k); } }
                for m in &mut self.mobs { if !m.gone && m.h < 0.4 && m.fightable() && self.floor.idx(m.x, m.y) == i { m.set(Mode::Stagger); m.timer = 0.9; } }
            }
        }
    }
    fn rouse_about(&mut self, x: f32, y: f32) { self.noise(x, y, crate::tuning::noise::SMASH, true); }
    /// It comes down on whoever is under it, from above.
    pub(crate) fn crushes(&mut self, x: f32, y: f32, r: f32, damage: i32, says: &'static str) {
        self.each(|w| {
            if (w.player.x - x).hypotenuse(w.player.y - y) < r && !w.floor.sheltered(w.player.x, w.player.y, w.player.z) {
                // A roof is stone, and there is more of it than of whatever hangs.
                let (weight, of) = if damage >= crate::tuning::building::ROOF_HURTS { (3., gem_matter::Stuff::Stone) } else { (2., gem_matter::Stuff::Iron) };
                w.felled_on(says, x, y, crate::wounds::Strike::of(gem_matter::arms::Force { weight, ..gem_matter::arms::Force::BLUNT }, of, 1.7));
            }
        });
        let mut mobs = std::mem::take(&mut self.mobs);
        // Nothing about it is sharp.
        self.sim.force = Some(gem_matter::arms::Force::BLUNT);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && (m.x - x).hypotenuse(m.y - y) < r + if m.kind == MobKind::Crown { 1.2 } else { 0. }) {
            if self.floor.sheltered(m.x, m.y, m.z) { continue; }
            let roof = damage >= crate::tuning::building::ROOF_HURTS;
            if m.kind == MobKind::Warden { if roof { self.trap(m, false); } }
            else if m.kind == MobKind::Crown { if roof && self.time > self.sim.buried { self.sim.buried = self.time + 2.; self.crown_buried(m); } }
            else if m.fightable() { self.wound(m, damage, (m.y - y).arctangent2(m.x - x), 0.2, Cut::Ball { eye: V(m.x, m.y, 2.5), dir: V(0., 0., -1.) }); }
        }
        self.sim.force = None;
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// Somewhere something is about to come down on.
    pub(crate) fn overhung(&self, x: f32, y: f32) -> bool { self.building.falls.iter().any(|f| (f.x - x).hypotenuse(f.y - y) < match f.load { Load::Bay(_) => 1., _ => LAMP_R }) || self.coming_down(x, y) }
}
impl Floor {
    /// The ground on a tile gives way by so much. Whoever has a picture of the floor is told as they are of a wall that falls.
    pub(crate) fn sink(&mut self, i: usize, by: f32) { self.ground[i] -= by; self.opened.push(i); }
}
