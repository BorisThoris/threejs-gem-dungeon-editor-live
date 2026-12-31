//! What a player does with matter: edges, coats, powers, mending, plates. Nothing here knows a creature or a stuff by name:
//! what an edge is worth comes from its row (`Stuff::hone`), what a power would do from what is there.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::{Errand, Habits, Piece};
use crate::craft::coats;
use crate::ether::{Mind, parts};
use crate::map::*;
use crate::nav::{clear, ray};
use crate::powers::Power;
use crate::props::stance;
use crate::state::*;
use crate::tuning::craft::*;
use crate::tuning::*;
use gem_matter::bank::{Hone, sears};
use gem_matter::{Figure, Stuff, anatomy, laws::lights, plan};
use std::f32::consts::{PI, TAU};

/// What an errand of `Bind`'s is about, by its id: furniture and loose grains come after the things to bind at.
const BREAKS: u32 = 1 << 20;
const GRAINS: u32 = 1 << 21;
/// How much better an edge has to be than what is on the blade.
const BETTER: f32 = 1.08;

#[derive(Clone, Default)]
pub struct Work {
    /// The errand it stands at and since when, and when it last stood there.
    at: Option<(Piece, u32, f32, f32)>,
    pressed: f32, bound: f32, looked: u32,
    cast: Option<Cast>,
    /// Powers that did their work or found nothing, on what, and until when that is left alone.
    spent: Vec<(Power, u32, f32)>,
    /// What furniture is made of, counted once.
    made: Vec<(Figure, Vec<(Stuff, usize)>)>,
}

/// Where a power is turned.
#[derive(Clone, Copy, Debug)]
enum Look { Floor(f32, f32), Mob(u32), /// That way, at that pitch.
    Way(f32, f32) }
#[derive(Clone, Copy, Debug)]
struct Want { power: Power, look: Look, /// To know it again by.
    id: u32, /// How long it is left alone afterwards.
    rest: f32 }
/// The button is being worked: first until the right power is to hand, then the tap.
#[derive(Clone, Copy, Debug)]
struct Cast { power: Power, /// None when it only wants the power to hand.
    want: Option<Want>, since: f32, down: bool, tap: u8, had: f32 }

fn far(w: &World, x: f32, y: f32) -> f32 { (x - w.player.x).hypotenuse(y - w.player.y) }
fn toward(w: &World, x: f32, y: f32) -> f32 { (y - w.player.y).arctangent2(x - w.player.x) }
/// The pitch that looks at the floor so far off.
fn down(d: f32) -> f32 { -((EYE_H - 0.1) / d.larger(0.1)).arctangent().smaller(1.28) }
fn sees(w: &World, x: f32, y: f32) -> bool { clear(&w.floor, w.player.x, w.player.y, x, y, false) }
fn lives(m: &Mob) -> bool { !m.gone && m.mode != Mode::Dead && m.fightable() }
fn hunts(m: &Mob) -> bool { lives(m) && matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack) }
fn blows(w: &World, m: &Mob) -> i32 { (m.hp + w.player.weapon.info().damage - 1) / w.player.weapon.info().damage.max(1) }
/// Nobody is after the player, and nothing else presses.
fn calm(w: &World, r: f32) -> bool { w.boss.is_none() && w.arena.is_none() && w.heat < 6. && !w.mobs.iter().any(|m| (hunts(m) || m.kind == MobKind::Reaper && !m.gone) && far(w, m.x, m.y) < r) }
fn armoured(m: &Mob) -> bool { m.armour() > 0.3 || anatomy(m.figure()).hard }
/// How far along that line a place is, if it is ahead and no more than `wide` to one side of it.
fn along(w: &World, a: f32, x: f32, y: f32, wide: f32) -> Option<f32> {
    let (dx, dy, (s, c)) = (x - w.player.x, y - w.player.y, a.sine_cosine());
    let k = dx * c + dy * s;
    (k > 0. && k < POWER_REACH + 0.5 && (dx * s - dy * c).abs() < wide).then_some(k)
}

