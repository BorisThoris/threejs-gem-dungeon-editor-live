//! Where one is safe. Nobody marks a room for it: any room is asked the same question, whoever made it so. Is it shut, is it lit
//! by a fire the player has seen to, is it dry, and is there no foe in it? For as long as that is so nothing that hunts comes in. Time is
//! not stopped by a door, so what comes for those who stay too long still comes.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::sim::Target;
use crate::state::*;
use crate::tuning::{DT, haven::*};
use gem_matter::Stuff;

/// What makes a haven, one answer each.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Asks { /// No air gets out of it.
    pub shut: bool, pub lit: bool, pub dry: bool, pub empty: bool }
crate::pack::pack!(Asks { shut, lit, dry, empty });
impl Asks {
    pub fn all(self) -> bool { self.shut && self.lit && self.dry && self.empty }
}

/// The room the player is in, or has just left, and how it stands with it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Haven {
    pub room: i32, /// 0 to 1. It climbs while all of it is so, and while it does not `holds` fall back down.
    pub level: f32, /// Nothing that hunts comes in: from when `level` was 1 until it is 0.
    pub holds: bool, pub asks: Asks, /// Where the air gets out, if it does.
    pub leak: Option<(f32, f32)>, /// It has been said on this floor what this is.
    pub told: bool,
}
crate::pack::pack!(Haven { room, level, holds, asks, leak, told });
impl Default for Haven { fn default() -> Haven { Haven { room: -1, level: 0., holds: false, asks: Asks::default(), leak: None, told: false } } }
impl Haven {
    /// It holds, and will not for much longer.
    pub fn wavers(&self) -> bool { self.holds && !self.asks.all() }
}

/// Means harm, awake or not. People do not, and a Reaper that has sat down has not come for anybody.
fn foe(m: &Mob) -> bool { !m.gone && m.mode != Mode::Dead && (m.kind == MobKind::Sentry || m.kind == MobKind::Reaper && m.mode != Mode::Kneel || m.fightable() && !crate::folk::is(m.kind) && !crate::appetite::small(m.kind)) }
/// Is after somebody now.
fn hunts(m: &Mob) -> bool { foe(m) && matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack) }

impl World {
    /// The whole question, of any room.
    pub fn asks(&self, room: usize) -> Asks {
        let stone = self.warded(room);
        Asks { shut: stone || self.room_leaks(room).is_none(), lit: stone || self.room_lit(room), dry: stone || self.room_dry(room), empty: self.room_empty(room) }
    }
    fn room_empty(&self, room: usize) -> bool { !self.mobs.iter().any(|m| foe(m) && (self.in_or_at(room, m.x, m.y) || m.kind == MobKind::Reaper && self.in_walls(room, m.x, m.y))) }
    /// A Ward Stone lies in it, and answers for all that is not somebody.
    fn warded(&self, room: usize) -> bool { self.sim.wards.iter().any(|w| w.0 == room) }
    /// The Warden goes by.
    pub(crate) fn keeps_out(&self, room: i32) -> bool { room >= 0 && (self.havens().any(|h| h.holds && h.room == room) || self.warded(room as usize)) }
    fn in_or_at(&self, room: usize, x: f32, y: f32) -> bool {
        let i = self.floor.idx(x, y);
        self.floor.room_at[i] == room as i16 || usize::try_from(self.floor.door_at[i]).is_ok_and(|d| self.floor.doors[d].room == room)
    }
    /// In a room or in the rock around it, which is no way off for what walks through rock.
    fn in_walls(&self, room: usize, x: f32, y: f32) -> bool {
        let (r, near) = (&self.floor.rooms[room], crate::tuning::REAPER_TOUCH);
        x > r.x as f32 - near && x < (r.x + r.w) as f32 + near && y > r.y as f32 - near && y < (r.y + r.h) as f32 + near
    }
    /// In the haven there is, if there is one.
    pub fn in_haven(&self, x: f32, y: f32) -> bool { self.havens().any(|h| h.holds && self.in_or_at(h.room as usize, x, y)) }

