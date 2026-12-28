//! What somebody put away and shut. A coffer is a body like any other furniture, and what it is made of says how it is got into:
//! a key or a wire turns the lock, blows, balls and bile take the lock off it, and then all that was in it is there. Or the
//! box itself is broken, and then what is in it fares as things do: glass breaks, paper and powder do not come through a fire.
//! It can be heard beforehand what there is to lose.
//!
//! Like secrets, coffers are set down on the finished floor by dice of their own, and nothing the way down asks for is in one.

use gem_matter::same::Same;
use crate::data::{Family, Item, Relic};
use crate::ether::Grain;
use crate::map::*;
use crate::place::Purpose;
use crate::rng::Rng;
use crate::secrets::What;
use crate::state::*;
use crate::tuning::{BOMB_FUSE, hoard::*, noise};
use gem_matter::bank::sears;
use gem_matter::{Figure, Stuff, Zone, laws::eats_metal, plan};

/// What it is shut up in, by a thing's `n`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Case { Oak, Iron, Stone }
impl Case {
    pub const ALL: [Case; 3] = [Case::Oak, Case::Iron, Case::Stone];
    pub fn of(t: &Thing) -> Case { Case::ALL[t.n.clamp(0, 2) as usize] }
    pub fn figure(self) -> Figure { [Figure::Coffer, Figure::Strongbox, Figure::Tomb][self as usize] }
    pub fn name(self) -> &'static str { ["coffer", "strongbox", "tomb"][self as usize] }
    /// Whether there is a lock on it, or only its own weight.
    pub fn locked(self) -> bool { plan(self.figure()).slots.iter().any(|s| s.zone == Zone::Held) }
    pub fn burns(self) -> bool { crate::groan::mostly(self.figure()).row().tinder > 0. }
}

/// Who put it there. That says where it stands, what it is and what is in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whose { /// Among other wares.
    Pedlar, /// At a dead end, and some of it lost on the way there.
    Thief, /// Where there is a guard.
    Watch, /// By the fire.
    Smith, /// Among bones.
    Dead }
impl Whose {
    pub const ALL: [Whose; 5] = [Whose::Pedlar, Whose::Thief, Whose::Watch, Whose::Smith, Whose::Dead];
    pub fn case(self) -> Case { match self { Whose::Pedlar | Whose::Thief => Case::Oak, Whose::Watch | Whose::Smith => Case::Iron, Whose::Dead => Case::Stone } }
    /// What is seen when it is open.
    fn told(self) -> &'static str {
        match self {
            Whose::Pedlar => "A pedlar's stock, each thing wrapped, and a list. He meant to come back.",
            Whose::Thief => "Nobody's own things: three sorts of purse, and no two alike.",
            Whose::Watch => "The watch's stores. The count on the lid was right.",
            Whose::Smith => "What a smith did not leave lying about.",
            Whose::Dead => "Somebody was laid here with what they would need.",
        }
    }
    /// What was dropped between the door and it.
    fn drops(self) -> Option<Stuff> { match self { Whose::Thief => Some(Stuff::Gold), _ => None } }
}

/// One of them. It is shut until its thing is `on`.
#[derive(Clone, Debug)]
pub struct Coffer { /// Its place in `floor.things`.
    pub thing: usize, pub whose: Whose, pub holds: Vec<What>, /// It has been knocked, and heard.
    pub known: bool }
crate::pack::pack!(Coffer { thing, whose, holds, known });
crate::pack::pack_all!(Whose);

/// How a thing fares when what it is in is broken.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind { Glass, Paper, Powder, Hard }
pub fn kind(w: What) -> Kind {
    match w {
        What::Item(n) => match Item::from_index(n as usize).map(|i| i.info().family) { Some(Family::Potion) => Kind::Glass, Some(Family::Scroll) => Kind::Paper, Some(Family::Bomb) => Kind::Powder, _ => Kind::Hard },
        What::Charges(_) => Kind::Powder, What::Slip(_) | What::Word => Kind::Paper, What::Gem | What::Key | What::Bones => Kind::Hard,
    }
}
/// How a lock is turned, by whoever has what it takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way { Key, Wire }

/// Something good out of these families: nobody puts away what is no use.
fn good(rng: &mut Rng, of: &[Family]) -> What { let all: Vec<Item> = Item::ALL.iter().copied().filter(|i| !i.info().cruel && of.contains(&i.info().family)).collect(); What::Item(*rng.pick(&all) as i32) }

