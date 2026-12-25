//! A run as it stands, to the last bit, in one line of text:
//!
//! ```text
//! gem2 <shape> <checksum> <the world, packed> <the `gem1` line of the floor's start, and what of that is left>
//! ```
//!
//! Where places sleep (see `crate::stays`) it is `gem3`, and between the world and the last line stand those, one after another with a
//! comma between: `<the place>:<its shape>:<the place, packed>`. One that does not read is left out, and is found as its seed makes it.
//!
//! The shape is a number out of the names of everything in a world (see `pack`), the checksum one out of all the rest of the
//! line. A line with anything wrong with it is no save at all. One that is right, but written by a build whose world has another
//! shape, still gives the start of its floor, without the lives and the oil that have gone since: see `checkpoint_now`.

use crate::ether::Mind;
use crate::map::{Floor, Tile};
use crate::support::{Load, On};
use crate::pack::{In, Out, Pack, Shape};
use crate::places::{Lifted, PlaceId};
use crate::state::*;
use crate::tuning::{ether::*, wet::*, *};
use std::sync::OnceLock;

/// No world is as large as this unpacked, in bytes.
const MOST: usize = 24 << 20;
/// How hard it is squeezed, 1 to 10. At 3 it is a quarter smaller on an ordinary floor, but on the fullest one takes three times
/// as long, and that would be seen. See `tests/save.rs`.
const SQUEEZE: u8 = 1;
/// The same of a place that sleeps: it is written once, when somebody has just gone, and there it is worth a seventh of the letters.
const SQUEEZE_ASLEEP: u8 = 6;
/// Nothing is as high up as this, or as quick.
const HIGH: f32 = 1e4;
/// How far past the rim of the floor what somebody has on their mind, or cries about, may lie.
const FLOWN: f32 = 24.;

/// What is not a type, but has a number in a save that means something only as long as these stand as they do.
fn shape() -> u64 { static SHAPE: OnceLock<u64> = OnceLock::new(); *SHAPE.get_or_init(shape_of::<World>) }
/// The same of a place that sleeps.
fn shape_asleep() -> u64 { static SHAPE: OnceLock<u64> = OnceLock::new(); *SHAPE.get_or_init(shape_of::<Lifted>) }
fn shape_of<T: Pack>() -> u64 { fnv(format!("{:x} {CELLS} {HEAPS} {:?} {:?}", Shape::of::<T>(), gem_matter::bank::MEETINGS, crate::appetite::APPETITES).bytes()) }
fn fnv(all: impl Iterator<Item = u8>) -> u64 { all.fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) }

/// The first of the letters a save is written in: the 32,768 from here on, 15 bits each. A browser gives a page room for so many
/// letters, whatever they are, and there are no gaps, no spaces and no halves of letters among these.
const LETTER: u32 = 0x3400;
/// The first letter says how many bits of the last one are nothing.
fn letters(b: &[u8]) -> String {
    let mut o = String::with_capacity((b.len() * 8 / 15 + 2) * 3);
    let mut put = |n: u32| o.push(char::from_u32(LETTER + n).expect("it is a letter"));
    put((15 - b.len() as u32 % 15 * 8 % 15) % 15);
    let (mut left, mut n) = (0u32, 0);
    for b in b {
        (left, n) = (left << 8 | *b as u32, n + 8);
        if n >= 15 { n -= 15; put(left >> n); left &= (1 << n) - 1; }
    }
    if n > 0 { put(left << (15 - n)); }
    o
}
fn bytes(s: &str) -> Option<Vec<u8>> {
    let mut all = s.chars().map(|c| (c as u32).checked_sub(LETTER).filter(|n| *n < 1 << 15));
    let none = all.next()??;
    if none > 14 { return None; }
    let mut o = Vec::with_capacity(s.len() / 3 * 15 / 8);
    let (mut left, mut n) = (0u32, 0);
    for c in all {
        (left, n) = (left << 15 | c?, n + 15);
        while n >= 8 { n -= 8; o.push((left >> n) as u8); left &= (1 << n) - 1; }
    }
    // Eight bits and more of nothing have been taken for one that is there.
    if none >= 8 { (left, n) = (left | (o.pop()? as u32) << n, n + 8); }
    (none == n && left == 0).then_some(o)
}