// ------------------------------------------------------------ what an edge is worth
/// The share of those who may yet be met that wear plate or are hard all through.
fn plated(w: &World) -> f32 {
    let (mut n, mut hard) = (1., 0.25);
    for m in w.mobs.iter().filter(|m| lives(m) && parts(m.kind) && m.max_hp > 1) { let k = if hunts(m) || far(w, m.x, m.y) < 12. { 3. } else { 1. }; n += k; if armoured(m) { hard += k; } }
    hard / n
}
/// Harm in a second with that on the blade in hand, or with its own iron as it is, against `plate` of plate and the rest bare.
fn worth(w: &World, h: Option<&Hone>, plate: f32) -> f32 {
    let (i, iron) = (w.player.weapon.info(), Stuff::Iron.row());
    let (bite, cuts, heft) = h.map_or((w.player.gear.keen(w.player.weapon), 0, 1.), |h| (h.bite, h.cuts, h.heft));
    let soft = (i.damage + cuts) as f32 / crate::tuning::arms::between(i.windup, i.recovery, crate::tuning::arms::drawn_back(w.player.weapon), heft);
    let through = match h { Some(h) if h.blunt => iron.ball, Some(h) if h.shatters => iron.edge, _ => iron.edge / bite }.larger(1.);
    1. / ((1. - plate) / soft + plate * through / soft)
}
fn on(w: &World) -> Option<crate::craft::Edge> { w.player.gear.bound.edges[w.player.weapon as usize] }
/// What is on the blade is worth, counting an edge that is nearly gone as gone.
fn now(w: &World, plate: f32) -> f32 { worth(w, on(w).filter(|e| e.left > EDGE_TAKES / 4).and_then(|e| e.stuff.hone()), plate) }
/// There is enough of it for a whole edge, with what is left of one on the blade.
fn enough(w: &World, s: Stuff) -> bool { w.to_hand(s) >= EDGE_TAKES }
/// The stuffs that would be better than what is on the blade, best first.
fn better(w: &World) -> Vec<(Stuff, f32)> {
    let plate = plated(w);
    let had = now(w, plate) * BETTER;
    let mut v: Vec<(Stuff, f32)> = Stuff::ALL.into_iter().filter_map(|s| Some((s, worth(w, Some(s.hone()?), plate)))).filter(|s| s.1 > had).collect();
    v.sort_by(|a, b| b.1.against(&a.1));
    v
}
/// What to bind now, out of what is there.
fn wants(w: &World) -> Option<Stuff> { if w.player.weapon.info().balls > 0 { return None; } better(w).into_iter().map(|s| s.0).find(|s| enough(w, *s)) }
/// Whether the wanted edge can be put on there. Coals take a bare blade, and only what comes first.
fn binds(w: &World, t: &Thing, want: Stuff) -> bool {
    !t.gone && match t.kind { ThingKind::Anvil => true, ThingKind::Forge => t.on, ThingKind::Brazier => t.on && on(w).is_none() && w.mending().is_none_or(|m| w.player.ether < m.1 as f32) && w.bindable().is_some_and(|s| s == want || { let p = plated(w); worth(w, s.hone(), p) > now(w, p) * BETTER }), _ => false }
}

impl Work {
    fn holds(&mut self, f: Figure, s: Stuff) -> usize {
        if !self.made.iter().any(|m| m.0 == f) {
            let mut n = vec![];
            for p in &plan(f).slots { if p.stuff.hone().is_some() { match n.iter_mut().find(|k: &&mut (Stuff, usize)| k.0 == p.stuff) { Some(k) => k.1 += 1, None => n.push((p.stuff, 1)) } } }
            self.made.push((f, n));
        }
        self.made.iter().find(|m| m.0 == f).and_then(|m| m.1.iter().find(|k| k.0 == s)).map_or(0, |k| k.1)
    }
    fn left_alone(&self, w: &World, p: Power, id: u32) -> bool { self.spent.iter().any(|s| (s.0, s.1) == (p, id) && s.2 > w.time) }
}

