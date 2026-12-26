//! A stone that says which way is down. In its room what is loose falls aside and heaps against a wall, a ball's way bends, and it is
//! easier to walk one way than the other. Nobody is thrown back by a blow there: they come towards it. Furniture that is broken
//! is put together again out of its own grains. A blow turns the stone, and the way down with it; when it breaks, all that ends.
//!
//! `weight_at` is the one place that says how weight goes. Whatever else is to pull on things belongs in there, and everybody
//! who falls, flies or walks will know of it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Grain, Mind, Skin, lean};
use crate::lost::Lost;
use crate::map::*;
use crate::props::{stance, stand};
use crate::state::*;
use crate::tuning::adrift::*;
use crate::tuning::DT;
use gem_matter::{Figure, GRAIN, Stuff, plan};
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// How weight goes in one place: aside, in tiles a second faster every second, and how much there is left of what pulls down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Weight { pub x: f32, pub y: f32, pub down: f32 }
impl Weight { /// As it is everywhere else.
    pub const PLAIN: Weight = Weight { x: 0., y: 0., down: 1. }; }

/// One stone, and where it says down is. `woke`: somebody has come in since.
#[derive(Clone, Copy)]
struct Field { thing: usize, room: i32, x: f32, y: f32, to: (f32, f32), woke: bool }
crate::pack::pack!(Field { thing, room, x, y, to, woke });
/// Furniture on its way back: how long it has been waiting or, once `want` is not 0, growing. So many grains are to make it, so
/// many have come, of these stuffs, and `order` is the places they fill, from the feet up.
#[derive(Clone)]
struct Mending { thing: usize, t: f32, want: usize, got: usize, came: Vec<Stuff>, order: Vec<u32> }
crate::pack::pack!(Mending { thing, t, want, got, came, order });
#[derive(Clone, Default)]
pub struct Drift { fields: Vec<Field>, broken: Vec<Mending>, /// How many of the floor's things have been looked at.
    seen: usize }
crate::pack::pack!(Drift { fields, broken, seen });
impl Drift {
    pub(super) fn sane(&self, floor: &Floor) -> bool {
        self.fields.iter().all(|f| floor.things.get(f.thing).is_some_and(|t| t.kind == ThingKind::Lode) && (-1..floor.rooms.len() as i32).contains(&f.room) && [f.x, f.y, f.to.0, f.to.1].iter().all(|v| v.is_finite()))
            && self.seen <= floor.things.len() && self.broken.iter().all(|m| {
                let Some(t) = floor.things.get(m.thing).filter(|t| mends(t.kind)) else { return false };
                let Some((f, _)) = stance(t) else { return false };
                let n = plan(f).slots.len();
                m.t.is_finite() && m.t >= 0. && m.got <= m.want && m.want <= SPLINTERS && (m.want == 0 || m.order.len() == n && m.came.len() == m.got) && m.order.iter().all(|&i| (i as usize) < n)
            })
    }
}
impl Drift {
    pub(super) fn told(&self) -> Vec<f32> {
        let fields = self.fields.iter().flat_map(|s| [s.thing as f32, s.to.0, s.to.1, s.woke as u8 as f32]);
        fields.chain(self.broken.iter().flat_map(|m| [m.thing as f32, m.t, m.want as f32, m.got as f32])).collect()
    }
    /// None nearly everywhere, and that is known at once.
    #[inline]
    fn at(&self, f: &Floor, x: f32, y: f32) -> Option<&Field> {
        if self.fields.is_empty() { return None; }
        self.fields.iter().find(|s| (s.x - x).raised(2) + (s.y - y).raised(2) < FAR * FAR && { let i = f.idx(x, y); f.room_at[i] as i32 == s.room && f.door_at[i] < 0 && f.tiles[i].open() })
    }
}

/// How weight goes here. Ask this and nothing else.
pub fn weight_at(w: &World, x: f32, y: f32) -> Weight { w.drift.at(&w.floor, x, y).map_or(Weight::PLAIN, |s| Weight { x: s.to.0 * ASIDE, y: s.to.1 * ASIDE, down: DOWN }) }
/// What it adds to somebody walking here, as a share of their own speed. It is less than one: anybody can walk against it.
pub(crate) fn leans(d: &Drift, f: &Floor, x: f32, y: f32) -> Option<(f32, f32)> { d.at(f, x, y).map(|s| (s.to.0 * LEAN, s.to.1 * LEAN)) }

