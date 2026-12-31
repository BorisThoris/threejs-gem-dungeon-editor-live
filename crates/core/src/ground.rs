//! Ground that gives way. Here and there a floor is only a thin slab over the one below. What stands on it wears it down by
//! its weight, and so does whatever strikes it; it cracks, it warns, and it is a hole. Whoever is on it goes down with it,
//! player or creature, and is found below among what fell, hurt and alive. Nobody has to cross one: the way on, and everything
//! there is to be had, can be got at without.
//!
//! A `Slab` is one tile. `state`: 0 as it was built, then `CRACKED`, `GOING`, `HOLE`. `t`: how far gone it is, 1 being all it
//! can take, and from there the seconds it has been going. `n`: which patch it belongs to.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::lost::Lost;
use crate::map::*;
use crate::pack::{In, Out, Pack, Shape};
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{DT, FLOORS, building::ROOF_HEARD, ground::*, noise};
use gem_matter::{Stuff, V, bank::ALIGHT};

pub const CRACKED: u8 = 1;
pub const GOING: u8 = 2;
pub const HOLE: u8 = 3;

/// Something that went down before the player did, or with them: where, and what.
#[derive(Clone, Debug)]
pub struct Fallen { pub depth: u32, pub x: f32, pub y: f32, pub what: What }
crate::pack::pack!(Fallen { depth, x, y, what });
#[derive(Clone)]
pub enum What { You, Mob { kind: MobKind, hp: i32, clad: bool, body: Box<Body> }, Thing(ThingKind, i32), /// A piece of somebody or something. A line of text has no room for one: see `text`.
    Piece(Box<Lost>) }
// By hand, for whoever fell has a body, and that is written by what its figure is.
impl Pack for What {
    fn put(&self, o: &mut Out) {
        match self {
            What::You => o.byte(0),
            What::Mob { kind, hp, clad, body } => { o.byte(1); (*kind, *hp, *clad).put(o); body.save_put(figure(*kind, *clad), o); }
            What::Thing(kind, n) => { o.byte(2); (*kind, *n).put(o); }
            What::Piece(l) => { o.byte(3); l.put(o); }
        }
    }
    fn get(i: &mut In) -> Option<What> {
        Some(match i.byte()? {
            0 => What::You,
            1 => { let (kind, hp, clad) = Pack::get(i)?; What::Mob { kind, hp, clad, body: Box::new(Body::save_get(figure(kind, clad), i)?) } }
            2 => { let (kind, n) = Pack::get(i)?; What::Thing(kind, n) }
            3 => What::Piece(Pack::get(i)?),
            _ => return None,
        })
    }
    fn shape(s: &mut Shape) { s.named("ground::What You Mob Thing Piece", |s| { <(MobKind, i32, bool)>::shape(s); Body::save_shape(s); <(ThingKind, i32)>::shape(s); Lost::shape(s); }); }
}
impl std::fmt::Debug for What {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self { What::You => write!(f, "You"), What::Mob { kind, hp, .. } => write!(f, "{kind:?} {hp}"), What::Thing(k, n) => write!(f, "{k:?} {n}"), What::Piece(l) => write!(f, "piece of {:?}", l.figure) }
    }
}

/// `n` from here on: no patch, but a floor that somebody digs through, and `t` is how far they are. See `picks`.
pub const DUG: i32 = 1 << 20;
pub fn dug(t: &Thing) -> bool { t.kind == ThingKind::Slab && t.n >= DUG }
/// Whether a stone in the floor is held by nothing: thin ground, or a flag over teeth. True once it is cracked.
pub fn loose(t: &Thing) -> Option<bool> { (!t.gone && !dug(t) && matches!(t.kind, ThingKind::Slab | ThingKind::Flag)).then_some(t.state > 0) }
/// How thick it still is.
fn thick(t: &Thing) -> f32 { if dug(t) { (WHOLE * (1. - t.t)).larger(THICK) } else { THICK } }

/// How much a slab carries for as long as one likes, in grains of stone, as `World::weight_on` counts: less where it burns.
fn bears(thick: f32, hot: bool) -> f32 { Stuff::Stone.slab(thick, 1., if hot { ALIGHT } else { 0 }, 0) }

