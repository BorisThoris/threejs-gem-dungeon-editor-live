//! What there is one of in a whole run, if there is one: a room that somebody will tell of. None of them holds anything to
//! take or sets anybody on whoever comes. A bell that says what is hollow, once, and is better not rung again; the bones of
//! something that was there before the walls; and a roof that is a map of the floor, for whoever puts the lamp down.
//!
//! Which it is and how far down goes by the seed, with dice of its own. Paper in a coffer on that floor may say where.

use crate::map::*;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{FLOORS, noise, wonders::*};
use gem_matter::Figure;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wonder { Bell, Giant, Stars }
impl Wonder {
    pub const ALL: [Wonder; 3] = [Wonder::Bell, Wonder::Giant, Wonder::Stars];
    fn line(self) -> &'static str {
        match self {
            Wonder::Bell => "A bell, taller than you are, and no rope to it. Cast in the rim: ONCE.",
            Wonder::Giant => "Ribs. You could ride a horse between them. The walls were built round it.",
            Wonder::Stars => "Somebody has put out every light in here, on purpose.",
        }
    }
    /// What is written about it by somebody who has been there.
    fn word(self) -> &'static str { match self { Wonder::Bell => "It is still hung. Strike it once and listen", Wonder::Giant => "I lay down in its hand and slept", Wonder::Stars => "Put the lantern down, and wait, and look up" } }
}
/// What a thing of the kind `Wonder` is, by its `n`.
pub fn part(t: &Thing) -> Figure { [Figure::Bell, Figure::Skull, Figure::Rib][t.n.clamp(0, 2) as usize] }

#[derive(Clone, Debug)]
pub struct Marvel { pub what: Wonder, pub room: usize, /// The middle of it; and where the roof shines.
    pub at: (f32, f32), pub lights: Vec<(f32, f32)>, /// Somebody has been in.
    pub seen: bool, /// How often it has been rung, and when last. For the roof: how long it has been looked at, and whether that was enough.
    pub rung: u32, pub since: f32, pub dark: f32, pub read: bool }
crate::pack::pack!(Marvel { what, room, at, lights, seen, rung, since, dark, read });
crate::pack::pack_all!(Wonder);

impl World {
    /// Before secrets and coffers, which leave its room alone: there are few that would do. It was a plain one, and nothing in
    /// it that anybody needs is moved.
    pub(crate) fn lay_wonder(&mut self) {
        self.wonder = None;
        // One or the other: a run that has an odd place has no wonder, wherever that is.
        if self.depth > FLOORS || self.odds.draw.what.is_some() { return; }
        let mut rng = Rng::named(self.floor.seed, "wonder");
        // Drawn alike on every floor of a run, so that only one of them has it.
        let (deep, off) = (rng.int(1, FLOORS as i32) as u32, rng.int(0, 2) as usize);
        if deep != self.floor.depth { return; }
        let mut rooms: Vec<usize> = self.floor.rooms.iter().filter(|r| r.kind == RoomKind::Normal && r.dist > 0 && r.w.min(r.h) >= LEAST && self.floor.made_of(r.id).is_none()).map(|r| r.id).collect();
        rng.shuffle(&mut rooms);
        for k in 0..3 {
            let what = Wonder::ALL[(k + off) % 3];
            for &r in &rooms {
                let done = match what { Wonder::Bell => self.wonder_bell(r), Wonder::Giant => self.wonder_giant(r), Wonder::Stars => self.wonder_stars(r, &mut rng) };
                let Some((at, lights)) = done else { continue };
                self.wonder = Some(Marvel { what, room: r, at, lights, seen: false, rung: 0, since: -99., dark: 0., read: false });
                self.sim.dirty = true;
                return;
            }
        }
    }
    fn mid_of(&self, r: usize) -> (f32, f32) { let r = &self.floor.rooms[r]; (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.) }
    /// Whether these tiles can be stood on by something without shutting anybody in or out.
    fn spares(&self, at: &[(f32, f32)]) -> bool {
        let whole = self.floor.reachable(false);
        let mut with = self.floor.clone();
        let own: Vec<usize> = at.iter().map(|p| with.idx(p.0, p.1)).collect();
        for i in &own { with.flags[*i] |= SOLID; }
        own.iter().all(|i| whole[*i]) && with.reachable(false).iter().enumerate().all(|(k, r)| *r || !whole[k] || own.contains(&k))
    }
    /// The roof goes up over a room.
    fn vaults(&mut self, r: usize) { for i in 0..self.floor.tiles.len() { if self.floor.room_at[i] == r as i16 && self.floor.tiles[i].open() && self.floor.door_at[i] < 0 { self.floor.ceil[i] = self.floor.ceil[i].max(HIGH); } } }