// ------------------------------------------------------------ where to go
pub(super) fn errands(h: &mut Habits, w: &World, out: &mut Vec<Errand>) {
    if !calm(w, 7.) { return; }
    let p = &w.player;
    let coals = |t: &&Thing| !t.gone && t.kind == ThingKind::Brazier && t.on;
    if h.has(Piece::Whet) && let Some((_, cost)) = w.mending() && p.ether >= cost as f32 {
        let dull = p.gear.dull.iter().copied().fold(0., Alike::larger);
        let steps = 10 + (dull * 24.) as u16 + if p.gear.cracked { 6 } else { 0 };
        for t in w.floor.things.iter().filter(coals) { out.push(Errand { piece: Piece::Whet, id: t.id as u32, x: t.x, y: t.y, near: 1.3, far: steps, worth: 3 }); }
    }
    if h.has(Piece::Suit) {
        let mine = p.gear.armour();
        for l in w.lost.iter().filter(|l| l.suit.is_some() && l.rests) {
            let his = l.body.worn as f32 / l.body.clad.max(1) as f32;
            // Another's cut means taking off what one has.
            if match &p.gear.plates { None => his > 0.2, Some((f, _)) if *f == l.figure => mine < 0.9, _ => his > mine + 0.25 } { out.push(Errand { piece: Piece::Suit, id: l.id, x: l.at.0, y: l.at.1, near: 0.9, far: 8 + (20. * (1. - mine)) as u16, worth: 4 }); }
        }
    }
    if h.has(Piece::Body) {
        let mould = w.moulds().is_some_and(|m| m.3);
        for t in w.floor.things.iter().filter(|t| !t.gone && (t.kind == ThingKind::Forge && t.on && mould || t.kind == ThingKind::Bench && w.slab_open())) { out.push(Errand { piece: Piece::Body, id: t.id as u32, x: t.x, y: t.y, near: 1.2, far: 30, worth: 6 }); }
    }
    if h.has(Piece::Bind) { bind_errands(h, w, out); }
    if h.has(Piece::Dip) && p.weapon.info().balls == 0 && p.gear.bound.coats[p.weapon as usize].is_none() && p.blade_lit_until <= w.time && calm(w, 10.) {
        // The deepest cell of each tile that has enough of it.
        let mut best: Vec<(u32, f32, f32, f32)> = vec![];
        for c in w.pools.cells.iter().filter(|c| coats(c.stuff) && dips(w, c.stuff, h.has(Piece::Torch))) {
            let (x, y) = w.pools.spot(c.at);
            if far(w, x, y) > 8. { continue; }
            let id = w.floor.idx(x, y) as u32;
            match best.iter_mut().find(|b| b.0 == id) { Some(b) if b.3 >= c.deep => {} Some(b) => *b = (id, x, y, c.deep), None => best.push((id, x, y, c.deep)) }
        }
        best.retain(|b| { let s = w.pools.at(b.1, b.2).map(|p| p.0); w.pools.on(b.1 as i32, b.2 as i32, |o| Some(o) == s) >= DIP_TAKES * 1.5 && !w.fires.iter().any(|f| (f.x as f32 + 0.5 - b.1).hypotenuse(f.y as f32 + 0.5 - b.2) < 2.5) });
        best.sort_by(|a, b| far(w, a.1, a.2).against(&far(w, b.1, b.2)).then(a.0.cmp(&b.0)));
        for b in best.into_iter().take(4) { out.push(Errand { piece: Piece::Dip, id: b.0, x: b.1, y: b.2, near: 1.5, far: 7, worth: 2 }); }
    }
}
/// Whether a blade wet with it would do any good: what eats iron is for those who wear it, and what burns wants a spark, off iron or from a player who carries fire about.
fn dips(w: &World, s: Stuff, torch: bool) -> bool { w.mobs.iter().any(|m| lives(m) && m.armour() > 0.3 && far(w, m.x, m.y) < 16.) || torch && lights(s) }