pub fn open(t: &Thing) -> bool { t.kind == ThingKind::Slab && t.state == HOLE }
/// Nobody sets foot in a hole by walking. Sight goes over it, and so does what flies.
pub(crate) fn holes(f: &Floor, walk: &mut [bool], thru: &mut [bool]) {
    for t in f.things.iter().filter(|t| open(t)) { let i = f.idx(t.x, t.y); (walk[i], thru[i]) = (true, true); }
}
/// What can be picked up, and so is worth finding again.
pub(crate) fn portable(k: ThingKind) -> bool { matches!(k, ThingKind::Gem | ThingKind::Drop | ThingKind::Charges | ThingKind::Key | ThingKind::Slip | ThingKind::Satchel) }

/// Puts thin ground on a floor that is drawn: small patches out of the way, one after another, each only where everything can
/// still be walked to with all of it gone, and none where something `lies` already: it would go under that with nobody there.
/// `under`: if there are any, only where all of it is over one, and where the fall is lowest.
fn patches(f: &Floor, lies: impl Iterator<Item = usize>, under: Option<&[Option<(f32, f32)>]>, rng: &mut Rng) -> Vec<Vec<usize>> {
    let id = |x: i32, y: i32| (y * f.w + x) as usize;
    let mut taken = vec![false; f.tiles.len()];
    for t in f.things.iter().filter(|t| !t.gone) { taken[f.idx(t.x, t.y)] = true; }
    for s in &f.spawns { taken[f.idx(s.x, s.y)] = true; }
    for i in lies { taken[i] = true; }
    let plain = |x: i32, y: i32, room: i16| x > 0 && y > 0 && x < f.w && y < f.h && { let i = id(x, y); f.tiles[i] == Tile::Floor && f.room_at[i] == room && f.door_at[i] < 0 && f.flags[i] & (SOLID | OPAQUE) == 0 };
    let mut at: Vec<(i32, i32)> = (0..f.tiles.len() as i32).map(|i| (i % f.w, i / f.w)).filter(|(x, y)| {
        let i = id(*x, *y);
        f.room_at[i] >= 0 && f.rooms[f.room_at[i] as usize].kind == RoomKind::Normal && f.tiles[i] == Tile::Floor
            && (f.start.0 - *x as f32).hypotenuse(f.start.1 - *y as f32) > FROM_START
    }).collect();
    rng.shuffle(&mut at);
    if let Some(u) = under {
        at.retain(|p| u[id(p.0, p.1)].is_some());
        at.sort_by(|a, b| { let far = |p: &(i32, i32)| u[id(p.0, p.1)].map_or(0., |u| u.1); far(a).against(&far(b)) });
    }
    let walked = |gone: &[Vec<usize>]| {
        let mut g = f.clone();
        for i in gone.iter().flatten() { g.flags[*i] |= SOLID; }
        g.careful()
    };
    let whole = walked(&[]);
    let (mut out, mut rooms, mut tries): (Vec<Vec<usize>>, Vec<i16>, usize) = (vec![], vec![], 0);
    for (x, y) in at {
        if out.len() >= PATCHES[(f.depth as usize - 1).min(2)] || tries >= TRIES { break; }
        let room = f.room_at[id(x, y)];
        if rooms.contains(&room) { continue; }
        let (w, h) = *rng.pick(&[(2, 2), (3, 2), (2, 3), (3, 3)]);
        let all: Vec<(i32, i32)> = (0..h).flat_map(|b| (0..w).map(move |a| (x + a, y + b))).collect();
        // Level, with nothing on it, and not on a threshold.
        let ground = f.ground[id(x, y)];
        if under.is_some_and(|u| all.iter().any(|p| !plain(p.0, p.1, room) || u[id(p.0, p.1)].is_none())) { continue; }
        if !all.iter().all(|p| plain(p.0, p.1, room) && f.lining_at(id(p.0, p.1)).is_none() && !taken[id(p.0, p.1)] && f.ground[id(p.0, p.1)] == ground) { continue; }
        if (-2..h + 2).any(|b| (-2..w + 2).any(|a| { let (p, q) = (x + a, y + b); p >= 0 && q >= 0 && p < f.w && q < f.h && f.door_at[id(p, q)] >= 0 })) { continue; }
        tries += 1;
        out.push(all.iter().map(|p| id(p.0, p.1)).collect());
        // Whatever could be walked to still can.
        let now = walked(&out);
        let kept = whole.iter().zip(&now).enumerate().all(|(i, (a, b))| !*a || *b || out.iter().any(|p| p.contains(&i)));
        if kept { rooms.push(room); } else { out.pop(); }
    }
    out
}

