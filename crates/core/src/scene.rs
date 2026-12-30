//! A lab set-up as one line of text: where it is, and everything in it that is not as it was at first. It can be kept, sent
//! to somebody and pasted back. What is not in it: marks on walls, doors, what the player carries, and where in its thoughts
//! anybody was.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::learn::{stuff, word};
use crate::made::Made;
use crate::map::*;
use crate::soaking::{damp_from, damp_text, patch_of};
use crate::stain::{stain_from, stain_text};
use crate::state::*;
use crate::tries::{MOBS, spread, tint};
use gem_matter::bank::ALIGHT;
use gem_matter::{Figure, Stuff, plan, trial};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Where the lab is: the Assay Room, or one of the dungeon's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Own, Made(Made), Kind(RoomKind), /// The country over the dungeon, from its yard.
    Land, /// A hall with a sunken floor and a gallery, for trying heights.
    Levels, /// Two places nobody built: see `delve::caves`.
    Cavern, Ravine, /// A dell with a waterfall in it: `stream`.
    Falls, /// One of the places a run has one of at most. It joins `ALL` once it can be laid; till then only its name finds it.
    Odd(crate::odd::Odd), /// An elder tree at dusk.
    Elder, /// A room of the Moss with roots over it.
    Roots, Course }
impl Place {
    pub const ALL: [Place; 42] = { use RoomKind::*; [Place::Own, Place::Made(Made::Cistern), Place::Made(Made::Oilstore), Place::Made(Made::Smithy), Place::Made(Made::Nest), Place::Made(Made::Kitchen), Place::Made(Made::Overgrown), Place::Made(Made::Rot), Place::Made(Made::Sluice), Place::Made(Made::Slagvault),
        Place::Kind(Start), Place::Kind(Exit), Place::Kind(Normal), Place::Kind(Treasure), Place::Kind(Shop), Place::Kind(Shrine), Place::Kind(Vault), Place::Kind(Arena), Place::Kind(Memory), Place::Kind(Ledger), Place::Kind(Trap), Place::Kind(Secret), Place::Kind(Boss),
        Place::Land,
        Place::Made(Made::Still),
        Place::Made(Made::Sump), Place::Made(Made::Caldera), Place::Made(Made::Icehouse),
        Place::Elder,
        Place::Made(Made::Draft),
        Place::Made(Made::Washhouse), Place::Levels,
        Place::Cavern, Place::Ravine, Place::Roots, Place::Falls,
        Place::Made(Made::Limepit), Place::Made(Made::Gullet), Place::Made(Made::Adrift), Place::Made(Made::Cellar), Place::Made(Made::Machine), Place::Course,
    ] };
    pub fn name(self) -> String { match self { Place::Own => "assay".into(), Place::Made(m) => m.name().into(), Place::Kind(k) => format!("{k:?}").to_lowercase(), Place::Land => "land".into(), Place::Levels => "levels".into(), Place::Falls => "falls".into(), Place::Elder => "elder".into(), Place::Cavern => "cavern".into(), Place::Ravine => "ravine".into(), Place::Odd(o) => format!("odd-{}", o.row().name), Place::Roots => "roots".into(), Place::Course => "course".into() } }
    pub fn named(s: &str) -> Option<Place> { Place::ALL.into_iter().find(|p| p.name() == s).or_else(|| s.strip_prefix("odd-").and_then(crate::odd::Odd::named).map(Place::Odd)) }
}

fn nums(s: &str) -> Option<Vec<f32>> { s.split(',').map(|n| n.parse::<f32>().ok().filter(|n| n.is_finite())).collect() }

