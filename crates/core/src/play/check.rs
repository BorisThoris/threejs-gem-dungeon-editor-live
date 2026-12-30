//! What must be true on every step of every run, whoever plays it.

use gem_matter::same::Alike;
use crate::map::Tile;
use crate::state::*;
use crate::tuning::*;
use gem_matter::V;
use std::fmt::Write;

/// Cheap, and good after every step. `Err` says what is wrong and nothing of where.
pub fn step(w: &World) -> Result<(), String> {
    let p = &w.player;
    let has = [p.x, p.y, p.px, p.py, p.vx, p.vy, p.face, p.oil, p.act_t, p.ready_at, p.kick_at, p.safe_until, p.ether, p.raise, p.sees, p.exposure, p.swift_until, p.mire_until, p.gloom_until, p.blade_lit_until, w.time, w.dwell, w.heat, w.stats.seconds];
    if !has.iter().all(|v| v.is_finite()) { return Err(format!("the player is nowhere: at {},{} going {},{} facing {}: {has:?}", p.x, p.y, p.vx, p.vy, p.face)); }
    if !w.floor.tile(p.x, p.y).open() { return Err(format!("the player is inside a wall at {},{}", p.x, p.y)); }
    if p.gems < 0 || p.lives < 0 || p.oil < 0. || p.items.len() > p.slots { return Err(format!("the player has {} gems, {} lives, {} oil and {} things in {} places", p.gems, p.lives, p.oil, p.items.len(), p.slots)); }
    if p.lives > p.max_lives || p.keys < 0 || p.kits < 0 || !(0..=CHARGES_MAX).contains(&p.charges) || p.oil > OIL_MAX { return Err(format!("the player has {} of {} lives, {} keys, {} planks, {} charges and {} oil", p.lives, p.max_lives, p.keys, p.kits, p.charges, p.oil)); }
    if !p.weapon_selection_sane() { return Err(format!("{:?} in hand and not carried", p.weapon)); }
    if p.lives == 0 && w.phase != Phase::Lost { return Err("dead, and the run goes on".into()); }
    if !(0. ..=ALARM_MAX).contains(&w.alarm) { return Err(format!("an alarm of {}", w.alarm)); }
    if let Some(m) = w.mobs.iter().find(|m| ![m.x, m.y, m.px, m.py, m.h, m.face, m.t, m.tx, m.ty, m.timer, m.v, m.fed].iter().all(|v| v.is_finite()) || m.hp > m.max_hp) { return Err(format!("{:?} {} at {},{} up {} facing {} for {} to {},{}, {:?}, with {} of {}", m.kind, m.id, m.x, m.y, m.h, m.face, m.timer, m.tx, m.ty, m.mode, m.hp, m.max_hp)); }
    if let Some(m) = w.mobs.iter().find(|m| !m.gone && (m.x < 0. || m.y < 0. || m.x >= w.floor.w as f32 || m.y >= w.floor.h as f32)) { return Err(format!("{:?} {} is off the map at {},{}", m.kind, m.id, m.x, m.y)); }
    Ok(())
}
/// The same and all the books, which is dear: every fortieth step or so.
pub fn all(w: &World) -> Result<(), String> { let _rows = gem_matter::trial::read(w.sim.trial); step(w)?; places(w)?; w.audit() }