impl World {
    pub(crate) fn ground_lay(&mut self, hollows: &[Option<(f32, f32)>]) {
        if self.depth == 0 || self.depth >= FLOORS || self.floor.depth != self.depth || self.sim.lab { return; }
        let mut rng = Rng::named(self.seed, &format!("ground{}", self.depth));
        for (n, p) in patches(&self.floor, self.pools.cells.iter().map(|c| self.pools.tile_of(c.at)).chain(self.lost.iter().map(|l| self.floor.idx(l.at.0, l.at.1))), (!hollows.is_empty()).then_some(hollows), &mut rng).into_iter().enumerate() {
            let w = self.floor.w;
            let mid = |i: usize| ((i as i32 % w) as f32 + 0.5, (i as i32 / w) as f32 + 0.5);
            let room = self.floor.room_at[p[0]] as usize;
            // On the widest of them lies something, for whoever is quick, or looks for it below. It is nothing the slab would go under by itself.
            if p.len() == 9 { let (x, y) = mid(p[4]); let item = (0..TRIES).map(|_| crate::data::roll_item(&mut rng, self.depth)).find(|i| self.lies_on_thin(*i)); if let Some(item) = item { self.floor.add_thing(ThingKind::Drop, x, y, room).n = item as i32; } }
            for i in p { let (x, y) = mid(i); self.floor.add_thing(ThingKind::Slab, x, y, room).n = n as i32; }
        }
    }
    /// Thin ground carries this for good.
    fn lies_on_thin(&self, item: crate::data::Item) -> bool { crate::shards::whole(crate::lying::look(item as usize, &self.lore.tint)) < bears(THICK, false) }