/// The stone's own bearing: eight ways, and it swings round to the one it was struck towards.
fn aims(t: &Thing) -> f32 { if t.n > 0 { (t.n - 1) as f32 * FRAC_PI_4 } else { t.face } }
fn between(a: f32, b: f32) -> f32 { (b - a + PI).rem_euclid(TAU) - PI }
/// Comes back when it is broken.
fn mends(k: ThingKind) -> bool { matches!(k, ThingKind::Barrel | ThingKind::Crate | ThingKind::Table) }
/// It has been in pieces before, and what was in it is out.
pub(crate) fn remade(t: &Thing) -> bool { mends(t.kind) && t.state > 0 }
/// Any number, the same for the same two.
fn chance(a: u32, b: u32) -> f32 { let h = (a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0xc2b2_ae35); ((h ^ h >> 15).wrapping_mul(0x27d4_eb2f) >> 16) as f32 / 65536. }

pub(super) fn lay(w: &mut World) { w.drift = Drift::default(); look(w); }
/// Stones that have been set down since it last looked.
fn look(w: &mut World) {
    for i in w.drift.seen..w.floor.things.len() {
        let t = &mut w.floor.things[i];
        if t.kind != ThingKind::Lode || t.gone { continue; }
        t.on = true;
        let (x, y, face) = (t.x, t.y, t.face);
        let room = w.floor.room_of(x, y);
        w.drift.fields.push(Field { thing: i, room, x, y, to: (face.cosine(), face.sine()), woke: false });
    }
    w.drift.seen = w.floor.things.len();
}

pub(super) fn step(w: &mut World) {
    if w.drift.seen != w.floor.things.len() { look(w); }
    if w.drift.fields.is_empty() { return; }
    let mut d = std::mem::take(&mut w.drift);
    d.fields.retain(|s| !w.floor.things[s.thing].gone);
    for s in &mut d.fields {
        let t = &mut w.floor.things[s.thing];
        t.face += between(t.face, aims(t)).clamp(-TURNS * DT, TURNS * DT);
        s.to = (t.face.cosine(), t.face.sine());
        if s.room >= 0 && w.floor.rooms[s.room as usize].visited && w.anybody(|p| (p.x - s.x).hypotenuse(p.y - s.y) < FAR + 4.) { sheds(w, s); }
    }
    d.broken.retain(|m| d.fields.iter().any(|s| s.room == w.floor.things[m.thing].room as i32));
    let mut broken = std::mem::take(&mut d.broken);
    // Whoever asks meanwhile is told how weight goes.
    w.drift = d;
    broken.retain_mut(|m| !w.adrift_mends(m));
    w.drift.broken = broken;
}
/// Dust comes out of the air by itself, so that it is seen which way it falls: much when somebody first comes in, then a little. It
/// is worth nothing, makes no edge, so that nobody can keep it, and is gone again in a while.
fn sheds(w: &mut World, s: &mut Field) {
    let beat = w.sim.beat;
    let n = if !std::mem::replace(&mut s.woke, true) { DUST_FIRST } else { beat.is_multiple_of(DUST_EVERY) as u32 };
    let r = &w.floor.rooms[s.room as usize];
    let (rx, ry, rw, rh) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    for k in 0..n {
        let at = (0..6).map(|j| (rx + chance(beat, k * 16 + j) * rw, ry + chance(beat, k * 16 + j + 8) * rh)).find(|p| airy(s, &w.floor, p.0, p.1));
        let (Some((x, y)), c) = (at, chance(beat, k + 9999)) else { continue };
        w.free(Grain::new(x, y, 0.9 + 1.5 * c, (0., 0., 0.), DUST[(c * 97.) as usize % DUST.len()], Stuff::Ash, Mind::Fly));
    }
}
/// Whether dust may start here: in the stone's room and not inside anything.
fn airy(s: &Field, f: &Floor, x: f32, y: f32) -> bool { let i = f.idx(x, y); f.room_at[i] as i32 == s.room && f.door_at[i] < 0 && f.tiles[i].open() && f.flags[i] & (SOLID | OPAQUE) == 0 && (s.x - x).hypotenuse(s.y - y) < FAR }

