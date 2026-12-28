//! Between two floors: a small room at the foot of one stair, with the door to the next floor in it. The door above has fallen
//! shut, and until the one below is opened nothing down there moves and no time counts. There is one scuttle of coal in it and
//! there are two cold hearths, under a frozen font and in a forge, so what it is burnt for is a choice. Wood carried down burns
//! as well. A fire lit here is a fire like any other: with it the landing is a haven by the same question as every room.
//!
//! It is dug into the rock beside the room that a floor begins in, after the floor is drawn, so no floor comes out differently
//! for having one. Where there is no rock for it there is none, and the stair ends where it always did.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Delver;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, landing::*};
use gem_matter::Stuff;

/// How it stands with the landing of this floor.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Landing {
    /// The next floor is come to by the stair, and is to have one.
    pub(crate) due: bool, pub on: bool, /// Its number among the floor's rooms.
    pub room: usize, /// The door that one came in by, and the one that leads out.
    pub above: usize, pub below: usize, /// Where the floor itself begins, on the other side of that.
    pub under: (f32, f32), /// The door below has been opened.
    pub left: bool,
    arrive: (f32, f32), face: f32, /// Where a slab is laid, once the floor has its furniture.
    slab: (f32, f32), /// Seconds until whoever came after the player is heard at the door above, and how many knocks are left of it.
    knocks_in: f32, knocks: u8,
}
crate::pack::pack!(Landing { due, on, room, above, below, under, left, arrive, face, slab, knocks_in, knocks });
impl Landing {
    /// For a save that somebody has made up.
    pub(crate) fn sane(&self, on: impl Fn(f32, f32) -> bool) -> bool { [self.under, self.arrive, self.slab].iter().all(|p| on(p.0, p.1)) && self.knocks <= KNOCKS }
}
/// What a cold hearth can be lit with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fuel { /// The thing it lies in.
    Coal(usize), Wood }

/// Where one fits: the doorway in the wall of the room below, the way out of it into the rock, how long that is, and in which
/// columns it comes out in the landing. The door above is always in the middle.
struct Fit { x: i32, y: i32, d: (i32, i32), long: i32, lane: i32 }
impl Fit {
    /// A tile of it, counted across from its left wall and away from the lower door. The throat is before 0.
    fn tile(&self, a: i32, b: i32) -> (i32, i32) {
        let (s, far) = ((self.d.1.abs(), self.d.0.abs()), self.long + b);
        (self.x + self.d.0 * far + s.0 * (a - self.lane), self.y + self.d.1 * far + s.1 * (a - self.lane))
    }
    fn mid(&self, a: i32, b: i32) -> (f32, f32) { let (x, y) = self.tile(a, b); (x as f32 + 0.5, y as f32 + 0.5) }
    /// Everything that is dug: the throat with the lower door in it, the room, and the doorway above.
    fn dug(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let lane = |from: i32, b: i32| (from..from + 2).map(move |a| (a, b));
        (-self.long..0).flat_map(move |b| lane(self.lane, b)).chain(lane(LANE, DEEP)).chain((0..DEEP).flat_map(|b| (0..WIDE).map(move |a| (a, b))))
    }
}

