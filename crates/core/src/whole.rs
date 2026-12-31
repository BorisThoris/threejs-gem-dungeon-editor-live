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

use gem_matter::same::Alike;
use crate::ether::Mind;
use crate::map::{Floor, Tile};
use crate::support::{Load, On};
use crate::pack::{In, Out, Pack, Shape};
use crate::places::{Lifted, PlaceId};
use crate::state::*;
use crate::tuning::{ether::*, wet::*, *};
use crate::writing::{Writing, bytes, sum};
use std::sync::OnceLock;

/// No world is as large as this unpacked, in bytes.
pub(crate) const MOST: usize = 24 << 20;
/// Nothing is as high up as this, or as quick.
pub(crate) const HIGH: f32 = 1e4;
/// How far past the rim of the floor what somebody has on their mind, or cries about, may lie.
const FLOWN: f32 = 24.;

/// What is not a type, but has a number in a save that means something only as long as these stand as they do.
pub(crate) fn shape() -> u64 { static SHAPE: OnceLock<u64> = OnceLock::new(); *SHAPE.get_or_init(shape_of::<World>) }
/// The same of a place that sleeps.
pub(crate) fn shape_asleep() -> u64 { static SHAPE: OnceLock<u64> = OnceLock::new(); *SHAPE.get_or_init(shape_of::<Lifted>) }
fn shape_of<T: Pack>() -> u64 { shape_now(Shape::of::<T>()) }
fn shape_now(shape: u64) -> u64 { sum(&[&format!("{shape:x} {CELLS} {HEAPS} {:?}", crate::appetite::APPETITES)]) }
// These models were appended. The previous encodings have the same slots for every figure they could carry.
fn earlier_figure_shapes<T: Pack>() -> [u64; 5] {
    [gem_matter::Figure::RoofTile, gem_matter::Figure::CartBraced, gem_matter::Figure::RepairBoards, gem_matter::Figure::TimberSaw, gem_matter::Figure::ShelterScreen]
        .map(|last| shape_sum(Shape::version_with_figures::<T>(false, false, false, last as usize + 1)))
}
fn previous_figure_world_shapes() -> &'static [u64; 5] {
    static SHAPES: OnceLock<[u64; 5]> = OnceLock::new();
    SHAPES.get_or_init(earlier_figure_shapes::<World>)
}
fn previous_figure_place_shapes() -> &'static [u64; 5] {
    static SHAPES: OnceLock<[u64; 5]> = OnceLock::new();
    SHAPES.get_or_init(earlier_figure_shapes::<Lifted>)
}
fn figure_shape_matches(text: &str, old: &[u64]) -> bool {
    old.iter().any(|&v| text == format!("{v:016x}"))
}
// Every shape from before a pair had its own number. Those saves have places in the table in them, so they are read only while the rows
// they knew are still the first, as they were.
fn shape_sum(shape: u64) -> u64 {
    let knew: Vec<_> = gem_matter::bank::MEETINGS.into_iter().take(gem_matter::bank::PLACED).collect();
    sum(&[&format!("{shape:x} {CELLS} {HEAPS} {knew:?} {:?}", crate::appetite::APPETITES)])
}
fn before_item_use() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(|| shape_sum(Shape::version::<World>(true, true, true)))
}

fn before_traversal() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(|| shape_sum(Shape::version::<World>(false, true, true)))
}

fn before_ranged_arms<T: Pack>() -> u64 { shape_sum(Shape::version::<T>(false, false, true)) }
fn world_before_ranged_arms() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_ranged_arms::<World>)
}
fn place_before_ranged_arms() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_ranged_arms::<Lifted>)
}

fn before_linked_shafts<T: Pack>() -> u64 { shape_sum(Shape::version::<T>(false, false, false)) }
fn unlinked_world_shape() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_linked_shafts::<World>)
}
fn unlinked_place_shape() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_linked_shafts::<Lifted>)
}

fn before_mob_drive<T: Pack>() -> u64 { shape_sum(Shape::undriven::<T>()) }
fn world_before_mob_drive() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_mob_drive::<World>)
}
fn place_before_mob_drive() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_mob_drive::<Lifted>)
}

fn before_pairs<T: Pack>() -> u64 { shape_sum(Shape::placed::<T>()) }
fn world_before_pairs() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_pairs::<World>)
}
fn place_before_pairs() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_pairs::<Lifted>)
}

fn before_wrought<T: Pack>() -> u64 { shape_now(Shape::unwrought::<T>()) }
fn world_before_wrought() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_wrought::<World>)
}
fn place_before_wrought() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_wrought::<Lifted>)
}
fn before_mob_rejoin<T: Pack>() -> u64 { shape_now(Shape::unjoined::<T>()) }
fn world_before_mob_rejoin() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_mob_rejoin::<World>)
}
fn place_before_mob_rejoin() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_mob_rejoin::<Lifted>)
}