/// It turns with every blow, and so many harms' worth of them break it, however blunt the blade has got on it.
pub(super) fn struck(w: &mut World, i: usize, damage: i32, angle: f32) {
    if w.floor.things[i].kind != ThingKind::Lode { return; }
    tilt(w, i, angle);
    let t = &mut w.floor.things[i];
    t.state = t.state.saturating_add(damage.clamp(0, 255) as u8);
    if t.state >= STANDS { w.smash(i); }
}
pub(super) fn shoved(w: &mut World, i: usize, angle: f32) { if w.floor.things[i].kind == ThingKind::Lode { tilt(w, i, angle); } }
/// Down is to be where it was pushed.
fn tilt(w: &mut World, i: usize, angle: f32) {
    let t = &mut w.floor.things[i];
    let k = (angle / FRAC_PI_4).round().rem_euclid(8.);
    if between(aims(t), k * FRAC_PI_4).abs() < 0.01 { return; }
    t.n = k as i32 + 1;
    let (x, y) = (t.x, t.y);
    // What is touched is drawn as it stands from one moment to the next.
    let p = w.unprop(i);
    w.props.push(p);
    w.shards_wake(w.floor.room_of(x, y));
    w.emit(Ev::Tilt, x, y, k * FRAC_PI_4);
}

pub(super) fn broke(w: &mut World, i: usize) {
    if w.drift.fields.is_empty() { return; }
    let t = &mut w.floor.things[i];
    let (x, y, room, kind) = (t.x, t.y, t.room as i32, t.kind);
    if kind == ThingKind::Lode {
        t.on = false;
        let Some(k) = w.drift.fields.iter().position(|s| s.thing == i) else { return };
        let s = w.drift.fields.remove(k);
        // What was half there is not.
        let (ends, stays) = std::mem::take(&mut w.drift.broken).into_iter().partition(|m| w.floor.things[m.thing].room as i32 == s.room);
        w.drift.broken = stays;
        let ends: Vec<Mending> = ends;
        for m in ends.iter().filter(|m| m.want > 0) { w.adrift_falls_apart(m); }
        // All that leant on a wall comes down, and nobody sleeps through it.
        for k in 0..w.grains.len() { let g = w.grains[k]; if g.mind == Mind::Lie && w.floor.room_of(g.x, g.y) == s.room { w.lift(k); let g = &mut w.grains[k]; (g.mind, g.vh) = (Mind::Fly, 0.8); } }
        w.shards_wake(s.room);
        w.noise(x, y, FALLS_LOUD, true);
    } else if mends(kind) && w.drift.fields.iter().any(|s| s.room == room) {
        w.drift.broken.retain(|m| m.thing != i);
        // Out of ash nothing comes back.
        if w.hot(x, y) { return; }
        // Its pieces lie about and go to crumbs when it is their time; what left none has splinters.
        let f = stance(&w.floor.things[i]).map(|s| s.0);
        if !w.lost.iter().any(|l| l.shard.is_some() && Some(l.figure) == f && w.floor.room_of(l.at.0, l.at.1) == room) { w.adrift_splinters(i, SPLINTERS); }
        w.drift.broken.push(Mending { thing: i, t: 0., want: 0, got: 0, came: vec![], order: vec![] });
    }
}