fn bind_errands(h: &mut Habits, w: &World, out: &mut Vec<Errand>) {
    let p = &w.player;
    if p.weapon.info().balls > 0 || w.time < h.work.bound { return; }
    if let Some(s) = wants(w) {
        let gain = { let k = plated(w); worth(w, s.hone(), k) / now(w, k) - 1. };
        for t in w.floor.things.iter().filter(|t| binds(w, t, s)) { out.push(Errand { piece: Piece::Bind, id: t.id as u32, x: t.x, y: t.y, near: 1.3, far: 10 + (gain * 20.).smaller(20.) as u16, worth: 3 }); }
        return;
    }
    // Not enough of anything: what would do, and whatever mends plates that have holes in them.
    let mut seek: Vec<Stuff> = better(w).into_iter().map(|s| s.0).collect();
    if h.has(Piece::Mend) && p.gear.armour() < 0.9 && let Some(s) = plates_of(w) && !seek.contains(&s) { seek.push(s); }
    seek.retain(|s| p.craft.store.of(*s) < EDGE_TAKES);
    if seek.is_empty() { return; }
    // Loose grains of it, where most of them lie.
    let mut heaps: Vec<(u32, u32)> = vec![];
    for g in w.grains.iter().filter(|g| g.mind != Mind::Reel && g.mind != Mind::Fly && !g.claimed() && g.heat <= 0.8 && seek.contains(&g.stuff)) {
        if far(w, g.x, g.y) > 8. { continue; }
        let id = w.floor.idx(g.x, g.y) as u32;
        match heaps.iter_mut().find(|k| k.0 == id) { Some(k) => k.1 += 1, None => heaps.push((id, 1)) }
    }
    heaps.retain(|k| k.1 >= 40);
    heaps.sort_by_key(|k| (std::cmp::Reverse(k.1), k.0));
    for (id, _) in heaps.into_iter().take(3) { let (x, y) = ((id as i32 % w.floor.w) as f32 + 0.5, (id as i32 / w.floor.w) as f32 + 0.5); out.push(Errand { piece: Piece::Bind, id: GRAINS + id, x, y, near: 2.4, far: 6, worth: 3 }); }
    // Furniture on the way. Not with fire on the blade, or beside any: it cannot be seen what is in it.
    if p.blade_lit_until > w.time { return; }
    for t in w.floor.things.iter().filter(|t| !t.gone && is_breakable(t.kind) && far(w, t.x, t.y) < 6.) {
        let Some((f, _)) = stance(t) else { continue };
        if !seek.iter().any(|s| h.work.holds(f, *s) as u16 >= EDGE_TAKES) || w.fires.iter().any(|f| (f.x as f32 + 0.5 - t.x).hypotenuse(f.y as f32 + 0.5 - t.y) < 3.) { continue; }
        out.push(Errand { piece: Piece::Bind, id: BREAKS + t.id as u32, x: t.x, y: t.y, near: 1.5, far: 5, worth: 2 });
    }
}

// ------------------------------------------------------------ what to do there
pub(super) fn arrived(h: &mut Habits, w: &World, e: &Errand, i: &mut Input) {
    // How long it has been here, all in all.
    let since = match h.work.at { Some((p, id, since, last)) if (p, id) == (e.piece, e.id) && w.time - last < 1. => since, _ => w.time };
    h.work.at = Some((e.piece, e.id, since, w.time));
    let (long, rest) = match (e.piece, e.id) { (Piece::Bind, id) if id >= GRAINS => (2.5, 25.), (Piece::Bind, id) if id >= BREAKS => (10., 90.), (Piece::Dip, _) => (3., 60.), _ => (4., 45.) };
    if w.time - since > long { h.work.at = None; return h.tire(e.piece, e.id, w, rest); }
    // Somebody is being hit.
    if i.attack || i.kick { return; }
    let p = &w.player;
    i.aim = Some(toward(w, e.x, e.y));
    match e.piece {
        Piece::Whet => press(h, w, e, "Mend", i),
        Piece::Body => {
            // Off a slab, the first that there is; it goes in the arm if it can.
            if let Some((x, y)) = (0..3).find(|k| w.slab.heaps[*k].is_some()).and_then(|k| w.slab_spot(k)).filter(|_| w.slab.thing == Some(e.id as usize)) { i.aim = Some(toward(w, x, y)); i.pitch = -0.3; press(h, w, e, "Take", i); }
            else { press(h, w, e, if w.player.limbs.of(crate::limbs::Place::Legs).is_some() { "Fill" } else { "Put" }, i); }
        }
        Piece::Suit => { step_up(w, e, 0.5, i); press(h, w, e, "P", i); }
        Piece::Dip => {
            if p.gear.bound.coats[p.weapon as usize].is_some() { return; }
            let d = far(w, e.x, e.y);
            // Not from right on top of it, and near enough for the blade in hand.
            if d < 0.5 { (i.mx, i.my) = ((p.x - e.x) * 2., (p.y - e.y) * 2.); }
            i.pitch = down(d.larger(0.4));
            i.attack = w.time >= p.ready_at;
        }
        _ if e.id >= GRAINS => {}
        _ if e.id >= BREAKS => {
            if w.floor.things[(e.id - BREAKS) as usize].gone { return; }
            i.pitch = -0.4;
            i.attack = w.time >= p.ready_at;
        }
        _ => {
            // Each use brings the next stuff round, until it is the one.
            if h.work.bound > w.time { return; }
            let Some(t) = w.floor.things.get(e.id as usize) else { return };
            match wants(w) { Some(s) if binds(w, t, s) => press(h, w, e, "Bind", i), _ if on(w).is_some() => h.work.bound = w.time + 20., _ => {} }
        }
    }
}
/// Uses what the errand is about, and nothing else that happens to be nearer.
fn press(h: &mut Habits, w: &World, e: &Errand, word: &str, i: &mut Input) {
    if w.time < h.work.pressed + 0.25 { return; }
    if w.prompt.as_ref().is_some_and(|q| q.ok && (q.x - e.x).hypotenuse(q.y - e.y) < 0.3 && q.text.starts_with(word)) { i.use_ = true; h.work.pressed = w.time; }
}
fn step_up(w: &World, e: &Errand, near: f32, i: &mut Input) { let d = far(w, e.x, e.y); if d > near { (i.mx, i.my) = ((e.x - w.player.x) / d * 0.6, (e.y - w.player.y) / d * 0.6); } }