fn before_dust<T: Pack>() -> u64 { shape_now(Shape::dustless::<T>()) }
fn world_before_dust() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_dust::<World>)
}
fn place_before_dust() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_dust::<Lifted>)
}
// Nobody holds a staff in a place that sleeps, so its shape is the same.
fn world_before_gathers() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(|| shape_now(Shape::ungathered::<World>()))
}
fn before_gifts<T: Pack>() -> u64 { shape_now(Shape::ungifted::<T>()) }
fn world_before_gifts() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_gifts::<World>)
}
fn place_before_gifts() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_gifts::<Lifted>)
}
fn before_clump<T: Pack>() -> u64 { shape_now(Shape::unclumped::<T>()) }
fn world_before_clump() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_clump::<World>)
}
fn place_before_clump() -> u64 {
    static SHAPE: OnceLock<u64> = OnceLock::new();
    *SHAPE.get_or_init(before_clump::<Lifted>)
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
    pub fn save_exact(&self) -> String { self.save_begins().map_or(String::new(), Writing::ends) }
    /// The line, out of a packed world and the start of its floor.
    pub fn save_seal(packed: &[u8], start: &str) -> String { Writing::new(packed.to_vec(), vec![], start.into()).ends() }
    /// One of them back, if it is one that this world can have. It is looked at as the world itself is, with somebody standing in it.
    fn place_reads(&self, text: &str) -> Option<Lifted> {
        let mut words = text.splitn(3, ':');
        let (id, of, all) = (PlaceId(words.next()?.parse().ok()?), words.next()?, words.next()?);
        let legacy = of == format!("{:016x}", place_before_ranged_arms());
        let unlinked = legacy || of == format!("{:016x}", unlinked_place_shape()) || figure_shape_matches(of, previous_figure_place_shapes());
        let no_drive = unlinked || of == format!("{:016x}", place_before_mob_drive());
        let placed = no_drive || of == format!("{:016x}", place_before_pairs());
        let no_rejoin = placed || figure_shape_matches(of, &[place_before_wrought(), place_before_mob_rejoin()]);
        let dustless = no_rejoin || of == format!("{:016x}", place_before_dust());
        let no_clump = dustless || of == format!("{:016x}", place_before_clump());
        let no_gifts = no_clump || of == format!("{:016x}", place_before_gifts());
        if !no_gifts && of != format!("{:016x}", shape_asleep()) { return None; }
        let packed = miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes(all)?, MOST).ok()?;
        let mut i = In::new(&packed);
        i.before_ranged_arms = legacy;
        i.before_linked_shafts = unlinked;
        i.before_mob_drive = no_drive;
        i.before_pairs = placed;
        i.before_mob_rejoin = no_rejoin;
        i.before_dust = dustless;
        i.before_clump = no_clump;
        i.before_gifts = no_gifts;
        let mut l = Lifted::get(&mut i).filter(|_| i.left.is_empty() && !i.other)?;
        if placed { crate::scrawl::reads_places(&mut l.floor); }
        self.place_sane(l).filter(|l| l.floor.place == id)
    }
    /// It, if everything in it is something there is.
    pub(crate) fn place_sane(&self, mut l: Lifted) -> Option<Lifted> {
        let id = PlaceId::of(l.depth, self.cycle);
        l.floor.count_things();
        if id == self.floor.place || self.asleep.places().any(|p| p == id) { return None; }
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
        let at = a.0.iter().zip(&b.0).position(|(a, b)| a != b).unwrap_or(a.0.len().smaller(b.0.len()));
        let marks: Vec<&str> = a.1.iter().flatten().take_while(|m| m.0 <= at).map(|m| m.1).collect();
        Some(format!("{} ... {} (byte {at} of {} and {})", marks.iter().rfind(|m| m.starts_with("World")).unwrap_or(&""), marks.last().unwrap_or(&""), a.0.len(), b.0.len()))
    }
    pub(crate) fn save_read(text: &str, above: Option<(crate::home::Home, crate::house::Shown)>) -> Option<World> {
        let sleeps = text.starts_with("gem3 ");
        let mut words = text.trim_end().splitn(5 + sleeps as usize, ' ').skip(1);
        let (of, sum, all, asleep, start) = (words.next()?, words.next()?, words.next()?, if sleeps { words.next()? } else { "" }, words.next()?);
        if sum != format!("{:016x}", crate::writing::sum(&[of, all, asleep, start])) { return None; }
        let mut w = World::save_opens(of, all, start, above)?;
        let linked = !w.links().holes.is_empty();
        if w.keeps_place(0) || linked {
            for l in asleep.split(',').filter(|l| !l.is_empty()) {
                if let Some(l) = w.place_reads(l).filter(|l| linked || w.keeps_place(l.depth)) { w.asleep.0.push(l.into()); }
            }
        }
        w.links_wake();
        Some(w)
    }
    fn save_opens(of: &str, all: &str, start: &str, above: Option<(crate::home::Home, crate::house::Shown)>) -> Option<World> {
        let old = of == format!("{:016x}", before_item_use());
        let no_motion = old || of == format!("{:016x}", before_traversal());
        let legacy = no_motion || of == format!("{:016x}", world_before_ranged_arms());
        let unlinked = legacy || of == format!("{:016x}", unlinked_world_shape()) || figure_shape_matches(of, previous_figure_world_shapes());
        let no_drive = unlinked || of == format!("{:016x}", world_before_mob_drive());
        let placed = no_drive || of == format!("{:016x}", world_before_pairs());
        let no_rejoin = placed || figure_shape_matches(of, &[world_before_wrought(), world_before_mob_rejoin()]);
        let dustless = no_rejoin || of == format!("{:016x}", world_before_dust());
        let no_gathers = dustless || of == format!("{:016x}", world_before_gathers());
        let no_clump = no_gathers || of == format!("{:016x}", world_before_clump());
        let no_gifts = no_clump || of == format!("{:016x}", world_before_gifts());
        if !no_gifts && of != format!("{:016x}", shape()) { return World::resume_floor(start, above); }
        let packed = miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes(all)?, MOST).ok()?;
        let (w, other) = World::save_unpack_version(&packed, old, no_motion, legacy, unlinked, no_drive, placed, no_rejoin, dustless, no_gathers, no_clump, no_gifts);
        // The world has the shape of ours, but somebody's figure is drawn otherwise since.
        if other { return World::resume_floor(start, above); }
        let mut w = w?;
        let saved = crate::village_jobs::Jobs::read(w.checkpoint(), "jobs")?;
        w.jobs = if crate::save::get(start, "jobs_now").is_some() { crate::village_jobs::Jobs::read(start, "jobs_now")? } else { saved };
        if start.is_empty() || !w.jobs.live(saved) || w.jobs != Default::default() && !w.home.road
            || w.checkpoint_exact() != start { return None; }
        if let Some(a) = above {
            let packed = std::mem::take(&mut w.home.lockers);
            let (clocks, road, hoist) = (w.home.return_at, w.home.road, w.home.hoist);
            (w.home, w.shown) = a;
            w.home.return_at = clocks;
            w.set_road(road || w.home.road);
            w.mark_hoist(hoist.newer(w.home.hoist));
            if packed.written() { w.home.lockers = packed; }
        }
        w.stands_hoist();
        w.stands_worksite();
        Some(w)
    }
    /// The world out of `save_pack`, and whether it holds a body of a blueprint that this build does not have.
    pub fn save_unpack(packed: &[u8]) -> (Option<World>, bool) { Self::save_unpack_version(packed, false, false, false, false, false, false, false, false, false, false, false) }
    fn save_unpack_version(packed: &[u8], old: bool, no_motion: bool, legacy: bool, unlinked: bool, no_drive: bool, placed: bool, no_rejoin: bool, dustless: bool, no_gathers: bool, no_clump: bool, no_gifts: bool) -> (Option<World>, bool) {
        let mut i = In::new(packed);
        i.before_item_use = old;
        i.before_traversal = no_motion;
        i.before_ranged_arms = legacy;
        i.before_linked_shafts = unlinked;
        i.before_mob_drive = no_drive;
        i.before_pairs = placed;
        i.before_mob_rejoin = no_rejoin;
        i.before_dust = dustless;
        i.before_gathers = no_gathers;
        i.before_clump = no_clump;
        i.before_gifts = no_gifts;
        let w = World::get(&mut i).and_then(|mut w| {
            if legacy {
                let old = crate::data::Item::Bomb as usize + 1;
                if [w.lore.unknown.len(), w.lore.tint.len(), w.lore.charge.len()] != [old; 3] { return None; }
                let current = crate::data::lore_for(w.sim.lore_seed);
                w.lore.unknown.extend(current.unknown.into_iter().skip(old));
                w.lore.tint.extend(current.tint.into_iter().skip(old));
                w.lore.charge.extend(current.charge.into_iter().skip(old));
            }
            if placed { crate::scrawl::reads_places(&mut w.floor); }
            w.floor.count_things();
            w.player.holds_only_own();
            if let Some(clocks) = crate::save::get(w.checkpoint(), "courtyard").map(str::to_owned) { w.home.read_courtyard(&clocks, None); }
            if let Some(text) = crate::save::get(w.checkpoint(), "locker") { w.home.lockers = crate::locker::Lockers::read(text)?; }
            Some(w)
        });
        let (done, other) = (i.left.is_empty(), i.other);
        (w.filter(|_| done && !other).and_then(|mut w| { w.save_sane()?; w.save_again()?; w.audit().ok()?; Some(w) }), other)
    }
    /// Whether everything in it that is a number of something is one of something there is. A save says what it likes.
    ///
    /// `pack!` asks for every new field, but it cannot know what a number means: a room, a thing, a door, a tile or a place that a
    /// new field names is looked at here, by hand, or a forged save falls over on it. And what is legal has to pass: a run whose
    /// save is refused is gone. `tests/save.rs` takes one up from every second of many runs to see to that.
    pub(crate) fn save_sane(&self) -> Option<()> {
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
        yes((0. ..=crate::tuning::uniques::VOID_WAITS).contains(&p.starved) && self.odds.gift.deep <= crate::tuning::FLOORS)?;
        yes(p.arms_sane(n, things) && p.craft.sane() && p.wield_sane() && p.loadout_sane())?;
        yes(s.flying_shafts.iter().all(|shaft| {
            (shaft.seat as usize) < crate::party::PARTY_MAX && shaft.shot.sane()
                && on(shaft.shot.at.0, shaft.shot.at.1) && shaft.shot.at.2.abs() <= HIGH && shaft.before.len() <= HIGH
        }))?;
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
        yes(s.links.fits(crate::places::PlaceId::of(self.depth, self.cycle), f))?;
        yes(on(p.x, p.y) && on(p.px, p.py) && f.tile(p.x, p.y).open() && room(p.room) && p.vx.abs().larger(p.vy.abs()) < HIGH)?;
        yes((1..100).contains(&p.lives) && (1..100).contains(&p.max_lives) && p.slots <= 16 && p.items.len() <= p.slots && p.weapon_selection_sane() && self.audit_piece().is_ok() && (0..=CHARGES_MAX).contains(&p.charges))?;
        yes(p.motion.sane(things, on))?;
        yes(p.using.is_none_or(|u| u.sane() && (u.spent() || p.at(u.slot as usize) == Some(u.item))))?;
        yes({ let mut q = Player { items: p.items.clone(), gaps: p.gaps, slots: p.slots, ..Default::default() }; q.tidy_gaps(); q.gaps == p.gaps && q.places() <= q.slots })?;
        yes(self.mobs.iter().map(|m| (m.z, m.pz, m.vz)).chain([(p.z, p.pz, p.vz)]).all(|z| z.0.abs().larger(z.1.abs()).larger(z.2.abs()) < HIGH) && [0, n].contains(&f.treads.len()) && s.drips.sane(n))?;
        yes(f.decks.iter().all(|d| (d.tile as usize) < n && d.raft as usize <= f.rafts.len()) && [0, n].contains(&f.deck_at.len()) && f.deck_at.iter().all(|d| *d as usize <= f.decks.len()) && (f.decks.is_empty() || f.deck_at.len() == n))?;
        yes(self.stars.sane(on) && f.heaps.sane(n) && f.crumbs.sane(n) && f.beds.sane(w, h, f.things.len()) && self.gathered.sane(on))?;
        yes(self.flies.sane(on) && f.walls.sane(w, h) && f.walls.bore_pockets_fit(&f.ground) && self.haven.leak.is_none_or(|l| on(l.0, l.1)))?;
        yes(self.snow.sane(w * CELLS, h * CELLS, things) && self.lake.sane((w * h) as usize) && self.litter.sane(w * CELLS, h * CELLS) && self.leaves.sane(things) && self.slab.thing.is_none_or(|t| t < things) && (-1..rooms as i32).contains(&self.haven.room) && p.gear.irons.sane(things))?;
        yes({ let l = &self.landing; !l.on || l.room < rooms && l.above < f.doors.len() && l.below < f.doors.len() && l.sane(on) })?;
        yes([p.owed, p.gems, p.keys, p.kits, self.toll, self.stats.taken, self.stats.spent].iter().all(|n| n.abs() < 1_000_000))?;
        let items = crate::data::Item::ALL.len();
        yes([self.lore.unknown.len(), self.lore.tint.len(), self.lore.charge.len()] == [items; 3] && s.heat_band < HEAT_BANDS.len())?;

        yes(self.grains.len() <= GRAINS_MAX && s.sink < GRAINS_MAX && s.pieces.len() <= crate::tuning::ether::PIECES)?;
        yes(self.grains.iter().chain(self.mobs.iter().flat_map(|m| &m.maw)).all(|g| on(g.x, g.y) && g.h.abs() < HIGH && g.vx.abs().larger(g.vy.abs()).larger(g.vh.abs()) < HIGH))?;
        // Older saves can have bats beyond the rim, including ones already gone.
        let near = |x: f32, y: f32| x > -FLOWN && y > -FLOWN && x < w as f32 + FLOWN && y < h as f32 + FLOWN;
        yes(self.mobs.iter().all(|m| near(m.x, m.y) && near(m.px, m.py) && on(m.tx, m.ty) && [m.drive, m.flung, m.slips].iter().all(|v| v.0.abs().larger(v.1.abs()) < HIGH) && (0. ..HIGH).contains(&m.rejoin.touched) && m.rejoin.to.is_none_or(|p| on(p.0, p.1))))?;
        yes(self.mobs.iter().all(|m| room(m.room) && m.id < s.next_id && (m.gone || m.mode == Mode::Dead || m.maw.len() < GRAINS_MAX)))?;
        yes(self.mobs.iter().all(|m| m.wits.wants.is_none_or(|t| t < things) && m.wits.want.is_none_or(|a| a.row < crate::appetite::APPETITES.len() && on(a.x, a.y))))?;
        yes(self.mobs.iter().all(|m| m.wits.water.into_iter().chain(m.wits.balm).chain(m.wits.heard).chain(m.wits.turn.fire).chain(m.wits.turn.root).all(|p| on(p.0, p.1))))?;
        yes(self.mobs.iter().all(|m| m.h.abs() < HIGH && m.limp.as_ref().is_none_or(|l| l.sane(m.figure())) && m.clump.as_ref().is_none_or(|c| c.sane())))?;
        yes(self.mobs.iter().all(|m| m.soul.home.into_iter().chain(m.soul.mark.map(|k| (k.x, k.y))).all(|p| near(p.0, p.1))))?;
        yes(self.mobs.iter().all(|m| m.wits.gropes.sane(near)) && s.bursts.iter().all(|b| on(b.0, b.1)))?;
        yes(self.mobs.iter().map(|m| m.body.ill).chain([p.ill]).all(|n| (0. ..=crate::tuning::poison::MOST).contains(&n)) && (0. ..=crate::tuning::poison::HEART).contains(&p.mends))?;
        yes([0, rooms].contains(&self.life.climes.len()) && self.life.cries.iter().all(|c| near(c.x, c.y) && c.about.is_none_or(|a| near(a.0, a.1))))?;
        yes(self.mobs.iter().enumerate().all(|(i, m)| self.mobs[..i].iter().all(|o| o.id != m.id)))?;
        // What waits on a floor below lies where it fell, and that floor may be wider than this.
        let below = self.fallen.iter().filter_map(|f| if let crate::ground::What::Piece(l) = &f.what { Some((&**l, (0. ..512.).contains(&l.at.0) && (0. ..512.).contains(&l.at.1))) } else { None });
        yes(self.fallen.len() < 1000 && self.lost.len() < 1000 && self.lost.iter().map(|l| (l, on(l.at.0, l.at.1))).chain(below).all(|(l, on)| l.id < s.next_id && on && l.mark_sane() && l.parts.len() == gem_matter::plan(l.figure).parts && l.body.skin.len() == gem_matter::plan(l.figure).slots.len() && l.shard.as_ref().is_none_or(|s| s.sane(l)) && l.limp.as_ref().is_none_or(|b| b.sane(l.figure))))?;
        yes(self.fires.iter().all(|f| tile(f.x, f.y)) && s.noises.iter().all(|n| on(n.x, n.y)) && s.glows.iter().all(|g| on(g.0, g.1)))?;
        yes(self.props.iter().all(|q| q.body.skin.len() == crate::props::stance(&f.things[q.thing]).map_or(0, |s| gem_matter::plan(s.0).slots.len())) && self.props.iter().enumerate().all(|(i, q)| self.props[..i].iter().all(|o| o.thing != q.thing)))?;
        let b = &self.building;
        yes(b.marked.len() <= crate::tuning::building::MARKED_MAX && b.marked.iter().all(|m| tile(m.x, m.y) && m.chips.len() <= crate::tuning::building::CHIPS_MAX && m.chips.iter().all(|c| c.side < 4 && c.h.abs() < HIGH && (0. ..=1.).contains(&c.r))))?;
        yes(b.weak.iter().all(|k| k.x > 0 && k.y > 0 && k.x < w - 1 && k.y < h - 1 && room(k.room as i32)) && b.falls.iter().all(|k| on(k.x, k.y) && if matches!(k.load, Load::Bay(_)) { k.thing == usize::MAX } else { k.thing < things }) && b.leaves.iter().all(|l| !l.body.skin.is_empty()))?;
        yes(b.sane() && b.rests.iter().map(|r| r.load).chain(b.falls.iter().map(|k| k.load)).all(|l| match l { Load::Roof => true, Load::Hangs(t) => t < things, Load::Boards(t) | Load::Bay(t) => t < n }) && b.rests.iter().all(|r| match r.on { On::Thing(t) => t < things, On::Wall(t, _) => t < n }))?;
        // A span has its own number where a roof has its room.
        yes(b.frames.iter().all(|k| room(k.room as i32)) && b.frames.iter().chain(&b.spans).all(|k| k.sane(n, things)) && b.beams.iter().all(|k| k.sane(n, rooms)) && b.fallen.iter().chain(&b.held).all(|t| *t < n))?;
        let (cell, hid) = (|c: &(i32, i32)| c.0 > 0 && c.1 > 0 && c.0 < w - 1 && c.1 < h - 1, &self.secrets);
        yes(hid.hollows.iter().all(|h| cell(&h.seam) && h.out.0.abs() + h.out.1.abs() == 1 && h.room < rooms && !h.cells.is_empty() && h.cells.iter().all(cell)))?;
        yes(hid.stowed.iter().all(|s| s.thing < things) && hid.seams.iter().all(|s| s.thing < things) && hid.frozen.iter().all(|z| on(z.at.0, z.at.1) && z.room < rooms))?;
        yes(hid.scenes.iter().all(|s| s.room < rooms && on(s.at.0, s.at.1) && on(s.from.0, s.from.1) && s.char.iter().all(cell)))?;
        yes(self.stores.iter().all(|t| t.gate < things) && self.tread.prints.iter().all(|t| on(t.x, t.y) && t.sane()))?;
        yes(self.roots.sane(on) && self.mire.sane())?;
        yes((self.traces.w, self.traces.h) == (w * CELLS, h * CELLS))?;
        yes(self.streams.sane(w, h) && f.springs.iter().all(|s| s.x > 0 && s.y > 0 && s.x < w - 1 && s.y < h - 1 && (1..=16).contains(&s.wide)))?;
        let doors = f.doors.len();
        yes(self.icehouse.sane(f))?;
        yes(self.drift.sane(&self.floor))?;
        yes(self.flesh.sane(rooms, |i| f.things.get(i).map(|t| t.kind)))?;
        yes(self.caldera.sane(f))?;
        yes(self.hoard.iter().all(|c| c.thing < things && f.things[c.thing].kind == crate::map::ThingKind::Coffer) && s.sprung.iter().all(|t| *t < things) && s.darts.iter().all(|d| d.sane(f.w as f32, f.h as f32)) && self.fate.sane(doors))?;
        yes(self.wonder.as_ref().is_none_or(|m| m.room < rooms && on(m.at.0, m.at.1) && m.lights.iter().all(|l| on(l.0, l.1))))?;
        yes(self.codex.sane() && s.rounds.len() <= crate::folk::PEOPLE.len() && s.rounds.iter().all(|r| r.0.0 < n || r.0.0 == usize::MAX))?;
        yes(self.odds.here.as_ref().is_none_or(|h| on(h.at.0, h.at.1) && h.rooms.iter().all(|r| *r < rooms)))?;
        yes([0, n].contains(&self.green.tufts.len()) && crate::blades::sane(&self.green.touched, self.green.tufts.len()) && self.sky.sane(n, n * (CELLS * CELLS) as usize, things) && self.clouds.sane())?;
        yes(s.rife.sane(rooms, doors) && s.felled.iter().all(|p| p.0 < things && on(p.1.0, p.1.1)) && s.gaps.iter().all(|k| cell(&(k.x, k.y)) && room(k.room as i32)) && s.iced.iter().all(|d| d.0 < doors))?;
        yes(self.lying.iter().all(|l| l.sane(things)) && self.bowled.iter().all(|b| b.sane(things)) && self.lost.iter().filter_map(|l| l.goods()).all(|t| t < things) && self.fallen.iter().all(|f| !matches!(&f.what, crate::ground::What::Piece(l) if l.goods().is_some())))?;

        yes(s.door_shut_at.len() == f.doors.len() && s.wards.iter().all(|r| r.0 < rooms) && s.plate_under.is_none_or(|t| t < things) && s.caps.iter().all(|t| *t < things))?;
        yes(self.arena.as_ref().is_none_or(|a| room(a.room) && on(a.x, a.y) && a.arms < 100))?;
        yes(self.memory.as_ref().is_none_or(|m| m.room >= 0 && room(m.room) && m.expect < m.order.len() && m.order.len() < 100))?;
        yes(self.boss.as_ref().is_none_or(|b| on(b.x, b.y) && b.beat >= 0 && b.crown.sane(on)))?;
        yes(f.tiles[f.idx(p.x, p.y)] != Tile::Wall)
    }
    /// What a save leaves out, out of what is in it.
    pub(crate) fn save_again(&mut self) -> Option<()> {
        self.home.road = self.ways.above && crate::save::get(&self.sim.checkpoint, "road") == Some("1");
        if self.ways.above && let Some(s) = crate::save::get(&self.sim.checkpoint, "hoist") {
            self.home.hoist = crate::hoist::Hoist::read(s)?;
        }
        for tile in self.floor.lays_inn() {
            self.sky.shelters(tile, self.floor.w);
            self.snow.shelters(tile, self.floor.w);
        }
        self.floor.place = crate::places::PlaceId::of(self.depth, self.cycle);
        self.sim.links.bind_floor(&mut self.floor);
        if self.floor.is_land() && self.floor.walls.plots.is_empty() {
            self.floor.walls.plots = crate::bond::plots(&self.floor);
            self.floor.walls.may = crate::masonry::may_open(&self.floor);
        }
        self.wall_cuts_again();
        self.pools.lie_again(&self.floor)?;
        self.growth.lie_again(&self.floor)?;
        crate::past::takes_over(self, [0; 15]);
        self.smoke.lie_again(self.floor.tiles.len(), self.floor.w as usize)?;
        self.stars.again();
        let (f, s) = (&self.floor, &mut self.sim);
        // Sound goes over edges.
        s.ear = crate::nav::Field::plain(f);
        s.ear.feet = None;
        s.to_player.again(f, &s.walk, s.player_key.1 == s.rev);
        s.to_target.again_broad(f, &s.walk, if s.target_key.2 { &s.thru } else { &s.shun }, s.target_key.1 == s.rev);
        s.to_lure.again(f, &s.walk, s.lure_key.1 == s.rev);
        s.to_nest.again(f, &s.walk, s.nest_rev == s.rev);
        s.to_errand.again(f, &s.walk, s.errand_key.1 == s.rev);
        for (key, way) in &mut s.rounds { way.again(f, &s.walk, key.0 != usize::MAX && key.1 == s.rev); }
        let mut heaps = vec![0u16; self.floor.tiles.len() * HEAPS * HEAPS];
        // What falls upwards lies under the roof: see `settle`.
        for g in self.grains.iter().filter(|g| g.mind == Mind::Lie && !g.stuff.rises()) { heaps[self.heap_at(g.x, g.y)] += 1; }
        self.sim.heaps = heaps;
        self.fitting_lays();
        Some(())
    }
}

