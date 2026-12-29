//! A room for trying things in: one of everything the ether does, laid out where it can be reached in ten steps, and nothing
//! hunting. It is an ordinary floor under the ordinary rules, so what happens here is what happens in the dungeon.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::state::*;

/// What stands in it, and where: tests and tools go by these.
pub const WATER: (f32, f32) = (6.5, 4.5);
pub const OIL: (f32, f32) = (12.5, 4.5);
pub const CRATE: (f32, f32) = (6.5, 9.5);
pub const TABLE: (f32, f32) = (12.5, 9.5);
pub const FIRE: (f32, f32) = (14.5, 6.5);
pub const GUARD: (f32, f32) = (9.5, 4.5);
pub const START: (f32, f32) = (9.5, 9.5);

impl Floor {
    pub fn lab(seed: u32) -> Floor {
        let (w, h) = (15, 10);
        let room = Room { id: 0, kind: RoomKind::Start, cx: 0, cy: 0, x: 2, y: 2, w, h, dist: 0, biome: Biome::Stone, links: vec![], name: "The Assay Room", visited: false, charted: false, marked: false, felt: false };
        let mut f = blank(seed, 1, w + 4, h + 4, vec![room]);
        (f.start, f.exit, f.toll) = (START, START, 0);
        for y in 2..2 + h { for x in 2..2 + w { let i = (y * f.w + x) as usize; f.tiles[i] = Tile::Floor; f.room_at[i] = 0; } }
        f.wall_up();
        crate::delve::clad(&mut f);
        f.things.clear();
        for i in 0..f.flags.len() { if f.tiles[i].open() { f.flags[i] = 0; } }
        f.add_thing(ThingKind::Barrel, WATER.0, WATER.1, 0).n = 1;
        f.add_thing(ThingKind::Barrel, OIL.0, OIL.1, 0).n = 2;
        f.add_thing(ThingKind::Crate, CRATE.0, CRATE.1, 0);
        f.add_thing(ThingKind::Table, TABLE.0, TABLE.1, 0);
        // Somebody sees to these.
        for (x, y) in [FIRE, (4.5, 6.5)] { let t = f.add_thing(ThingKind::Brazier, x, y, 0); (t.on, t.state) = (true, crate::map::TENDED); }
        f.spawns.push(Spawn { kind: MobKind::Bonehand, x: GUARD.0, y: GUARD.1, room: 0 });
        f
    }
}