// ------------------------------------------------------------ the powers
pub(super) fn reflex(h: &mut Habits, w: &World, i: &mut Input) {
    if !(h.has(Piece::Set) || h.has(Piece::Draw) || h.has(Piece::Mend)) || w.boss.is_some() { h.work.cast = None; return; }
    if let Some(c) = h.work.cast.take() { h.work.cast = go_on(h, w, c, i); return; }
    h.work.looked = h.work.looked.wrapping_add(1);
    // Twenty times a second is as quick as anybody looks round.
    if !h.work.looked.is_multiple_of(3) { return; }
    h.work.spent.retain(|s| s.2 > w.time);
    let want = [Piece::Set, Piece::Draw, Piece::Mend].into_iter().filter(|k| h.has(*k)).find_map(|k| match k { Piece::Set => set(h, w, i), Piece::Draw => draw(h, w), _ => mend(h, w) });
    // With nothing to do, the one that is needed in a hurry is kept to hand.
    let rest = if h.has(Piece::Set) { Power::Set } else if h.has(Piece::Draw) { Power::Draw } else { Power::Mend };
    let power = want.map_or(rest, |k| k.power);
    if want.is_none() && (w.player.craft.power == rest || w.player.ether < rest.cost()) { return; }
    let c = Cast { power, want, since: w.time, down: false, tap: 0, had: 0. };
    h.work.cast = go_on(h, w, c, i);
}
fn go_on(h: &mut Habits, w: &World, mut c: Cast, i: &mut Input) -> Option<Cast> {
    let p = &w.player;
    if c.tap == 3 {
        // It cost something, so it did something. Either way it is not done again at once.
        let k = c.want?;
        let did = p.ether < c.had - c.power.cost() * 0.5;
        h.work.spent.push((k.power, k.id, w.time + if did { k.rest } else { 20. }));
        return None;
    }
    if c.tap == 0 && p.craft.power != c.power {
        if w.time - c.since > 4. { return None; }
        (i.power, c.down) = (true, true);
        return Some(c);
    }
    // Let go of it, or the tap is only more of the same.
    if c.down { c.down = false; return c.want.map(|_| c); }
    let k = c.want?;
    let (a, pitch) = match k.look {
        Look::Way(a, pitch) => (a, pitch),
        Look::Floor(x, y) => (toward(w, x, y), down(far(w, x, y))),
        Look::Mob(id) => { let m = w.mobs.iter().find(|m| m.id == id && lives(m) && sees(w, m.x, m.y))?; (toward(w, m.x, m.y), 0.) }
    };
    if p.ether < c.power.cost() { return None; }
    // A blow on its way goes where the eyes are: that first.
    if c.tap == 0 && (p.act == Act::Attack && p.act_t < p.weapon.info().windup || p.act == Act::Kick && p.act_t < kick::WINDUP) { return (w.time - c.since < 4.).then_some(c); }
    (i.aim, i.pitch, i.attack, i.kick) = (Some(a), pitch, false, false);
    c.tap += 1;
    i.power = c.tap < 3;
    c.had = p.ether;
    Some(c)
}
/// Whether there is ether for it. What is nearly a life is kept for that, unless there is no time to think of it.
fn affords(w: &World, k: Power, now: bool) -> bool { let p = &w.player; p.ether >= k.cost() && (now || p.lives >= p.max_lives || p.ether < 70.) }
/// Places that burn or sear, near enough to matter.
fn bad(w: &World, r: f32) -> Vec<(f32, f32)> {
    let mut v: Vec<(f32, f32)> = w.fires.iter().filter(|f| f.fuel > 0.5 || f.heat > 0.6).map(|f| (f.x as f32 + 0.5, f.y as f32 + 0.5)).collect();
    v.extend(w.pools.cells.iter().filter(|c| sears(c.stuff)).map(|c| w.pools.spot(c.at)));
    v.retain(|p| far(w, p.0, p.1) < r);
    v
}
/// A door that is only shut, that way.
fn door(w: &World, a: f32) -> Option<usize> { w.floor.doors.iter().position(|d| { let c = d.center(); d.kind == DoorKind::Door && !d.locked && !d.broken && !d.barred && d.open < 0.5 && along(w, a, c.0, c.1, 1.1).is_some() }) }
/// Somebody on foot and hard to be rid of, after the player or looking for them, with this place between him and the player.
fn behind(w: &World, c: (f32, f32)) -> bool {
    let (a, d) = ((w.player.x - c.0, w.player.y - c.1), far(w, c.0, c.1));
    d > 1.4 && d < 5. && w.mobs.iter().any(|m| (hunts(m) || lives(m) && m.mode == Mode::Seek) && m.walks() && blows(w, m) > 2 && { let b = (m.x - c.0, m.y - c.1); b.0.hypotenuse(b.1) < 6. && a.0 * b.0 + a.1 * b.1 < 0. })
        && !w.mobs.iter().any(|m| m.walks() && !m.gone && (m.x - c.0).hypotenuse(m.y - c.1) < 0.9)
}