/// What is different about a body from one of its kind that nothing has happened to: runs of places that are empty, or of
/// another stuff, or hot, or brittle, or with something on them: `stuff*heat!frail~stains^damp`.
pub(crate) fn body_text(f: Figure, b: &Body) -> String {
    let mut out: Vec<(usize, usize, String)> = vec![];
    // All of them, and not `odd`: what is on a grain or in it is not in the grain.
    for (i, (s, n)) in b.skin.iter().zip(&crate::ether::lean(f).skin).enumerate() {
        let (h, on) = (s.heat / 8 * 8, stain_text(b.stain(i)) + &damp_text(b, i));
        if s == n && on.is_empty() { continue; }
        let is = if !s.held { "-".into() } else if s.stuff == n.stuff && h == 0 && s.frail == 0 && on.is_empty() { continue } else {
            let (heat, frail) = (if h > 0 { format!("*{h}") } else { String::new() }, if s.frail > 0 { format!("!{}", s.frail) } else { String::new() });
            format!("{}{heat}{frail}{on}", word(s.stuff))
        };
        match out.last_mut() { Some(l) if l.0 + l.1 == i && l.2 == is => l.1 += 1, _ => out.push((i, 1, is)) }
    }
    if out.is_empty() { "whole".into() } else { out.iter().map(|(at, n, is)| format!("{at}+{n}:{is}")).collect::<Vec<_>>().join("/") }
}
pub(crate) fn body_from(f: Figure, t: &str) -> Option<Body> {
    let mut b = Body::of(f, true, 0);
    let p = plan(f);
    let mut damp = std::collections::BTreeMap::new();
    for run in t.split('/').filter(|_| t != "whole") {
        let (at, is) = run.split_once(':')?;
        let (at, n) = at.split_once('+')?;
        let (at, n): (usize, usize) = (at.parse().ok()?, n.parse().ok()?);
        if at.checked_add(n)? > b.skin.len() { return None; }
        for i in at..at + n {
            if is == "-" { b.drop(&p.slots[i], i); continue; }
            let (is, wet) = match is.split_once('^') { Some((is, d)) => (is, Some(damp_from(d)?)), None => (is, None) };
            if let Some(d) = wet { damp.insert(patch_of(f, i), d); }
            let (is, on) = match is.split_once('~') { Some((is, on)) => (is, stain_from(on)?), None => (is, Default::default()) };
            let (is, frail) = match is.split_once('!') { Some((is, n)) => (is, n.parse::<u8>().ok()?), None => (is, 0) };
            let (s, heat) = match is.split_once('*') { Some((s, h)) => (stuff(s)?, h.parse::<u8>().ok()?), None => (stuff(is)?, 0) };
            if b.skin[i].stuff != s { let was = b.drop(&p.slots[i], i); b.put(p, i, crate::ether::Skin { rgb: tint(s, i), stuff: s, glow: s.row().glow, ..was }); }
            // Coals take no fire from beside them, for they are it.
            if heat > ALIGHT && (s.row().tinder > 0. || s == Stuff::Ember) { b.light(i); if b.skin[i].heat > 0 { b.skin[i].heat = heat; } } else if heat > 0 && heat <= ALIGHT { b.warms(i, heat, 0); }
            if frail > 0 && heat <= ALIGHT && s.looks().snaps { b.warms(i, b.skin[i].heat, frail); }
            b.stain_with(i, on);
        }
    }
    if !damp.is_empty() { b.dampen(f, |i, _, was| damp.get(&patch_of(f, i)).copied().unwrap_or(was)); }
    Some(b)
}