    fn wonder_bell(&mut self, r: usize) -> Option<((f32, f32), Vec<(f32, f32)>)> {
        let mid = self.mid_of(r);
        let far = |p: &(f32, f32)| (p.0 - mid.0).hypot(p.1 - mid.1);
        let bare = self.bare_floor(r);
        // Room to walk all round it.
        let round = |p: &(f32, f32)| (0..9).all(|k| bare.contains(&(p.0 + (k % 3 - 1) as f32, p.1 + (k / 3 - 1) as f32)));
        let at = bare.iter().copied().filter(|p| far(p) < OFF_MID && round(p) && !self.mobs.iter().any(|m| (m.x - p.0).hypot(m.y - p.1) < 1.6)).min_by(|a, b| far(a).total_cmp(&far(b)))?;
        if !self.spares(&[at]) { return None; }
        self.floor.add_thing(ThingKind::Wonder, at.0, at.1, r).n = 0;
        self.vaults(r);
        Some((at, vec![]))
    }
    fn wonder_giant(&mut self, r: usize) -> Option<((f32, f32), Vec<(f32, f32)>)> {
        let room = &self.floor.rooms[r];
        let (along, long) = if room.w >= room.h { ((1., 0.), room.w) } else { ((0., 1.), room.h) };
        let across = (along.1, along.0);
        let mid = self.mid_of(r);
        let c = (mid.0.floor() + 0.5, mid.1.floor() + 0.5);
        let bare = self.bare_floor(r);
        let free = |p: &(f32, f32)| bare.contains(p) && !self.mobs.iter().any(|m| (m.x - p.0).hypot(m.y - p.1) < 1.2);
        let n = long / 2 - 2;
        // `o`: so far off the middle line, if that is where the floor is clear. The head at one end or the other, as many ribs as
        // there is room for behind it, and nothing on the floor between them: who comes in looks it in the face.
        let spot = |o: i32, k: i32, s: f32| (c.0 + along.0 * k as f32 + across.0 * (s + o as f32), c.1 + along.1 * k as f32 + across.1 * (s + o as f32));
        let laid = |o: i32, head: i32, way: i32| {
            let mut ribs = vec![];
            for j in 1..=PAIRS {
                let k = head + way * (1 + 2 * j);
                if k.abs() > n || !(0..=1 + 2 * j).all(|i| bare.contains(&spot(o, head + way * i, 0.))) { break; }
                for s in [-2., 2.] { let p = spot(o, k, s); if free(&p) { ribs.push((p, s)); } }
            }
            ribs
        };
        let (o, head, way) = [0, 1, -1, 2, -2].into_iter().flat_map(|o| [(o, -n, 1), (o, n, -1)]).filter(|h| free(&spot(h.0, h.1, 0.))).rev().max_by_key(|h| laid(h.0, h.1, h.2).len())?;
        let ribs = laid(o, head, way);
        if ribs.len() < RIBS { return None; }
        let own: Vec<(f32, f32)> = ribs.iter().map(|b| b.0).chain([spot(o, head, 0.)]).collect();
        if !self.spares(&own) { return None; }
        for (p, s) in ribs { let t = self.floor.add_thing(ThingKind::Wonder, p.0, p.1, r); (t.n, t.face) = (2, (-across.1 * s).atan2(-across.0 * s)); }
        // It has come loose, and looks back along its own bones at whoever walks up between them.
        let at = spot(o, head, 0.);
        let t = self.floor.add_thing(ThingKind::Wonder, at.0, at.1, r);
        (t.n, t.face) = (1, (along.1 * way as f32).atan2(along.0 * way as f32));
        self.vaults(r);
        Some((at, vec![]))
    }
    fn wonder_stars(&mut self, r: usize, rng: &mut Rng) -> Option<((f32, f32), Vec<(f32, f32)>)> {
        // Whatever burns there for a reason goes on burning, and then it is not dark enough.
        if self.floor.things.iter().any(|t| !t.gone && t.room == r && matches!(t.kind, ThingKind::Forge | ThingKind::Cauldron | ThingKind::Lamp | ThingKind::Sac | ThingKind::Font)) { return None; }
        for t in self.floor.things.iter_mut().filter(|t| t.room == r) { match t.kind { ThingKind::Torch => t.gone = true, ThingKind::Brazier => t.on = false, _ => {} } }
        self.vaults(r);
        let q = &self.floor.rooms[r];
        let (nx, ny) = ((q.w / 4).max(1), (q.h / 4).max(1));
        let mut lights = vec![];
        for j in 0..ny { for i in 0..nx {
            let p = (q.x as f32 + (i as f32 + 0.5) * q.w as f32 / nx as f32 + rng.between(-0.4, 0.4), q.y as f32 + (j as f32 + 0.5) * q.h as f32 / ny as f32 + rng.between(-0.4, 0.4));
            // Not through a wall.
            if (-1..=1).all(|a| (-1..=1).all(|b| self.floor.room_of(p.0 + a as f32 * 1.7, p.1 + b as f32 * 1.7) == r as i32)) { lights.push(p); }
        } }
        (!lights.is_empty()).then(|| (self.mid_of(r), lights))
    }