impl World {
    // ------------------------------------------------------------ what is loose
    /// Beside the weight everything has: what this place adds to it for one step.
    #[inline]
    pub(crate) fn adrift_pulls(&self, x: f32, y: f32, vx: &mut f32, vy: &mut f32, vh: &mut f32) {
        if self.drift.fields.is_empty() { return; }
        let w = weight_at(self, x, y);
        (*vx, *vy, *vh) = (*vx + w.x * DT, *vy + w.y * DT, *vh + 14. * (1. - w.down) * DT);
    }
    /// Which way a grain that lies here would still go: with the pull, or along whatever stops it, unless too many lie there.
    fn adrift_lower(&self, x: f32, y: f32, to: (f32, f32)) -> Option<(f32, f32)> {
        let (e, here) = (1. / crate::tuning::ether::HEAPS as f32, self.heap(x, y));
        // Some stop short of the wall, each lane at its own place, so that it is a bank of them and not a line.
        let short = chance(((y * to.0 - x * to.1) * 64.).round() as i32 as u32, 5);
        let stop = e.larger(SCATTERS * short * short);
        [to, (to.0, 0.), (0., to.1)].into_iter().filter(|o| o.0.abs().larger(o.1.abs()) > 0.4).find(|o| { let (nx, ny) = (x + o.0 * e, y + o.1 * e); let open = |x: f32, y: f32| { let i = self.floor.idx(x, y); self.floor.tiles[i].open() && self.floor.flags[i] & (SOLID | OPAQUE) == 0 }; open(nx, ny) && open(x + o.0 * stop, y + o.1 * stop) && self.heap(nx, ny) <= here + STEEP * GRAIN })
    }
    /// A grain that has come down here goes on sideways, or lies where it can get no further. False where weight is as ever.
    pub(crate) fn adrift_slides(&self, g: &mut Grain) -> bool {
        let Some(s) = self.drift.at(&self.floor, g.x, g.y) else { return false };
        match self.adrift_lower(g.x, g.y, s.to) { Some(o) => (g.vx, g.vy, g.vh) = (o.0 * SLIDES, o.1 * SLIDES, 0.), None => (g.mind, g.t, g.vx, g.vy, g.vh) = (Mind::Lie, 0., 0., 0., 0.) }
        true
    }
    /// Sets one going again that lies where it would not have come to lie, now that down is elsewhere.
    pub(crate) fn adrift_stirs(&mut self, k: usize) -> bool {
        if self.drift.fields.is_empty() { return false; }
        let g = self.grains[k];
        if g.mind != Mind::Lie || g.pinned || self.drift.at(&self.floor, g.x, g.y).is_none_or(|s| self.adrift_lower(g.x, g.y, s.to).is_none()) { return false; }
        self.lift(k);
        self.grains[k].mind = Mind::Fly;
        true
    }
    /// The same for a weapon or a suit that lies there: it goes as it is, until there is something in its way.
    pub(crate) fn adrift_slips(&self, l: &mut Lost) {
        let Some(s) = self.drift.at(&self.floor, l.at.0, l.at.1) else { return };
        let (from_x, from_y) = (l.at.0, l.at.1);
        let open = |x: f32, y: f32| {
            let f = &self.floor;
            let i = f.idx(x, y);
            f.tiles[i].open() && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0
                && (!f.tall || f.ground_at(x, y) <= f.ground_at(from_x, from_y) + GRAIN)
                && (i == f.idx(from_x, from_y) || !f.things.iter().any(|t| !t.gone && is_trap(t.kind) && f.idx(t.x, t.y) == i))
        };
        for o in [(s.to.0, 0.), (0., s.to.1)] {
            let far = |a: f32| a.signum() * if a == 0. { 0. } else { 0.3 };
            if o.0.abs().larger(o.1.abs()) < 0.4 || !open(l.at.0 + far(o.0), l.at.1 + far(o.1)) { continue; }
            let (dx, dy) = (o.0 * SLIDES * DT, o.1 * SLIDES * DT);
            (l.at.0, l.at.1) = (l.at.0 + dx, l.at.1 + dy);
            for p in &mut l.parts { (p.at.0, p.at.1) = (p.at.0 + dx, p.at.1 + dy); }
        }
    }