impl World {
    /// The lab, wherever it is to be.
    pub fn lab_at(seed: u32, at: Place) -> World { match at { Place::Own => World::lab(seed), Place::Made(m) => World::lab_room(seed, m), Place::Kind(k) => World::lab_kind(seed, k), Place::Land => World::lab_land(seed), Place::Levels => World::lab_levels(seed), Place::Falls => World::lab_falls(seed), Place::Elder => World::lab_elder(seed), Place::Cavern => World::lab_cave(Floor::cavern(seed)), Place::Ravine => World::lab_cave(Floor::ravine(seed).0), Place::Odd(o) => World::lab_odd(seed, o).map_or_else(|_| World::lab(seed), |l| l.0), Place::Roots => World::lab_roots(seed), Place::Course => World::lab_course(seed) } }
    /// A room of a kind, off a floor the dungeon would really have, with nobody on it but who belongs there. You stand as far
    /// from its middle as the middle can be seen from.
    pub fn lab_kind(seed: u32, kind: RoomKind) -> World {
        let (mut w, r) = if kind == RoomKind::Boss { (World::lab_on(Floor::crown_chamber(seed)), 0) } else {
            let (f, r) = (0..).find_map(|k: u32| { let f = Floor::generate(seed.wrapping_add(k / 3), k % 3 + 1, Options::default()); let r = f.rooms.iter().position(|r| r.kind == kind)?; Some((f, r)) }).expect("every kind is somewhere");
            (World::lab_on(f), r)
        };
        w.mobs.retain(|m| m.room == r as i32 && m.kind != MobKind::Warden);
        w.icehouse_emptied();
        let f = &w.floor;
        let mid = { let r = &f.rooms[r]; (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.) };
        let mut tiles: Vec<(f32, f32)> = (0..f.tiles.len()).filter(|&i| f.room_at[i] == r as i16 && f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).filter(|p| !f.things.iter().any(|t| (t.x - p.0).hypotenuse(t.y - p.1) < 0.7)).collect();
        let far = |p: &(f32, f32)| (p.0 - mid.0).hypotenuse(p.1 - mid.1) - if crate::nav::clear(f, p.0, p.1, mid.0, mid.1, false) { 0. } else { 50. };
        tiles.sort_by(|a, b| far(b).against(&far(a)));
        let at = if kind == RoomKind::Boss { f.start } else { tiles.first().copied().unwrap_or(mid) };
        w.floor.rooms[r].visited = true;
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py) = (at.0, at.1, at.0, at.1);
        (p.lives, p.max_lives, p.charges, p.face) = (9, 9, 12, (mid.1 - at.1).arctangent2(mid.0 - at.0));
        p.weapons = crate::data::Weapon::MADE.to_vec();
        w.sim.checkpoint.clear();
        w
    }

    /// Whether this is still the floor that was made with `seed` and `at`. Whoever went down from it is on another, and no line tells of that.
    pub fn lab_stands(&self, seed: u32, at: Place) -> bool {
        self.shown();
        let of = |w: &World| (w.floor.seed, w.floor.depth, w.floor.w, w.floor.h, w.floor.rooms.len());
        let same = of(&World::lab_at(seed, at)) == of(self);
        self.shown();
        same
    }
    /// The set-up as it is now; `seed` and `at` are what it was made with.
    pub fn lab_text(&self, seed: u32, at: Place) -> String {
        self.shown();
        let new = World::lab_at(seed, at);
        self.shown();
        let (w, p) = (self, &self.player);
        let mut o = format!("lab1 at={} seed={seed} you={:.2},{:.2},{:.3}", at.name(), p.x, p.y, p.face);
        for (s, n, to) in trial::changes(self.sim.trial) { let _ = write!(o, " row={},{},{to}", word(s), n.name()); }
        for (a, b, how) in trial::met(self.sim.trial) { let _ = write!(o, " meet={},{},{}", word(a), word(b), trial::word(how)); }
        if w.sim.draft.is_some() { let _ = write!(o, " draft={}", w.draft_text().trim_end().replace(' ', "~").replace('\n', "|")); }
        if w.sim.room.is_some() { let _ = write!(o, " room={}", w.plan_text().trim_end().replace(' ', "~").replace('\n', "|")); }
        for i in w.floor.opened.iter().enumerate().filter(|(k, i)| w.floor.tiles[**i].open() && !w.building.fallen.contains(i) && !w.floor.opened[..*k].contains(i)).map(|k| k.1) { let _ = write!(o, " open={i}"); }
        for i in &w.building.fallen { let _ = write!(o, " bay={i}"); }
        for i in &w.building.held { let _ = write!(o, " scar={i}"); }
        for k in w.building.weak.iter().filter(|k| new.floor.tile(k.x as f32, k.y as f32).open()) { let _ = write!(o, " wall={},{},{:.2}", k.x, k.y, k.left); }
        o += &w.walls_text();
        // Whoever is in a block of ice has another number where this is read, and is found by the place: all that is written is that somebody is.
        let says = |t: &Thing| (t.on, if t.kind == ThingKind::Icefast { (t.n != 0) as i32 } else { t.n }, t.state);
        for (i, t) in w.floor.things.iter().enumerate() {
            match new.floor.things.get(i) {
                Some(_) if t.gone => { let _ = write!(o, " gone={i}"); }
                Some(n) if says(n) != says(t) => { let (on, n, state) = says(t); let _ = write!(o, " now={i},{},{n},{state}", on as u8); }
                Some(_) => {}
                // The number of whatever was set down goes with its place in the list, so those that are gone leave a gap.
                None => { let _ = write!(o, " thing={:?},{:.2},{:.2},{:.3},{},{},{},{},{:.2}", t.kind, t.x, t.y, t.face, t.on as u8, says(t).1, t.state, t.gone as u8, t.t); }
            }
        }
        for q in w.props.iter().filter(|q| !w.floor.things[q.thing].gone) { if let Some((f, _)) = crate::props::stance(&w.floor.things[q.thing]) { let _ = write!(o, " prop={},{:.2},{:.2},{:.2},{}", q.thing, q.left, q.hole.0, q.hole.1, body_text(f, &q.body)); } }
        for l in &w.lost { if let Some(s) = World::shard_text(l) { let _ = write!(o, " shard={s},{}", body_text(l.figure, &l.body)); } }
        for m in w.mobs.iter().filter(|m| (!m.gone || w.icehouse_held(m.id)) && m.mode != Mode::Dead) {
            let b = if m.body.skin.is_empty() { "whole".into() } else { body_text(m.figure(), &m.body) };
            let _ = write!(o, " mob={:?},{:.2},{:.2},{:.2},{:.3},{},{},{},{},{b}", m.kind, m.x, m.y, m.h, m.face, m.hp, m.max_hp, m.clad as u8, (m.mode == Mode::Sleep) as u8);
            if m.body.ill > 0. || m.body.drawn { let _ = write!(o, " ill={:.2},{}", m.body.ill, m.body.drawn as u8); }
        }
        if p.ill > 0. || p.mends > 0. { let _ = write!(o, " ails={:.2},{:.2}", p.ill, p.mends); }
        if p.gear.bound != Default::default() { let _ = write!(o, " {}", p.gear.bound.to_text()); }
        o += &p.gear.piece_text();
        for f in &w.fires { let _ = write!(o, " fire={},{},{:.2},{:.2}", f.x, f.y, f.heat, f.fuel); }
        for (name, of) in [("pool", &w.pools), ("grow", &w.growth)] {
            let mut cells = of.cells.clone();
            cells.sort_by_key(|c| c.at);
            let mut runs: Vec<(u32, u32, String)> = vec![];
            for c in cells { let is = format!("{},{:.2},{:.0}", word(c.stuff), c.deep.larger(0.01), c.warm); match runs.last_mut() { Some(r) if r.0 + r.1 == c.at && r.2 == is => r.1 += 1, _ => runs.push((c.at, 1, is)) } }
            for (from, n, is) in runs { let _ = write!(o, " {name}={from},{n},{is}"); }
            // What lies under something comes after it.
            let mut low: Vec<_> = of.cells.iter().filter_map(|c| c.under.map(|u| (c.at, u))).collect();
            low.sort_by_key(|l| l.0);
            for (at, (s, deep)) in low { let _ = write!(o, " under={at},{},{:.2}", word(s), deep.larger(0.01)); }
        }
        // Gas by runs of tiles, a sign to each, from nothing to as thick as it gets.
        for (k, s) in crate::smoke::HANGS.iter().enumerate() {
            // A line does not say which doors are open, so neither what hangs in them.
            let sign = |i: usize| if w.floor.door_at[i] >= 0 { '0' } else { char::from_digit((w.smoke.of_kind(k, i) * 35.).round().clamp(0., 35.) as u32, 36).unwrap_or('0') };
            let mut i = 0;
            while i < w.floor.tiles.len() { let run: String = (i..w.floor.tiles.len()).map(sign).take_while(|c| *c != '0').collect(); if !run.is_empty() { let _ = write!(o, " gas={},{i},{run}", word(*s)); } i += run.len().max(1); }
        }
        // Loose grains are counted, a quarter of a tile at a time.
        let mut dust: BTreeMap<(usize, i32, i32), (u32, f32)> = BTreeMap::new();
        for g in w.grains.iter().filter(|g| g.mind != crate::ether::Mind::Reel) { let d = dust.entry((g.stuff as usize, (g.y * 4.) as i32, (g.x * 4.) as i32)).or_default(); *d = (d.0 + 1, d.1 + g.worth.larger(0.)); }
        for ((s, y, x), (n, worth)) in dust { let _ = write!(o, " dust={},{x},{y},{n},{worth:.2}", word(gem_matter::Stuff::ALL[s])); }
        o
    }

    /// What `lab_text` wrote, with the seed and the place it is of. None when that is not what it is, or not of this version.
    pub fn lab_read(text: &str) -> Option<(World, u32, Place)> {
        let mut words = text.split_whitespace();
        if words.next()? != "lab1" { return None; }
        let words: Vec<(&str, &str)> = words.map(|w| w.split_once('=')).collect::<Option<_>>()?;
        let one = |k: &str| words.iter().find(|w| w.0 == k).map(|w| w.1);
        let (seed, at) = (one("seed")?.parse().ok()?, Place::named(one("at")?)?);
        // Its room is drawn as it says, so that comes before the room.
        if let Some(t) = one("room") { crate::plans::show(Some(Box::leak(Box::new(crate::plans::read(&(t.replace('~', " ").replace('|', "\n") + "\n")).ok()?)))); } else if at == Place::Made(Made::Draft) { crate::plans::show(None); }
        let mut w = World::lab_at(seed, at);
        let mut rows = None;
        for t in words.iter().filter(|w| w.0 == "row") { let v: Vec<&str> = t.1.split(',').collect(); let [s, n, to] = v[..] else { return None }; rows = trial::with(rows, stuff(s)?, trial::Number::named(n)?, to.parse().ok()?); }
        for t in words.iter().filter(|w| w.0 == "meet") { let v: Vec<&str> = t.1.split(',').collect(); let [a, b, how] = v[..] else { return None }; rows = trial::meeting(rows, stuff(a)?, stuff(b)?, trial::said(how)?); }
        w.sim.trial = rows;
        w.sim.room = one("room").and_then(|_| crate::plans::of(Made::Draft));
        let _rows = trial::read(rows);
        if let Some(t) = one("draft") { w.lab_draft(&(t.replace('~', " ").replace('|', "\n") + "\n")).ok()?; }
        w.shown();
        w.mobs.clear();
        w.grains.clear();
        // Whatever lies in pieces is in the line, what the room came with too.
        w.lost.retain(|l| World::shard_text(l).is_none());
        w.pools = crate::wet::Pools::dry(&w.floor, w.pools.rev);
        w.growth = crate::wet::Pools::dry(&w.floor, w.growth.rev);
        w.smoke = crate::smoke::Smoke::of(&w.floor, w.smoke.rev);
        let all = w.floor.tiles.len();
        let on = |w: &World, x: f32, y: f32| x >= 0. && y >= 0. && x < w.floor.w as f32 && y < w.floor.h as f32;
        for (k, v) in &words {
            match *k {
                "you" => { let [x, y, face] = nums(v)?[..] else { return None }; if !on(&w, x, y) { return None; } let p = &mut w.player; (p.x, p.y, p.px, p.py, p.face) = (x, y, x, y, face); }
                "open" => { let i: usize = v.parse().ok().filter(|i| *i < all)?; let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w); if w.hollow_was_open(x, y) { continue; } if w.building.weak_at(x, y).is_none() && w.wall_was_open(x, y) { continue; } let k = w.building.weak.iter().position(|k| (k.x, k.y) == (x, y)); let (room, ground) = k.map_or((-1, 0.), |k| { let k = w.building.weak.swap_remove(k); (k.room, k.ground) }); let crack = w.floor.doors.iter().position(|d| d.kind == DoorKind::Crack && d.tiles().any(|t| t == (x, y))); if !w.floor.tiles[i].open() || crack.is_some() { w.floor.open_up(x, y, room, ground); } else { w.floor.opened.push(i); } if let Some(d) = crack { (w.floor.doors[d].open, w.floor.doors[d].seen) = (1., true); } }
                "scar" => { let i = v.parse::<usize>().ok().filter(|i| *i < all)?; if !w.building.held.contains(&i) { w.building.held.push(i); } }
                "bay" => { let i = v.parse::<usize>().ok().filter(|i| *i < all && w.floor.tiles[*i].open())?; if !w.building.fallen.contains(&i) { w.building.fallen.push(i); w.floor.unroof(i); } }
                "wall" => {
                    let [x, y, left] = nums(v)?[..] else { return None };
                    if !on(&w, x, y) || !w.floor.tile(x, y).open() { return None; }
                    let i = w.floor.idx(x, y);
                    w.building.weak.push(crate::building::Weak { x: x as i32, y: y as i32, room: w.floor.room_at[i], ground: w.floor.ground[i], left });
                    (w.floor.tiles[i], w.floor.flags[i]) = (Tile::Wall, SOLID | OPAQUE);
                    w.floor.made_anew();
                }
                "stones" => w.walls_from(v)?,
                "joint" => w.joint_from(v)?,
                "blocks" => w.walls_from_halves(v)?,
                "gone" => { let i: usize = v.parse().ok()?; let t = w.floor.things.get_mut(i)?; t.gone = true; let (x, y, solid) = (t.x, t.y, t.solid); if solid { w.unblock(x, y); } }
                "now" => { let n = nums(v)?; let [i, on, k, state] = n[..] else { return None }; let t = w.floor.things.get_mut(i as usize)?; (t.on, t.n, t.state) = (on > 0., k as i32, state as u8); }
                "thing" => {
                    let (kind, rest) = v.split_once(',')?;
                    let kind = crate::tries::THINGS.iter().map(|t| t.0).chain([ThingKind::Pillar, ThingKind::Gem, ThingKind::Drop, ThingKind::Rubble, ThingKind::Key, ThingKind::Rattle, ThingKind::Ward, ThingKind::Nest, ThingKind::Slip, ThingKind::Post, ThingKind::Lamp, ThingKind::Cleat, ThingKind::Boards, ThingKind::Lamppost, ThingKind::Satchel]).find(|k| format!("{k:?}") == kind)?;
                    let [x, y, face, lit, n, state, gone, t] = nums(rest)?[..] else { return None };
                    if !on(&w, x, y) { return None; }
                    let (room, gone) = (w.floor.room_of(x, y).max(0) as usize, gone > 0.);
                    let flags = w.floor.flags[w.floor.idx(x, y)];
                    let to = w.floor.add_thing(kind, x, y, room);
                    (to.face, to.on, to.n, to.state, to.gone, to.t) = (face, lit > 0., n as i32, state as u8, gone, t);
                    if gone { let i = w.floor.idx(x, y); w.floor.flags[i] = flags; }
                }
                "prop" => {
                    let v: Vec<&str> = v.splitn(5, ',').collect();
                    let [i, left, x, y, body] = v[..] else { return None };
                    let i: usize = i.parse().ok()?;
                    let (f, _) = crate::props::stance(w.floor.things.get(i)?)?;
                    let mut q = w.unprop(i);
                    (q.body, q.left, q.hole) = (body_from(f, body)?, left.parse().ok()?, (x.parse().ok()?, y.parse().ok()?));
                    w.props.push(q);
                }
                "shard" => {
                    let (n, body) = v.rsplit_once(',')?;
                    let n = nums(n)?;
                    if !on(&w, *n.get(1)?, *n.get(2)?) { return None; }
                    w.shard_from(&n, |f| body_from(f, body))?;
                }
                "mob" => {
                    let v: Vec<&str> = v.splitn(10, ',').collect();
                    let [kind, x, y, h, face, hp, max, clad, sleeps, body] = v[..] else { return None };
                    let kind = MOBS.into_iter().find(|k| format!("{k:?}") == kind)?;
                    let n = |s: &str| s.parse::<f32>().ok().filter(|n| n.is_finite());
                    let (x, y) = (n(x)?, n(y)?);
                    if !on(&w, x, y) { return None; }
                    let m = w.spawn(kind, x, y);
                    (m.h, m.face, m.hp, m.max_hp, m.clad) = (n(h)?, n(face)?, hp.parse::<i32>().ok()?.smaller(max.parse().ok()?), max.parse().ok()?, clad == "1");
                    if m.gone { m.gone = false; m.set(Mode::Seek); }
                    if sleeps == "1" { m.set(Mode::Sleep); } else if m.mode == Mode::Sleep { m.set(Mode::Chase); m.timer = 9.; }
                    if body != "whole" { m.body = body_from(m.figure(), body)?; }
                }
                // Of the one just named; and the player's own.
                "ill" => { let [n, drawn] = nums(v)?[..] else { return None }; if !(0. ..=1.).contains(&n) { return None; } let m = w.mobs.last_mut()?; if m.body.skin.is_empty() { m.body = crate::ether::Body::of(m.figure(), true, 0); } (m.body.ill, m.body.drawn) = (n, drawn > 0.); }
                "ails" => { let [ill, mends] = nums(v)?[..] else { return None }; (w.player.ill, w.player.mends) = (ill.clamp(0., 1.), mends.clamp(0., 9.)); }
                "edges" => w.player.gear.bound.edges = crate::craft::Bound::from_text(Some(v), None).edges,
                "coats" => w.player.gear.bound.coats = crate::craft::Bound::from_text(None, Some(v)).coats,
                "piece" => { w.player.weapons_with(Some(v))?; if w.player.gear.piece.is_some() { w.player.weapon = crate::data::Weapon::Found; } }
                "fire" => { let [x, y, heat, fuel] = nums(v)?[..] else { return None }; w.fires.push(Fire { x: x as i32, y: y as i32, heat, fuel }); }
                "pool" | "grow" => {
                    let v: Vec<&str> = v.split(',').collect();
                    let [from, n, s, deep, warm] = v[..] else { return None };
                    let (from, n, s): (u32, u32, _) = (from.parse().ok()?, n.parse().ok()?, stuff(s)?);
                    let (deep, warm): (f32, f32) = (deep.parse().ok()?, warm.parse().ok()?);
                    if from.checked_add(n)? > (w.pools.w * w.pools.h) as u32 { return None; }
                    for at in from..from + n { if *k == "grow" { if s.row().grows.is_some() && deep > 0. { w.growth.put(at, s, deep.smaller(1.)); } } else { w.pools.lay(at, s, deep, warm); } }
                }
                "under" => {
                    let [at, s, deep] = v.split(',').collect::<Vec<_>>()[..] else { return None };
                    let (at, s, deep): (u32, _, f32) = (at.parse().ok()?, stuff(s)?, deep.parse().ok()?);
                    if at >= (w.pools.w * w.pools.h) as u32 { return None; }
                    w.pools.lay_under(at, s, deep);
                }
                "gas" => {
                    let v: Vec<&str> = v.split(',').collect();
                    let [s, from, run] = v[..] else { return None };
                    let (s, from): (_, usize) = (stuff(s)?, from.parse().ok()?);
                    if from.checked_add(run.len())? > all { return None; }
                    for (n, c) in run.chars().enumerate() { w.gas_lay(s, from + n, c.to_digit(36)? as f32 / 35.); }
                }
                "dust" => {
                    let (s, rest) = v.split_once(',')?;
                    let s = stuff(s)?;
                    let [x, y, n, worth] = nums(rest)?[..] else { return None };
                    if !on(&w, x / 4., y / 4.) || !(0. ..=16000.).contains(&n) { return None; }
                    for k in 0..n as usize {
                        let p = spread(k, n as usize);
                        let (x, y) = ((x + 0.5 + p.0 * 0.45) / 4., (y + 0.5 + p.1 * 0.45) / 4.);
                        if w.floor.tile(x, y).open() { let mut g = crate::ether::Grain::dust(x, y, 0.04 + (k % 8) as f32 * 0.03, (0., 0., 0.), s, tint(s, k)); g.worth = worth / n; w.free(g); }
                    }
                }
                // Something a later version knows of.
                _ => {}
            }
        }
        // Whoever stands in a way that was dug stands in the open once all of the line is read.
        if !w.floor.tile(w.player.x, w.player.y).open() { return None; }
        // What had come down is down, and what was set up since holds what it holds.
        w.icehouse_read();
        w.support_settles();
        w.building.rests = crate::support::rests(&w.floor);
        w.sim.dirty = true;
        w.rebuild();
        w.light_up();
        w.events.clear();
        Some((w, seed, at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A basket that was knocked over with its coals burning has them burning in the line.
    #[test]
    fn coals_that_burn_come_back_burning() {
        let mut b = Body::of(Figure::Brazier, true, 0);
        crate::perches::embers(Figure::Brazier, &mut b, true);
        let again = body_from(Figure::Brazier, &body_text(Figure::Brazier, &b)).unwrap();
        assert!(b.hot > 0 && again.hot == b.hot, "{} of {}", again.hot, b.hot);
    }
    /// What burns is warm before it is alight, and the line says so.
    #[test]
    fn what_is_warm_comes_back_warm() {
        for f in [Figure::Crate, Figure::Bomb, Figure::Banner] {
            let mut b = Body::of(f, true, 0);
            for i in 0..b.skin.len() { b.warms(i, (i % (ALIGHT as usize / 8 + 1)) as u8 * 8, 0); }
            let again = body_from(f, &body_text(f, &b)).unwrap();
            let heats = |b: &Body| b.skin.iter().map(|s| s.heat).collect::<Vec<_>>();
            assert_eq!(heats(&again), heats(&b), "{f:?}");
        }
    }
}