impl Floor {
    /// The nearest place in the rock to where the floor begins, if there is one.
    fn landing_fits(&self) -> Option<Fit> {
        let (w, h) = (self.w, self.h);
        let id = |x: i32, y: i32| (y * w + x) as usize;
        let home = self.room_at[self.idx(self.start.0, self.start.1)];
        if home < 0 { return None; }
        let r = &self.rooms[home as usize];
        let rock = |x: i32, y: i32| x > 0 && y > 0 && x < w - 1 && y < h - 1 && !self.tiles[id(x, y)].open() && self.door_at[id(x, y)] < 0;
        let sill = |x: i32, y: i32| { let i = id(x, y); self.tiles[i] == Tile::Floor && self.room_at[i] == home && self.flags[i] & SOLID == 0 && self.ground[i] == 0. };
        let mut best: Option<(f32, Fit)> = None;
        for y in (r.y - 1).max(2)..(r.y + r.h + 1).smaller(h - 2) { for x in (r.x - 1).max(2)..(r.x + r.w + 1).smaller(w - 2) {
            if !rock(x, y) { continue; }
            for d in [(0i32, -1i32), (1, 0), (0, 1), (-1, 0)] {
                let s = (d.1.abs(), d.0.abs());
                if !sill(x - d.0, y - d.1) || !sill(x - d.0 + s.0, y - d.1 + s.1) { continue; }
                let (cx, cy) = (x as f32 + 0.5 + s.0 as f32 * 0.5, y as f32 + 0.5 + s.1 as f32 * 0.5);
                if self.things.iter().any(|t| !t.gone && (t.x - cx).hypotenuse(t.y - cy) < if is_hung(t.kind) { HUNG_OFF } else { THINGS_OFF }) || self.doors.iter().any(|o| (o.center().0 - cx).hypotenuse(o.center().1 - cy) < DOORS_OFF) { continue; }
                // In the middle if it can be, or as near to it as there is rock.
                for (long, lane) in (1..=THROAT).flat_map(|k| [LANE, LANE - 1, LANE + 1, LANE - 2, LANE + 2].map(|l| (k, l))) {
                    let fit = Fit { x, y, d, long, lane };
                    let cost = long as f32 * 3. + (lane - LANE).abs() as f32 + (cx - self.start.0).hypotenuse(cy - self.start.1);
                    if best.as_ref().is_some_and(|b| cost >= b.0) { continue; }
                    // Rock all through, and a wall's breadth of it round about.
                    let sound = (-long..0).all(|b| (lane - 1..=lane + 2).all(|a| { let t = fit.tile(a, b); rock(t.0, t.1) }))
                        && (-1..=DEEP + 1).all(|b| (-1..=WIDE).all(|a| { let t = fit.tile(a, b); rock(t.0, t.1) }));
                    if sound { best = Some((cost, fit)); }
                }
            }
        } }
        best.map(|b| b.1)
    }

    /// Digs one, and puts in it what stands there.
    pub(crate) fn lay_landing(&mut self) -> Option<Landing> {
        let fit = self.landing_fits()?;
        let (room, home, w) = (self.rooms.len(), self.room_of(self.start.0, self.start.1) as usize, self.w);
        let id = |t: (i32, i32)| (t.1 * w + t.0) as usize;
        // A doorway is in no room, like every other.
        for (a, b) in fit.dug() {
            let i = id(fit.tile(a, b));
            (self.tiles[i], self.flags[i], self.room_at[i], self.ground[i], self.ceil[i]) = (Tile::Floor, 0, if b == -fit.long || b == DEEP { -1 } else { room as i16 }, 0., if (0..DEEP).contains(&b) { ROOF } else { DOOR_H });
        }
        // What was only rock beside it is a wall now, and as high as what it stands by.
        for (a, b) in fit.dug() { let (x, y) = fit.tile(a, b); for j in y - 1..=y + 1 { for i in x - 1..=x + 1 {
            let k = id((i, j));
            if self.tiles[k].open() { continue; }
            (self.tiles[k], self.flags[k]) = (Tile::Wall, SOLID | OPAQUE);
            (self.ground[k], self.ceil[k]) = (self.ground[k].smaller(0.), self.ceil[k].larger(ROOF));
        } } }
        let (p, q) = (fit.tile(0, -fit.long), fit.tile(WIDE - 1, DEEP));
        let (x, y) = (p.0.smaller(q.0), p.1.smaller(q.1));
        self.rooms.push(Room { id: room, kind: RoomKind::Landing, cx: 0, cy: 0, x, y, w: (p.0 - q.0).abs() + 1, h: (p.1 - q.1).abs() + 1, dist: 0, biome: Biome::Timber, links: vec![home], name: "The Landing", visited: true, charted: true, marked: false, felt: false });
        self.rooms[home].links.push(room);
        let mut hang = |from: i32, b: i32, other: usize, locked: bool| {
            let (x, y) = fit.tile(from, b);
            let n = self.doors.len();
            for a in from..from + 2 { self.door_at[id(fit.tile(a, b))] = n as i16; }
            self.doors.push(Door { kind: DoorKind::Door, x, y, across: fit.d.0 != 0, room, other, open: 0., locked, barred: false, grate_until: 0., jammed: false, seen: true, hits: 0, broken: false, wide: 2, away: false });
            n
        };
        let (below, above) = (hang(fit.lane, -fit.long, home, false), hang(LANE, DEEP, room, true));

        // Out of each wall, as an angle: from the left, from the right, from the lower door and from the upper.
        let turn = |d: (i32, i32)| (d.1 as f32).arctangent2(d.0 as f32);
        let side = (fit.d.1.abs(), fit.d.0.abs());
        let (left, right, low, high) = (turn(side), turn((-side.0, -side.1)), turn(fit.d), turn((-fit.d.0, -fit.d.1)));
        let mut put = |kind: ThingKind, a: i32, b: i32, face: f32| {
            let (x, y) = fit.mid(a, b);
            let back = if is_hung(kind) { 0.48 } else { 0. };
            let t = self.add_thing(kind, x - face.cosine() * back, y - face.sine() * back, room);
            t.face = face;
            t.id
        };
        let font = put(ThingKind::Font, 0, 3, left);
        put(ThingKind::Forge, WIDE - 1, 3, right);
        // Out of the way of the lower door, on whichever side that is, and not before the water where both are on one.
        let coal = if fit.lane > LANE { put(ThingKind::Scuttle, 0, 2, left) } else { put(ThingKind::Scuttle, WIDE - 1, if fit.lane < LANE { 2 } else { 1 }, right) };
        let water = put(ThingKind::Barrel, if fit.lane < LANE { WIDE - 1 } else { 0 }, 0, low);
        put(ThingKind::Bed, 0, 5, left);
        for (a, b, face) in [(if fit.lane > LANE { fit.lane - 1 } else { fit.lane + 2 }, 0, low), (LANE + 2, DEEP - 1, high)] { put(ThingKind::Torch, a, b, face); }
        (self.things[font].on, self.things[font].state) = (true, FROZEN);
        (self.things[coal].n, self.things[water].n) = (1, 1);
        let (a, b) = (fit.mid(LANE, DEEP - 1), fit.mid(LANE + 1, DEEP - 1));
        Some(Landing { on: true, room, above, below, under: self.start, arrive: ((a.0 + b.0) / 2., (a.1 + b.1) / 2.), face: high, slab: fit.mid(WIDE - 1, DEEP - 2), ..Landing::default() })
    }
}