/// Puts what has met, in a world that has been written, as it stood there when each was a bit at its place in the table.
#[cfg(test)]
fn with_places(out: &mut Out, w: &World) {
    let mut met = Out::default();
    crate::fate::bits(&w.met).put(&mut met);
    for (field, was) in w.fate.placed().into_iter().chain([("World.met", met.0)]) {
        let marks = out.1.as_mut().expect("where each field begins");
        let k = marks.iter().position(|m| m.1 == field).expect("a field of the world");
        let range = marks[k].0..marks[k + 1].0;
        for (at, _) in &mut marks[k + 1..] { *at = *at - range.len() + was.len(); }
        out.0.splice(range, was);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Delver;
    use crate::home::Home;
    use crate::wounds::Ail;

    /// `field` is where its creatures are written. They had no drive of their own yet, and `then` is what else was written otherwise.
    fn unlinked_payload(value: &impl Pack, field: &str, mobs: &[Mob], then: impl Fn(&mut Out)) -> String {
        let mut out = Out(vec![], Some(vec![]));
        value.put(&mut out);
        super::version_tests::without_mob_drive(&mut out, field, mobs);
        then(&mut out);
        for (at, name) in out.1.unwrap().into_iter().rev() {
            if name == "Hidden.flying_shafts" { assert_eq!(out.0.remove(at), 0); }
        }
        crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 1))
    }

    /// Nobody was on the way anywhere by a push of their own in a save of that age, and no body knew what `unseen` takes from it.
    fn without_drive(w: &mut World) {
        super::version_tests::unseen(w);
        for m in &mut w.mobs { m.drive = (0., 0.); }
        for l in &mut w.asleep.0 { for m in &mut std::sync::Arc::make_mut(l).mobs { m.drive = (0., 0.); } }
    }

    fn older_exact(w: &World, i: usize) -> World {
        let now = w.save_exact();
        let words: Vec<_> = now.splitn(6, ' ').collect();
        assert_eq!(words[0], "gem3");
        let (world, place) = if i == previous_figure_world_shapes().len() { (unlinked_world_shape(), unlinked_place_shape()) }
            else { (previous_figure_world_shapes()[i], previous_figure_place_shapes()[i]) };
        let old_world = format!("{world:016x}");
        assert_ne!(words[1], old_world);
        let packed = unlinked_payload(w, "World.mobs", &w.mobs, |o| with_places(o, w));
        let old_places = w.others_all().iter().map(|l| {
            format!("{}:{place:016x}:{}", l.floor.place.0, unlinked_payload(l.as_ref(), "Lifted.mobs", &l.mobs, |_| {}))
        }).collect::<Vec<_>>().join(",");
        let check = sum(&[&old_world, &packed, &old_places, words[5]]);
        let old = format!("gem3 {old_world} {check:016x} {packed} {old_places} {}", words[5]);
        World::resume(&old).expect("an exact save written before cross-floor flights")
    }

    #[test]
    fn exact_saves_before_the_new_carts_and_boards_keep_the_world_and_sleeping_yard() {
        let mut w = World::above(7, Delver::ALL[0]);
        w.set_stays(true);
        w.lab_under();
        for _ in 0..220 { w.step(&Input::default()); }
        w.finish_ahead();
        without_drive(&mut w);
        for i in 0..=previous_figure_world_shapes().len() {
            let back = older_exact(&w, i);
            assert_eq!(w.save_differs(&back), None);
            assert_eq!(back.asleep.places().collect::<Vec<_>>(), vec![PlaceId(0)]);
        }
    }

    #[test]
    fn a_save_from_before_weapons_were_put_together_keeps_the_world_and_the_sleeping_yard() {
        let mut w = World::above(7, Delver::ALL[0]);
        w.set_stays(true);
        w.lab_under();
        for _ in 0..220 { w.step(&Input::default()); }
        w.finish_ahead();
        super::version_tests::unseen(&mut w);
        let now = w.save_exact();
        let words: Vec<_> = now.trim_end().splitn(6, ' ').collect();
        assert_eq!(words[0], "gem3");
        let world = format!("{:016x}", world_before_wrought());
        let of = place_before_wrought();
        assert!(words[1] != world && of != shape_asleep());
        // No piece of a creature sought another then.
        let written = |value: &dyn Fn(&mut Out), field: &str, mobs: &[Mob]| {
            let mut out = Out(vec![], Some(vec![]));
            value(&mut out);
            super::version_tests::without_mob_tail(&mut out, field, mobs, 0);
            crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 1))
        };
        let packed = written(&|o| w.put(o), "World.mobs", &w.mobs);
        let places = w.others_all().iter().map(|l| format!("{}:{of:016x}:{}", l.floor.place.0, written(&|o| l.put(o), "Lifted.mobs", &l.mobs))).collect::<Vec<_>>().join(",");
        let check = sum(&[&world, &packed, &places, words[5]]);
        let back = World::resume(&format!("gem3 {world} {check:016x} {packed} {places} {}", words[5])).expect("an exact save with a figure less");
        assert_eq!(w.save_differs(&back), None);
        assert_eq!(back.asleep.places().collect::<Vec<_>>(), vec![PlaceId(0)]);
    }

    #[test]
    fn exact_save_with_the_previous_timber_saw_keeps_its_damage_in_the_sleeping_yard() {
        use gem_matter::{Figure, Stuff};
        let mut w = World::above_as(7, Delver::ALL[0], 7, Home { road: true, ..Default::default() }, Default::default());
        let log = w.floor.things.iter().find(|t| crate::west::is_windfall(t)).unwrap().id;
        w.player.craft.store.add(Stuff::Wood, 100);
        w.player.craft.store.add(Stuff::Iron, 50);
        w.fit_timber_saw(log);
        let saw = w.floor.things.iter().find(|t| crate::west::bench_figure(t) == Figure::TimberSaw).unwrap().id;
        w.lab_wear(saw, 0.7);
        let left = w.prop(saw).unwrap().body.left;
        w.set_stays(true);
        w.lab_under();
        for _ in 0..220 { w.step(&Input::default()); }
        w.finish_ahead();
        without_drive(&mut w);
        let mut back = older_exact(&w, previous_figure_world_shapes().len() - 1);
        assert_eq!(w.save_differs(&back), None);
        back.set_stays(true);
        back.lab_up();
        assert_eq!(crate::west::bench_figure(&back.floor.things[saw]), Figure::TimberSaw);
        assert_eq!(back.prop(saw).unwrap().body.left, left);
    }

    /// Something that is over by itself: how it is brought about, nearly over or at its worst, and what is left of it.
    struct Wears { name: &'static str, sets: fn(&mut World, bool), left: fn(&World) -> f32 }
    fn until(w: &World, t: f32) -> f32 { (t - w.time).larger(0.) }
    fn from_now(w: &World, worst: bool) -> f32 { w.time + if worst { 8. } else { 0.3 } }
    /// Just enough to be shown, or all there is.
    fn hurts<const A: usize>(w: &mut World, worst: bool) { w.lab_wound(Ail::ALL[A], if worst { 1. } else { 0.12 }); }
    fn hurt<const A: usize>(w: &World) -> f32 { w.player.wounds.of(Ail::ALL[A]) }
    const WEARS: [Wears; 20] = [
        Wears { name: "poison", sets: |w, k| w.player.ill = if k { 0.9 } else { 0.05 }, left: |w| w.player.ill },
        Wears { name: "bleeding", sets: hurts::<0>, left: hurt::<0> },
        Wears { name: "chill", sets: hurts::<1>, left: hurt::<1> },
        Wears { name: "a burn", sets: hurts::<2>, left: hurt::<2> },
        Wears { name: "a shaken arm", sets: hurts::<3>, left: hurt::<3> },
        Wears { name: "a bad leg", sets: hurts::<4>, left: hurt::<4> },
        Wears { name: "being spared", sets: |w, k| w.player.safe_until = from_now(w, k), left: |w| until(w, w.player.safe_until) },
        Wears { name: "the next blow", sets: |w, k| w.player.ready_at = from_now(w, k), left: |w| until(w, w.player.ready_at) },
        Wears { name: "the next kick", sets: |w, k| w.player.kick_at = from_now(w, k), left: |w| until(w, w.player.kick_at) },
        Wears { name: "swiftness", sets: |w, k| w.player.swift_until = from_now(w, k), left: |w| until(w, w.player.swift_until) },
        Wears { name: "mire", sets: |w, k| w.player.mire_until = from_now(w, k), left: |w| until(w, w.player.mire_until) },
        Wears { name: "gloom", sets: |w, k| w.player.gloom_until = from_now(w, k), left: |w| until(w, w.player.gloom_until) },
        Wears { name: "loading", sets: |w, k| w.player.gear.loads_until = from_now(w, k), left: |w| until(w, w.player.gear.loads_until) },
        Wears { name: "reeling", sets: |w, k| w.sim.reels_until = from_now(w, k), left: |w| until(w, w.sim.reels_until) },
        Wears { name: "a fall that has cost a heart", sets: |w, k| w.sim.fell_on = from_now(w, k), left: |w| until(w, w.sim.fell_on) },
        Wears { name: "a charge about", sets: |w, k| w.sim.live = (from_now(w, k), Default::default()), left: |w| until(w, w.sim.live.0) },
        Wears { name: "two stuffs in one body", sets: |w, k| w.sim.brews = if k { 2.4 } else { 0.4 }, left: |w| w.sim.brews },
        Wears { name: "breath", sets: |w, k| { let t = from_now(w, k); w.smoke.coughs_until(t); }, left: |w| until(w, w.smoke.coughing()) },
        Wears { name: "the lamp being raised", sets: |w, k| (w.player.lamp_up, w.player.raise) = (true, if k { 0.05 } else { 0.9 }), left: |w| 1. - w.player.raise },
        Wears { name: "fire on the blade", sets: |w, k| {
            w.player.gear.bound.coats[w.player.weapon as usize] = Some(crate::craft::Coat { stuff: gem_matter::Stuff::Oil, left: 1 });
            w.lab_blade();
            if !k { while w.player.gear.blaze.left.iter().filter(|l| **l > 0.).count() > 3 { w.step(&Input::default()); } }
        }, left: |w| if w.player.gear.blaze.lit == 0 { 0. } else { w.player.gear.blaze.left.iter().sum() } },
    ];
    /// What of two runs is not the same, of what a player would see: how much is left, what has been learnt, what happened.
    fn unlike(of: &Wears, a: &World, b: &World) -> Option<String> {
        let told = |w: &World| w.events.iter().map(|e| (e.kind, e.n.to_bits(), e.cells)).collect::<Vec<_>>();
        let (l, m) = ((of.left)(a), (of.left)(b));
        if l.to_bits() != m.to_bits() { return Some(format!("{l} is left, and {m}")); }
        if a.met != b.met { return Some("another law has been seen".into()); }
        (told(a) != told(b)).then(|| format!("{:?}, and {:?}", told(a), told(b)))
    }
    /// Stopped and gone on with in the same step, everything that is over by itself has as long to go, and is over in the same
    /// step. And taking a run up again teaches nobody anything.
    #[test]
    fn what_wears_off_goes_on_where_it_was() {
        for of in &WEARS { for worst in [false, true] {
            let what = format!("{}, {}", of.name, if worst { "at its worst" } else { "nearly over" });
            let mut w = World::new(3, Delver::ALL[0]);
            w.mobs.clear();
            (w.player.lives, w.player.max_lives) = (9, 9);
            for _ in 0..90 { w.step(&Input::default()); }
            (of.sets)(&mut w, worst);
            assert!((of.left)(&w) > 0., "{what}: it is not there");
            w.events.clear();
            let mut r = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{what}: {}", w.save_why_not()));
            assert_eq!(w.save_differs(&r), None, "{what}");
            assert_eq!(unlike(of, &w, &r), None, "{what}");
            // It would be seen if it were not so.
            let mut other = r.clone();
            (of.sets)(&mut other, !worst);
            assert!(unlike(of, &w, &other).is_some(), "{what}: this test sees nothing");
            let mut ends = false;
            for k in 0..60 * 40 {
                for w in [&mut w, &mut r] { w.events.clear(); w.step(&Input::default()); }
                if let Some(d) = unlike(of, &w, &r) { panic!("{what}, {k} steps on: {d}"); }
                if k % 60 == 0 { assert_eq!(w.save_differs(&r), None, "{what}, {k} steps on"); }
                if (of.left)(&w) == 0. { ends = true; break; }
            }
            assert!(ends, "{what}: it is not over");
        } }
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;
    use crate::Delver;

    pub(super) fn without_mob_drive(out: &mut Out, field: &str, mobs: &[Mob]) { without_mob_tail(out, field, mobs, 2 * size_of::<f32>()); }
    /// Put the rows as the old writer did, without its lumps, what a piece makes for and `more` bytes before that. A mob list may have been stored as a
    /// byte table. Doors go without the way they open, and a held blow without its side.
    pub(super) fn without_mob_tail(out: &mut Out, field: &str, mobs: &[Mob], more: usize) {
        let tail = |m: &Mob| { let mut last = Out::default(); m.rejoin.put(&mut last); m.clump.put(&mut last); last.0.len() + more };
        without_ends(out, field, mobs, tail);
        for k in 0..out.1.as_ref().unwrap().len() {
            let marks = out.1.as_mut().unwrap();
            if !["Door.away", "Arms.drawn"].contains(&marks[k].1) { continue; }
            // What a held blow has inside is marked as well, and goes with it.
            let end = marks[k + 1..].iter().find(|m| !m.1.starts_with("Drawn.")).unwrap().0;
            let gone = marks[k].0..end;
            for (at, _) in &mut marks[k + 1..] { *at = std::cmp::max(*at, end) - gone.len(); }
            out.0.drain(gone);
        }
        without_dust(out);
    }
    /// Without the lumps of any of these, and as `without_ends` has them.
    fn without_clump(out: &mut Out, field: &str, mobs: &[Mob]) { without_ends(out, field, mobs, |m| { let mut last = Out::default(); m.clump.put(&mut last); last.0.len() }); }
    /// The rows of a mob list, each without so many bytes at its end, nor the side it goes round by and how its limbs were
    /// seen. What lies there dead has bones too, and goes without those as well.
    fn without_ends(out: &mut Out, field: &str, mobs: &[Mob], tail: impl Fn(&Mob) -> usize) {
        puts_rows(out, field, mobs.iter().map(|m| Row::of(m, tail(m))).collect());
        let lost = if field == "World.mobs" { "World.lost" } else { "Lifted.lost" };
        let marks = out.1.as_ref().unwrap();
        let k = marks.iter().position(|m| m.1 == lost).unwrap();
        let lying: Vec<crate::lost::Lost> = Pack::get(&mut In::new(&out.0[marks[k].0..marks[k + 1].0])).unwrap();
        puts_rows(out, lost, lying.iter().map(|l| Row::of(l, 0)).collect());
        without_gifts(out);
    }
    /// Without what a run holds one of, how long it has been since, and how hungry a blade is.
    fn without_gifts(out: &mut Out) {
        while let Some(k) = out.1.as_ref().unwrap().iter().position(|m| ["Player.starved", "Known.bare", "Odds.gift"].contains(&m.1)) {
            let marks = out.1.as_mut().unwrap();
            let end = marks[k + 1..].iter().find(|m| !m.1.starts_with("Gift.")).unwrap().0;
            let gone = marks[k].0..end;
            for (at, _) in &mut marks[k + 1..] { *at = std::cmp::max(*at, end) - gone.len(); }
            marks.remove(k);
            out.0.drain(gone);
        }
    }
    /// One of a list as the old writer put it.
    struct Row(Vec<u8>);
    impl Row {
        fn of(value: &impl Pack, less: usize) -> Row {
            let mut row = Out(vec![], Some(vec![]));
            value.put(&mut row);
            row.0.truncate(row.0.len() - less);
            let marks = row.1.unwrap();
            if let Some(k) = marks.iter().position(|m| m.1 == "Limp.round") {
                let end = marks.iter().skip(k).find(|m| !m.1.starts_with("Limp.")).map_or(row.0.len(), |m| m.0.smaller(row.0.len()));
                row.0.drain(marks[k].0..end);
            }
            Row(row.0)
        }
    }
    impl Pack for Row {
        fn put(&self, out: &mut Out) { out.0.extend(&self.0); }
        fn get(_: &mut In) -> Option<Self> { unreachable!() }
        fn shape(_: &mut Shape) { unreachable!() }
    }
    /// No body in a save of that age knew the side it goes round by, or how its limbs were seen.
    pub(super) fn unseen(w: &mut World) {
        let clear = |mobs: &mut [Mob]| for l in mobs.iter_mut().filter_map(|m| m.limp.as_mut()) { l.round = 0.; l.seen.clear(); };
        clear(&mut w.mobs);
        for l in &mut w.asleep.0 { clear(&mut std::sync::Arc::make_mut(l).mobs); }
    }
    /// These in the place of the list that is there.
    fn puts_rows(out: &mut Out, field: &str, rows: Vec<Row>) {
        let marks = out.1.as_mut().unwrap();
        let k = marks.iter().position(|m| m.1 == field).unwrap();
        let range = marks[k].0..marks[k + 1].0;
        let mut old = Out::default();
        old.count(rows.len() as u64);
        crate::pack::column(rows.iter(), &mut old);
        for (at, _) in &mut marks[k + 1..] { *at = *at - range.len() + old.0.len(); }
        out.0.splice(range, old.0);
    }
    /// The air as the old writer had it, a kind less.
    fn without_dust(out: &mut Out) {
        use crate::smoke::{DUSTLESS, KINDS};
        let marks = out.1.as_mut().unwrap();
        for field in ["Smoke.thick", "Smoke.came", "Smoke.lost"] {
            let k = marks.iter().position(|m| m.1 == field).unwrap();
            let range = marks[k].0..marks[k + 1].0;
            let mut old = Out::default();
            if field == "Smoke.thick" {
                let mut thick: Vec<f32> = Pack::get(&mut In::new(&out.0[range.clone()])).unwrap();
                let dust = thick.split_off(thick.len() / KINDS * DUSTLESS);
                assert!(dust.iter().all(|t| *t == 0.), "there was none of it in a save of that age");
                thick.put(&mut old);
            } else { old.0.extend(&out.0[range.start..range.start + DUSTLESS * size_of::<f64>()]); }
            for (at, _) in &mut marks[k + 1..] { *at = *at - range.len() + old.0.len(); }
            out.0.splice(range, old.0);
        }
        without_gathers(out);
    }

    #[test]
    fn a_save_from_before_dust_hung_in_the_air_keeps_the_air_it_had() {
        use gem_matter::Stuff;
        let mut w = World::above(7, Delver::Vagrant);
        w.set_stays(true);
        let fouls = |w: &mut World| { let (x, y) = w.floor.start; for s in [Stuff::Ash, Stuff::Damp] { assert!(w.air_add(s, x, y, 3.) > 1., "{s:?}"); } };
        fouls(&mut w);
        w.go_under(0);
        fouls(&mut w);
        for _ in 0..12 { w.step(&Input::default()); }
        w.finish_ahead();
        w.player.lives -= 1;
        unseen(&mut w);
        let sleeping = &w.asleep.0[0];
        assert!([&w.smoke, &sleeping.smoke].iter().all(|s| s.any && s.others));
        let written = |put: &dyn Fn(&mut Out), field: &str, mobs: &[Mob]| {
            let mut out = Out(vec![], Some(vec![]));
            put(&mut out);
            without_clump(&mut out, field, mobs);
            without_dust(&mut out);
            crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 3))
        };
        let asleep = format!("{}:{:016x}:{}", sleeping.floor.place.0, place_before_dust(), written(&|o| sleeping.put(o), "Lifted.mobs", &sleeping.mobs));
        let (of, packed, start) = (format!("{:016x}", world_before_dust()), written(&|o| w.put(o), "World.mobs", &w.mobs), w.checkpoint_now());
        assert_ne!(of, format!("{:016x}", shape()));
        let seal = sum(&[&of, &packed, &asleep, &start]);
        let back = World::resume(&format!("gem3 {of} {seal:016x} {packed} {asleep} {start}")).expect("the older exact save");
        assert_eq!(w.save_differs(&back), None);
        let air = |w: &World| [&w.smoke, &w.asleep.0[0].smoke].map(|s| (s.thick.clone(), s.came, s.lost));
        assert!(air(&back) == air(&w), "the same air, awake and asleep");
        assert_eq!(World::resume(&back.save_exact()).map(|r| w.save_differs(&r)), Some(None), "and as it is saved now");
    }

    /// Without the byte that says nothing is being gathered. A place that sleeps has none.
    fn without_gathers(out: &mut Out) {
        let marks = out.1.as_mut().unwrap();
        let Some(k) = marks.iter().position(|m| m.1 == "Working.gather") else { return };
        let at = marks[k].0;
        for (at, _) in &mut marks[k + 1..] { *at -= 1; }
        assert_eq!(out.0.remove(at), 0);
    }

    #[test]
    fn a_save_from_before_a_staff_gathered_opens_at_the_same_step() {
        let mut w = World::new(7, Delver::Vagrant);
        for _ in 0..12 { w.step(&Input::default()); }
        w.player.lives -= 1;
        unseen(&mut w);
        let mut out = Out(vec![], Some(vec![]));
        w.put(&mut out);
        without_clump(&mut out, "World.mobs", &w.mobs);
        without_gathers(&mut out);
        let packed = crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 3));
        let of = format!("{:016x}", world_before_gathers());
        assert_ne!(of, format!("{:016x}", shape()));
        let start = w.checkpoint_now();
        let seal = sum(&[&of, &packed, "", &start]);
        let old = World::resume(&format!("gem2 {of} {seal:016x} {packed} {start}")).expect("the older exact save");
        assert_eq!(w.save_differs(&old), None);
    }

    #[test]
    fn a_save_from_before_slimes_had_lumps_and_bodies_a_side_opens_at_the_same_step() {
        use crate::clump::{Clump, Lump};
        use gem_matter::V;
        let mut w = World::new(7, Delver::Vagrant);
        for _ in 0..12 { w.step(&Input::default()); }
        w.player.lives -= 1;
        let (x, y) = w.floor.start;
        let m = w.spawn(crate::map::MobKind::Slime, x, y);
        m.clump = Some(Box::new(Clump { lumps: vec![Lump { at: V(0.1, -0.05, 0.), was: V(0.12, 0., 0.), v: V(-1., 0.5, 0.) }; 11], root: (x, y) }));
        let m = w.spawn(crate::map::MobKind::Rat, x, y);
        let mut pose = vec![];
        m.stand(1., &mut pose, &mut Default::default());
        m.limp = crate::tumble::Limp::of(m.figure(), &m.body, &pose, V::default()).map(Box::new);
        let limp = m.limp.as_mut().expect("a rat has bones");
        limp.round = -1.;
        limp.seen = vec![V(0.5, 0., 0.); limp.limbs.len()];
        let now = World::resume(&w.save_exact()).expect("the current exact save");
        assert!(w.save_differs(&now).is_none() && now.mobs.iter().any(|m| m.clump.is_some()) && now.mobs.iter().any(|m| m.limp.as_ref().is_some_and(|l| l.round == -1. && l.seen.len() == l.limbs.len())));

        let mut out = Out(vec![], Some(vec![]));
        w.put(&mut out);
        without_clump(&mut out, "World.mobs", &w.mobs);
        let packed = crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 3));
        let of = format!("{:016x}", world_before_clump());
        assert_ne!(of, format!("{:016x}", shape()));
        let start = w.checkpoint_now();
        let seal = sum(&[&of, &packed, "", &start]);
        let old = World::resume(&format!("gem2 {of} {seal:016x} {packed} {start}")).expect("the older exact save");
        for m in &mut w.mobs { m.clump = None; }
        unseen(&mut w);
        assert_eq!(w.save_differs(&old), None);
    }

    #[test]
    fn a_save_from_before_a_run_held_one_of_a_kind_opens_at_the_same_step() {
        let mut w = World::above(7, Delver::Vagrant);
        w.set_stays(true);
        w.go_under(0);
        w.player.lives -= 1;
        // What the old one does not know of is as it is in a run that has none.
        w.odds.gift = Default::default();
        if let Some(k) = &mut w.odds.known { k.bare = 0; }
        w.write_checkpoint();
        let sleeping = &w.asleep.0[0];
        let old = |put: &dyn Fn(&mut Out)| { let mut out = Out(vec![], Some(vec![])); put(&mut out); without_gifts(&mut out); crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 3)) };
        let asleep = format!("{}:{:016x}:{}", sleeping.floor.place.0, place_before_gifts(), old(&|o| sleeping.put(o)));
        let (packed, of) = (old(&|o| w.put(o)), format!("{:016x}", world_before_gifts()));
        assert!(of != format!("{:016x}", shape()) && place_before_gifts() != shape_asleep());
        let start = w.checkpoint_now();
        let seal = sum(&[&of, &packed, &asleep, &start]);
        let back = World::resume(&format!("gem3 {of} {seal:016x} {packed} {asleep} {start}")).expect("the older exact save");
        assert_eq!(w.save_differs(&back), None);
        assert_eq!(back.asleep.0.len(), w.asleep.0.len(), "and the floors that sleep");
    }

    #[test]
    fn saves_keep_creature_drive_in_the_world_and_in_a_sleeping_place() {
        let mut w = World::above(7, Delver::Vagrant);
        w.set_stays(true);
        w.go_under(0);
        w.player.lives -= 1;
        let (x, y) = w.floor.start;
        let awake = w.spawn(crate::map::MobKind::Rat, x, y);
        awake.drive = (2.5, -0.75);
        let awake_id = awake.id;
        let sleeping = std::sync::Arc::make_mut(&mut w.asleep.0[0]);
        let sleeper = sleeping.mobs.first_mut().expect("someone stays above");
        sleeper.drive = (-1., 1.5);
        let sleeper_id = sleeper.id;

        let state = |w: &World| {
            let awake = w.mobs.iter().find(|m| m.id == awake_id).expect("the same active creature");
            let sleeper = w.asleep.0[0].mobs.iter().find(|m| m.id == sleeper_id).expect("the same sleeping creature");
            (w.depth, w.phase, w.player.lives, awake.drive, sleeper.drive)
        };
        let latest = World::resume(&w.save_exact()).expect("the current exact save");
        assert_eq!(state(&latest), (w.depth, w.phase, w.player.lives, (2.5, -0.75), (-1., 1.5)));

        let sleeping = &w.asleep.0[0];
        let mut place = Out(vec![], Some(vec![]));
        sleeping.put(&mut place);
        without_mob_drive(&mut place, "Lifted.mobs", &sleeping.mobs);
        let coded = crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&place.0, 3));
        let asleep = format!("{}:{:016x}:{coded}", sleeping.floor.place.0, place_before_mob_drive());

        let mut world = Out(vec![], Some(vec![]));
        w.put(&mut world);
        without_mob_drive(&mut world, "World.mobs", &w.mobs);
        with_places(&mut world, &w);
        let packed = crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&world.0, 3));
        let of = format!("{:016x}", world_before_mob_drive());
        let start = w.checkpoint_now();
        let seal = sum(&[&of, &packed, &asleep, &start]);
        let old = World::resume(&format!("gem3 {of} {seal:016x} {packed} {asleep} {start}")).expect("the older exact save");
        assert_eq!(state(&old), (w.depth, w.phase, w.player.lives, (0., 0.), (0., 0.)));
    }

    /// What was seen, tried and not paid for yet, what a wall said to whoever read it, and all the rest of the run.
    #[test]
    fn a_save_that_knew_meetings_by_their_places_keeps_what_was_found_out() {
        use crate::map::ThingKind;
        use gem_matter::bank::{PLACED, Pair};
        let wall = |w: &World| w.floor.things.iter().position(|t| t.kind == ThingKind::Writing && !t.gone);
        let mut w = (0..40).map(|seed| World::new(seed, Delver::Vagrant)).find(|w| wall(w).is_some()).expect("somebody has written on a wall");
        for _ in 0..12 { w.step(&Input::default()); }
        w.player.lives -= 1;
        unseen(&mut w);
        let (x, y) = (w.player.x, w.player.y);
        w.fate_acts(true);
        for n in [0, 7, 31, PLACED - 1] { let p = Pair::placed(n).unwrap(); w.met.add(p); w.fate_met(p, x, y); }
        w.fate_acts(false);
        assert_eq!((w.met.len(), w.fate.tries()), (4, 4));
        // As that build had it, and as this one does.
        let (i, mut then) = (wall(&w).unwrap(), w.clone());
        let row = Pair::placed(9).unwrap();
        (then.floor.things[i].state, then.floor.things[i].v) = (1, 9);
        (w.floor.things[i].state, w.floor.things[i].v) = (3 + row.0 as u8, row.1 as u8);

        let mut out = Out(vec![], Some(vec![]));
        then.put(&mut out);
        without_mob_tail(&mut out, "World.mobs", &then.mobs, 0);
        with_places(&mut out, &then);
        let packed = crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 3));
        let of = format!("{:016x}", world_before_pairs());
        assert_ne!(of, format!("{:016x}", shape()));
        let start = w.checkpoint_now();
        let seal = sum(&[&of, &packed, "", &start]);
        let back = World::resume(&format!("gem2 {of} {seal:016x} {packed} {start}")).expect("the older exact save");
        assert_eq!(w.save_differs(&back), None);
        assert_eq!((back.time, back.player.lives, &back.met, &back.fate.tried), (w.time, w.player.lives, &w.met, &w.fate.tried));
        assert_eq!(World::resume(&back.save_exact()).map(|r| w.save_differs(&r)), Some(None), "and as it is saved now");
    }

    #[test]
    fn a_save_from_before_pieces_sought_each_other_opens_at_the_same_step() {
        let mut w = World::new(7, Delver::Vagrant);
        for _ in 0..12 { w.step(&Input::default()); }
        w.player.lives -= 1;
        let (x, y) = w.floor.start;
        let m = w.spawn(crate::map::MobKind::Gob, x, y);
        (m.drive, m.rejoin) = ((2.5, -0.75), crate::beings::rejoin::Rejoin { to: Some((x, y)), touched: 0.5 });
        let id = m.id;
        let state = |w: &World| { let m = w.mobs.iter().find(|m| m.id == id).expect("the same creature"); (w.time, w.player.lives, m.drive, m.rejoin) };
        assert_eq!(state(&World::resume(&w.save_exact()).expect("the current exact save")), state(&w));

        let mut out = Out(vec![], Some(vec![]));
        w.put(&mut out);
        without_mob_tail(&mut out, "World.mobs", &w.mobs, 0);
        let packed = crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 3));
        let of = format!("{:016x}", world_before_mob_rejoin());
        let start = w.checkpoint_now();
        let seal = sum(&[&of, &packed, "", &start]);
        let old = World::resume(&format!("gem2 {of} {seal:016x} {packed} {start}")).expect("the older exact save");
        assert_eq!(state(&old), (w.time, w.player.lives, (2.5, -0.75), Default::default()));
    }

    #[test]
    fn a_save_from_before_item_use_resumes_at_the_same_step() {
        let mut w = World::new(7, Delver::Vagrant);
        for _ in 0..12 { w.step(&Input::default()); }
        w.player.lives -= 1;
        let before_star = crate::Item::ThrowingStar as usize;
        w.lore.unknown.truncate(before_star);
        w.lore.tint.truncate(before_star);
        w.lore.charge.truncate(before_star);
        let mut out = Out(vec![], Some(vec![]));
        w.put(&mut out);
        without_mob_drive(&mut out, "World.mobs", &w.mobs);
        with_places(&mut out, &w);
        let marks = out.1.take().unwrap();
        let at = |field| marks.iter().find(|m| m.1 == field).unwrap().0;
        fn size(value: impl Pack) -> usize {
            let mut bytes = Out::default();
            value.put(&mut bytes);
            bytes.0.len()
        }
        let empty = size(false);
        let float = size(0_f32);
        let blade = size(crate::snaps::Blade::default());
        let fitted = size(crate::gear::ironwork::Fitting::default());
        let temper = size(gem_matter::temper::Temper::default());
        let suffixes = [
            ("Gear.plates", float), ("Gear.fittings", blade), ("Gear.shield", fitted),
            ("Bound.coats", empty), ("Gear.blaze", empty), ("Irons.temper", float),
            ("Irons.held", temper), ("Loot.offer", empty),
        ];
        let mut edits: Vec<_> = suffixes.into_iter().map(|(field, size)| (at(field) - size)..at(field)).collect();
        let motion = marks.iter().position(|m| m.1 == "Player.motion").unwrap();
        let end = marks[motion + 1..].iter().find(|m| !m.1.starts_with("Motion.")).unwrap().0;
        edits.push(marks[motion].0..end);
        let using = at("Player.using");
        assert_eq!(out.0[using], 0);
        edits.push(using..using + 1);
        let shafts = at("Hidden.flying_shafts");
        assert_eq!(out.0[shafts], 0);
        edits.push(shafts..shafts + 1);
        edits.sort_by_key(|r| std::cmp::Reverse(r.start));
        for r in edits { out.0.drain(r); }
        let packed = crate::writing::letters(&miniz_oxide::deflate::compress_to_vec(&out.0, 3));
        let of = format!("{:016x}", before_item_use());
        let start = w.checkpoint_now();
        let seal = sum(&[&of, &packed, "", &start]);
        let back = World::resume(&format!("gem2 {of} {seal:016x} {packed} {start}")).expect("old exact save");
        assert_eq!((back.time, back.player.lives), (w.time, w.player.lives));
        assert!(back.player.using.is_none());
    }
}