fn set(h: &Habits, w: &World, i: &Input) -> Option<Want> {
    let (p, power) = (&w.player, Power::Set);
    if p.ether < power.cost() { return None; }
    let ok = |id: u32| !h.work.left_alone(w, power, id);
    let want = |look, id, rest| Some(Want { power, look, id, rest });
    // A fuse nobody will outrun. One that was laid for the Keeper is left to do its work.
    for t in w.floor.things.iter().filter(|t| !t.gone && t.kind == ThingKind::Bomb && t.on && t.t < 0.8) {
        let id = t.id as u32;
        if far(w, t.x, t.y) < BOMB_RADIUS && sees(w, t.x, t.y) && ok(id) && !w.mobs.iter().any(|m| m.kind == MobKind::Keeper && m.mode != Mode::Kneel && (m.x - t.x).hypotenuse(m.y - t.y) < BOMB_RADIUS + 1.) { return want(Look::Floor(t.x, t.y), id, 5.); }
    }
    // Fire and slag: at the player's feet, or across the way.
    let hot = bad(w, 3.);
    if !hot.is_empty() {
        let go = i.mx.hypotenuse(i.my);
        let ahead = |q: &(f32, f32)| go > 0.1 && { let (dx, dy, c, s) = (q.0 - p.x, q.1 - p.y, i.mx / go, i.my / go); let k = dx * c + dy * s; k > 0. && k < 2.6 && (dx * s - dy * c).abs() < 0.7 };
        let close = hot.iter().filter(|q| far(w, q.0, q.1) < 1.1).min_by(|a, b| far(w, a.0, a.1).against(&far(w, b.0, b.1)));
        let spot = close.or_else(|| hot.iter().filter(|q| ahead(q)).min_by(|a, b| far(w, a.0, a.1).against(&far(w, b.0, b.1))));
        if let Some(q) = spot && sees(w, q.0, q.1) && affords(w, power, close.is_some()) && door(w, toward(w, q.0, q.1)).is_none() {
            let id = w.floor.idx(q.0, q.1) as u32 + BREAKS;
            if ok(id) { return want(Look::Floor(q.0, q.1), id, 3.); }
        }
    }
    // Somebody about to strike who will not be stopped by a blow first, when it would tell; or whose iron is best made brittle before it comes to blows.
    let crowd = w.mobs.iter().filter(|m| hunts(m) && far(w, m.x, m.y) < 3.).count();
    for m in w.mobs.iter().filter(|m| hunts(m) && parts(m.kind) && m.kind != MobKind::Warden && m.h < 1.2 && blows(w, m) > 1) {
        let (d, id) = (far(w, m.x, m.y), GRAINS + m.id);
        let strikes = m.mode == Mode::Windup && d < 2.4 && w.time >= p.safe_until && w.time < p.ready_at && (p.lives <= 2 || crowd > 1);
        let iron = m.armour() > 0.4 && d < 3.5 && affords(w, power, false) && m.body.skin.iter().all(|s| s.frail == 0);
        if (strikes || iron) && ok(id) && sees(w, m.x, m.y) { return want(Look::Mob(m.id), id, if strikes { 4. } else { 15. }); }
    }
    // A door with them behind it.
    for (k, d) in w.floor.doors.iter().enumerate() {
        if d.kind != DoorKind::Door || d.locked || d.broken || d.barred || d.open >= 0.5 || w.iced(k) || !ok(k as u32 + 3 * BREAKS) { continue; }
        let c = d.center();
        if behind(w, c) && affords(w, power, true) { return want(Look::Way(toward(w, c.0, c.1), 0.), k as u32 + 3 * BREAKS, 10.); }
    }
    // Water to wade through with somebody heavy at one's heels.
    let go = i.mx.hypotenuse(i.my);
    if go > 0.1 && p.ether > 50. && ok(u32::MAX) && affords(w, power, false) && w.mobs.iter().any(|m| hunts(m) && m.walks() && blows(w, m) > 2 && far(w, m.x, m.y) < 6.) {
        let at = |k: f32| (p.x + i.mx / go * k, p.y + i.my / go * k);
        let end = at(3.5);
        if (1..=6).filter(|k| { let q = at(*k as f32 * 0.6); w.wades(q.0, q.1) }).count() >= 4 && sees(w, end.0, end.1) { return want(Look::Floor(end.0, end.1), u32::MAX, 10.); }
    }
    None
}