/// Everything that goes by a number of something else goes by one there is.
fn places(w: &World) -> Result<(), String> {
    let f = &w.floor;
    if let Some((i, t)) = f.things.iter().enumerate().find(|(i, t)| t.id != *i || !t.x.is_finite() || !t.y.is_finite() || !t.t.is_finite() || t.room >= f.rooms.len()) { return Err(format!("thing {i}: {t:?}")); }
    if let Some(d) = f.doors.iter().find(|d| !d.open.is_finite() || !(0. ..=crate::tuning::building::DOOR_FOLDS).contains(&d.open) || !d.grate_until.is_finite()) { return Err(format!("{d:?}")); }
    if let Some(r) = w.fires.iter().find(|r| r.x < 0 || r.y < 0 || r.x >= f.w || r.y >= f.h || !r.heat.is_finite() || !r.fuel.is_finite()) { return Err(format!("{r:?}")); }
    if let Some(l) = w.lost.iter().find(|l| ![l.at.0, l.at.1, l.at.2, l.v.0, l.v.1, l.v.2, l.t].iter().all(|v| v.is_finite()) || f.tile(l.at.0, l.at.1) == Tile::Void) { return Err(format!("{:?} of {} lies at {:?}", l.figure, l.owner, l.at)); }
    let all = |v: V| v.0.is_finite() && v.1.is_finite() && v.2.is_finite();
    for l in &w.lost {
        let held = l.body.skin.iter().filter(|s| s.held).count() as u32;
        if held != l.body.left || held == 0 { return Err(format!("{:?} that lies there holds {held}, says {}", l.figure, l.body.left)); }
        let Some(s) = &l.shard else { continue };
        if !all(l.spin) || !s.mass.is_finite() || s.mass <= 0. || ![s.turn.0, s.turn.1, s.turn.2].iter().all(|v| all(*v) && (v.len() - 1.).abs() < 0.01) || !l.parts.iter().all(|p| all(p.at)) { return Err(format!("a piece of {:?} is out of shape: at {:?} going {:?} turning {:?}, it weighs {}", l.figure, l.at, l.v, l.spin, s.mass)); }
        // A shard's height is relative to the walking surface. Heaps can bury it without
        // moving either the shard or the room, so count from the bare floor at both ends.
        let V(x, y, z) = l.at;
        let above = z + f.heaps.over(f.idx(x, y), x - x.floor(), y - y.floor());
        if !(-1. ..=8.).contains(&above) { return Err(format!("a piece of {:?} is out of the room: at {:?}, {above} above the bare floor", l.figure, l.at)); }
        if l.rests && !f.tile(l.at.0, l.at.1).open() { return Err(format!("a piece of {:?} lies in a wall: at {:?}", l.figure, l.at)); }
    }
    for r in &w.building.rests { for i in [match r.load { crate::support::Load::Hangs(i) => Some(i), _ => None }, match r.on { crate::support::On::Thing(i) => Some(i), _ => None }].into_iter().flatten() { if i >= f.things.len() { return Err(format!("{r:?}, and there is no such thing")); } } }
    if let Some(s) = w.stores.iter().find(|s| s.gate >= f.things.len() || !s.left.is_finite() || s.left < -0.01) { return Err(format!("{s:?}")); }
    for (k, p) in w.props.iter().enumerate() { if p.thing >= f.things.len() || w.props[..k].iter().any(|o| o.thing == p.thing) { return Err(format!("two bodies for thing {}, or no such thing", p.thing)); } }
    for (k, l) in w.building.leaves.iter().enumerate() { if l.door >= f.doors.len() || w.building.leaves[..k].iter().any(|o| o.door == l.door) { return Err(format!("two leaves in doorway {}, or no such door", l.door)); } }
    for (k, m) in w.mobs.iter().enumerate() { if w.mobs[..k].iter().any(|o| o.id == m.id) { return Err(format!("two creatures are {}", m.id)); } }
    Ok(())
}

/// How many there are of everything that is kept in a list, and the most there may ever be, however long a floor lasts.
/// What breaks between steps, or late in one, waits for the next step to make room for it: hence a few more pieces than `MOST`.
pub fn sizes(w: &World) -> Vec<(&'static str, usize, usize)> {
    use crate::tuning::{building::*, ether::*, growth::*, wet::*};
    let (f, s, b, p, tiles) = (&w.floor, &w.sim, &w.building, &w.player, w.floor.tiles.len());
    vec![
        ("things", f.things.len(), 1200), ("tiles opened", f.opened.len(), 600), ("grains", w.grains.len(), GRAINS_MAX), ("fires", w.fires.len(), FIRES_MAX), ("props", w.props.len(), f.things.len()),
        ("lost", w.lost.iter().filter(|l| l.shard.is_none()).count(), 64), ("broken off", w.lost.iter().filter(|l| l.shard.is_some() && l.goods().is_none()).count(), shards::MOST + 8), ("goods on the move", w.lost.iter().filter(|l| l.goods().is_some()).count(), f.things.len()), ("felled", s.felled.len(), f.things.len()), ("stumps", s.stumps.len(), f.things.len()), ("rests", b.rests.len(), f.things.len()), ("stores", w.stores.len(), f.things.len()), ("footprints", w.tread.prints.len(), 96), ("traces", w.traces.cells.len(), (w.traces.w * w.traces.h) as usize), ("mobs", w.mobs.len(), 400), ("lights", w.lights.len(), 400), ("pools", w.pools.runs, POOLS_MAX), ("heaps", w.pools.cells.len() - w.pools.runs, crate::tuning::heaps::HEAPS_MAX), ("growth", w.growth.cells.len(), GROWTH_MAX.larger(POOLS_MAX)),
        ("marked walls", b.marked.len(), MARKED_MAX), ("chips in a wall", b.marked.iter().map(|m| m.chips.len()).max().unwrap_or(0), CHIPS_MAX), ("weak walls", b.weak.len(), 200), ("falls", b.falls.len(), f.things.len() + tiles), ("leaves", b.leaves.len(), f.doors.len()),
        ("weapons", p.weapons.len(), crate::data::Weapon::ALL.len()), ("relics", p.relics.len(), crate::data::Relic::ALL.len()), ("known", p.known.len(), crate::data::Item::ALL.len()), ("deeds", w.deeds.len(), crate::data::Deed::ALL.len()),
        ("noises", s.noises.len(), 400), ("wards", s.wards.len(), 4), ("pieces", s.pieces.len(), 400), ("doused", s.doused.len(), 400), ("sparks", s.sparks.len(), 400), ("caps", s.caps.len(), f.things.len()), ("rot", s.rot.len(), tiles * 16),
        ("glows", s.glows.len(), tiles), ("bitten", s.bitten.len(), 400), ("gaps", s.gaps.len(), 200), ("iced", s.iced.len(), f.doors.len()), ("jolts", s.jolts.len(), 400), ("lying", w.lying.len(), f.things.len()),
        ("grains in one maw", w.mobs.iter().map(|m| m.maw.len()).max().unwrap_or(0), GRAINS_MAX),
    ]
}
/// Nothing has grown past what is stated for it.
pub fn room(w: &World) -> Result<(), String> { match sizes(w).into_iter().find(|s| s.1 > s.2) { Some((what, n, most)) => {
        let mut kinds: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
        if what == "mobs" { for m in &w.mobs { let k = kinds.entry(format!("{:?}", m.kind)).or_default(); if m.gone || m.mode == Mode::Dead { k.1 += 1 } else { k.0 += 1 } } }
        Err(format!("{what} grow without end: {n} of at most {most}, living and dead {kinds:?}"))
    } None => Ok(()) } }