    // ------------------------------------------------------------ how it goes
    pub(crate) fn ground_step(&mut self) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.kind != ThingKind::Slab || t.gone { continue; }
            let turn = self.sim.beat.wrapping_add(t.id as u32);
            match t.state {
                HOLE => if turn % 4 == 0 && self.ground_takes(i) { return; }
                // Nobody is here, and what opens needs somebody to look at it: it hangs on until then.
                GOING if self.breaks() && self.sim.nobody => {}
                GOING => {
                    self.floor.things[i].t += DT;
                    if self.floor.things[i].t >= 1. + WARNS { self.ground_gives(i); if !self.breaks() && self.ground_takes(i) { return; } }
                }
                _ => if turn % EVERY == 0 {
                    let k = self.slab_asked(t);
                    if k > 1. { self.ground_worn(i, EVERY as f32 * DT / LASTS * k.smaller(MOST)); }
                }
            }
        }
    }
    /// What lies on a slab, over what that carries for as long as one likes.
    fn slab_asked(&self, t: &Thing) -> f32 {
        let (tx, ty) = (t.x.floor() as i32, t.y.floor() as i32);
        self.weight_on(tx, ty) / bears(thick(t), self.fires.iter().any(|f| (f.x, f.y) == (tx, ty)))
    }
    /// The same for whoever looks at it: None where there is no such slab, and over 1 for one that is on its way down.
    pub(crate) fn thin_share(&self, t: &Thing) -> Option<f32> {
        (t.kind == ThingKind::Slab && !t.gone && t.state != HOLE).then(|| { let k = self.slab_asked(t); if t.state == GOING { k.larger(1.01) } else { k } })
    }
    /// So much of what a thin slab can take is used up: of a thick one that is less.
    fn ground_worn(&mut self, i: usize, by: f32) { let k = THICK / thick(&self.floor.things[i]); self.ground_dug(i, by * k * k); }
    /// So much of a slab is gone.
    pub(crate) fn ground_dug(&mut self, i: usize, by: f32) {
        let t = &mut self.floor.things[i];
        if t.state >= GOING { return; }
        t.t = (t.t + by).smaller(1.);
        let cracks = if dug(t) { 1. - THICK / WHOLE } else { CRACKS };
        let (x, y, far) = (t.x, t.y, t.t);
        let now = if far >= 1. { GOING } else if far >= cracks { CRACKED } else { 0 };
        if now == t.state { return; }
        t.state = now;
        // Whoever is below hears it coming.
        if now == GOING { self.below_wakes(); }
        self.sim.dirty = true;
        self.emit(Ev::GroundCracks, x, y, far);
        self.noise(x, y, noise::HIT, true);
        self.draws_below(false);
        self.each(|w| { if (w.player.x - x).hypotenuse(w.player.y - y) < 1.2 { w.say(if now == GOING { "The floor is going." } else if w.breaks() { "The floor cracks under you. There is a room under it." } else { "The floor cracks under you. There is nothing below it." }); } });
    }
    /// Something struck the floor here, as hard as `force`: 1 breaks a slab that nothing has touched.
    pub(crate) fn ground_struck(&mut self, x: f32, y: f32, force: f32) {
        let at = self.floor.idx(x, y);
        if let Some(i) = self.floor.things.iter().position(|t| t.kind == ThingKind::Slab && !t.gone && t.state < GOING && self.floor.idx(t.x, t.y) == at) { self.ground_worn(i, force); }
    }
    /// Something of so much weight came down on it, as fast as that.
    pub(crate) fn ground_landed(&mut self, x: f32, y: f32, weight: f32, speed: f32) { self.ground_struck(x, y, weight * (1. + speed) / bears(THICK, false) / AT_ONCE); }
    /// The same all round a place, and less further off.
    pub(crate) fn ground_blown(&mut self, push: &crate::shove::Shove, only_thin: bool) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.kind == ThingKind::Slab && !t.gone && (!only_thin || !dug(t)) && let Some(p) = push.on(t.x, t.y) { self.ground_worn(i, BLAST * p.hard); }
        }
    }
    /// A blow aimed at the floor. Says whether it met thin ground.
    pub(crate) fn ground_hewn(&mut self, damage: i32, reach: f32) -> bool {
        self.floor_ahead(reach).is_some_and(|(x, y)| self.ground_hewn_at(x, y, damage))
    }
    pub(crate) fn ground_hewn_at(&mut self, x: f32, y: f32, damage: i32) -> bool {
        let at = self.floor.idx(x, y);
        if !self.floor.things.iter().any(|t| t.kind == ThingKind::Slab && t.state < HOLE && !dug(t) && self.floor.idx(t.x, t.y) == at) { return false; }
        self.ground_struck(x, y, damage as f32 * BLOW);
        true
    }
    fn ground_gives(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        (t.state, t.t) = (HOLE, 0.);
        let (x, y, patch) = (t.x, t.y, t.n);
        let at = self.floor.idx(x, y);
        if self.breaks() && !self.over_the_gap() {
            // From here on it is no thing any more, but a tile that is open, or lower.
            let hollow = !dug(&self.floor.things[i]);
            (self.floor.things[i].gone, self.floor.things[i].state) = (true, 0);
            self.floor_opens(&[at], hollow);
        } else {
            let deep = if self.over_the_gap() { crate::tuning::crown::GAP_DEEP } else { DEEP };
            self.floor.walls.paving_forget(at, false);
            self.floor.sink(at, deep);
            self.sim.dirty = true;
            self.emit(Ev::GroundGives, x, y, 0.);
            self.noise(x, y, ROOF_HEARD, true);
        }
        // What it was joined to feels it.
        for k in 0..self.floor.things.len() {
            let t = &self.floor.things[k];
            if t.kind == ThingKind::Slab && t.n == patch && (t.x - x).abs() + (t.y - y).abs() < 1.1 { self.ground_worn(k, PULLS); }
        }
    }

    // ------------------------------------------------------------ who goes with it
    /// Everything over a hole goes down it. True when the player did, and the world is another.
    fn ground_takes(&mut self, i: usize) -> bool {
        let (x, y) = { let t = &self.floor.things[i]; (t.x, t.y) };
        let (at, depth) = (self.floor.idx(x, y), self.depth);
        let here = |f: &Floor, x: f32, y: f32| f.idx(x, y) == at;
        let mut down = vec![];
        for m in self.mobs.iter_mut().filter(|m| !m.gone && m.h < 0.3 && m.mode != Mode::Away) {
            if !here(&self.floor, m.x, m.y) { continue; }
            let alive = m.mode != Mode::Dead;
            m.gone = true;
            self.events.push(Event { kind: Ev::Smash, x: m.x, y: m.y, ..Default::default() });
            // The Warden finds a way back up. It always does.
            if m.kind == MobKind::Warden {
                m.set(Mode::Dead);
                // Its body went down with it, and it comes back in another.
                let rev = std::mem::take(&mut m.body).rev;
                m.body.rev = rev;
                self.sim.warden.back_at = self.time + crate::tuning::WARDEN_RETURNS;
                self.sim.warden.learned = true;
                self.sim.dirty = true;
                (self.warden_says, self.notice) = ("The Warden is a floor below", "The Warden goes through the floor. It will want to come back up.".into());
                continue;
            }
            // The dead go down in the pieces they are in.
            if !alive { continue; }
            m.set(Mode::Dead);
            // What a thief had in its fist it still has, and lets go of below.
            if m.flag && m.kind == MobKind::Cutpurse { down.push(Fallen { depth: depth + 1, x: m.x, y: m.y, what: What::Thing(ThingKind::Gem, 0) }); }
            down.push(Fallen { depth: depth + 1, x: m.x, y: m.y, what: What::Mob { kind: m.kind, hp: (m.hp - HURTS).max(1), clad: m.clad, body: Box::new(std::mem::take(&mut m.body)) } });
        }
        // What flies over the hole is not in it.
        let over: Vec<usize> = self.lost.iter().filter(|l| l.at.2 >= 0.6).filter_map(|l| l.goods()).collect();
        for t in self.floor.things.iter_mut().filter(|t| !t.gone && t.kind != ThingKind::Slab && !is_hung(t.kind) && !over.contains(&t.id)) {
            if (t.x - x).abs() >= 0.5 || (t.y - y).abs() >= 0.5 { continue; }
            if t.solid { continue; }
            t.gone = true;
            // What is written on a slip is about the floor it was on.
            let n = if t.kind == ThingKind::Slip { crate::secrets::FROM_ABOVE } else { t.n };
            if portable(t.kind) { down.push(Fallen { depth: depth + 1, x: t.x, y: t.y, what: What::Thing(t.kind, n) }); }
        }
        // What stands on it stands on nothing.
        for k in 0..self.floor.things.len() { let t = &self.floor.things[k]; if t.solid && !t.gone && (t.x - x).abs() < 0.5 && (t.y - y).abs() < 0.5 { if is_breakable(t.kind) { self.smash(k); } else { self.floor.things[k].gone = true; self.unblock(x, y); } } }
        let floor = &self.floor;
        for l in self.lost.extract_if(.., |l| l.goods().is_none() && l.at.2 < 0.6 && floor.idx(l.at.0, l.at.1) == at) { down.push(Fallen { depth: depth + 1, x: l.at.0, y: l.at.1, what: What::Piece(Box::new(l)) }); }
        self.pools.drain(x.floor() as i32, y.floor() as i32, f32::MAX, |_| true);
        self.fires.retain(|f| (f.x, f.y) != (x.floor() as i32, y.floor() as i32));
        // Under the last floor there is none to be found on.
        if self.over_the_gap() { return false; }
        self.fallen.append(&mut down);
        // Only so many pieces are kept, the last ones.
        let over = self.fallen.iter().filter(|f| matches!(f.what, What::Piece(_))).count().saturating_sub(PIECES);
        let mut n = 0;
        self.fallen.retain(|f| !matches!(f.what, What::Piece(_)) || { n += 1; n > over });
        let who = self.party_where(|p| here(&self.floor, p.x, p.y));
        self.sit(who);
        if !here(&self.floor, self.player.x, self.player.y) { return false; }
        self.falls_through();
        true
    }
    /// Somebody who is pushed over the edge does not stop at it.
    pub(crate) fn ground_tips(&mut self, m: &mut Mob, angle: f32, push: f32) {
        if push <= 0. || m.h >= 0.3 || m.rooted() { return; }
        let (x, y) = (m.x + angle.cosine() * TIPS, m.y + angle.sine() * TIPS);
        let at = self.floor.idx(x, y);
        if self.floor.things.iter().any(|t| open(t) && self.floor.idx(t.x, t.y) == at) { (m.x, m.y) = (at as i32 % self.floor.w, at as i32 / self.floor.w).into_mid(); }
    }
    /// Down, without paying. It costs a heart, but never the last one, and the door that was not paid is owed below.
    pub(crate) fn falls_through(&mut self) {
        if self.phase != Phase::Play || self.depth == 0 || self.depth >= FLOORS { return; }
        let (x, y) = (self.player.x, self.player.y);
        self.emit(Ev::Descend, x, y, self.depth as f32);
        let n = HURTS.smaller(self.player.lives - 1);
        self.lose(n, "a fall", Stuff::Stone, x, y);
        // The floor meets the legs first.
        self.wounded(&crate::wounds::Strike::QUAKE, n, x, y);
        self.player.owed = if self.sim.falls_free { 0 } else { self.toll };
        self.fallen.push(Fallen { depth: self.depth + 1, x, y, what: What::You });
        // What the last rest gave was asked for up here.
        self.slab.took = None;
        self.enter(self.depth + 1);
        (self.phase, self.phase_t) = (Phase::Descend, 0.);
    }

    // ------------------------------------------------------------ and is found below
    /// The nearest place to one above where somebody can land: open floor that can be walked to, in no room that is shut or has
    /// rules of its own, with nothing on it.
    fn ground_under(&self, reach: &[bool], x: f32, y: f32, not: &[(f32, f32)], far: impl Fn(f32, f32) -> bool) -> Option<(f32, f32)> {
        let f = &self.floor;
        let mut taken: Vec<bool> = reach.iter().map(|r| !r).collect();
        for t in f.things.iter().filter(|t| !t.gone) { taken[f.idx(t.x, t.y)] = true; }
        (0..f.tiles.len()).filter(|&i| !taken[i] && f.tiles[i] == Tile::Floor && !self.sim.walk[i] && f.door_at[i] < 0 && f.room_at[i] >= 0
            && matches!(f.rooms[f.room_at[i] as usize].kind, RoomKind::Normal | RoomKind::Start | RoomKind::Treasure))
            .map(|i| (i as i32 % f.w, i as i32 / f.w).into_mid()).filter(|p| !not.contains(p) && far(p.0, p.1))
            .min_by(|a, b| (a.0 - x).hypotenuse(a.1 - y).against(&(b.0 - x).hypotenuse(b.1 - y)))
    }
    /// What came down before the player, or with them, is where it landed. After `rebuild`.
    pub(crate) fn ground_lands(&mut self) {
        let mut all = std::mem::take(&mut self.fallen);
        // Where what is left stays, so does what has come down onto a floor that nobody is on yet.
        let rest: Vec<Fallen> = all.extract_if(.., |f| f.depth != self.depth).collect();
        if self.ways.stays { self.fallen = rest; }
        self.sim.fell = text(&all);
        // What was left at the stair above has not fallen.
        let left = all.extract_if(.., |f| matches!(f.what, What::Thing(_, n) if n >= crate::bags::LEFT && n < DUG)).collect();
        self.satchel_waits(left);
        if all.is_empty() { return; }
        let reach = self.floor.reachable(false);
        let (mut off, mut used) = ((0., 0.), vec![]);
        let you = all.iter().find(|f| matches!(f.what, What::You)).map(|f| (f.x, f.y));
        if let Some((x, y)) = you {
            let foes: Vec<(f32, f32, f32)> = self.mobs.iter().filter(|m| !m.gone).map(|m| (m.x, m.y, if m.kind == MobKind::Warden { FROM_WARDEN } else { FROM_FOES })).collect();
            let f = &self.floor;
            let quiet = |x: f32, y: f32| foes.iter().all(|m| (m.0 - x).hypotenuse(m.1 - y) > m.2);
            let (tx, ty) = self.ground_under(&reach, x, y, &[], quiet).unwrap_or(f.start);
            off = (tx - x, ty - y);
            used.push((tx, ty));
            let p = &mut self.player;
            (p.x, p.y, p.px, p.py) = (tx, ty, tx, ty);
            p.safe_until = self.time + LANDS_SAFE;
            self.emit(Ev::Lands, tx, ty, 0.);
            let owed = self.player.owed;
            self.say(if owed > 0 { format!("You land in what was the floor. The toll you missed is owed: the door here asks {} gems.", self.toll) } else { "You land in what was the floor.".into() });
            for (dx, dy) in [(1., 0.), (0., 1.), (-1., 0.)] {
                let i = self.floor.idx(tx + dx, ty + dy);
                if self.floor.tiles[i] == Tile::Floor && !self.sim.walk[i] && self.floor.door_at[i] < 0 && !self.floor.things.iter().any(|t| !t.gone && self.floor.idx(t.x, t.y) == i) {
                    let room = self.floor.room_at[i].max(0) as usize;
                    self.floor.add_thing(ThingKind::Rubble, tx + dx, ty + dy, room);
                }
            }
        }
        let (sx, sy) = self.floor.start;
        for f in all {
            let (x, y) = (f.x + off.0, f.y + off.1);
            // Nobody waits at the foot of the stair.
            let clear = |x: f32, y: f32| you.is_some() || (x - sx).hypotenuse(y - sy) > FROM_FOES;
            match f.what {
                What::You => {}
                What::Mob { kind, hp, clad, body } => {
                    let Some((x, y)) = self.ground_under(&reach, x, y, &used, clear) else { continue };
                    used.push((x, y));
                    let m = self.spawn(kind, x, y);
                    (m.hp, m.clad, m.body, m.gone) = (hp.smaller(m.max_hp), clad, *body, false);
                    // It has the wind knocked out of it, as you have.
                    m.set(Mode::Stagger);
                    m.timer = STUNS;
                }
                What::Thing(kind, n) => {
                    let Some((x, y)) = self.ground_under(&reach, x, y, &used, |_, _| true) else { continue };
                    used.push((x, y));
                    let room = self.floor.room_of(x, y).max(0) as usize;
                    self.floor.add_thing(kind, x, y, room).n = n;
                }
                What::Piece(mut l) => {
                    let Some((tx, ty)) = self.ground_under(&reach, x, y, &[], |_, _| true) else { continue };
                    let by = V(tx - l.at.0, ty - l.at.1, 0.);
                    for p in &mut l.parts { p.at = p.at + by; }
                    l.at = l.at + by;
                    l.id = self.sim.next_id;
                    self.sim.next_id += 1;
                    self.lost.push(*l);
                }
            }
        }
    }

    /// What a fall leaves owing on a new floor: no more than lies about there and is in the purse, on top of its own toll.
    pub(crate) fn ground_forgives(&mut self) {
        if !self.fallen.iter().any(|f| f.depth == self.depth && matches!(f.what, What::You)) { return; }
        let p = &mut self.player;
        p.owed = p.owed.smaller(self.floor.free_gems + p.gems - self.floor.toll).max(0);
    }

    // ------------------------------------------------------------ what others ask
    /// Holes that somebody could let themselves down through.
    pub fn ways_down(&self) -> impl Iterator<Item = (f32, f32)> + '_ { self.floor.things.iter().filter(|t| !t.gone && open(t)).map(|t| (t.x, t.y)) }

    /// For comparing: whoever falls owes nothing for it.
    pub fn lab_falls_free(&mut self) { self.sim.falls_free = true; }
    /// A real floor with nobody on it, two steps in front of its first thin ground.
    pub fn lab_ground(seed: u32) -> World {
        let (mut w, x, y, dx) = (seed..).find_map(|s| {
            let w = World::new(s, crate::data::Delver::ALL[0]);
            let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Slab)?;
            let (x, y) = (t.x, t.y);
            let dx = [-1., 1.].into_iter().find(|d| (1..3).all(|k| { let i = w.floor.idx(x + d * k as f32, y); !w.sim.walk[i] && !w.floor.things.iter().any(|t| !t.gone && w.floor.idx(t.x, t.y) == i) }))?;
            Some((w, x, y, dx))
        }).expect("some floor has one");
        w.mobs.clear();
        let p = &mut w.player;
        (p.x, p.y) = (x + dx * 2., y);
        (p.px, p.py, p.face, p.lives) = (p.x, p.y, if dx < 0. { 0. } else { std::f32::consts::PI }, 9);
        w.sim.checkpoint.clear();
        w
    }
}