impl World {
    // ------------------------------------------------------------ before anybody comes
    /// After the secrets, so that nothing stands in front of one.
    pub(crate) fn lay_hoard(&mut self) {
        self.hoard.clear();
        if self.depth > crate::tuning::FLOORS { return; }
        let mut rng = Rng::named(self.floor.seed, &format!("hoard{}", self.floor.depth));
        let most = MOST[self.floor.depth.clamp(1, 3) as usize - 1];
        let mut turn = Whose::ALL;
        rng.shuffle(&mut turn);
        let mut gems = 0;
        for whose in turn {
            if self.hoard.len() >= most { break; }
            let mut rooms: Vec<usize> = (0..self.floor.rooms.len()).filter(|&r| self.floor.rooms[r].kind == RoomKind::Normal && !self.wondrous(r) && !self.secrets.scenes.iter().any(|s| s.room == r) && !self.hoard.iter().any(|c| self.floor.things[c.thing].room == r) && self.suits(whose, r)).collect();
            rng.shuffle(&mut rooms);
            if !rng.chance(CHANCE) { continue; }
            let Some((room, x, y, face)) = rooms.into_iter().find_map(|r| self.hoard_place(r, &mut rng).map(|p| (r, p.0, p.1, p.2))) else { continue };
            let mut gem = |rng: &mut Rng| if gems < GEMS { gems += 1; What::Gem } else { good(rng, &[Family::Device]) };
            use Family::*;
            let holds = match whose {
                Whose::Pedlar => vec![good(&mut rng, &[Potion]), good(&mut rng, &[Scroll, Device])],
                Whose::Thief => vec![gem(&mut rng), good(&mut rng, &[Potion, Scroll, Device])],
                Whose::Watch => vec![What::Charges(rng.int(3, 5)), good(&mut rng, &[Bomb, Device])],
                Whose::Smith => vec![good(&mut rng, &[Device]), What::Charges(rng.int(2, 3))],
                Whose::Dead => vec![gem(&mut rng), good(&mut rng, &[Scroll])],
            };
            let t = self.floor.add_thing(ThingKind::Coffer, x, y, room);
            (t.n, t.face) = (whose.case() as i32, face);
            let thing = t.id;
            self.hoard.push(Coffer { thing, whose, holds, known: false });
            if let Some(s) = whose.drops() { self.hoard_trail(thing, s, &mut rng); }
        }
        // Somebody wrote of what there is one of.
        if self.wonder.is_some() && let Some(c) = self.hoard.first_mut() { c.holds.push(What::Word); }
        self.sim.dirty = true;
    }
    /// Whether somebody like that would have put something down in this room.
    fn suits(&self, whose: Whose, r: usize) -> bool {
        use ThingKind::*;
        let f = &self.floor;
        let n = |of: &[ThingKind]| f.things.iter().filter(|t| !t.gone && t.room == r && of.contains(&t.kind)).count();
        let purpose = f.site(r).purpose;
        match whose {
            Whose::Pedlar => matches!(purpose, Purpose::Market | Purpose::Haven) || n(&[Crate, Barrel, Shelf]) >= 2,
            Whose::Thief => f.doors.iter().filter(|d| d.kind != DoorKind::Crack && (d.room == r || d.other == r)).count() == 1 || n(&[Nest]) > 0,
            Whose::Watch => matches!(purpose, Purpose::Barracks | Purpose::Armoury | Purpose::Prison) || self.mobs.iter().any(|m| m.room == r as i32 && matches!(m.kind, MobKind::Bonehand | MobKind::Sentry)),
            Whose::Smith => purpose == Purpose::Workshop || n(&[Forge, Anvil]) > 0 || f.rooms[r].biome == Biome::Ember,
            Whose::Dead => matches!(purpose, Purpose::Chapel | Purpose::Shrine) || f.rooms[r].biome == Biome::Bone || n(&[Bones]) >= 2,
        }
    }
    /// A place against a wall with room to stand in front of it, where it is in nobody's way; and which way it faces.
    fn hoard_place(&self, room: usize, rng: &mut Rng) -> Option<(f32, f32, f32)> {
        let f = &self.floor;
        let mut all = vec![];
        for (x, y) in self.bare_floor(room) {
            if self.mobs.iter().any(|m| (m.x - x).hypotenuse(m.y - y) < 1.3) || self.secrets.hollows.iter().any(|h| (h.crack().0 - x).hypotenuse(h.crack().1 - y) < 1.6) || (f.start.0 - x).hypotenuse(f.start.1 - y) < 3. || self.pools.at(x, y).is_some() { continue; }
            for s in crate::building::SIDES {
                let (dx, dy) = (s.0 as f32, s.1 as f32);
                let wall = |k: f32| { let i = f.idx(x - dx + dy * k, y - dy + dx * k); f.tiles[i] == Tile::Wall && f.door_at[i] < 0 };
                if !(-1..=1).all(|k| wall(k as f32)) || self.building.weak_at((x - dx) as i32, (y - dy) as i32).is_some() { continue; }
                // Two steps clear in front, and one to each side of the first.
                let clear = |a: f32, b: f32| { let i = f.idx(a, b); f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.room_at[i] == room as i16 && !f.things.iter().any(|t| !t.gone && in_floor(t.kind) && f.idx(t.x, t.y) == i) };
                if (1..=2).all(|k| clear(x + dx * k as f32, y + dy * k as f32)) && clear(x + dx + dy, y + dy + dx) && clear(x + dx - dy, y + dy - dx) { all.push((x, y, dy.arctangent2(dx))); }
            }
        }
        rng.shuffle(&mut all);
        // Nothing is shut off by it but the tile it stands on.
        let whole = f.reachable(false);
        // Nor before a crack that drinks: whatever is let fall there would slip off the lid, out of its reach.
        let mouth = self.secrets.mouth.map(|m| m.lip());
        let drinks = |p: &(f32, f32, f32)| mouth.is_some_and(|c| (c.0 - p.0).hypotenuse(c.1 - p.1) < 1.6);
        all.into_iter().filter(|p| !drinks(p)).take(TRIES).find(|p| {
            let mut with = f.clone();
            let i = with.idx(p.0, p.1);
            with.flags[i] |= SOLID;
            whole[i] && with.reachable(false).iter().enumerate().all(|(k, r)| *r || !whole[k] || k == i)
        })
    }
    /// A little of what was carried, along the way from the door.
    fn hoard_trail(&mut self, thing: usize, s: Stuff, rng: &mut Rng) {
        let (x, y, room, o) = { let t = &self.floor.things[thing]; (t.x, t.y, t.room, t.out()) };
        let steps = self.floor.steps((x + o.0, y + o.1));
        let f = &self.floor;
        let w = f.w as usize;
        let doors = f.doors.iter().filter(|d| d.room == room || d.other == room).flat_map(|d| { let c = d.center(); crate::building::SIDES.map(|s| (c.0 + s.0 as f32 * 1.01, c.1 + s.1 as f32 * 1.01)) }).filter(|p| f.room_of(p.0, p.1) == room as i32);
        let Some(mut i) = doors.map(|p| f.idx(p.0, p.1)).filter(|i| steps[*i] < u16::MAX).min_by_key(|i| (steps[*i], *i)) else { return };
        let mut way = vec![i];
        while steps[i] > 0 { let Some(n) = [i + 1, i - 1, i + w, i - w].into_iter().find(|n| steps[*n] < steps[i]) else { break }; way.push(n); i = n; }
        for i in way.into_iter().filter(|i| self.floor.tiles[*i] == Tile::Floor).collect::<Vec<_>>() { for _ in 0..TRAIL {
            let (gx, gy) = ((i % w) as f32 + rng.between(0.2, 0.8), (i / w) as f32 + rng.between(0.2, 0.8));
            let tint = crate::tries::tint(s, rng.int(0, 20) as usize);
            self.free(Grain::dust(gx, gy, 0.02, (0., 0., 0.), s, tint));
        } }
    }