struct Sum(u64);
impl Sum {
    fn n(&mut self, v: u64) { self.0 = (self.0 ^ v).wrapping_mul(0x100_0000_01b3).rotate_left(23); }
    fn f(&mut self, v: &[f32]) { for v in v { self.n(v.to_bits() as u64); } }
    fn body(&mut self, b: &crate::ether::Body) { for s in &b.skin { self.n((s.stuff as u64) << 32 | (s.held as u64) << 40 | (s.heat as u64) << 48 | (s.frail as u64) << 56 | s.worth.to_bits() as u64); } self.n((b.left as u64) << 32 | b.worn as u64); self.n((b.hot as u64) << 32 | b.warm as u64); self.f(&[b.leak, b.spent, b.roast]); self.n(b.rev as u64); }
    fn grain(&mut self, g: &crate::ether::Grain) { self.f(&[g.x, g.y, g.h, g.vx, g.vy, g.vh, g.heat, g.t, g.worth]); self.n(g.stuff as u64 | (g.mind as u64) << 8 | (g.pinned as u64) << 16 | (g.iron as u64) << 17 | (g.claimed() as u64) << 18); }
}
impl Write for Sum { fn write_str(&mut self, s: &str) -> std::fmt::Result { for b in s.bytes() { self.0 = (self.0 ^ b as u64).wrapping_mul(0x100_0000_01b3); } Ok(()) } }