    /// A whole creature's grains lying here in one piece, for tests.
    pub fn adrift_lab_lost(&mut self, f: gem_matter::Figure, x: f32, y: f32) {
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Dead, 1., &mut parts);
        for p in &mut parts { (p.at.0, p.at.1) = (p.at.0 + x, p.at.1 + y); }
        self.lost.push(Lost { id: u32::MAX - 1, figure: f, body: Body::of(f, true, 0), parts, at: gem_matter::V(x, y, 0.2), v: gem_matter::V(0., 0., 0.), spin: gem_matter::V(0., 0., 0.), rests: true, t: 0., owner: u32::MAX, suit: None, shard: None, wear: None, limp: None });
    }

    // ------------------------------------------------------------ who is struck
    /// How far a blow going `angle` moves whoever stands here. Where the stone rules it moves them the other way, up to whoever
    /// struck and no further, and aside with the pull.
    pub(crate) fn adrift_throws(&self, x: f32, y: f32, angle: f32, push: f32) -> Option<(f32, f32)> {
        let s = self.drift.at(&self.floor, x, y)?;
        let away = (angle.cosine() * push, angle.sine() * push);
        let (dx, dy) = ((s.to.0 * push * CARRIES - away.0) / 8., (s.to.1 * push * CARRIES - away.1) / 8.);
        let off = |k: f32| (x + dx * k - self.player.x).hypotenuse(y + dy * k - self.player.y);
        let n = (1..=8).take_while(|&k| off(k as f32) > ARM || off(k as f32) > off(k as f32 - 1.)).count() as f32;
        Some((dy.arctangent2(dx), dx.hypotenuse(dy) * n))
    }

    // ------------------------------------------------------------ what is shot
    /// Trace only a shot within reach of a stone. Keep just the last segment, for both the sights and the hit.
    pub(crate) fn adrift_bent(&self, x: f32, y: f32, a: f32, reach: f32, mobs: &[Mob]) -> (f32, f32, f32, f32) {
        let start = (x, y, a, reach);
        if !self.drift.fields.iter().any(|s| (s.x - x).raised(2) + (s.y - y).raised(2) < (reach + FAR).raised(2)) { return start; }
        let (mut x, mut y, mut a, mut left) = start;
        let mut bent = false;
        while left > PIECE {
            let w = weight_at(self, x, y);
            if w != Weight::PLAIN {
                bent = true;
                a = (a.sine() + w.y * BENDS * PIECE).arctangent2(a.cosine() + w.x * BENDS * PIECE);
            }
            let (dy, dx) = a.sine_cosine();
            if self.ball_stops(x, y, a, PIECE, reach - left, mobs) { break; }
            (x, y, left) = (x + dx * PIECE, y + dy * PIECE, left - PIECE);
        }
        if bent { (x, y, a, left) } else { start }
    }

    // ------------------------------------------------------------ what comes back
    /// Some of what it was, where it was. It comes out of nothing, and is owed for.
    fn adrift_splinters(&mut self, i: usize, n: usize) {
        let mut parts = std::mem::take(&mut self.sim.pose);
        if let Some(f) = stand(&self.floor.things[i], 0., &mut parts) {
            let (p, x, y) = (plan(f), self.floor.things[i].x, self.floor.things[i].y);
            let to = self.within(x, y);
            for (k, s) in p.slots.iter().step_by((p.slots.len() / n.max(1)).max(1)).take(n).enumerate() {
                let at = parts[s.part as usize].put(s.at);
                let (gx, gy) = self.home(at.0, at.1, at.2, to);
                self.sim.owing[s.stuff as usize] += 1;
                self.free(Grain::new(gx, gy, at.2.larger(GRAIN), ((at.0 - x) * 3., (at.1 - y) * 3., 1. + 1.5 * chance(k as u32, 7)), s.rgb, s.stuff, Mind::Fly));
            }
        }
        self.sim.pose = parts;
    }
    /// These grains went into it: so much less is owed.
    fn adrift_paid(&mut self, came: &[Stuff]) { for s in came { let o = &mut self.sim.owing[*s as usize]; *o = o.saturating_sub(1); } }
    /// It was not finished: what had come is on the floor again.
    fn adrift_falls_apart(&mut self, m: &Mending) {
        let t = &mut self.floor.things[m.thing];
        t.gone = true;
        let (x, y) = (t.x, t.y);
        self.props.retain(|p| p.thing != m.thing);
        self.unblock(x, y);
        self.adrift_splinters(m.thing, m.got);
        self.adrift_paid(&m.came);
    }
    /// One step of it. True when it is done.
    fn adrift_mends(&mut self, m: &mut Mending) -> bool {
        m.t += DT;
        let t = &self.floor.things[m.thing];
        let (x, y, room) = (t.x, t.y, t.room as i32);
        let Some((f, _)) = stance(t) else { return true };
        let p = plan(f);
        if m.want == 0 && (m.t < MENDS_AFTER || !self.sim.beat.is_multiple_of(16) || self.adrift_taken(x, y, room, f)) { return false; }
        let mut made = [false; Stuff::ALL.len()];
        for q in &p.slots { made[q.stuff as usize] = true; }
        let own = |w: &World, g: &Grain| g.worth <= 0. && g.heat <= 0. && !g.pinned && matches!(g.mind, Mind::Fly | Mind::Lie) && w.floor.room_of(g.x, g.y) == room && made[g.stuff as usize];
        if m.want == 0 {
            // Its own pieces come first: whole they would be there twice.
            let part = |l: &Lost| l.shard.as_ref().is_some_and(|s| !s.rooted) && l.figure == f && self.floor.room_of(l.at.0, l.at.1) == room;
            let share = SPLINTERS as f32 / self.lost.iter().filter(|l| part(l)).map(|l| l.body.left as f32).sum::<f32>().larger(1.);
            let pieces: Vec<usize> = (0..self.lost.len()).rev().filter(|&k| part(&self.lost[k])).collect();
            for k in pieces { let l = self.lost.remove(k); self.shard_crumbs(l, share); }
            let there = self.grains.iter().filter(|g| own(self, g)).count();
            if there < FEWEST { return false; }
            (m.want, m.got, m.t) = (there.smaller(SPLINTERS), 0, 0.);
            m.came.clear();
            let i = self.floor.idx(x, y);
            let t = &mut self.floor.things[m.thing];
            (t.gone, t.state) = (false, t.state.saturating_add(1));
            // What was in it has run out.
            if t.kind == ThingKind::Barrel { t.n = 3; }
            if t.solid { self.floor.flags[i] |= SOLID | if is_round(t.kind) { ROUND } else { 0 }; }
            self.sim.dirty = true;
            let mut parts = std::mem::take(&mut self.sim.pose);
            stand(&self.floor.things[m.thing], 0., &mut parts);
            let mut high: Vec<(f32, u32)> = p.slots.iter().enumerate().map(|(i, s)| (parts[s.part as usize].put(s.at).2, i as u32)).collect();
            self.sim.pose = parts;
            high.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
            m.order = high.into_iter().map(|h| h.1).collect();
            let mut q = self.unprop(m.thing);
            // Younger than any body it has had, for whoever remembers those.
            q.body = Body::of(f, false, self.floor.things[m.thing].state as u32 * 1_000_000);
            (q.holds, q.left) = (None, 0.);
            self.props.push(q);
            return false;
        }
        let Some(at) = self.props.iter().position(|q| q.thing == m.thing) else { return true };
        // Over the furniture and in from above, a few at a time.
        let (had, mut called, mut k) = (m.got, 0, 0);
        let most = (m.want - m.got).smaller(6 + (m.t * 40.) as usize);
        while k < self.grains.len() && called < most {
            if !own(self, &self.grains[k]) { k += 1; continue; }
            called += 1;
            let g = self.grains[k];
            let (dx, dy) = (x - g.x, y - g.y);
            let d = dx.hypotenuse(dy);
            if d < 0.45 && g.h > 0.5 { self.grain_out(k); m.got += 1; m.came.push(g.stuff); continue; }
            self.lift(k);
            let g = &mut self.grains[k];
            let v = COMES.smaller(d * 10.) / d.larger(0.05);
            (g.mind, g.vx, g.vy, g.vh) = (Mind::Fly, dx * v, dy * v, (1.1 - g.h) * 8.);
            k += 1;
        }
        // Each stands for as many places as there are for one.
        let late = m.t > GIVES_UP;
        if late && m.got * 3 < m.want * 2 { self.adrift_falls_apart(m); (m.want, m.got, m.t) = (0, 0, 0.); m.came.clear(); m.order.clear(); return false; }
        let done = late || m.got >= m.want;
        let upto = |got: usize| m.order.len() * got / m.want;
        let new = &lean(f).skin;
        for &i in &m.order[upto(had)..if done { m.order.len() } else { upto(m.got) }] { let b = &mut self.props[at].body; if !b.skin[i as usize].held { b.put(p, i as usize, Skin { held: true, ..new[i as usize] }); } }
        if !done { return false; }
        // A few grains stand for all of it. The rest is owed, as for anything that is mended.
        self.owes(f, |_| true);
        self.adrift_paid(&m.came);
        // Whole, it is a thing like any other.
        if self.props[at].body.left as usize == p.slots.len() { self.props.swap_remove(at); }
        self.emit(Ev::Remade, x, y, f as usize as f32);
        true
    }
    /// Somebody or something is where it stood, or it would shut somebody in.
    fn adrift_taken(&self, x: f32, y: f32, room: i32, of: Figure) -> bool {
        let f = &self.floor;
        let site = f.idx(x, y);
        self.anybody(|p| (p.x - x).hypotenuse(p.y - y) < 1.2) || self.mobs.iter().any(|m| !m.gone && (m.x - x).hypotenuse(m.y - y) < 1.) || self.lost.iter().any(|l| !(l.shard.is_some() && l.figure == of) && (l.at.0 - x).hypotenuse(l.at.1 - y) < 0.9)
            || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == site) || self.fires.iter().any(|t| f.idx(t.x as f32 + 0.5, t.y as f32 + 0.5) == site)
            || {
                // From one of its neighbours every place of the room that is open is still to be got to.
                let open = |i: usize| i != site && f.room_at[i] as i32 == room && f.tiles[i].open() && f.flags[i] & SOLID == 0;
                let (mut seen, mut todo) = (vec![false; f.tiles.len()], vec![]);
                let next = |i: usize| [i + 1, i - 1, i + f.w as usize, i - f.w as usize];
                if let Some(i) = next(site).into_iter().find(|&i| open(i)) { seen[i] = true; todo.push(i); }
                while let Some(i) = todo.pop() { for n in next(i) { if open(n) && !std::mem::replace(&mut seen[n], true) { todo.push(n); } } }
                next(site).into_iter().any(|i| open(i) && !seen[i])
            }
    }
}