    /// Where air let go in a room would get out. A leaf stops it, but not while somebody is at it who wants in; planks do then, too.
    /// A room with no way in at all is nobody's refuge, and leaks as one with no walls would.
    fn room_leaks(&self, room: usize) -> Option<(f32, f32)> {
        let f = &self.floor;
        let r = &f.rooms[room];
        let spot = |i: usize| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
        if !f.doors.iter().any(|d| d.room == room) { return Some((r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.)); }
        if let Some(t) = f.things.iter().find(|t| t.kind == ThingKind::Slab && t.state == 3 && !t.gone && t.room == room) { return Some((t.x, t.y)); }
        let mut been = vec![false; f.tiles.len()];
        let mut go: Vec<usize> = (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| (y * f.w + x) as usize)).filter(|&i| f.room_at[i] == room as i16 && f.tiles[i].open()).collect();
        for &i in &go { been[i] = true; }
        while let Some(i) = go.pop() {
            // Out in a passage, in another room or under the sky. What was dug into the rock and leads nowhere is only more of this one.
            let (x, y) = spot(i);
            if f.room_at[i] != room as i16 && !f.opened.contains(&i) || f.under_sky(x, y) { return Some((x, y)); }
            for n in [i + 1, i - 1, i + f.w as usize, i - f.w as usize] {
                if been[n] || !f.tiles[n].open() { continue; }
                been[n] = true;
                match usize::try_from(f.door_at[n]) { Ok(d) => if !self.stops_air(d) { return Some(f.doors[d].center()); }, _ => go.push(n) }
            }
        }
        None
    }
    fn stops_air(&self, i: usize) -> bool {
        let d = &self.floor.doors[i];
        if d.kind == DoorKind::Crack { return d.open == 0.; }
        if d.locked || d.barred || d.grate_until > self.time || self.iced(i) { return true; }
        let (x, y) = d.center();
        d.kind != DoorKind::Arch && !d.broken && !self.mobs.iter().any(|m| hunts(m) && (m.x - x).hypotenuse(m.y - y) < AT_THE_DOOR)
    }
    /// A fire the player has lit or trimmed, and none that has got loose. The dungeon's own do not count: no room is a haven until
    /// somebody makes it one.
    fn room_lit(&self, room: usize) -> bool {
        let f = &self.floor;
        f.things.iter().any(|t| t.room == room && !t.gone && is_kept_fire(t)) && !self.room_burns(room)
    }
    fn room_burns(&self, room: usize) -> bool { self.fires.iter().any(|k| k.heat > 0. && self.floor.room_at[(k.y * self.floor.w + k.x) as usize] == room as i16) }
    /// Nothing stands or runs in it but a splash. What has set, is frozen or lies in heaps is only floor.
    pub fn room_dry(&self, room: usize) -> bool {
        let (f, r) = (&self.floor, &self.floor.rooms[room]);
        if (r.y..r.y + r.h).any(|y| (r.x..r.x + r.w).any(|x| { let i = (y * f.w + x) as usize; f.room_at[i] == room as i16 && f.tiles[i] == Tile::Water })) { return false; }
        let runs = |s: Stuff| s.row().flow.is_some() && s.row().warmth.melts.is_none() && gem_matter::bank::rests(s).is_none();
        let wet: f32 = self.pools.cells.iter().filter(|c| runs(c.stuff)).filter(|c| { let (x, y) = self.pools.spot(c.at); f.room_of(x, y) == room as i32 }).map(|c| c.deep / c.stuff.row().flow.map_or(1., |f| f.stands)).sum();
        wet < PUDDLE
    }

    /// The fire the player looks at, if it is one.
    fn fire_faced(&self) -> Option<usize> { match self.target()?.0 { Target::Thing(i) if is_hearth(self.floor.things.get(i)?) => Some(i), _ => None } }
    /// It burns low: nobody has seen to it.
    pub(crate) fn fire_low(&self) -> bool { self.fire_faced().is_some_and(|i| !is_kept_fire(&self.floor.things[i])) }
    /// Whoever works at a fire has seen to it.
    pub(crate) fn sees_to_fire(&mut self) { if let Some(i) = self.fire_faced() { self.floor.things[i].state = TENDED; } }

    pub(crate) fn haven_step(&mut self) {
        let here = self.player.room;
        let mut h = self.haven;
        // One that holds goes on for a little without anybody in it.
        if h.room != here && !h.holds { h = Haven { room: here, told: h.told, ..Default::default() }; }
        if h.room < 0 { self.haven = h; return; }
        let was = h;
        if self.sim.beat.is_multiple_of(ASKED_EVERY) || h.room != self.haven.room {
            h.asks = self.asks(h.room as usize);
            h.leak = if h.asks.shut { None } else { self.room_leaks(h.room as usize) };
        }
        // Nobody is safe for a quarter of a second with somebody in the room.
        h.asks.empty = self.room_empty(h.room as usize);
        let good = h.asks.all() && h.room == here;
        h.level = if !h.asks.empty { 0. } else if good { (h.level + DT / TAKES).smaller(1.) } else { (h.level - DT / FAILS).larger(0.) };
        h.holds = h.level >= 1. || h.holds && h.level > 0.;
        self.haven = h;
        let (x, y) = (self.player.x, self.player.y);
        if h.holds != was.holds {
            self.sim.dirty = true;
            self.emit(if h.holds { Ev::HavenHolds } else { Ev::HavenGoes }, x, y, 0.);
            // Above, nothing comes.
            if h.holds && !self.is_above() && !std::mem::replace(&mut self.haven.told, true) { self.say("You are safe in here while the door is shut and the fire burns. Stay too long, and something will come for you."); }
            if !h.holds && !h.asks.empty && h.room == here { self.say("You are not alone in here any more."); }
        }
        if h.wavers() && !was.wavers() && h.room == here {
            self.emit(Ev::HavenWavers, x, y, 0.);
            // Each of them whole in its `say`: that is where the interface's test looks for them.
            if !h.asks.shut { self.say("The room is open. You will not be safe here for long."); }
            else if self.room_burns(h.room as usize) { self.say("Fire is loose in here. You will not be safe for long."); }
            else if !h.asks.lit { self.say("The fire is out. You will not be safe here for long."); }
            else { self.say("The floor is wet. You will not be safe here for long."); }
        }
    }
    /// Whoever hunts does not get over the sill of a haven. Only the Reaper does.
    pub(crate) fn haven_turns(&self, mobs: &mut [Mob]) {
        if !self.havens().any(|h| h.holds) { return; }
        for m in mobs.iter_mut().filter(|m| foe(m) && m.kind != MobKind::Reaper) {
            if self.in_haven(m.x, m.y) && !self.in_haven(m.px, m.py) { (m.x, m.y) = (m.px, m.py); m.room = self.floor.room_of(m.x, m.y); }
        }
    }
    /// How much of a sound made here is left outside.
    pub(crate) fn haven_hushes(&self, x: f32, y: f32) -> f32 { if self.in_haven(x, y) { HUSHES } else { 1. } }
    /// How much a flame here sways: as ever, not at all where it is quiet, or too much where that is about to end.
    pub fn sways(&self, x: f32, y: f32) -> f32 {
        if self.haven.level <= 0. || self.floor.room_of(x, y) != self.haven.room { 1. } else if self.haven.wavers() { 1. + (1. - self.haven.level) * 2. } else { 1. - self.haven.level }
    }
    /// The air on its way out of a haven that is no longer shut, as `draught` has it.
    pub(crate) fn haven_leaks(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (h, to) = (&self.haven, self.haven.leak?);
        if !h.wavers() || self.floor.room_of(x, y) != h.room { return None; }
        let (dx, dy) = (to.0 - x, to.1 - y);
        let k = (0.35 + 0.65 * (1. - h.level)) / dx.hypotenuse(dy).larger(0.05);
        Some((dx * k, dy * k))
    }
}