/// A number for every part of the world that decides how it goes on: two that agree in all of them will go on alike. Not in
/// it: what has been told (`events`), what is written down (`why`), and what is only room to work in.
pub fn sums(w: &World) -> Vec<(&'static str, u64)> {
    let part = |name: &'static str, go: &dyn Fn(&mut Sum)| { let mut s = Sum(0xcbf2_9ce4_8422_2325); go(&mut s); (name, s.0) };
    let s = &w.sim;
    vec![
        part("run", &|h| { let _ = write!(h, "{:?}", (w.seed, w.cycle, w.delver, w.depth, w.phase, w.phase_t, w.time, w.dwell, &w.met, w.alarm, w.heat)); let _ = write!(h, "{:?}", (w.warden_says, w.toll, &w.prompt, &w.notice, w.notice_at, w.mapped, &w.lore, &w.stats, w.ended_by, &w.deeds)); }),
        part("dice", &|h| { let _ = write!(h, "{:?}", s.rng); }),
        part("player", &|h| { let p = Player { gear: Default::default(), ..w.player.clone() }; let _ = write!(h, "{p:?}{:?}{}{:?}", w.player.gear.dull, w.player.gear.cracked, w.player.gear.bound); if let Some((f, b)) = &w.player.gear.plates { h.n(*f as u64); h.body(b); } }),
        part("creatures", &|h| for m in &w.mobs { let _ = write!(h, "{:?}", Mob { body: Default::default(), maw: vec![], ..m.clone() }); h.body(&m.body); for g in &m.maw { h.grain(g); } }),
        part("floor", &|h| { let _ = write!(h, "{:?}", w.floor); }),
        part("building", &|h| { let b = &w.building; let _ = write!(h, "{:?}{:?}{:?}{:?}{}", b.marked, b.weak, b.falls, b.rests, b.leaf_rev); for l in &b.leaves { h.n(l.door as u64); h.body(&l.body); } }),
        part("furniture", &|h| for p in &w.props { h.n(p.thing as u64); h.f(&[p.left, p.hole.0, p.hole.1, p.sunk]); h.body(&p.body); }),
        part("lost", &|h| for l in &w.lost { h.n((l.id as u64) << 32 | l.owner as u64); h.f(&[l.at.0, l.at.1, l.at.2, l.v.0, l.v.1, l.v.2, l.spin.0, l.spin.1, l.spin.2, l.t]); h.n(l.rests as u64); for p in &l.parts { h.f(&[p.at.0, p.at.1, p.at.2, p.turn.0.0, p.turn.0.1, p.turn.0.2, p.turn.1.0, p.turn.1.1, p.turn.1.2]); } if let Some(s) = &l.shard { h.f(&[s.mass]); h.n(s.rooted as u64); } h.body(&l.body); }),
        part("grains", &|h| for g in &w.grains { h.grain(g); }),
        part("fires", &|h| for f in &w.fires { h.n((f.x as u64) << 32 | f.y as u64); h.f(&[f.heat, f.fuel]); }),
        part("wet", &|h| for c in w.pools.cells.iter().chain(&w.growth.cells) { h.n((c.at as u64) << 8 | c.stuff as u64); h.f(&[c.deep, c.warm]); if let Some(u) = c.under { h.n(u.0 as u64); h.f(&[u.1]); } }),
        part("stores and secrets", &|h| { let _ = write!(h, "{:?}{:?}", w.stores, w.secrets); }),
        part("the arena, the memory and the Crown", &|h| { let _ = write!(h, "{:?}{:?}{:?}", w.arena, w.memory, w.boss); }),
        part("what is private", &|h| {
            for v in [&s.walk, &s.thru, &s.shun, &s.deaf] { for b in v { h.n(*b as u64); } }
            let _ = write!(h, "{:?}", (s.dirty, s.rev, s.player_key, s.target_key, s.stride, s.loud_at, s.struck, s.still, s.lamp_for, &s.wards, s.bought, s.heat_band));
            let _ = write!(h, "{:?}", (s.lab, s.books_used, s.draft_at, s.next_id, s.plate_under, &s.door_shut_at, s.beat_t, s.same_side, s.lure_key, s.nest_rev, s.lore_seed, &s.checkpoint));
            let _ = write!(h, "{:?}", (s.pitch, s.swing_tilt, s.stolen, s.pulled, s.told_husk, s.edge, s.told_dull, &s.doused, &s.sparks, s.hiss_at, s.frost_at, s.beat));
            let _ = write!(h, "{:?}", (s.sink, s.errand_key, &s.caps, &s.rot, &s.glows, &s.bitten, s.wild, &s.owing[..], &s.gaps, &s.iced, &s.jolts, &s.salvaging));
            let _ = write!(h, "{:?}", w.lying);
            let m = &s.warden;
            let _ = write!(h, "{:?}", (m.lured_until, m.scent_at, m.learned, m.wounds, m.back_at, m.beat_at, m.search, m.kept_out, m.braced_until, m.bit_until));
            let _ = write!(h, "{:?}", s.felled);
            for n in &s.noises { h.f(&[n.x, n.y, n.r]); }
            h.n(s.pieces.len() as u64);
            for k in &s.heaps { h.n(*k as u64); }
        }),
    ]
}
/// The first part in which two worlds are not the same.
pub fn differs(a: &World, b: &World) -> Option<&'static str> { sums(a).iter().zip(sums(b)).find(|(a, b)| **a != *b).map(|k| k.0.0) }

#[test]
fn a_heap_can_bury_a_block_but_not_move_the_room() {
    use gem_matter::{Figure, Stuff};
    let mut w = World::lab(5);
    w.floor.ceil.fill(6.);
    let k = w.block_falls(Figure::Block, V(9.5, 6.5, 0.), 0., Stuff::Stone, |_| true, V::default(), V::default()).unwrap();
    let V(x, y, before) = w.lost[k].at;
    let at = w.pools.cell(x, y) as i32;
    for b in -1..=1 { for a in -1..=1 { w.heap_comes((at + b * w.pools.w + a) as u32, Stuff::Earth, 2., 0.); } }
    w.mounds_lie();
    let heap = w.floor.ground_at(x, y) - w.floor.bare_at(x, y);
    assert!(w.lost[k].at.2 < -1. && (w.lost[k].at.2 + heap - before).abs() < 0.001);
    places(&w).unwrap();
    for above in [-1.01, 8.01] {
        w.lost[k].at.2 = above - heap;
        assert!(places(&w).unwrap_err().contains("out of the room"));
    }
}