impl World {
    /// The room, with a guard in armour asleep at the far end of it. It is never saved.
    pub fn lab(seed: u32) -> World {
        let mut w = World::new(seed, crate::data::Delver::ALL[0]);
        w.open(Floor::lab(seed));
        w.sim.lab = true;
        for m in &mut w.mobs { m.clad = true; m.face = std::f32::consts::FRAC_PI_2; }
        (w.player.lives, w.player.max_lives, w.player.charges) = (9, 9, 12);
        w.player.weapons = crate::data::Weapon::MADE.to_vec();
        w.player.face = -std::f32::consts::FRAC_PI_2;
        w.sim.checkpoint.clear();
        w
    }
    /// The assay floor with a low passage, a broken step, a rope and a basin to practice in.
    pub fn lab_course(seed: u32) -> World {
        let mut f = Floor::lab(seed);
        f.rooms[0].name = "The Traversal Course";
        for t in f.things.iter().filter(|t| t.kind != ThingKind::Brazier && t.solid) {
            let at = f.idx(t.x, t.y);
            f.flags[at] &= !(SOLID | ROUND);
        }
        f.things.retain(|t| t.kind == ThingKind::Brazier);
        for (i, t) in f.things.iter_mut().enumerate() { t.id = i; }
        f.spawns.clear();
        f.tall = true;
        f.start = (3.5, 7.5);
        for x in 7..9 {
            for y in 6..9 {
                let i = f.idx(x as f32, y as f32);
                f.ceil[i] = 1.12;
            }
        }
        for y in 3..6 {
            for x in 11..15 {
                let i = f.idx(x as f32, y as f32);
                f.ground[i] = 1.17;
            }
        }
        for y in 8..11 {
            for x in 11..15 {
                let i = f.idx(x as f32, y as f32);
                f.ground[i] = if x == 11 { -0.32 } else { -1.12 };
            }
        }
        // A sill sets the basin's height and spills into a drain below the dry course.
        let (sill, drain) = (f.idx(14.5, 10.5), f.idx(15.5, 10.5));
        (f.ground[sill], f.ground[drain], f.tiles[drain]) = (-0.44, -0.55, Tile::Water);
        f.springs.push(crate::stream::Spring { x: 13, y: 9, wide: 1, high: None, deep: crate::tuning::stream::STANDS });
        for h in [1.12, 2.08, 3.04] {
            let rope = f.add_thing(ThingKind::Rope, 5.5, 4.5, 0);
            (rope.v, rope.t) = (1, h);
        }
        f.spawns.push(Spawn { kind: MobKind::Bonehand, x: 10.1, y: 7.5, room: 0 });
        let mut w = World::lab_on(f);
        w.player.face = 0.;
        w
    }
    /// The same room built as the Moss is, with nothing in it but two braziers, and roots over its walls and roof.
    pub fn lab_roots(seed: u32) -> World {
        let mut f = Floor::lab(seed);
        f.rooms[0].biome = Biome::Moss;
        f.rooms[0].name = "The Root Room";
        f.things.retain(|t| t.kind == ThingKind::Brazier);
        for (i, t) in f.things.iter_mut().enumerate() { t.id = i; }
        f.spawns.clear();
        // Water in one corner, so that one sees what they are after.
        for y in 2..4 { for x in 12..16 { let i = (y * f.w + x) as usize; f.tiles[i] = Tile::Water; } }
        let mut w = World::lab_on(f);
        w.roots_lab();
        (w.player.lives, w.player.max_lives, w.player.charges) = (9, 9, 12);
        w.player.weapons = crate::data::Weapon::MADE.to_vec();
        w.player.face = -std::f32::consts::FRAC_PI_2;
        w.sim.checkpoint.clear();
        w
    }
    /// A floor as it is when somebody first comes down to it.
    pub fn lab_on(f: Floor) -> World { World::new(f.seed, crate::data::Delver::ALL[0]).lab_on_from(f) }
    fn lab_on_from(mut self, f: Floor) -> World { self.depth = f.depth; self.sim.lab = true; self.open(f); self }
    /// As in lab_on for every generated depth, each opened independently from the same start.
    pub fn lab_depths(self) -> impl Iterator<Item = World> {
        let seed = self.seed;
        let start = self;
        (1..=crate::tuning::FLOORS).map(move |d| start.clone().lab_on_from(Floor::generate(seed, d, Options::default())))
    }
    /// A room made of something, off a floor the dungeon would really have, with nobody on it but who belongs there. Seeds are
    /// tried from this one on until there is one.
    pub fn lab_room(seed: u32, what: crate::made::Made) -> World {
        let of = |f: &Floor| f.made.iter().find(|m| m.what == what).map(|m| m.room);
        let (f, r) = if what == crate::made::Made::Draft { let f = crate::plans::lab_floor(seed); let r = of(&f).expect("it was drawn for that"); (f, r) } else { (0..600).find_map(|k: u32| { let f = Floor::generate(seed.wrapping_add(k / 3), k % 3 + 1, Options::default()); let r = of(&f)?; Some((f, r)) }).unwrap_or_else(|| panic!("no floor has {what:?}: does its room ever get filled?")) };
        let mut w = World::lab_on(f);
        w.mobs.retain(|m| m.room == r as i32 && m.kind != MobKind::Warden && !crate::beings::made(m.kind));
        w.icehouse_emptied();
        // Just inside a door, looking at what it is made of: the door from which that is in sight, and nearest.
        let f = &w.floor;
        let wet: Vec<(f32, f32)> = (0..f.tiles.len()).filter(|&i| f.room_at[i] == r as i16 && f.tiles[i] == Tile::Water).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).collect();
        // A room with nothing wet or lying in it is looked at in its middle.
        let wet = if wet.is_empty() { (0..f.tiles.len()).filter(|&i| f.room_at[i] == r as i16).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).collect() } else { wet };
        let mid = f.made.iter().find(|m| m.what == what).and_then(|m| m.lies.first()).map_or_else(|| (wet.iter().map(|p| p.0).sum::<f32>() / wet.len() as f32, wet.iter().map(|p| p.1).sum::<f32>() / wet.len() as f32), |l| (l.x, l.y));
        let inside = |p: &(f32, f32)| { let i = f.idx(p.0, p.1); f.room_at[i] == r as i16 && f.flags[i] & SOLID == 0 };
        let ways = f.doors.iter().filter(|d| d.kind != DoorKind::Crack).flat_map(|d| { let (x, y) = d.center(); [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].map(|(a, b)| (x + a, y + b)) }).filter(inside);
        let far = |p: &(f32, f32)| (p.0 - mid.0).hypotenuse(p.1 - mid.1) + if crate::nav::clear(f, p.0, p.1, mid.0, mid.1, false) { 0. } else { 50. };
        let at = ways.min_by(|a, b| far(a).against(&far(b))).unwrap_or(mid);
        w.floor.rooms[r].visited = true;
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py) = (at.0, at.1, at.0, at.1);
        (p.lives, p.max_lives, p.charges, p.face) = (9, 9, 12, (mid.1 - at.1).arctangent2(mid.0 - at.0));
        p.weapons = crate::data::Weapon::MADE.to_vec();
        w.sim.checkpoint.clear();
        w
    }
    /// A cave by itself, looking to where one sees most of it.
    pub fn lab_cave(f: Floor) -> World {
        let mut w = World::lab_on(f);
        let (f, (x, y)) = (&w.floor, w.floor.start);
        let sum = |a: f32| (-4..=4).map(|k| { let a = a + k as f32 * 0.16; (1..80).take_while(|d| f.tile(x + a.cosine() * *d as f32 * 0.25, y + a.sine() * *d as f32 * 0.25).open()).count() }).sum::<usize>();
        let face = (0..32).map(|k| k as f32 * std::f32::consts::TAU / 32.).max_by_key(|a| sum(*a)).unwrap();
        (w.player.lives, w.player.max_lives, w.player.charges, w.player.face) = (9, 9, 12, face);
        w.player.weapons = crate::data::Weapon::MADE.to_vec();
        w.sim.checkpoint.clear();
        w
    }
    /// The Crown Chamber, with the fight about to begin.
    pub fn lab_crown(seed: u32, cycle: u32) -> World {
        let mut w = World::new(seed, crate::data::Delver::ALL[0]);
        (w.phase, w.cycle) = (Phase::Crossroads, cycle);
        w.face_crown();
        w
    }
    /// What is left of what the Crown wears over a zone, as near its middle as there is any.
    pub fn lab_plate(&self, m: &Mob, z: gem_matter::Zone) -> gem_matter::V {
        let (mut pose, mut spare) = (vec![], Default::default());
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut spare);
        let on = gem_matter::plan(m.figure()).slots.iter().enumerate().filter(|(i, s)| s.worn && s.over == z && m.body.skin.get(*i).is_none_or(|k| k.held)).map(|(_, s)| pose[s.part as usize].put(s.at));
        let on: Vec<_> = on.collect();
        let mid = on.iter().fold(gem_matter::V::default(), |a, v| a + *v) * (1. / Alike::larger(on.len() as f32, 1.));
        // There may be a hole there by now: what is left of it that is nearest.
        let far = |v: &gem_matter::V| (*v - mid).len();
        on.iter().copied().min_by(|a, b| far(a).against(&far(b))).unwrap_or(mid)
    }
    /// Shoots at one of the Crown's plates until it comes off, by the same way as any ball. What that did to its health is made good.
    pub fn lab_unhang(&mut self, z: gem_matter::Zone) { self.lab_shoot_crown(z, 80); }
    /// So many balls into what is left of a plate of the Crown's, or until it is off.
    pub fn lab_shoot_crown(&mut self, z: gem_matter::Zone, balls: u32) {
        use gem_matter::V;
        let mut mobs = std::mem::take(&mut self.mobs);
        if let Some(m) = mobs.iter_mut().find(|m| m.kind == MobKind::Crown) {
            let hp = m.hp;
            for _ in 0..balls {
                if m.body.cover(z) <= 0. { break; }
                let at = self.lab_plate(m, z);
                let out = match z { gem_matter::Zone::Heart => m.face, gem_matter::Zone::Torso => m.face + std::f32::consts::PI, _ => (at.1 - m.y).arctangent2(at.0 - m.x) };
                let eye = V(m.x + out.cosine() * 4., m.y + out.sine() * 4., at.2);
                let d = at - eye;
                self.wound(m, 3, out + std::f32::consts::PI, 0., crate::ether::Cut::Ball { eye, dir: d * (1. / d.len()) });
                m.hp = hp;
            }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// Has the frame of the roof it holds worked out, and does nothing to it.
    pub fn lab_frame(&mut self, i: usize) { self.frame_on(i); }
    /// The very same thing, made of something else.
    pub fn lab_made_of(&mut self, i: usize, s: gem_matter::Stuff) { let mut p = self.unprop(i); for k in &mut p.body.skin { k.stuff = s; } self.props.push(p); }
    /// What holds up a roof is cut through at the foot.
    pub fn lab_give(&mut self, i: usize) { self.undermined(i, None); self.give_way(i); }
    /// What Use does to a thing, from wherever one is.
    pub fn lab_use(&mut self, i: usize) { self.use_target(crate::sim::Target::Thing(i)); }
    pub fn lab_break(&mut self, i: usize) { self.smash(i); }
    /// What Use does with a part of a machine, from anywhere.
    pub fn lab_uses(&mut self, i: usize) { self.machine_used(i); }
    /// Takes up what lies there, from anywhere.
    pub fn lab_takes(&mut self, id: u32) { self.take_up(id); }
    /// These places of a thing are cut out of it.
    pub fn lab_lacks(&mut self, i: usize, of: impl Fn(usize) -> bool) { let mut p = self.unprop(i); let f = crate::props::stance(&self.floor.things[i]).expect("furniture").0; for (k, s) in gem_matter::plan(f).slots.iter().enumerate() { if of(k) { p.body.drop(s, k); } } self.props.push(p); }
    /// The roof over the room there has rotted: it bears that share of what it was built to.
    pub fn lab_rots(&mut self, x: f32, y: f32, share: f32) {
        let Some(k) = self.frame_at(self.floor.idx(x, y)) else { return };
        for b in &mut self.building.frames[k].bays { b.rots(share); }
        self.building.frames[k].still = false;
    }
    /// The roof over the room there leans to the east, by so much a tile.
    pub fn lab_leans(&mut self, x: f32, y: f32, by: f32) {
        let f = &mut self.floor;
        let room = f.room_at[f.idx(x, y)];
        let all: Vec<usize> = (0..f.tiles.len()).filter(|i| f.room_at[*i] == room && f.tiles[*i].open() && f.ceil[*i] < crate::land::SKY).collect();
        let last = all.iter().map(|i| *i as i32 % f.w).max().unwrap_or(0);
        for i in all { f.over[i] = f.ceil[i] + 0.4 + by * (last - i as i32 % f.w) as f32; f.opened.push(i); }
    }
    /// A blow on it from the west, as with a sword.
    pub fn lab_chip(&mut self, i: usize) {
        let t = &self.floor.things[i];
        use gem_matter::V;
        let cut = crate::ether::Cut::Blade { eye: V(t.x - 1., t.y, 0.8), normal: V(0.4, 0., 1.).norm() };
        self.chip(i, 1, 0., cut);
    }
    /// Sets another one down, awake or not, for as often as somebody wants to try.
    pub fn lab_guard(&mut self, x: f32, y: f32, clad: bool) -> u32 { let m = self.spawn(MobKind::Bonehand, x, y); m.clad = clad; m.id }
    /// Puts a whole shield in somebody's hand, up: the player's own, or that of the creature with this id.
    pub fn lab_shield(&mut self, id: Option<u32>) {
        let mut h = crate::shields::Held::whole();
        h.up = 1.;
        match id { None => { (self.player.gear.shield, self.player.gear.raise) = (Some(h.body), 1.); (self.player.lamp_up, self.player.raise) = (false, 0.); } Some(id) => if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) { m.shield = Some(h); } }
    }
    /// Takes selected grains out of a creature's held shield.
    pub fn lab_shield_lacks(&mut self, id: u32, of: impl Fn(usize) -> bool) {
        let Some(h) = self.mobs.iter_mut().find(|m| m.id == id).and_then(|m| m.shield.as_mut()) else { return; };
        for (i, slot) in gem_matter::plan(gem_matter::Figure::Shield).slots.iter().enumerate() {
            if of(i) { h.body.drop(slot, i); }
        }
    }
    /// Makes the blade in hand go at the next knock on iron.
    pub fn lab_worn_out(&mut self) { let w = self.player.weapon; self.player.gear.dull[w as usize] = 1.; }
    /// Makes what a creature has in its hand brittle, as cold water does to hot iron.
    pub fn lab_brittle(&mut self, id: u32) {
        let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) else { return };
        if m.body.skin.is_empty() { m.body = crate::ether::Body::of(m.figure(), true, 0); }
        for (i, s) in gem_matter::plan(m.figure()).slots.iter().enumerate() { if s.zone == gem_matter::Zone::Held && s.stuff == gem_matter::Stuff::Iron { m.body.warms(i, 0, 250); } }
    }
    /// A charge comes down there, from nobody.
    pub fn lab_arc(&mut self, x: f32, y: f32) { self.arc(x, y); }
    /// What the player carries, in whatever state it is wanted.
    pub fn lab_gear(&mut self, dull: f32, plates: bool, cracked: bool) {
        self.lays_found(None);
        self.player.gear = crate::gear::Gear::worn_to(0., plates, cracked);
        self.player.arms.lining = 0;
        for &w in &self.player.weapons { if w.info().balls == 0 { self.player.gear.dull[w as usize] = dull; } }
    }
    /// What is the matter with the player, just so bad, whatever the setting would make of it.
    pub fn lab_wound(&mut self, a: crate::wounds::Ail, much: f32) { self.wound_is(a, much); }
    /// And nothing at all.
    pub fn lab_well(&mut self) { for a in crate::wounds::Ail::ALL { self.wound_is(a, 0.); } }
    /// From now on nothing a blow leaves lasts, not even until the end of the step: a drop of blood would be one too many.
    pub fn lab_closes(&mut self) { self.sim.closes = true; }
    /// A gate opened from here.
    pub fn lab_open(&mut self, gate: usize) { self.store_opens(gate, false); }
    /// Something that holds something up. Says which thing it is.
    pub fn lab_rest(&mut self, kind: ThingKind, x: f32, y: f32) -> usize { self.sim.dirty = true; let i = self.floor.add_thing(kind, x, y, 0).id; self.building.rests = crate::support::rests(&self.floor); self.building.frames.clear(); i }
    /// A lamp over a place, and the cleat on a wall that its rope is made fast to, facing south.
    pub fn lab_lamp(&mut self, at: (f32, f32), wall: (f32, f32)) -> (usize, usize) {
        let roof = self.floor.ceil_at(at.0, at.1);
        let l = { let t = self.floor.add_thing(ThingKind::Lamp, at.0, at.1, 0); (t.on, t.t) = (true, roof); t.id };
        let c = { let t = self.floor.add_thing(ThingKind::Cleat, wall.0, wall.1, 0); t.n = l as i32; t.id };
        self.building.rests = crate::support::rests(&self.floor);
        self.ropes_lay();
        self.sim.dirty = true;
        (l, c)
    }
    /// It is gone, whatever did it.
    pub fn smash_for_tools(&mut self, i: usize) { self.smash(i); }
    /// The floor falls away to a hollow two steps deep, `r` tiles from here to its rim.
    pub fn lab_hollow(&mut self, x: f32, y: f32, r: i32) {
        for b in -r..=r { for a in -r..=r { let i = self.floor.idx(x + a as f32, y + b as f32); if self.floor.tiles[i] == Tile::Floor { self.floor.ground[i] = -0.25 * (r - a.abs().larger(b.abs()) + 1).min(2) as f32; } } }
        self.floor.opened.push(self.floor.idx(x, y));
    }
    /// Any creature at all, for trying things on.
    pub fn lab_beast(&mut self, kind: MobKind, x: f32, y: f32) -> u32 { self.spawn(kind, x, y).id }
    /// One of a kind more, by the rule that puts them on floors: in a room that suits it, where nobody out of the ordinary is.
    pub fn lab_settles(&mut self, kind: MobKind) -> bool {
        let mut full: Vec<usize> = self.mobs.iter().filter(|m| crate::beings::made(m.kind) && m.kind != MobKind::Bonehand && m.room >= 0).map(|m| m.room as usize).collect();
        let (walk, dice) = (self.floor.steps(self.floor.start), self.sim.rng.clone());
        let is = self.being_put_down(kind, &walk, &mut crate::rng::Rng::named(self.floor.seed, "settles"), &mut full);
        self.sim.rng = dice;
        is
    }
    /// Somebody with a pick, a step to the west of a cave's wall of that, on dry and level ground; and which tile that wall is.
    pub fn lab_rock(of: gem_matter::Stuff) -> Option<(World, i32, i32)> {
        (1..=crate::tuning::FLOORS).flat_map(|depth| (0..60).map(move |seed| (depth, seed))).find_map(|(depth, seed)| {
            let mut f = Floor::cavern(seed);
            f.depth = depth;
            let at = |x: i32, y: i32| (y * f.w + x) as usize;
            let free = |i: usize| f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0;
            let spots: Vec<(i32, i32)> = (2..f.h - 2).flat_map(|y| (4..f.w - 2).map(move |x| (x, y))).filter(|&(x, y)| f.tiles[at(x, y)] == Tile::Wall && f.faced(at(x, y)) == of
                // A seam may be only a quarter of a tile deep. Aim at the exposed face as well as asking what bears it.
                && f.shows_at(x as f32 - 0.05, y as f32 + 0.5, f.ground_at(x as f32 - 0.05, y as f32 + 0.5) + 1., (-1, 0)) == of
                && (1..3).all(|k| free(at(x - k, y))) && (f.ground[at(x - 1, y)] - f.ground[at(x - 2, y)]).abs() < 0.2).collect();
            if spots.is_empty() { return None; }
            let mut w = World::lab_on(f);
            w.mobs.clear();
            let (x, y) = spots.into_iter().find(|&(x, y)| w.wall_gives(x, y) && !w.floor.things.iter().any(|t| (t.x - x as f32).hypotenuse(t.y - y as f32) < 2.))?;
            w.lab_pick();
            let z = w.floor.ground_at(x as f32 - 0.6, y as f32 + 0.5);
            let p = &mut w.player;
            (p.x, p.y, p.px, p.py, p.z, p.face, p.safe_until) = (x as f32 - 0.6, y as f32 + 0.5, x as f32 - 0.6, y as f32 + 0.5, z, 0., f32::MAX);
            Some((w, x, y))
        })
    }
    /// Pours something out where the inspector points.
    pub fn lab_pour(&mut self, stuff: gem_matter::Stuff, x: f32, y: f32) {
        if stuff.row().grows.is_some() { self.growth_sow(stuff, x, y, 14.); }
        else if crate::smoke::only_air(stuff) { self.gas_pour(stuff, x, y, 6., 0.9); }
        else if stuff.row().flow.is_none() { for k in 0..12 { let a = k as f32 * 2.4; let to = (x + a.cosine() * 0.15, y + a.sine() * 0.15); let (x, y) = if self.floor.tile(to.0, to.1).open() { to } else { (x, y) }; self.free(crate::ether::Grain::new(x, y, 0.1, (0., 0., 0.), [187, 166, 127], stuff, crate::ether::Mind::Fly).worthy(0.01)); } }
        else { self.pour(stuff, x, y, 6.); }
    }
    /// Lets so many tilefuls of what hangs in the air out there, `each` to a tile at most.
    pub fn lab_gas(&mut self, stuff: gem_matter::Stuff, x: f32, y: f32, much: f32, each: f32) { self.gas_pour(stuff, x, y, much, each); }
    /// Takes a door off its hinges.
    pub fn lab_off_hinges(&mut self, door: usize) { self.burst(door, 0.); }
    /// A light over the floor there that chills what is under it.
    pub fn lab_wisp(&mut self, x: f32, y: f32) -> u32 { self.spawn(MobKind::Wisp, x, y).id }
    /// Fire on the player's blade.
    pub fn lab_blade(&mut self) { self.light_blade(1.); }
    /// The iron in hand so hot, in the steps of a grain, and as it was forged.
    pub fn lab_heat(&mut self, heat: f32) { let w = self.player.weapon as usize; (self.player.gear.irons.heat[w], self.player.gear.irons.temper[w]) = (heat, Default::default()); }
    /// Whether feet may not go on a tile.
    pub fn lab_shut(&self, i: usize) -> bool { self.sim.walk[i] }
    /// Something strikes whatever ice there is, `r` round a point.
    pub fn lab_strikes_ice(&mut self, x: f32, y: f32, r: f32) { self.shatter(x, y, r); }
    /// Sets fire to a tile.
    pub fn lab_light(&mut self, x: f32, y: f32) { self.ignite(x, y, 4.); }
    /// Holds a flame to a tile: it burns only if there is something there to burn.
    pub fn lab_light_only(&mut self, x: f32, y: f32) { self.ignite(x, y, 0.); }
    /// Puts out every light there is, the lantern too, and takes away what grows and shines.
    pub fn lab_dark(&mut self) {
        for t in &mut self.floor.things { match t.kind { ThingKind::Torch | ThingKind::Ward | ThingKind::Sac | ThingKind::Glim => t.gone = true, ThingKind::Brazier | ThingKind::Forge | ThingKind::Cauldron | ThingKind::Lamp => t.on = false, ThingKind::Font => t.on = true, _ => {} } }
        self.fires.clear();
        for y in 0..self.floor.h { for x in 0..self.floor.w {
            self.pools.drain(x, y, f32::MAX, |s| s.row().glow > 0);
            self.growth.drain(x, y, f32::MAX, |s| s.row().grows.is_some_and(|g| g.light > 0));
        } }
        self.sim.glows.clear();
        (self.player.lamp_up, self.player.raise) = (false, 0.);
    }
    /// Find a paved, reachable bore over a room beyond the next floor, using the run's actual survey.
    pub fn lab_bore_site(&mut self) -> Option<usize> {
        self.floor.reachable(false).into_iter().enumerate().find_map(|(i, reachable)| {
            let f = &self.floor;
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let paved = reachable && f.flags[i] & crate::map::SOLID == 0 && !f.wild(x, y)
                && !f.paving_in_tile(x, y).is_empty() && f.beside(i).any(|j| f.tiles[j].open());
            (paved && self.has_deep_shaft_target(i)).then_some(i)
        })
    }

    /// Expose the next depth of a generated shaft using the normal collapse rules.
    pub fn lab_open_ground(&mut self, tile: usize) -> bool { self.floor_opens(&[tile], false) != 0 }

    /// Cut the exposed rock at this point of a generated bore.
    pub fn lab_bore_point(&mut self, x: f32, y: f32, by: f32) -> Option<&'static str> {
        let tile = self.floor.idx(x, y);
        assert!(self.floor.excavated(tile));
        self.bore_point_bitten(tile, x, y, by)
    }

    /// Lays a bomb that is about to go off.
    pub fn lab_bomb(&mut self, x: f32, y: f32) { let t = self.floor.add_thing(ThingKind::Bomb, x, y, 0); (t.on, t.t) = (true, 0.3); }
    /// A noise, heard so far off.
    pub fn lab_noise(&mut self, x: f32, y: f32, r: f32) { self.noise(x, y, r, false); }
    /// One loose grain in the air, as a blow would leave it.
    pub fn lab_spilt(&mut self, stuff: gem_matter::Stuff, x: f32, y: f32, worth: f32) { let g = crate::ether::Grain::new(x, y, 0.3, (0., 0., 0.), crate::tries::tint(stuff, self.grains.len()), stuff, crate::ether::Mind::Fly).worthy(worth); self.free(g); }
    /// Sets a spore cap down.
    pub fn lab_cap(&mut self, x: f32, y: f32) -> usize { let i = self.floor.add_thing(ThingKind::Sporecap, x, y, 0).id; self.sim.caps.push(i); i }
    /// What is across a doorway: planks, a grate for so long, or neither.
    pub fn lab_bar(&mut self, door: usize, planks: bool, grate: f32) { let until = if grate > 0. { self.time + grate } else { 0. }; let d = &mut self.floor.doors[door]; (d.barred, d.grate_until) = (planks, until); self.sim.dirty = true; }
    /// One loose grain, let go of at that height.
    pub fn lab_mote(&mut self, stuff: gem_matter::Stuff, x: f32, y: f32, h: f32) { self.free(crate::ether::Grain::new(x, y, h, (0., 0., 0.), [207, 157, 180], stuff, crate::ether::Mind::Fly).worthy(0.01)); }
    /// A whole figure as a piece, with its foot at that height.
    pub fn lab_piece(&mut self, f: gem_matter::Figure, x: f32, y: f32, h: f32) -> u32 { self.lay_piece(f, gem_matter::V(x, y, h), gem_matter::yaw(0.)) }
    /// From here on this is the lab, wherever it is: with the laws that are only tried there.
    pub fn lab_laws(&mut self) { self.sim.lab = true; }
    /// The land as one finds it who comes up now.
    pub fn lab_land_again(&mut self) { self.sky_lay(); self.lake_lay(); self.icefall_lay(); self.stars_lay(); self.icehouse_look(); crate::adrift::lay(self); }
    /// A star comes down there, under whatever sky there is.
    pub fn lab_star(&mut self, x: f32, y: f32) { self.star_comes(x, y); }
    /// Somebody else's plates on the player, whole.
    pub fn lab_wear_suit(&mut self, f: gem_matter::Figure) { self.player.gear.plates = Some((f, crate::gear::suit(f))); }
    /// What a whole figure weighs, in grains of stone.
    pub fn lab_weighs(f: gem_matter::Figure) -> f32 { crate::shards::weight(f, &crate::ether::Body::of(f, true, 0)) }
    /// How much of what they bear lies on the chains there are.
    pub fn chains_asked(&self) -> Vec<f32> { self.lost.iter().filter_map(|l| Some(l.shard.as_ref()?.tie?.asked)).collect() }
    /// The chain of that number comes off its bolt and what it held.
    pub fn lab_unchain(&mut self, n: usize) {
        let Some(k) = self.lost.iter().enumerate().filter(|(_, l)| l.shard.as_ref().is_some_and(|s| s.tie.is_some())).map(|(k, _)| k).nth(n) else { return };
        let on = self.lost.swap_remove(k).shard.and_then(|s| s.tie).expect("it had one").on;
        self.unmoored(on);
    }
    /// Where the player looks to see the middle of what is left of a thing: which way, and how far up or down.
    pub fn lab_sight(&self, i: usize) -> (f32, f32) {
        let (t, prop) = (&self.floor.things[i], self.prop(i));
        let mut parts = vec![];
        let f = crate::props::stand(t, prop.map_or(0., |p| p.sunk), &mut parts).expect("it has a body");
        let held = gem_matter::plan(f).slots.iter().enumerate().filter(|(k, _)| prop.is_none_or(|p| p.body.skin[*k].held));
        let (sum, n) = held.fold((gem_matter::V::default(), 0f32), |a, (_, s)| (a.0 + parts[s.part as usize].put(s.at), a.1 + 1.));
        let d = sum * (1. / n.larger(1.)) - self.sight_eye(self.floor.foot_of(t));
        (d.1.arctangent2(d.0), d.2.arctangent2(d.0.hypotenuse(d.1)))
    }
    /// Stands a pillar somewhere.
    pub fn lab_pillar(&mut self, x: f32, y: f32) -> usize { self.lab_rest(ThingKind::Pillar, x, y) }
    /// A door of planks that stands by itself, seen from the west or the east.
    pub fn lab_leaf(&mut self, x: f32, y: f32) {
        let (x, y) = (x as i32, y as i32);
        let made = Door { kind: DoorKind::Door, x, y, across: true, room: 0, other: 0, open: 0., locked: false, barred: true, grate_until: 0., jammed: false, seen: true, hits: 0, broken: false, wide: 2, away: false };
        for k in 0..2 { let i = self.floor.idx(x as f32 + 0.5, (y + k) as f32 + 0.5); self.floor.door_at[i] = self.floor.doors.len() as _; self.floor.flags[i] |= crate::map::OPAQUE; }
        self.floor.doors.push(made);
        self.floor.made_anew();
        self.sim.dirty = true;
    }
    /// A real floor with nobody on it, a few steps from the first thing of this kind there, and which that is (seeds without one are passed over).
    pub fn lab_with(seed: u32, kind: ThingKind) -> (World, usize) {
        let (mut w, i) = (seed..seed + 60).flat_map(|s| (1..=crate::tuning::FLOORS).map(move |k| (s, k))).find_map(|(s, depth)| {
            let mut w = World::new(s, crate::data::Delver::ALL[0]);
            if depth > 1 { w.enter(depth); }
            let i = w.floor.things.iter().find(|t| t.kind == kind && !t.gone)?.id;
            Some((w, i))
        }).expect("some floor has one");
        w.mobs.clear();
        let (x, y) = { let t = &w.floor.things[i]; (t.x, t.y) };
        let f = &w.floor;
        // A few steps off, where one sees it from.
        let free = |k: usize| { let p = ((k as i32 % f.w) as f32 + 0.5, (k as i32 / f.w) as f32 + 0.5); let far = (p.0 - x).hypotenuse(p.1 - y); (f.tiles[k] == Tile::Floor && f.flags[k] & SOLID == 0 && f.door_at[k] < 0 && !f.things.iter().any(|t| !t.gone && !is_hung(t.kind) && f.idx(t.x, t.y) == k) && far > 2. && crate::nav::clear(f, p.0, p.1, x, y, false)).then_some((far, p)) };
        let (_, p) = (0..f.tiles.len()).filter_map(free).min_by(|a, b| (a.0 - 3.).abs().against(&(b.0 - 3.).abs())).expect("somewhere to stand");
        let q = &mut w.player;
        (q.x, q.y, q.px, q.py, q.face, q.lives, q.max_lives) = (p.0, p.1, p.0, p.1, (y - p.1).arctangent2(x - p.0), 9, 9);
        w.sim.checkpoint.clear();
        (w, i)
    }
    /// A real floor with nobody on it, two steps in front of a door of this biome (seeds without one are passed over).
    pub fn lab_door(seed: u32, biome: Biome) -> World {
        let (mut w, x, y, d) = (seed..seed + 40).flat_map(|s| (1..=crate::tuning::FLOORS).map(move |k| (s, k))).find_map(|(s, depth)| {
            let mut w = World::new(s, crate::data::Delver::ALL[0]);
            if depth > 1 { w.enter(depth); }
            let d = w.floor.doors.iter().find(|d| d.kind == DoorKind::Door && w.floor.rooms[d.room].biome == biome)?.clone();
            let (x, y) = d.center();
            let r = [2., -2.].into_iter().map(|k| if d.across { (x + k, y - 0.5) } else { (x - 0.5, y + k) }).find(|p| w.floor.tile(p.0, p.1).open() && w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0)?;
            Some((w, r.0, r.1, d))
        }).expect("some floor has one");
        w.mobs.clear();
        (w.player.x, w.player.y) = (x, y);
        w.player.face = if d.across { 0f32.arctangent2(d.center().0 - x) } else { (d.center().1 - y).arctangent2(0.) };
        (w.player.lives, w.player.max_lives, w.player.charges) = (9, 9, 12);
        w.sim.checkpoint.clear();
        w
    }
    /// A real floor with nobody on it, two steps in front of its first cracked wall (seeds that have none are passed over). What is
    /// furnished is no place to stand: whoever was put into it could not get out.
    pub fn lab_weak(seed: u32) -> World {
        let free = |w: &World, (x, y): (i32, i32), s: (i32, i32), n: i32| {
            let (x, y) = ((x + s.0 * n) as f32 + 0.5, (y + s.1 * n) as f32 + 0.5);
            w.floor.tile(x, y).open() && w.floor.flags[w.floor.idx(x, y)] & SOLID == 0
        };
        let (mut w, k, s) = (seed..).find_map(|seed| {
            let w = World::new(seed, crate::data::Delver::ALL[0]);
            let k = *w.building.weak.first()?;
            let s = *crate::building::SIDES.iter().find(|s| free(&w, (k.x, k.y), **s, 1))?;
            Some((w, k, s))
        }).expect("some floor has one that can be got at");
        let n = if free(&w, (k.x, k.y), s, 2) { 2. } else { 1. };
        w.mobs.clear();
        (w.player.x, w.player.y) = (k.x as f32 + 0.5 + s.0 as f32 * n, k.y as f32 + 0.5 + s.1 as f32 * n);
        w.player.face = (-s.1 as f32).arctangent2(-s.0 as f32);
        (w.player.lives, w.player.max_lives, w.player.charges) = (9, 9, 12);
        w.sim.checkpoint.clear();
        w
    }
    /// A real floor with nobody on it, before a wall that breaks into rock (`way`: in a passage dug by hand), looking at the most
    /// of it there is to see.
    pub fn lab_breach(seed: u32, way: bool) -> World {
        for (s, depth) in (seed..seed + 80).flat_map(|s| (1..=crate::tuning::FLOORS).map(move |k| (s, k))) {
            let f = Floor::generate(s, depth, Options::default());
            let rock = |i: usize| f.soil.get(i) == Some(&crate::land::Soil::Rock);
            let cave = |r: i16| r >= 0 && f.site(r as usize).shape == crate::place::Shape::Cave;
            let free = |i: usize| f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0;
            let look = |i: usize, k: i32| -> (f32, (f32, f32, f32)) {
                let (x, y, a) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5, k as f32 * std::f32::consts::PI / 12.);
                // Rock it goes through, seen from built floor: too near is as bad as too far.
                let (mut d, mut seen, mut from) = (0f32, 0., 0.);
                while d < 14. { let j = f.idx(x + a.cosine() * d, y + a.sine() * d); if f.flags[j] & SOLID != 0 || f.door_at[j] >= 0 { break; } if rock(j) && f.room_at[j] == f.room_at[i] { seen += 1.; } else { from = d; } d += 0.25; }
                (if way { seen } else if (3f32..7.).contains(&from) { seen } else { 0. }, (x, y, a))
            };
            let best = (0..f.tiles.len()).filter(|&i| free(i) && !cave(f.room_at[i]) && if way { rock(i) && f.room_at[i] < 0 } else { !rock(i) && f.room_at[i] >= 0 })
                .flat_map(|i| (0..24).map(move |k| (i, k))).map(|(i, k)| look(i, k)).max_by(|a, b| a.0.against(&b.0));
            let Some((seen, at)) = best else { continue };
            if seen < if way { 20. } else { 10. } { continue; }
            let mut w = World::new(s, crate::data::Delver::ALL[0]);
            if depth > 1 { w.enter(depth); }
            w.mobs.clear();
            (w.player.x, w.player.y, w.player.face) = at;
            (w.player.px, w.player.py) = (at.0, at.1);
            w.sim.checkpoint.clear();
            return w;
        }
        panic!("some floor has one")
    }
    /// A real floor with nobody on it, just inside the first room of this shape or purpose, whichever of its ways in shows the most of it.
    pub fn lab_hall(seed: u32, what: &str) -> World {
        if matches!(what, "Breach" | "Dug") { return World::lab_breach(seed, what == "Dug"); }
        let (mut w, r) = (seed..seed + 80).flat_map(|s| (1..=crate::tuning::FLOORS).map(move |k| (s, k))).find_map(|(s, depth)| {
            let f = Floor::generate(s, depth, Options::default());
            let r = f.rooms.iter().find(|r| r.kind == RoomKind::Normal && { let at = f.site(r.id); format!("{:?}", at.purpose) == what || format!("{:?}", at.shape) == what })?.id;
            let mut w = World::new(s, crate::data::Delver::ALL[0]);
            if depth > 1 { w.enter(depth); }
            Some((w, r))
        }).expect("some floor has one");
        let f = &w.floor;
        let far = |x: f32, y: f32, a: f32| { let mut d = 0.; while d < 40. && f.flags[f.idx(x + a.cosine() * d, y + a.sine() * d)] & SOLID == 0 { d += 0.25; } d };
        let best = f.doors.iter().filter(|d| d.room == r && d.kind != DoorKind::Crack).filter_map(|d| {
            let (x, y) = d.center();
            let a = [0f32, 1., 2., 3.].into_iter().map(|k| k * std::f32::consts::FRAC_PI_2).find(|a| f.room_of(x + a.cosine() * 1.2, y + a.sine() * 1.2) == r as i32)?;
            let (x, y) = (x + a.cosine() * 1.2, y + a.sine() * 1.2);
            // Of the ways to look from here, the one that has most of the room about it.
            let look = (-6..=6).map(|k| a + k as f32 * 0.12).max_by(|p, q| { let sum = |a: f32| (-3..=3).map(|k| far(x, y, a + k as f32 * 0.17)).sum::<f32>(); sum(*p).against(&sum(*q)) })?;
            Some((far(x, y, look), x, y, look))
        }).max_by(|a, b| a.0.against(&b.0)).expect("a way in");
        w.mobs.clear();
        (w.player.x, w.player.y, w.player.face) = (best.1, best.2, best.3);
        (w.player.px, w.player.py) = (best.1, best.2);
        (w.player.lives, w.player.max_lives, w.player.charges) = (9, 9, 12);
        w.sim.checkpoint.clear();
        w
    }
    /// The power to hand, worked at once: whether anything came of it.
    pub fn lab_work(&mut self) -> bool { let n = self.events.len(); self.work(); self.events[n..].iter().any(|e| e.kind == crate::Ev::Worked) }
    /// How much more of a stuff there is than when everything stood whole: what is kept, on its way and lying about, less what is
    /// missing from the furniture and what is owed for mending it. No round of breaking and mending may make it more.
    pub fn lab_ledger(&self, s: gem_matter::Stuff) -> i64 {
        let has = |b: &crate::ether::Body| b.skin.iter().filter(|k| k.held && k.stuff == s).count() as i64;
        let (mut had, mut has_now) = (0, 0);
        for (i, t) in self.floor.things.iter().enumerate() {
            let Some((f, _)) = crate::props::stance(t) else { continue };
            let p = self.props.iter().find(|p| p.thing == i);
            if p.is_none() && !t.gone { continue; }
            had += gem_matter::plan(f).slots.iter().filter(|k| k.stuff == s).count() as i64;
            if !t.gone { has_now += p.map_or(0, |p| has(&p.body)); }
        }
        let loose = self.grains.iter().filter(|g| g.stuff == s).count() as i64 + self.lost.iter().map(|l| has(&l.body)).sum::<i64>();
        self.player.craft.store.of(s) as i64 + loose + has_now - had - self.sim.owing[s as usize] as i64
    }
    /// The player's own blow or kick as it would land from there on whoever stands at `on`, while they go on looking on from where they are.
    pub fn lab_strikes(&mut self, from: (f32, f32), on: (f32, f32), pitch: f32, kick: bool) {
        let was = (self.player.x, self.player.y, self.player.face, self.sim.pitch);
        (self.player.x, self.player.y, self.player.face, self.sim.pitch) = (from.0, from.1, (on.1 - from.1).arctangent2(on.0 - from.0), pitch);
        if kick { self.kicks(); } else { self.strike(crate::contact::EdgeStrike::Legacy); }
        (self.player.x, self.player.y, self.player.face, self.sim.pitch) = was;
    }
    /// So much of a stuff in the store, and an edge of it, or something it is wet with, on the weapon in hand.
    pub fn lab_store(&mut self, stuff: gem_matter::Stuff, n: u16) { self.player.craft.store.add(stuff, n); }
    pub fn lab_edge(&mut self, stuff: gem_matter::Stuff) {
        let w = self.player.weapon as usize;
        // As in play, only a blade takes either.
        if self.player.weapon.info().balls > 0 { return; }
        if crate::craft::coats(stuff) { self.player.gear.bound.coats[w] = Some(crate::craft::Coat { stuff, left: crate::tuning::craft::COAT_LASTS }); }
        else { self.player.gear.bound.edges[w] = Some(crate::craft::Edge { stuff, left: crate::tuning::craft::EDGE_TAKES }); }
    }

    /// A real floor with nobody on it but who is wanted, in front of one of its secrets: `hollow`, `iron`, `crystal`, `gold`,
    /// `Statue`, `Pillar`, `Crate` or `Barrel` with something in it, or a room that tells `Charred`, `Bled`, ...,
    /// or somebody's coffer: `Pedlar`, `Thief`, `Watch`, `Smith`, `Dead`; or a wonder: `Bell`,
    /// `Giant`, `Stars`; or what shows of one next door: `Stray`, `Glint`. Says where to look.
    pub fn lab_secret(seed: u32, what: &str) -> (World, (f32, f32)) {
        let floors = (seed..seed + 400).flat_map(|s| (1..=crate::tuning::FLOORS).map(move |d| (s.wrapping_mul(0x9e37_79b1), d)));
        let (mut w, at, room) = floors.into_iter().find_map(|(s, d)| {
            let mut w = World::new(s, crate::data::Delver::ALL[0]);
            if d > 1 { w.enter(d); }
            let f = &w.floor;
            let thing = |i: usize| ((f.things[i].x, f.things[i].y), f.things[i].room);
            let (at, room) = match what {
                "hollow" => { let h = w.secrets.hollows.first()?; (h.crack(), h.room) }
                // A torch by a hollow, and something with a note in it.
                "flame" => thing(f.things.iter().find(|t| t.kind == ThingKind::Torch && w.draught(t.x, t.y).0.hypotenuse(w.draught(t.x, t.y).1) > 0.5)?.id),
                "Slip" => thing(w.secrets.stowed.iter().find(|s| matches!(s.what, crate::secrets::What::Slip(_)) && matches!(f.things[s.thing].kind, ThingKind::Crate | ThingKind::Barrel))?.thing),
                "ice" => { let z = w.secrets.frozen.first()?; (z.at, z.room) }
                "iron" | "crystal" | "gold" | "glim" => thing(w.secrets.seams.iter().find(|s| format!("{:?}", crate::secrets::Ore::of(&f.things[s.thing])).to_lowercase() == what)?.thing),
                "Statue" | "Pillar" | "Crate" | "Barrel" => thing(w.secrets.stowed.iter().find(|s| format!("{:?}", f.things[s.thing].kind) == what && !matches!(s.what, crate::secrets::What::Slip(_)))?.thing),
                "Mouth" => { let m = w.secrets.mouth?; (m.lip(), m.room) }
                // What leads to one from next door: a giant's rib through the wall, a light of the dark roof.
                "Stray" => { let m = w.wonder.as_ref()?; thing(f.things.iter().find(|t| t.kind == ThingKind::Wonder && t.room != m.room)?.id) }
                "Glint" => { let m = w.wonder.as_ref()?; let p = *m.lights.iter().find(|p| f.room_of(p.0, p.1) != m.room as i32)?; (p, f.room_of(p.0, p.1) as usize) }
                _ if w.wonder.as_ref().is_some_and(|m| format!("{:?}", m.what) == what) => { let m = w.wonder.as_ref()?; (m.at, m.room) }
                _ => match w.hoard.iter().find(|c| format!("{:?}", c.whose) == what) {
                    Some(c) => thing(c.thing),
                    None => { let s = w.secrets.scenes.iter().find(|s| format!("{:?}", s.tale) == what)?; (s.at, s.room) }
                },
            };
            Some((w, at, room))
        }).expect("some floor has one");
        let who: Vec<u32> = w.secrets.scenes.iter().filter(|s| s.room == room).filter_map(|s| s.who).collect();
        w.mobs.retain(|m| who.contains(&m.id));
        w.lab_faces(at, room, 2.6);
        (w, at)
    }
    /// Puts the player into a room, as near to `off` tiles from a point as there is a clear view of it, looking at that.
    fn lab_faces(&mut self, at: (f32, f32), room: usize, off: f32) {
        // As far off as there is a clear view of it, up to a few steps.
        let f = &self.floor;
        let good = |x: f32, y: f32| { let i = f.idx(x, y); f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 };
        let spot = (0..f.tiles.len()).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).filter(|p| good(p.0, p.1) && f.room_of(p.0, p.1) == room as i32 && crate::nav::clear(f, p.0, p.1, at.0, at.1, true))
            .min_by(|a, b| { let k = |p: &(f32, f32)| ((p.0 - at.0).hypotenuse(p.1 - at.1) - off).abs(); k(a).against(&k(b)) }).unwrap_or(f.start);
        (self.player.x, self.player.y, self.player.px, self.player.py) = (spot.0, spot.1, spot.0, spot.1);
        self.player.face = (at.1 - spot.1).arctangent2(at.0 - spot.0);
        (self.player.lives, self.player.max_lives, self.player.charges) = (9, 9, 12);
        self.sim.checkpoint.clear();
    }
    /// A real floor with an odd place on it, finished or not, and nobody about but who belongs to it. Says where to look, or why
    /// there is none.
    pub fn lab_odd(seed: u32, what: crate::odd::Odd) -> Result<(World, (f32, f32)), String> {
        let row = what.row();
        let from = row.by.map_or(row, |o| o.row());
        if from.lay.is_none() { return Err(format!("nothing lays the {} yet", from.name)); }
        let floors = (seed..seed + 40).flat_map(|s| (from.floors.0..=from.floors.1).map(move |d| (s, d)));
        let (mut w, here) = floors.into_iter().find_map(|(s, d)| { let w = World::odd_forced(s, d, what); let h = w.odds.here.clone()?; Some((w, h)) }).ok_or_else(|| format!("no floor of forty seeds has room for the {}", from.name))?;
        w.mobs.retain(|m| here.rooms.iter().any(|r| *r as i32 == m.room));
        w.lab_faces(here.at, here.rooms[0], 4.5);
        w.sim.lab = true;
        Ok((w, here.at))
    }
    /// One grain of a stuff, in the air, to put wherever it is wanted.
    pub fn grain_for_tools(&self, stuff: gem_matter::Stuff) -> crate::ether::Grain { crate::ether::Grain::dust(0., 0., 1., (0., 0., 0.), stuff, [200, 190, 170]) }
}