    /// One set down in the lab, facing south, with this in it.
    pub fn lab_coffer(&mut self, whose: Whose, holds: Vec<What>, x: f32, y: f32) -> usize {
        let t = self.floor.add_thing(ThingKind::Coffer, x, y, 0);
        t.n = whose.case() as i32;
        let thing = t.id;
        self.hoard.push(Coffer { thing, whose, holds, known: false });
        self.sim.dirty = true;
        thing
    }

    // ------------------------------------------------------------ what can be known of it
    fn coffer(&self, thing: usize) -> Option<&Coffer> { self.hoard.iter().find(|c| c.thing == thing) }
    /// Whether there is anything in it that would shift.
    pub(crate) fn coffer_full(&self, thing: usize) -> bool { self.coffer(thing).is_some_and(|c| !c.holds.is_empty()) }
    /// It is jogged, and whoever jogs it hears what is in there to be broken. Said once.
    pub(crate) fn coffer_knocked(&mut self, thing: usize) {
        if self.floor.things[thing].on { return; }
        let Some(c) = self.hoard.iter_mut().find(|c| c.thing == thing && !c.known && !c.holds.is_empty()) else { return };
        c.known = true;
        let mut kinds: Vec<Kind> = c.holds.iter().map(|w| kind(*w)).collect();
        kinds.sort();
        kinds.dedup();
        let sounds = kinds.iter().map(|k| match k { Kind::Glass => "glass", Kind::Paper => "paper", Kind::Powder => "powder", Kind::Hard => "something hard" }).collect::<Vec<_>>().join(", and ");
        let but = if kinds.contains(&Kind::Glass) { ". Break the box and you break the glass" } else if kinds.contains(&Kind::Powder) { ". Keep fire away from it" } else if kinds.contains(&Kind::Paper) { ". It would not like a fire" } else { "" };
        self.say(format!("It shifts: {sounds}{but}."));
    }
    /// A key goes first, unless it is the last one and there is a vault still to be opened with it.
    fn coffer_way(&self) -> Option<Way> {
        let p = &self.player;
        let wire = p.items.contains(&Item::Snare) && self.knows(Item::Snare);
        if p.keys > 0 && !(wire && self.key_wanted()) { Some(Way::Key) } else if wire { Some(Way::Wire) } else { None }
    }
    /// The last key, and somewhere else to use it.
    fn key_wanted(&self) -> bool { self.player.keys == 1 && !self.player.relics.contains(&Relic::Cut) && self.floor.doors.iter().any(|d| d.locked) }
    /// Which thing in an open one comes out next: the first there is room for.
    fn coffer_next(&self, c: &Coffer) -> Option<usize> { let full = self.player.items.len() >= self.player.slots; c.holds.iter().position(|w| !(full && matches!(w, What::Item(_)))) }
    /// What Use says of it.
    pub(crate) fn coffer_line(&self, t: &Thing) -> Option<(String, bool)> {
        let case = Case::of(t);
        if t.on {
            let c = self.coffer(t.id).filter(|c| !c.holds.is_empty())?;
            let Some(k) = self.coffer_next(c) else { return Some(("Your satchel is full".into(), false)) };
            return Some((match c.holds[k] {
                What::Gem => "Take the gem".into(), What::Key => "Take the iron key".into(), What::Item(n) => format!("Take {}", self.name_of(Item::from_index(n as usize)?)), What::Charges(_) => "Take the powder and ball".into(), What::Word => "Read the letter".into(), What::Slip(_) | What::Bones => return None,
            }, true));
        }
        if !case.locked() { return Some(("Heave the slab aside. It will be heard".into(), true)); }
        Some(match self.coffer_way() {
            Some(Way::Key) => (format!("Unlock the {} with your iron key{}", case.name(), if self.key_wanted() { ". The vault will want it too" } else { "" }), true),
            Some(Way::Wire) => (format!("Work the lock of the {} with your snare wire", case.name()), true),
            None => (format!("Locked. {}, and leave the rest whole", if case.burns() { "Strike the lock off" } else { "Shoot the lock off, or let bile at it" }), false),
        })
    }