fn draw(h: &Habits, w: &World) -> Option<Want> {
    let (p, power) = (&w.player, Power::Draw);
    if !affords(w, power, false) { return None; }
    let ok = |id: u32| !h.work.left_alone(w, power, id);
    let mut hot: Option<Vec<(f32, f32)>> = None;
    for t in w.floor.things.iter().filter(|t| !t.gone) {
        let use_ = match t.kind { ThingKind::Gem => true, ThingKind::Key => w.floor.doors.iter().any(|d| d.locked), ThingKind::Drop => p.items.len() < p.slots, _ => false };
        let d = far(w, t.x, t.y);
        if !use_ || !(1.3..POWER_REACH - 0.2).contains(&d) || !ok(t.id as u32) || !clear(&w.floor, p.x, p.y, t.x, t.y, true) { continue; }
        // Lifting it shuts whoever is in there in; from out here it does not.
        let trap = t.kind == ThingKind::Gem && w.floor.rooms[t.room].kind == RoomKind::Trap && !w.floor.rooms[t.room].felt && p.room != t.room as i32;
        let hot = hot.get_or_insert_with(|| { let mut v = bad(w, POWER_REACH + 1.); v.extend(w.floor.things.iter().filter(|t| !t.gone && (hurts_feet(t.kind) || t.kind == ThingKind::Plate && t.puzzle == Puzzle::Memory)).map(|t| (t.x, t.y))); v });
        let a = toward(w, t.x, t.y);
        let across = hot.iter().any(|q| along(w, a, q.0, q.1, 0.6).is_some_and(|k| k < d + 0.6))
            || w.mobs.iter().any(|m| m.kind == MobKind::Keeper && m.mode != Mode::Kneel && !m.gone && (m.x - t.x).hypotenuse(m.y - t.y) < 3. && far(w, m.x, m.y) > 3.);
        if trap || across { return Some(Want { power, look: Look::Floor(t.x, t.y), id: t.id as u32, rest: 6. }); }
    }
    // Out of the reach of whoever dropped it.
    for l in w.lost.iter().filter(|l| l.suit.is_none() && l.rests) {
        let d = far(w, l.at.0, l.at.1);
        if !(1.6..POWER_REACH - 0.2).contains(&d) || !ok(GRAINS + l.id) || !sees(w, l.at.0, l.at.1) { continue; }
        if w.mobs.iter().any(|m| m.id == l.owner && lives(m) && blows(w, m) > 1 && { let k = (m.x - l.at.0).hypotenuse(m.y - l.at.1); k > 0.8 && k < d }) { return Some(Want { power, look: Look::Floor(l.at.0, l.at.1), id: GRAINS + l.id, rest: 10. }); }
    }
    // Plates that hang by nothing, before it comes to blows.
    for m in w.mobs.iter().filter(|m| hunts(m) && blows(w, m) > 1 && m.armour() > 0.35) {
        let d = far(w, m.x, m.y);
        if d < 1.3 || d > 5. || !ok(BREAKS + m.id) || !sees(w, m.x, m.y) { continue; }
        if m.body.skin.iter().filter(|s| s.held && s.frail > 0).count() as u32 * 2 > m.body.worn { return Some(Want { power, look: Look::Mob(m.id), id: BREAKS + m.id, rest: 6. }); }
    }
    None
}