impl World {
    /// On the landing over a floor, hurt and with a blunt blade, for whoever wants to look at one.
    pub fn lab_landing(seed: u32, depth: u32) -> World {
        let mut w = World::new(seed, Delver::ALL[0]);
        w.landing.due = true;
        w.enter(depth);
        w.phase = Phase::Play;
        w.player.lives = w.player.max_lives - 1;
        w.player.gear.dull[w.player.weapon as usize] = 1.;
        w
    }
    /// Before anything on the floor is measured: what is dug is part of it from the first.
    pub(crate) fn landing_dig(&mut self) {
        let was = std::mem::take(&mut self.landing);
        if was.due && let Some(l) = self.floor.lay_landing() { self.landing = Landing { knocks: was.knocks, knocks_in: COMES_AFTER, ..l }; }
    }
    /// One slab, on the tile that is kept for it: see `crate::slab`.
    pub(crate) fn landing_lays(&mut self) { if self.landing.on { let (x, y) = self.landing.slab; self.slab_lays(x, y); } }
    /// After everything on the floor has its place, with nobody at the foot of the stair: that is where one arrives.
    pub(crate) fn landing_opens(&mut self) {
        if !self.landing.on { return; }
        let (x, y) = self.landing.arrive;
        self.floor.start = (x, y);
        let p = &mut self.player;
        (p.x, p.y, p.px, p.py, p.z) = (x, y, x, y, self.floor.ground_at(x, y));
        (p.pz, p.stood) = (p.z, (x, y));
    }
    /// Which way one looks there.
    pub(crate) fn landing_faces(&self) -> Option<f32> { self.landing.on.then_some(self.landing.face) }
    /// Down the stair, with a landing at the foot of it if there is rock for one. Whoever is on the player's heels gets as far as the door.
    pub(crate) fn landing_due(&self) -> Landing {
        let (x, y) = (self.player.x, self.player.y);
        let after = self.mobs.iter().any(|m| m.fightable() && !m.gone && matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack) && (m.x - x).hypotenuse(m.y - y) < ON_HEELS);
        Landing { due: true, knocks: if after { KNOCKS } else { 0 }, ..Landing::default() }
    }
    /// The lower door has not been opened yet: down there it is as if nobody had come.
    pub fn landing_waits(&self) -> bool { self.landing.on && !self.landing.left }

    pub(crate) fn landing_step(&mut self) {
        if !self.landing_waits() { return; }
        if self.landing.knocks > 0 {
            self.landing.knocks_in -= DT;
            if self.landing.knocks_in <= 0. {
                let (x, y) = self.floor.doors[self.landing.above].center();
                self.emit(Ev::BarHit, x, y, 1.);
                if self.landing.knocks == KNOCKS { self.say("Something has come down after you. The door above holds."); }
                self.landing.knocks -= 1;
                self.landing.knocks_in = KNOCKS_EVERY;
            }
        }
        if self.floor.doors[self.landing.below].open > 0.5 || self.floor.doors[self.landing.below].broken {
            self.landing.left = true;
            let name = self.place().0;
            self.say(format!("{name}. The door here asks {} gems.", self.toll));
        }
    }

    /// The hearth is here, and nothing burns in it.
    fn cold_hearth(&self, t: &Thing) -> bool { self.landing.on && t.room == self.landing.room && matches!(t.kind, ThingKind::Font | ThingKind::Forge) && !is_hearth(t) }
    /// What there is to light one with. The coal goes first: the wood is one's own.
    fn fuel(&self) -> Option<Fuel> {
        let coal = self.floor.things.iter().find(|t| t.kind == ThingKind::Scuttle && t.room == self.landing.room && t.n > 0 && !t.gone);
        coal.map(|t| Fuel::Coal(t.id)).or_else(|| (self.player.craft.store.of(Stuff::Wood) >= WOOD_TAKES).then_some(Fuel::Wood))
    }
    /// What a cold hearth on a landing offers. The coal is one lot, and both of them say so.
    pub(crate) fn hearth_line(&self, t: &Thing) -> Option<(String, bool)> {
        if !self.cold_hearth(t) { return None; }
        let mends = self.mending().map(|m| m.0);
        Some(match (t.kind == ThingKind::Font, self.fuel()) {
            (true, Some(Fuel::Coal(_))) => ("Burn the coal under the font, and thaw it".into(), true),
            (true, Some(Fuel::Wood)) => ("Burn your wood under the font, and thaw it".into(), true),
            (true, None) => ("The font is frozen. It wants a fire under it".into(), false),
            (false, Some(Fuel::Coal(_))) => (mends.map_or("Burn the coal in the forge".into(), |m| format!("Burn the coal in the forge, and mend {m}")), true),
            (false, Some(Fuel::Wood)) => (mends.map_or("Burn your wood in the forge".into(), |m| format!("Burn your wood in the forge, and mend {m}")), true),
            (false, None) => ("The forge is cold. It wants a fire in it".into(), false),
        })
    }
    /// Lights it, if that is what it is there for.
    pub(crate) fn hearth_lit(&mut self, i: usize) -> bool {
        let t = &self.floor.things[i];
        if !self.cold_hearth(t) { return false; }
        let (font, x, y) = (t.kind == ThingKind::Font, t.x, t.y);
        match self.fuel() {
            Some(Fuel::Coal(k)) => self.floor.things[k].n = 0,
            Some(Fuel::Wood) => { self.player.craft.store.spend(Stuff::Wood, WOOD_TAKES); }
            None => return true,
        }
        // A font that is dry is `on`.
        (self.floor.things[i].on, self.floor.things[i].state) = (!font, TENDED);
        self.emit(Ev::LampUp, x, y, 1.);
        if font { self.say("The ice in the font lets go. There is one drink in it."); }
        else if self.mending().is_some() { self.mend_gear(); self.say("The forge takes. Your edge is drawn out again, as good as new."); }
        else { self.say("The forge takes. What you have gathered can be bound to an edge here."); }
        true
    }
    /// What somebody who needs it would light here, and not for nothing.
    pub fn hearth_wanted(&self) -> Option<usize> {
        if !self.landing_waits() || self.fuel().is_none() { return None; }
        let of = |k: ThingKind| self.floor.things.iter().find(|t| t.kind == k && self.cold_hearth(t)).map(|t| t.id);
        let p = &self.player;
        (p.lives < p.max_lives || p.wounds.any()).then(|| of(ThingKind::Font)).flatten().or_else(|| self.mending().and_then(|_| of(ThingKind::Forge)))
    }
}