/// The line of `save_sane` that said no last, for `save_why_not`.
static NO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[track_caller]
fn yes(b: bool) -> Option<()> { if !b { NO.store(std::panic::Location::caller().line(), std::sync::atomic::Ordering::Relaxed); } b.then_some(()) }

impl World {
    /// Why a world does not read back, for whoever has made one that does not: the field the reading stopped at, or the line
    /// below that would not have it.
    pub fn save_why_not(&self) -> String {
        let mut o = Out(vec![], Some(vec![]));
        self.put(&mut o);
        let mut i = In::new(&o.0);
        let w = World::get(&mut i).map(|mut w| { w.floor.count_things(); w });
        let at = o.0.len() - i.left.len();
        let Some(mut w) = w else { return format!("it reads as far as {} (byte {at} of {})", o.1.iter().flatten().take_while(|m| m.0 <= at).last().map_or("nothing", |m| m.1), o.0.len()) };
        if w.save_sane().is_none() { return format!("whole.rs:{} says no", NO.load(std::sync::atomic::Ordering::Relaxed)); }
        if w.save_again().is_none() { return "what it leaves out cannot be made again: pools, growth or what runs".into(); }
        format!("audit says {:?}", w.audit())
    }
    /// How many things are struck and have still to go over.
    pub fn save_felled(&self) -> usize { self.sim.felled.len() }
    /// How far up or down the player was looking last.
    pub fn save_look(&self) -> f32 { self.sim.pitch }
    /// How many bytes each field of the world takes, the largest first.
    pub fn save_sizes(&self) -> Vec<(&'static str, usize)> {
        let mut o = Out(vec![], Some(vec![]));
        self.put(&mut o);
        let of: Vec<_> = o.1.unwrap_or_default().into_iter().filter(|m| m.1.starts_with("World.") || m.1.starts_with("Hidden.")).collect();
        let mut all: Vec<_> = of.iter().zip(of.iter().skip(1).map(|m| m.0).chain([o.0.len()])).map(|(m, to)| (m.1, to - m.0)).collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.1));
        all
    }
    /// The run as it stands, for `resume`. `Game` asks `tuning::save::EXACT` whether it is this that is written. Empty where there is none to go back to: once it is over or the last life
    /// is gone, and in the lab.
    pub fn save_exact(&self) -> String { if self.checkpoint_now().is_empty() { String::new() } else { World::seal(&self.save_pack(), &self.save_asleep(), &self.checkpoint_now()) } }
    /// The line, out of a packed world and the start of its floor.
    pub fn save_seal(packed: &[u8], start: &str) -> String { World::seal(packed, "", start) }
    fn seal(packed: &[u8], asleep: &str, start: &str) -> String {
        let (shape, all) = (format!("{:016x}", shape()), letters(&miniz_oxide::deflate::compress_to_vec(packed, SQUEEZE)));
        let sum = fnv(shape.bytes().chain(all.bytes()).chain(asleep.bytes()).chain(start.bytes()));
        if asleep.is_empty() { format!("gem2 {shape} {sum:016x} {all} {start}") } else { format!("gem3 {shape} {sum:016x} {all} {asleep} {start}") }
    }
    /// The places that sleep, each by itself. What was once written is written again as it is, for nothing in them moves.
    fn save_asleep(&self) -> String {
        self.asleep.0.iter().map(|l| &**l.text.get_or_init(|| {
            let mut o = Out(Vec::with_capacity(1 << 20), None);
            l.put(&mut o);
            format!("{}:{:016x}:{}", l.floor.place.0, shape_asleep(), letters(&miniz_oxide::deflate::compress_to_vec(&o.0, SQUEEZE_ASLEEP)))
        })).collect::<Vec<_>>().join(",")
    }
    /// One of them back, if it is one that this world can have. It is looked at as the world itself is, with somebody standing in it.
    fn place_reads(&self, text: &str) -> Option<Lifted> {
        let mut words = text.splitn(3, ':');
        let (id, of, all) = (PlaceId(words.next()?.parse().ok()?), words.next()?, words.next()?);
        if of != format!("{:016x}", shape_asleep()) { return None; }
        let packed = miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes(all)?, MOST).ok()?;
        let mut i = In::new(&packed);
        let mut l = Lifted::get(&mut i).filter(|_| i.left.is_empty() && !i.other)?;
        l.floor.count_things();
        if PlaceId::of(l.depth, self.cycle) != id || id == self.floor.place || self.asleep.places().any(|p| p == id) { return None; }
        let mut w = self.clone();
        w.place_lays(l);
        (w.fate, w.phase) = (Default::default(), Phase::Play);
        let (x, y) = w.floor.start;
        if !(x >= 0. && y >= 0. && x < w.floor.w as f32 && y < w.floor.h as f32) { return None; }
        (w.player.x, w.player.y, w.player.px, w.player.py, w.player.room) = (x, y, x, y, -2);
        w.save_sane()?;
        w.save_again()?;
        w.audit().ok()?;
        Some(w.place_lifts())
    }
    /// Every bit of the world that matters, unsqueezed. Also of the lab's.
    pub fn save_pack(&self) -> Vec<u8> { let mut o = Out(Vec::with_capacity(1 << 20), None); self.put(&mut o); o.0 }
    /// Where two worlds are not the same: the field of the world, and the last field begun before the first byte that differs.
    pub fn save_differs(&self, other: &World) -> Option<String> {
        let [a, b] = [self, other].map(|w| { let mut o = Out(vec![], Some(vec![])); w.put(&mut o); o });
        if a.0 == b.0 { return None; }
        let at = a.0.iter().zip(&b.0).position(|(a, b)| a != b).unwrap_or(a.0.len().min(b.0.len()));
        let marks: Vec<&str> = a.1.iter().flatten().take_while(|m| m.0 <= at).map(|m| m.1).collect();
        Some(format!("{} ... {} (byte {at} of {} and {})", marks.iter().rfind(|m| m.starts_with("World")).unwrap_or(&""), marks.last().unwrap_or(&""), a.0.len(), b.0.len()))
    }
    pub(crate) fn save_read(text: &str, above: Option<(crate::home::Home, crate::house::Shown)>) -> Option<World> {
        let sleeps = text.starts_with("gem3 ");
        let mut words = text.trim_end().splitn(5 + sleeps as usize, ' ').skip(1);
        let (of, sum, all, asleep, start) = (words.next()?, words.next()?, words.next()?, if sleeps { words.next()? } else { "" }, words.next()?);
        if sum != format!("{:016x}", fnv(of.bytes().chain(all.bytes()).chain(asleep.bytes()).chain(start.bytes()))) { return None; }
        let mut w = World::save_opens(of, all, start, above)?;
        if w.ways.stays { for l in asleep.split(',').filter(|l| !l.is_empty()) { if let Some(l) = w.place_reads(l) { w.asleep.0.push(l.into()); } } }
        Some(w)
    }
    fn save_opens(of: &str, all: &str, start: &str, above: Option<(crate::home::Home, crate::house::Shown)>) -> Option<World> {
        if of != format!("{:016x}", shape()) { return World::resume_floor(start, above); }
        let packed = miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes(all)?, MOST).ok()?;
        let (w, other) = World::save_unpack(&packed);
        // The world has the shape of ours, but somebody's figure is drawn otherwise since.
        if other { return World::resume_floor(start, above); }
        let mut w = w.filter(|w| !start.is_empty() && w.checkpoint_now() == start)?;
        if let Some(a) = above { (w.home, w.shown) = a; }
        Some(w)
    }
    /// The world out of `save_pack`, and whether it holds a body of a blueprint that this build does not have.
    pub fn save_unpack(packed: &[u8]) -> (Option<World>, bool) {
        let mut i = In::new(packed);
        let w = World::get(&mut i).map(|mut w| { w.floor.count_things(); w });
        let (done, other) = (i.left.is_empty(), i.other);
        (w.filter(|_| done && !other).and_then(|mut w| { w.save_sane()?; w.save_again()?; w.audit().ok()?; Some(w) }), other)
    }
    /// Whether everything in it that is a number of something is one of something there is. A save says what it likes.
    ///
    /// `pack!` asks for every new field, but it cannot know what a number means: a room, a thing, a door, a tile or a place that a
    /// new field names is looked at here, by hand, or a forged save falls over on it. And what is legal has to pass: a run whose
    /// save is refused is gone. `tests/save.rs` takes one up from every second of many runs to see to that.
    fn save_sane(&self) -> Option<()> {
        let (f, s, p) = (&self.floor, &self.sim, &self.player);
        let Floor { w, h, .. } = *f;
        yes((3..=512).contains(&w) && (3..=512).contains(&h))?;
        let n = (w * h) as usize;
        // A cave has soil and no sky, and so nothing over its roof.
        yes([0, n].contains(&f.soil.len()) && (f.over.len() == f.soil.len() || f.over.is_empty() && !f.is_land()))?;
        yes([f.tiles.len(), f.flags.len(), f.room_at.len(), f.door_at.len(), f.ceil.len(), f.ground.len(), s.walk.len(), s.thru.len(), s.shun.len(), s.deaf.len()].iter().all(|l| *l == n))?;
        // Nobody looks where he goes on the outermost ring: it is wall.
        yes((0..n).filter(|i| { let (x, y) = (*i as i32 % w, *i as i32 / w); x == 0 || y == 0 || x == w - 1 || y == h - 1 }).all(|i| !f.tiles[i].open() && s.walk[i] && s.thru[i] && s.shun[i]))?;
        let on = |x: f32, y: f32| x >= 0. && y >= 0. && x < w as f32 && y < h as f32;
        let tile = |x: i32, y: i32| (0..w).contains(&x) && (0..h).contains(&y);
        let (rooms, things) = (f.rooms.len(), f.things.len());
        yes(p.arms_sane(n, things) && p.craft.sane())?;
        let room = |r: i32| (-2..rooms as i32).contains(&r);
        yes(rooms > 0 && rooms < 1000 && f.doors.len() < 1000 && things < 20_000 && self.mobs.len() < 2000)?;
        yes(f.room_at.iter().all(|r| (-2..rooms as i32).contains(&(*r as i32))) && f.door_at.iter().all(|d| (-1..f.doors.len() as i32).contains(&(*d as i32))))?;
        yes(f.rooms.iter().enumerate().all(|(i, r)| r.id == i && r.w > 0 && r.h > 0 && r.w <= w && r.h <= h && tile(r.x, r.y) && tile(r.x + r.w - 1, r.y + r.h - 1) && tile(r.cx, r.cy) | (r.cx.abs() < 1000 && r.cy.abs() < 1000) && r.links.iter().all(|l| *l < rooms)))?;
        yes(f.doors.iter().all(|d| d.room < rooms && d.other < rooms && (1..=512).contains(&d.wide) && d.tiles().into_iter().all(|(x, y)| x > 0 && y > 0 && x < w - 1 && y < h - 1)))?;
        yes(f.things.iter().all(|t| on(t.x, t.y) && room(t.room as i32)))?;
        yes(f.spawns.iter().all(|s| on(s.x, s.y) && s.room < rooms) && f.opened.iter().all(|i| *i < n))?;
        yes(on(f.start.0, f.start.1) && on(f.exit.0, f.exit.1) && f.exit_room < rooms)?;
        yes(f.made.iter().all(|m| m.room < rooms && m.smith.is_none_or(|t| t < things) && m.lies.iter().all(|l| on(l.x, l.y) && l.from.is_none_or(|t| t < things))))?;
        yes(f.nature.cells.is_empty() || f.nature.w > 0 && f.nature.h > 0 && f.nature.cells.len() as i64 == f.nature.w as i64 * f.nature.h as i64)?;

        yes([0, n].contains(&f.plan.tiles.len()) && self.hems.sane(n, on))?;

        yes((0..=FLOORS + 1).contains(&self.depth) && self.ways.sane() && self.depth == f.depth && s.rng.is_some() && self.cycle <= 9999)?;
        yes(on(p.x, p.y) && on(p.px, p.py) && f.tile(p.x, p.y).open() && room(p.room) && p.vx.abs().max(p.vy.abs()) < HIGH)?;
        yes((1..100).contains(&p.lives) && (1..100).contains(&p.max_lives) && p.slots <= 16 && p.items.len() <= p.slots && p.weapons.contains(&p.weapon) && self.audit_piece().is_ok() && (0..=CHARGES_MAX).contains(&p.charges))?;
        yes({ let mut q = Player { items: p.items.clone(), gaps: p.gaps, slots: p.slots, ..Default::default() }; q.tidy_gaps(); q.gaps == p.gaps && q.places() <= q.slots })?;
        yes(self.mobs.iter().map(|m| (m.z, m.pz, m.vz)).chain([(p.z, p.pz, p.vz)]).all(|z| z.0.abs().max(z.1.abs()).max(z.2.abs()) < HIGH) && [0, n].contains(&f.treads.len()) && s.drips.sane(n))?;
        yes(f.decks.iter().all(|d| (d.tile as usize) < n && d.raft as usize <= f.rafts.len()) && [0, n].contains(&f.deck_at.len()) && f.deck_at.iter().all(|d| *d as usize <= f.decks.len()) && (f.decks.is_empty() || f.deck_at.len() == n))?;
        yes(self.stars.sane(on) && f.heaps.sane(n) && f.crumbs.sane(n) && self.gathered.sane(on))?;
        yes(self.flies.sane(on) && f.walls.sane(w, h) && self.haven.leak.is_none_or(|l| on(l.0, l.1)))?;
        yes(self.snow.sane(w * CELLS, h * CELLS, things) && self.litter.sane(w * CELLS, h * CELLS) && self.leaves.sane(things) && self.slab.thing.is_none_or(|t| t < things) && (-1..rooms as i32).contains(&self.haven.room) && p.gear.irons.sane(things))?;
        yes({ let l = &self.landing; !l.on || l.room < rooms && l.above < f.doors.len() && l.below < f.doors.len() && l.sane(on) })?;
        yes([p.owed, p.gems, p.keys, p.kits, self.toll, self.stats.taken, self.stats.spent].iter().all(|n| n.abs() < 1_000_000))?;
        let items = crate::data::Item::ALL.len();
        yes([self.lore.unknown.len(), self.lore.tint.len(), self.lore.charge.len()] == [items; 3] && s.heat_band < HEAT_BANDS.len())?;

        yes(self.grains.len() <= GRAINS_MAX && s.sink < GRAINS_MAX && s.pieces.len() <= crate::tuning::ether::PIECES)?;
        yes(self.grains.iter().chain(self.mobs.iter().flat_map(|m| &m.maw)).all(|g| on(g.x, g.y) && g.h.abs() < HIGH && g.vx.abs().max(g.vy.abs()).max(g.vh.abs()) < HIGH))?;
        // Bats go through walls, and out over the edge, for as long as they are seen; and are kept there when they are gone.
        let near = |x: f32, y: f32| x > -FLOWN && y > -FLOWN && x < w as f32 + FLOWN && y < h as f32 + FLOWN;
        yes(self.mobs.iter().all(|m| near(m.x, m.y) && near(m.px, m.py) && on(m.tx, m.ty)))?;
        yes(self.mobs.iter().all(|m| room(m.room) && m.id < s.next_id && (m.gone || m.mode == Mode::Dead || m.maw.len() < GRAINS_MAX)))?;
        yes(self.mobs.iter().all(|m| m.wits.wants.is_none_or(|t| t < things) && m.wits.want.is_none_or(|a| a.row < crate::appetite::APPETITES.len() && on(a.x, a.y))))?;
        yes(self.mobs.iter().all(|m| m.wits.water.into_iter().chain(m.wits.balm).chain(m.wits.heard).chain(m.wits.turn.fire).chain(m.wits.turn.root).all(|p| on(p.0, p.1))))?;
        yes(self.mobs.iter().all(|m| m.soul.home.into_iter().chain(m.soul.mark.map(|k| (k.x, k.y))).all(|p| near(p.0, p.1))))?;
        yes(self.mobs.iter().all(|m| m.wits.gropes.sane(near)) && s.bursts.iter().all(|b| on(b.0, b.1)))?;
        yes(self.mobs.iter().map(|m| m.body.ill).chain([p.ill]).all(|n| (0. ..=crate::tuning::poison::MOST).contains(&n)) && (0. ..=crate::tuning::poison::HEART).contains(&p.mends))?;
        yes([0, rooms].contains(&self.life.climes.len()) && self.life.cries.iter().all(|c| near(c.x, c.y) && c.about.is_none_or(|a| near(a.0, a.1))))?;
        yes(self.mobs.iter().enumerate().all(|(i, m)| self.mobs[..i].iter().all(|o| o.id != m.id)))?;
        // What waits on a floor below lies where it fell, and that floor may be wider than this.
        let below = self.fallen.iter().filter_map(|f| if let crate::ground::What::Piece(l) = &f.what { Some((&**l, (0. ..512.).contains(&l.at.0) && (0. ..512.).contains(&l.at.1))) } else { None });
        yes(self.fallen.len() < 1000 && self.lost.len() < 1000 && self.lost.iter().map(|l| (l, on(l.at.0, l.at.1))).chain(below).all(|(l, on)| l.id < s.next_id && on && l.mark_sane() && l.parts.len() == gem_matter::plan(l.figure).parts && l.body.skin.len() == gem_matter::plan(l.figure).slots.len() && l.shard.as_ref().is_none_or(|s| s.sane(l))))?;
        yes(self.fires.iter().all(|f| tile(f.x, f.y)) && s.noises.iter().all(|n| on(n.x, n.y)) && s.glows.iter().all(|g| on(g.0, g.1)))?;
        yes(self.props.iter().all(|q| q.body.skin.len() == crate::props::stance(&f.things[q.thing]).map_or(0, |s| gem_matter::plan(s.0).slots.len())) && self.props.iter().enumerate().all(|(i, q)| self.props[..i].iter().all(|o| o.thing != q.thing)))?;
        let b = &self.building;
        yes(b.marked.len() <= crate::tuning::building::MARKED_MAX && b.marked.iter().all(|m| tile(m.x, m.y) && m.chips.len() <= crate::tuning::building::CHIPS_MAX && m.chips.iter().all(|c| c.side < 4)))?;
        yes(b.weak.iter().all(|k| k.x > 0 && k.y > 0 && k.x < w - 1 && k.y < h - 1 && room(k.room as i32)) && b.falls.iter().all(|k| on(k.x, k.y) && if matches!(k.load, Load::Bay(_)) { k.thing == usize::MAX } else { k.thing < things }) && b.leaves.iter().all(|l| !l.body.skin.is_empty()))?;
        yes(b.sane() && b.rests.iter().map(|r| r.load).chain(b.falls.iter().map(|k| k.load)).all(|l| match l { Load::Roof => true, Load::Hangs(t) => t < things, Load::Boards(t) | Load::Bay(t) => t < n }) && b.rests.iter().all(|r| match r.on { On::Thing(t) => t < things, On::Wall(t, _) => t < n }))?;
        // A span has its own number where a roof has its room.
        yes(b.frames.iter().all(|k| room(k.room as i32)) && b.frames.iter().chain(&b.spans).all(|k| k.sane(n, things)) && b.beams.iter().all(|k| k.sane(n, rooms)) && b.fallen.iter().chain(&b.held).all(|t| *t < n))?;
        let (cell, hid) = (|c: &(i32, i32)| c.0 > 0 && c.1 > 0 && c.0 < w - 1 && c.1 < h - 1, &self.secrets);
        yes(hid.hollows.iter().all(|h| cell(&h.seam) && h.out.0.abs() + h.out.1.abs() == 1 && h.room < rooms && !h.cells.is_empty() && h.cells.iter().all(cell)))?;
        yes(hid.stowed.iter().all(|s| s.thing < things) && hid.seams.iter().all(|s| s.thing < things) && hid.frozen.iter().all(|z| on(z.at.0, z.at.1) && z.room < rooms))?;
        yes(hid.scenes.iter().all(|s| s.room < rooms && on(s.at.0, s.at.1) && on(s.from.0, s.from.1) && s.char.iter().all(cell)))?;
        yes(self.stores.iter().all(|t| t.gate < things) && self.tread.prints.iter().all(|t| on(t.x, t.y)))?;
        yes(self.roots.sane(on))?;
        yes((self.traces.w, self.traces.h) == (w * CELLS, h * CELLS))?;
        yes(self.streams.sane(w, h) && f.springs.iter().all(|s| s.x > 0 && s.y > 0 && s.x < w - 1 && s.y < h - 1 && (1..=16).contains(&s.wide)))?;
        let doors = f.doors.len();
        yes(self.hoard.iter().all(|c| c.thing < things && f.things[c.thing].kind == crate::map::ThingKind::Coffer) && s.sprung.iter().all(|t| *t < things) && s.darts.iter().all(|d| d.sane(f.w as f32, f.h as f32)) && self.fate.sane(doors))?;
        yes(self.wonder.as_ref().is_none_or(|m| m.room < rooms && on(m.at.0, m.at.1) && m.lights.iter().all(|l| on(l.0, l.1))))?;
        yes(self.codex.sane() && s.rounds.len() <= crate::folk::PEOPLE.len() && s.rounds.iter().all(|r| r.0.0 < n || r.0.0 == usize::MAX))?;
        yes(self.odds.here.as_ref().is_none_or(|h| on(h.at.0, h.at.1) && h.rooms.iter().all(|r| *r < rooms)))?;
        yes([0, n].contains(&self.green.tufts.len()) && self.sky.sane(n, n * (CELLS * CELLS) as usize) && self.clouds.sane())?;
        yes(s.rife.sane(rooms, doors) && s.felled.iter().all(|p| p.0 < things && on(p.1.0, p.1.1)) && s.gaps.iter().all(|k| cell(&(k.x, k.y)) && room(k.room as i32)) && s.iced.iter().all(|d| d.0 < doors))?;
        yes(self.lying.iter().all(|l| l.sane(things)) && self.lost.iter().filter_map(|l| l.goods()).all(|t| t < things) && self.fallen.iter().all(|f| !matches!(&f.what, crate::ground::What::Piece(l) if l.goods().is_some())))?;

        yes(s.door_shut_at.len() == f.doors.len() && s.wards.iter().all(|r| r.0 < rooms) && s.plate_under.is_none_or(|t| t < things) && s.caps.iter().all(|t| *t < things))?;
        yes(self.arena.as_ref().is_none_or(|a| room(a.room) && on(a.x, a.y) && a.arms < 100))?;
        yes(self.memory.as_ref().is_none_or(|m| m.room >= 0 && room(m.room) && m.expect < m.order.len() && m.order.len() < 100))?;
        yes(self.boss.as_ref().is_none_or(|b| on(b.x, b.y) && b.beat >= 0 && b.crown.sane(on)))?;
        yes(f.tiles[f.idx(p.x, p.y)] != Tile::Wall)
    }
    /// What a save leaves out, out of what is in it.
    fn save_again(&mut self) -> Option<()> {
        self.floor.place = crate::places::PlaceId::of(self.depth, self.cycle);
        self.pools.lie_again(&self.floor)?;
        self.growth.lie_again(&self.floor)?;
        crate::past::takes_over(self, [0; 13]);
        self.smoke.lie_again(self.floor.tiles.len(), self.floor.w as usize)?;
        self.stars.again();
        let (f, s) = (&self.floor, &mut self.sim);
        // Sound goes over edges.
        s.ear = crate::nav::Field::new(f);
        s.ear.feet = None;
        s.to_player.again(f, &s.walk, s.player_key.1 == s.rev);
        s.to_target.again(f, if s.target_key.2 { &s.thru } else { &s.shun }, s.target_key.1 == s.rev);
        s.to_lure.again(f, &s.walk, s.lure_key.1 == s.rev);
        s.to_nest.again(f, &s.walk, s.nest_rev == s.rev);
        s.to_errand.again(f, &s.walk, s.errand_key.1 == s.rev);
        for (key, way) in &mut s.rounds { way.again(f, &s.walk, key.0 != usize::MAX && key.1 == s.rev); }
        let mut heaps = vec![0u16; self.floor.tiles.len() * HEAPS * HEAPS];
        for g in self.grains.iter().filter(|g| g.mind == Mind::Lie) { heaps[self.heap_at(g.x, g.y)] += 1; }
        self.sim.heaps = heaps;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_are_the_bytes_they_were_made_of() {
        for n in 0..70usize {
            for fill in [0u8, 255, 0x5a] {
                let b: Vec<u8> = (0..n).map(|k| fill ^ (k as u8).wrapping_mul(if fill == 0x5a { 37 } else { 0 })).collect();
                let t = letters(&b);
                assert_eq!(bytes(&t).as_deref(), Some(&b[..]), "{n} bytes");
                assert_eq!(t.chars().count(), 1 + (n * 8).div_ceil(15));
                assert!(t.chars().all(|c| c.len_utf16() == 1 && !c.is_whitespace()));
            }
        }
        for bad in ["", "A", "\u{3407}", "\u{340f}\u{3400}", "\u{3400}\u{3400}", "\u{3407}\u{3401}"] { assert_eq!(bytes(bad), None, "{bad:?}"); }
    }
}