trait Mid { fn into_mid(self) -> (f32, f32); }
impl Mid for (i32, i32) { fn into_mid(self) -> (f32, f32) { (self.0 as f32 + 0.5, self.1 as f32 + 0.5) } }

// ------------------------------------------------------------ in a save
const KEPT: [ThingKind; 6] = [ThingKind::Gem, ThingKind::Drop, ThingKind::Charges, ThingKind::Key, ThingKind::Slip, ThingKind::Satchel];
const FALLS: [MobKind; 14] = { use MobKind::*; [Harrier, Bonehand, Rat, Toad, Cutpurse, Sentry, Wisp, Husk, Louse, Stoat, Golem, Clockwork, Slime, Gob] };
/// `you;x;y`, `mob;x;y;which;hp;clad;body` and `thing;x;y;which;n`, with commas between. Pieces are left out.
fn text(all: &[Fallen]) -> String {
    all.iter().filter_map(|f| { let at = format!("{:.2};{:.2}", f.x, f.y); Some(match &f.what {
        What::You => format!("you;{at}"),
        What::Mob { kind, hp, clad, body } => format!("mob;{at};{};{hp};{};{}", FALLS.iter().position(|k| k == kind)?, *clad as u8, if body.skin.is_empty() { "whole".into() } else { crate::scene::body_text(figure(*kind, *clad), body) }),
        What::Thing(k, n) => format!("thing;{at};{};{n}", KEPT.iter().position(|o| o == k)?),
        What::Piece(_) => return None,
    }) }).collect::<Vec<_>>().join(",")
}
/// The same as somebody else in the party writes it, for whom the first is whoever writes.
pub(crate) fn told_by(fell: &str, k: usize) -> String {
    use crate::bags::{LEFT, STRAP_BITS, WHOSE};
    fell.split(',').map(|one| {
        let mut p: Vec<&str> = one.split(';').collect();
        let Some(n) = (p[0] == "thing" && p.get(3).and_then(|i| KEPT.get(i.parse::<usize>().ok()?)) == Some(&ThingKind::Satchel)).then(|| p.get(4)?.parse::<i32>().ok()).flatten().filter(|n| *n >= LEFT) else { return one.to_string() };
        let four = crate::party::PARTY_MAX as i32;
        let n = ((n & (-1 << STRAP_BITS)) + LEFT + (n % LEFT / WHOSE + four - k as i32).rem_euclid(four) * WHOSE + n % WHOSE).to_string();
        p[4] = &n;
        p.join(";")
    }).collect::<Vec<_>>().join(",")
}
/// What fell while another seat's satchel was being sent ahead.
pub(crate) fn keep_bag_text(fell: &mut String, who: impl Fn(usize) -> bool) {
    if fell.is_empty() { return; }
    let mut going = false;
    *fell = fell.split(',').filter(|one| {
        let mut words = one.split(';');
        if words.next() != Some("thing") { return true; }
        let kind = words.nth(2).and_then(|k| KEPT.get(k.parse::<usize>().ok()?));
        let n = words.next().and_then(|n| n.parse().ok());
        match (kind, n) {
            (Some(kind), Some(n)) => crate::bags::keep_bag_item(*kind, n, &mut going, &who),
            _ => true,
        }
    }).collect::<Vec<_>>().join(",");
}
fn figure(kind: MobKind, clad: bool) -> gem_matter::Figure { if clad { gem_matter::Figure::Ironhand } else { crate::ether::figure(kind) } }
/// What does not make sense is passed over.
pub(crate) fn from_text(s: &str, depth: u32) -> Vec<Fallen> {
    s.split(',').filter_map(|one| {
        let p: Vec<&str> = one.split(';').collect();
        let n = |i: usize| p.get(i)?.parse::<f32>().ok().filter(|n| n.is_finite());
        let (x, y) = (n(1)?, n(2)?);
        Some(Fallen { depth, x, y, what: match p[0] {
            "you" => What::You,
            "mob" => {
                let (kind, clad) = (*FALLS.get(n(3)? as usize)?, n(5)? > 0.);
                let body = p.get(6).filter(|b| **b != "whole").and_then(|b| crate::scene::body_from(figure(kind, clad), b)).unwrap_or_default();
                What::Mob { kind, hp: (n(4)? as i32).max(1), clad, body: body.into() }
            }
            "thing" => What::Thing(*KEPT.get(n(3)? as usize)?, n(4)? as i32),
            _ => return None,
        } })
    }).take(SAVED).collect()
}