    // ------------------------------------------------------------ open
    pub(crate) fn coffer_use(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y, case) = (t.x, t.y, Case::of(t));
        if t.on { return self.coffer_take(i); }
        if !case.locked() { self.noise(x, y, noise::BAR, false); return self.coffer_opens(i); }
        match self.coffer_way() {
            Some(Way::Key) => if !self.player.relics.contains(&Relic::Cut) { self.player.keys -= 1; },
            Some(Way::Wire) => if let Some(k) = self.player.find(Item::Snare) { self.player.take_from(k); },
            None => return,
        }
        self.emit(Ev::Unlock, x, y, 0.);
        self.noise(x, y, noise::DOOR, true);
        self.coffer_opens(i);
    }
    /// The lid is up, and all of it is there.
    fn coffer_opens(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        if t.on || t.gone { return; }
        t.on = true;
        let (x, y) = (t.x, t.y);
        self.emit(Ev::Chest, x, y, 0.);
        if let Some(c) = self.coffer(i) { let line = c.whose.told(); self.say(line); }
    }
    fn coffer_take(&mut self, i: usize) {
        let Some(c) = self.hoard.iter().position(|c| c.thing == i) else { return };
        let Some(k) = self.coffer_next(&self.hoard[c]) else { return };
        let what = self.hoard[c].holds.remove(k);
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        match what {
            What::Gem => self.take_gems(1, x, y),
            What::Key => { self.player.keys += 1; self.emit(Ev::Key, x, y, 0.); }
            What::Item(n) => if let Some(item) = Item::from_index(n as usize) { self.takes(item); },
            // What there is no room for stays.
            What::Charges(n) => { let had = self.player.charges; self.add_charges(n); let left = n - (self.player.charges - had); if left > 0 { self.floor.add_thing(ThingKind::Charges, self.player.x, self.player.y, self.player.room.max(0) as usize).n = left; } }
            What::Word => self.wonder_told(),
            What::Slip(_) | What::Bones => {}
        }
    }
    /// The box is broken, whatever broke it, and is no more. `fire`: so was everything about it.
    pub(crate) fn coffer_bursts(&mut self, i: usize, fire: bool) {
        let Some(k) = self.hoard.iter().position(|c| c.thing == i) else { return };
        let c = self.hoard.swap_remove(k);
        let (x, y, room) = { let t = &self.floor.things[i]; (t.x, t.y, t.room) };
        let fire = fire || self.hot(x, y);
        let (mut glass, mut burnt) = (false, false);
        for (n, what) in c.holds.into_iter().enumerate() {
            let a = n as f32 * 2.4 + i as f32;
            let (px, py) = (x + a.cosine() * 0.22, y + a.sine() * 0.22);
            match (kind(what), what) {
                (Kind::Glass, _) => { glass = true; self.events.push(Event { kind: Ev::IceBreaks, x: px, y: py, h: 0.2, n: 8., ..Default::default() }); }
                (Kind::Paper, _) if fire => burnt = true,
                // It says so before it goes.
                (Kind::Powder, What::Item(_)) if fire => { let t = self.floor.add_thing(ThingKind::Bomb, px, py, room); (t.on, t.t) = (true, BOMB_FUSE); self.emit(Ev::BombLit, px, py, 0.); }
                (Kind::Powder, _) if fire => { burnt = true; self.emit(Ev::Puff, px, py, 1.5); }
                _ => self.leave(what, px, py, room),
            }
        }
        if glass || burnt { self.say(match (glass, burnt) { (true, true) => "Glass, and ash. The rest is on the floor.", (true, false) => "There was glass in it. There was.", _ => "What would burn in it has burnt." }); }
    }

    // ------------------------------------------------------------ and what else gets in
    pub(crate) fn hoard_step(&mut self) {
        let eats = self.sim.beat.is_multiple_of(EATS_EVERY);
        for i in self.hoard.iter().map(|c| c.thing).collect::<Vec<_>>() {
            // Whoever clears a floor by hand clears these with it.
            if self.floor.things.get(i).is_none_or(|t| t.gone) { self.hoard.retain(|c| c.thing != i); continue; }
            if eats && !self.floor.things[i].on { self.coffer_eaten(i); }
            let Some(p) = self.prop(i) else { continue };
            // The lock is off it before the box is broken, or it is broken.
            let sprung = p.body.share(Zone::Held) < LOCK_HOLDS;
            let falls = eats && self.prop_fell(i);
            if falls { self.smash(i); } else if sprung { self.coffer_opens(i); }
        }
    }
    /// Bile at the foot of it climbs into what iron there is, and into the lock before the rest.
    fn coffer_eaten(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let f = Case::of(t).figure();
        let (x, y) = (t.x, t.y);
        let bites = |s: Stuff| !sears(s) && eats_metal(s);
        let slots = &plan(f).slots;
        if self.pools.cells.is_empty() || !slots.iter().any(|s| s.stuff == Stuff::Iron) { return; }
        let at = crate::building::SIDES.into_iter().chain([(0, 0)]).map(|s| (x.floor() as i32 + s.0, y.floor() as i32 + s.1)).max_by(|a, b| self.pools.on(a.0, a.1, bites).against(&self.pools.on(b.0, b.1, bites)));
        let Some((tx, ty)) = at.filter(|a| self.pools.on(a.0, a.1, bites) >= EATS_AT) else { return };
        let by = self.pools.cells.iter().find(|c| bites(c.stuff)).map(|c| c.stuff);
        self.pools.drain(tx, ty, EATS_USES, bites);
        let mut p = self.unprop(i);
        let mut low: Vec<usize> = (0..slots.len()).filter(|j| p.body.skin[*j].held && p.body.skin[*j].stuff == Stuff::Iron).collect();
        let rank = |j: usize| slots[j].at.2 + if slots[j].zone == Zone::Held { 0. } else { 9. };
        low.sort_by(|a, b| rank(*a).against(&rank(*b)).then(a.cmp(b)));
        for j in low.into_iter().take(EATS) { p.body.drop(&slots[j], j); }
        self.props.push(p);
        if let Some(s) = by { self.came(s, Stuff::Iron, x, y); }
    }
}