    // ------------------------------------------------------------ what they do
    /// A blow lands on part of one, `own` if the player struck it: a roof that comes down on a bell rings it too, but nobody is
    /// blamed for that. Says whether that is all that happens.
    pub(crate) fn wonder_struck(&mut self, i: usize, own: bool) -> bool {
        let t = &self.floor.things[i];
        if part(t) != Figure::Bell { return false; }
        let (x, y) = (t.x, t.y);
        let Some(m) = self.wonder.as_mut().filter(|m| m.what == Wonder::Bell) else { self.emit(Ev::Toll, x, y, 1.); return true };
        if self.time - m.since < STILL_RINGS { return true; }
        (m.since, m.rung) = (self.time, m.rung + 1);
        let n = m.rung;
        self.emit(Ev::Toll, x, y, n as f32);
        // Everybody hears that, and it was not here that anybody meant to be found.
        self.noise(x, y, noise::BOMB, true);
        if n > 1 { if own { self.rouse(AGAIN); self.say("You were told: once. Now they know where you are."); } return true; }
        // What is hollow answers it.
        let hollow: Vec<((f32, f32), usize)> = self.secrets.hollows.iter().filter(|h| !h.open).map(|h| (h.crack(), h.room)).chain(self.hoard.iter().map(|c| &self.floor.things[c.thing]).filter(|t| !t.on && !t.gone).map(|t| ((t.x, t.y), t.room))).collect();
        for (p, r) in &hollow {
            let r = &mut self.floor.rooms[*r];
            (r.charted, r.marked) = (true, true);
            self.events.push(Event { kind: Ev::Hollow, x: p.0, y: p.1, h: 1., n: 1., ..Default::default() });
        }
        self.say(match hollow.len() { 0 => "It goes on for a long time, and nothing answers.".into(), 1 => "It goes on for a long time. One place on this floor answers. You mark it on the map.".to_string(), n => format!("It goes on for a long time. {n} places on this floor answer. You mark them on the map.") });
        true
    }
    pub(crate) fn wonder_step(&mut self) {
        let Some(m) = &mut self.wonder else { return };
        let inside = self.player.room == m.room as i32;
        if inside && !m.seen { m.seen = true; let line = m.what.line(); self.say(line); return; }
        if m.what != Wonder::Stars || m.read { return; }
        // The lamp down, and nothing burning in there. Below nothing: it has been said that something is.
        let still = self.player.vx.hypot(self.player.vy) < 0.1;
        if !inside || !still || self.player.lamp_up { m.dark = 0.; return; }
        let f = &self.floor;
        let burns = self.fires.iter().any(|b| f.room_of(b.x as f32 + 0.5, b.y as f32 + 0.5) == m.room as i32) || f.things.iter().any(|t| !t.gone && t.on && t.room == m.room && t.kind == ThingKind::Brazier);
        if burns { if m.dark >= 0. { m.dark = -1.; self.say("Something glints up there. It is not dark enough while that burns."); } return; }
        m.dark = m.dark.max(0.) + crate::tuning::DT;
        if m.dark < LOOKS_UP { return; }
        m.read = true;
        for r in self.floor.rooms.iter_mut().filter(|r| r.kind != RoomKind::Secret) { r.charted = true; }
        self.mapped = true;
        self.emit(Ev::Read, self.player.x, self.player.y, 0.);
        self.say("Lights, one for each room, and the ways between them. It is this floor. You draw it as it stands.");
    }
    /// Whether the roof shines: only while there is nobody with a lamp to outshine it.
    pub fn wonder_shines(&self) -> bool { !(self.player.lamp_up && self.wonder.as_ref().is_some_and(|m| m.room as i32 == self.player.room)) }
    /// Whether a room is spoken for.
    pub(crate) fn wondrous(&self, room: usize) -> bool { self.wonder.as_ref().is_some_and(|m| m.room == room) || self.odd_in(room) }
    /// Paper that says where it is.
    pub(crate) fn wonder_told(&mut self) {
        let Some(m) = &self.wonder else { return };
        let (what, room) = (m.what, m.room);
        let r = &mut self.floor.rooms[room];
        (r.charted, r.marked) = (true, true);
        let name = r.name;
        self.emit(Ev::Read, self.player.x, self.player.y, 0.);
        self.say(format!("A letter, never sent. \"{name}. {}.\" You mark it on the map.", what.word()));
    }
}