/// The stuff most of a thing is made of, of those that are kept: what mending it takes.
fn most(f: Figure) -> Option<Stuff> { let mut n = [0; Stuff::ALL.len()]; for s in &plan(f).slots { if s.stuff.hone().is_some() { n[s.stuff as usize] += 1; } } (0..n.len()).filter(|k| n[*k] > 0).max_by_key(|k| (n[*k], usize::MAX - k)).map(|k| Stuff::ALL[k]) }
/// What the plates on the player are made of.
fn plates_of(w: &World) -> Option<Stuff> { let f = w.player.gear.plates.as_ref()?.0; plan(f).slots.iter().find(|s| s.worn).map(|s| s.stuff) }
fn mend(h: &Habits, w: &World) -> Option<Want> {
    let (p, power) = (&w.player, Power::Mend);
    if p.ether < power.cost() { return None; }
    let ok = |id: u32| !h.work.left_alone(w, power, id);
    // A door hung again shuts, but opens to whoever walks up to it: worth it only for somebody who can freeze it then.
    if h.has(Piece::Set) && p.ether >= power.cost() + Power::Set.cost() {
        for (k, d) in w.floor.doors.iter().enumerate().filter(|(_, d)| d.kind == DoorKind::Door && d.broken) {
            let c = d.center();
            if ok(k as u32) && behind(w, c) && sees(w, c.0, c.1) && most(crate::doors::figure(&w.floor, d)).is_some_and(|s| p.craft.store.of(s) >= MEND_TAKES) { return Some(Want { power, look: Look::Way(toward(w, c.0, c.1), 0.), id: k as u32, rest: 30. }); }
        }
    }
    if !affords(w, power, false) || !ok(BREAKS) || !calm(w, 9.) { return None; }
    let (g, store) = (&p.gear, &p.craft.store);
    // The glass comes first whatever is wanted, and coals do it for less; so where there are any it waits, unless it is the plates that matter.
    let coals = h.has(Piece::Whet) && w.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Brazier && t.on);
    let plates = g.plates.is_some() && g.armour() < 0.67 && plates_of(w).is_some_and(|s| store.of(s) >= MEND_TAKES);
    let edge = g.armour() >= 0.999 || g.plates.is_none();
    let edge = edge && !coals && g.dull[p.weapon as usize] >= crate::tuning::gear::MENDS_AT && store.of(Stuff::Iron) >= MEND_TAKES / 2;
    if !(plates || edge || g.cracked && !coals) { return None; }
    // Whatever is broken that way would be mended first, so some way where nothing is; the shorter the better.
    let hurt: Vec<(f32, f32)> = w.props.iter().filter(|q| (q.body.left as usize) < q.body.skin.len()).map(|q| { let t = &w.floor.things[q.thing]; (t.x, t.y) })
        .chain(w.floor.doors.iter().enumerate().filter(|(k, d)| d.broken || w.building.leaves.iter().any(|l| l.door == *k)).map(|d| d.1.center()))
        .chain(w.floor.opened.iter().map(|k| ((*k as i32 % w.floor.w) as f32 + 0.5, (*k as i32 / w.floor.w) as f32 + 0.5)))
        .chain(w.mobs.iter().filter(|m| lives(m)).map(|m| (m.x, m.y))).filter(|q| far(w, q.0, q.1) < POWER_REACH + 1.).collect();
    let a = (0..16).map(|k| k as f32 * TAU / 16. - PI).filter(|a| !hurt.iter().any(|q| along(w, *a, q.0, q.1, 1.2).is_some())).min_by(|a, b| ray(&w.floor, p.x, p.y, *a, POWER_REACH).against(&ray(&w.floor, p.x, p.y, *b, POWER_REACH)))?;
    Some(Want { power, look: Look::Way(a, -1.2), id: BREAKS, rest: 1. })
}
